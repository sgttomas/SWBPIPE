//! Assembled nonlinear active-set integration loop.
//!
//! This crate is the `DEC-044` / D6 integration owner between the linear frame
//! kernel and the nonlinear-support active-set classifier. It computes open
//! mechanics quantities only. It does not encode design-code checks, protected
//! standards content, public support defaults, catalog values, or professional
//! approval claims.

pub mod confirmation;
pub mod product_equilibrium;
#[cfg(test)]
mod dense_memory_guard_tests;
#[cfg(test)]
mod held_tests;
#[cfg(test)]
mod influence_tests;
#[cfg(test)]
mod oneway_source_tests;
#[cfg(test)]
mod p_tests;
#[cfg(test)]
mod s11k_tests;
#[cfg(test)]
mod shared_dof_tests;
pub mod structural_adapter;
mod shared_dof;
pub use shared_dof::{SharedDofPublication, SharedDofShare, SLIDING_FORCE_CAPACITY_FRACTION};
use open_pipe_stress_frame_kernel::load_ledger::AssembledForce;
use open_pipe_stress_frame_kernel::structural::{
    assemble_sparse_stiffness, reduce_sparse_system_with_prescribed_displacements_binary64,
    SharedSparseFactor, SparseAssemblyOptions, SparseStiffness, StiffnessBlock, StructuralError,
    StructuralReport, StructuralSystem,
};
use structural_adapter::{AssemblyEvidence, SparseAssemblyEvidence, StrictGapEvidence};

use open_pipe_stress_curved_bend::CurvedBendMacroElement;
use open_pipe_stress_frame_kernel::{
    assemble_global_stiffness_with_connectors, node_dof_index,
    reduce_system_with_prescribed_displacements_binary64, solve_dense, DenseMatrix, DenseVector,
    FrameDof, FrameElement, FrameKernelError, Matrix12, DOF_PER_NODE, ELEMENT_DOF,
};
use open_pipe_stress_nonlinear_supports::{
    evaluate_active_set_iteration_with_resolved_friction_states, ActivationSense,
    ActiveSetIteration, ActiveSetIterationInput, ActiveSetState, GapDirection, NonlinearSupport,
    NonlinearSupportBehavior, NonlinearSupportError, SupportStateRecord, TrialSupportState,
};
use open_pipe_stress_solver_diagnostics::{
    tolerance_policy_tbd_diagnostic, DiagnosticSeverity, DiagnosticSource, SolverDiagnostic,
    SolverDiagnosticCode,
};
use open_pipe_stress_sparse_direct::{solve_symmetric_system_from_entries, SymmetricMatrixEntry};
use std::borrow::Cow;
use std::collections::{HashMap, HashSet};
use std::error::Error;
use std::fmt;

const DEC050_DIRECT_REDUCED_PROFILE_ASSEMBLY_BASIS: &str = "direct_reduced_profile_entries";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LinearSolveMode {
    SparseInteractive,
    DenseScrutiny,
}

impl LinearSolveMode {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::SparseInteractive => "sparse_interactive",
            Self::DenseScrutiny => "dense_scrutiny",
        }
    }

    fn solution_basis(self, fallback_to_dense: bool) -> &'static str {
        match (self, fallback_to_dense) {
            (Self::SparseInteractive, false) => "sparse_profile_direct_primary",
            (Self::SparseInteractive, true) => "dense_fallback_after_sparse_failure",
            (Self::DenseScrutiny, _) => "dense_scrutiny_primary",
        }
    }
}

impl Default for LinearSolveMode {
    fn default() -> Self {
        Self::SparseInteractive
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ConvergencePolicyStatus {
    Accepted,
    Tbd,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ConvergenceControl {
    pub policy_ref: String,
    pub policy_status: ConvergencePolicyStatus,
    pub residual_tolerance: f64,
    pub absolute_residual_floor: f64,
    pub max_iterations: usize,
}

impl ConvergenceControl {
    pub fn new(
        policy_ref: impl Into<String>,
        policy_status: ConvergencePolicyStatus,
        residual_tolerance: f64,
        absolute_residual_floor: f64,
        max_iterations: usize,
    ) -> Result<Self, NonlinearIntegrationError> {
        validate_nonnegative_finite("residual_tolerance", residual_tolerance)?;
        validate_nonnegative_finite("absolute_residual_floor", absolute_residual_floor)?;
        if max_iterations == 0 {
            return Err(NonlinearIntegrationError::InvalidInput {
                detail: "max_iterations must be positive".to_string(),
            });
        }
        let policy_ref = normalize_required_id(policy_ref, "policy_ref")?;
        Ok(Self {
            policy_ref,
            policy_status,
            residual_tolerance,
            absolute_residual_floor,
            max_iterations,
        })
    }

    pub fn effective_tolerance(&self) -> f64 {
        self.residual_tolerance.max(self.absolute_residual_floor)
    }

    pub fn emits_tbd_diagnostic(&self) -> bool {
        self.policy_status == ConvergencePolicyStatus::Tbd
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct FrictionNormalReaction {
    pub support_id: String,
    pub normal_reaction: f64,
}

impl FrictionNormalReaction {
    pub fn new(
        support_id: impl Into<String>,
        normal_reaction: f64,
    ) -> Result<Self, NonlinearIntegrationError> {
        validate_finite("normal_reaction", normal_reaction)?;
        Ok(Self {
            support_id: normalize_required_id(support_id, "support_id")?,
            normal_reaction,
        })
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct DerivedFrictionNormalReaction {
    pub support_id: String,
    pub source_node_index: usize,
    pub source_dof: FrameDof,
    pub source_ref: String,
}

impl DerivedFrictionNormalReaction {
    pub fn from_support_reaction(
        support_id: impl Into<String>,
        source_node_index: usize,
        source_dof: FrameDof,
        source_ref: impl Into<String>,
    ) -> Result<Self, NonlinearIntegrationError> {
        Ok(Self {
            support_id: normalize_required_id(support_id, "support_id")?,
            source_node_index,
            source_dof,
            source_ref: normalize_required_id(source_ref, "source_ref")?,
        })
    }
}

/// Explicit curved-bend macro-element stiffness slot for the nonlinear loop
/// (DEC-070 residual closure). The caller supplies the validated 12x12 global
/// arc stiffness — either formed once at model build time or through
/// [`CurvedBendStiffnessElement::from_macro_element`] — so every linearized
/// active-set iteration assembles the identical arc stiffness beside the frame
/// and objective connectors. No straight-chord fallback is derived here.
#[derive(Debug, Clone, PartialEq)]
pub struct CurvedBendStiffnessElement {
    pub element_id: String,
    pub node_i: usize,
    pub node_j: usize,
    pub global_stiffness: Matrix12,
    /// Formation estimate supplied only by the traced macro-element constructor.
    pub symmetry_formation: Option<(Matrix12, [[usize; 12]; 12])>,
}

impl CurvedBendStiffnessElement {
    pub fn new(
        element_id: impl Into<String>,
        node_i: usize,
        node_j: usize,
        global_stiffness: Matrix12,
    ) -> Result<Self, NonlinearIntegrationError> {
        let element_id = normalize_required_id(element_id, "curved-bend element_id")?;
        if node_i == node_j {
            return Err(NonlinearIntegrationError::InvalidInput {
                detail: format!(
                    "curved-bend macro-element {element_id} repeats node index {node_i}"
                ),
            });
        }
        for row in &global_stiffness {
            for &value in row {
                if !value.is_finite() {
                    return Err(NonlinearIntegrationError::InvalidInput {
                        detail: format!(
                            "curved-bend macro-element {element_id} global stiffness entry must be finite, got {value}"
                        ),
                    });
                }
            }
        }
        Ok(Self {
            element_id,
            node_i,
            node_j,
            global_stiffness,
            symmetry_formation: None,
        })
    }

    /// Form the slot directly from the `open_pipe_stress_curved_bend`
    /// macro-element (the DEC-070 stiffness source).
    pub fn from_macro_element(
        element_id: impl Into<String>,
        element: &CurvedBendMacroElement,
    ) -> Result<Self, NonlinearIntegrationError> {
        let element_id = normalize_required_id(element_id, "curved-bend element_id")?;
        let global_stiffness = element.global_stiffness().map_err(|error| {
            NonlinearIntegrationError::InvalidInput {
                detail: format!(
                    "curved-bend macro-element {element_id} stiffness formation failed: {error}"
                ),
            }
        })?;
        let mut slot = Self::new(
            element_id,
            element.node_i.index,
            element.node_j.index,
            global_stiffness,
        )?;
        slot.symmetry_formation = Some(structural_adapter::curved_formation(element)?);
        Ok(slot)
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct NonlinearFrameSolveInput {
    pub node_count: usize,
    pub elements: Vec<FrameElement>,
    /// R-4 §3.7 S6: objective connectors (with their tie rods) are assembled
    /// beside the frame elements in every linearized iteration, as the
    /// confirmation re-forms them. Each is a validated kernel object; its
    /// node indices are checked by the assembly. Their reference loads and
    /// joint pressure terms belong to the caller's force ledger.
    pub connectors: Vec<open_pipe_stress_frame_kernel::connector::ObjectiveConnector>,
    pub curved_bend_elements: Vec<CurvedBendStiffnessElement>,
    pub force: DenseVector,
    pub base_restrained_dofs: Vec<usize>,
    /// W-16 stage 2, R-a (DEL-04-03 Design `pf-nonlinear-imposed-motion.md`
    /// §1): the case's prescribed value g_b of base-restrained DOFs, sparse;
    /// an absent DOF is prescribed at +0. Each entry must lie on
    /// `base_restrained_dofs`, appear once and be finite.
    pub base_prescribed: Vec<(usize, f64)>,
    /// W-16 stage 2, R-b (§1): the case's ground offset g_s of nonlinear
    /// supports, by support id, sparse; an absent support's ground is fixed
    /// at 0. A support's state is measured on u_d - g_s, and an active or
    /// sticking state prescribes g_s (g_s + sigma*c for an active gap). Each
    /// entry must name a known support once and be finite; a gap's closing
    /// position c + sigma*g_s must be finite and exact in binary64.
    pub ground_motion: Vec<(String, f64)>,
    pub nonlinear_supports: Vec<NonlinearSupport>,
    pub initial_states: Vec<SupportStateRecord>,
    pub friction_normal_reactions: Vec<FrictionNormalReaction>,
    pub derived_friction_normal_reactions: Vec<DerivedFrictionNormalReaction>,
    pub convergence: ConvergenceControl,
}

#[derive(Debug, Clone, PartialEq)]
pub struct NonlinearFrameIteration {
    /// Exact represented-source gap proof or explicit bounded capability status.
    pub strict_gap: StrictGapEvidence,
    pub product_equilibrium: product_equilibrium::ProductEquilibriumReport,
    pub contact_branches_admissible: bool,
    /// Ordinary floating-point precondition gate for the unchanged represented
    /// K/map; strict_gap records any subsequent exact-response projection and
    /// its separate exact-source uniqueness warrant. product_equilibrium then
    /// evaluates the actual selected projected u against those original equations.
    /// Gates this iteration's retained original equations and the actual
    /// active_restrained_dofs/active_prescribed_displacements below. It does
    /// not certify the newly classified active_set states: a caller's nonzero
    /// count tolerance can accept a state change under its separate policy.
    pub structural_report: StructuralReport,
    pub iteration: usize,
    pub active_restrained_dofs: Vec<usize>,
    pub active_prescribed_displacements: DenseVector,
    pub displacements: DenseVector,
    pub reactions: DenseVector,
    pub applied_sliding_friction_forces: Vec<AppliedSlidingFrictionForce>,
    pub residuals: NonlinearResidualObservation,
    pub sparse_evidence: SparseLinearSolveEvidence,
    pub active_set: ActiveSetIteration,
}

/// Bounded Coulomb sliding force applied at a sliding friction support DOF in
/// one linearized iteration (DEC-067). The magnitude is the explicit friction
/// coefficient times the current-iterate normal-reaction evidence, and the
/// sign opposes the observed sliding motion. This is not a load-step or
/// path-history friction model.
#[derive(Debug, Clone, PartialEq)]
pub struct AppliedSlidingFrictionForce {
    pub support_id: String,
    pub global_dof: usize,
    pub force: f64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct NonlinearResidualObservation {
    pub active_set_changed_support_count: f64,
    pub max_abs_translation_delta_from_previous: Option<f64>,
    pub max_abs_rotation_delta_from_previous: Option<f64>,
    pub max_abs_force_reaction_delta_from_previous: Option<f64>,
    pub max_abs_moment_reaction_delta_from_previous: Option<f64>,
    pub max_abs_free_dof_force_residual: f64,
    pub max_abs_free_dof_moment_residual: f64,
    pub max_abs_free_dof_work_residual: f64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct SparseLinearSolveEvidence {
    pub status: SparseEvidenceStatus,
    pub policy_ref: String,
    pub solver_mode: LinearSolveMode,
    /// Legacy unscaled DEC050/053 observer identity. Historical `*_primary`
    /// labels describe that observation's algorithm, not the selected M03
    /// structural solve; the iteration's structural_report identifies its gate.
    pub solution_basis: String,
    pub assembly_basis: String,
    pub reduced_dof_count: usize,
    pub original_max_half_bandwidth: Option<usize>,
    pub ordered_max_half_bandwidth: Option<usize>,
    pub original_profile_entry_count: Option<usize>,
    pub ordered_profile_entry_count: Option<usize>,
    pub nonpositive_pivot_count: Option<usize>,
    pub pivot_condition_ratio_estimate: Option<f64>,
    pub max_abs_dense_sparse_solution_delta: Option<f64>,
    pub relative_dense_sparse_solution_delta: Option<f64>,
    pub max_abs_sparse_residual: Option<f64>,
    pub failure_message: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SparseEvidenceStatus {
    Observed,
    DenseFallbackAfterSparseFailure,
    Unavailable,
}

#[derive(Debug, Clone, PartialEq)]
pub struct NonlinearFrameSolveResult {
    // Issued only by the actual gated solve; public report edits cannot update it.
    completion: Option<Box<ProductCompletion>>,
    pub converged: bool,
    pub policy_ref: String,
    pub final_states: Vec<SupportStateRecord>,
    pub displacements: DenseVector,
    pub reactions: DenseVector,
    pub iterations: Vec<NonlinearFrameIteration>,
    pub diagnostics: Vec<SolverDiagnostic>,
    pub assumptions: Vec<String>,
    pub limitations: Vec<String>,
    /// DEL-04-04 (supports that share a DOF): for each node DOF where two or more
    /// nonlinear supports act, each support's own force for the final solved pass,
    /// and where two or more hold the DOF at one position, each share's range.
    /// Empty for a model without such a DOF.
    pub shared_dof: Vec<SharedDofPublication>,
}

/// Private completion provenance, not a new contact-sign correctness claim.
/// The nested output snapshot has no receipt, preventing recursive issuance.
#[derive(Debug, Clone, PartialEq)]
struct ProductCompletion {
    relative_motions: Option<Vec<[f64; ELEMENT_DOF]>>,
    input: NonlinearFrameSolveInput,
    springs: Vec<(usize, f64)>,
    mode: LinearSolveMode,
    original_stiffness: LoopStiffness,
    final_force: DenseVector,
    free_dofs: Vec<usize>,
    prescribed: Vec<(usize, f64)>,
    output: Box<NonlinearFrameSolveResult>,
}

impl NonlinearFrameSolveResult {
    /// Member movements relative to the rigid motion of end i, in input frame order.
    pub fn relative_frame_motions(&self) -> Option<&[[f64; ELEMENT_DOF]]> {
        self.completion.as_ref()?.relative_motions.as_deref()
    }

    pub fn strict_gap_unqualified_reason(&self) -> Option<&str> {
        self.iterations
            .iter()
            .find_map(|iteration| match &iteration.strict_gap {
                StrictGapEvidence::Unsupported { reason, .. } => Some(reason.as_str()),
                _ => None,
            })
    }
    pub fn is_blocked(&self) -> bool {
        self.diagnostics
            .iter()
            .any(|diagnostic| diagnostic.is_blocking())
    }
}

#[derive(Debug, Clone, PartialEq)]
pub enum NonlinearIntegrationError {
    FrameKernel(FrameKernelError),
    Structural(StructuralError),
    NonlinearSupport(NonlinearSupportError),
    InvalidInput { detail: String },
    /// DEL-04-04: the construction check found a group's written shares not holding
    /// or not summing to its total reaction; nothing is published. `global_dof` is the
    /// group's DOF and `support_ids` its members in the model's order; `sum` is the sum
    /// of the written shares and `total` the group's total reaction (N, or N*m on a
    /// rotational DOF). The product names the node by its id.
    SharedDofConstruction { global_dof: usize, support_ids: Vec<String>, sum: f64, total: f64 },
    /// §8.30 correction 2: the loop's estimated leading dense storage exceeds
    /// the provisional limit; nothing n^2 was allocated.
    DenseMemoryLimitExceeded(DenseLoopMemoryRefusal),
}

/// The construction error's support list, bounded: the first three ids and how many
/// more there are.
fn shared_dof_construction_ids(ids: &[String]) -> String {
    let listed = ids.iter().take(3).cloned().collect::<Vec<_>>().join(", ");
    match ids.len().saturating_sub(3) {
        0 => listed,
        n => format!("{listed} and {n} more"),
    }
}

impl fmt::Display for NonlinearIntegrationError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Structural(error) => write!(f, "{error}"),
            Self::FrameKernel(error) => write!(f, "frame-kernel integration failed: {error}"),
            Self::NonlinearSupport(error) => {
                write!(f, "nonlinear support classification failed: {error}")
            }
            Self::InvalidInput { detail } => {
                write!(f, "invalid nonlinear integration input: {detail}")
            }
            Self::DenseMemoryLimitExceeded(refusal) => write!(f, "{refusal}"),
            Self::SharedDofConstruction { global_dof, support_ids, sum, total } => write!(
                f,
                "DEL-04-04 construction check: the shares written for the supports {} at node index {} {} sum to {sum}, not their total reaction {total}; nothing is published",
                shared_dof_construction_ids(support_ids),
                global_dof / DOF_PER_NODE,
                ["UX", "UY", "UZ", "RX", "RY", "RZ"][global_dof % DOF_PER_NODE]
            ),
        }
    }
}

impl Error for NonlinearIntegrationError {
    fn source(&self) -> Option<&(dyn Error + 'static)> {
        match self {
            Self::FrameKernel(error) => Some(error),
            Self::Structural(error) => Some(error),
            Self::NonlinearSupport(error) => Some(error),
            Self::InvalidInput { .. } | Self::DenseMemoryLimitExceeded(_) | Self::SharedDofConstruction { .. } => None,
        }
    }
}

impl From<StructuralError> for NonlinearIntegrationError {
    fn from(error: StructuralError) -> Self {
        Self::Structural(error)
    }
}

impl From<FrameKernelError> for NonlinearIntegrationError {
    fn from(error: FrameKernelError) -> Self {
        Self::FrameKernel(error)
    }
}

impl From<NonlinearSupportError> for NonlinearIntegrationError {
    fn from(error: NonlinearSupportError) -> Self {
        Self::NonlinearSupport(error)
    }
}

/// §8.30 correction 2 (RT-U4, RT-A2; R-4 design C-6 and §3.6): the leading
/// dense storage of the dense-scrutiny active-set loop, in bytes per entry. That
/// loop holds the dense global stiffness and, inside FK's `prepare_bound` audit,
/// its two dense symmetry views and the contribution sums and differences
/// (`Expansion`, 32 + 32): 8 + 16 + 64 = 88 bytes per global entry. The prepared
/// matrix and the loop's reduced copy add 8 + 8 = 16 bytes per free entry. This
/// is a leading-buffer estimate, not a complete memory bound: vectors, the
/// model, results, the friction coupling solves' transient state and the
/// process itself are not counted. Since R-4 stage P the sparse-interactive loop
/// runs on the sparse pattern and holds none of these dense buffers; the same
/// estimate and limit are deliberately kept as its admission cap until the
/// owner's O-2 decision on heavy-run evidence (R-4 §6.3).
pub const DENSE_LOOP_BYTES_PER_GLOBAL_ENTRY: u128 = 88;
/// See [`DENSE_LOOP_BYTES_PER_GLOBAL_ENTRY`].
pub const DENSE_LOOP_BYTES_PER_FREE_ENTRY: u128 = 16;
/// Provisional limit on the estimate: floor(0.9 M) with M = 12 GiB, the
/// product's per-invocation memory budget on the 16 GiB base machine (owner,
/// 2026-10-11; DEL-04-07 Design `memory-budget-decision.md`), less the 0.9 M
/// qualification margin, which leaves 0.1 M for what the estimate does not
/// count. It admits about 1,759 nodes when every DOF is free. It applies in
/// both modes; in sparse mode it is the retained admission cap described above.
pub const DENSE_LOOP_MEMORY_CEILING_BYTES: u128 = 12 * (1 << 30) * 9 / 10;

/// The loop's memory guard refusal: the estimate's inputs and its value
/// (`None` when it exceeds u128), against the limit.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DenseLoopMemoryRefusal {
    pub global_dofs: Option<usize>,
    pub free_dofs: Option<usize>,
    pub estimated_bytes: Option<u128>,
    pub ceiling_bytes: u128,
}

impl fmt::Display for DenseLoopMemoryRefusal {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let shown = |value: Option<usize>| value.map_or("more than usize::MAX".to_string(), |v| v.to_string());
        let estimated = self
            .estimated_bytes
            .map_or("more than u128::MAX".to_string(), |value| value.to_string());
        write!(
            f,
            "nonlinear dense loop memory guard: estimated leading dense storage {estimated} bytes ({DENSE_LOOP_BYTES_PER_GLOBAL_ENTRY} bytes x {}^2 global DOFs + {DENSE_LOOP_BYTES_PER_FREE_ENTRY} bytes x {}^2 free DOFs) exceeds the provisional limit {} bytes; the model is refused before any n^2 allocation. The estimate counts the dense loop's leading buffers only and is not a complete memory bound; in sparse mode the same limit is kept as a provisional admission cap pending the owner's decision (R-4 \u{a7}6.3 O-2)",
            shown(self.global_dofs),
            shown(self.free_dofs),
            self.ceiling_bytes,
        )
    }
}

/// The loop's estimated leading dense storage for `node_count` nodes with
/// `base_restrained_dofs` restrained, by checked arithmetic: `None` when a
/// step overflows. The free count is the global count less the distinct
/// in-range base restraints, an upper bound on every iteration's free count.
pub fn dense_loop_memory_estimate(
    node_count: usize,
    base_restrained_dofs: &[usize],
) -> (Option<usize>, Option<usize>, Option<u128>) {
    let Some(global) = node_count.checked_mul(DOF_PER_NODE) else {
        return (None, None, None);
    };
    let restrained = base_restrained_dofs
        .iter()
        .filter(|&&dof| dof < global)
        .collect::<HashSet<_>>()
        .len();
    let free = global - restrained;
    let square = |count: usize| (count as u128).checked_mul(count as u128);
    let estimate = square(global)
        .and_then(|entries| entries.checked_mul(DENSE_LOOP_BYTES_PER_GLOBAL_ENTRY))
        .zip(square(free).and_then(|entries| entries.checked_mul(DENSE_LOOP_BYTES_PER_FREE_ENTRY)))
        .and_then(|(global_bytes, free_bytes)| global_bytes.checked_add(free_bytes));
    (Some(global), Some(free), estimate)
}

/// The loop's memory guard: refuses when the estimate exceeds `ceiling_bytes`
/// or overflows. It allocates nothing n^2.
pub fn dense_loop_memory_guard(
    node_count: usize,
    base_restrained_dofs: &[usize],
    ceiling_bytes: u128,
) -> Result<(), DenseLoopMemoryRefusal> {
    let (global_dofs, free_dofs, estimated_bytes) =
        dense_loop_memory_estimate(node_count, base_restrained_dofs);
    if estimated_bytes.is_some_and(|bytes| bytes <= ceiling_bytes) {
        Ok(())
    } else {
        Err(DenseLoopMemoryRefusal {
            global_dofs,
            free_dofs,
            estimated_bytes,
            ceiling_bytes,
        })
    }
}

#[cfg(test)]
thread_local! {
    /// Tests only: a lowered limit for the loop entry's guard.
    static DENSE_LOOP_CEILING_OVERRIDE: std::cell::Cell<Option<u128>> =
        const { std::cell::Cell::new(None) };
}

/// The limit the loop entry applies (the constant; a unit test may lower it).
fn dense_loop_ceiling_bytes() -> u128 {
    #[cfg(test)]
    if let Some(ceiling) = DENSE_LOOP_CEILING_OVERRIDE.with(|cell| cell.get()) {
        return ceiling;
    }
    DENSE_LOOP_MEMORY_CEILING_BYTES
}

/// Validated potential contact DOFs for bounded contact-only initialization.
/// Admission includes every seed; recovery separately requires an inactive row.
pub fn eligible_contact_dofs(
    node_count: usize,
    base_restrained_dofs: &[usize],
    supports: &[NonlinearSupport],
    states: &[SupportStateRecord],
) -> Option<Vec<usize>> {
    if supports.is_empty() || states.len() != supports.len() {
        return None;
    }
    let mut ids = HashSet::new();
    let mut state_ids = HashSet::new();
    for state in states {
        if !state_ids.insert(state.support_id.as_str())
            || !matches!(
                state.state,
                ActiveSetState::Active | ActiveSetState::Inactive
            )
        {
            return None;
        }
    }
    let mut dofs = HashSet::new();
    for support in supports {
        if support.support_id.trim().is_empty()
            || !ids.insert(support.support_id.as_str())
            || !state_ids.contains(support.support_id.as_str())
            || support.node_index >= node_count
            || !matches!(support.dof, FrameDof::Ux | FrameDof::Uy | FrameDof::Uz)
            || matches!(support.behavior, NonlinearSupportBehavior::Friction)
            || support.friction_coefficient.is_some()
        {
            return None;
        }
        match support.behavior {
            NonlinearSupportBehavior::Gap { .. } => {
                if !support.gap.is_some_and(|gap| gap.is_finite() && gap >= 0.0) {
                    return None;
                }
            }
            _ => {
                if support.gap.is_some() {
                    return None;
                }
            }
        }
        let dof = node_dof_index(support.node_index, support.dof);
        if base_restrained_dofs.contains(&dof) || !dofs.insert(dof) {
            return None;
        }
    }
    let mut dofs = dofs.into_iter().collect::<Vec<_>>();
    dofs.sort_unstable();
    Some(dofs)
}

pub fn solve_active_set_frame(
    input: &NonlinearFrameSolveInput,
) -> Result<NonlinearFrameSolveResult, NonlinearIntegrationError> {
    solve_active_set_frame_with_mode(input, LinearSolveMode::default())
}

pub fn solve_active_set_frame_with_mode(
    input: &NonlinearFrameSolveInput,
    linear_solve_mode: LinearSolveMode,
) -> Result<NonlinearFrameSolveResult, NonlinearIntegrationError> {
    solve_active_set_frame_with_mode_and_springs(input, linear_solve_mode, &[])
}

/// Typed sibling of `solve_active_set_frame` (S11-K; signature only, dormant
/// until S11-F; this crate is serialized with T5, so the loop is unchanged).
/// `input.force` must equal `force.values()` bit for bit: every entry is
/// compared by its bits, so a -0.0 against a +0.0 is a difference. Any
/// difference returns `InvalidInput` and runs nothing.
/// ```compile_fail
/// use open_pipe_stress_frame_kernel::open_pipe_stress_nonlinear_integration::{solve_active_set_frame_assembled, NonlinearFrameSolveInput};
/// fn call(input: &NonlinearFrameSolveInput) {
///     let force: Vec<f64> = input.force.clone();
///     let _ = solve_active_set_frame_assembled(input, &force);
/// }
/// ```
/// The positive twin (RV1-N8): the same call compiles with a ledger-built
/// `AssembledForce`, so the failure above is the refused `Vec<f64>`.
/// ```
/// use open_pipe_stress_frame_kernel::load_ledger::AssembledForce;
/// use open_pipe_stress_frame_kernel::open_pipe_stress_nonlinear_integration::{solve_active_set_frame_assembled, NonlinearFrameSolveInput};
/// fn call(input: &NonlinearFrameSolveInput, force: &AssembledForce) {
///     let _ = solve_active_set_frame_assembled(input, force);
/// }
/// ```
pub fn solve_active_set_frame_assembled(
    input: &NonlinearFrameSolveInput,
    force: &AssembledForce,
) -> Result<NonlinearFrameSolveResult, NonlinearIntegrationError> {
    require_assembled_force(input, force)?;
    solve_active_set_frame(input)
}

/// Typed sibling of `solve_active_set_frame_with_mode`; see
/// `solve_active_set_frame_assembled` for the bit-for-bit force condition.
pub fn solve_active_set_frame_with_mode_assembled(
    input: &NonlinearFrameSolveInput,
    force: &AssembledForce,
    linear_solve_mode: LinearSolveMode,
) -> Result<NonlinearFrameSolveResult, NonlinearIntegrationError> {
    require_assembled_force(input, force)?;
    solve_active_set_frame_with_mode(input, linear_solve_mode)
}

/// Typed sibling of `solve_active_set_frame_with_mode_and_springs`; see
/// `solve_active_set_frame_assembled` for the bit-for-bit force condition.
pub fn solve_active_set_frame_with_mode_and_springs_assembled(
    input: &NonlinearFrameSolveInput,
    force: &AssembledForce,
    linear_solve_mode: LinearSolveMode,
    springs: &[(usize, f64)],
) -> Result<NonlinearFrameSolveResult, NonlinearIntegrationError> {
    require_assembled_force(input, force)?;
    solve_active_set_frame_with_mode_and_springs(input, linear_solve_mode, springs)
}

/// Solve a dense case with prescribed primitive motion. If a unilateral
/// contact boundary recurs, use a residual correction before reclassifying it.
pub fn solve_dense_moving_contact_assembled(
    input: &NonlinearFrameSolveInput,
    force: &AssembledForce,
    springs: &[(usize, f64)],
) -> Result<NonlinearFrameSolveResult, NonlinearIntegrationError> {
    require_assembled_force(input, force)?;
    solve_active_set_loop(input, LinearSolveMode::DenseScrutiny, springs, ContactCorrection::RepeatedMotion)
}

/// Use the ordinary contact iteration with the independent translational
/// equilibrium retained when the member equations admit it.
pub fn solve_contact_assembled(
    input: &NonlinearFrameSolveInput,
    force: &AssembledForce,
    mode: LinearSolveMode,
    springs: &[(usize, f64)],
) -> Result<NonlinearFrameSolveResult, NonlinearIntegrationError> {
    require_assembled_force(input, force)?;
    solve_active_set_loop(input, mode, springs, ContactCorrection::Translation)
}

fn require_assembled_force(
    input: &NonlinearFrameSolveInput,
    force: &AssembledForce,
) -> Result<(), NonlinearIntegrationError> {
    let values = force.values();
    if input.force.len() != values.len()
        || input
            .force
            .iter()
            .zip(values)
            .any(|(a, b)| a.to_bits() != b.to_bits())
    {
        return Err(NonlinearIntegrationError::InvalidInput {
            detail: "input force must equal the ledger-assembled force bit for bit".to_string(),
        });
    }
    Ok(())
}

/// Compatibility-preserving adapter for validated linear ground springs.
/// Entries are (global DOF, stiffness in canonical force/displacement units).
pub fn solve_active_set_frame_with_mode_and_springs(
    input: &NonlinearFrameSolveInput,
    linear_solve_mode: LinearSolveMode,
    springs: &[(usize, f64)],
) -> Result<NonlinearFrameSolveResult, NonlinearIntegrationError> {
    let result = solve_active_set_loop(input, linear_solve_mode, springs, ContactCorrection::None);
    #[cfg(test)]
    shadow_pattern_loop_check(input, linear_solve_mode, springs, &result);
    result
}

/// Tests only (RT-A3 P): every sparse-mode loop solve of this crate's tests
/// is re-run on today's dense-derived sequence (the dense K and evidence, the
/// dense binary64 preparation and SD's skyline LDL of it), and the pattern
/// loop's result must equal it in `Debug` (the completion's stiffness, the
/// one field that records the representation, aside).
#[cfg(test)]
fn shadow_pattern_loop_check(
    input: &NonlinearFrameSolveInput,
    linear_solve_mode: LinearSolveMode,
    springs: &[(usize, f64)],
    result: &Result<NonlinearFrameSolveResult, NonlinearIntegrationError>,
) {
    if linear_solve_mode != LinearSolveMode::SparseInteractive
        || LOOP_REPRESENTATION_OVERRIDE.with(|cell| cell.get()).is_some()
    {
        return;
    }
    LOOP_REPRESENTATION_OVERRIDE.with(|cell| cell.set(Some(LoopRepresentation::Dense)));
    let reference = solve_active_set_loop(input, linear_solve_mode, springs, ContactCorrection::None);
    LOOP_REPRESENTATION_OVERRIDE.with(|cell| cell.set(None));
    SHADOW_CHECKS.with(|cell| cell.set(cell.get() + 1));
    let strip = |result: &Result<NonlinearFrameSolveResult, NonlinearIntegrationError>| {
        format!(
            "{:?}",
            result.as_ref().map(|solve| {
                let mut solve = solve.clone();
                if let Some(completion) = solve.completion.as_mut() {
                    completion.original_stiffness = LoopStiffness::Dense(Vec::new());
                }
                solve
            })
        )
    };
    assert_eq!(
        strip(result),
        strip(&reference),
        "RT-A3 P: the pattern loop differs from the dense-derived loop in sparse mode"
    );
}

#[cfg(test)]
thread_local! {
    /// Tests only: the number of shadow comparisons made on this thread.
    static SHADOW_CHECKS: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
}

enum ContactCorrection {
    None,
    RepeatedMotion,
    Translation,
}

// Why: Summing the stiffness terms before multiplying by motion cancels internal forces without losing a small load.
fn contact_balances(
    input: &NonlinearFrameSolveInput,
    terms: &[crate::structural::StiffnessContribution],
    springs: &[(usize, f64)],
) -> Option<Vec<crate::structural::TranslationBalance>> {
    use crate::structural::TranslationBalance;
    use NonlinearSupportBehavior::{Friction, LiftOff, OneWay};

    // Why: The resultant assumes fixed loads throughout the iteration and zero motion at the base.
    let supports = &input.nonlinear_supports;
    if !input.ground_motion.is_empty()
        || !input.connectors.is_empty()
        || !input.curved_bend_elements.is_empty()
        || !input.base_prescribed.is_empty()
        || supports.iter().any(|s| matches!(s.behavior, Friction))
    {
        return None;
    }
    let mut fixed = vec![false; input.force.len()];
    for &d in &input.base_restrained_dofs {
        fixed[d] = true;
    }
    let balances = (0..3)
        .filter_map(|axis| {
            let on_axis = |d: usize| d % DOF_PER_NODE == axis;
            let mut contacts = supports
                .iter()
                .filter(|s| on_axis(node_dof_index(s.node_index, s.dof)));
            let rest = contacts
                .clone()
                .find(|s| matches!(s.behavior, OneWay { .. } | LiftOff { .. }))?;
            if contacts.any(|s| s.node_index != rest.node_index) {
                return None;
            }
            let dof = node_dof_index(rest.node_index, rest.dof);
            TranslationBalance::from_terms(axis, &fixed, terms, &input.force, None)
                .filter(|balance| balance.dof == dof)
        })
        .collect();
    let mut balances = TranslationBalance::for_frame(balances, &input.elements, &fixed)?;
    // Why: A transverse arm couples the rest to rotation even when no translations couple directly.
    if let [rest] = supports.as_slice() {
        // Why: A single stop at zero clearance can have zero force and movement at the same time.
        if balances.is_empty() && rest.gap == Some(0.) && matches!(rest.behavior, NonlinearSupportBehavior::Gap { .. }) {
            let d = node_dof_index(rest.node_index, rest.dof);
            balances.extend(TranslationBalance::stationary_clearance(d, &fixed, terms, &input.force));
        }
        if balances.is_empty() && matches!(rest.behavior, OneWay { .. } | LiftOff { .. }) {
            let d = node_dof_index(rest.node_index, rest.dof);
            balances.extend(TranslationBalance::axial_rest(d, &fixed, terms, &input.force, springs, &input.elements));
        }
    }
    Some(balances)
}

fn solve_active_set_loop(
    input: &NonlinearFrameSolveInput,
    linear_solve_mode: LinearSolveMode,
    springs: &[(usize, f64)],
    correction: ContactCorrection,
) -> Result<NonlinearFrameSolveResult, NonlinearIntegrationError> {
    // §8.30 correction 2: in both modes, before the first n^2 allocation and
    // ahead of `validate_input`, whose DOF count is unchecked arithmetic: an
    // overflowing node count refuses here instead of panicking there.
    dense_loop_memory_guard(
        input.node_count,
        &input.base_restrained_dofs,
        dense_loop_ceiling_bytes(),
    )
    .map_err(NonlinearIntegrationError::DenseMemoryLimitExceeded)?;
    validate_input(input)?;

    let mut system = LoopSystem::assemble(input, springs, loop_representation(linear_solve_mode))?;
    if matches!(correction, ContactCorrection::Translation) {
        match &mut system {
            LoopSystem::Dense { assembly, .. } => assembly.balances = contact_balances(input, &assembly.contributions, springs),
            LoopSystem::Pattern { assembly, .. } => assembly.balances = contact_balances(input, assembly.contributions(), springs),
        }
    }
    let gap_views = system.gap_views(input);
    let exact_gap_remaining_work = structural_adapter::GAP_RUN_WORK_LIMIT;
    let current_states = normalized_initial_states(input)?;
    let recovery_eligible = eligible_contact_dofs(
        input.node_count,
        &input.base_restrained_dofs,
        &input.nonlinear_supports,
        &current_states,
    )
    .is_some();
    let mut recovered_path = false;
    let iterations = Vec::new();
    let final_diagnostics = policy_diagnostics(&input.convergence);
    let friction_normals = friction_normal_map(input)?;
    let derived_friction_normals = derived_friction_normal_map(input)?;
    let mut current_states = current_states;
    let groups = initial_groups(input, &mut current_states, &friction_normals, &derived_friction_normals);
    let mut loop_state = LoopState {
        iterations,
        current_states,
        final_diagnostics,
        exact_gap_remaining_work,
        groups,
        shared_dof: Vec::new(),
        seen: Vec::new(),
        fallback: None,
        clause_acted: false,
    };

    // Why: With friction, gaps or shared DOFs, the boundary alone does not identify an iteration.
    let mut correction_available = matches!(correction, ContactCorrection::RepeatedMotion)
        && loop_state.groups.is_empty()
        && (input.base_prescribed.iter().any(|(_, v)| *v != 0.0)
            || input.ground_motion.iter().any(|(_, v)| *v != 0.0))
        && input.nonlinear_supports.iter().all(|s| matches!(s.behavior,
            NonlinearSupportBehavior::OneWay { .. } | NonlinearSupportBehavior::LiftOff { .. }));

    // The fallback (DEL-04-04 REQ-015) begins within the cap and ends within its bound.
    let last_pass = loop_pass_limit(input);
    for iteration_index in 1..=last_pass {
        let mut boundary = active_boundary_grouped(
            input.node_count,
            &input.base_restrained_dofs,
            &input.base_prescribed,
            &input.ground_motion,
            &input.nonlinear_supports,
            &loop_state.current_states,
            &loop_state.groups,
        )?;
        // A friction support seeded sliding has no solved iterate yet to
        // orient or scale its bounded force. Defer convergence past this
        // first linearized iterate so the bounded +/- mu*N force is applied
        // before the loop can converge and the converged result does not
        // depend on whether sliding was seeded or reached by transition.
        // A friction support in a group takes its slip sense from its group's
        // piece (DEL-04-04), so only a support alone on its DOF defers here.
        let sliding_force_deferred = loop_state.iterations.is_empty()
            && sliding_friction_support_present(&lone_supports(input, &loop_state.groups), &loop_state.current_states);
        // Why: Repeating the same dense solve would repeat the same contact decision until the cap.
        if let LoopSystem::Dense { assembly, .. } = &mut system {
            assembly.refine_on_repeat = correction_available
                && loop_state.current_states.iter().any(|s| s.state == ActiveSetState::Inactive)
                && loop_state.iterations.iter().any(|prior| {
                    prior.active_restrained_dofs == boundary.dofs
                        && prior.active_prescribed_displacements == boundary.displacements
                });
            if assembly.refine_on_repeat {
                correction_available = false;
            }
        }
        // Why: A recurring independent boundary can contain roundoff in a physically undriven direction.
        let repeat = matches!(correction, ContactCorrection::Translation)
            && loop_state.groups.is_empty()
            && input.nonlinear_supports.iter().all(|s| matches!(s.behavior,
                NonlinearSupportBehavior::OneWay { .. } | NonlinearSupportBehavior::LiftOff { .. }))
            && loop_state.iterations.iter().any(|prior| prior.active_restrained_dofs == boundary.dofs
                && prior.active_prescribed_displacements == boundary.displacements);
        match &mut system {
            LoopSystem::Dense { assembly, .. } => assembly.repeated_contact = repeat,
            LoopSystem::Pattern { assembly, .. } => assembly.repeated_contact = repeat,
        }
        let attempted_solve = solve_iteration_with_sliding_friction_grouped(
            &system,
            input,
            &boundary,
            &loop_state.current_states,
            loop_state.iterations.last(),
            &friction_normals,
            &derived_friction_normals,
            linear_solve_mode,
            &loop_state.groups,
        );
        let sliding_solve = match attempted_solve {
            Err(error)
                if matches!(&error, NonlinearIntegrationError::Structural(error) if structural_adapter::permits_contact_seed_trial(error, system.qualified_passive_family()))
                    && iteration_index == 1
                    && recovery_eligible
                    && loop_state.current_states
                        .iter()
                        .any(|state| state.state == ActiveSetState::Inactive) =>
            {
                let pivot = error.to_string();
                let original_states = loop_state.current_states
                    .iter()
                    .map(|state| format!("{}={}", state.support_id, state.state.as_str()))
                    .collect::<Vec<_>>()
                    .join(",");
                let original_ground_dofs = boundary.dofs.clone();
                let all_active = loop_state.current_states
                    .iter()
                    .map(|state| SupportStateRecord::new(&state.support_id, ActiveSetState::Active))
                    .collect::<Vec<_>>();
                boundary = active_boundary(
                    input.node_count,
                    &input.base_restrained_dofs,
                    &input.base_prescribed,
                    &input.ground_motion,
                    &input.nonlinear_supports,
                    &all_active,
                )?;
                let trial = solve_iteration_with_sliding_friction_evidence(
                    &system,
                    input,
                    &boundary,
                    &all_active,
                    None,
                    &friction_normals,
                    &derived_friction_normals,
                    linear_solve_mode,
                )?;
                let recovery_states = all_active
                    .iter()
                    .map(|state| format!("{}={}", state.support_id, state.state.as_str()))
                    .collect::<Vec<_>>()
                    .join(",");
                loop_state.current_states = all_active;
                recovered_path = true;
                loop_state.final_diagnostics.push(SolverDiagnostic::new(
                    SolverDiagnosticCode::SingularSystem, DiagnosticSeverity::Warning, DiagnosticSource::SolverIteration,
                    format!("The first-iteration structurally rejected inactive contact seed recovered by one all-active trial in {} mode; original_singular_pivot={pivot}; original_states=[{original_states}]; original_ground_dofs={original_ground_dofs:?}; recovery_states=[{recovery_states}]; recovery_ground_dofs={:?}; authored signed boundaries, forces and stiffness preserved; successful trial counts as iteration 1; later singularity remains failure and no second recovery is permitted.", linear_solve_mode.as_str(), boundary.dofs),
                ));
                trial
            }
            result => result?,
        };
        let context = IterationContext {
            input,
            springs,
            system: &system,
            gap_views: gap_views.as_ref(),
            boundary: &boundary,
            friction_normals: &friction_normals,
            derived_friction_normals: &derived_friction_normals,
            linear_solve_mode,
        };
        if let Some(result) = complete_iteration(
            &context,
            iteration_index,
            sliding_solve,
            recovered_path,
            sliding_force_deferred,
            &mut loop_state,
            IterationExit::AtConvergenceOrCap,
        )? {
            return Ok(result);
        }
    }

    unreachable!("positive max_iterations loop must return on the capped final iteration")
}

/// RT-A5 S2 (DEL-05-02 Work `operating-case.md` §7.3; boundary fixed by RT-A3, the loop's owner):
/// what the loop holds for one solved iterate's tail, borrowed. Crate-private; it adds no meaning.
struct IterationContext<'a> {
    input: &'a NonlinearFrameSolveInput,
    springs: &'a [(usize, f64)],
    system: &'a LoopSystem,
    gap_views: Option<&'a structural_adapter::GapViews>,
    boundary: &'a BoundaryState,
    friction_normals: &'a HashMap<&'a str, f64>,
    derived_friction_normals: &'a HashMap<&'a str, &'a DerivedFrictionNormalReaction>,
    linear_solve_mode: LinearSolveMode,
}

/// RT-A5 S2: the loop's own state across iterates, as `solve_active_set_loop` held it in locals.
struct LoopState {
    iterations: Vec<NonlinearFrameIteration>,
    current_states: Vec<SupportStateRecord>,
    final_diagnostics: Vec<SolverDiagnostic>,
    exact_gap_remaining_work: usize,
    /// DEL-04-04: the groups of supports that share a DOF and their pieces; empty
    /// for a model without such a DOF, which then takes the loop's path unchanged.
    groups: Vec<shared_dof::Group>,
    /// The groups' publication for the last solved pass.
    shared_dof: Vec<SharedDofPublication>,
    /// DEL-04-04 REQ-015: the full state of each pass of this solve, kept only with
    /// groups. A loop state belongs to one solve of one case, so the record starts
    /// empty for every case.
    seen: Vec<FullState>,
    /// DEL-04-04 REQ-015: the walk, once begun (at a whole repeat, or at the cap's pass where it
    /// has not begun by then).
    fallback: Option<Fallback>,
    /// DEL-04-04 REQ-015: the fourth clause has acted at a whole repeat, so the next
    /// whole repeat begins the walk. Carried in the signature (`FullState`).
    clause_acted: bool,
}

/// DEL-04-04 REQ-015: from a whole repeat at which the fourth clause does not act, or
/// from the twelfth pass where the walk has not begun by then, the iteration changes one
/// support per pass, the least in model order
/// whose own law the solved pass breaks, with every path clause off, to the end of the
/// case.
struct Fallback {
    /// The pass at which the walk began; it is the fallback's first pass.
    entered_at: usize,
    /// What began it: a repeat, or the cap's pass reached with the walk not yet begun.
    began: FallbackBegan,
    /// The full states of the walk's passes, its first included: one seen again ends the
    /// walk as a cycle.
    seen: Vec<FullState>,
}

/// What began the walk (DEL-04-04 REQ-015); read only by its message.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum FallbackBegan {
    /// A whole repeat of the full state.
    Repeat,
    /// The cap's pass reached with the walk not yet begun: it begins there.
    Cap,
}

/// Passes allowed after the walk begins, per nonlinear support of the case: a safety
/// bound (DEL-04-04 AX-001). The least-index rule's termination is proved without a
/// count for one-sided stops each alone on its DOF; one-at-a-time moves need passes
/// of the order of the supports; the measured maximum on the ordinary lines is
/// 0.67 per support. The bound can in principle refuse a case that would end.
pub const FALLBACK_PASSES_PER_SUPPORT: usize = 4;

/// The last pass a solve may take: the cap, and for a model with a group the fallback's
/// bound beyond it (the fallback begins at the latest at the cap's pass). Read by the loop, by the
/// classifiers' non-convergence diagnostic inside the fallback, and by the product's
/// completion check, so that the three agree.
fn loop_pass_limit(input: &NonlinearFrameSolveInput) -> usize {
    if shared_dof::groups(&input.nonlinear_supports).is_empty() {
        input.convergence.max_iterations
    } else {
        input.convergence.max_iterations + FALLBACK_PASSES_PER_SUPPORT * input.nonlinear_supports.len()
    }
}

/// The walk's entry (DEL-04-04 REQ-015): at the first repeat of the whole signature
/// the walk begins at once, unless the fourth clause changes that pass, in which case
/// the iteration goes on as at the head and the walk begins at the next whole repeat.
/// This is that exception's one condition: the clause has not yet acted at a whole
/// repeat, and a simultaneous pass remains (at the cap none does, so the walk begins
/// at once). Without the exception the walk begins at every first whole repeat.
fn the_clause_may_act_first(clause_acted: bool, iteration: usize, cap: usize) -> bool {
    !clause_acted && iteration < cap
}

/// Whether the walk begins where its entry is reached (at a whole repeat, or at the cap's pass
/// with the walk not yet begun; each caller passes `true`): always, but under the crate's test
/// hook that switches the walk off.
fn enters_fallback(repeated: bool) -> bool {
    #[cfg(test)]
    if shared_dof::hooks::fallback_off() {
        return false;
    }
    repeated
}

/// Whether the pass `iteration` reaches the fallback's bound: the passes from the
/// one at which the walk began (`entered_at`) to this one, counted inclusively, reach
/// `FALLBACK_PASSES_PER_SUPPORT` per nonlinear support.
fn fallback_bound_reached(entered_at: usize, iteration: usize, supports: usize) -> bool {
    iteration + 1 - entered_at >= FALLBACK_PASSES_PER_SUPPORT * supports
}

/// How the fallback ended a case that did not settle.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum FallbackEnd {
    Cycle,
    Bound,
}

fn fallback_end_message(end: FallbackEnd, began: FallbackBegan, entered_at: usize, iteration: usize, supports: usize, active_set: &ActiveSetIteration) -> String {
    let opening = match began {
        FallbackBegan::Repeat => format!("after a repeated support state at iteration {entered_at}"),
        FallbackBegan::Cap => format!("after {entered_at} iterations without settling"),
    };
    let again = match began {
        FallbackBegan::Repeat => " again",
        FallbackBegan::Cap => "",
    };
    let changed = if active_set.changed_supports.is_empty() { "none".to_string() } else { active_set.changed_supports.join(",") };
    let states = active_set.states.iter().map(|record| format!("{}={}", record.support_id, record.state.as_str())).collect::<Vec<_>>().join(",");
    match end {
        FallbackEnd::Cycle => format!(
            "solver did not converge: {opening} it changed one support, or one group of supports that share a degree of freedom, per pass, and at iteration {iteration} a state repeated{again}, a cycle; the iteration does not settle from this starting state; active-set changed supports: {changed}; active-set states: {states}"
        ),
        FallbackEnd::Bound => format!(
            "solver did not converge: {opening} it changed one support, or one group of supports that share a degree of freedom, per pass and reached its bound of {} iterations (four per nonlinear support, {supports} supports) at iteration {iteration} without settling; another starting state may settle; active-set changed supports: {changed}; active-set states: {states}",
            FALLBACK_PASSES_PER_SUPPORT * supports
        ),
    }
}

/// The fallback's pass (DEL-04-04 REQ-015): of the changes the pass proposes, only
/// the one of least model index is kept, every other support keeping its record and
/// every other group its piece. A support alone on its DOF is ordered by its own
/// index; a group by its member whose own law the pass breaks
/// (`shared_dof::violated_member`), and it moves one piece (the path clauses are off).
fn one_change_per_pass(
    input: &NonlinearFrameSolveInput,
    prior: &[SupportStateRecord],
    groups: &[shared_dof::Group],
    step: &mut GroupStep,
    active_set: &mut ActiveSetIteration,
    displacements: &[f64],
) {
    enum Unit {
        Lone(String),
        Group(usize),
    }
    let index_of = |id: &str| input.nonlinear_supports.iter().position(|s| s.support_id == id).unwrap_or(usize::MAX);
    let prior_of = |id: &str| prior.iter().find(|r| r.support_id == id).map(|r| r.state);
    let grouped: HashSet<usize> = groups.iter().flat_map(|g| g.members.iter().copied()).collect();
    let mut units: Vec<(usize, Unit)> = Vec::new();
    for record in &active_set.states {
        let index = index_of(&record.support_id);
        if !grouped.contains(&index) && prior_of(&record.support_id) != Some(record.state) {
            units.push((index, Unit::Lone(record.support_id.clone())));
        }
    }
    for (at, (group, next)) in groups.iter().zip(&step.next).enumerate() {
        let records_changed = group.members.iter().any(|&m| {
            let id = &input.nonlinear_supports[m].support_id;
            active_set.states.iter().find(|r| &r.support_id == id).map(|r| r.state) != prior_of(id)
        });
        if next.piece != group.piece || records_changed {
            let empty = std::collections::BTreeMap::new();
            let law = shared_dof::Law { supports: &input.nonlinear_supports, ground_motion: &input.ground_motion, members: &group.members, capacity: &empty };
            units.push((shared_dof::violated_member(&law, group.piece, displacements[group.dof]), Unit::Group(at)));
        }
    }
    units.sort_by_key(|(order, _)| *order);
    let Some((_, chosen)) = units.into_iter().next() else {
        return;
    };
    let keep: HashSet<String> = match &chosen {
        Unit::Lone(id) => std::iter::once(id.clone()).collect(),
        Unit::Group(at) => groups[*at].members.iter().map(|&m| input.nonlinear_supports[m].support_id.clone()).collect(),
    };
    for record in active_set.states.iter_mut() {
        if !keep.contains(&record.support_id) {
            if let Some(prior) = prior_of(&record.support_id) {
                record.state = prior;
            }
        }
    }
    for (at, (group, next)) in groups.iter().zip(step.next.iter_mut()).enumerate() {
        if !matches!(chosen, Unit::Group(c) if c == at) {
            next.piece = group.piece;
            next.entry = group.entry;
        }
    }
    let mut changed: Vec<String> = active_set.states.iter().filter(|r| prior_of(&r.support_id) != Some(r.state)).map(|r| r.support_id.clone()).collect();
    if let Unit::Group(at) = chosen {
        if changed.is_empty() && step.next[at].piece != groups[at].piece {
            changed.push(input.nonlinear_supports[groups[at].members[0]].support_id.clone());
        }
    }
    changed.sort();
    active_set.changed_supports = changed;
    active_set.residual_norm = active_set.changed_supports.len() as f64;
    active_set.converged = false;
}

/// One full state of a pass of a solve with groups, the signature of a repeat
/// (DEL-04-04 REQ-015): every support's record, in id order; each group's piece (by
/// its bits, so that equality is exact); the sign of each sliding force applied in
/// the pass; the sign of the slip direction the pass used for each sliding friction
/// support alone on its DOF (taken from the previous iterate, and not recoverable from the
/// applied force's sign, which with a derived normal can be the same for both directions,
/// or zero); each derived normal's bearing branch (the sign of its source DOF's
/// reaction at the previous iterate; a nonlinear source's branch is its record); and
/// whether the pass took the strict-gap path. Two passes whose full states are equal are a
/// repeat.
///
/// It has two parts, each read in one place: the STATE part (records and pieces) and
/// the SENSE part (the sliding signs, the lone shoes' directions, the derived-normal
/// branches and the strict-gap path), and whether the fourth clause has acted at a whole repeat in this solve. A
/// repeat of the whole begins the walk, at once or after the clause's pass
/// (`the_clause_may_act_first`). A repeat of the state part with the senses differing is
/// not a whole repeat; there clause 4 acts
/// (`shared_dof::after_a_repeat_the_group_moves_first`). The strict-gap
/// path is in the sense part because the exact-gap scrutiny's work budget counts down
/// across passes: when it runs out a pass classifies by the ordinary path, so two
/// passes alike in everything else are not alike. In a model with a group the scrutiny
/// does not apply (`structural_adapter::scrutinize_gaps` returns before reading the budget),
/// so the path is never taken there and this member is always false.
#[derive(Debug, Clone, PartialEq, Eq)]
struct FullState {
    state: StatePart,
    senses: SensePart,
    /// Whether the fourth clause has acted at a whole repeat in this solve
    /// (`LoopState::clause_acted`): its acting changes what the next whole repeat does.
    clause_acted: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct StatePart {
    records: Vec<(String, &'static str)>,
    pieces: Vec<(usize, u8, u64, u64)>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct SensePart {
    sliding: Vec<(String, i8)>,
    directions: Vec<(String, i8)>,
    branches: Vec<(String, i8)>,
    strict_gap: bool,
}

fn sign_of(value: f64) -> i8 {
    if value > 0.0 {
        1
    } else if value < 0.0 {
        -1
    } else {
        0
    }
}

fn full_state(
    states: &[SupportStateRecord],
    groups: &[shared_dof::Group],
    applied: &[AppliedSlidingFrictionForce],
    directions: &[(String, i8)],
    previous: Option<&NonlinearFrameIteration>,
    derived_friction_normals: &HashMap<&str, &DerivedFrictionNormalReaction>,
    strict_gap: bool,
) -> FullState {
    let mut sliding: Vec<(String, i8)> = applied.iter().map(|force| (force.support_id.clone(), sign_of(force.force))).collect();
    sliding.sort();
    let mut branches: Vec<(String, i8)> = derived_friction_normals
        .iter()
        .map(|(id, source)| {
            let dof = node_dof_index(source.source_node_index, source.source_dof);
            (id.to_string(), previous.map_or(0, |iterate| sign_of(iterate.reactions[dof])))
        })
        .collect();
    branches.sort();
    FullState {
        clause_acted: false,
        senses: SensePart { sliding, directions: directions.to_vec(), branches, strict_gap },
        state: StatePart {
        records: states.iter().map(|record| (record.support_id.clone(), record.state.as_str())).collect(),
        pieces: groups
            .iter()
            .map(|group| match group.piece {
                shared_dof::Piece::Unforced => (group.dof, 0, 0, 0),
                shared_dof::Piece::Held(b) => (group.dof, 1, b.to_bits(), 0),
                shared_dof::Piece::Free(a, b) => (group.dof, 2, a.to_bits(), b.to_bits()),
            })
            .collect(),
        },
    }
}

/// RT-A5 S2: when `complete_iteration` finishes the solve.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum IterationExit {
    /// The loop: on convergence, a blocking classification, the iteration cap (a model
    /// without a group) or the walk's end (a cycle or its bound).
    AtConvergenceOrCap,
    /// After this iterate, whatever its outcome: the held-status wrapper
    /// (`solve_held_status_iteration`, `operating-case.md` §7.3) is its only caller.
    Now,
}

/// Everything the loop does with one solved iterate: gap scrutiny, trial states,
/// friction resolution, the active-set step, the converged predicate, residual
/// observation, the iteration record, and (on exit) diagnostics, result and
/// ProductCompletion receipt. Pure extraction of the loop tail (RT-A5 S2): the
/// evaluation order, mutations, `?` returns and the receipt are the loop's own.
/// `Some` is the finished solve; `None` continues the loop.
fn complete_iteration(
    ctx: &IterationContext<'_>,
    iteration_index: usize,
    mut sliding_solve: SlidingIterationSolve,
    recovered_path: bool,
    sliding_force_deferred: bool,
    state: &mut LoopState,
    exit: IterationExit,
) -> Result<Option<NonlinearFrameSolveResult>, NonlinearIntegrationError> {
    let strict_gap = structural_adapter::scrutinize_gaps(
        ctx.input,
        &ctx.system.gap_source(ctx.gap_views),
        ctx.boundary,
        &state.current_states,
        iteration_index,
        ctx.linear_solve_mode,
        &mut sliding_solve,
        &mut state.exact_gap_remaining_work,
    );
    // DEL-04-04: the supports that share a DOF are judged together on their
    // DOF's law (`shared_dof`); every other support is judged below exactly as
    // before. Without such a DOF `group_step` is `None` and the lone sets are
    // the whole sets, in their order.
    let group_evaluation = (!state.groups.is_empty()).then(|| {
        evaluate_groups(
            ctx.input,
            &state.current_states,
            &state.groups,
            &sliding_solve.reactions,
            &sliding_solve.applied_forces,
            ctx.friction_normals,
            ctx.derived_friction_normals,
        )
    });
    // DEL-04-04 REQ-015: the full state of this pass; one seen before is a repeat.
    // The fallback begins at a whole repeat (at the next one where the fourth clause acts
    // first), or at the cap's pass where it has not begun by then; inside it, one seen
    // again is a cycle.
    let mut fallback_end = None;
    let mut clause_four = false;
    // A whole repeat at which the fourth clause may act first: the walk's entry waits
    // for the clause's verdict on this pass.
    let mut awaiting_clause: Option<FullState> = None;
    if !state.groups.is_empty() {
        let now = full_state(
            &state.current_states,
            &state.groups,
            &sliding_solve.applied_forces,
            &sliding_solve.lone_directions,
            state.iterations.last(),
            ctx.derived_friction_normals,
            matches!(strict_gap, StrictGapEvidence::Qualified(_)),
        );
        let now = FullState { clause_acted: state.clause_acted, ..now };
        let repeated = state.seen.contains(&now);
        let state_part_repeated = state.seen.iter().any(|seen| seen.state == now.state);
        state.seen.push(now.clone());
        if repeated && state.fallback.is_none() {
            if the_clause_may_act_first(state.clause_acted, iteration_index, ctx.input.convergence.max_iterations) {
                awaiting_clause = Some(now.clone());
            } else if enters_fallback(true) {
                state.fallback = Some(Fallback { entered_at: iteration_index, began: FallbackBegan::Repeat, seen: Vec::new() });
            }
        }
        // Where the walk has not begun by the cap's pass, it begins there (REQ-015): a model
        // with a group is never stopped at the cap. A whole repeat at the cap's pass began
        // it above already (no simultaneous pass remains for the clause), so no repeat
        // awaits the clause here.
        if state.fallback.is_none() && awaiting_clause.is_none() && iteration_index >= ctx.input.convergence.max_iterations && enters_fallback(true) {
            state.fallback = Some(Fallback { entered_at: iteration_index, began: FallbackBegan::Cap, seen: Vec::new() });
        }
        if let Some(fallback) = state.fallback.as_mut() {
            if fallback.seen.contains(&now) {
                fallback_end = Some(FallbackEnd::Cycle);
            }
            fallback.seen.push(now);
        }
        clause_four = state_part_repeated && state.fallback.is_none();
    }
    let source_own = group_evaluation.as_ref().map(|(_, own)| own.clone()).unwrap_or_default();
    // Without a group both are borrowed: the pass does main's work, the one
    // clone of each below being the classifier input's, as on main.
    let lone = lone_supports(ctx.input, &state.groups);
    let lone_prior: Cow<'_, [SupportStateRecord]> = if state.groups.is_empty() {
        Cow::Borrowed(&state.current_states)
    } else {
        let lone_ids: HashSet<&str> = lone.iter().map(|support| support.support_id.as_str()).collect();
        Cow::Owned(
            state
                .current_states
                .iter()
                .filter(|record| lone_ids.contains(record.support_id.as_str()))
                .cloned()
                .collect(),
        )
    };
    let trial_states = build_trial_states(
        &lone,
        &ctx.input.nonlinear_supports,
        &state.current_states,
        &ctx.input.ground_motion,
        &sliding_solve.linearized.displacements,
        &sliding_solve.reactions,
        ctx.friction_normals,
        ctx.derived_friction_normals,
        &source_own,
    )?;
    let resolved_friction = resolve_sliding_friction_states(
        &lone,
        &lone_prior,
        &trial_states,
        &sliding_solve.friction_evidence,
        sliding_force_deferred,
    )?;
    // Inside the fallback the cap no longer ends the case; the fallback's own ends do,
    // so the classifiers' non-convergence diagnostic reads the fallback's last pass.
    let max_iterations = if state.fallback.is_some() {
        loop_pass_limit(ctx.input)
    } else {
        ctx.input.convergence.max_iterations
    };
    let active_set_input = ActiveSetIterationInput {
        iteration: iteration_index,
        max_iterations,
        tolerance: ctx.input.convergence.effective_tolerance(),
        supports: lone.into_owned(),
        trial_states,
        prior_states: lone_prior.into_owned(),
    };
    let mut active_set = match &strict_gap {
        StrictGapEvidence::Qualified(report) => {
            structural_adapter::exact_gap_iteration(&active_set_input, report)?
        }
        _ => evaluate_active_set_iteration_with_resolved_friction_states(
            &active_set_input,
            &resolved_friction.states,
        )?,
    };
    let mut group_step = match group_evaluation {
        Some((evaluations, _)) => Some(group_advance(ctx, &state.current_states, &state.groups, &sliding_solve, evaluations, &mut active_set, clause_four, state.fallback.is_none())),
        None => None,
    };
    // At a whole repeat where the fourth clause may act first: if it changed this pass
    // the iteration goes on as at the head, and the next whole repeat begins the walk;
    // if it could not, the walk begins at once and this pass is the walk's first.
    if let Some(repeat) = awaiting_clause.take() {
        if group_step.as_ref().is_some_and(|step| step.clause_four_acted) {
            state.clause_acted = true;
        } else if enters_fallback(true) {
            state.fallback = Some(Fallback { entered_at: iteration_index, began: FallbackBegan::Repeat, seen: vec![repeat] });
            let (evaluations, _) = evaluate_groups(
                ctx.input,
                &state.current_states,
                &state.groups,
                &sliding_solve.reactions,
                &sliding_solve.applied_forces,
                ctx.friction_normals,
                ctx.derived_friction_normals,
            );
            group_step = Some(group_advance(ctx, &state.current_states, &state.groups, &sliding_solve, evaluations, &mut active_set, false, false));
        }
    }
    if let Some(error) = group_step.as_mut().and_then(|step| step.broken.take()) {
        return Err(error);
    }
    if let Some(step) = &group_step {
        merge_group_step(&mut active_set, step, &active_set_input)?;
    }
    if state.fallback.is_some() {
        if let Some(step) = group_step.as_mut() {
            one_change_per_pass(ctx.input, &state.current_states, &state.groups, step, &mut active_set, &sliding_solve.linearized.displacements);
        }
    }
    let groups_accepted = group_step.as_ref().is_none_or(|step| step.all_accepted);
    let blocked = active_set.is_blocked();
    let converged = active_set.converged
        && groups_accepted
        && (!recovered_path || active_set.changed_supports.is_empty())
        && !blocked
        && !sliding_force_deferred
        && resolved_friction.tangential_branches_admissible
        && sliding_solve.derived_normal_branches_admissible;
    // A settled pass is accepted whatever came before it; otherwise the fallback
    // ends the case on a cycle, or at its bound.
    let supports = ctx.input.nonlinear_supports.len();
    let fallback_entered_at = state.fallback.as_ref().map(|fallback| fallback.entered_at);
    let fallback_began = state.fallback.as_ref().map(|fallback| fallback.began);
    if converged {
        fallback_end = None;
    } else if fallback_end.is_none() && fallback_entered_at.is_some_and(|at| fallback_bound_reached(at, iteration_index, supports)) {
        fallback_end = Some(FallbackEnd::Bound);
    }
    if let (Some(end), Some(at), Some(began)) = (fallback_end, fallback_entered_at, fallback_began) {
        let message = fallback_end_message(end, began, at, iteration_index, supports, &active_set);
        active_set.diagnostics.retain(|diagnostic| diagnostic.code != SolverDiagnosticCode::NonConvergence);
        active_set.diagnostics.push(SolverDiagnostic::new(SolverDiagnosticCode::NonConvergence, DiagnosticSeverity::Failure, DiagnosticSource::SolverIteration, message));
    }
    state.current_states = active_set.states.clone();
    if let Some(step) = group_step {
        state.groups = step.next;
        state.shared_dof = step.publications;
    }
    let linearized = sliding_solve.linearized;
    let reactions = sliding_solve.reactions;
    let applied_sliding_friction_forces = sliding_solve.applied_forces;
    let residuals = residual_observation(
        &linearized,
        &reactions,
        state.iterations.last(),
        active_set.residual_norm,
    );

    let iteration = NonlinearFrameIteration {
        strict_gap,
        product_equilibrium: linearized.product_equilibrium,
        contact_branches_admissible: resolved_friction.tangential_branches_admissible
            && sliding_solve.derived_normal_branches_admissible,
        structural_report: linearized.structural_report,
        iteration: iteration_index,
        active_restrained_dofs: ctx.boundary.dofs.clone(),
        active_prescribed_displacements: ctx.boundary.displacements.clone(),
        displacements: linearized.displacements,
        reactions,
        applied_sliding_friction_forces,
        residuals,
        sparse_evidence: linearized.sparse_evidence,
        active_set,
    };
    state.iterations.push(iteration);

    // The cap ends the simultaneous phase of a model without a group; a model with one
    // has begun the walk by the cap's pass, and inside it the walk's own ends apply.
    let capped = state.fallback.is_none() && iteration_index >= ctx.input.convergence.max_iterations;
    if converged || blocked || capped || fallback_end.is_some() || exit == IterationExit::Now {
        let final_iteration = state
            .iterations
            .last()
            .expect("just pushed nonlinear iteration record");
        state.final_diagnostics.extend(final_iteration.active_set.diagnostics.clone());
        // Every non-converged exit must fail loudly. The active-set
        // classifier emits its residual-based nonconvergence diagnostic
        // only when the state-change residual exceeds the tolerance, so a
        // run reaching the iteration cap with a zero residual -- e.g. a
        // sliding-seeded friction support at max_iterations == 1, whose
        // first-iterate convergence is deferred so the bounded sliding
        // force can be applied -- would otherwise return
        // converged == false without any visible diagnostic (recorded
        // corner in WORKING_ITEMS_RUN_2026-07-10_TP-PMM-P2-FRICTION-001).
        if !converged
            && !state
                .final_diagnostics
                .iter()
                .any(|diagnostic| diagnostic.code == SolverDiagnosticCode::NonConvergence)
        {
            state.final_diagnostics.push(nonconverged_exit_diagnostic(
                iteration_index,
                sliding_force_deferred,
                !sliding_solve.derived_normal_branches_admissible,
                &state.current_states,
            ));
        }
        let mut result = NonlinearFrameSolveResult {
            completion: None,
            converged,
            policy_ref: ctx.input.convergence.policy_ref.clone(),
            final_states: std::mem::take(&mut state.current_states),
            displacements: final_iteration.displacements.clone(),
            reactions: final_iteration.reactions.clone(),
            iterations: std::mem::take(&mut state.iterations),
            diagnostics: std::mem::take(&mut state.final_diagnostics),
            assumptions: assembled_loop_assumptions(),
            limitations: assembled_loop_limitations(),
            shared_dof: std::mem::take(&mut state.shared_dof),
        };
        let last = result
            .iterations
            .last()
            .expect("actual completed iteration");
        let prescribed = last
            .active_restrained_dofs
            .iter()
            .copied()
            .zip(last.active_prescribed_displacements.iter().copied())
            .collect::<Vec<_>>();
        let free_dofs = (0..ctx.input.force.len())
            .filter(|dof| !last.active_restrained_dofs.contains(dof))
            .collect();
        let mut final_force = ctx.input.force.clone();
        add_applied_forces(&mut final_force, &last.applied_sliding_friction_forces);
        result.completion = Some(Box::new(ProductCompletion {
            relative_motions: linearized.relative_motions,
            input: ctx.input.clone(),
            springs: ctx.springs.to_vec(),
            mode: ctx.linear_solve_mode,
            original_stiffness: ctx.system.stiffness(),
            final_force,
            free_dofs,
            prescribed,
            output: Box::new(result.clone()),
        }));
        return Ok(Some(result));
    }
    Ok(None)
}

/// DEL-04-04: the supports alone on their DOF, in model order; the whole set
/// when the model has no group.
fn lone_supports<'a>(input: &'a NonlinearFrameSolveInput, groups: &[shared_dof::Group]) -> Cow<'a, [NonlinearSupport]> {
    if groups.is_empty() {
        return Cow::Borrowed(&input.nonlinear_supports);
    }
    let grouped: HashSet<usize> = groups.iter().flat_map(|group| group.members.iter().copied()).collect();
    input
        .nonlinear_supports
        .iter()
        .enumerate()
        .filter(|(index, _)| !grouped.contains(index))
        .map(|(_, support)| support.clone())
        .collect::<Vec<_>>()
        .into()
}

/// Each friction member's (capacity mu*N, normal bears) for one pass. A derived
/// normal is read from `source_own` where its source is in a group, else from the
/// reported reaction at the source's DOF, by `derived_friction_normal`'s rule.
fn group_capacities(
    input: &NonlinearFrameSolveInput,
    members: &[usize],
    states: &[SupportStateRecord],
    reported: &[f64],
    friction_normals: &HashMap<&str, f64>,
    derived_friction_normals: &HashMap<&str, &DerivedFrictionNormalReaction>,
    source_own: &HashMap<String, f64>,
) -> std::collections::BTreeMap<usize, (f64, bool)> {
    let mut out = std::collections::BTreeMap::new();
    for &index in members {
        let support = &input.nonlinear_supports[index];
        if !matches!(support.behavior, NonlinearSupportBehavior::Friction) {
            continue;
        }
        let mu = support.friction_coefficient.unwrap_or(0.0);
        let entry = if let Some(&normal) = friction_normals.get(support.support_id.as_str()) {
            (if normal > 0.0 { mu * normal } else { 0.0 }, normal > 0.0)
        } else if let Some(source) = derived_friction_normals.get(support.support_id.as_str()) {
            let reaction = source_own.get(&source.source_ref).copied().unwrap_or_else(|| {
                reported.get(node_dof_index(source.source_node_index, source.source_dof)).copied().unwrap_or(0.0)
            });
            let normal = derived_friction_normal(&input.nonlinear_supports, states, source, reaction);
            (mu * normal, normal > 0.0)
        } else {
            (0.0, false)
        };
        out.insert(index, entry);
    }
    out
}

/// The capacities a start reads: an entered normal bears when positive; a derived
/// one when its one-way or lift-off source is entered active (a linear source bears).
fn start_capacities(
    input: &NonlinearFrameSolveInput,
    members: &[usize],
    states: &[SupportStateRecord],
    friction_normals: &HashMap<&str, f64>,
    derived_friction_normals: &HashMap<&str, &DerivedFrictionNormalReaction>,
) -> std::collections::BTreeMap<usize, (f64, bool)> {
    let mut out = std::collections::BTreeMap::new();
    for &index in members {
        let support = &input.nonlinear_supports[index];
        if !matches!(support.behavior, NonlinearSupportBehavior::Friction) {
            continue;
        }
        let bears = if let Some(&normal) = friction_normals.get(support.support_id.as_str()) {
            normal > 0.0
        } else if let Some(source) = derived_friction_normals.get(support.support_id.as_str()) {
            match nonlinear_normal_source(&input.nonlinear_supports, source) {
                Some((source_id, _)) => states.iter().any(|s| s.support_id == source_id && s.state == ActiveSetState::Active),
                None => true,
            }
        } else {
            false
        };
        out.insert(index, (0.0, bears));
    }
    out
}

/// The groups of a new solve, each started from the group state its entered
/// states name (`shared_dof::start_piece`), with its members' records rewritten to
/// that state. Empty, and the records untouched, for a model without a group.
fn initial_groups(
    input: &NonlinearFrameSolveInput,
    states: &mut [SupportStateRecord],
    friction_normals: &HashMap<&str, f64>,
    derived_friction_normals: &HashMap<&str, &DerivedFrictionNormalReaction>,
) -> Vec<shared_dof::Group> {
    let mut groups = Vec::new();
    for (dof, members) in shared_dof::groups(&input.nonlinear_supports) {
        let capacity = start_capacities(input, &members, states, friction_normals, derived_friction_normals);
        let law = shared_dof::Law { supports: &input.nonlinear_supports, ground_motion: &input.ground_motion, members: &members, capacity: &capacity };
        let piece = shared_dof::start_piece(&law, states);
        write_member_states(states, &input.nonlinear_supports, &shared_dof::states_for(&law, piece));
        groups.push(shared_dof::Group { dof, members, piece, start: piece, entry: None });
    }
    groups
}

fn write_member_states(states: &mut [SupportStateRecord], supports: &[NonlinearSupport], written: &[(usize, ActiveSetState)]) {
    for &(index, state) in written {
        if let Some(record) = states.iter_mut().find(|record| record.support_id == supports[index].support_id) {
            record.state = state;
        }
    }
}

/// One group's evaluation of a solved pass.
struct GroupEvaluation {
    capacity: std::collections::BTreeMap<usize, (f64, bool)>,
    publication: SharedDofPublication,
}

/// Every group's capacities and publication for a solved pass, in two rounds so
/// that a derived normal whose source is in another group reads that source's own
/// force; and those own forces by support id.
#[allow(clippy::too_many_arguments)]
fn evaluate_groups(
    input: &NonlinearFrameSolveInput,
    states: &[SupportStateRecord],
    groups: &[shared_dof::Group],
    reported: &[f64],
    applied: &[AppliedSlidingFrictionForce],
    friction_normals: &HashMap<&str, f64>,
    derived_friction_normals: &HashMap<&str, &DerivedFrictionNormalReaction>,
) -> (Vec<GroupEvaluation>, HashMap<String, f64>) {
    let mut source_own: HashMap<String, f64> = HashMap::new();
    let mut evaluations: Vec<GroupEvaluation> = Vec::new();
    // A derived normal whose source is in a group reads that source's force and
    // state from the allocation (round 2 reads round 1's), never a second rule.
    let mut labels: Vec<SupportStateRecord> = states.to_vec();
    for _round in 0..2 {
        evaluations = groups
            .iter()
            .map(|group| {
                let capacity = group_capacities(input, &group.members, &labels, reported, friction_normals, derived_friction_normals, &source_own);
                let law = shared_dof::Law { supports: &input.nonlinear_supports, ground_motion: &input.ground_motion, members: &group.members, capacity: &capacity };
                let publication = shared_dof::write_back(&law, group.piece, group.dof, reported[group.dof], applied);
                GroupEvaluation { capacity, publication }
            })
            .collect::<Vec<_>>();
        source_own = evaluations
            .iter()
            .flat_map(|evaluation| evaluation.publication.shares.iter())
            .filter(|share| input.derived_friction_normal_reactions.iter().any(|d| d.source_ref == share.support_id))
            .map(|share| (share.support_id.clone(), share.own_force))
            .collect();
        for share in evaluations.iter().flat_map(|evaluation| evaluation.publication.shares.iter()) {
            if let Some(record) = labels.iter_mut().find(|record| record.support_id == share.support_id) {
                record.state = share.state;
            }
        }
    }
    (evaluations, source_own)
}

/// What the groups do with a solved pass.
struct GroupStep {
    next: Vec<shared_dof::Group>,
    all_accepted: bool,
    /// The fourth clause changed this pass (DEL-04-04 REQ-015): the walk's entry reads it.
    clause_four_acted: bool,
    member_states: Vec<SupportStateRecord>,
    changed: Vec<String>,
    publications: Vec<SharedDofPublication>,
    /// The construction check failed on a group of this pass ([`shared_dof::Judgment::Broken`]).
    broken: Option<NonlinearIntegrationError>,
}

/// DEL-04-04: each group's acceptance of the solved piece by its own law and,
/// where it does not accept, the next piece; the members' next records. Runs after
/// the supports alone on their DOF are classified (`active_set`), because clause 2's
/// narrowing reads whether any support outside the group changed in the pass: one
/// alone on its DOF, or one in another group (that group's piece moved); clause 4
/// reads whether one alone on its DOF changed, and may keep their states for this
/// pass. `paths` is false inside the walk, however it began, where every path
/// clause is off; `repeated` is clause 4's trigger, a repeat of the full state's
/// state part outside the walk.
#[allow(clippy::too_many_arguments)]
fn group_advance(
    ctx: &IterationContext<'_>,
    states: &[SupportStateRecord],
    groups: &[shared_dof::Group],
    solved: &SlidingIterationSolve,
    evaluations: Vec<GroupEvaluation>,
    active_set: &mut ActiveSetIteration,
    repeated: bool,
    paths: bool,
) -> GroupStep {
    let input = ctx.input;
    let displacements = &solved.linearized.displacements;
    let lone_changed = !active_set.changed_supports.is_empty();
    let mut proposals = Vec::with_capacity(groups.len());
    let mut all_accepted = true;
    let mut broken: Option<NonlinearIntegrationError> = None;
    let case_tolerance = shared_dof::case_tolerance(&input.force, &solved.reactions, &ctx.boundary.dofs, groups.iter().zip(&evaluations).map(|(group, evaluation)| (group.dof, &evaluation.capacity)));
    for (group, evaluation) in groups.iter().zip(&evaluations) {
        let law = shared_dof::Law { supports: &input.nonlinear_supports, ground_motion: &input.ground_motion, members: &group.members, capacity: &evaluation.capacity };
        let (u, total) = (displacements[group.dof], solved.reactions[group.dof]);
        // The piece is judged by its own law. A pass whose applied sliding forces are
        // not the law's for the state it would publish does not converge, but it is no
        // evidence against the piece: the force was formed from the records at the
        // start of the pass (a derived normal's source may change in it), and the next
        // pass applies the force the state implies (DEL-04-04, own force).
        let judgment = shared_dof::judge(&law, group.piece, u, &evaluation.publication);
        if judgment == shared_dof::Judgment::Broken && broken.is_none() {
            broken = Some(NonlinearIntegrationError::SharedDofConstruction {
                global_dof: group.dof,
                support_ids: group.members.iter().map(|&i| input.nonlinear_supports[i].support_id.clone()).collect(),
                sum: evaluation.publication.shares.iter().map(|share| share.own_force).sum(),
                total: evaluation.publication.total_reaction,
            });
        }
        let accepted = judgment == shared_dof::Judgment::Accepted;
        let forces_lawful = shared_dof::sliding_forces_applied(&law, group.piece, group.dof, &solved.applied_forces, case_tolerance);
        // The transition reads the remainder the judgment read (a held piece's), never a
        // second computation of the group's forces.
        let remainder = match group.piece {
            shared_dof::Piece::Held(b) => shared_dof::held_remainder(&law, b, &evaluation.publication),
            _ => total,
        };
        let (piece, entry) = if accepted { (group.piece, group.entry) } else { shared_dof::next_piece(&law, group.piece, group.entry, u, remainder, paths) };
        // The separation test's "absent" transition: back to the start every pass.
        #[cfg(test)]
        let (piece, entry) = if !accepted && shared_dof::hooks::wrong() == shared_dof::hooks::Wrong::Absent { (group.start, None) } else { (piece, entry) };
        all_accepted &= accepted && forces_lawful;
        proposals.push((accepted, piece, entry));
    }
    // Clause 2's narrowing: "changed no support outside the group" (REQ-015), a
    // support alone on its DOF or another group whose piece moved in this pass.
    let moved: Vec<bool> = groups.iter().zip(&proposals).map(|(group, (_, piece, _))| *piece != group.piece).collect();
    for (index, (group, (_, piece, entry))) in groups.iter().zip(proposals.iter_mut()).enumerate() {
        if *piece != group.piece {
            let outside_changed = lone_changed || moved.iter().enumerate().any(|(other, m)| other != index && *m);
            *entry = shared_dof::narrowed_entry(*entry, outside_changed);
        }
    }
    // Clause 4: after a repeat of the state part, a group that moves moves and the
    // supports outside every group keep their states for this pass.
    let a_group_moves = groups
        .iter()
        .zip(&proposals)
        .any(|(group, (_, piece, _))| group.piece != shared_dof::Piece::Unforced && *piece != group.piece);
    let clause_four_acted = shared_dof::after_a_repeat_the_group_moves_first(repeated, a_group_moves, lone_changed);
    if clause_four_acted {
        for record in active_set.states.iter_mut() {
            if let Some(prior) = states.iter().find(|p| p.support_id == record.support_id) {
                record.state = prior.state;
            }
        }
        active_set.changed_supports.clear();
    }
    // The members' next records. A derived normal bears next pass as its source's
    // next record says (the transcription forms the force from that record).
    let mut next_records: Vec<SupportStateRecord> = states.to_vec();
    for record in &active_set.states {
        if let Some(r) = next_records.iter_mut().find(|r| r.support_id == record.support_id) {
            r.state = record.state;
        }
    }
    let mut step = GroupStep {
        next: Vec::with_capacity(groups.len()),
        all_accepted,
        clause_four_acted,
        member_states: Vec::new(),
        changed: Vec::new(),
        publications: Vec::with_capacity(groups.len()),
        broken,
    };
    for ((group, evaluation), (accepted, piece, entry)) in groups.iter().zip(evaluations).zip(proposals) {
        let bears = start_capacities(input, &group.members, &next_records, ctx.friction_normals, ctx.derived_friction_normals);
        let labelling: std::collections::BTreeMap<usize, (f64, bool)> = bears
            .iter()
            .map(|(index, (_, bears))| (*index, (evaluation.capacity.get(index).map_or(0.0, |(c, _)| *c), *bears)))
            .collect();
        let law = shared_dof::Law { supports: &input.nonlinear_supports, ground_motion: &input.ground_motion, members: &group.members, capacity: &labelling };
        // On an accepted pass the records are the allocation's (`shared_dof::write_back`),
        // the one decision of which support holds, its force and its state; on a pass
        // that moves the group they are the next piece's provisional records.
        let records: Vec<(usize, ActiveSetState)> = if accepted {
            group.members.iter().copied().zip(evaluation.publication.shares.iter().map(|share| share.state)).collect()
        } else {
            shared_dof::states_for(&law, piece)
        };
        for (index, state) in records {
            let id = &input.nonlinear_supports[index].support_id;
            let prior = states.iter().find(|record| &record.support_id == id).map(|record| record.state);
            if !accepted || prior != Some(state) {
                step.changed.push(id.clone());
            }
            step.member_states.push(SupportStateRecord::new(id.clone(), state));
        }
        step.next.push(shared_dof::Group { dof: group.dof, members: group.members.clone(), piece, start: group.start, entry });
        step.publications.push(evaluation.publication);
    }
    step
}

/// Merges the groups' records and changes into the classifier's iteration for the
/// supports alone on their DOF, with the convergence diagnostic of the merged count.
fn merge_group_step(
    active_set: &mut ActiveSetIteration,
    step: &GroupStep,
    input: &ActiveSetIterationInput,
) -> Result<(), NonlinearIntegrationError> {
    active_set.states.extend(step.member_states.iter().cloned());
    active_set.states.sort_by(|left, right| left.support_id.cmp(&right.support_id));
    let mut changed = active_set.changed_supports.clone();
    changed.extend(step.changed.iter().cloned());
    changed.sort();
    changed.dedup();
    active_set.changed_supports = changed;
    active_set.residual_norm = active_set.changed_supports.len() as f64;
    active_set.converged = active_set.residual_norm <= input.tolerance && step.all_accepted;
    active_set.diagnostics.retain(|diagnostic| diagnostic.code != SolverDiagnosticCode::NonConvergence);
    let diagnostic = open_pipe_stress_solver_diagnostics::convergence_diagnostic(
        input.iteration,
        input.max_iterations,
        if step.all_accepted { active_set.residual_norm } else { active_set.residual_norm.max(1.0) },
        input.tolerance,
    )
    .map_err(|error| NonlinearIntegrationError::InvalidInput { detail: format!("shared-DOF count diagnostic: {error}") })?;
    if let Some(mut diagnostic) = diagnostic {
        let changed = if active_set.changed_supports.is_empty() { "none".to_string() } else { active_set.changed_supports.join(",") };
        let states = active_set.states.iter().map(|record| format!("{}={}", record.support_id, record.state.as_str())).collect::<Vec<_>>().join(",");
        diagnostic.message = format!("{}; active-set changed supports: {changed}; active-set states: {states}", diagnostic.message);
        if !active_set.changed_supports.is_empty() {
            diagnostic.affected_ref = Some(format!("active-set:{changed}"));
        }
        active_set.diagnostics.push(diagnostic);
    }
    Ok(())
}

/// The product's final re-check of the groups: each group's piece is read from
/// the final pass's boundary; its law must accept it, its members' records must be
/// those the law writes for it, and the published shares those of the result.
/// `(groups, holds, source own forces)`.
fn recheck_groups(
    input: &NonlinearFrameSolveInput,
    solve: &NonlinearFrameSolveResult,
    last: &NonlinearFrameIteration,
    friction_normals: &HashMap<&str, f64>,
    derived_friction_normals: &HashMap<&str, &DerivedFrictionNormalReaction>,
) -> (Vec<shared_dof::Group>, bool, HashMap<String, f64>) {
    let listed = shared_dof::groups(&input.nonlinear_supports);
    if listed.is_empty() {
        return (Vec::new(), solve.shared_dof.is_empty(), HashMap::new());
    }
    let mut groups = Vec::new();
    for (dof, members) in listed {
        let piece = match last.active_restrained_dofs.iter().position(|d| *d == dof) {
            Some(at) => shared_dof::Piece::Held(last.active_prescribed_displacements[at]),
            None => shared_dof::Piece::Free(f64::NAN, f64::NAN),
        };
        groups.push(shared_dof::Group { dof, members, piece, start: piece, entry: None });
    }
    // A free piece is the one that contains the final displacement.
    let (evaluations, _) = evaluate_groups(input, &solve.final_states, &groups, &solve.reactions, &last.applied_sliding_friction_forces, friction_normals, derived_friction_normals);
    for (group, evaluation) in groups.iter_mut().zip(&evaluations) {
        if matches!(group.piece, shared_dof::Piece::Free(..)) {
            let law = shared_dof::Law { supports: &input.nonlinear_supports, ground_motion: &input.ground_motion, members: &group.members, capacity: &evaluation.capacity };
            group.piece = shared_dof::locate(&law, solve.displacements[group.dof]);
        }
    }
    let (evaluations, source_own) = evaluate_groups(input, &solve.final_states, &groups, &solve.reactions, &last.applied_sliding_friction_forces, friction_normals, derived_friction_normals);
    let mut holds = evaluations.len() == solve.shared_dof.len();
    let case_tolerance = shared_dof::case_tolerance(&input.force, &solve.reactions, &last.active_restrained_dofs, groups.iter().zip(&evaluations).map(|(group, evaluation)| (group.dof, &evaluation.capacity)));
    for ((group, evaluation), published) in groups.iter().zip(&evaluations).zip(&solve.shared_dof) {
        let law = shared_dof::Law { supports: &input.nonlinear_supports, ground_motion: &input.ground_motion, members: &group.members, capacity: &evaluation.capacity };
        holds &= law.pieces().contains(&group.piece)
            && shared_dof::accepts(&law, group.piece, solve.displacements[group.dof], &evaluation.publication)
            && shared_dof::sliding_forces_applied(&law, group.piece, group.dof, &last.applied_sliding_friction_forces, case_tolerance)
            && evaluation.publication == *published
            && evaluation.publication.shares.iter().all(|share| {
                solve.final_states.iter().find(|record| record.support_id == share.support_id).is_some_and(|record| record.state == share.state)
            });
    }
    (groups, holds, source_own)
}

/// DEL-04-04: whether every group held in the final pass publishes shares that sum to its
/// total reaction, within the rounding of their own formation (the construction check's
/// balance, [`shared_dof::shares_balance`]). The product reads it only to name why a
/// rejected recheck failed; it decides nothing.
pub fn published_shares_sum_to_totals(solve: &NonlinearFrameSolveResult) -> bool {
    let Some(last) = solve.iterations.last() else {
        return true;
    };
    solve.shared_dof.iter().all(|publication| match last.active_restrained_dofs.iter().position(|dof| *dof == publication.global_dof) {
        Some(at) => shared_dof::shares_balance(shared_dof::Piece::Held(last.active_prescribed_displacements[at]), publication),
        None => true,
    })
}

/// Product qualification requires zero classified state changes in addition to
/// the actual retained-boundary equilibrium report. Generic count tolerances
/// and convergence policies are not changed by this product-only check.
pub fn product_selected_state_is_qualified(
    input: &NonlinearFrameSolveInput,
    springs: &[(usize, f64)],
    solve: &NonlinearFrameSolveResult,
) -> Result<bool, NonlinearIntegrationError> {
    if !product_completion_matches_source(input, springs, solve)? {
        return Ok(false);
    }
    product_selected_state_conditions(input, solve)
}

/// Source-bound computational inspection only. Exact gap/recovery qualification
/// remains unavailable; this function cannot be used as a Current predicate.
/// Every iteration must be an actual ordinary Unsupported gap response, with
/// unchanged producer receipt, final original-system equations and contact state.
pub fn product_unsupported_gap_state_is_inspectable(
    input: &NonlinearFrameSolveInput,
    springs: &[(usize, f64)],
    solve: &NonlinearFrameSolveResult,
) -> Result<bool, NonlinearIntegrationError> {
    if !product_completion_matches_source(input, springs, solve)? {
        return Ok(false);
    }
    product_unsupported_gap_inspection_conditions(input, solve)
}

// One source/receipt binding implementation for qualification and inspection.
fn product_completion_matches_source(
    input: &NonlinearFrameSolveInput,
    springs: &[(usize, f64)],
    solve: &NonlinearFrameSolveResult,
) -> Result<bool, NonlinearIntegrationError> {
    validate_input(input)?;
    let Some(receipt) = &solve.completion else {
        return Ok(false);
    };
    // Ordered spring equality preserves the actual floating-point assembly
    // order, not just physical equivalence of an unordered set.
    if receipt.input != *input || receipt.springs.as_slice() != springs {
        return Ok(false);
    }
    let recorded = &receipt.output;
    if recorded.completion.is_some()
        || recorded.converged != solve.converged
        || recorded.policy_ref != solve.policy_ref
        || recorded.final_states != solve.final_states
        || recorded.displacements != solve.displacements
        || recorded.reactions != solve.reactions
        || recorded.iterations != solve.iterations
        || recorded.diagnostics != solve.diagnostics
        || recorded.assumptions != solve.assumptions
        || recorded.limitations != solve.limitations
        || recorded.shared_dof != solve.shared_dof
    {
        return Ok(false);
    }
    let Some(last) = solve.iterations.last() else {
        return Ok(false);
    };
    let expected = &receipt.free_dofs;
    if last.structural_report.policy != open_pipe_stress_frame_kernel::structural::POLICY
        || last.product_equilibrium.policy != product_equilibrium::POLICY
        || last.sparse_evidence.solver_mode != receipt.mode
        || last
            .structural_report
            .residual_rows
            .iter()
            .map(|r| r.global_dof)
            .collect::<Vec<_>>()
            != *expected
        || last
            .product_equilibrium
            .rows
            .iter()
            .map(|r| r.global_dof)
            .collect::<Vec<_>>()
            != *expected
        || last
            .product_equilibrium
            .work_rows
            .iter()
            .map(|r| r.global_dof)
            .collect::<Vec<_>>()
            != *expected
    {
        return Ok(false);
    }
    let actual_prescribed = last
        .active_restrained_dofs
        .iter()
        .copied()
        .zip(last.active_prescribed_displacements.iter().copied())
        .collect::<Vec<_>>();
    let mut actual_force = input.force.clone();
    add_applied_forces(&mut actual_force, &last.applied_sliding_friction_forces);
    if actual_prescribed != receipt.prescribed
        || actual_force != receipt.final_force
        || receipt.original_stiffness.dimension() != input.force.len()
    {
        return Ok(false);
    }
    Ok(true)
}

// Independent contact/selected-state conditions remain testable separately:
// receipt rejection alone is not evidence that a contact-law mutation is caught.
fn product_selected_state_conditions(
    input: &NonlinearFrameSolveInput,
    solve: &NonlinearFrameSolveResult,
) -> Result<bool, NonlinearIntegrationError> {
    product_final_state_conditions(input, solve, false)
}

fn product_unsupported_gap_inspection_conditions(
    input: &NonlinearFrameSolveInput,
    solve: &NonlinearFrameSolveResult,
) -> Result<bool, NonlinearIntegrationError> {
    if solve.iterations.is_empty()
        || solve.iterations.len() > loop_pass_limit(input)
        || solve.is_blocked()
        || !solve.iterations.iter().enumerate().all(|(index, iteration)| {
            iteration.iteration == index + 1
                && matches!(&iteration.strict_gap, StrictGapEvidence::Unsupported { reason, .. } if !reason.is_empty())
        })
    {
        return Ok(false);
    }
    product_final_state_conditions(input, solve, true)
}

// Strict qualification uses exact decisions whenever applicable. The narrowly
// selected inspection branch uses the ordinary returned-state classifier only;
// it does not claim exact contact signs from projected/binary64 coordinates.
fn product_final_state_conditions(
    input: &NonlinearFrameSolveInput,
    solve: &NonlinearFrameSolveResult,
    ordinary_gap_inspection: bool,
) -> Result<bool, NonlinearIntegrationError> {
    validate_input(input)?;
    let Some(last) = solve.iterations.last() else {
        return Ok(false);
    };
    let expected = input.node_count * DOF_PER_NODE;
    if solve.displacements.len() != expected
        || solve.reactions.len() != expected
        || solve
            .displacements
            .iter()
            .chain(&solve.reactions)
            .any(|value| !value.is_finite())
    {
        return Ok(false);
    }
    let has_gap = input
        .nonlinear_supports
        .iter()
        .any(|s| matches!(s.behavior, NonlinearSupportBehavior::Gap { .. }));
    if ordinary_gap_inspection && !has_gap {
        return Ok(false);
    }
    if !ordinary_gap_inspection && has_gap
        && solve
            .iterations
            .iter()
            .any(|iteration| !matches!(iteration.strict_gap, StrictGapEvidence::Qualified(_)))
    {
        return Ok(false);
    }
    let exact_gap = match &last.strict_gap {
        StrictGapEvidence::Qualified(report) => Some(report),
        StrictGapEvidence::Unsupported { .. } if ordinary_gap_inspection => None,
        StrictGapEvidence::Unsupported { .. } => return Ok(false),
        StrictGapEvidence::NotApplicable if has_gap => return Ok(false),
        StrictGapEvidence::NotApplicable => None,
    };
    let normals = friction_normal_map(input)?;
    let derived = derived_friction_normal_map(input)?;
    // DEL-04-04: the supports that share a DOF are re-checked by their group's
    // law; without such a DOF `groups` is empty and this check is unchanged.
    let (groups, groups_hold, source_own) = recheck_groups(input, solve, last, &normals, &derived);
    let boundary = active_boundary_grouped(
        input.node_count,
        &input.base_restrained_dofs,
        &input.base_prescribed,
        &input.ground_motion,
        &input.nonlinear_supports,
        &solve.final_states,
        &groups,
    )?;
    let trials = build_trial_states(
        &input.nonlinear_supports,
        &input.nonlinear_supports,
        &solve.final_states,
        &input.ground_motion,
        &solve.displacements,
        &solve.reactions,
        &normals,
        &derived,
        &source_own,
    )?;
    let grouped: HashSet<usize> = groups.iter().flat_map(|group| group.members.iter().copied()).collect();
    for (index, support) in input.nonlinear_supports.iter().enumerate() {
        if !grouped.is_empty() && grouped.contains(&index) {
            continue;
        }
        if !ordinary_gap_inspection && matches!(support.behavior, NonlinearSupportBehavior::Gap { .. }) {
            let Some(report) = exact_gap else {
                return Ok(false);
            };
            let matches = report
                .decisions
                .iter()
                .filter(|d| d.support_id == support.support_id)
                .collect::<Vec<_>>();
            if matches.len() != 1
                || solve
                    .final_states
                    .iter()
                    .find(|s| s.support_id == support.support_id)
                    .map(|s| s.state)
                    != Some(matches[0].state)
                || matches[0].prior != matches[0].state
            {
                return Ok(false);
            }
            continue;
        }
        if !matches!(support.behavior, NonlinearSupportBehavior::Friction) {
            let state = solve
                .final_states
                .iter()
                .find(|s| s.support_id == support.support_id)
                .map(|s| s.state);
            let trial = trials
                .iter()
                .find(|t| t.support_id == support.support_id)
                .ok_or_else(|| NonlinearIntegrationError::InvalidInput {
                    detail: "missing final contact trial".into(),
                })?;
            if Some(open_pipe_stress_nonlinear_supports::classify_support_state(
                support, trial, state,
            )?) != state
            {
                return Ok(false);
            }
        }
    }
    Ok(solve.converged
        && groups_hold
        && last.contact_branches_admissible
        && last.active_set.changed_supports.is_empty()
        && last.active_set.residual_norm == 0.0
        && last.product_equilibrium.policy == product_equilibrium::POLICY
        && last.product_equilibrium.passed
        && (exact_gap.is_some()
            || last.product_equilibrium.rows == last.structural_report.residual_rows)
        && last.structural_report.contribution_audit_performed
        && last.active_set.states == solve.final_states
        && last
            .structural_report
            .residual_rows
            .iter()
            .all(|r| r.passed)
        && boundary.dofs == last.active_restrained_dofs
        && boundary.displacements == last.active_prescribed_displacements
        && solve.displacements == last.displacements
        && solve.reactions == last.reactions)
}

pub fn assembled_loop_assumptions() -> Vec<String> {
    vec![
        "Active nonlinear support states are represented as prescribed frame DOFs in the current linearized iteration.".to_string(),
        "The governed assembled-loop convergence residual is the nonlinear-support classifier state-change count; force/displacement/work residual axes are reported for callers to bind to explicit evidence policies.".to_string(),
        "Friction support normal reactions are either explicit input evidence or derived from the same linearized iterate through a named support-normal DOF supplied by the caller.".to_string(),
        "A friction support remains sliding only when its current post-force contact, motion, applied-force, and reported-force evidence is admissible; an inconsistent trial returns to the exact sticking candidate on the next iteration.".to_string(),
        "A support classified sliding applies a bounded +/- mu*N tangential force opposing the observed motion, using the current iterate's normal-reaction evidence; a sliding state seeded before any solved iterate has one explicit nonconvergent warm-start iteration so the bounded force is tried without treating the seed as physical history.".to_string(),
        "Objective connectors and their tie rods are assembled beside frame elements in every linearized iteration; their reference loads and joint pressure terms are fixed terms of the caller's force.".to_string(),
        "Explicit curved-bend macro-element global stiffness slots supplied by the caller are assembled beside frame elements in every linearized iteration.".to_string(),
    ]
}

pub fn assembled_loop_limitations() -> Vec<String> {
    vec![
        "DEC-053 sparse interactive mode uses direct reduced profile-entry sparse solves as the default linearized active-set path; dense scrutiny remains an explicit parity/review mode.".to_string(),
        "Sparse timing, allocator/RSS memory, hardware normalization, true condition-number, and CI evidence are observational R4 closure evidence, not release-performance thresholds.".to_string(),
        "DEC-046 threshold authority exists only where callers supply explicit controls and policy references; unmeasured classes and broader release/external thresholds remain out of scope.".to_string(),
        "Curved-bend macro-elements consume caller-supplied stiffness values only; pressure-thrust load generation, vendor defaults, and compliance checks are outside this loop.".to_string(),
        "The bounded sliding friction force is a same-iterate affine Coulomb coupling, not a path-dependent or load-step friction history model; its magnitude is not itself a convergence residual axis.".to_string(),
    ]
}

/// Crate-constant component identity of the assembled active-set loop, for
/// producer-path metadata binding (R14 W1 T1). Derived from the crate
/// manifest, never hardcoded by consumers.
pub fn assembled_loop_component_name() -> &'static str {
    env!("CARGO_PKG_NAME")
}

/// Crate-constant component version of the assembled active-set loop. See
/// [`assembled_loop_component_name`].
pub fn assembled_loop_component_version() -> &'static str {
    env!("CARGO_PKG_VERSION")
}

#[derive(Debug, Clone, PartialEq)]
struct BoundaryState {
    dofs: Vec<usize>,
    displacements: DenseVector,
}

#[derive(Debug, Clone, PartialEq)]
struct LinearizedSolve {
    relative_motions: Option<Vec<[f64; ELEMENT_DOF]>>,
    product_equilibrium: product_equilibrium::ProductEquilibriumReport,
    structural_report: StructuralReport,
    displacements: DenseVector,
    reactions: DenseVector,
    max_abs_free_dof_force_residual: f64,
    max_abs_free_dof_moment_residual: f64,
    max_abs_free_dof_work_residual: f64,
    sparse_evidence: SparseLinearSolveEvidence,
}

fn validate_input(input: &NonlinearFrameSolveInput) -> Result<(), NonlinearIntegrationError> {
    // Reapply constructor checks at the execution boundary: fields are public.
    ConvergenceControl::new(
        input.convergence.policy_ref.clone(),
        input.convergence.policy_status,
        input.convergence.residual_tolerance,
        input.convergence.absolute_residual_floor,
        input.convergence.max_iterations,
    )?;
    if input.node_count == 0 {
        return Err(NonlinearIntegrationError::InvalidInput {
            detail: "node_count must be positive".to_string(),
        });
    }
    // R-4 §3.7 S6: each connector is a validated kernel object (its law,
    // definiteness and tie rods are checked at construction); its nodes must
    // lie in the model, which the assembly also checks.
    for (index, connector) in input.connectors.iter().enumerate() {
        for node in [connector.node_i().index, connector.node_j().index] {
            if node >= input.node_count {
                return Err(NonlinearIntegrationError::InvalidInput {
                    detail: format!(
                        "objective connector {index} names node index {node}, outside the model's {} node(s)",
                        input.node_count
                    ),
                });
            }
        }
    }
    let expected_dofs = input.node_count * DOF_PER_NODE;
    if input.force.len() != expected_dofs {
        return Err(NonlinearIntegrationError::InvalidInput {
            detail: format!(
                "force vector length must be {expected_dofs} for {} node(s), got {}",
                input.node_count,
                input.force.len()
            ),
        });
    }
    for &value in &input.force {
        validate_finite("force", value)?;
    }
    for &dof in &input.base_restrained_dofs {
        if dof >= expected_dofs {
            return Err(NonlinearIntegrationError::InvalidInput {
                detail: format!(
                    "base restrained DOF {dof} is outside total DOF count {expected_dofs}"
                ),
            });
        }
    }
    let mut prescribed_dofs = HashSet::new();
    for &(dof, value) in &input.base_prescribed {
        if !input.base_restrained_dofs.contains(&dof) {
            return Err(NonlinearIntegrationError::InvalidInput {
                detail: format!("base prescribed DOF {dof} is not a base restrained DOF"),
            });
        }
        if !prescribed_dofs.insert(dof) {
            return Err(NonlinearIntegrationError::InvalidInput {
                detail: format!("base prescribed DOF {dof} is repeated"),
            });
        }
        validate_finite("base prescribed displacement", value)?;
    }
    let mut support_ids = HashSet::new();
    for support in &input.nonlinear_supports {
        if !support_ids.insert(support.support_id.as_str()) {
            return Err(NonlinearIntegrationError::InvalidInput {
                detail: format!("duplicate nonlinear support ID {}", support.support_id),
            });
        }
        if support.node_index >= input.node_count {
            return Err(NonlinearIntegrationError::InvalidInput {
                detail: format!(
                    "nonlinear support {} node index {} is outside node count {}",
                    support.support_id, support.node_index, input.node_count
                ),
            });
        }
    }
    let mut grounds = HashSet::new();
    for (support_id, value) in &input.ground_motion {
        let Some(support) = input.nonlinear_supports.iter().find(|s| &s.support_id == support_id) else {
            return Err(NonlinearIntegrationError::InvalidInput {
                detail: format!("ground motion names unknown nonlinear support {support_id}"),
            });
        };
        if !grounds.insert(support_id.as_str()) {
            return Err(NonlinearIntegrationError::InvalidInput {
                detail: format!("ground motion of nonlinear support {support_id} is repeated"),
            });
        }
        validate_finite("ground motion", *value)?;
        if let (NonlinearSupportBehavior::Gap { closes_when }, Some(clearance)) = (support.behavior, support.gap) {
            if exact_gap_closing_position(clearance, gap_sense(closes_when), *value).is_none() {
                return Err(NonlinearIntegrationError::InvalidInput {
                    detail: format!(
                        "gap {support_id}: the closing position c + sigma*g_s is not finite and exact in binary64"
                    ),
                });
            }
        }
    }
    for element in &input.curved_bend_elements {
        for node_index in [element.node_i, element.node_j] {
            if node_index >= input.node_count {
                return Err(NonlinearIntegrationError::InvalidInput {
                    detail: format!(
                        "curved-bend macro-element {} node index {node_index} is outside node count {}",
                        element.element_id, input.node_count
                    ),
                });
            }
        }
    }
    Ok(())
}

/// Scatter-add the explicit curved-bend macro-element global stiffness beside
/// the frame assembly for every linearized iteration.
fn add_curved_bend_stiffness_contributions(
    stiffness: &mut DenseMatrix,
    curved_bend_elements: &[CurvedBendStiffnessElement],
) {
    for element in curved_bend_elements {
        let mut dof_map = [0usize; ELEMENT_DOF];
        for local in 0..DOF_PER_NODE {
            dof_map[local] = element.node_i * DOF_PER_NODE + local;
            dof_map[DOF_PER_NODE + local] = element.node_j * DOF_PER_NODE + local;
        }
        for (local_row, &global_row) in dof_map.iter().enumerate() {
            for (local_col, &global_col) in dof_map.iter().enumerate() {
                stiffness[global_row][global_col] += element.global_stiffness[local_row][local_col];
            }
        }
    }
}

fn sliding_friction_support_present(
    supports: &[NonlinearSupport],
    states: &[SupportStateRecord],
) -> bool {
    let state_map = states
        .iter()
        .map(|state| (state.support_id.as_str(), state.state))
        .collect::<HashMap<_, _>>();
    supports.iter().any(|support| {
        matches!(support.behavior, NonlinearSupportBehavior::Friction)
            && state_map.get(support.support_id.as_str()).copied() == Some(ActiveSetState::Sliding)
    })
}

#[derive(Debug, Clone, Copy)]
enum SlidingNormalSource {
    Explicit(f64),
    /// `bearing_sense` is `Some(s)` when the source is a one-way or lift-off
    /// support (DEL-04-04 REQ-012): its normal is s·R on the branch s. `None`
    /// preserves the existing branch selected from the previous reaction for
    /// every other source.
    Derived { source_global_dof: usize, bearing_sense: Option<f64> },
}

#[derive(Debug, Clone)]
struct SlidingFrictionCandidate {
    support_id: String,
    global_dof: usize,
    direction: f64,
    coefficient: f64,
    normal_source: SlidingNormalSource,
}

struct SlidingIterationSolve {
    linearized: LinearizedSolve,
    reactions: DenseVector,
    applied_forces: Vec<AppliedSlidingFrictionForce>,
    /// The sign of the slip direction this pass used for each sliding friction support
    /// alone on its DOF that formed a force candidate, in id order (DEL-04-04 REQ-015's
    /// full state).
    lone_directions: Vec<(String, i8)>,
    friction_evidence: Vec<SlidingFrictionEvidence>,
    derived_normal_branches_admissible: bool,
}

#[derive(Debug, Clone)]
struct SlidingFrictionEvidence {
    support_id: String,
    applied_force: Option<f64>,
    derived_normal_branch_admissible: bool,
}

struct ResolvedSlidingFrictionStates {
    states: Vec<SupportStateRecord>,
    tangential_branches_admissible: bool,
}

/// Solve one active-set iteration with bounded +/- mu*N Coulomb forces.
/// Explicit normals remain constant loads. Active derived normals are solved
/// simultaneously from the affine base response and unit-load reaction
/// influences, so every applied force uses its current-iterate normal.
#[cfg(test)]
fn solve_iteration_with_sliding_friction(
    input: &NonlinearFrameSolveInput,
    stiffness: &DenseMatrix,
    boundary: &BoundaryState,
    states: &[SupportStateRecord],
    previous: Option<&NonlinearFrameIteration>,
    friction_normals: &HashMap<&str, f64>,
    derived_friction_normals: &HashMap<&str, &DerivedFrictionNormalReaction>,
    linear_solve_mode: LinearSolveMode,
) -> Result<SlidingIterationSolve, NonlinearIntegrationError> {
    let assembly = AssemblyEvidence::new(
        input.node_count,
        &input.elements,
        &input.connectors,
        &input.curved_bend_elements,
        &[],
    )?;
    let system = LoopSystem::Dense {
        stiffness: stiffness.clone(),
        assembly,
    };
    solve_iteration_with_sliding_friction_evidence(
        &system,
        input,
        boundary,
        states,
        previous,
        friction_normals,
        derived_friction_normals,
        linear_solve_mode,
    )
}

/// The loop's per-iteration step (RT-A3 P, kept one unit for a held solve):
/// the assembled `system`, a given support-state assignment `states` with the
/// previous iterate that orients its sliding forces, and the requested mode.
/// It solves the base and unit-load coupling right-hand sides and the final
/// one on `system`'s representation.
fn solve_iteration_with_sliding_friction_evidence(
    system: &LoopSystem,
    input: &NonlinearFrameSolveInput,
    boundary: &BoundaryState,
    states: &[SupportStateRecord],
    previous: Option<&NonlinearFrameIteration>,
    friction_normals: &HashMap<&str, f64>,
    derived_friction_normals: &HashMap<&str, &DerivedFrictionNormalReaction>,
    linear_solve_mode: LinearSolveMode,
) -> Result<SlidingIterationSolve, NonlinearIntegrationError> {
    solve_iteration_with_sliding_friction_grouped(
        system,
        input,
        boundary,
        states,
        previous,
        friction_normals,
        derived_friction_normals,
        linear_solve_mode,
        &[],
    )
}

/// The step with the groups of supports that share a DOF (DEL-04-04): a group's
/// friction supports take their slip sense from the group's piece, and a derived
/// normal whose source is at a group's DOF is read from the source's own force,
/// the DOF's raw reaction (the holder's), never with the sliding forces added
/// back. Without groups this is the step unchanged.
#[allow(clippy::too_many_arguments)]
fn solve_iteration_with_sliding_friction_grouped(
    system: &LoopSystem,
    input: &NonlinearFrameSolveInput,
    boundary: &BoundaryState,
    states: &[SupportStateRecord],
    previous: Option<&NonlinearFrameIteration>,
    friction_normals: &HashMap<&str, f64>,
    derived_friction_normals: &HashMap<&str, &DerivedFrictionNormalReaction>,
    linear_solve_mode: LinearSolveMode,
    groups: &[shared_dof::Group],
) -> Result<SlidingIterationSolve, NonlinearIntegrationError> {
    let candidates = sliding_friction_candidates_grouped(
        input,
        states,
        previous,
        friction_normals,
        derived_friction_normals,
        groups,
    )?;
    let grouped: HashSet<&str> = groups.iter().flat_map(|group| group.members.iter().map(|&member| input.nonlinear_supports[member].support_id.as_str())).collect();
    let mut lone_directions: Vec<(String, i8)> = candidates
        .iter()
        .filter(|candidate| !grouped.contains(candidate.support_id.as_str()))
        .map(|candidate| (candidate.support_id.clone(), sign_of(candidate.direction)))
        .collect();
    lone_directions.sort();
    let group_dofs: HashSet<usize> = groups.iter().map(|group| group.dof).collect();
    // The source force a derived normal is read from: the reported reaction, or
    // at a group's DOF the raw one (`reported_reactions` adds the sliding forces).
    let source_force = |reported: &[f64], raw: &[f64], dof: usize| if !group_dofs.is_empty() && group_dofs.contains(&dof) { raw[dof] } else { reported[dof] };

    let mut explicit_forces = Vec::new();
    let mut derived_candidates = Vec::new();
    for (candidate_index, candidate) in candidates.iter().enumerate() {
        match candidate.normal_source {
            SlidingNormalSource::Explicit(normal) => {
                let force = -candidate.direction * candidate.coefficient * normal.abs();
                validate_finite("explicit-normal sliding friction force", force)?;
                if force != 0.0 {
                    explicit_forces.push(AppliedSlidingFrictionForce {
                        support_id: candidate.support_id.clone(),
                        global_dof: candidate.global_dof,
                        force,
                    });
                }
            }
            SlidingNormalSource::Derived { .. }
                if candidate.coefficient > 0.0 && candidate.direction != 0.0 =>
            {
                derived_candidates.push(candidate_index);
            }
            SlidingNormalSource::Derived { .. } => {}
        }
    }

    let mut base_force = input.force.clone();
    add_applied_forces(&mut base_force, &explicit_forces);
    // RT-A3 P step 3: the iterate's one factor (sparse mode), kept from its
    // first solve for the coupling and final right-hand sides.
    let mut shared = None;

    let mut solved_derived_forces = HashMap::new();
    let mut assumed_branches = HashMap::new();
    if !derived_candidates.is_empty() {
        let base = system.solve_iterate(
            &base_force,
            boundary,
            coupling_mode(linear_solve_mode),
            Role::Coupling,
            &mut shared,
        )?;
        let base_reactions = reported_reactions(&base.reactions, &explicit_forces)?;

        let mut branches = Vec::with_capacity(derived_candidates.len());
        for &candidate_index in &derived_candidates {
            let candidate = &candidates[candidate_index];
            let SlidingNormalSource::Derived { source_global_dof, bearing_sense } =
                candidate.normal_source
            else {
                unreachable!("derived candidate index must name a derived normal")
            };
            // A one-way or lift-off source bears only in its own sense, so its
            // normal is s·R on the branch s, never a pulling reaction's |R|.
            let branch = if let Some(sense) = bearing_sense {
                sense
            } else {
                let previous_reaction = previous
                    .expect("derived sliding candidate requires a previous iterate")
                    .reactions[source_global_dof];
                if previous_reaction == 0.0 {
                    normalized_reaction_sign(source_force(&base_reactions, &base.reactions, source_global_dof))
                } else {
                    normalized_reaction_sign(previous_reaction)
                }
            };
            branches.push(branch);
            assumed_branches.insert(candidate_index, branch);
        }

        // The influence of a unit friction force on each source reaction is
        // taken from that unit load alone, on the same restrained set with
        // zero prescribed values (as confirmation Stage A forms its gain): the
        // pass's system is linear, so this is R(case + unit) - R(case) in exact
        // arithmetic without the cancellation of two load-sized reactions.
        let unit_boundary = BoundaryState {
            dofs: boundary.dofs.clone(),
            displacements: vec![0.0; boundary.displacements.len()],
        };
        let row_count = derived_candidates.len();
        let mut reaction_influence = vec![vec![0.0; row_count]; row_count];
        for (column, &load_candidate_index) in derived_candidates.iter().enumerate() {
            let load_candidate = &candidates[load_candidate_index];
            let mut unit_force = vec![0.0; base_force.len()];
            unit_force[load_candidate.global_dof] = 1.0;
            let unit = system.solve_iterate(
                &unit_force,
                &unit_boundary,
                coupling_mode(linear_solve_mode),
                Role::Coupling,
                &mut shared,
            )?;
            let unit_applied = [AppliedSlidingFrictionForce {
                support_id: load_candidate.support_id.clone(),
                global_dof: load_candidate.global_dof,
                force: 1.0,
            }];
            let unit_reactions = reported_reactions(&unit.reactions, &unit_applied)?;
            for (row, &reaction_candidate_index) in derived_candidates.iter().enumerate() {
                let SlidingNormalSource::Derived { source_global_dof, .. } =
                    candidates[reaction_candidate_index].normal_source
                else {
                    unreachable!("derived candidate index must name a derived normal")
                };
                let influence = source_force(&unit_reactions, &unit.reactions, source_global_dof);
                validate_finite("derived-normal reaction influence", influence)?;
                reaction_influence[row][column] = influence;
            }
        }

        let mut coupling = vec![vec![0.0; row_count]; row_count];
        let mut right_hand_side = vec![0.0; row_count];
        for (row, &candidate_index) in derived_candidates.iter().enumerate() {
            let candidate = &candidates[candidate_index];
            let SlidingNormalSource::Derived { source_global_dof, .. } = candidate.normal_source
            else {
                unreachable!("derived candidate index must name a derived normal")
            };
            let c = candidate.direction * candidate.coefficient * branches[row];
            validate_finite("derived-normal Coulomb branch coefficient", c)?;
            right_hand_side[row] = -c * source_force(&base_reactions, &base.reactions, source_global_dof);
            validate_finite(
                "derived-normal Coulomb coupling right-hand side",
                right_hand_side[row],
            )?;
            for column in 0..row_count {
                coupling[row][column] = c * reaction_influence[row][column];
                if row == column {
                    coupling[row][column] += 1.0;
                }
                validate_finite(
                    "derived-normal Coulomb coupling matrix entry",
                    coupling[row][column],
                )?;
            }
        }

        let forces = solve_dense(&coupling, &right_hand_side)?;
        for (&candidate_index, force) in derived_candidates.iter().zip(forces) {
            validate_finite("solved derived-normal sliding friction force", force)?;
            solved_derived_forces.insert(candidate_index, force);
        }
    }

    // Reconstruct public applied-force records in nonlinear-support input order.
    let mut applied_forces = Vec::new();
    for (candidate_index, candidate) in candidates.iter().enumerate() {
        let force = match candidate.normal_source {
            SlidingNormalSource::Explicit(normal) => {
                -candidate.direction * candidate.coefficient * normal.abs()
            }
            SlidingNormalSource::Derived { .. } => solved_derived_forces
                .get(&candidate_index)
                .copied()
                .unwrap_or(0.0),
        };
        if force != 0.0 {
            applied_forces.push(AppliedSlidingFrictionForce {
                support_id: candidate.support_id.clone(),
                global_dof: candidate.global_dof,
                force,
            });
        }
    }

    let mut final_force = input.force.clone();
    add_applied_forces(&mut final_force, &applied_forces);
    let linearized =
        system.solve_iterate(&final_force, boundary, linear_solve_mode, Role::Final, &mut shared)?;
    // Why: The contact force follows the same balance as its motion. The original free row still measures equilibrium.
    let mut reactions = reported_reactions(&linearized.reactions, &applied_forces)?;
    let balances = match system {
        LoopSystem::Dense { assembly, .. } => &assembly.balances,
        LoopSystem::Pattern { assembly, .. } => &assembly.balances,
    };
    for balance in crate::structural::TranslationBalance::selected(
        balances.as_deref().unwrap_or_default(),
        linearized.structural_report.reciprocal_condition_estimate,
    ) {
        let d = balance.dof;
        reactions[d] = balance.stiffness * linearized.displacements[d] - balance.load;
        validate_finite("contact reaction", reactions[d])?;
    }

    let mut derived_branch_admissibility = HashMap::new();
    for candidate_index in &derived_candidates {
        let candidate = &candidates[*candidate_index];
        let SlidingNormalSource::Derived { source_global_dof, .. } = candidate.normal_source
        else {
            unreachable!("derived candidate index must name a derived normal")
        };
        let admissible = derived_normal_branch_admissible(
            candidate.coefficient,
            candidate.direction,
            assumed_branches[candidate_index],
            source_force(&reactions, &linearized.reactions, source_global_dof),
        );
        derived_branch_admissibility.insert(candidate.support_id.as_str(), admissible);
    }

    let state_map = states
        .iter()
        .map(|state| (state.support_id.as_str(), state.state))
        .collect::<HashMap<_, _>>();
    let friction_evidence = input
        .nonlinear_supports
        .iter()
        .filter(|support| {
            matches!(support.behavior, NonlinearSupportBehavior::Friction)
                && state_map.get(support.support_id.as_str()).copied()
                    == Some(ActiveSetState::Sliding)
        })
        .map(|support| SlidingFrictionEvidence {
            support_id: support.support_id.clone(),
            applied_force: applied_forces
                .iter()
                .find(|force| force.support_id == support.support_id)
                .map(|force| force.force),
            derived_normal_branch_admissible: derived_branch_admissibility
                .get(support.support_id.as_str())
                .copied()
                .unwrap_or(true),
        })
        .collect::<Vec<_>>();
    let derived_normal_branches_admissible = friction_evidence
        .iter()
        .all(|evidence| evidence.derived_normal_branch_admissible);

    Ok(SlidingIterationSolve {
        linearized,
        reactions,
        applied_forces,
        lone_directions,
        friction_evidence,
        derived_normal_branches_admissible,
    })
}

/// RT-A5 `minuend_final` (DEL-05-02 Work `operating-case.md` §7.1, §7.3): what
/// confirming a held solve needs, exactly the arguments of
/// `confirmation::confirm_converged_state` that the loop's input does not carry.
pub struct HeldConfirmation<'a> {
    /// The target case's own ledger force (`input.force` bit for bit).
    pub force: &'a AssembledForce,
    pub curved_sources: &'a [CurvedBendMacroElement],
    /// Each of `input.elements`' member identity.
    pub frame_members: &'a [String],
}

/// RT-A5 `minuend_final`: one held-status step and its confirmation attempt.
#[derive(Debug)]
pub struct HeldStatusSolve {
    /// The input the step ran on: the caller's input with `initial_states`
    /// replaced by the held records. The receipt and the confirmation bind it.
    pub input: NonlinearFrameSolveInput,
    /// The held records, sorted by support id: the states the boundary was formed from.
    pub held_states: Vec<SupportStateRecord>,
    /// The loop's own result type, formed by the loop's own tail
    /// (`complete_iteration` with `IterationExit::Now`). `iterations` holds the
    /// orienting iterate first, when one was given (it is the source case's
    /// iterate, not a held iterate), then the one held iterate. `final_states`
    /// are the target classifier's states; `converged` is the loop's predicate on
    /// the held iterate, so a held state the classifier would change gives
    /// `converged == false` with the loop's non-converged exit diagnostic.
    pub result: NonlinearFrameSolveResult,
    /// `confirm_converged_state`'s outcome on `result`, or `NotEstablished`
    /// ("confirmation attempt: not run") when the caller asks for none, the
    /// held iterate's structural report is not Passed, or the input has a gap
    /// support (R1: never confirmed through this path).
    pub confirmation: confirmation::Confirmation,
}

/// RT-A5 `minuend_final` (DEL-05-02 Work `operating-case.md` §7.1-§7.3): the
/// target system with each nonlinear support held at `held`, solved by one step
/// of the loop's own unit and completed by the loop's own tail, never iterated
/// and never recovered, then one unchanged confirmation attempt.
///
/// `orienting` is the iterate that orients held sliding forces and their
/// derived-normal branches (the source case's final iterate); it seeds the
/// tail's iteration history, as the loop's previous iterate does. A held
/// sliding friction support without it is refused. The gap work allotment is
/// the loop's own starting allotment.
pub fn solve_held_status_iteration(
    input: &NonlinearFrameSolveInput,
    springs: &[(usize, f64)],
    held: &[SupportStateRecord],
    orienting: Option<&NonlinearFrameIteration>,
    linear_solve_mode: LinearSolveMode,
    confirm: Option<HeldConfirmation<'_>>,
) -> Result<HeldStatusSolve, NonlinearIntegrationError> {
    dense_loop_memory_guard(
        input.node_count,
        &input.base_restrained_dofs,
        dense_loop_ceiling_bytes(),
    )
    .map_err(NonlinearIntegrationError::DenseMemoryLimitExceeded)?;
    let held_input = NonlinearFrameSolveInput {
        initial_states: held.to_vec(),
        ..input.clone()
    };
    validate_input(&held_input)?;
    // The held comparison keeps each unilateral support at its held status even
    // where it would need a reaction it cannot supply, and the held record
    // states a derived normal as |R| (DEL-05-02). A one-way or lift-off normal
    // source has no held rule yet, so it is refused by name.
    if let Some(source) = held_input
        .derived_friction_normal_reactions
        .iter()
        .find(|source| nonlinear_normal_source(&held_input.nonlinear_supports, source).is_some())
    {
        return Err(NonlinearIntegrationError::InvalidInput {
            detail: format!(
                "held status: support {}'s friction normal is derived from the one-way or lift-off support {}, which has no held-status rule",
                source.support_id, source.source_ref
            ),
        });
    }
    // Missing, unknown and repeated held records are refused here, as seeds are.
    let mut held_states = normalized_initial_states(&held_input)?;
    if let Some(iterate) = orienting {
        let dofs = held_input.node_count * DOF_PER_NODE;
        if iterate.displacements.len() != dofs || iterate.reactions.len() != dofs {
            return Err(NonlinearIntegrationError::InvalidInput {
                detail: "held status: the orienting iterate does not match the system's DOF count".to_string(),
            });
        }
    } else if sliding_friction_support_present(&held_input.nonlinear_supports, &held_states) {
        return Err(NonlinearIntegrationError::InvalidInput {
            detail: "held status: a support held sliding needs the orienting iterate".to_string(),
        });
    }

    let system = LoopSystem::assemble(&held_input, springs, loop_representation(linear_solve_mode))?;
    let gap_views = system.gap_views(&held_input);
    let friction_normals = friction_normal_map(&held_input)?;
    let derived_friction_normals = derived_friction_normal_map(&held_input)?;
    // DEL-04-04: a group's held records name its piece, as a start does.
    let groups = initial_groups(&held_input, &mut held_states, &friction_normals, &derived_friction_normals);
    let boundary = active_boundary_grouped(
        held_input.node_count,
        &held_input.base_restrained_dofs,
        &held_input.base_prescribed,
        &held_input.ground_motion,
        &held_input.nonlinear_supports,
        &held_states,
        &groups,
    )?;
    let mut loop_state = LoopState {
        iterations: orienting.cloned().into_iter().collect(),
        current_states: held_states.clone(),
        final_diagnostics: policy_diagnostics(&held_input.convergence),
        exact_gap_remaining_work: structural_adapter::GAP_RUN_WORK_LIMIT,
        groups,
        shared_dof: Vec::new(),
        seen: Vec::new(),
        fallback: None,
        clause_acted: false,
    };
    // The loop's own deferral rule: false whenever an orienting iterate exists.
    let sliding_force_deferred = loop_state.iterations.is_empty()
        && sliding_friction_support_present(&lone_supports(&held_input, &loop_state.groups), &loop_state.current_states);
    let sliding_solve = solve_iteration_with_sliding_friction_grouped(
        &system,
        &held_input,
        &boundary,
        &loop_state.current_states,
        loop_state.iterations.last(),
        &friction_normals,
        &derived_friction_normals,
        linear_solve_mode,
        &loop_state.groups,
    )?;
    let context = IterationContext {
        input: &held_input,
        springs,
        system: &system,
        gap_views: gap_views.as_ref(),
        boundary: &boundary,
        friction_normals: &friction_normals,
        derived_friction_normals: &derived_friction_normals,
        linear_solve_mode,
    };
    let result = complete_iteration(
        &context,
        1,
        sliding_solve,
        false,
        sliding_force_deferred,
        &mut loop_state,
        IterationExit::Now,
    )?
    .expect("IterationExit::Now always finishes the solve");
    let passed = result
        .iterations
        .last()
        .is_some_and(|iteration| {
            iteration.structural_report.quality
                == open_pipe_stress_frame_kernel::structural::SolveQuality::Passed
        });
    // R1 (kd5 R2 as amended for RT-A5): a gap state is never confirmed or qualified through
    // this path; only R-3 may change that. The rule sits beside the attempt, as PP's
    // `confirm && passed && !gap` does for a case.
    let gap = held_input
        .nonlinear_supports
        .iter()
        .any(|support| matches!(support.behavior, NonlinearSupportBehavior::Gap { .. }));
    let confirmation = match confirm {
        Some(confirm) if passed && !gap => confirmation::confirm_converged_state(
            &held_input,
            springs,
            &result,
            confirm.force,
            confirm.curved_sources,
            confirm.frame_members,
            linear_solve_mode,
        )
        .unwrap_or_else(|error| confirmation::Confirmation::NotEstablished {
            reason: format!("confirmation attempt: {error}"),
        }),
        _ => confirmation::Confirmation::NotEstablished {
            reason: "confirmation attempt: not run".to_string(),
        },
    };
    Ok(HeldStatusSolve {
        input: held_input,
        held_states,
        result,
        confirmation,
    })
}

fn resolve_sliding_friction_states(
    supports: &[NonlinearSupport],
    current_states: &[SupportStateRecord],
    trial_states: &[TrialSupportState],
    friction_evidence: &[SlidingFrictionEvidence],
    sliding_force_deferred: bool,
) -> Result<ResolvedSlidingFrictionStates, NonlinearIntegrationError> {
    let state_map = current_states
        .iter()
        .map(|state| (state.support_id.as_str(), state.state))
        .collect::<HashMap<_, _>>();
    let mut states = Vec::new();
    let mut tangential_branches_admissible = true;

    for support in supports {
        if !matches!(support.behavior, NonlinearSupportBehavior::Friction)
            || state_map.get(support.support_id.as_str()).copied() != Some(ActiveSetState::Sliding)
        {
            continue;
        }
        let trial = trial_states
            .iter()
            .find(|trial| trial.support_id == support.support_id)
            .ok_or_else(|| NonlinearSupportError::MissingTrialState {
                support_id: support.support_id.clone(),
            })?;
        let normal =
            trial
                .normal_reaction
                .ok_or_else(|| NonlinearSupportError::MissingFrictionData {
                    support_id: support.support_id.clone(),
                })?;
        let tangential = trial.tangential_reaction.ok_or_else(|| {
            NonlinearSupportError::MissingFrictionData {
                support_id: support.support_id.clone(),
            }
        })?;
        let coefficient = support.friction_coefficient.ok_or_else(|| {
            NonlinearSupportError::MissingFrictionCoefficient {
                support_id: support.support_id.clone(),
            }
        })?;
        let (applied_force, derived_normal_branch_admissible) = friction_evidence
            .iter()
            .find(|evidence| evidence.support_id == support.support_id)
            .map(|evidence| {
                (
                    evidence.applied_force,
                    evidence.derived_normal_branch_admissible,
                )
            })
            .unwrap_or((None, true));

        let (state, tangential_admissible) = if normal <= 0.0 {
            (ActiveSetState::Inactive, true)
        } else if sliding_force_deferred {
            (ActiveSetState::Sliding, true)
        } else if !derived_normal_branch_admissible {
            // A force constructed outside its assumed signed-normal domain is
            // provisional evidence. Keep the row sliding, skip tangential
            // judgment for this iterate, and let the separate derived-normal
            // gate retry with the observed current branch.
            (ActiveSetState::Sliding, true)
        } else {
            let limit = coefficient * normal;
            if limit == 0.0 {
                let admissible = applied_force.is_none() && trial.displacement != 0.0;
                (
                    if admissible {
                        ActiveSetState::Sliding
                    } else {
                        ActiveSetState::Sticking
                    },
                    admissible,
                )
            } else {
                let admissible = applied_force.is_some_and(|force| {
                    trial.displacement != 0.0
                        && force * trial.displacement < 0.0
                        && tangential * trial.displacement < 0.0
                });
                (
                    if admissible {
                        ActiveSetState::Sliding
                    } else {
                        ActiveSetState::Sticking
                    },
                    admissible,
                )
            }
        };
        tangential_branches_admissible &= tangential_admissible;
        states.push(SupportStateRecord::new(support.support_id.clone(), state));
    }

    Ok(ResolvedSlidingFrictionStates {
        states,
        tangential_branches_admissible,
    })
}

#[cfg(test)]
fn sliding_friction_candidates(
    input: &NonlinearFrameSolveInput,
    states: &[SupportStateRecord],
    previous: Option<&NonlinearFrameIteration>,
    friction_normals: &HashMap<&str, f64>,
    derived_friction_normals: &HashMap<&str, &DerivedFrictionNormalReaction>,
) -> Result<Vec<SlidingFrictionCandidate>, NonlinearIntegrationError> {
    sliding_friction_candidates_grouped(input, states, previous, friction_normals, derived_friction_normals, &[])
}

/// A friction support in a group (DEL-04-04) takes its slip sense from its
/// group's piece and needs no previous iterate; a support alone on its DOF keeps
/// the previous iterate's rule unchanged.
fn sliding_friction_candidates_grouped(
    input: &NonlinearFrameSolveInput,
    states: &[SupportStateRecord],
    previous: Option<&NonlinearFrameIteration>,
    friction_normals: &HashMap<&str, f64>,
    derived_friction_normals: &HashMap<&str, &DerivedFrictionNormalReaction>,
    groups: &[shared_dof::Group],
) -> Result<Vec<SlidingFrictionCandidate>, NonlinearIntegrationError> {
    let state_map = states
        .iter()
        .map(|state| (state.support_id.as_str(), state.state))
        .collect::<HashMap<_, _>>();
    let mut candidates = Vec::new();
    for (index, support) in input.nonlinear_supports.iter().enumerate() {
        if !matches!(support.behavior, NonlinearSupportBehavior::Friction) {
            continue;
        }
        if state_map.get(support.support_id.as_str()).copied() != Some(ActiveSetState::Sliding) {
            continue;
        }
        let global_dof = node_dof_index(support.node_index, support.dof);
        let group = groups.iter().find(|group| group.members.contains(&index));
        let direction = if let Some(group) = group {
            shared_dof::slip_sense(support, &input.ground_motion, group.piece)
        } else {
            let Some(previous) = previous else {
                continue;
            };
            // W-16 stage 2 (R-b): the slip direction is taken on u_t - g_t.
            let slip = match ground_offset(&input.ground_motion, &support.support_id) {
                Some(ground) => previous.displacements[global_dof] - ground,
                None => previous.displacements[global_dof],
            };
            sliding_direction(slip, previous.reactions[global_dof])
        };
        if direction == 0.0 {
            continue;
        }
        let coefficient = support.friction_coefficient.ok_or_else(|| {
            NonlinearSupportError::MissingFrictionCoefficient {
                support_id: support.support_id.clone(),
            }
        })?;
        validate_nonnegative_finite("friction coefficient", coefficient)?;
        let normal_source =
            if let Some(normal) = friction_normals.get(support.support_id.as_str()).copied() {
                SlidingNormalSource::Explicit(normal)
            } else if let Some(source) = derived_friction_normals
                .get(support.support_id.as_str())
                .copied()
            {
                let bearing = nonlinear_normal_source(&input.nonlinear_supports, source);
                // A one-way or lift-off source that is not active in this
                // iterate bears nothing: N = 0, so no friction force is formed.
                if let Some((source_id, _)) = bearing {
                    if state_map.get(source_id).copied() != Some(ActiveSetState::Active) {
                        continue;
                    }
                }
                if bearing.is_none() && previous.is_none() {
                    continue;
                }
                SlidingNormalSource::Derived {
                    source_global_dof: node_dof_index(source.source_node_index, source.source_dof),
                    bearing_sense: bearing.map(|(_, sense)| sense),
                }
            } else {
                return Err(NonlinearSupportError::MissingFrictionData {
                    support_id: support.support_id.clone(),
                }
                .into());
            };
        candidates.push(SlidingFrictionCandidate {
            support_id: support.support_id.clone(),
            global_dof,
            direction,
            coefficient,
            normal_source,
        });
    }
    Ok(candidates)
}

fn add_applied_forces(force: &mut [f64], applied_forces: &[AppliedSlidingFrictionForce]) {
    for applied in applied_forces {
        force[applied.global_dof] += applied.force;
    }
}

/// Convert a solved reaction vector to the public convention, which reports
/// bounded friction loads as support reactions against the caller's base load.
fn reported_reactions(
    solved_reactions: &[f64],
    applied_forces: &[AppliedSlidingFrictionForce],
) -> Result<DenseVector, NonlinearIntegrationError> {
    let mut reactions = solved_reactions.to_vec();
    add_applied_forces(&mut reactions, applied_forces);
    for value in &reactions {
        validate_finite("selected reaction", *value)?;
    }
    Ok(reactions)
}

fn normalized_reaction_sign(reaction: f64) -> f64 {
    if reaction == 0.0 {
        0.0
    } else {
        reaction.signum()
    }
}

fn derived_normal_branch_admissible(
    coefficient: f64,
    direction: f64,
    assumed_branch: f64,
    current_reaction: f64,
) -> bool {
    if coefficient == 0.0 || direction == 0.0 {
        true
    } else if assumed_branch == 0.0 {
        current_reaction == 0.0
    } else {
        assumed_branch * current_reaction >= 0.0
    }
}

/// Sliding motion sense at the support DOF from the prior iterate: the free
/// trial displacement when nonzero, otherwise the impending-motion sense
/// opposite the restrained tangential reaction. Zero means no deterministic
/// direction evidence exists yet.
fn sliding_direction(previous_displacement: f64, previous_reaction: f64) -> f64 {
    if previous_displacement != 0.0 {
        previous_displacement.signum()
    } else if previous_reaction != 0.0 {
        -previous_reaction.signum()
    } else {
        0.0
    }
}

fn normalized_initial_states(
    input: &NonlinearFrameSolveInput,
) -> Result<Vec<SupportStateRecord>, NonlinearIntegrationError> {
    let support_ids: HashSet<&str> = input
        .nonlinear_supports
        .iter()
        .map(|support| support.support_id.as_str())
        .collect();
    let mut seen = HashSet::new();
    for state in &input.initial_states {
        if !support_ids.contains(state.support_id.as_str()) {
            return Err(NonlinearIntegrationError::InvalidInput {
                detail: format!(
                    "initial state references unknown nonlinear support {}",
                    state.support_id
                ),
            });
        }
        if !seen.insert(state.support_id.as_str()) {
            return Err(NonlinearIntegrationError::InvalidInput {
                detail: format!(
                    "initial state for nonlinear support {} is repeated",
                    state.support_id
                ),
            });
        }
    }
    for support in &input.nonlinear_supports {
        if !seen.contains(support.support_id.as_str()) {
            return Err(NonlinearIntegrationError::InvalidInput {
                detail: format!(
                    "initial active-set state is required for nonlinear support {}",
                    support.support_id
                ),
            });
        }
    }

    let mut states = input.initial_states.clone();
    states.sort_by(|left, right| left.support_id.cmp(&right.support_id));
    Ok(states)
}

fn friction_normal_map(
    input: &NonlinearFrameSolveInput,
) -> Result<HashMap<&str, f64>, NonlinearIntegrationError> {
    let mut normals = HashMap::new();
    for reaction in &input.friction_normal_reactions {
        if normals
            .insert(reaction.support_id.as_str(), reaction.normal_reaction)
            .is_some()
        {
            return Err(NonlinearIntegrationError::InvalidInput {
                detail: format!(
                    "friction normal reaction for support {} is repeated",
                    reaction.support_id
                ),
            });
        }
    }
    Ok(normals)
}

fn derived_friction_normal_map(
    input: &NonlinearFrameSolveInput,
) -> Result<HashMap<&str, &DerivedFrictionNormalReaction>, NonlinearIntegrationError> {
    let mut normals = HashMap::new();
    let explicit_ids = input
        .friction_normal_reactions
        .iter()
        .map(|reaction| reaction.support_id.as_str())
        .collect::<HashSet<_>>();
    let expected_dofs = input.node_count * DOF_PER_NODE;
    for source in &input.derived_friction_normal_reactions {
        if explicit_ids.contains(source.support_id.as_str()) {
            return Err(NonlinearIntegrationError::InvalidInput {
                detail: format!(
                    "friction normal reaction source for support {} is both explicit and derived",
                    source.support_id
                ),
            });
        }
        let global_dof = node_dof_index(source.source_node_index, source.source_dof);
        if global_dof >= expected_dofs {
            return Err(NonlinearIntegrationError::InvalidInput {
                detail: format!(
                    "derived friction normal source {} DOF {global_dof} is outside total DOF count {expected_dofs}",
                    source.source_ref
                ),
            });
        }
        // DEL-04-04 REQ-012: a one-way or lift-off source is named on its own
        // translational DOF. Any other source keeps the rule it always had
        // (|R| at its DOF); the product admits no gap or friction source.
        if let Some(named) = input.nonlinear_supports.iter().find(|support| {
            support.support_id == source.source_ref
                && matches!(
                    support.behavior,
                    NonlinearSupportBehavior::OneWay { .. } | NonlinearSupportBehavior::LiftOff { .. }
                )
        }) {
            if named.node_index != source.source_node_index
                || named.dof != source.source_dof
                || !is_translation_dof_index(global_dof)
            {
                return Err(NonlinearIntegrationError::InvalidInput {
                    detail: format!(
                        "derived friction normal source {} is a one-way or lift-off support and must be named on its own translational DOF",
                        source.source_ref
                    ),
                });
            }
        }
        if normals.insert(source.support_id.as_str(), source).is_some() {
            return Err(NonlinearIntegrationError::InvalidInput {
                detail: format!(
                    "derived friction normal reaction source for support {} is repeated",
                    source.support_id
                ),
            });
        }
    }
    Ok(normals)
}

fn active_boundary(
    node_count: usize,
    base_restrained_dofs: &[usize],
    base_prescribed: &[(usize, f64)],
    ground_motion: &[(String, f64)],
    supports: &[NonlinearSupport],
    states: &[SupportStateRecord],
) -> Result<BoundaryState, NonlinearIntegrationError> {
    active_boundary_grouped(node_count, base_restrained_dofs, base_prescribed, ground_motion, supports, states, &[])
}

/// `active_boundary` with the groups of supports that share a DOF: a group
/// prescribes one value at its DOF, its held piece's position, whatever the
/// number of its supports recorded as holding there; its supports add no pair of
/// their own. Without groups this is `active_boundary`'s rule unchanged.
fn active_boundary_grouped(
    node_count: usize,
    base_restrained_dofs: &[usize],
    base_prescribed: &[(usize, f64)],
    ground_motion: &[(String, f64)],
    supports: &[NonlinearSupport],
    states: &[SupportStateRecord],
    groups: &[shared_dof::Group],
) -> Result<BoundaryState, NonlinearIntegrationError> {
    // W-16 stage 2 (R-a): a base DOF takes its case value g_b, or +0 when the
    // case prescribes none.
    let base_values = base_prescribed.iter().copied().collect::<HashMap<_, _>>();
    let mut boundary_pairs = base_restrained_dofs
        .iter()
        .copied()
        .map(|dof| (dof, base_values.get(&dof).copied().unwrap_or(0.0)))
        .collect::<Vec<_>>();
    let state_map = states
        .iter()
        .map(|state| (state.support_id.as_str(), state.state))
        .collect::<HashMap<_, _>>();

    let grouped: HashSet<usize> = groups.iter().flat_map(|group| group.members.iter().copied()).collect();
    for group in groups {
        if let shared_dof::Piece::Held(position) = group.piece {
            boundary_pairs.push((group.dof, position));
        }
    }
    for (index, support) in supports.iter().enumerate() {
        let state = state_map.get(support.support_id.as_str()).ok_or_else(|| {
            NonlinearIntegrationError::InvalidInput {
                detail: format!(
                    "missing active-set state for nonlinear support {}",
                    support.support_id
                ),
            }
        })?;
        if !grouped.is_empty() && grouped.contains(&index) {
            continue;
        }
        let ground = ground_offset(ground_motion, &support.support_id);
        if let Some(displacement) = prescribed_displacement_for_state(support, *state, ground)? {
            let global_dof = node_dof_index(support.node_index, support.dof);
            if global_dof >= node_count * DOF_PER_NODE {
                return Err(NonlinearIntegrationError::InvalidInput {
                    detail: format!(
                        "active nonlinear support {} DOF {global_dof} is outside total DOF count {}",
                        support.support_id,
                        node_count * DOF_PER_NODE
                    ),
                });
            }
            boundary_pairs.push((global_dof, displacement));
        }
    }

    boundary_pairs.sort_by_key(|(dof, _)| *dof);
    // An integrity guard: on the product's admitted input it cannot fire. Nonlinear
    // supports that share a DOF form a group, which prescribes one value there (above);
    // a rigid restraint with a nonlinear support on one DOF is refused before solving
    // (`SUPPORT_LINEAR_NONLINEAR_DOF_CONFLICT`, product_physics `validation.rs`), and a
    // held support beside one in a hydrostatic test case too
    // (`LOAD_CASE_TEST_HELD_SUPPORT_RESTRAINED`). It stays for a caller of this crate
    // that builds such an input itself.
    for pair in boundary_pairs.windows(2) {
        if pair[0].0 == pair[1].0 {
            return Err(NonlinearIntegrationError::InvalidInput {
                detail: repeated_boundary_detail(pair[0].0, base_restrained_dofs, supports, states),
            });
        }
    }

    let (dofs, displacements): (Vec<_>, Vec<_>) = boundary_pairs.into_iter().unzip();
    Ok(BoundaryState {
        dofs,
        displacements,
    })
}

/// The blocked loop's message for a DOF prescribed twice, in a person's terms:
/// the supports holding it by identifier, and the DOF by node index and name.
fn repeated_boundary_detail(
    dof: usize,
    base_restrained_dofs: &[usize],
    supports: &[NonlinearSupport],
    states: &[SupportStateRecord],
) -> String {
    let state_of = |id: &str| states.iter().find(|s| s.support_id == id).map(|s| s.state);
    let holders: Vec<&str> = supports
        .iter()
        .filter(|s| node_dof_index(s.node_index, s.dof) == dof)
        .filter(|s| state_of(&s.support_id).is_some_and(|state| matches!(state, ActiveSetState::Active | ActiveSetState::Sticking)))
        .map(|s| s.support_id.as_str())
        .collect();
    let name = ["UX", "UY", "UZ", "RX", "RY", "RZ"][dof % DOF_PER_NODE];
    let node = dof / DOF_PER_NODE;
    let rigid = if base_restrained_dofs.contains(&dof) { " and a rigid restraint" } else { "" };
    format!(
        "nonlinear supports {}{rigid} would each hold node index {node} {name} (global DOF {dof}) in one pass; one DOF takes one prescribed value",
        if holders.is_empty() { "(none named)".to_string() } else { holders.join(", ") }
    )
}

fn prescribed_displacement_for_state(
    support: &NonlinearSupport,
    state: ActiveSetState,
    ground: Option<f64>,
) -> Result<Option<f64>, NonlinearIntegrationError> {
    // W-16 stage 2 (R-b): an active or sticking state prescribes the moved
    // ground g_s (g_s + sigma*c for an active gap); a support without a
    // ground entry keeps the fixed-ground values bit for bit.
    match state {
        ActiveSetState::Inactive | ActiveSetState::Sliding => Ok(None),
        ActiveSetState::Sticking => Ok(Some(ground.unwrap_or(0.0))),
        ActiveSetState::Active => match support.behavior {
            NonlinearSupportBehavior::Gap { closes_when } => {
                let gap = support
                    .gap
                    .ok_or_else(|| NonlinearSupportError::MissingGap {
                        support_id: support.support_id.clone(),
                    })?;
                validate_nonnegative_finite("gap", gap)?;
                let Some(ground) = ground else {
                    return Ok(Some(match closes_when {
                        GapDirection::PositiveDisplacement => gap,
                        GapDirection::NegativeDisplacement => -gap,
                    }));
                };
                let sigma = gap_sense(closes_when);
                let closing = exact_gap_closing_position(gap, sigma, ground).ok_or_else(|| {
                    NonlinearIntegrationError::InvalidInput {
                        detail: format!(
                            "gap {}: the closing position c + sigma*g_s is not finite and exact in binary64",
                            support.support_id
                        ),
                    }
                })?;
                Ok(Some(sigma * closing))
            }
            NonlinearSupportBehavior::OneWay { .. }
            | NonlinearSupportBehavior::LiftOff { .. }
            | NonlinearSupportBehavior::Friction => Ok(Some(ground.unwrap_or(0.0))),
        },
    }
}

/// +1 for a gap closing in +, -1 for one closing in -.
pub(crate) fn gap_sense(closes_when: GapDirection) -> f64 {
    match closes_when {
        GapDirection::PositiveDisplacement => 1.0,
        GapDirection::NegativeDisplacement => -1.0,
    }
}

/// W-16 stage 2 (R-b, §1 item 1 and §3.2): a gap's closing position
/// c + sigma*g_s, when it is finite and exact in binary64 (a zero TwoSum
/// residual); `None` otherwise. sigma*g_s is exact; a rounded closing position
/// is never used.
pub fn exact_gap_closing_position(clearance: f64, sigma: f64, ground: f64) -> Option<f64> {
    let shifted = sigma * ground;
    let sum = clearance + shifted;
    if !sum.is_finite() || !clearance.is_finite() || !shifted.is_finite() {
        return None;
    }
    let virtual_shifted = sum - clearance;
    let residual = (clearance - (sum - virtual_shifted)) + (shifted - virtual_shifted);
    (residual == 0.0).then_some(sum)
}

/// The support's ground offset g_s, when the case moves it.
pub(crate) fn ground_offset(ground_motion: &[(String, f64)], support_id: &str) -> Option<f64> {
    ground_motion
        .iter()
        .find(|(id, _)| id == support_id)
        .map(|&(_, value)| value)
}

/// RT-A3 P: the representation the loop holds. Dense scrutiny keeps the dense
/// K and `AssemblyEvidence` (unchanged); sparse interactive holds the pattern
/// (`assemble_sparse_stiffness`, entries bit-identical to the dense ones) and
/// `SparseAssemblyEvidence` (allowances bit-identical), with no n^2 buffer.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum LoopRepresentation {
    Dense,
    Pattern,
}

#[cfg(test)]
thread_local! {
    /// Tests only: the dense-derived loop in sparse mode (today's sequence),
    /// the reference the pattern loop is compared with bit for bit.
    static LOOP_REPRESENTATION_OVERRIDE: std::cell::Cell<Option<LoopRepresentation>> =
        const { std::cell::Cell::new(None) };
}

fn loop_representation(mode: LinearSolveMode) -> LoopRepresentation {
    #[cfg(test)]
    if let Some(representation) = LOOP_REPRESENTATION_OVERRIDE.with(|cell| cell.get()) {
        return representation;
    }
    match mode {
        LinearSolveMode::DenseScrutiny => LoopRepresentation::Dense,
        LinearSolveMode::SparseInteractive => LoopRepresentation::Pattern,
    }
}

#[cfg(test)]
thread_local! {
    /// Tests only: the coupling solves' mode before RT-A3 P step 4
    /// (`DenseScrutiny` in both modes), to measure the declared move of φ⁰.
    static COUPLING_MODE_OVERRIDE: std::cell::Cell<Option<LinearSolveMode>> =
        const { std::cell::Cell::new(None) };
}

/// RT-A3 P step 4: the derived-normal coupling solves (base and unit loads)
/// run in the requested mode. Until P they were `DenseScrutiny` in both modes,
/// so φ⁰ was mode-independent; in sparse mode it is now the skyline LDL's
/// (a declared move: each solve still passes its own M03 gate, and the
/// published friction row is Stage A/B's certified value).
fn coupling_mode(linear_solve_mode: LinearSolveMode) -> LinearSolveMode {
    #[cfg(test)]
    if let Some(mode) = COUPLING_MODE_OVERRIDE.with(|cell| cell.get()) {
        return mode;
    }
    linear_solve_mode
}

/// The loop's assembled stiffness, as the result's completion records it.
#[derive(Debug, Clone, PartialEq)]
enum LoopStiffness {
    Dense(DenseMatrix),
    Pattern(SparseStiffness),
}

impl LoopStiffness {
    fn dimension(&self) -> usize {
        match self {
            Self::Dense(k) => k.len(),
            Self::Pattern(k) => k.dimension(),
        }
    }
}

/// What a solve of the step is for: a coupling solve's reactions only, or the
/// iterate's published solve (with the DEC-050/053 observation).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Role {
    Coupling,
    Final,
}

enum LoopSystem {
    Dense {
        stiffness: DenseMatrix,
        assembly: AssemblyEvidence,
    },
    Pattern {
        stiffness: SparseStiffness,
        assembly: SparseAssemblyEvidence,
    },
}

impl LoopSystem {
    /// The loop's assembly. `Dense` is today's sequence; `Pattern` gives the
    /// same values (K6 D1, K1) and the same errors in the same order: the
    /// frame and connector formation first, then the springs' checks, then
    /// the assembled entries' finiteness.
    fn assemble(
        input: &NonlinearFrameSolveInput,
        springs: &[(usize, f64)],
        representation: LoopRepresentation,
    ) -> Result<Self, NonlinearIntegrationError> {
        match representation {
            LoopRepresentation::Dense => {
                let mut stiffness = assemble_global_stiffness_with_connectors(
                    input.node_count,
                    &input.elements,
                    &input.connectors,
                )?;
                add_curved_bend_stiffness_contributions(&mut stiffness, &input.curved_bend_elements);
                for &(dof, value) in springs {
                    validate_nonnegative_finite("linear spring stiffness", value)?;
                    if dof >= stiffness.len() {
                        return Err(NonlinearIntegrationError::InvalidInput {
                            detail: "linear spring DOF is outside the assembled system".to_string(),
                        });
                    }
                    stiffness[dof][dof] += value;
                }
                for value in stiffness.iter().flatten() {
                    validate_finite("assembled stiffness", *value)?;
                }

                let assembly = AssemblyEvidence::new(
                    input.node_count,
                    &input.elements,
                    &input.connectors,
                    &input.curved_bend_elements,
                    springs,
                )?;
                Ok(Self::Dense { stiffness, assembly })
            }
            LoopRepresentation::Pattern => {
                let blocks = input
                    .curved_bend_elements
                    .iter()
                    .map(|element| StiffnessBlock {
                        node_i: element.node_i,
                        node_j: element.node_j,
                        stiffness: element.global_stiffness,
                    })
                    .collect::<Vec<_>>();
                let dimension = input.node_count * DOF_PER_NODE;
                let spring_refusal = springs.iter().find_map(|&(dof, value)| {
                    validate_nonnegative_finite("linear spring stiffness", value)
                        .err()
                        .or_else(|| {
                            (dof >= dimension).then(|| NonlinearIntegrationError::InvalidInput {
                                detail: "linear spring DOF is outside the assembled system"
                                    .to_string(),
                            })
                        })
                });
                if let Some(refusal) = spring_refusal {
                    // The dense order: the frame assembly's own refusal first.
                    assemble_sparse_stiffness(
                        input.node_count,
                        &input.elements,
                        &input.connectors,
                        &blocks,
                        &[],
                        &SparseAssemblyOptions::new(),
                    )?;
                    return Err(refusal);
                }
                let stiffness = assemble_sparse_stiffness(
                    input.node_count,
                    &input.elements,
                    &input.connectors,
                    &blocks,
                    springs,
                    &SparseAssemblyOptions::new(),
                )?;
                // Row-major, stored entries only (an unstored entry is +0.0).
                for &value in stiffness.values() {
                    validate_finite("assembled stiffness", value)?;
                }
                let assembly = SparseAssemblyEvidence::new(
                    stiffness.pattern(),
                    input.node_count,
                    &input.elements,
                    &input.connectors,
                    &input.curved_bend_elements,
                    springs,
                )?;
                Ok(Self::Pattern { stiffness, assembly })
            }
        }
    }

    fn qualified_passive_family(&self) -> bool {
        match self {
            Self::Dense { assembly, .. } => assembly.qualified_passive_family(),
            Self::Pattern { assembly, .. } => assembly.qualified_passive_family(),
        }
    }

    fn stiffness(&self) -> LoopStiffness {
        match self {
            Self::Dense { stiffness, .. } => LoopStiffness::Dense(stiffness.clone()),
            Self::Pattern { stiffness, .. } => LoopStiffness::Pattern(stiffness.clone()),
        }
    }

    /// The pattern loop's dense views for the strict-gap proof, formed once,
    /// only when the model has a gap support.
    fn gap_views(&self, input: &NonlinearFrameSolveInput) -> Option<structural_adapter::GapViews> {
        match self {
            Self::Pattern { stiffness, assembly }
                if input
                    .nonlinear_supports
                    .iter()
                    .any(|s| matches!(s.behavior, NonlinearSupportBehavior::Gap { .. })) =>
            {
                Some(structural_adapter::GapViews::new(assembly, stiffness))
            }
            _ => None,
        }
    }

    fn gap_source<'a>(
        &'a self,
        views: Option<&'a structural_adapter::GapViews>,
    ) -> structural_adapter::GapSource<'a> {
        match (self, views) {
            (Self::Dense { stiffness, assembly }, _) => {
                structural_adapter::GapSource::dense(assembly, stiffness)
            }
            (Self::Pattern { assembly, .. }, Some(views)) => views.source(assembly),
            (Self::Pattern { assembly, .. }, None) => structural_adapter::GapSource {
                qualified_passive_family: assembly.qualified_passive_family(),
                stiffness: &[],
                contributions: assembly.contributions(),
                contribution_groups: assembly.contribution_groups(),
                absolute_roundoff: &[],
                operation_counts: &[],
            },
        }
    }

    /// One linearized solve of the step on this representation.
    fn solve_iterate(
        &self,
        force: &DenseVector,
        boundary: &BoundaryState,
        linear_solve_mode: LinearSolveMode,
        role: Role,
        shared: &mut Option<SharedSparseFactor>,
    ) -> Result<LinearizedSolve, NonlinearIntegrationError> {
        match self {
            Self::Dense { stiffness, assembly } => solve_linearized_system_evidence(
                Some(assembly),
                stiffness,
                force,
                boundary,
                linear_solve_mode,
            ),
            Self::Pattern { stiffness, assembly } => solve_linearized_pattern_evidence(
                assembly,
                stiffness,
                force,
                boundary,
                linear_solve_mode,
                role,
                shared,
            ),
        }
    }
}

/// RT-A3 P: `solve_linearized_system_evidence` on the pattern. The binary64
/// reduction, the binary64 solve, product equilibrium and the reactions are
/// the dense loop's bit for bit (FK and SD's K1/K6 binary64 regressions); the
/// DEC-050/053 observation reads the same free entries from the pattern. A
/// coupling solve (only its reactions are read) skips the observation, which
/// never refuses and is discarded there.
fn solve_linearized_pattern_evidence(
    assembly: &SparseAssemblyEvidence,
    stiffness: &SparseStiffness,
    force: &DenseVector,
    boundary: &BoundaryState,
    linear_solve_mode: LinearSolveMode,
    role: Role,
    shared: &mut Option<SharedSparseFactor>,
) -> Result<LinearizedSolve, NonlinearIntegrationError> {
    let reduced = reduce_sparse_system_with_prescribed_displacements_binary64(
        stiffness,
        force,
        &boundary.dofs,
        &boundary.displacements,
    )?;
    let prescribed = boundary
        .dofs
        .iter()
        .copied()
        .zip(boundary.displacements.iter().copied())
        .collect::<Vec<_>>();
    // Sparse mode: one factor per iterate (step 3); dense scrutiny of a
    // pattern system (only reached through the test-only old coupling)
    // factors per solve.
    let checked = match linear_solve_mode {
        LinearSolveMode::SparseInteractive => assembly.solve_binary64_shared(
            stiffness,
            force,
            &reduced.free_dofs,
            &prescribed,
            shared,
        )?,
        LinearSolveMode::DenseScrutiny => assembly.solve_binary64(
            stiffness,
            force,
            &reduced.free_dofs,
            &prescribed,
            linear_solve_mode,
        )?,
    };
    let displacements = checked.displacements;
    let product_equilibrium = assembly.product_equilibrium_binary64(
        stiffness,
        force,
        &reduced.free_dofs,
        &prescribed,
        &displacements,
    )?;
    let sparse_evidence = match (role, linear_solve_mode) {
        (Role::Coupling, _) => sparse_evidence_unavailable(
            reduced.force.len(),
            "not observed: a coupling solve, whose reactions alone are read".to_string(),
            linear_solve_mode,
        ),
        (Role::Final, LinearSolveMode::SparseInteractive) => observe_sparse_entries(
            pattern_reduced_profile_entries(stiffness, &reduced.free_dofs),
            &reduced.force,
            None,
            linear_solve_mode,
        ),
        (Role::Final, LinearSolveMode::DenseScrutiny) => {
            let dense = pattern_reduced_dense(stiffness, &reduced.free_dofs);
            match solve_dense(&dense, &reduced.force) {
                Ok(legacy_dense) => observe_sparse_entries(
                    pattern_reduced_profile_entries(stiffness, &reduced.free_dofs),
                    &reduced.force,
                    Some(&legacy_dense),
                    linear_solve_mode,
                ),
                Err(error) => sparse_evidence_unavailable(
                    reduced.force.len(),
                    format!("legacy DEC050/053 dense reference unavailable: {error}"),
                    linear_solve_mode,
                ),
            }
        }
    };
    let reactions: DenseVector = stiffness
        .multiply(&displacements)?
        .into_iter()
        .zip(force.iter())
        .map(|(internal, applied)| internal - applied)
        .collect();
    for value in displacements.iter().chain(reactions.iter()) {
        validate_finite("computed displacement or reaction", *value)?;
    }
    let max_abs_free_dof_force_residual =
        max_abs_by_dof_group(&reactions, &reduced.free_dofs, true);
    let max_abs_free_dof_moment_residual =
        max_abs_by_dof_group(&reactions, &reduced.free_dofs, false);
    let max_abs_free_dof_work_residual =
        max_abs_free_dof_work_residual(&reactions, &displacements, &reduced.free_dofs);

    validate_finite("free DOF work residual", max_abs_free_dof_work_residual)?;
    Ok(LinearizedSolve {
        relative_motions: checked.relative_motions,
        product_equilibrium,
        structural_report: checked.report,
        displacements,
        reactions: checked.relative_reactions.unwrap_or(reactions),
        max_abs_free_dof_force_residual,
        max_abs_free_dof_moment_residual,
        max_abs_free_dof_work_residual,
        sparse_evidence,
    })
}

/// `direct_reduced_profile_entries` from the pattern: row r's stored free
/// columns c <= r, ascending (the free map is ascending, so this is the dense
/// order), nonzero values only, with the dense refusal of a non-finite entry.
fn pattern_reduced_profile_entries(
    stiffness: &SparseStiffness,
    free_dofs: &[usize],
) -> Result<Vec<SymmetricMatrixEntry>, String> {
    let mut position = vec![usize::MAX; stiffness.dimension()];
    for (reduced, &global) in free_dofs.iter().enumerate() {
        position[global] = reduced;
    }
    let mut entries = Vec::new();
    for (reduced_row, &global_row) in free_dofs.iter().enumerate() {
        for (global_col, value) in stiffness.row(global_row) {
            let reduced_col = position[global_col];
            if reduced_col == usize::MAX || reduced_col > reduced_row {
                continue;
            }
            if !value.is_finite() {
                return Err(format!(
                    "direct reduced sparse entry ({reduced_row}, {reduced_col}) is non-finite"
                ));
            }
            if value == 0.0 {
                continue;
            }
            entries.push(SymmetricMatrixEntry {
                row: reduced_row,
                col: reduced_col,
                value,
            });
        }
    }
    Ok(entries)
}

/// The dense reduced stiffness of the pattern's free block, for the legacy
/// dense LU observation (dense scrutiny of a pattern system only).
fn pattern_reduced_dense(stiffness: &SparseStiffness, free_dofs: &[usize]) -> DenseMatrix {
    let mut position = vec![usize::MAX; stiffness.dimension()];
    for (reduced, &global) in free_dofs.iter().enumerate() {
        position[global] = reduced;
    }
    let mut dense = vec![vec![0.0; free_dofs.len()]; free_dofs.len()];
    for (reduced_row, &global_row) in free_dofs.iter().enumerate() {
        for (global_col, value) in stiffness.row(global_row) {
            if position[global_col] != usize::MAX {
                dense[reduced_row][position[global_col]] = value;
            }
        }
    }
    dense
}

#[cfg(test)]
fn solve_linearized_system(
    stiffness: &DenseMatrix,
    force: &DenseVector,
    boundary: &BoundaryState,
    linear_solve_mode: LinearSolveMode,
) -> Result<LinearizedSolve, NonlinearIntegrationError> {
    solve_linearized_system_evidence(None, stiffness, force, boundary, linear_solve_mode)
}

fn solve_linearized_system_evidence(
    assembly: Option<&AssemblyEvidence>,
    stiffness: &DenseMatrix,
    force: &DenseVector,
    boundary: &BoundaryState,
    linear_solve_mode: LinearSolveMode,
) -> Result<LinearizedSolve, NonlinearIntegrationError> {
    let reduced = reduce_system_with_prescribed_displacements_binary64(
        stiffness,
        force,
        &boundary.dofs,
        &boundary.displacements,
    )?;
    let prescribed = boundary
        .dofs
        .iter()
        .copied()
        .zip(boundary.displacements.iter().copied())
        .collect::<Vec<_>>();
    let checked = if let Some(assembly) = assembly {
        assembly.solve_binary64(
            stiffness,
            force,
            &reduced.free_dofs,
            &prescribed,
            linear_solve_mode,
        )?
    } else {
        let original = StructuralSystem {
            stiffness,
            force,
            free_dofs: &reduced.free_dofs,
            prescribed: &prescribed,
            contributions: None,
            contribution_groups: None,
            symmetry: None,
        };
        match linear_solve_mode {
            LinearSolveMode::DenseScrutiny => {
                open_pipe_stress_frame_kernel::structural::solve_structural_dense_binary64(
                    &original,
                )?
            }
            LinearSolveMode::SparseInteractive => {
                structural_adapter::solve_structural_sparse_binary64(&original)?
            }
        }
    };
    let displacements = checked.displacements;
    let original = StructuralSystem {
        stiffness,
        force,
        free_dofs: &reduced.free_dofs,
        prescribed: &prescribed,
        contributions: assembly.map(|a| a.contributions.as_slice()),
        contribution_groups: assembly.map(|a| a.contribution_groups.as_slice()),
        symmetry: assembly.map(
            |a| open_pipe_stress_frame_kernel::structural::SymmetryEvidence {
                absolute_roundoff: &a.absolute_roundoff,
                operation_counts: &a.operation_counts,
                basis: "same retained structural assembly evidence",
            },
        ),
    };
    // The selected solve above already gates formation/factor/fidelity. Reuse
    // its caller's actual original K/f/u and full prescribed map for measurement.
    let product_equilibrium = product_equilibrium::evaluate(&original, &displacements)?;
    // DEC050/053 retains the legacy unscaled sparse factor/report basis as an
    // observation only; it never selects or rescues the structural solution.
    let sparse_evidence = match linear_solve_mode {
        LinearSolveMode::SparseInteractive => observe_sparse_linearized_solve(
            stiffness,
            &reduced.free_dofs,
            &reduced.force,
            None,
            linear_solve_mode,
        ),
        LinearSolveMode::DenseScrutiny => match solve_dense(&reduced.stiffness, &reduced.force) {
            Ok(legacy_dense) => observe_sparse_linearized_solve(
                stiffness,
                &reduced.free_dofs,
                &reduced.force,
                Some(&legacy_dense),
                linear_solve_mode,
            ),
            Err(error) => sparse_evidence_unavailable(
                reduced.force.len(),
                format!("legacy DEC050/053 dense reference unavailable: {error}"),
                linear_solve_mode,
            ),
        },
    };

    let reactions: DenseVector = multiply_matrix_vector(stiffness, &displacements)?
        .into_iter()
        .zip(force.iter())
        .map(|(internal, applied)| internal - applied)
        .collect();
    for value in displacements.iter().chain(reactions.iter()) {
        validate_finite("computed displacement or reaction", *value)?;
    }
    let max_abs_free_dof_force_residual =
        max_abs_by_dof_group(&reactions, &reduced.free_dofs, true);
    let max_abs_free_dof_moment_residual =
        max_abs_by_dof_group(&reactions, &reduced.free_dofs, false);
    let max_abs_free_dof_work_residual =
        max_abs_free_dof_work_residual(&reactions, &displacements, &reduced.free_dofs);

    validate_finite("free DOF work residual", max_abs_free_dof_work_residual)?;
    Ok(LinearizedSolve {
        relative_motions: checked.relative_motions,
        product_equilibrium,
        structural_report: checked.report,
        displacements,
        reactions: checked.relative_reactions.unwrap_or(reactions),
        max_abs_free_dof_force_residual,
        max_abs_free_dof_moment_residual,
        max_abs_free_dof_work_residual,
        sparse_evidence,
    })
}

fn observe_sparse_linearized_solve(
    global_stiffness: &DenseMatrix,
    free_dofs: &[usize],
    reduced_force: &[f64],
    dense_solution: Option<&[f64]>,
    linear_solve_mode: LinearSolveMode,
) -> SparseLinearSolveEvidence {
    observe_sparse_entries(
        direct_reduced_profile_entries(global_stiffness, free_dofs),
        reduced_force,
        dense_solution,
        linear_solve_mode,
    )
}

/// The DEC-050/053 observation of the given reduced entries.
fn observe_sparse_entries(
    entries: Result<Vec<SymmetricMatrixEntry>, String>,
    reduced_force: &[f64],
    dense_solution: Option<&[f64]>,
    linear_solve_mode: LinearSolveMode,
) -> SparseLinearSolveEvidence {
    let entries = match entries {
        Ok(entries) => entries,
        Err(error) => {
            return sparse_evidence_unavailable(reduced_force.len(), error, linear_solve_mode);
        }
    };

    match solve_symmetric_system_from_entries(reduced_force.len(), &entries, reduced_force) {
        Ok(sparse) => sparse_linear_solve_evidence(
            reduced_force.len(),
            &entries,
            reduced_force,
            &sparse.solution,
            &sparse,
            dense_solution,
            linear_solve_mode,
        ),
        Err(error) => {
            sparse_evidence_unavailable(reduced_force.len(), error.to_string(), linear_solve_mode)
        }
    }
}

fn sparse_linear_solve_evidence(
    reduced_dof_count: usize,
    entries: &[SymmetricMatrixEntry],
    reduced_force: &[f64],
    sparse_solution: &[f64],
    sparse: &open_pipe_stress_sparse_direct::SparseSolveResult,
    dense_solution: Option<&[f64]>,
    linear_solve_mode: LinearSolveMode,
) -> SparseLinearSolveEvidence {
    let max_abs_dense_sparse_solution_delta =
        dense_solution.map(|dense| max_abs_delta(dense, sparse_solution));
    let relative_dense_sparse_solution_delta =
        match (dense_solution, max_abs_dense_sparse_solution_delta) {
            (Some(dense), Some(delta)) => {
                let dense_scale = max_abs_value(dense);
                Some(if dense_scale > 0.0 {
                    delta / dense_scale
                } else {
                    delta
                })
            }
            _ => None,
        };
    let residual =
        max_abs_entry_residual(reduced_dof_count, entries, sparse_solution, reduced_force);
    if !residual.is_finite()
        || max_abs_dense_sparse_solution_delta.is_some_and(|v| !v.is_finite())
        || relative_dense_sparse_solution_delta.is_some_and(|v| !v.is_finite())
        || sparse
            .factorization
            .pivot_condition_ratio_estimate
            .is_some_and(|v| !v.is_finite())
    {
        return sparse_evidence_unavailable(
            reduced_dof_count,
            "nonfinite computed sparse scrutiny evidence".to_string(),
            linear_solve_mode,
        );
    }
    SparseLinearSolveEvidence {
        status: SparseEvidenceStatus::Observed,
        policy_ref: "DEC-053".to_string(),
        solver_mode: linear_solve_mode,
        solution_basis: linear_solve_mode.solution_basis(false).to_string(),
        assembly_basis: DEC050_DIRECT_REDUCED_PROFILE_ASSEMBLY_BASIS.to_string(),
        reduced_dof_count,
        original_max_half_bandwidth: Some(sparse.original_max_half_bandwidth),
        ordered_max_half_bandwidth: Some(sparse.ordered_max_half_bandwidth),
        original_profile_entry_count: Some(sparse.original_profile_entry_count),
        ordered_profile_entry_count: Some(sparse.ordered_profile_entry_count),
        nonpositive_pivot_count: Some(sparse.factorization.nonpositive_pivot_count),
        pivot_condition_ratio_estimate: sparse.factorization.pivot_condition_ratio_estimate,
        max_abs_dense_sparse_solution_delta,
        relative_dense_sparse_solution_delta,
        max_abs_sparse_residual: Some(max_abs_entry_residual(
            reduced_dof_count,
            entries,
            sparse_solution,
            reduced_force,
        )),
        failure_message: None,
    }
}

fn direct_reduced_profile_entries(
    global_stiffness: &DenseMatrix,
    free_dofs: &[usize],
) -> Result<Vec<SymmetricMatrixEntry>, String> {
    let mut entries = Vec::new();
    for (reduced_row, &global_row) in free_dofs.iter().enumerate() {
        for (reduced_col, &global_col) in free_dofs.iter().take(reduced_row + 1).enumerate() {
            let value = *global_stiffness
                .get(global_row)
                .and_then(|row| row.get(global_col))
                .ok_or_else(|| {
                    format!(
                        "free DOF map references global stiffness entry ({global_row}, {global_col}) outside matrix dimensions"
                    )
                })?;
            if !value.is_finite() {
                return Err(format!(
                    "direct reduced sparse entry ({reduced_row}, {reduced_col}) is non-finite"
                ));
            }
            if value == 0.0 {
                continue;
            }
            entries.push(SymmetricMatrixEntry {
                row: reduced_row,
                col: reduced_col,
                value,
            });
        }
    }
    Ok(entries)
}

fn sparse_evidence_unavailable(
    reduced_dof_count: usize,
    failure_message: String,
    linear_solve_mode: LinearSolveMode,
) -> SparseLinearSolveEvidence {
    SparseLinearSolveEvidence {
        status: SparseEvidenceStatus::Unavailable,
        policy_ref: "DEC-053".to_string(),
        solver_mode: linear_solve_mode,
        solution_basis: linear_solve_mode.solution_basis(false).to_string(),
        assembly_basis: DEC050_DIRECT_REDUCED_PROFILE_ASSEMBLY_BASIS.to_string(),
        reduced_dof_count,
        original_max_half_bandwidth: None,
        ordered_max_half_bandwidth: None,
        original_profile_entry_count: None,
        ordered_profile_entry_count: None,
        nonpositive_pivot_count: None,
        pivot_condition_ratio_estimate: None,
        max_abs_dense_sparse_solution_delta: None,
        relative_dense_sparse_solution_delta: None,
        max_abs_sparse_residual: None,
        failure_message: Some(failure_message),
    }
}

fn residual_observation(
    linearized: &LinearizedSolve,
    reactions: &[f64],
    previous: Option<&NonlinearFrameIteration>,
    active_set_changed_support_count: f64,
) -> NonlinearResidualObservation {
    NonlinearResidualObservation {
        active_set_changed_support_count,
        max_abs_translation_delta_from_previous: previous
            .map(|previous| {
                max_abs_delta_by_dof_group(&linearized.displacements, &previous.displacements, true)
            })
            .filter(|value| value.is_finite()),
        max_abs_rotation_delta_from_previous: previous
            .map(|previous| {
                max_abs_delta_by_dof_group(
                    &linearized.displacements,
                    &previous.displacements,
                    false,
                )
            })
            .filter(|value| value.is_finite()),
        max_abs_force_reaction_delta_from_previous: previous
            .map(|previous| max_abs_delta_by_dof_group(reactions, &previous.reactions, true))
            .filter(|value| value.is_finite()),
        max_abs_moment_reaction_delta_from_previous: previous
            .map(|previous| max_abs_delta_by_dof_group(reactions, &previous.reactions, false))
            .filter(|value| value.is_finite()),
        max_abs_free_dof_force_residual: linearized.max_abs_free_dof_force_residual,
        max_abs_free_dof_moment_residual: linearized.max_abs_free_dof_moment_residual,
        max_abs_free_dof_work_residual: linearized.max_abs_free_dof_work_residual,
    }
}

fn finite_max(left: f64, right: f64) -> f64 {
    if left.is_finite() && right.is_finite() {
        left.max(right)
    } else {
        f64::NAN
    }
}

fn max_abs_free_dof_work_residual(
    reactions: &[f64],
    displacements: &[f64],
    free_dofs: &[usize],
) -> f64 {
    free_dofs
        .iter()
        .map(|&dof| (reactions[dof] * displacements[dof]).abs())
        .fold(0.0, finite_max)
}

fn max_abs_delta_by_dof_group(current: &[f64], previous: &[f64], translations: bool) -> f64 {
    current
        .iter()
        .zip(previous.iter())
        .enumerate()
        .filter(|(index, _)| is_translation_dof_index(*index) == translations)
        .map(|(_, (current, previous))| (current - previous).abs())
        .fold(0.0, finite_max)
}

fn max_abs_delta(left: &[f64], right: &[f64]) -> f64 {
    left.iter()
        .zip(right.iter())
        .map(|(left, right)| (left - right).abs())
        .fold(0.0, finite_max)
}

fn max_abs_value(values: &[f64]) -> f64 {
    values.iter().copied().map(f64::abs).fold(0.0, finite_max)
}

fn max_abs_entry_residual(
    dimension: usize,
    entries: &[SymmetricMatrixEntry],
    solution: &[f64],
    force: &[f64],
) -> f64 {
    let mut internal = vec![0.0; dimension];
    for entry in entries {
        internal[entry.row] += entry.value * solution[entry.col];
        if entry.row != entry.col {
            internal[entry.col] += entry.value * solution[entry.row];
        }
    }
    internal
        .iter()
        .zip(force.iter())
        .map(|(internal, applied)| (internal - applied).abs())
        .fold(0.0, finite_max)
}

fn max_abs_by_dof_group(values: &[f64], dofs: &[usize], translations: bool) -> f64 {
    dofs.iter()
        .copied()
        .filter(|dof| is_translation_dof_index(*dof) == translations)
        .filter_map(|dof| values.get(dof).copied())
        .map(f64::abs)
        .fold(0.0, finite_max)
}

fn is_translation_dof_index(global_dof: usize) -> bool {
    matches!(global_dof % DOF_PER_NODE, 0 | 1 | 2)
}

/// `states` are the states the iterate was solved with: a one-way or lift-off
/// normal source gives a normal only while it is active in them.
/// `source_own`: by source support id, the own force of a derived normal's source
/// that is in a group (DEL-04-04); empty without groups.
/// The trial of each support in `supports`. A derived normal's source is looked up in
/// `all_supports`, the model's whole list: the source may be in a group while the
/// friction support is alone on its DOF (DEL-04-04; the second review's F-3).
#[allow(clippy::too_many_arguments)]
fn build_trial_states(
    supports: &[NonlinearSupport],
    all_supports: &[NonlinearSupport],
    states: &[SupportStateRecord],
    ground_motion: &[(String, f64)],
    displacements: &[f64],
    reactions: &[f64],
    friction_normals: &HashMap<&str, f64>,
    derived_friction_normals: &HashMap<&str, &DerivedFrictionNormalReaction>,
    source_own: &HashMap<String, f64>,
) -> Result<Vec<TrialSupportState>, NonlinearIntegrationError> {
    let mut trial_states = Vec::with_capacity(supports.len());
    for support in supports {
        let global_dof = node_dof_index(support.node_index, support.dof);
        // W-16 stage 2 (R-b): the trial is measured on fl(u_d - g_s) only when
        // the case moves the support's ground, so the no-motion path is
        // unchanged. A finite difference has the exact sign of u_d - g_s.
        let displacement = match ground_offset(ground_motion, &support.support_id) {
            Some(ground) => displacements[global_dof] - ground,
            None => displacements[global_dof],
        };
        let mut trial = TrialSupportState::new(
            support.support_id.clone(),
            displacement,
            reactions[global_dof],
        )?;
        if matches!(support.behavior, NonlinearSupportBehavior::Friction) {
            let normal = friction_normal_for_support(
                support,
                all_supports,
                states,
                reactions,
                friction_normals,
                derived_friction_normals,
                source_own,
            )?;
            trial = trial.with_friction_reactions(normal, reactions[global_dof])?;
        }
        trial_states.push(trial);
    }
    Ok(trial_states)
}

fn friction_normal_for_support(
    support: &NonlinearSupport,
    supports: &[NonlinearSupport],
    states: &[SupportStateRecord],
    reactions: &[f64],
    friction_normals: &HashMap<&str, f64>,
    derived_friction_normals: &HashMap<&str, &DerivedFrictionNormalReaction>,
    source_own: &HashMap<String, f64>,
) -> Result<f64, NonlinearIntegrationError> {
    if let Some(normal) = friction_normals.get(support.support_id.as_str()).copied() {
        return Ok(normal);
    }

    if let Some(source) = derived_friction_normals
        .get(support.support_id.as_str())
        .copied()
    {
        if let Some(&own) = (!source_own.is_empty()).then(|| source_own.get(&source.source_ref)).flatten() {
            return Ok(derived_friction_normal(supports, states, source, own));
        }
        let global_dof = node_dof_index(source.source_node_index, source.source_dof);
        let reaction = reactions.get(global_dof).copied().ok_or_else(|| {
            NonlinearIntegrationError::InvalidInput {
                detail: format!(
                    "derived friction normal source {} DOF {global_dof} is outside reaction vector",
                    source.source_ref
                ),
            }
        })?;
        return Ok(derived_friction_normal(supports, states, source, reaction));
    }

    Err(NonlinearSupportError::MissingFrictionData {
        support_id: support.support_id.clone(),
    }
    .into())
}

/// The bearing sense s of a derived friction normal's source when that source is
/// a one-way or lift-off support (+1 bearing with a positive reaction, -1 with a
/// negative one), with its support id. `None` means the source is not a
/// one-way or lift-off support; its normal keeps |R|.
fn nonlinear_normal_source<'a>(
    supports: &'a [NonlinearSupport],
    source: &DerivedFrictionNormalReaction,
) -> Option<(&'a str, f64)> {
    let named = supports
        .iter()
        .find(|support| support.support_id == source.source_ref)?;
    let sense = match named.behavior {
        NonlinearSupportBehavior::OneWay { active_when } => active_when,
        NonlinearSupportBehavior::LiftOff { contact_when } => contact_when,
        _ => return None,
    };
    let sign = match sense {
        ActivationSense::PositiveReaction => 1.0,
        ActivationSense::NegativeReaction => -1.0,
    };
    Some((named.support_id.as_str(), sign))
}

/// The friction normal a derived source gives at `reaction`, its reaction in the
/// published convention (DEL-04-04 REQ-012):
/// - every other source: |R|, as it always has been (including a gap at NI level);
/// - a one-way or lift-off source: exactly +0 unless it is active in `states`,
///   and while it is active, s·R where that is positive and +0 otherwise, so a
///   pulling reaction is never a normal.
pub fn derived_friction_normal(
    supports: &[NonlinearSupport],
    states: &[SupportStateRecord],
    source: &DerivedFrictionNormalReaction,
    reaction: f64,
) -> f64 {
    let Some((source_id, sense)) = nonlinear_normal_source(supports, source) else {
        return reaction.abs();
    };
    let active = states
        .iter()
        .any(|state| state.support_id == source_id && state.state == ActiveSetState::Active);
    let bearing = sense * reaction;
    if active && bearing > 0.0 {
        bearing
    } else {
        0.0
    }
}

fn multiply_matrix_vector(
    matrix: &DenseMatrix,
    vector: &[f64],
) -> Result<DenseVector, NonlinearIntegrationError> {
    if matrix.len() != vector.len() {
        return Err(NonlinearIntegrationError::InvalidInput {
            detail: format!(
                "matrix/vector multiply requires {} vector entries, got {}",
                matrix.len(),
                vector.len()
            ),
        });
    }
    let mut result = Vec::with_capacity(matrix.len());
    for row in matrix {
        if row.len() != vector.len() {
            return Err(NonlinearIntegrationError::InvalidInput {
                detail: "matrix/vector multiply requires a square matrix".to_string(),
            });
        }
        result.push(row.iter().zip(vector.iter()).map(|(a, b)| a * b).sum());
    }
    Ok(result)
}

/// Failure diagnostic for a non-converged loop exit that carries no
/// residual-based `NonConvergence` diagnostic from the active-set classifier.
///
/// These exits include a deferred first sliding force or an inadmissible exact
/// signed-normal branch reaching the existing iteration cap while the support
/// state-change residual is zero. The guard is written for every non-converged
/// exit so the `converged == false` -> visible-diagnostic contract does not
/// depend on which path produced the exit. Diagnostics only; no mechanics
/// change.
fn nonconverged_exit_diagnostic(
    iteration_count: usize,
    sliding_force_deferred: bool,
    derived_normal_branch_invalid: bool,
    final_states: &[SupportStateRecord],
) -> SolverDiagnostic {
    let cause = if sliding_force_deferred {
        "the sliding-seeded first iterate defers convergence so the bounded sliding-friction \
         force can be applied, and the iteration cap was reached before a post-deferral \
         iterate could be evaluated"
    } else if derived_normal_branch_invalid {
        "a derived-normal sliding-friction row remained outside its assumed exact signed-normal \
         branch when the iteration cap was reached"
    } else {
        "the loop exited before the active-set convergence check accepted an iterate"
    };
    let remediation = if sliding_force_deferred {
        "Raise max_iterations above 1 so the loop can evaluate an iterate after the deferred \
         sliding-force first iterate."
    } else if derived_normal_branch_invalid {
        "Raise max_iterations or review the coupled derived-normal friction configuration before \
         reuse."
    } else {
        "Raise max_iterations or review the nonlinear support configuration before reuse."
    };
    let state_summary = if final_states.is_empty() {
        "none".to_string()
    } else {
        final_states
            .iter()
            .map(|record| format!("{}={}", record.support_id, record.state.as_str()))
            .collect::<Vec<_>>()
            .join(",")
    };
    SolverDiagnostic::new(
        SolverDiagnosticCode::NonConvergence,
        DiagnosticSeverity::Failure,
        DiagnosticSource::SolverIteration,
        format!(
            "nonlinear active-set solve exited non-converged after {iteration_count} iteration(s) \
             without a residual-based nonconvergence diagnostic: {cause}; active-set states: \
             {state_summary}"
        ),
    )
    .with_remediation(remediation)
}

fn policy_diagnostics(convergence: &ConvergenceControl) -> Vec<SolverDiagnostic> {
    if convergence.emits_tbd_diagnostic() {
        vec![tolerance_policy_tbd_diagnostic().with_affected_ref(convergence.policy_ref.clone())]
    } else {
        Vec::new()
    }
}

fn validate_finite(name: &'static str, value: f64) -> Result<(), NonlinearIntegrationError> {
    if !value.is_finite() {
        return Err(NonlinearIntegrationError::InvalidInput {
            detail: format!("{name} must be finite, got {value}"),
        });
    }
    Ok(())
}

fn validate_nonnegative_finite(
    name: &'static str,
    value: f64,
) -> Result<(), NonlinearIntegrationError> {
    validate_finite(name, value)?;
    if value < 0.0 {
        return Err(NonlinearIntegrationError::InvalidInput {
            detail: format!("{name} must be nonnegative, got {value}"),
        });
    }
    Ok(())
}

fn normalize_required_id(
    value: impl Into<String>,
    field: &'static str,
) -> Result<String, NonlinearIntegrationError> {
    let value = value.into();
    let trimmed = value.trim();
    if trimmed.is_empty() || trimmed.eq_ignore_ascii_case("TBD") {
        return Err(NonlinearIntegrationError::InvalidInput {
            detail: format!("{field} must be explicit and not TBD"),
        });
    }
    Ok(trimmed.to_string())
}

#[cfg(test)]
mod component_identity_tests {
    use super::{assembled_loop_component_name, assembled_loop_component_version};

    #[test]
    fn component_identity_accessors_are_crate_constant_derived() {
        assert_eq!(
            assembled_loop_component_name(),
            "open_pipe_stress_nonlinear_integration"
        );
        assert!(!assembled_loop_component_version().trim().is_empty());
        // Semantic-version shape from the crate manifest, not free text.
        assert_eq!(
            assembled_loop_component_version()
                .split('.')
                .filter(|part| part.chars().all(|ch| ch.is_ascii_digit()) && !part.is_empty())
                .count(),
            3
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use open_pipe_stress_frame_kernel::{
        FrameDof, FrameElement, FrameNode, FrameSection, RX, RY, RZ, UX, UY, UZ,
    };
    use open_pipe_stress_nonlinear_supports::{ActivationSense, GapDirection};

    #[test]
    fn contact_recovery_warning_preserves_original_singular_seed_provenance() {
        for mode in [
            LinearSolveMode::DenseScrutiny,
            LinearSolveMode::SparseInteractive,
        ] {
            let mut input = contact_recovery_problem(
                ActiveSetState::Inactive,
                ActiveSetState::Inactive,
                false,
                4,
            );
            input.initial_states.reverse();
            input.nonlinear_supports.reverse();
            let solved = solve_active_set_frame_with_mode(&input, mode).unwrap();
            let warning = solved
                .diagnostics
                .iter()
                .find(|d| {
                    d.severity == DiagnosticSeverity::Warning && d.message.contains("all-active")
                })
                .unwrap();
            assert!(warning.message.contains("original_singular_pivot="));
            assert!(warning
                .message
                .contains("original_states=[root=inactive,tip=inactive]"));
            assert!(warning
                .message
                .contains("recovery_states=[root=active,tip=active]"));
            assert!(warning
                .message
                .contains("original_ground_dofs=[1, 2, 3, 4, 5, 7, 8, 9, 10, 11]"));
            assert!(warning
                .message
                .contains("recovery_ground_dofs=[0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11]"));
        }
    }

    // CONTACT_LATER_GUARD_FROZEN_BEGIN
    #[test]
    fn contact_recovery_later_changed_boundary_rejects_classifier_tolerance_one() {
        for mode in [
            LinearSolveMode::DenseScrutiny,
            LinearSolveMode::SparseInteractive,
        ] {
            let mut input = contact_recovery_problem(
                ActiveSetState::Inactive,
                ActiveSetState::Inactive,
                true,
                2,
            );
            input.convergence.residual_tolerance = 1.0;
            let result = solve_active_set_frame_with_mode(&input, mode).unwrap();
            assert!(!result.converged);
            assert_eq!(result.iterations.len(), 2);
            assert_eq!(
                result.iterations[0].active_set.changed_supports,
                vec!["tip".to_string()]
            );
            assert_eq!(
                result.iterations[1].active_set.changed_supports,
                vec!["root".to_string()]
            );
            assert!(result.iterations[1].active_set.converged);
            assert!(result
                .diagnostics
                .iter()
                .any(|d| d.code == SolverDiagnosticCode::NonConvergence));
            let mixed = solve_active_set_frame_with_mode(
                &contact_recovery_problem(
                    ActiveSetState::Inactive,
                    ActiveSetState::Active,
                    false,
                    4,
                ),
                mode,
            )
            .unwrap();
            assert!(mixed.converged);
            assert!(!mixed
                .diagnostics
                .iter()
                .any(|d| d.message.contains("all-active")));
        }
    }
    // CONTACT_LATER_GUARD_FROZEN_END

    // CONTACT_CLASS_FROZEN_BEGIN
    #[test]
    fn contact_recovery_signed_gap_one_way_lift_off_and_zero_conventions() {
        for mode in [
            LinearSolveMode::DenseScrutiny,
            LinearSolveMode::SparseInteractive,
        ] {
            for sign in [-1.0, 1.0] {
                for family in 0..3 {
                    let sense = if sign > 0.0 {
                        ActivationSense::NegativeReaction
                    } else {
                        ActivationSense::PositiveReaction
                    };
                    let contact = match family {
                        0 => NonlinearSupport::gap(
                            "root",
                            0,
                            FrameDof::Ux,
                            0.05,
                            if sign > 0.0 {
                                GapDirection::PositiveDisplacement
                            } else {
                                GapDirection::NegativeDisplacement
                            },
                        )
                        .unwrap(),
                        1 => NonlinearSupport::one_way("root", 0, FrameDof::Ux, sense),
                        _ => NonlinearSupport::lift_off("root", 0, FrameDof::Ux, sense),
                    };
                    let mut input = two_node_axial_problem(
                        vec![contact],
                        vec![SupportStateRecord::new("root", ActiveSetState::Inactive)],
                        1,
                    );
                    input.base_restrained_dofs.retain(|dof| *dof != 0);
                    input.force[6] = sign * 10.0;
                    let solved = solve_active_set_frame_with_mode(&input, mode).unwrap();
                    assert!(solved.converged);
                    let gap = if family == 0 { sign * 0.05 } else { 0.0 };
                    assert!((solved.displacements[0] - gap).abs() < 1e-10);
                    assert!((solved.displacements[6] - (gap + sign * 0.1)).abs() < 1e-10);
                    assert!((solved.reactions[0] + sign * 10.0).abs() < 1e-10);
                    input.force[6] = 0.0;
                    let zero = solve_active_set_frame_with_mode(&input, mode).unwrap();
                    assert_eq!(
                        zero.final_states[0].state,
                        if family == 0 {
                            ActiveSetState::Active
                        } else {
                            ActiveSetState::Inactive
                        }
                    );
                    assert_eq!(zero.converged, family == 0);
                }
            }
        }
    }
    // CONTACT_CLASS_FROZEN_END

    #[test]
    fn successor_completion_receipt_rejects_public_report_and_source_mutations() {
        for mode in [
            LinearSolveMode::DenseScrutiny,
            LinearSolveMode::SparseInteractive,
        ] {
            let input = two_node_axial_problem(vec![], vec![], 4);
            let springs = vec![(6, 25.0), (6, 75.0)];
            let solved =
                solve_active_set_frame_with_mode_and_springs(&input, mode, &springs).unwrap();
            assert!(product_selected_state_is_qualified(&input, &springs, &solved).unwrap());
            let mut empty = solved.clone();
            let last = empty.iterations.last_mut().unwrap();
            last.structural_report.residual_rows.clear();
            last.product_equilibrium.rows.clear();
            last.product_equilibrium.work_rows.clear();
            assert!(!product_selected_state_is_qualified(&input, &springs, &empty).unwrap());
            let mut work = solved.clone();
            work.iterations
                .last_mut()
                .unwrap()
                .product_equilibrium
                .work_rows
                .clear();
            assert!(!product_selected_state_is_qualified(&input, &springs, &work).unwrap());
            let mut unknown = solved.clone();
            unknown
                .iterations
                .last_mut()
                .unwrap()
                .structural_report
                .policy = "unknown-structural-policy";
            assert!(!product_selected_state_is_qualified(&input, &springs, &unknown).unwrap());
            let mut unknown = solved.clone();
            unknown
                .iterations
                .last_mut()
                .unwrap()
                .product_equilibrium
                .policy = "unknown-equilibrium-policy";
            assert!(!product_selected_state_is_qualified(&input, &springs, &unknown).unwrap());
            let mut coverage = solved.clone();
            let last = coverage.iterations.last_mut().unwrap();
            last.structural_report.residual_rows[0].global_dof = 7;
            last.product_equilibrium.rows[0].global_dof = 7;
            last.product_equilibrium.work_rows[0].global_dof = 7;
            assert!(!product_selected_state_is_qualified(&input, &springs, &coverage).unwrap());
            let mut force = input.clone();
            force.force[6] += 1.0;
            assert!(!product_selected_state_is_qualified(&force, &springs, &solved).unwrap());
            let mut source = input.clone();
            source.elements[0].section.elastic_modulus *= 2.0;
            assert!(!product_selected_state_is_qualified(&source, &springs, &solved).unwrap());
            let mut boundary = input.clone();
            boundary.base_restrained_dofs.push(6);
            assert!(!product_selected_state_is_qualified(&boundary, &springs, &solved).unwrap());
            assert!(
                !product_selected_state_is_qualified(&input, &[(6, 26.0), (6, 75.0)], &solved)
                    .unwrap()
            );
            assert!(
                !product_selected_state_is_qualified(&input, &[(6, 75.0), (6, 25.0)], &solved)
                    .unwrap()
            );
            let mut applied = solved.clone();
            applied
                .iterations
                .last_mut()
                .unwrap()
                .applied_sliding_friction_forces
                .push(AppliedSlidingFrictionForce {
                    support_id: "forged".into(),
                    global_dof: 6,
                    force: 1.0,
                });
            assert!(!product_selected_state_is_qualified(&input, &springs, &applied).unwrap());
            let mut state = solved.clone();
            state.displacements[6] = 0.0;
            state.iterations.last_mut().unwrap().displacements[6] = 0.0;
            assert!(!product_selected_state_is_qualified(&input, &springs, &state).unwrap());
            // Public edits of a clone cannot alter the original opaque receipt.
            assert!(product_selected_state_is_qualified(&input, &springs, &solved).unwrap());
        }
    }

    #[test]
    fn successor_completion_receipt_accepts_legitimate_empty_free_partition() {
        for mode in [
            LinearSolveMode::DenseScrutiny,
            LinearSolveMode::SparseInteractive,
        ] {
            let mut input = two_node_axial_problem(vec![], vec![], 4);
            input.base_restrained_dofs.push(6);
            let springs = vec![(6, 25.0)];
            let solved =
                solve_active_set_frame_with_mode_and_springs(&input, mode, &springs).unwrap();
            let final_iteration = solved.iterations.last().unwrap();
            assert!(final_iteration.product_equilibrium.rows.is_empty());
            assert!(final_iteration.product_equilibrium.work_rows.is_empty());
            assert!(product_selected_state_is_qualified(&input, &springs, &solved).unwrap());
            let mut force = input.clone();
            force.force[6] += 1.0;
            assert!(!product_selected_state_is_qualified(&force, &springs, &solved).unwrap());
        }
    }

    #[test]
    fn successor_rechecks_contact_admissibility_even_when_equations_and_count_flags_pass() {
        for mode in [
            LinearSolveMode::DenseScrutiny,
            LinearSolveMode::SparseInteractive,
        ] {
            let input =
                contact_recovery_problem(ActiveSetState::Active, ActiveSetState::Active, true, 1);
            let mut trial = solve_active_set_frame_with_mode(&input, mode).unwrap();
            assert!(!trial.converged);
            assert!(trial.iterations[0].product_equilibrium.passed);
            assert!(trial.iterations[0]
                .structural_report
                .residual_rows
                .iter()
                .all(|row| row.passed));
            // Retain actual same-boundary K/f/u/reactions. Corrupt only the
            // claimed classification/convergence flags to accept the authored
            // active contact state despite its inadmissible reaction sign.
            trial.final_states = input.initial_states.clone();
            trial.converged = true;
            trial.iterations[0].active_set.changed_supports.clear();
            trial.iterations[0].active_set.residual_norm = 0.0;
            trial.iterations[0].active_set.states = trial.final_states.clone();
            assert!(!product_selected_state_conditions(&input, &trial).unwrap());
            assert!(!product_selected_state_is_qualified(&input, &[], &trial).unwrap());
        }
    }

    #[test]
    fn integrity_contact_seed_cannot_hide_arbitrary_zero_diagonal_negative_energy() {
        for mode in [
            LinearSolveMode::DenseScrutiny,
            LinearSolveMode::SparseInteractive,
        ] {
            let mut input = contact_recovery_problem(
                ActiveSetState::Inactive,
                ActiveSetState::Inactive,
                false,
                4,
            );
            input.elements.clear();
            let mut matrix = [[0.0; 12]; 12];
            for i in 0..12 {
                matrix[i][i] = 1.0;
            }
            matrix[0][0] = 0.0;
            matrix[6][6] = 0.0;
            matrix[0][6] = 1.0;
            matrix[6][0] = 1.0;
            // Along [u0,u6]=[1,-1], exact quadratic energy is -2.
            // Activating both contacts could conceal that free subproblem.
            input.curved_bend_elements =
                vec![CurvedBendStiffnessElement::new("explicit-indefinite", 0, 1, matrix).unwrap()];
            let result = solve_active_set_frame_with_mode(&input, mode);
            assert!(
                matches!(result, Err(NonlinearIntegrationError::Structural(_))),
                "{result:?}"
            );
        }
    }

    #[test]
    fn integrity_contact_seed_rejects_nonrank_and_unqualified_failure_causes() {
        use structural_adapter::permits_contact_seed_trial;
        let zero = StructuralError::NumericallyUnresolved {
            reason: "zero original diagonal; no physical nullity inferred",
            global_dof: Some(0),
        };
        assert!(!permits_contact_seed_trial(&zero, false));
        for error in [
            StructuralError::Range("product overflow or underflow"),
            StructuralError::Asymmetric {
                row: 0,
                col: 1,
                relative_skew: 1.0,
            },
            StructuralError::NegativeEnergy {
                direction: vec![1.0, -1.0],
                energy: -2.0,
                allowance: 0.0,
            },
            StructuralError::NumericallyUnresolved {
                reason:
                    "positive diagonal contribution absorbed by assembly; stabilization unresolved",
                global_dof: Some(0),
            },
            StructuralError::NumericallyUnresolved {
                reason: "contribution-preserved intended free action failed",
                global_dof: None,
            },
        ] {
            assert!(!permits_contact_seed_trial(&error, true));
        }
    }

    // CONTACT_RECOVERY_FROZEN_BEGIN
    fn contact_recovery_problem(
        root: ActiveSetState,
        tip: ActiveSetState,
        reverse: bool,
        cap: usize,
    ) -> NonlinearFrameSolveInput {
        let supports = vec![
            NonlinearSupport::gap(
                "root",
                0,
                FrameDof::Ux,
                0.05,
                GapDirection::PositiveDisplacement,
            )
            .unwrap(),
            NonlinearSupport::gap(
                "tip",
                1,
                FrameDof::Ux,
                0.20,
                GapDirection::PositiveDisplacement,
            )
            .unwrap(),
        ];
        let mut input = two_node_axial_problem(
            supports,
            vec![
                SupportStateRecord::new("root", root),
                SupportStateRecord::new("tip", tip),
            ],
            cap,
        );
        input.base_restrained_dofs.retain(|dof| *dof != 0);
        if reverse {
            input.force[6] = -10.0;
        }
        input
    }

    #[test]
    fn contact_recovery_two_gap_independent_oracle_seeds_order_modes() {
        for mode in [
            LinearSolveMode::DenseScrutiny,
            LinearSolveMode::SparseInteractive,
        ] {
            for root in [ActiveSetState::Active, ActiveSetState::Inactive] {
                for tip in [ActiveSetState::Active, ActiveSetState::Inactive] {
                    for reverse_order in [false, true] {
                        let mut input = contact_recovery_problem(root, tip, false, 4);
                        if reverse_order {
                            input.nonlinear_supports.reverse();
                            input.initial_states.reverse();
                        }
                        let solved = solve_active_set_frame_with_mode(&input, mode).unwrap();
                        assert!(solved.converged);
                        for (actual, expected) in [
                            (solved.displacements[0], 0.05),
                            (solved.displacements[6], 0.15),
                            (solved.reactions[0], -10.0),
                            (solved.reactions[6], 0.0),
                        ] {
                            assert!((actual - expected).abs() < 1e-10);
                        }
                        assert_eq!(
                            solved.final_states,
                            vec![
                                SupportStateRecord::new("root", ActiveSetState::Active),
                                SupportStateRecord::new("tip", ActiveSetState::Inactive)
                            ]
                        );
                        if root == ActiveSetState::Inactive && tip == ActiveSetState::Inactive {
                            let first = &solved.iterations[0];
                            assert_eq!(first.iteration, 1);
                            assert!((first.reactions[0] + 15.0).abs() < 1e-10);
                            assert!((first.reactions[6] - 5.0).abs() < 1e-10);
                            assert_eq!(first.active_set.changed_supports, vec!["tip".to_string()]);
                            assert!(solved.diagnostics.iter().any(|d| d.severity
                                == DiagnosticSeverity::Warning
                                && d.message.contains("all-active")
                                && d.message.contains("first")
                                && d.message.contains(mode.as_str())));
                        }
                    }
                }
            }
        }
    }

    #[test]
    fn contact_recovery_caps_and_later_singularity_are_honest() {
        for mode in [
            LinearSolveMode::DenseScrutiny,
            LinearSolveMode::SparseInteractive,
        ] {
            let mut stable = contact_recovery_problem(
                ActiveSetState::Inactive,
                ActiveSetState::Inactive,
                false,
                1,
            );
            stable.nonlinear_supports.pop();
            stable.initial_states.pop();
            let solved = solve_active_set_frame_with_mode(&stable, mode).unwrap();
            assert!(solved.converged);
            assert_eq!(solved.iterations.len(), 1);
            let mut changing = contact_recovery_problem(
                ActiveSetState::Inactive,
                ActiveSetState::Inactive,
                false,
                2,
            );
            changing.convergence.residual_tolerance = 1.0;
            let solved = solve_active_set_frame_with_mode(&changing, mode).unwrap();
            assert!(solved.converged);
            assert_eq!(solved.iterations.len(), 2);
            changing.convergence.max_iterations = 1;
            let capped = solve_active_set_frame_with_mode(&changing, mode).unwrap();
            assert!(!capped.converged);
            assert!(capped
                .diagnostics
                .iter()
                .any(|d| d.code == SolverDiagnosticCode::NonConvergence));
            let reverse =
                contact_recovery_problem(ActiveSetState::Inactive, ActiveSetState::Active, true, 4);
            assert!(matches!(
                solve_active_set_frame_with_mode(
                    &contact_recovery_problem(
                        ActiveSetState::Active,
                        ActiveSetState::Active,
                        true,
                        4
                    ),
                    mode
                ),
                Err(NonlinearIntegrationError::Structural(
                    StructuralError::Mechanism { .. }
                ))
            ));
            assert!(matches!(
                solve_active_set_frame_with_mode(&reverse, mode),
                Err(NonlinearIntegrationError::Structural(
                    StructuralError::Mechanism { .. }
                ))
            ));
            let mut reverse_cap = reverse.clone();
            reverse_cap.convergence.max_iterations = 2;
            reverse_cap.convergence.residual_tolerance = 0.0;
            let released = solve_active_set_frame_with_mode(&reverse_cap, mode).unwrap();
            assert!(!released.converged);
            assert_eq!(
                released.iterations[0].active_set.changed_supports,
                vec!["root".to_string(), "tip".to_string()]
            );
            assert_eq!(
                released.iterations[1].active_set.changed_supports,
                vec!["root".to_string()]
            );
        }
    }

    #[test]
    fn contact_recovery_invalid_classes_do_not_rescue_and_springs_survive() {
        let original =
            contact_recovery_problem(ActiveSetState::Inactive, ActiveSetState::Inactive, false, 4);
        for case in 0..7 {
            let mut input = original.clone();
            match case {
                0 => input.nonlinear_supports[0].dof = FrameDof::Rx,
                1 => input.initial_states[0].state = ActiveSetState::Sticking,
                2 => input.nonlinear_supports[0].gap = Some(f64::NAN),
                3 => {
                    input.nonlinear_supports[1].node_index = 0;
                }
                4 => {
                    input.base_restrained_dofs.push(0);
                    input
                        .base_restrained_dofs
                        .retain(|dof| *dof != 1 && *dof != 7);
                }
                5 => input.nonlinear_supports[0].node_index = 2,
                _ => input.nonlinear_supports[0].behavior = NonlinearSupportBehavior::Friction,
            }
            assert!(
                solve_active_set_frame(&input).is_err(),
                "invalid eligibility case {case}"
            );
        }
        let mut spring = original;
        spring.nonlinear_supports.clear();
        spring.initial_states.clear();
        let solved = solve_active_set_frame_with_mode_and_springs(
            &spring,
            LinearSolveMode::SparseInteractive,
            &[(0, 200.0)],
        )
        .unwrap();
        assert!(solved.converged);
        assert!((solved.displacements[0] - 0.05).abs() < 1e-10);
        assert!((solved.displacements[6] - 0.15).abs() < 1e-10);
    }
    // CONTACT_RECOVERY_FROZEN_END

    /// R-4 §3.7 S6: the loop assembles an objective connector beside the
    /// frame (the blanket refusal is lifted), and a connector naming a node
    /// outside the model is refused by name at the execution boundary.
    #[test]
    fn s6_connectors_are_assembled_and_an_out_of_range_connector_is_refused() {
        use open_pipe_stress_frame_kernel::connector::{ConnectorAttachment, ObjectiveConnector, ScaledWorkMatrix};
        let identity = [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]];
        let mut upper = [0.0; 21];
        for (index, value) in [0, 6, 11, 15, 18, 20].into_iter().zip([50.0, 50.0, 50.0, 5.0, 5.0, 5.0]) {
            upper[index] = value;
        }
        let connector = |j: usize, x: f64| {
            ObjectiveConnector::new(
                FrameNode::new(1, [1.0, 0.0, 0.0]).unwrap(),
                FrameNode::new(j, [x, 0.0, 0.0]).unwrap(),
                ConnectorAttachment::global([0.0; 3]),
                ConnectorAttachment::global([0.0; 3]),
                identity,
                ScaledWorkMatrix { upper_triangle: upper, translation_scale: 1.0 },
                [0.0; 6],
            )
            .unwrap()
        };
        let mut outside = two_node_axial_problem(vec![], vec![], 4);
        outside.connectors = vec![connector(2, 2.0)];
        match solve_active_set_frame(&outside) {
            Err(NonlinearIntegrationError::InvalidInput { detail }) => {
                assert!(detail.contains("objective connector 0 names node index 2"), "{detail}")
            }
            other => panic!("{other:?}"),
        }
        // Node 2 held: the bar (EA/L = 100) and the connector's axial 50 N/m
        // share the 10 N load at node 1, u = 10/150.
        let mut held = two_node_axial_problem(vec![], vec![], 4);
        held.node_count = 3;
        held.force.resize(3 * DOF_PER_NODE, 0.0);
        held.base_restrained_dofs.extend(2 * DOF_PER_NODE..3 * DOF_PER_NODE);
        held.connectors = vec![connector(2, 2.0)];
        for mode in [LinearSolveMode::SparseInteractive, LinearSolveMode::DenseScrutiny] {
            let solved = solve_active_set_frame_with_mode_and_springs(&held, mode, &[]).unwrap();
            assert!(solved.converged);
            let u = solved.displacements[node_dof_index(1, FrameDof::Ux)];
            assert!((u - 10.0 / 150.0).abs() <= 1e-12, "{mode:?}: {u}");
        }
    }

    fn two_node_axial_problem(
        nonlinear_supports: Vec<NonlinearSupport>,
        initial_states: Vec<SupportStateRecord>,
        max_iterations: usize,
    ) -> NonlinearFrameSolveInput {
        let node_i = FrameNode::new(0, [0.0, 0.0, 0.0]).unwrap();
        let node_j = FrameNode::new(1, [1.0, 0.0, 0.0]).unwrap();
        let section = FrameSection::new(100.0, 40.0, 1.0, 1.0, 1.0, 1.0).unwrap();
        let element = FrameElement::new(node_i, node_j, section, [0.0, 1.0, 0.0]).unwrap();
        let mut force = vec![0.0; 2 * DOF_PER_NODE];
        force[node_dof_index(1, FrameDof::Ux)] = 10.0;

        NonlinearFrameSolveInput {

            base_prescribed: Vec::new(),

            ground_motion: Vec::new(),
            node_count: 2,
            elements: vec![element],
            connectors: Vec::new(),
            curved_bend_elements: Vec::new(),
            force,
            base_restrained_dofs: vec![
                node_dof_index(0, FrameDof::Ux),
                node_dof_index(0, FrameDof::Uy),
                node_dof_index(0, FrameDof::Uz),
                node_dof_index(0, FrameDof::Rx),
                node_dof_index(0, FrameDof::Ry),
                node_dof_index(0, FrameDof::Rz),
                node_dof_index(1, FrameDof::Uy),
                node_dof_index(1, FrameDof::Uz),
                node_dof_index(1, FrameDof::Rx),
                node_dof_index(1, FrameDof::Ry),
                node_dof_index(1, FrameDof::Rz),
            ],
            nonlinear_supports,
            initial_states,
            friction_normal_reactions: Vec::new(),
            derived_friction_normal_reactions: Vec::new(),
            convergence: ConvergenceControl::new(
                "DEC-046-fixture-active-set-count-tightening",
                ConvergencePolicyStatus::Accepted,
                0.0,
                0.0,
                max_iterations,
            )
            .unwrap(),
        }
    }

    fn scalar_friction_problem(
        force_x: f64,
        normal: f64,
        coefficient: f64,
        seed: ActiveSetState,
        max_iterations: usize,
    ) -> NonlinearFrameSolveInput {
        let support_id = "F";
        let support = NonlinearSupport::friction(support_id, 1, FrameDof::Ux, coefficient).unwrap();
        let mut input = two_node_axial_problem(
            vec![support],
            vec![SupportStateRecord::new(support_id, seed)],
            max_iterations,
        );
        input.force[node_dof_index(1, FrameDof::Ux)] = force_x;
        input.friction_normal_reactions =
            vec![FrictionNormalReaction::new(support_id, normal).unwrap()];
        input
    }

    fn two_explicit_friction_rows_problem(
        seed: ActiveSetState,
        support_order: [&str; 2],
        max_iterations: usize,
    ) -> NonlinearFrameSolveInput {
        let mut stiffness = [[0.0; ELEMENT_DOF]; ELEMENT_DOF];
        for (index, row) in stiffness.iter_mut().enumerate() {
            row[index] = 100.0;
        }
        let slot =
            CurvedBendStiffnessElement::new("two-explicit-friction-rows", 0, 1, stiffness).unwrap();
        let mut force = vec![0.0; 2 * DOF_PER_NODE];
        force[node_dof_index(1, FrameDof::Ux)] = 1.0;
        force[node_dof_index(1, FrameDof::Uy)] = 10.0;
        let support_for = |id: &str| match id {
            "F-SUB" => NonlinearSupport::friction("F-SUB", 1, FrameDof::Ux, 0.3).unwrap(),
            "F-SUPER" => NonlinearSupport::friction("F-SUPER", 1, FrameDof::Uy, 0.3).unwrap(),
            _ => unreachable!(),
        };

        NonlinearFrameSolveInput {

            base_prescribed: Vec::new(),

            ground_motion: Vec::new(),
            node_count: 2,
            elements: Vec::new(),
            connectors: Vec::new(),
            curved_bend_elements: vec![slot],
            force,
            base_restrained_dofs: (0..2 * DOF_PER_NODE)
                .filter(|dof| {
                    *dof != node_dof_index(1, FrameDof::Ux)
                        && *dof != node_dof_index(1, FrameDof::Uy)
                })
                .collect(),
            nonlinear_supports: support_order.iter().map(|id| support_for(id)).collect(),
            initial_states: support_order
                .iter()
                .map(|id| SupportStateRecord::new(*id, seed))
                .collect(),
            friction_normal_reactions: support_order
                .iter()
                .map(|id| FrictionNormalReaction::new(*id, 10.0).unwrap())
                .collect(),
            derived_friction_normal_reactions: Vec::new(),
            convergence: ConvergenceControl::new(
                "DEC-046-two-explicit-friction-rows",
                ConvergencePolicyStatus::Accepted,
                0.0,
                0.0,
                max_iterations,
            )
            .unwrap(),
        }
    }

    fn adjacent_positive_f64(value: f64, upward: bool) -> f64 {
        assert!(value.is_finite() && value > 0.0);
        f64::from_bits(if upward {
            value.to_bits() + 1
        } else {
            value.to_bits() - 1
        })
    }

    #[test]
    fn scalar_friction_final_state_is_seed_mode_and_load_sign_independent() {
        for force_x in [1.0, -1.0] {
            for seed in [ActiveSetState::Sticking, ActiveSetState::Sliding] {
                for mode in [
                    LinearSolveMode::SparseInteractive,
                    LinearSolveMode::DenseScrutiny,
                ] {
                    let input = scalar_friction_problem(force_x, 10.0, 0.3, seed, 4);
                    let result = solve_active_set_frame_with_mode(&input, mode).unwrap();
                    assert!(
                        result.converged,
                        "force={force_x} seed={seed:?} mode={mode:?}"
                    );
                    assert_eq!(result.final_states[0].state, ActiveSetState::Sticking);
                    assert_eq!(result.displacements[node_dof_index(1, FrameDof::Ux)], 0.0);
                    assert_eq!(result.reactions[node_dof_index(1, FrameDof::Ux)], -force_x);
                    assert!(result
                        .iterations
                        .last()
                        .unwrap()
                        .applied_sliding_friction_forces
                        .is_empty());
                    assert_eq!(
                        result.iterations.len(),
                        if seed == ActiveSetState::Sliding {
                            3
                        } else {
                            1
                        }
                    );
                }
            }
        }
    }

    #[test]
    fn scalar_friction_exact_boundary_has_no_hidden_tolerance() {
        let limit = 0.3 * 10.0;
        for (magnitude, expected_state) in [
            (
                adjacent_positive_f64(limit, false),
                ActiveSetState::Sticking,
            ),
            (limit, ActiveSetState::Sticking),
            (adjacent_positive_f64(limit, true), ActiveSetState::Sliding),
        ] {
            for sign in [1.0, -1.0] {
                for seed in [ActiveSetState::Sticking, ActiveSetState::Sliding] {
                    for mode in [
                        LinearSolveMode::SparseInteractive,
                        LinearSolveMode::DenseScrutiny,
                    ] {
                        let force_x = sign * magnitude;
                        let input = scalar_friction_problem(force_x, 10.0, 0.3, seed, 4);
                        let result = solve_active_set_frame_with_mode(&input, mode).unwrap();
                        assert!(result.converged);
                        assert_eq!(result.final_states[0].state, expected_state);
                        let displacement = result.displacements[node_dof_index(1, FrameDof::Ux)];
                        if expected_state == ActiveSetState::Sticking {
                            assert_eq!(displacement, 0.0);
                            assert_eq!(result.reactions[node_dof_index(1, FrameDof::Ux)], -force_x);
                            assert!(result
                                .iterations
                                .last()
                                .unwrap()
                                .applied_sliding_friction_forces
                                .is_empty());
                        } else {
                            let applied = &result
                                .iterations
                                .last()
                                .unwrap()
                                .applied_sliding_friction_forces;
                            assert_eq!(applied.len(), 1);
                            assert!(displacement * sign > 0.0);
                            assert!(applied[0].force * displacement < 0.0);
                        }
                    }
                }
            }
        }
    }

    #[test]
    fn scalar_super_limit_slide_retains_two_iteration_result() {
        for force_x in [10.0, -10.0] {
            for seed in [ActiveSetState::Sticking, ActiveSetState::Sliding] {
                for mode in [
                    LinearSolveMode::SparseInteractive,
                    LinearSolveMode::DenseScrutiny,
                ] {
                    let input = scalar_friction_problem(force_x, 10.0, 0.3, seed, 4);
                    let result = solve_active_set_frame_with_mode(&input, mode).unwrap();
                    assert!(result.converged);
                    assert_eq!(result.iterations.len(), 2);
                    assert_eq!(result.final_states[0].state, ActiveSetState::Sliding);
                    let displacement = result.displacements[node_dof_index(1, FrameDof::Ux)];
                    let friction = result.reactions[node_dof_index(1, FrameDof::Ux)];
                    assert!((displacement - force_x.signum() * 0.07).abs() <= 1.0e-12);
                    assert!((friction + force_x.signum() * 3.0).abs() <= 1.0e-12);
                    assert!((friction * displacement + 0.21).abs() <= 1.0e-12);
                }
            }
        }
    }

    #[test]
    fn zero_limit_is_released_without_an_applied_force_record() {
        for force_x in [1.0, -1.0] {
            for seed in [ActiveSetState::Sticking, ActiveSetState::Sliding] {
                for mode in [
                    LinearSolveMode::SparseInteractive,
                    LinearSolveMode::DenseScrutiny,
                ] {
                    let input = scalar_friction_problem(force_x, 10.0, 0.0, seed, 4);
                    let result = solve_active_set_frame_with_mode(&input, mode).unwrap();
                    assert!(result.converged);
                    assert_eq!(result.final_states[0].state, ActiveSetState::Sliding);
                    assert_eq!(
                        result.displacements[node_dof_index(1, FrameDof::Ux)],
                        force_x / 100.0
                    );
                    assert!(result
                        .iterations
                        .iter()
                        .all(|iteration| iteration.applied_sliding_friction_forces.is_empty()));
                }
            }
        }
    }

    #[test]
    fn noncompressive_explicit_normal_is_inactive_and_force_free() {
        for normal in [0.0, -10.0] {
            for seed in [ActiveSetState::Sticking, ActiveSetState::Sliding] {
                for mode in [
                    LinearSolveMode::SparseInteractive,
                    LinearSolveMode::DenseScrutiny,
                ] {
                    let input = scalar_friction_problem(1.0, normal, 0.3, seed, 4);
                    let result = solve_active_set_frame_with_mode(&input, mode).unwrap();
                    assert!(result.converged);
                    assert_eq!(result.final_states[0].state, ActiveSetState::Inactive);
                    assert_eq!(result.displacements[node_dof_index(1, FrameDof::Ux)], 0.01);
                    assert!(result
                        .iterations
                        .iter()
                        .all(|iteration| iteration.applied_sliding_friction_forces.is_empty()));
                }
            }
        }
    }

    #[test]
    fn sliding_branch_resolution_uses_current_force_and_motion_evidence() {
        let support = NonlinearSupport::friction("F", 1, FrameDof::Ux, 0.3).unwrap();
        let states = vec![SupportStateRecord::new("F", ActiveSetState::Sliding)];
        let trial = |displacement: f64, normal: f64, tangential: f64| {
            vec![TrialSupportState::new("F", displacement, tangential)
                .unwrap()
                .with_friction_reactions(normal, tangential)
                .unwrap()]
        };
        let evidence = |applied_force: Option<f64>, derived_admissible: bool| {
            vec![SlidingFrictionEvidence {
                support_id: "F".to_string(),
                applied_force,
                derived_normal_branch_admissible: derived_admissible,
            }]
        };

        let warm_start = resolve_sliding_friction_states(
            std::slice::from_ref(&support),
            &states,
            &trial(0.01, 10.0, 0.0),
            &evidence(None, true),
            true,
        )
        .unwrap();
        assert_eq!(warm_start.states[0].state, ActiveSetState::Sliding);

        let valid = resolve_sliding_friction_states(
            std::slice::from_ref(&support),
            &states,
            &trial(0.07, 10.0, -3.0),
            &evidence(Some(-3.0), true),
            false,
        )
        .unwrap();
        assert_eq!(valid.states[0].state, ActiveSetState::Sliding);
        assert!(valid.tangential_branches_admissible);

        let normal_branch_only = resolve_sliding_friction_states(
            std::slice::from_ref(&support),
            &states,
            &trial(-0.02, 10.0, -3.0),
            &evidence(Some(-3.0), false),
            false,
        )
        .unwrap();
        assert_eq!(normal_branch_only.states[0].state, ActiveSetState::Sliding);
        assert!(normal_branch_only.tangential_branches_admissible);

        let above_limit = adjacent_positive_f64(3.0, true);
        let roundoff_shaped = trial(0.01, 10.0, -above_limit);
        assert_eq!(
            open_pipe_stress_nonlinear_supports::classify_support_state(
                &support,
                &roundoff_shaped[0],
                Some(ActiveSetState::Sliding),
            )
            .unwrap(),
            ActiveSetState::Sliding
        );
        let assisting = resolve_sliding_friction_states(
            std::slice::from_ref(&support),
            &states,
            &roundoff_shaped,
            &evidence(Some(3.0), true),
            false,
        )
        .unwrap();
        assert_eq!(assisting.states[0].state, ActiveSetState::Sticking);
        assert!(!assisting.tangential_branches_admissible);

        for invalid_trial in [trial(-0.02, 10.0, -3.0), trial(0.0, 10.0, -3.0)] {
            let resolved = resolve_sliding_friction_states(
                std::slice::from_ref(&support),
                &states,
                &invalid_trial,
                &evidence(Some(-3.0), true),
                false,
            )
            .unwrap();
            assert_eq!(resolved.states[0].state, ActiveSetState::Sticking);
            assert!(!resolved.tangential_branches_admissible);
        }

        let no_contact = resolve_sliding_friction_states(
            std::slice::from_ref(&support),
            &states,
            &trial(0.01, 0.0, 0.0),
            &evidence(None, true),
            false,
        )
        .unwrap();
        assert_eq!(no_contact.states[0].state, ActiveSetState::Inactive);

        let zero_coefficient = NonlinearSupport::friction("F", 1, FrameDof::Ux, 0.0).unwrap();
        let zero_limit = resolve_sliding_friction_states(
            std::slice::from_ref(&zero_coefficient),
            &states,
            &trial(0.01, 10.0, 0.0),
            &evidence(None, true),
            false,
        )
        .unwrap();
        assert_eq!(zero_limit.states[0].state, ActiveSetState::Sliding);
        assert!(zero_limit.tangential_branches_admissible);
    }

    #[test]
    fn mixed_sub_and_super_limit_rows_update_together_independent_of_order() {
        for seed in [ActiveSetState::Sticking, ActiveSetState::Sliding] {
            for mode in [
                LinearSolveMode::SparseInteractive,
                LinearSolveMode::DenseScrutiny,
            ] {
                let mut results = Vec::new();
                for order in [["F-SUB", "F-SUPER"], ["F-SUPER", "F-SUB"]] {
                    let input = two_explicit_friction_rows_problem(seed, order, 5);
                    let result = solve_active_set_frame_with_mode(&input, mode).unwrap();
                    assert!(result.converged);
                    assert_eq!(
                        result
                            .final_states
                            .iter()
                            .find(|state| state.support_id == "F-SUB")
                            .unwrap()
                            .state,
                        ActiveSetState::Sticking
                    );
                    assert_eq!(
                        result
                            .final_states
                            .iter()
                            .find(|state| state.support_id == "F-SUPER")
                            .unwrap()
                            .state,
                        ActiveSetState::Sliding
                    );
                    results.push((result.displacements.clone(), result.reactions.clone()));
                }
                assert_eq!(results[0], results[1]);
            }
        }
    }

    #[test]
    fn sub_limit_sliding_seed_resticks_on_iteration_two_and_cap_is_honest() {
        for mode in [
            LinearSolveMode::SparseInteractive,
            LinearSolveMode::DenseScrutiny,
        ] {
            let input = scalar_friction_problem(1.0, 10.0, 0.3, ActiveSetState::Sliding, 3);
            let result = solve_active_set_frame_with_mode(&input, mode).unwrap();
            assert!(result.converged);
            assert_eq!(result.iterations.len(), 3);
            assert_eq!(
                result.iterations[0].active_set.states[0].state,
                ActiveSetState::Sliding
            );
            assert_eq!(
                result.iterations[1].active_set.states[0].state,
                ActiveSetState::Sticking
            );
            assert_eq!(result.final_states[0].state, ActiveSetState::Sticking);
        }

        let capped = scalar_friction_problem(1.0, 10.0, 0.3, ActiveSetState::Sliding, 2);
        let result = solve_active_set_frame(&capped).unwrap();
        assert!(!result.converged);
        assert!(result.is_blocked());
        assert_eq!(result.iterations.len(), 2);
        assert_eq!(result.final_states[0].state, ActiveSetState::Sticking);
        assert_eq!(
            result
                .diagnostics
                .iter()
                .filter(|diagnostic| diagnostic.code == SolverDiagnosticCode::NonConvergence)
                .count(),
            1
        );
    }

    fn coupled_normal_friction_problem(
        force_x: f64,
        force_y: f64,
        seed: ActiveSetState,
        max_iterations: usize,
    ) -> NonlinearFrameSolveInput {
        // T4-U3 (slot table section 4.6): an ordinary frame on an off-axis
        // chord (3, -4, 0), L = 5, with the fixture's own section, replaces the
        // deleted user element. Node 1's translational block is EA/L = 20 and
        // 12EI/L^3 = 48/5: Kxx = 1668/125, Kxy = -624/125 (T4-I12's frozen
        // U3-NI-FRICTION-FRAME, re-derived in rationals).
        let node_i = FrameNode::new(0, [0.0, 0.0, 0.0]).unwrap();
        let node_j = FrameNode::new(1, [3.0, -4.0, 0.0]).unwrap();
        let mut input = two_node_axial_problem(Vec::new(), Vec::new(), max_iterations);
        let section = FrameSection::new(100.0, 40.0, 1.0, 1.0, 1.0, 1.0).unwrap();
        input.elements = vec![FrameElement::new(node_i, node_j, section, [0.0, 1.0, 0.0]).unwrap()];
        input.force[node_dof_index(1, FrameDof::Ux)] = force_x;
        input.force[node_dof_index(1, FrameDof::Uy)] = force_y;
        input.nonlinear_supports =
            vec![NonlinearSupport::friction("F", 1, FrameDof::Ux, 0.30).unwrap()];
        input.initial_states = vec![SupportStateRecord::new("F", seed)];
        input.derived_friction_normal_reactions =
            vec![DerivedFrictionNormalReaction::from_support_reaction(
                "F",
                1,
                FrameDof::Uy,
                "fixed_y",
            )
            .unwrap()];
        input
    }

    fn two_row_current_normal_problem(
        seed: ActiveSetState,
        first_source_force: f64,
        second_source_force: f64,
        tangential_forces: [f64; 2],
        support_order: [&str; 2],
        max_iterations: usize,
    ) -> NonlinearFrameSolveInput {
        let mut stiffness = [[0.0; ELEMENT_DOF]; ELEMENT_DOF];
        for (index, row) in stiffness.iter_mut().enumerate() {
            row[index] = 1_000.0;
        }
        let ux = DOF_PER_NODE + UX;
        let uy = DOF_PER_NODE + UY;
        let uz = DOF_PER_NODE + UZ;
        let rx = DOF_PER_NODE + RX;
        stiffness[ux][ux] = 100.0;
        stiffness[uy][uy] = 100.0;
        stiffness[uz][ux] = 1.0;
        stiffness[ux][uz] = 1.0;
        stiffness[uz][uy] = -1.0;
        stiffness[uy][uz] = -1.0;
        stiffness[rx][uy] = 10.0;
        stiffness[uy][rx] = 10.0;

        let slot =
            CurvedBendStiffnessElement::new("test-coupled-stiffness", 0, 1, stiffness).unwrap();
        let mut force = vec![0.0; 2 * DOF_PER_NODE];
        force[node_dof_index(1, FrameDof::Ux)] = tangential_forces[0];
        force[node_dof_index(1, FrameDof::Uy)] = tangential_forces[1];
        force[node_dof_index(1, FrameDof::Uz)] = first_source_force;
        force[node_dof_index(1, FrameDof::Rx)] = second_source_force;

        let support_for = |id: &str| match id {
            "F-X" => NonlinearSupport::friction("F-X", 1, FrameDof::Ux, 0.20).unwrap(),
            "F-Y" => NonlinearSupport::friction("F-Y", 1, FrameDof::Uy, 0.25).unwrap(),
            _ => unreachable!(),
        };
        let normal_for = |id: &str| match id {
            "F-X" => DerivedFrictionNormalReaction::from_support_reaction(
                "F-X",
                1,
                FrameDof::Uz,
                "source-x",
            )
            .unwrap(),
            "F-Y" => DerivedFrictionNormalReaction::from_support_reaction(
                "F-Y",
                1,
                FrameDof::Rx,
                "source-y",
            )
            .unwrap(),
            _ => unreachable!(),
        };

        NonlinearFrameSolveInput {

            base_prescribed: Vec::new(),

            ground_motion: Vec::new(),
            node_count: 2,
            elements: Vec::new(),
            connectors: Vec::new(),
            curved_bend_elements: vec![slot],
            force,
            base_restrained_dofs: (0..2 * DOF_PER_NODE)
                .filter(|dof| {
                    *dof != node_dof_index(1, FrameDof::Ux)
                        && *dof != node_dof_index(1, FrameDof::Uy)
                })
                .collect(),
            nonlinear_supports: support_order.iter().map(|id| support_for(id)).collect(),
            initial_states: support_order
                .iter()
                .map(|id| SupportStateRecord::new(*id, seed))
                .collect(),
            friction_normal_reactions: Vec::new(),
            derived_friction_normal_reactions: support_order
                .iter()
                .map(|id| normal_for(id))
                .collect(),
            convergence: ConvergenceControl::new(
                "DEC-046-current-normal-affine-fixture",
                ConvergencePolicyStatus::Accepted,
                0.0,
                0.0,
                max_iterations,
            )
            .unwrap(),
        }
    }

    fn exact_zero_current_normal_problem(
        load_sign: f64,
        max_iterations: usize,
    ) -> NonlinearFrameSolveInput {
        let mut stiffness = [[0.0; ELEMENT_DOF]; ELEMENT_DOF];
        for (index, row) in stiffness.iter_mut().enumerate() {
            row[index] = 10.0;
        }
        let ux = DOF_PER_NODE + UX;
        let uy = DOF_PER_NODE + UY;
        stiffness[ux][ux] = 1.0;
        stiffness[uy][uy] = 2.0;
        stiffness[ux][uy] = -1.0;
        stiffness[uy][ux] = -1.0;
        let slot =
            CurvedBendStiffnessElement::new("test-zero-normal-stiffness", 0, 1, stiffness).unwrap();
        let mut force = vec![0.0; 2 * DOF_PER_NODE];
        force[node_dof_index(1, FrameDof::Ux)] = load_sign;
        force[node_dof_index(1, FrameDof::Uy)] = -load_sign;
        NonlinearFrameSolveInput {
            base_prescribed: Vec::new(),
            ground_motion: Vec::new(),
            node_count: 2,
            elements: Vec::new(),
            connectors: Vec::new(),
            curved_bend_elements: vec![slot],
            force,
            base_restrained_dofs: (0..2 * DOF_PER_NODE)
                .filter(|dof| *dof != node_dof_index(1, FrameDof::Ux))
                .collect(),
            nonlinear_supports: vec![
                NonlinearSupport::friction("F-ZERO", 1, FrameDof::Ux, 0.5).unwrap()
            ],
            initial_states: vec![SupportStateRecord::new("F-ZERO", ActiveSetState::Sticking)],
            friction_normal_reactions: Vec::new(),
            derived_friction_normal_reactions: vec![
                DerivedFrictionNormalReaction::from_support_reaction(
                    "F-ZERO",
                    1,
                    FrameDof::Uy,
                    "source-zero",
                )
                .unwrap(),
            ],
            convergence: ConvergenceControl::new(
                "DEC-046-current-normal-zero-fixture",
                ConvergencePolicyStatus::Accepted,
                0.0,
                0.0,
                max_iterations,
            )
            .unwrap(),
        }
    }

    #[test]
    fn current_normal_affine_fixture_matches_both_signed_oracles_seeds_and_modes() {
        for (force_x, force_y, expected_u, expected_normal, expected_friction) in [
            (10.0, -10.0, 4375.0 / 7404.0, 4350.0 / 617.0, -1305.0 / 617.0),
            (-10.0, -10.0, -4375.0 / 9276.0, 9550.0 / 773.0, 2865.0 / 773.0),
        ] {
            let mut physical_results = Vec::new();
            for seed in [ActiveSetState::Sticking, ActiveSetState::Sliding] {
                for mode in [
                    LinearSolveMode::SparseInteractive,
                    LinearSolveMode::DenseScrutiny,
                ] {
                    let input = coupled_normal_friction_problem(force_x, force_y, seed, 4);
                    let result = solve_active_set_frame_with_mode(&input, mode).unwrap();
                    assert!(result.converged, "seed={seed:?} mode={mode:?}");
                    assert_eq!(result.iterations.len(), 2);
                    assert_eq!(result.final_states[0].state, ActiveSetState::Sliding);
                    let final_iteration = result.iterations.last().unwrap();
                    assert_eq!(final_iteration.sparse_evidence.solver_mode, mode);
                    let applied = &final_iteration.applied_sliding_friction_forces;
                    assert_eq!(applied.len(), 1);
                    let displacement = result.displacements[node_dof_index(1, FrameDof::Ux)];
                    let normal = result.reactions[node_dof_index(1, FrameDof::Uy)];
                    let friction = result.reactions[node_dof_index(1, FrameDof::Ux)];
                    assert!((displacement - expected_u).abs() <= 1.0e-12);
                    assert!((normal - expected_normal).abs() <= 1.0e-12);
                    assert!((friction - expected_friction).abs() <= 1.0e-12);
                    assert!((applied[0].force - expected_friction).abs() <= 1.0e-12);
                    assert!((friction.abs() - 0.30 * normal.abs()).abs() <= 1.0e-12);
                    // ROOT prospective disposition: exact repeated execution
                    // and seed equivalence within each algorithm; independent
                    // existing physical criterion across different algorithms.
                    let repeated = solve_active_set_frame_with_mode(&input, mode).unwrap();
                    assert_eq!(
                        (
                            repeated.displacements[node_dof_index(1, FrameDof::Ux)],
                            repeated.reactions[node_dof_index(1, FrameDof::Uy)],
                            repeated.reactions[node_dof_index(1, FrameDof::Ux)]
                        ),
                        (displacement, normal, friction)
                    );
                    assert_eq!(repeated.final_states, result.final_states);
                    assert_eq!(repeated.converged, result.converged);
                    physical_results.push((displacement, normal, friction));
                }
            }
            assert_eq!(physical_results[0], physical_results[2]); // sparse seeds
            assert_eq!(physical_results[1], physical_results[3]); // dense seeds
            for result in &physical_results[1..] {
                assert!((result.0 - physical_results[0].0).abs() <= 1.0e-12);
                assert!((result.1 - physical_results[0].1).abs() <= 1.0e-12);
                assert!((result.2 - physical_results[0].2).abs() <= 1.0e-12);
            }
        }
    }

    #[test]
    fn exact_derived_normal_branch_domains_include_closed_zero_and_irrelevant_rows() {
        assert_eq!(normalized_reaction_sign(0.0), 0.0);
        assert_eq!(normalized_reaction_sign(-0.0), 0.0);
        assert!(derived_normal_branch_admissible(0.3, 1.0, 1.0, 0.0));
        assert!(derived_normal_branch_admissible(0.3, 1.0, -1.0, -0.0));
        assert!(derived_normal_branch_admissible(0.3, 1.0, 0.0, 0.0));
        assert!(!derived_normal_branch_admissible(0.3, 1.0, 0.0, 1.0));
        assert!(!derived_normal_branch_admissible(0.3, 1.0, 0.0, -1.0));
        assert!(!derived_normal_branch_admissible(0.3, 1.0, 1.0, -1.0));
        assert!(!derived_normal_branch_admissible(0.3, 1.0, -1.0, 1.0));
        assert!(derived_normal_branch_admissible(0.0, 1.0, -1.0, 12.0));
        assert!(derived_normal_branch_admissible(0.3, 0.0, -1.0, 12.0));
    }

    #[test]
    fn both_nonzero_assumed_branches_accept_exact_zero_current_normal() {
        for load_sign in [1.0, -1.0] {
            for mode in [
                LinearSolveMode::SparseInteractive,
                LinearSolveMode::DenseScrutiny,
            ] {
                let input = exact_zero_current_normal_problem(load_sign, 1);
                let first = solve_active_set_frame_with_mode(&input, mode).unwrap();
                let previous = &first.iterations[0];
                let tangential_dof = node_dof_index(1, FrameDof::Ux);
                let source_dof = node_dof_index(1, FrameDof::Uy);
                assert_eq!(
                    sliding_direction(0.0, previous.reactions[tangential_dof]),
                    load_sign
                );
                assert_eq!(previous.reactions[source_dof], load_sign);
                assert_eq!(previous.active_set.states[0].state, ActiveSetState::Sliding);

                let mut stiffness = assemble_global_stiffness_with_connectors(
                    input.node_count,
                    &input.elements,
                    &input.connectors,
                )
                .unwrap();
                add_curved_bend_stiffness_contributions(
                    &mut stiffness,
                    &input.curved_bend_elements,
                );
                let boundary = active_boundary(
                    input.node_count,
                    &input.base_restrained_dofs,
                    &input.base_prescribed,
                    &input.ground_motion,
                    &input.nonlinear_supports,
                    &previous.active_set.states,
                )
                .unwrap();
                let explicit = friction_normal_map(&input).unwrap();
                let derived = derived_friction_normal_map(&input).unwrap();
                let second = solve_iteration_with_sliding_friction(
                    &input,
                    &stiffness,
                    &boundary,
                    &previous.active_set.states,
                    Some(previous),
                    &explicit,
                    &derived,
                    mode,
                )
                .unwrap();
                assert!(second.derived_normal_branches_admissible);
                assert_eq!(second.reactions[source_dof], 0.0);
                assert!(second.applied_forces.is_empty());

                let assembled = solve_active_set_frame_with_mode(
                    &exact_zero_current_normal_problem(load_sign, 3),
                    mode,
                )
                .unwrap();
                assert!(assembled.converged);
                assert_eq!(assembled.iterations.len(), 3);
                assert_eq!(assembled.iterations[1].reactions[source_dof].abs(), 0.0);
                assert_eq!(
                    assembled.iterations[1].active_set.states[0].state,
                    ActiveSetState::Inactive
                );
                assert_eq!(assembled.final_states[0].state, ActiveSetState::Inactive);
            }
        }
    }

    #[test]
    fn derived_normal_sign_flips_retry_before_convergence_and_fail_honestly_at_cap() {
        for (force_x, force_y) in [(10.0, -1.0), (-10.0, 1.0)] {
            for mode in [
                LinearSolveMode::SparseInteractive,
                LinearSolveMode::DenseScrutiny,
            ] {
                let input =
                    coupled_normal_friction_problem(force_x, force_y, ActiveSetState::Sticking, 4);
                let result = solve_active_set_frame_with_mode(&input, mode).unwrap();
                assert!(result.converged, "force_x={force_x} mode={mode:?}");
                assert_eq!(result.iterations.len(), 3);
                let sign = force_x.signum();
                let branch_retry = &result.iterations[1];
                assert_eq!(
                    branch_retry.active_set.states[0].state,
                    ActiveSetState::Sliding,
                    "a derived-normal-only branch mismatch must retry without re-sticking"
                );
                assert!(
                    (branch_retry.displacements[node_dof_index(1, FrameDof::Ux)]
                        - sign * 12125.0 / 14808.0)
                        .abs()
                        <= 1.0e-12
                );
                assert!(
                    (branch_retry.applied_sliding_friction_forces[0].force - sign * 1143.0 / 1234.0)
                        .abs()
                        <= 1.0e-12
                );
                assert!(
                    (branch_retry.reactions[node_dof_index(1, FrameDof::Ux)] - sign * 1143.0 / 1234.0)
                        .abs()
                        <= 1.0e-12
                );
                assert!(
                    (branch_retry.reactions[node_dof_index(1, FrameDof::Uy)] + sign * 1905.0 / 617.0)
                        .abs()
                        <= 1.0e-12
                );
                assert_eq!(result.final_states[0].state, ActiveSetState::Sliding);
                let final_iteration = result.iterations.last().unwrap();
                let normal = final_iteration.reactions[node_dof_index(1, FrameDof::Uy)];
                let friction = final_iteration.reactions[node_dof_index(1, FrameDof::Ux)];
                assert!(
                    (result.displacements[node_dof_index(1, FrameDof::Ux)] - sign * 12875.0 / 18552.0)
                        .abs()
                        <= 1.0e-12
                );
                assert!((friction + sign * 1143.0 / 1546.0).abs() <= 1.0e-12);
                assert!((normal + sign * 1905.0 / 773.0).abs() <= 1.0e-12);
                assert!(friction * result.displacements[node_dof_index(1, FrameDof::Ux)] < 0.0);
                assert!((friction.abs() - 0.30 * normal.abs()).abs() <= 1.0e-12);
            }

            let capped =
                coupled_normal_friction_problem(force_x, force_y, ActiveSetState::Sticking, 2);
            let result = solve_active_set_frame(&capped).unwrap();
            assert!(!result.converged);
            assert!(result.is_blocked());
            assert_eq!(result.iterations.len(), 2);
            assert!(result.diagnostics.iter().any(|diagnostic| {
                diagnostic.code == SolverDiagnosticCode::NonConvergence
                    && diagnostic.message.contains("derived-normal")
            }));
        }
    }

    #[test]
    fn two_coupled_derived_normal_rows_are_order_independent() {
        for seed in [ActiveSetState::Sticking, ActiveSetState::Sliding] {
            for mode in [
                LinearSolveMode::SparseInteractive,
                LinearSolveMode::DenseScrutiny,
            ] {
                let mut ordered_results = Vec::new();
                for order in [["F-X", "F-Y"], ["F-Y", "F-X"]] {
                    let input = two_row_current_normal_problem(
                        seed,
                        -12.0,
                        -100.0,
                        [100.0, 100.0],
                        order,
                        6,
                    );
                    let result = solve_active_set_frame_with_mode(&input, mode).unwrap();
                    assert!(
                        result.converged,
                        "seed={seed:?} mode={mode:?} order={order:?}"
                    );
                    let final_iteration = result.iterations.last().unwrap();
                    assert_eq!(final_iteration.applied_sliding_friction_forces.len(), 2);
                    assert_eq!(
                        final_iteration
                            .applied_sliding_friction_forces
                            .iter()
                            .map(|force| force.support_id.as_str())
                            .collect::<Vec<_>>(),
                        order
                    );
                    let mut forces = final_iteration
                        .applied_sliding_friction_forces
                        .iter()
                        .map(|force| (force.support_id.clone(), force.force))
                        .collect::<Vec<_>>();
                    forces.sort_by(|left, right| left.0.cmp(&right.0));
                    ordered_results.push((
                        result.displacements.clone(),
                        result.reactions.clone(),
                        forces,
                    ));
                }
                let (left_displacements, left_reactions, left_forces) = &ordered_results[0];
                let (right_displacements, right_reactions, right_forces) = &ordered_results[1];
                assert!(left_displacements
                    .iter()
                    .zip(right_displacements)
                    .all(|(left, right)| (left - right).abs() <= 1.0e-12));
                assert!(left_reactions
                    .iter()
                    .zip(right_reactions)
                    .all(|(left, right)| (left - right).abs() <= 1.0e-12));
                assert_eq!(
                    left_forces.iter().map(|force| &force.0).collect::<Vec<_>>(),
                    right_forces
                        .iter()
                        .map(|force| &force.0)
                        .collect::<Vec<_>>()
                );
                assert!(left_forces
                    .iter()
                    .zip(right_forces)
                    .all(|(left, right)| (left.1 - right.1).abs() <= 1.0e-12));
            }
        }
    }

    #[test]
    fn mixed_row_tangential_invalidity_is_aggregated_and_blocks_convergence() {
        let supports = vec![
            NonlinearSupport::friction("F-VALID", 1, FrameDof::Ux, 0.3).unwrap(),
            NonlinearSupport::friction("F-INVALID", 1, FrameDof::Uy, 0.3).unwrap(),
        ];
        let current_states = vec![
            SupportStateRecord::new("F-VALID", ActiveSetState::Sliding),
            SupportStateRecord::new("F-INVALID", ActiveSetState::Sliding),
        ];
        let trial_states = vec![
            TrialSupportState::new("F-VALID", 1.0, -3.0)
                .unwrap()
                .with_friction_reactions(10.0, -3.0)
                .unwrap(),
            TrialSupportState::new("F-INVALID", 1.0, 3.0)
                .unwrap()
                .with_friction_reactions(10.0, 3.0)
                .unwrap(),
        ];
        let friction_evidence = vec![
            SlidingFrictionEvidence {
                support_id: "F-VALID".to_string(),
                applied_force: Some(-3.0),
                derived_normal_branch_admissible: true,
            },
            SlidingFrictionEvidence {
                support_id: "F-INVALID".to_string(),
                applied_force: Some(3.0),
                derived_normal_branch_admissible: true,
            },
        ];

        let resolved = resolve_sliding_friction_states(
            &supports,
            &current_states,
            &trial_states,
            &friction_evidence,
            false,
        )
        .unwrap();
        assert_eq!(
            resolved.states,
            vec![
                SupportStateRecord::new("F-VALID", ActiveSetState::Sliding),
                SupportStateRecord::new("F-INVALID", ActiveSetState::Sticking),
            ]
        );
        assert!(!resolved.tangential_branches_admissible);

        let active_set = evaluate_active_set_iteration_with_resolved_friction_states(
            &ActiveSetIterationInput {
                iteration: 2,
                max_iterations: 3,
                tolerance: 1.0,
                supports,
                trial_states,
                prior_states: current_states,
            },
            &resolved.states,
        )
        .unwrap();
        assert!(active_set.converged);
        assert!(!active_set.is_blocked());
        let caller_converged = active_set.converged
            && !active_set.is_blocked()
            && resolved.tangential_branches_admissible;
        assert!(!caller_converged);
    }

    #[test]
    fn active_signed_zero_branch_rejects_cross_coupled_nonzero_current_normal() {
        for signed_zero in [0.0, -0.0] {
            for mode in [
                LinearSolveMode::SparseInteractive,
                LinearSolveMode::DenseScrutiny,
            ] {
                let input = two_row_current_normal_problem(
                    ActiveSetState::Sliding,
                    0.0,
                    -100.0,
                    [100.0, 100.0],
                    ["F-X", "F-Y"],
                    6,
                );
                let solved = solve_active_set_frame_with_mode(&input, mode).unwrap();
                let mut previous = solved.iterations[0].clone();
                let tangential_dof = node_dof_index(1, FrameDof::Ux);
                let source_dof = node_dof_index(1, FrameDof::Uz);
                previous.reactions[source_dof] = signed_zero;
                assert_eq!(
                    sliding_direction(previous.displacements[tangential_dof], 0.0),
                    1.0
                );
                assert_eq!(previous.reactions[source_dof], 0.0);
                assert_eq!(
                    previous.reactions[source_dof].is_sign_negative(),
                    signed_zero.is_sign_negative()
                );

                let states = vec![
                    SupportStateRecord::new("F-X", ActiveSetState::Sliding),
                    SupportStateRecord::new("F-Y", ActiveSetState::Sliding),
                ];
                let mut stiffness = assemble_global_stiffness_with_connectors(
                    input.node_count,
                    &input.elements,
                    &input.connectors,
                )
                .unwrap();
                add_curved_bend_stiffness_contributions(
                    &mut stiffness,
                    &input.curved_bend_elements,
                );
                let boundary = active_boundary(
                    input.node_count,
                    &input.base_restrained_dofs,
                    &input.base_prescribed,
                    &input.ground_motion,
                    &input.nonlinear_supports,
                    &states,
                )
                .unwrap();
                let base = solve_linearized_system(
                    &stiffness,
                    &input.force,
                    &boundary,
                    LinearSolveMode::DenseScrutiny,
                )
                .unwrap();
                let base_reactions = reported_reactions(&base.reactions, &[]).unwrap();
                assert_eq!(base_reactions[source_dof], 0.0);

                let explicit = friction_normal_map(&input).unwrap();
                let derived = derived_friction_normal_map(&input).unwrap();
                let current = solve_iteration_with_sliding_friction(
                    &input,
                    &stiffness,
                    &boundary,
                    &states,
                    Some(&previous),
                    &explicit,
                    &derived,
                    mode,
                )
                .unwrap();
                assert!(!current
                    .applied_forces
                    .iter()
                    .any(|force| force.support_id == "F-X"));
                let coupled_force = current
                    .applied_forces
                    .iter()
                    .find(|force| force.support_id == "F-Y")
                    .unwrap();
                assert!((coupled_force.force + 1100.0 / 41.0).abs() <= 1.0e-12);
                assert_eq!(current.reactions[tangential_dof], 0.0);
                assert!((current.reactions[source_dof] - 11.0 / 41.0).abs() <= 1.0e-12);
                assert!(!current.derived_normal_branches_admissible);

                let trial_states = build_trial_states(
                    &input.nonlinear_supports,
                    &input.nonlinear_supports,
                    &states,
                    &input.ground_motion,
                    &current.linearized.displacements,
                    &current.reactions,
                    &explicit,
                    &derived,
                    &HashMap::new(),
                )
                .unwrap();
                let resolved = resolve_sliding_friction_states(
                    &input.nonlinear_supports,
                    &states,
                    &trial_states,
                    &current.friction_evidence,
                    false,
                )
                .unwrap();
                assert_eq!(
                    resolved
                        .states
                        .iter()
                        .find(|state| state.support_id == "F-X")
                        .unwrap()
                        .state,
                    ActiveSetState::Sliding
                );
                assert!(resolved.tangential_branches_admissible);
                let active_set_input = ActiveSetIterationInput {
                    iteration: 2,
                    max_iterations: input.convergence.max_iterations,
                    tolerance: input.convergence.effective_tolerance(),
                    supports: input.nonlinear_supports.clone(),
                    trial_states,
                    prior_states: states,
                };
                let active_set = evaluate_active_set_iteration_with_resolved_friction_states(
                    &active_set_input,
                    &resolved.states,
                )
                .unwrap();
                assert!(active_set.converged);
                assert!(!active_set.is_blocked());
                let caller_converged = active_set.converged
                    && !active_set.is_blocked()
                    && resolved.tangential_branches_admissible
                    && current.derived_normal_branches_admissible;
                assert!(!caller_converged);
            }
        }
    }

    #[test]
    fn zero_coefficient_derived_normal_row_applies_no_force() {
        for mode in [
            LinearSolveMode::SparseInteractive,
            LinearSolveMode::DenseScrutiny,
        ] {
            let mut input =
                coupled_normal_friction_problem(10.0, -10.0, ActiveSetState::Sliding, 4);
            input.nonlinear_supports =
                vec![NonlinearSupport::friction("F", 1, FrameDof::Ux, 0.0).unwrap()];
            let result = solve_active_set_frame_with_mode(&input, mode).unwrap();
            assert!(result.converged);
            assert!(result
                .iterations
                .iter()
                .all(|iteration| iteration.applied_sliding_friction_forces.is_empty()));
        }
    }

    #[test]
    fn audit_gap_equilibrium_both_signs_seeds_and_modes() {
        for (sign, direction) in [
            (1.0, GapDirection::PositiveDisplacement),
            (-1.0, GapDirection::NegativeDisplacement),
        ] {
            for seed in [ActiveSetState::Active, ActiveSetState::Inactive] {
                for mode in [
                    LinearSolveMode::DenseScrutiny,
                    LinearSolveMode::SparseInteractive,
                ] {
                    for magnitude in [4.0, 5.0, 6.0] {
                        let support =
                            NonlinearSupport::gap("gap", 1, FrameDof::Ux, 0.05, direction).unwrap();
                        let mut input = two_node_axial_problem(
                            vec![support],
                            vec![SupportStateRecord::new("gap", seed)],
                            8,
                        );
                        input.force[6] = sign * magnitude;
                        let result = solve_active_set_frame_with_mode(&input, mode).unwrap();
                        assert!(
                            result.converged,
                            "sign={sign} seed={seed:?} mode={mode:?} F={magnitude}"
                        );
                        let expected_u = sign * if magnitude < 5.0 { 0.04 } else { 0.05 };
                        let expected_r = if magnitude > 5.0 { -sign } else { 0.0 };
                        assert!((result.displacements[6] - expected_u).abs() < 1e-14);
                        assert!((result.reactions[6] - expected_r).abs() < 1e-14);
                        assert_eq!(
                            result.final_states[0].state,
                            // Binary64 0.05 exceeds exact 5/100; the force-5
                            // case is released, while true dyadic ties stay closed.
                            if magnitude <= 5.0 {
                                ActiveSetState::Inactive
                            } else {
                                ActiveSetState::Active
                            }
                        );
                    }
                }
            }
        }
    }

    fn strict_gap_chain_input(
        force: f64,
        gaps: [f64; 2],
        sense: f64,
        seeds: [ActiveSetState; 2],
        stiffness: f64,
        area: f64,
    ) -> NonlinearFrameSolveInput {
        let mut input = two_node_axial_problem(vec![], vec![], 4);
        input.node_count = 3;
        let section = FrameSection::new(
            stiffness / area,
            0.4 * stiffness / area,
            area,
            1.0,
            1.0,
            1.0,
        )
        .unwrap();
        input.elements = vec![
            FrameElement::new(
                FrameNode::new(0, [0.0, 0.0, 0.0]).unwrap(),
                FrameNode::new(1, [1.0, 0.0, 0.0]).unwrap(),
                section,
                [0.0, 1.0, 0.0],
            )
            .unwrap(),
            FrameElement::new(
                FrameNode::new(1, [1.0, 0.0, 0.0]).unwrap(),
                FrameNode::new(2, [2.0, 0.0, 0.0]).unwrap(),
                section,
                [0.0, 1.0, 0.0],
            )
            .unwrap(),
        ];
        input.force = vec![0.0; 18];
        input.force[12] = sense * force;
        input.base_restrained_dofs.extend(13..18);
        let direction = if sense > 0.0 {
            GapDirection::PositiveDisplacement
        } else {
            GapDirection::NegativeDisplacement
        };
        input.nonlinear_supports = vec![
            NonlinearSupport::gap("g1", 1, FrameDof::Ux, gaps[0], direction).unwrap(),
            NonlinearSupport::gap("g2", 2, FrameDof::Ux, gaps[1], direction).unwrap(),
        ];
        input.initial_states = vec![
            SupportStateRecord::new("g1", seeds[0]),
            SupportStateRecord::new("g2", seeds[1]),
        ];
        input
    }

    #[test]
    fn strict_gap_27_independent_neighbors_all_senses_seeds_and_backends() {
        // Frozen Fraction reference: STRICT_GAP_DESIGN/REFERENCE_PROOF.json.
        // Expectations were not obtained from any production solver.
        let cases: [(u64, u64, u64, [bool; 2], [f64; 2], [f64; 2]); 27] = [
            (
                4623226492472524799,
                4593671619917905919,
                4598175219545276415,
                [false, false],
                [0.12499999999999999, 0.24999999999999997],
                [0.0, 0.0],
            ),
            (
                4623226492472524799,
                4593671619917905919,
                4598175219545276416,
                [false, false],
                [0.12499999999999999, 0.24999999999999997],
                [0.0, 0.0],
            ),
            (
                4623226492472524799,
                4593671619917905919,
                4598175219545276417,
                [false, false],
                [0.12499999999999999, 0.24999999999999997],
                [0.0, 0.0],
            ),
            (
                4623226492472524799,
                4593671619917905920,
                4598175219545276415,
                [false, false],
                [0.12499999999999999, 0.24999999999999997],
                [0.0, 0.0],
            ),
            (
                4623226492472524799,
                4593671619917905920,
                4598175219545276416,
                [false, false],
                [0.12499999999999999, 0.24999999999999997],
                [0.0, 0.0],
            ),
            (
                4623226492472524799,
                4593671619917905920,
                4598175219545276417,
                [false, false],
                [0.12499999999999999, 0.24999999999999997],
                [0.0, 0.0],
            ),
            (
                4623226492472524799,
                4593671619917905921,
                4598175219545276415,
                [false, false],
                [0.12499999999999999, 0.24999999999999997],
                [0.0, 0.0],
            ),
            (
                4623226492472524799,
                4593671619917905921,
                4598175219545276416,
                [false, false],
                [0.12499999999999999, 0.24999999999999997],
                [0.0, 0.0],
            ),
            (
                4623226492472524799,
                4593671619917905921,
                4598175219545276417,
                [false, false],
                [0.12499999999999999, 0.24999999999999997],
                [0.0, 0.0],
            ),
            (
                4623226492472524800,
                4593671619917905919,
                4598175219545276415,
                [true, true],
                [0.12499999999999999, 0.24999999999999997],
                [0.0, -1.3877787807814457e-15],
            ),
            (
                4623226492472524800,
                4593671619917905919,
                4598175219545276416,
                [true, false],
                [0.12499999999999999, 0.25],
                [-1.3877787807814457e-15, 0.0],
            ),
            (
                4623226492472524800,
                4593671619917905919,
                4598175219545276417,
                [true, false],
                [0.12499999999999999, 0.25],
                [-1.3877787807814457e-15, 0.0],
            ),
            (
                4623226492472524800,
                4593671619917905920,
                4598175219545276415,
                [false, true],
                [0.12499999999999999, 0.24999999999999997],
                [0.0, -1.3877787807814457e-15],
            ),
            (
                4623226492472524800,
                4593671619917905920,
                4598175219545276416,
                [true, true],
                [0.125, 0.25],
                [0.0, 0.0],
            ),
            (
                4623226492472524800,
                4593671619917905920,
                4598175219545276417,
                [true, false],
                [0.125, 0.25],
                [0.0, 0.0],
            ),
            (
                4623226492472524800,
                4593671619917905921,
                4598175219545276415,
                [false, true],
                [0.12499999999999999, 0.24999999999999997],
                [0.0, -1.3877787807814457e-15],
            ),
            (
                4623226492472524800,
                4593671619917905921,
                4598175219545276416,
                [false, true],
                [0.125, 0.25],
                [0.0, 0.0],
            ),
            (
                4623226492472524800,
                4593671619917905921,
                4598175219545276417,
                [false, false],
                [0.125, 0.25],
                [0.0, 0.0],
            ),
            (
                4623226492472524801,
                4593671619917905919,
                4598175219545276415,
                [true, true],
                [0.12499999999999999, 0.24999999999999997],
                [0.0, -3.164135620181696e-15],
            ),
            (
                4623226492472524801,
                4593671619917905919,
                4598175219545276416,
                [true, true],
                [0.12499999999999999, 0.25],
                [-2.7755575615628914e-15, -3.885780586188048e-16],
            ),
            (
                4623226492472524801,
                4593671619917905919,
                4598175219545276417,
                [true, false],
                [0.12499999999999999, 0.25],
                [-3.164135620181696e-15, 0.0],
            ),
            (
                4623226492472524801,
                4593671619917905920,
                4598175219545276415,
                [false, true],
                [0.12499999999999999, 0.24999999999999997],
                [0.0, -3.164135620181696e-15],
            ),
            (
                4623226492472524801,
                4593671619917905920,
                4598175219545276416,
                [true, true],
                [0.125, 0.25],
                [0.0, -1.7763568394002505e-15],
            ),
            (
                4623226492472524801,
                4593671619917905920,
                4598175219545276417,
                [true, false],
                [0.125, 0.25],
                [-1.7763568394002505e-15, 0.0],
            ),
            (
                4623226492472524801,
                4593671619917905921,
                4598175219545276415,
                [false, true],
                [0.12499999999999999, 0.24999999999999997],
                [0.0, -3.164135620181696e-15],
            ),
            (
                4623226492472524801,
                4593671619917905921,
                4598175219545276416,
                [false, true],
                [0.125, 0.25],
                [0.0, -1.7763568394002505e-15],
            ),
            (
                4623226492472524801,
                4593671619917905921,
                4598175219545276417,
                [false, false],
                [0.12500000000000003, 0.25000000000000006],
                [0.0, 0.0],
            ),
        ];
        for (fb, g1b, g2b, expected, expected_u, expected_r) in cases {
            for sense in [-1.0, 1.0] {
                for first in [ActiveSetState::Active, ActiveSetState::Inactive] {
                    for second in [ActiveSetState::Active, ActiveSetState::Inactive] {
                        for mode in [
                            LinearSolveMode::DenseScrutiny,
                            LinearSolveMode::SparseInteractive,
                        ] {
                            let input = strict_gap_chain_input(
                                f64::from_bits(fb),
                                [f64::from_bits(g1b), f64::from_bits(g2b)],
                                sense,
                                [first, second],
                                100.0,
                                1.0,
                            );
                            let result = solve_active_set_frame_with_mode(&input, mode).unwrap();
                            assert!(
                                result.converged,
                                "{fb} {g1b} {g2b} {sense} {first:?} {second:?} {mode:?}"
                            );
                            assert!(result.iterations.len() <= 3);
                            for j in 0..2 {
                                assert_eq!(
                                    result.final_states[j].state,
                                    if expected[j] {
                                        ActiveSetState::Active
                                    } else {
                                        ActiveSetState::Inactive
                                    }
                                );
                                for (actual, reference) in [
                                    (result.displacements[6 + 6 * j], sense * expected_u[j]),
                                    (result.reactions[6 + 6 * j], sense * expected_r[j]),
                                ] {
                                    if reference == 0.0 {
                                        assert_eq!(actual, 0.0);
                                    } else {
                                        assert!(
                                            (actual - reference).abs() <= 1e-9 * reference.abs(),
                                            "actual={actual:?} reference={reference:?}"
                                        );
                                    }
                                }
                            }
                            assert!(
                                product_selected_state_is_qualified(&input, &[], &result).unwrap()
                            );
                            for iteration in &result.iterations {
                                let StrictGapEvidence::Qualified(proof) = &iteration.strict_gap
                                else {
                                    panic!("{:?}", iteration.strict_gap)
                                };
                                assert_eq!(proof.decisions.len(), 2);
                                assert_eq!(proof.projections.len(), 36);
                                assert!(
                                    proof
                                        .projections
                                        .iter()
                                        .all(|p| p.criterion == 1e-9
                                            && p.relative_error_bound <= 1e-9)
                                );
                                assert!(proof.work.charged <= 2_000_000);
                            }
                            let repeated = solve_active_set_frame_with_mode(&input, mode).unwrap();
                            assert_eq!(repeated.displacements, result.displacements);
                            assert_eq!(repeated.reactions, result.reactions);
                            assert_eq!(repeated.final_states, result.final_states);
                        }
                    }
                }
            }
        }
    }

    #[test]
    fn strict_gap_small_strain_axial_companion_both_senses_seeds_modes() {
        // Independently reviewed E=2e11 Pa, A=1/256 m², L=1 m;
        // k=781250000 N/m, strain=1/16384, F=48828125/1024 N.
        for sense in [-1.0, 1.0] {
            for first in [ActiveSetState::Active, ActiveSetState::Inactive] {
                for second in [ActiveSetState::Active, ActiveSetState::Inactive] {
                    for mode in [
                        LinearSolveMode::DenseScrutiny,
                        LinearSolveMode::SparseInteractive,
                    ] {
                        let input = strict_gap_chain_input(
                            48_828_125.0 / 1024.0,
                            [1.0 / 16384.0, 1.0 / 8192.0],
                            sense,
                            [first, second],
                            781_250_000.0,
                            1.0 / 256.0,
                        );
                        let result = solve_active_set_frame_with_mode(&input, mode).unwrap();
                        assert!(result.converged);
                        assert_eq!(result.displacements[6], sense / 16384.0);
                        assert_eq!(result.displacements[12], sense / 8192.0);
                        assert_eq!(result.reactions[6], 0.0);
                        assert_eq!(result.reactions[12], 0.0);
                        assert!(result
                            .final_states
                            .iter()
                            .all(|s| s.state == ActiveSetState::Active));
                        assert!(product_selected_state_is_qualified(&input, &[], &result).unwrap());
                    }
                }
            }
        }
    }

    #[test]
    fn strict_gap_source_springs_and_decision_mutations_remain_bound() {
        for mode in [
            LinearSolveMode::DenseScrutiny,
            LinearSolveMode::SparseInteractive,
        ] {
            let input = strict_gap_chain_input(
                12.5,
                [0.0625, 0.1875],
                1.0,
                [ActiveSetState::Inactive; 2],
                100.0,
                1.0,
            );
            let springs = [(6, 100.0)];
            // Spring changes exact root-midpoint response to 1/16, tip to3/16.
            let result =
                solve_active_set_frame_with_mode_and_springs(&input, mode, &springs).unwrap();
            assert!(result.converged);
            assert!(product_selected_state_is_qualified(&input, &springs, &result).unwrap());
            assert!(!product_selected_state_is_qualified(&input, &[(6, 99.0)], &result).unwrap());
            let mut altered = input.clone();
            altered.force[12] = f64::from_bits(12.5f64.to_bits() + 1);
            assert!(!product_selected_state_is_qualified(&altered, &springs, &result).unwrap());
            let mut altered = result.clone();
            let StrictGapEvidence::Qualified(proof) =
                &mut altered.iterations.last_mut().unwrap().strict_gap
            else {
                panic!()
            };
            proof.decisions.clear();
            assert!(!product_selected_state_is_qualified(&input, &springs, &altered).unwrap());
            let mut altered = result.clone();
            let StrictGapEvidence::Qualified(proof) =
                &mut altered.iterations.last_mut().unwrap().strict_gap
            else {
                panic!()
            };
            proof.projections[0].relative_error_bound = 0.5;
            assert!(!product_selected_state_is_qualified(&input, &springs, &altered).unwrap());
        }
    }

    // Same represented mechanics as the product's original mixed fixture:
    // 1 m straight pipe OD .168 m / wall .007 m, E200 GPa/G77 GPa;
    // root fixed; tip one-way UX, gap UY(.05 mm), friction UZ(mu=.3,N=10).
    fn mixed_product_inspection_input(max_iterations: usize) -> NonlinearFrameSolveInput {
        let outer = 0.168_f64;
        let inner = outer - 2.0 * 0.007;
        let area = std::f64::consts::PI / 4.0 * (outer.powi(2) - inner.powi(2));
        let inertia = std::f64::consts::PI / 64.0 * (outer.powi(4) - inner.powi(4));
        let section = FrameSection::new(200e9, 77e9, area, inertia, inertia, 2.0 * inertia).unwrap();
        let mut input = two_node_axial_problem(
            vec![
                NonlinearSupport::one_way("one-way", 1, FrameDof::Ux, ActivationSense::PositiveReaction),
                NonlinearSupport::gap("gap", 1, FrameDof::Uy, 0.05 / 1000.0, GapDirection::PositiveDisplacement).unwrap(),
                NonlinearSupport::friction("friction", 1, FrameDof::Uz, 0.3).unwrap(),
            ],
            vec![
                SupportStateRecord::new("one-way", ActiveSetState::Active),
                SupportStateRecord::new("gap", ActiveSetState::Inactive),
                SupportStateRecord::new("friction", ActiveSetState::Sticking),
            ],
            max_iterations,
        );
        input.elements = vec![FrameElement::new(
            FrameNode::new(0, [0.0, 0.0, 0.0]).unwrap(),
            FrameNode::new(1, [1.0, 0.0, 0.0]).unwrap(),
            section, [0.0, 1.0, 0.0],
        ).unwrap()];
        input.base_restrained_dofs = (0..6).collect();
        input.force[6] = 100.0;
        input.force[7] = 100000.0;
        input.force[8] = 100.0;
        input.friction_normal_reactions = vec![FrictionNormalReaction::new("friction", 10.0).unwrap()];
        input
    }

    #[test]
    fn unsupported_gap_inspection_preserves_mixed_computation_without_qualification() {
        for mode in [LinearSolveMode::DenseScrutiny, LinearSolveMode::SparseInteractive] {
            let input = mixed_product_inspection_input(4);
            let solved = solve_active_set_frame_with_mode(&input, mode).unwrap();
            assert!(solved.converged);
            assert_eq!(solved.iterations.len(), 2);
            assert!(solved.strict_gap_unqualified_reason().unwrap().contains("mixed/curved/connector/affine"));
            assert!(product_unsupported_gap_state_is_inspectable(&input, &[], &solved).unwrap());
            assert!(!product_selected_state_is_qualified(&input, &[], &solved).unwrap());
            assert_eq!(
                solved.final_states.iter().find(|state| state.support_id == "gap")
                    .expect("mixed inspection result must retain gap state").state,
                ActiveSetState::Active,
            );
            assert_eq!(
                solved.final_states.iter().find(|state| state.support_id == "friction")
                    .expect("mixed inspection result must retain friction state").state,
                ActiveSetState::Sliding,
            );
            assert!(solved.iterations.last().unwrap().product_equilibrium.passed);
            assert!(solved.iterations.last().unwrap().contact_branches_admissible);
        }
    }

    #[test]
    fn unsupported_gap_inspection_rejects_source_or_receipt_mutations() {
        for mode in [LinearSolveMode::DenseScrutiny, LinearSolveMode::SparseInteractive] {
            let input = mixed_product_inspection_input(4);
            let solved = solve_active_set_frame_with_mode(&input, mode).unwrap();
            let mut wrong_force = input.clone();
            wrong_force.force[6] += 1.0;
            assert!(!product_unsupported_gap_state_is_inspectable(&wrong_force, &[], &solved).unwrap());
            let mut wrong_input = input.clone();
            wrong_input.base_restrained_dofs.pop();
            assert!(!product_unsupported_gap_state_is_inspectable(&wrong_input, &[], &solved).unwrap());
            assert!(!product_unsupported_gap_state_is_inspectable(&input, &[(6, 1.0)], &solved).unwrap());
            let mut wrong_state = solved.clone();
            wrong_state.displacements[6] += 0.01;
            assert!(!product_unsupported_gap_state_is_inspectable(&input, &[], &wrong_state).unwrap());
            let mut wrong_rows = solved.clone();
            wrong_rows.iterations.last_mut().unwrap().product_equilibrium.rows.clear();
            assert!(!product_unsupported_gap_state_is_inspectable(&input, &[], &wrong_rows).unwrap());
            let mut no_receipt = solved.clone();
            no_receipt.completion = None;
            assert!(!product_unsupported_gap_state_is_inspectable(&input, &[], &no_receipt).unwrap());
        }
    }

    #[test]
    fn unsupported_gap_inspection_checks_physical_conditions_separately_from_receipt() {
        for mode in [LinearSolveMode::DenseScrutiny, LinearSolveMode::SparseInteractive] {
            let input = mixed_product_inspection_input(4);
            let solved = solve_active_set_frame_with_mode(&input, mode).unwrap();
            assert!(product_unsupported_gap_inspection_conditions(&input, &solved).unwrap());
            // Direct private-condition checks prevent a receipt mismatch alone
            // from explaining rejection of a real final-state violation.
            let mut bad = solved.clone();
            bad.iterations.last_mut().unwrap().product_equilibrium.passed = false;
            assert!(!product_unsupported_gap_inspection_conditions(&input, &bad).unwrap());
            let mut bad = solved.clone();
            bad.iterations.last_mut().unwrap().structural_report.residual_rows[0].passed = false;
            assert!(!product_unsupported_gap_inspection_conditions(&input, &bad).unwrap());
            let mut bad = solved.clone();
            bad.iterations.last_mut().unwrap().contact_branches_admissible = false;
            assert!(!product_unsupported_gap_inspection_conditions(&input, &bad).unwrap());
            let mut bad = solved.clone();
            // Active positive gap cannot pull: isolate returned-state classifier
            // rejection while keeping final/iteration reaction copies identical.
            bad.reactions[7] = 1.0;
            bad.iterations.last_mut().unwrap().reactions[7] = 1.0;
            assert!(!product_unsupported_gap_inspection_conditions(&input, &bad).unwrap());
            let mut bad = solved.clone();
            bad.iterations.last_mut().unwrap().active_set.residual_norm = 1.0;
            assert!(!product_unsupported_gap_inspection_conditions(&input, &bad).unwrap());
            let mut bad = solved.clone();
            bad.converged = false;
            assert!(!product_unsupported_gap_inspection_conditions(&input, &bad).unwrap());
            let mut bad = solved.clone();
            bad.iterations.last_mut().unwrap().iteration = input.convergence.max_iterations + 1;
            assert!(!product_unsupported_gap_inspection_conditions(&input, &bad).unwrap());
            let mut bad = solved.clone();
            bad.iterations.last_mut().unwrap().displacements[6] += 0.01;
            assert!(!product_unsupported_gap_inspection_conditions(&input, &bad).unwrap());
            let capped_input = mixed_product_inspection_input(1);
            let capped = solve_active_set_frame_with_mode(&capped_input, mode).unwrap();
            assert!(!capped.converged);
            assert!(!product_unsupported_gap_state_is_inspectable(&capped_input, &[], &capped).unwrap());
            let ordinary_input = two_node_axial_problem(vec![], vec![], 4);
            let ordinary = solve_active_set_frame_with_mode(&ordinary_input, mode).unwrap();
            assert!(product_selected_state_is_qualified(&ordinary_input, &[], &ordinary).unwrap());
            assert!(!product_unsupported_gap_state_is_inspectable(&ordinary_input, &[], &ordinary).unwrap());
            let strict_input = strict_gap_chain_input(1.0, [0.125, 0.25], 1.0, [ActiveSetState::Inactive; 2], 100.0, 1.0);
            let strict = solve_active_set_frame_with_mode(&strict_input, mode).unwrap();
            assert!(product_selected_state_is_qualified(&strict_input, &[], &strict).unwrap());
            assert!(!product_unsupported_gap_state_is_inspectable(&strict_input, &[], &strict).unwrap());
        }
    }

    #[test]
    fn strict_gap_unsupported_blocks_and_mixed_families_do_not_gain_qualification() {
        for mode in [
            LinearSolveMode::DenseScrutiny,
            LinearSolveMode::SparseInteractive,
        ] {
            let mut input = strict_gap_chain_input(
                1.0,
                [0.125, 0.25],
                1.0,
                [ActiveSetState::Inactive; 2],
                100.0,
                1.0,
            );
            input.node_count = 4;
            input.force.resize(24, 0.0);
            input.force[12] = 0.0;
            input.force[18] = 1.0;
            input.base_restrained_dofs.extend(19..24);
            input.elements.push(
                FrameElement::new(
                    FrameNode::new(2, [2.0, 0.0, 0.0]).unwrap(),
                    FrameNode::new(3, [3.0, 0.0, 0.0]).unwrap(),
                    input.elements[0].section,
                    [0.0, 1.0, 0.0],
                )
                .unwrap(),
            );
            let result = solve_active_set_frame_with_mode(&input, mode).unwrap();
            assert!(result.converged);
            assert!(result
                .strict_gap_unqualified_reason()
                .unwrap()
                .contains("UnsupportedBlock"));
            assert!(!product_selected_state_is_qualified(&input, &[], &result).unwrap());
            let mut mixed = strict_gap_chain_input(
                1.0,
                [0.125, 0.25],
                1.0,
                [ActiveSetState::Inactive, ActiveSetState::Active],
                100.0,
                1.0,
            );
            mixed.nonlinear_supports[1] =
                NonlinearSupport::one_way("g2", 2, FrameDof::Ux, ActivationSense::NegativeReaction);
            let result = solve_active_set_frame_with_mode(&mixed, mode).unwrap();
            assert!(result.converged);
            assert!(result
                .strict_gap_unqualified_reason()
                .unwrap()
                .contains("mixed/curved/connector/affine"));
            assert!(!product_selected_state_is_qualified(&mixed, &[], &result).unwrap());
        }
    }

    #[test]
    fn strict_gap_nonzero_prescribed_root_preserves_original_coupling() {
        for mode in [
            LinearSolveMode::DenseScrutiny,
            LinearSolveMode::SparseInteractive,
        ] {
            let mut input = strict_gap_chain_input(
                12.5,
                [0.1875, 0.3125],
                1.0,
                [ActiveSetState::Inactive; 2],
                100.0,
                1.0,
            );
            input.base_restrained_dofs.retain(|&d| d != 0);
            input.nonlinear_supports.push(
                NonlinearSupport::gap(
                    "g0",
                    0,
                    FrameDof::Ux,
                    0.0625,
                    GapDirection::PositiveDisplacement,
                )
                .unwrap(),
            );
            input
                .initial_states
                .push(SupportStateRecord::new("g0", ActiveSetState::Active));
            let result = solve_active_set_frame_with_mode(&input, mode).unwrap();
            assert!(result.converged);
            assert_eq!(result.displacements[0], 0.0625);
            assert_eq!(result.displacements[6], 0.1875);
            assert_eq!(result.displacements[12], 0.3125);
            assert_eq!(result.reactions[0], -12.5);
            assert_eq!(result.reactions[6], 0.0);
            assert_eq!(result.reactions[12], 0.0);
            assert!(product_selected_state_is_qualified(&input, &[], &result).unwrap());
            let mut altered = input.clone();
            altered.nonlinear_supports.last_mut().unwrap().gap = Some(0.125);
            assert!(!product_selected_state_is_qualified(&altered, &[], &result).unwrap());
        }
    }

    #[test]
    fn strict_gap_budget_and_duplicate_dofs_remain_explicit_without_projection() {
        for mode in [
            LinearSolveMode::DenseScrutiny,
            LinearSolveMode::SparseInteractive,
        ] {
            let input = strict_gap_chain_input(
                12.5,
                [0.125, 0.25],
                1.0,
                [ActiveSetState::Inactive; 2],
                100.0,
                1.0,
            );
            let stiffness = assemble_global_stiffness_with_connectors(
                input.node_count,
                &input.elements,
                &input.connectors,
            )
            .unwrap();
            let assembly = AssemblyEvidence::new(
                input.node_count,
                &input.elements,
                &input.connectors,
                &input.curved_bend_elements,
                &[],
            )
            .unwrap();
            let boundary = active_boundary(
                input.node_count,
                &input.base_restrained_dofs,
                &input.base_prescribed,
                &input.ground_motion,
                &input.nonlinear_supports,
                &input.initial_states,
            )
            .unwrap();
            let system = LoopSystem::Dense {
                stiffness: stiffness.clone(),
                assembly: assembly.clone(),
            };
            let mut solved = solve_iteration_with_sliding_friction_evidence(
                &system,
                &input,
                &boundary,
                &input.initial_states,
                None,
                &HashMap::new(),
                &HashMap::new(),
                mode,
            )
            .unwrap();
            let original = solved.linearized.displacements.clone();
            let mut budget = 0;
            let evidence = structural_adapter::scrutinize_gaps(
                &input,
                &structural_adapter::GapSource::dense(&assembly, &stiffness),
                &boundary,
                &input.initial_states,
                1,
                mode,
                &mut solved,
                &mut budget,
            );
            assert!(
                matches!(evidence,StrictGapEvidence::Unsupported{ref reason,..} if reason.contains("budget"))
            );
            assert_eq!(solved.linearized.displacements, original);
            let mut duplicated = input.clone();
            duplicated.nonlinear_supports[1].node_index = 1;
            let mut budget = structural_adapter::GAP_RUN_WORK_LIMIT;
            let evidence = structural_adapter::scrutinize_gaps(
                &duplicated,
                &structural_adapter::GapSource::dense(&assembly, &stiffness),
                &boundary,
                &duplicated.initial_states,
                1,
                mode,
                &mut solved,
                &mut budget,
            );
            assert!(
                matches!(evidence,StrictGapEvidence::Unsupported{ref reason,..} if reason.contains("duplicate gap DOFs"))
            );
            assert_eq!(solved.linearized.displacements, original);
        }
    }

    #[test]
    fn audit_coupled_exact_contacts_converge_from_all_seeds() {
        for sign in [1.0, -1.0] {
            for seed1 in [ActiveSetState::Active, ActiveSetState::Inactive] {
                for seed2 in [ActiveSetState::Active, ActiveSetState::Inactive] {
                    for mode in [
                        LinearSolveMode::DenseScrutiny,
                        LinearSolveMode::SparseInteractive,
                    ] {
                        let mut input = two_node_axial_problem(vec![], vec![], 8);
                        input.node_count = 3;
                        input.elements.push(
                            FrameElement::new(
                                FrameNode::new(1, [1.0, 0.0, 0.0]).unwrap(),
                                FrameNode::new(2, [2.0, 0.0, 0.0]).unwrap(),
                                FrameSection::new(100.0, 40.0, 1.0, 1.0, 1.0, 1.0).unwrap(),
                                [0.0, 1.0, 0.0],
                            )
                            .unwrap(),
                        );
                        input.force = vec![0.0; 18];
                        input.force[12] = sign * 12.5;
                        input.base_restrained_dofs.extend(13..18);
                        let direction = if sign > 0.0 {
                            GapDirection::PositiveDisplacement
                        } else {
                            GapDirection::NegativeDisplacement
                        };
                        input.nonlinear_supports = vec![
                            NonlinearSupport::gap("g1", 1, FrameDof::Ux, 0.125, direction).unwrap(),
                            NonlinearSupport::gap("g2", 2, FrameDof::Ux, 0.25, direction).unwrap(),
                        ];
                        input.initial_states = vec![
                            SupportStateRecord::new("g1", seed1),
                            SupportStateRecord::new("g2", seed2),
                        ];
                        let result = solve_active_set_frame_with_mode(&input, mode).unwrap();
                        assert!(result.converged);
                        assert_eq!(result.displacements[6], sign * 0.125);
                        assert_eq!(result.displacements[12], sign * 0.25);
                        assert_eq!(result.reactions[6], 0.0);
                        assert_eq!(result.reactions[12], 0.0);
                        assert!(result
                            .final_states
                            .iter()
                            .all(|state| state.state == ActiveSetState::Active));
                    }
                }
            }
        }
    }

    #[test]
    fn audit_literal_zero_iteration_cap_returns_error() {
        let mut input = two_node_axial_problem(vec![], vec![], 4);
        input.convergence.max_iterations = 0;
        assert!(matches!(
            solve_active_set_frame(&input),
            Err(NonlinearIntegrationError::InvalidInput { .. })
        ));
    }

    #[test]
    fn audit_duplicate_support_ids_return_error() {
        let support = NonlinearSupport::gap(
            "duplicate",
            1,
            FrameDof::Ux,
            1.0,
            GapDirection::PositiveDisplacement,
        )
        .unwrap();
        let input = two_node_axial_problem(
            vec![support.clone(), support],
            vec![SupportStateRecord::new(
                "duplicate",
                ActiveSetState::Inactive,
            )],
            4,
        );
        assert!(matches!(
            solve_active_set_frame(&input),
            Err(NonlinearIntegrationError::InvalidInput { .. })
        ));
    }

    #[test]
    fn direct_reduced_profile_entries_follow_free_dof_map() {
        let global_stiffness = vec![
            vec![4.0, 0.0, 0.0, 0.0],
            vec![0.0, 5.0, 0.0, 0.0],
            vec![2.0, 0.0, 6.0, 0.0],
            vec![0.0, 0.0, 7.0, 9.0],
        ];
        let entries = direct_reduced_profile_entries(&global_stiffness, &[0, 2, 3]).unwrap();

        assert_eq!(
            entries,
            vec![
                SymmetricMatrixEntry {
                    row: 0,
                    col: 0,
                    value: 4.0
                },
                SymmetricMatrixEntry {
                    row: 1,
                    col: 0,
                    value: 2.0
                },
                SymmetricMatrixEntry {
                    row: 1,
                    col: 1,
                    value: 6.0
                },
                SymmetricMatrixEntry {
                    row: 2,
                    col: 1,
                    value: 7.0
                },
                SymmetricMatrixEntry {
                    row: 2,
                    col: 2,
                    value: 9.0
                },
            ]
        );
    }

    #[test]
    fn one_way_support_deactivates_then_converges_through_frame_loop() {
        let support_id = "NL-ONE-WAY-DEACTIVATE";
        let support = NonlinearSupport::one_way(
            support_id,
            1,
            FrameDof::Ux,
            ActivationSense::PositiveReaction,
        );
        let input = two_node_axial_problem(
            vec![support],
            vec![SupportStateRecord::new(support_id, ActiveSetState::Active)],
            4,
        );

        let result = solve_active_set_frame(&input).unwrap();

        assert!(result.converged);
        assert!(!result.is_blocked());
        assert_eq!(result.iterations.len(), 2);
        assert_eq!(
            result.final_states,
            vec![SupportStateRecord::new(
                support_id,
                ActiveSetState::Inactive
            )]
        );
        assert!(result.displacements[node_dof_index(1, FrameDof::Ux)] > 0.0);
        assert!(!result
            .iterations
            .last()
            .unwrap()
            .active_restrained_dofs
            .contains(&node_dof_index(1, FrameDof::Ux)));
        assert_eq!(
            result.iterations[0]
                .residuals
                .active_set_changed_support_count,
            1.0
        );
        assert_eq!(
            result.iterations[0]
                .residuals
                .max_abs_translation_delta_from_previous,
            None
        );
        assert_eq!(
            result
                .iterations
                .last()
                .unwrap()
                .residuals
                .active_set_changed_support_count,
            0.0
        );
        assert!(
            result
                .iterations
                .last()
                .unwrap()
                .residuals
                .max_abs_translation_delta_from_previous
                .unwrap()
                > 0.0
        );
        assert_eq!(
            result
                .iterations
                .last()
                .unwrap()
                .residuals
                .max_abs_free_dof_force_residual,
            0.0
        );
        assert_eq!(
            result
                .iterations
                .last()
                .unwrap()
                .residuals
                .max_abs_free_dof_work_residual,
            0.0
        );
        let sparse_evidence = &result.iterations.last().unwrap().sparse_evidence;
        assert_eq!(sparse_evidence.status, SparseEvidenceStatus::Observed);
        assert_eq!(sparse_evidence.policy_ref, "DEC-053");
        assert_eq!(
            sparse_evidence.solver_mode,
            LinearSolveMode::SparseInteractive
        );
        assert_eq!(
            sparse_evidence.solution_basis,
            "sparse_profile_direct_primary"
        );
        assert_eq!(
            sparse_evidence.assembly_basis,
            DEC050_DIRECT_REDUCED_PROFILE_ASSEMBLY_BASIS
        );
        assert_eq!(sparse_evidence.reduced_dof_count, 1);
        assert_eq!(sparse_evidence.relative_dense_sparse_solution_delta, None);
        assert_eq!(sparse_evidence.nonpositive_pivot_count, Some(0));
        assert!(result
            .limitations
            .iter()
            .any(|limitation| limitation.contains("DEC-053 sparse interactive mode")));
        assert!(!result
            .limitations
            .iter()
            .any(|limitation| limitation.contains("D-17 remains")));
    }

    #[test]
    fn dense_scrutiny_mode_keeps_sparse_parity_evidence() {
        let support_id = "NL-ONE-WAY-DENSE-SCRUTINY";
        let support = NonlinearSupport::one_way(
            support_id,
            1,
            FrameDof::Ux,
            ActivationSense::NegativeReaction,
        );
        let input = two_node_axial_problem(
            vec![support],
            vec![SupportStateRecord::new(support_id, ActiveSetState::Active)],
            4,
        );

        let result = solve_active_set_frame_with_mode(&input, LinearSolveMode::DenseScrutiny)
            .expect("dense scrutiny solve succeeds");
        let sparse_evidence = &result.iterations.last().unwrap().sparse_evidence;

        assert_eq!(sparse_evidence.status, SparseEvidenceStatus::Observed);
        assert_eq!(sparse_evidence.policy_ref, "DEC-053");
        assert_eq!(sparse_evidence.solver_mode, LinearSolveMode::DenseScrutiny);
        assert_eq!(sparse_evidence.solution_basis, "dense_scrutiny_primary");
        assert!(
            sparse_evidence
                .relative_dense_sparse_solution_delta
                .expect("dense scrutiny records sparse parity")
                <= 1.0e-9
        );
        assert_eq!(sparse_evidence.nonpositive_pivot_count, Some(0));
    }

    #[test]
    fn one_way_support_remains_active_when_reaction_matches_sense() {
        let support_id = "NL-ONE-WAY-ACTIVE";
        let support = NonlinearSupport::one_way(
            support_id,
            1,
            FrameDof::Ux,
            ActivationSense::NegativeReaction,
        );
        let input = two_node_axial_problem(
            vec![support],
            vec![SupportStateRecord::new(support_id, ActiveSetState::Active)],
            4,
        );

        let result = solve_active_set_frame(&input).unwrap();

        assert!(result.converged);
        assert_eq!(result.iterations.len(), 1);
        assert_eq!(
            result.final_states,
            vec![SupportStateRecord::new(support_id, ActiveSetState::Active)]
        );
        assert_eq!(result.displacements[node_dof_index(1, FrameDof::Ux)], 0.0);
        assert_eq!(result.reactions[node_dof_index(1, FrameDof::Ux)], -10.0);
        assert_eq!(result.iterations.len(), 1);
        assert_eq!(
            result.iterations[0]
                .residuals
                .max_abs_translation_delta_from_previous,
            None
        );
        assert_eq!(
            result.iterations[0]
                .residuals
                .max_abs_free_dof_force_residual,
            0.0
        );
        assert_eq!(
            result.iterations[0]
                .residuals
                .max_abs_free_dof_work_residual,
            0.0
        );
    }

    #[test]
    fn friction_support_slides_then_converges_through_released_frame_loop() {
        let support_id = "NL-FRICTION-SLIDE";
        let support = NonlinearSupport::friction(support_id, 1, FrameDof::Ux, 0.30).unwrap();
        let mut input = two_node_axial_problem(
            vec![support],
            vec![SupportStateRecord::new(
                support_id,
                ActiveSetState::Sticking,
            )],
            4,
        );
        input.friction_normal_reactions =
            vec![FrictionNormalReaction::new(support_id, 10.0).unwrap()];

        let result = solve_active_set_frame(&input).unwrap();

        assert!(result.converged);
        assert!(!result.is_blocked());
        assert_eq!(result.iterations.len(), 2);
        assert_eq!(
            result.iterations[0].active_set.states,
            vec![SupportStateRecord::new(support_id, ActiveSetState::Sliding)]
        );
        assert_eq!(
            result.final_states,
            vec![SupportStateRecord::new(support_id, ActiveSetState::Sliding)]
        );
        assert!(result.displacements[node_dof_index(1, FrameDof::Ux)] > 0.0);
        assert!(!result
            .iterations
            .last()
            .unwrap()
            .active_restrained_dofs
            .contains(&node_dof_index(1, FrameDof::Ux)));
    }

    fn invented_curved_bend_macro_element() -> CurvedBendMacroElement {
        let node_i = FrameNode::new(0, [0.0, 0.0, 0.0]).unwrap();
        let node_j = FrameNode::new(1, [1.0, 0.0, 0.0]).unwrap();
        // The arc bows toward +y (its centre on the −y side of the chord).
        CurvedBendMacroElement::new(
            node_i,
            node_j,
            0.75,
            [0.0, 1.0, 0.0],
            100.0,
            40.0,
            1.0,
            1.0,
            1.0,
            1.5,
            1.5,
        )
        .unwrap()
    }

    #[test]
    fn curved_bend_slot_matches_linear_arc_path_when_support_stays_released() {
        // DEC-070 residual closure (TP-PMM-P1-CURVEDBEND-003): a curved-bend
        // macro-element plus a nonlinear support solves through the loop, and
        // with the one-way support staying released the result equals the
        // direct linear curved-bend solve.
        let macro_element = invented_curved_bend_macro_element();
        let slot = CurvedBendStiffnessElement::from_macro_element("curved-bend-1", &macro_element)
            .unwrap();
        let support_id = "NL-ONE-WAY-ARC-RELEASED";
        let support = NonlinearSupport::one_way(
            support_id,
            1,
            FrameDof::Uy,
            ActivationSense::PositiveReaction,
        );
        let mut force = vec![0.0; 2 * DOF_PER_NODE];
        force[node_dof_index(1, FrameDof::Uy)] = 2.0;
        let base_restrained_dofs: Vec<usize> = (0..DOF_PER_NODE).collect();
        let input = NonlinearFrameSolveInput {
            base_prescribed: Vec::new(),
            ground_motion: Vec::new(),
            node_count: 2,
            elements: Vec::new(),
            connectors: Vec::new(),
            curved_bend_elements: vec![slot.clone()],
            force: force.clone(),
            base_restrained_dofs: base_restrained_dofs.clone(),
            nonlinear_supports: vec![support],
            initial_states: vec![SupportStateRecord::new(
                support_id,
                ActiveSetState::Inactive,
            )],
            friction_normal_reactions: Vec::new(),
            derived_friction_normal_reactions: Vec::new(),
            convergence: ConvergenceControl::new(
                "DEC-046-fixture-active-set-count-tightening",
                ConvergencePolicyStatus::Accepted,
                0.0,
                0.0,
                4,
            )
            .unwrap(),
        };

        let result = solve_active_set_frame(&input).unwrap();

        assert!(result.converged);
        assert!(!result.is_blocked());
        assert_eq!(
            result.final_states,
            vec![SupportStateRecord::new(
                support_id,
                ActiveSetState::Inactive
            )]
        );

        // Independent linear reference: the same 12x12 arc stiffness reduced
        // and solved directly through the frame kernel.
        let dense: DenseMatrix = slot
            .global_stiffness
            .iter()
            .map(|row| row.to_vec())
            .collect();
        let reduced =
            open_pipe_stress_frame_kernel::reduce_system(&dense, &force, &base_restrained_dofs)
                .unwrap();
        let reference = solve_dense(&reduced.stiffness, &reduced.force).unwrap();
        for (&global_dof, &expected) in reduced.free_dofs.iter().zip(reference.iter()) {
            let delta = (result.displacements[global_dof] - expected).abs();
            assert!(
                delta <= 1.0e-12,
                "nonlinear-loop arc displacement at DOF {global_dof} must match the linear curved-bend path (delta {delta})"
            );
        }
        assert!(result.displacements[node_dof_index(1, FrameDof::Uy)] > 0.0);
    }

    #[test]
    fn sliding_friction_support_applies_bounded_force_independent_of_seed() {
        // DEC-067: a sliding support applies the bounded +/- mu*N tangential
        // force opposing motion instead of a full DOF release, and the
        // converged result is the same whether sliding is seeded directly or
        // reached from a sticking transition.
        let support_id = "NL-FRICTION-BOUNDED-SLIDE";
        let mut results = Vec::new();
        for seed in [ActiveSetState::Sticking, ActiveSetState::Sliding] {
            let support = NonlinearSupport::friction(support_id, 1, FrameDof::Ux, 0.30).unwrap();
            let mut input = two_node_axial_problem(
                vec![support],
                vec![SupportStateRecord::new(support_id, seed)],
                4,
            );
            input.friction_normal_reactions =
                vec![FrictionNormalReaction::new(support_id, 10.0).unwrap()];

            let result = solve_active_set_frame(&input).unwrap();

            assert!(result.converged);
            assert_eq!(result.iterations.len(), 2);
            assert_eq!(
                result.final_states,
                vec![SupportStateRecord::new(support_id, ActiveSetState::Sliding)]
            );
            // First iterate carries no sliding force (no solved iterate to
            // orient it); the second applies the bounded -mu*N force.
            assert!(result.iterations[0]
                .applied_sliding_friction_forces
                .is_empty());
            let applied = &result.iterations[1].applied_sliding_friction_forces;
            assert_eq!(applied.len(), 1);
            assert_eq!(applied[0].support_id, support_id);
            assert_eq!(applied[0].global_dof, node_dof_index(1, FrameDof::Ux));
            assert!((applied[0].force + 3.0).abs() <= 1.0e-12);
            // Reported support reaction is the bounded tangential force, and
            // the displacement is bounded by the net (10 - 3) N drive.
            assert!((result.reactions[node_dof_index(1, FrameDof::Ux)] + 3.0).abs() <= 1.0e-12);
            let displacement = result.displacements[node_dof_index(1, FrameDof::Ux)];
            assert!((displacement - 0.07).abs() <= 1.0e-12);
            results.push((displacement, result.reactions.clone()));
        }
        assert_eq!(results[0], results[1]);
    }

    #[test]
    fn sliding_seed_at_single_iteration_cap_emits_nonconvergence_diagnostic() {
        // TP-PMM-P2-NONCONVDIAG-001: recorded TP-PMM-P2-FRICTION-001 corner.
        // A sliding seed defers first-iterate convergence so the bounded
        // sliding force can be applied, so at max_iterations == 1 the loop
        // exits converged == false while the classifier residual is zero.
        // That exit must still carry a visible NonConvergence failure
        // diagnostic instead of passing silently.
        let support_id = "NL-FRICTION-SLIDE-CAP-ONE";
        let support = NonlinearSupport::friction(support_id, 1, FrameDof::Ux, 0.30).unwrap();
        let mut input = two_node_axial_problem(
            vec![support],
            vec![SupportStateRecord::new(support_id, ActiveSetState::Sliding)],
            1,
        );
        input.friction_normal_reactions =
            vec![FrictionNormalReaction::new(support_id, 10.0).unwrap()];

        let result = solve_active_set_frame(&input).unwrap();

        assert!(!result.converged);
        assert!(result.is_blocked());
        assert_eq!(result.iterations.len(), 1);
        // The classifier itself reports a converged unchanged active set at
        // zero residual, so the diagnostic must come from the integration
        // loop's non-converged exit guard.
        assert_eq!(result.iterations[0].active_set.residual_norm, 0.0);
        assert!(result.iterations[0].active_set.converged);
        let nonconvergence: Vec<_> = result
            .diagnostics
            .iter()
            .filter(|diagnostic| {
                diagnostic.code
                    == open_pipe_stress_solver_diagnostics::SolverDiagnosticCode::NonConvergence
            })
            .collect();
        assert_eq!(nonconvergence.len(), 1);
        assert_eq!(
            nonconvergence[0].severity,
            open_pipe_stress_solver_diagnostics::DiagnosticSeverity::Failure
        );
        assert!(nonconvergence[0]
            .message
            .contains("defers convergence so the bounded sliding-friction force"));
        assert!(nonconvergence[0]
            .message
            .contains(&format!("{support_id}=sliding")));
        assert!(nonconvergence[0].remediation.is_some());
    }

    #[test]
    fn sticking_friction_converged_at_single_iteration_cap_has_no_false_positive() {
        // TP-PMM-P2-NONCONVDIAG-001: a solve that genuinely converges on its
        // single allowed iteration must not gain a NonConvergence diagnostic
        // from the non-converged exit guard.
        let support_id = "NL-FRICTION-STICK-CAP-ONE";
        let support = NonlinearSupport::friction(support_id, 1, FrameDof::Ux, 0.30).unwrap();
        let mut input = two_node_axial_problem(
            vec![support],
            vec![SupportStateRecord::new(
                support_id,
                ActiveSetState::Sticking,
            )],
            1,
        );
        // mu * N = 0.30 * 40 = 12 N bounds the 10 N tangential reaction, so
        // the sticking state is confirmed unchanged on the first iterate.
        input.friction_normal_reactions =
            vec![FrictionNormalReaction::new(support_id, 40.0).unwrap()];

        let result = solve_active_set_frame(&input).unwrap();

        assert!(result.converged);
        assert!(!result.is_blocked());
        assert_eq!(result.iterations.len(), 1);
        assert!(result.diagnostics.is_empty());
        assert_eq!(
            result.final_states,
            vec![SupportStateRecord::new(
                support_id,
                ActiveSetState::Sticking
            )]
        );
    }

    #[test]
    fn friction_support_derives_normal_from_named_support_reaction() {
        let support_id = "NL-FRICTION-DERIVED-NORMAL";
        let support = NonlinearSupport::friction(support_id, 1, FrameDof::Ux, 0.30).unwrap();
        let mut input = two_node_axial_problem(
            vec![support],
            vec![SupportStateRecord::new(
                support_id,
                ActiveSetState::Sticking,
            )],
            4,
        );
        input.force[node_dof_index(1, FrameDof::Uy)] = -100.0;
        input.derived_friction_normal_reactions =
            vec![DerivedFrictionNormalReaction::from_support_reaction(
                support_id,
                1,
                FrameDof::Uy,
                "support:NORMAL-110:UY",
            )
            .unwrap()];

        let result = solve_active_set_frame(&input).unwrap();

        assert!(result.converged);
        assert_eq!(result.iterations.len(), 1);
        assert_eq!(
            result.final_states,
            vec![SupportStateRecord::new(
                support_id,
                ActiveSetState::Sticking
            )]
        );
        assert_eq!(result.reactions[node_dof_index(1, FrameDof::Uy)], 100.0);
    }

    #[test]
    fn duplicate_explicit_and_derived_friction_normal_source_is_invalid() {
        let support_id = "NL-FRICTION-DUPLICATE-NORMAL";
        let support = NonlinearSupport::friction(support_id, 1, FrameDof::Ux, 0.30).unwrap();
        let mut input = two_node_axial_problem(
            vec![support],
            vec![SupportStateRecord::new(
                support_id,
                ActiveSetState::Sticking,
            )],
            4,
        );
        input.friction_normal_reactions =
            vec![FrictionNormalReaction::new(support_id, 10.0).unwrap()];
        input.derived_friction_normal_reactions =
            vec![DerivedFrictionNormalReaction::from_support_reaction(
                support_id,
                1,
                FrameDof::Uy,
                "support:NORMAL-110:UY",
            )
            .unwrap()];

        let error = solve_active_set_frame(&input).unwrap_err();

        assert!(error.to_string().contains("is both explicit and derived"));
    }

    #[test]
    fn gap_support_prescribes_clearance_then_converges() {
        let support_id = "NL-GAP-CLOSE";
        let support = NonlinearSupport::gap(
            support_id,
            1,
            FrameDof::Ux,
            0.05,
            GapDirection::PositiveDisplacement,
        )
        .unwrap();
        let input = two_node_axial_problem(
            vec![support],
            vec![SupportStateRecord::new(
                support_id,
                ActiveSetState::Inactive,
            )],
            4,
        );

        let result = solve_active_set_frame(&input).unwrap();

        assert!(result.converged);
        assert_eq!(result.iterations.len(), 2);
        assert_eq!(
            result.final_states,
            vec![SupportStateRecord::new(support_id, ActiveSetState::Active)]
        );
        assert_eq!(result.displacements[node_dof_index(1, FrameDof::Ux)], 0.05);
        assert_eq!(
            result
                .iterations
                .last()
                .unwrap()
                .active_prescribed_displacements,
            vec![0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.05, 0.0, 0.0, 0.0, 0.0, 0.0]
        );
        assert_eq!(
            result
                .iterations
                .last()
                .unwrap()
                .residuals
                .max_abs_translation_delta_from_previous,
            Some(0.05)
        );
    }

    #[test]
    fn iteration_cap_returns_nonconvergence_failure_diagnostic() {
        let support_id = "NL-GAP-CAPPED";
        let support = NonlinearSupport::gap(
            support_id,
            1,
            FrameDof::Ux,
            0.05,
            GapDirection::PositiveDisplacement,
        )
        .unwrap();
        let input = two_node_axial_problem(
            vec![support],
            vec![SupportStateRecord::new(
                support_id,
                ActiveSetState::Inactive,
            )],
            1,
        );

        let result = solve_active_set_frame(&input).unwrap();

        assert!(!result.converged);
        assert!(result.is_blocked());
        assert_eq!(result.iterations.len(), 1);
        // Exactly one NonConvergence diagnostic: the state-switching support
        // at max_iterations == 1 keeps the classifier's residual-based
        // diagnostic, and the non-converged exit guard must not add a second.
        assert_eq!(result.diagnostics.len(), 1);
        assert_eq!(
            result.diagnostics[0].code,
            open_pipe_stress_solver_diagnostics::SolverDiagnosticCode::NonConvergence
        );
        assert_eq!(
            result.diagnostics[0].severity,
            open_pipe_stress_solver_diagnostics::DiagnosticSeverity::Failure
        );
    }

    #[test]
    fn tbd_policy_emits_visible_tolerance_policy_diagnostic_without_defaults() {
        let support_id = "NL-ONE-WAY-TBD-POLICY";
        let support = NonlinearSupport::one_way(
            support_id,
            1,
            FrameDof::Ux,
            ActivationSense::NegativeReaction,
        );
        let mut input = two_node_axial_problem(
            vec![support],
            vec![SupportStateRecord::new(support_id, ActiveSetState::Active)],
            4,
        );
        input.convergence = ConvergenceControl::new(
            "DEC-046-class-tier-gap-entry-TBD",
            ConvergencePolicyStatus::Tbd,
            0.0,
            0.0,
            4,
        )
        .unwrap();

        let result = solve_active_set_frame(&input).unwrap();

        assert!(result.converged);
        assert_eq!(result.diagnostics.len(), 1);
        assert_eq!(
            result.diagnostics[0].code,
            open_pipe_stress_solver_diagnostics::SolverDiagnosticCode::TolerancePolicyTbd
        );
        assert_eq!(
            result.diagnostics[0].affected_ref.as_deref(),
            Some("DEC-046-class-tier-gap-entry-TBD")
        );
    }

    #[test]
    fn initial_state_is_required_for_every_nonlinear_support() {
        let support_id = "NL-STATE-REQUIRED";
        let support = NonlinearSupport::one_way(
            support_id,
            1,
            FrameDof::Ux,
            ActivationSense::NegativeReaction,
        );
        let input = two_node_axial_problem(vec![support], Vec::new(), 4);

        let error = solve_active_set_frame(&input).unwrap_err();

        assert!(error
            .to_string()
            .contains("initial active-set state is required"));
    }

    #[test]
    fn base_fixture_dofs_match_six_dof_order() {
        assert_eq!(UX, 0);
        assert_eq!(UY, 1);
        assert_eq!(UZ, 2);
        assert_eq!(RX, 3);
        assert_eq!(RY, 4);
        assert_eq!(RZ, 5);
    }
}

#[cfg(test)]
mod computed_finite_audit_tests {
    use super::*;

    #[test]
    fn finite_solution_with_overflowing_reaction_or_work_is_rejected() {
        for mode in [
            LinearSolveMode::DenseScrutiny,
            LinearSolveMode::SparseInteractive,
        ] {
            // Exact prescribed u=2 gives unrepresentable reaction 2e308.
            let boundary = BoundaryState {
                dofs: vec![0],
                displacements: vec![2.0],
            };
            assert!(
                solve_linearized_system(&vec![vec![1e308]], &vec![0.0], &boundary, mode).is_err()
            );
        }
        assert!(!max_abs_free_dof_work_residual(&[1e308], &[2.0], &[0]).is_finite());
        assert!(!max_abs_delta_by_dof_group(&[1e308], &[-1e308], true).is_finite());
        // NaN accumulation used to disappear into f64::max's zero seed.
        assert!(!max_abs_entry_residual(
            1,
            &[
                SymmetricMatrixEntry {
                    row: 0,
                    col: 0,
                    value: 1e308
                },
                SymmetricMatrixEntry {
                    row: 0,
                    col: 0,
                    value: -1e308
                },
            ],
            &[2.0],
            &[0.0]
        )
        .is_finite());
    }
}

use crate::{open_pipe_stress_frame_kernel, open_pipe_stress_curved_bend, open_pipe_stress_sparse_direct, open_pipe_stress_nonlinear_supports, open_pipe_stress_solver_diagnostics};
