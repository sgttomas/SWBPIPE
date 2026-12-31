//! Caller-side provenance for the M03 passive structural gate.
//! Formation allowances are arithmetic estimates, never physical accuracy proofs.
use crate::open_pipe_stress_nonlinear_integration::{CurvedBendStiffnessElement, LinearSolveMode};
use open_pipe_stress_curved_bend::CurvedBendMacroElement;
use open_pipe_stress_frame_kernel::connector::{ConnectorDefiniteness, ObjectiveConnector};
use open_pipe_stress_frame_kernel::exact_sum::SumError;
use open_pipe_stress_frame_kernel::load_ledger::{AssembledForce, ForceTerm, LedgerError};
use open_pipe_stress_frame_kernel::measurement::{off, Step};
use open_pipe_stress_frame_kernel::restraint_basis::{BasisError, GroundRow, RestraintBasis, SkewFormation};
use open_pipe_stress_frame_kernel::rigid_body::{
    assess_constrained_bodies, assess_rigid_body, assess_rigid_body_rows, objective_sub_bodies,
    ConstrainedAssessment, ConstrainedGround, ObjectiveFamily, RigidBodyStatus,
};
use open_pipe_stress_frame_kernel::structural::{
    self, assemble_sparse_stiffness, CurvedFormation, ForceScaleReason,
    ForceScaledError, ForceScaledSolution, ForceScalingRefusal, FormationSource, RangeTrigger,
    SparseAssemblyOptions, SparsePattern, SparseStiffness, SparseStructuralSystem,
    SparseSymmetryEvidence, StiffnessBlock, StiffnessContribution, StructuralError,
    StructuralSolution, StructuralSystem, SymmetryEvidence,
};
use open_pipe_stress_frame_kernel::{
    element_dof_map, force_scaled_matrix, force_scaled_value, ForceScale, ForceScaleCensus,
    FrameElement, FrameKernelError, Matrix12,
};
use open_pipe_stress_frame_kernel::structural::SharedSparseFactor;
use open_pipe_stress_sparse_direct::structural::{factor_sparse_structural_ldlt, solve_sparse_prepared};

#[derive(Debug, Clone)]
pub struct AssemblyEvidence {
    pub(super) balances: Option<Vec<structural::TranslationBalance>>,
    pub(super) repeated_contact: bool,
    pub(super) refine_on_repeat: bool,
    pub(super) moving_contacts: Vec<usize>,
    pub(super) end_balance: Option<structural::EndBalance>,
    pub contributions: Vec<StiffnessContribution>,
    /// Each element's exclusive end offset in `contributions`, from the
    /// element walk (frames, connectors, rods, curved, then one per ground
    /// spring): the kernel's absorption rule decides per element (round 3).
    pub contribution_groups: Vec<usize>,
    pub absolute_roundoff: Vec<Vec<f64>>,
    pub operation_counts: Vec<Vec<usize>>,
    coordinates: Vec<Option<[f64; 3]>>,
    edges: Vec<(usize, usize, bool)>,
    spring_ground: Vec<usize>,
    /// Identified ledger terms for the load-fidelity audit (S11-K; dormant).
    force_terms: Option<Vec<ForceTerm>>,
    /// K-D5: the primitives the D-5 formation check re-forms from.
    formation: FormationPrimitives,
    /// K2b (D1 §4.7): the force scale 2^b the evidence was formed at;
    /// `UNSCALED` for `new`. Never part of `StructuralReport`.
    force_scale: ForceScale,
}

/// The formation source recorded by `AssemblyEvidence::new` (K-D5): the
/// frame, connector and spring primitives as supplied, and for each curved slot
/// what `solve_assembled_with_formation_check` needs to match it to its macro
/// element.
#[derive(Debug, Clone, Default)]
struct FormationPrimitives {
    node_count: usize,
    frames: Vec<FrameElement>,
    /// T4-U3: the objective connectors, at the evidence's 2^b (K times 2^b,
    /// `ObjectiveConnector::force_scaled`) for K-D5's re-formation.
    connectors: Vec<ObjectiveConnector>,
    curved: Vec<CurvedSlot>,
    springs: Vec<(usize, f64)>,
    /// T4-U8 (Design §4 item 2): each frame's member identity, parallel to
    /// `frames` (`with_frame_members`); empty unless the producer names them.
    frame_members: Vec<String>,
}

#[derive(Debug, Clone)]
struct CurvedSlot {
    element_id: String,
    node_i: usize,
    node_j: usize,
    global_stiffness: Matrix12,
    /// Built by `CurvedBendStiffnessElement::new` (an explicit matrix with no
    /// traced macro-element source): never re-formable.
    explicit: bool,
}
impl AssemblyEvidence {
    /// The evidence of frames, objective connectors (T4-U3, S4: each an edge
    /// with `qualified = false` carrying its formed Ke and formation allowance,
    /// `ObjectiveConnector::formation_roundoff`), curved slots and springs.
    pub fn new(
        node_count: usize,
        frames: &[FrameElement],
        connectors: &[ObjectiveConnector],
        curved: &[CurvedBendStiffnessElement],
        springs: &[(usize, f64)],
    ) -> Result<Self, StructuralError> {
        Self::build(
            node_count,
            frames,
            connectors,
            curved,
            springs,
            ForceScale::UNSCALED,
        )
    }

    fn build(
        node_count: usize,
        frames: &[FrameElement],
        connectors: &[ObjectiveConnector],
        curved: &[CurvedBendStiffnessElement],
        springs: &[(usize, f64)],
        force_scale: ForceScale,
    ) -> Result<Self, StructuralError> {
        let n = node_count * 6;
        let parts = EvidenceParts::new(
            node_count,
            frames,
            connectors,
            curved,
            springs,
            &[],
            force_scale,
            DenseEvidenceStore {
                absolute_roundoff: vec![vec![0.0; n]; n],
                operation_counts: vec![vec![0; n]; n],
                magnitudes: vec![vec![0.0; n]; n],
                scatter_counts: vec![vec![0usize; n]; n],
            },
        )?;
        Ok(Self {
            refine_on_repeat: false,
            moving_contacts: Vec::new(),
            end_balance: None,
            balances: None,
            repeated_contact: false,
            contributions: parts.contributions,
            contribution_groups: parts.groups,
            absolute_roundoff: parts.store.absolute_roundoff,
            operation_counts: parts.store.operation_counts,
            coordinates: parts.coordinates,
            edges: parts.edges,
            spring_ground: parts.spring_ground,
            force_terms: None,
            formation: parts.formation,
            force_scale,
        })
    }

    /// K2b (D1 §4.7, formation-time scaling): `new` on the primitives formed
    /// at 2^b: frames with E and G times 2^b, spring stiffnesses times 2^b,
    /// and each curved slot's global matrix and formation allowances times
    /// 2^b, all exactly. T4-U3 (S8, N-5): connectors are given unscaled; each
    /// one's Ke and allowance enter as formed at b = 0 times 2^b
    /// (`force_scaled_matrix`), bit-equal to the assembly's, and K-D5's
    /// source holds the connector with K times 2^b. The formation allowances,
    /// the contributions and K-D5's formation primitives are then those of
    /// the scaled system. A value that cannot stay normal is
    /// `Range("force-scaled formation outside the normal range")`. With
    /// `UNSCALED` it is `new`.
    pub fn new_force_scaled(
        node_count: usize,
        frames: &[FrameElement],
        connectors: &[ObjectiveConnector],
        curved: &[CurvedBendStiffnessElement],
        springs: &[(usize, f64)],
        force_scale: ForceScale,
    ) -> Result<Self, StructuralError> {
        if force_scale.is_unscaled() {
            return Self::new(node_count, frames, connectors, curved, springs);
        }
        let (frames, curved, springs) =
            force_scaled_primitives(frames, curved, springs, force_scale)?;
        Self::build(
            node_count,
            &frames,
            connectors,
            &curved,
            &springs,
            force_scale,
        )
    }

    /// K2b: the force scale this evidence was formed at.
    pub fn force_scale(&self) -> ForceScale {
        self.force_scale
    }

    /// Screen each actual connected body using only selected ground constraints.
    pub fn qualified_passive_family(&self) -> bool {
        qualified_passive_family(&self.edges)
    }

    pub fn geometry(&self, prescribed: &[(usize, f64)]) -> Result<(), StructuralError> {
        BodyEvidence {
            coordinates: &self.coordinates,
            edges: &self.edges,
            spring_ground: &self.spring_ground,
            direction_rows: &[],
            w4: None,
        }
        .geometry(prescribed)
    }

    /// K5 (D1 §4.9, W4; ROOT's K5 ruling Q1(b)): `geometry` with the
    /// constrained-body witness for mixed bodies. Called only in the four
    /// selected branches of the formation-checked entries.
    fn constrained_geometry(
        &self,
        prescribed: &[(usize, f64)],
        curved_sources: &[CurvedBendMacroElement],
    ) -> Result<(), StructuralError> {
        BodyEvidence {
            coordinates: &self.coordinates,
            edges: &self.edges,
            spring_ground: &self.spring_ground,
            direction_rows: &[],
            w4: Some(W4Context {
                formation: &self.formation,
                curved_sources,
                force_scale: self.force_scale,
            }),
        }
        .geometry(prescribed)
    }

    /// Attaches the case's identified ledger terms. `solve` then also runs
    /// the kernel's load-fidelity audit against the given force vector (the
    /// C3-detect entry point): a flagged row makes the case Sensitive with a
    /// `LoadFidelityReport`, never a refusal. The solve itself is unchanged.
    pub fn with_force_terms(mut self, terms: &[ForceTerm]) -> Self {
        self.force_terms = Some(terms.to_vec());
        self
    }

    /// T4-U8 (Design §4 item 2): names each frame's member identity, parallel
    /// to the frames this evidence was built from (the source prefix its
    /// member's load primitives carry). K-D5's formation source carries them,
    /// so each straight load primitive is bound to its own member's frame; a
    /// source with straight primitives and no identities fails closed.
    pub fn with_frame_members(mut self, members: &[String]) -> Self {
        self.formation.frame_members = members.to_vec();
        self
    }

    fn symmetry_basis(&self) -> String {
        symmetry_basis(&self.edges)
    }

    /// The `&[f64]` linear solve (C3-detect when `with_force_terms` is set), for this crate's
    /// tests; the product calls the typed `solve_assembled`.
    #[cfg(test)]
    pub(crate) fn solve(
        &self,
        k: &[Vec<f64>],
        f: &[f64],
        free: &[usize],
        prescribed: &[(usize, f64)],
        mode: LinearSolveMode,
    ) -> Result<StructuralSolution, StructuralError> {
        unscaled_evidence(self.force_scale)?;
        self.geometry(prescribed)?;
        let symmetry_basis = self.symmetry_basis();
        let system = StructuralSystem {
            stiffness: k,
            force: f,
            free_dofs: free,
            prescribed,
            contributions: Some(&self.contributions),
            contribution_groups: Some(&self.contribution_groups),
            symmetry: Some(SymmetryEvidence {
                absolute_roundoff: &self.absolute_roundoff,
                operation_counts: &self.operation_counts,
                basis: &symmetry_basis,
            }),
        };
        if let Some(terms) = &self.force_terms {
            let prepared = structural::prepare_structural_with_force_terms(&system, terms)?;
            return solve_prepared(prepared, mode);
        }
        match mode {
            LinearSolveMode::DenseScrutiny => structural::solve_structural_dense(&system),
            LinearSolveMode::SparseInteractive => {
                open_pipe_stress_sparse_direct::structural::solve_structural_sparse(&system)
            }
        }
    }

    /// K-D5's linear entry (D1 §4.3.1): `solve_assembled` (the ledger-built
    /// `AssembledForce`, S11-F), plus the D-5 formation check before a Passed
    /// result is published; the check's residual ρ uses the ledger terms.
    /// Called only from the product's linear route
    /// (`solve_preview_reduced_system`); the nonlinear loop keeps the unchanged
    /// `solve_binary64` (pinned in `s11k_tests`).
    ///
    /// - `curved_sources` are the macro elements the curved slots were formed
    ///   from. Each slot is matched by its node indices and by bitwise equality
    ///   of `global_stiffness()` with the slot's matrix, in any order. A slot
    ///   with no match, or an explicit slot, cannot be re-formed, and the case
    ///   is demoted with `formation_check_unavailable` (fail closed).
    /// - `selected` is false for an invocation with any nonlinear support: ROOT's
    ///   ruling that such a case is never selected. It then runs the unchanged
    ///   `solve_assembled` and keeps its ordinary result and standing exactly as
    ///   today.
    ///
    /// Values are never changed; a demoted case differs only in `quality`.
    #[allow(clippy::too_many_arguments)]
    pub fn solve_assembled_with_formation_check(
        &self,
        k: &[Vec<f64>],
        f: &AssembledForce,
        free: &[usize],
        prescribed: &[(usize, f64)],
        mode: LinearSolveMode,
        curved_sources: &[CurvedBendMacroElement],
        selected: bool,
    ) -> Result<StructuralSolution, StructuralError> {
        if !selected {
            return self.solve_assembled(k, f, free, prescribed, mode);
        }
        unscaled_evidence(self.force_scale)?;
        self.constrained_geometry(prescribed, curved_sources)?;
        let symmetry_basis = self.symmetry_basis();
        let mut source = self.formation_source(curved_sources);
        source.loads = f.load_primitives().into();
        let system = StructuralSystem::assembled(
            k,
            f,
            free,
            prescribed,
            Some(&self.contributions),
            Some(SymmetryEvidence {
                absolute_roundoff: &self.absolute_roundoff,
                operation_counts: &self.operation_counts,
                basis: &symmetry_basis,
            }),
        ).with_contribution_groups(&self.contribution_groups)
        .with_formation_source(&source);
        solve_prepared(
            structural::prepare_formation_checked_structural(&system)?,
            mode,
        )
    }

    /// Nonlinear K-D5 (DEL-04-01 kd5-nonlinear-active-set.md §1.5; R2): the
    /// nonlinear route's single formation-check entry, called once after the
    /// loop has converged (never from an iteration). It prepares the
    /// converged state's system with `gate_force` exactly as `solve_assembled`
    /// does, factors it once by mode and completes the gate
    /// (`finish_confirmation`). `evaluate` then receives the gate's
    /// solution, which the caller discards apart from its standing, and a
    /// context whose K-D5 evaluations, reaction balls and displacement balls
    /// all reuse that one factor, its scale exponents, Hager estimate and
    /// epsilon_E. Every system the context evaluates has this stiffness, free
    /// map and contributions; only its ledger force (and so its load
    /// primitives) differs.
    #[allow(clippy::too_many_arguments)]
    pub fn confirm_with_formation_check(
        &self,
        k: &[Vec<f64>],
        gate_force: &AssembledForce,
        free: &[usize],
        prescribed: &[(usize, f64)],
        mode: LinearSolveMode,
        curved_sources: &[CurvedBendMacroElement],
        evaluate: impl FnOnce(&StructuralSolution, &ConfirmationContext<'_>) -> crate::confirmation::Confirmation,
    ) -> Result<crate::confirmation::Confirmation, StructuralError> {
        unscaled_evidence(self.force_scale)?;
        self.constrained_geometry(prescribed, curved_sources)?;
        let symmetry_basis = self.symmetry_basis();
        let symmetry = || SymmetryEvidence {
            absolute_roundoff: &self.absolute_roundoff,
            operation_counts: &self.operation_counts,
            basis: &symmetry_basis,
        };
        let gate = StructuralSystem::assembled(
            k,
            gate_force,
            free,
            prescribed,
            Some(&self.contributions),
            Some(symmetry()),
        ).with_contribution_groups(&self.contribution_groups);
        let prepared = structural::prepare_assembled_structural(&gate)?;
        let factor = match mode {
            LinearSolveMode::DenseScrutiny => structural::factor_structural_cholesky(&prepared),
            LinearSolveMode::SparseInteractive => {
                open_pipe_stress_sparse_direct::structural::factor_structural_ldlt(&prepared)
            }
        };
        let factor = match factor {
            Ok(factor) => factor,
            Err(error) => {
                return Err(structural::negative_pair_witness(&prepared)?.unwrap_or(error))
            }
        };
        let (solution, attempt) = structural::finish_confirmation(&factor)?;
        let evaluate_at = |force: &AssembledForce, u: &[f64], judged: bool| {
            let mut source = formation_source(&self.formation, curved_sources);
            source.loads = force.load_primitives().into();
            let system = StructuralSystem::assembled(
                k,
                force,
                free,
                prescribed,
                Some(&self.contributions),
                Some(symmetry()),
            ).with_contribution_groups(&self.contribution_groups)
            .with_formation_source(&source);
            attempt.evaluate_at(&system, u, judged)
        };
        let reaction = |force: &AssembledForce, dof: usize, u: &[f64], bound: &structural::MemberBoundInputs| {
            let mut source = formation_source(&self.formation, curved_sources);
            source.loads = force.load_primitives().into();
            structural::certify_support_reaction(&source, force, dof, u, bound)
        };
        let context = ConfirmationContext {
            evaluate_at: &evaluate_at,
            reaction: &reaction,
        };
        Ok(evaluate(&solution, &context))
    }

    /// The formation source for this assembly, with each curved slot matched
    /// to its macro element (or named as not re-formable).
    fn formation_source<'a>(&self, curved_sources: &[CurvedBendMacroElement]) -> FormationSource<'a> {
        formation_source(&self.formation, curved_sources)
    }

    /// Named, unchanged binary64 variant of `solve` for the nonlinear active-set
    /// loop's closed-gap prescribed solves (ROOT option (c) on the S11-K stop
    /// report): the kernel's right-hand side and refinement residual fold in
    /// binary64 as before S11-K. Linear callers use `solve` (exact KS1-KS3).
    pub fn solve_binary64(
        &self,
        k: &[Vec<f64>],
        f: &[f64],
        free: &[usize],
        prescribed: &[(usize, f64)],
        mode: LinearSolveMode,
    ) -> Result<StructuralSolution, StructuralError> {
        unscaled_evidence(self.force_scale)?;
        self.geometry(prescribed)?;
        let symmetry_basis = self.symmetry_basis();
        let system = StructuralSystem {
            stiffness: k,
            force: f,
            free_dofs: free,
            prescribed,
            contributions: Some(&self.contributions),
            contribution_groups: Some(&self.contribution_groups),
            symmetry: Some(SymmetryEvidence {
                absolute_roundoff: &self.absolute_roundoff,
                operation_counts: &self.operation_counts,
                basis: &symmetry_basis,
            }),
        };
        let mut prepared = structural::prepare_structural_binary64(&system)?;
        prepared.refine_once = self.refine_on_repeat;
        prepared.moving_contacts = &self.moving_contacts;
        prepared.end_balance = self.end_balance;
        prepared.contact = self.balances.as_deref().map(|balances| structural::ContactFrame {
            only_if_stalled: false,
            repeated_contact: self.repeated_contact,
            ledger: None,
            balances,
            elements: &self.formation.frames,
            springs: &self.formation.springs,
            terms: &self.contributions,
        });
        solve_prepared(prepared, mode)
    }

    /// Typed sibling of `solve` (S11-K; dormant until S11-F): the force is the
    /// ledger-built `AssembledForce`, so the kernel's right-hand side (KS1),
    /// refinement residual (KS3) and load-fidelity audit use its terms.
    /// ```compile_fail
    /// use open_pipe_stress_frame_kernel::open_pipe_stress_nonlinear_integration::structural_adapter::AssemblyEvidence;
    /// use open_pipe_stress_frame_kernel::open_pipe_stress_nonlinear_integration::LinearSolveMode;
    /// let evidence = AssemblyEvidence::new(1, &[], &[], &[], &[]).unwrap();
    /// let k = vec![vec![1.0; 6]; 6];
    /// let force: Vec<f64> = vec![0.0; 6];
    /// let _ = evidence.solve_assembled(&k, &force, &[0], &[], LinearSolveMode::DenseScrutiny);
    /// ```
    /// The positive twin (RV1-N8): the same call compiles with a ledger-built
    /// `AssembledForce`, so the failure above is the refused `Vec<f64>`.
    /// ```
    /// use open_pipe_stress_frame_kernel::load_ledger::LoadLedger;
    /// use open_pipe_stress_frame_kernel::open_pipe_stress_nonlinear_integration::structural_adapter::AssemblyEvidence;
    /// use open_pipe_stress_frame_kernel::open_pipe_stress_nonlinear_integration::LinearSolveMode;
    /// let evidence = AssemblyEvidence::new(1, &[], &[], &[], &[]).unwrap();
    /// let k = vec![vec![1.0; 6]; 6];
    /// let force = LoadLedger::new().finish(6).unwrap();
    /// let _ = evidence.solve_assembled(&k, &force, &[0], &[], LinearSolveMode::DenseScrutiny);
    /// ```
    pub fn solve_assembled(
        &self,
        k: &[Vec<f64>],
        f: &AssembledForce,
        free: &[usize],
        prescribed: &[(usize, f64)],
        mode: LinearSolveMode,
    ) -> Result<StructuralSolution, StructuralError> {
        unscaled_evidence(self.force_scale)?;
        self.geometry(prescribed)?;
        let symmetry_basis = self.symmetry_basis();
        let system = StructuralSystem::assembled(
            k,
            f,
            free,
            prescribed,
            Some(&self.contributions),
            Some(SymmetryEvidence {
                absolute_roundoff: &self.absolute_roundoff,
                operation_counts: &self.operation_counts,
                basis: &symmetry_basis,
            }),
        ).with_contribution_groups(&self.contribution_groups);
        solve_prepared(structural::prepare_assembled_structural(&system)?, mode)
    }

    /// K2b (D1 §4.7): the force-scaled sibling of `solve_assembled`.
    /// - `k` is the stiffness formed at this evidence's 2^b (the kernel's
    ///   assembly with `SparseAssemblyOptions::with_force_scale`, or its dense
    ///   view). A matrix at another scale fails M03's contribution audit.
    /// - `f` is the case's **unscaled** ledger force; its terms are taken at
    ///   2^b here (`AssembledForce::force_scaled`), exactly.
    /// - The result is unscaled for publication
    ///   (`structural::unscale_structural_solution`: each residual-record
    ///   field with its explicit outcome), and a `StructuralError` has its
    ///   payload unscaled. With `UNSCALED` the solution and errors are
    ///   `solve_assembled`'s, unchanged.
    pub fn solve_force_scaled(
        &self,
        k: &[Vec<f64>],
        f: &AssembledForce,
        free: &[usize],
        prescribed: &[(usize, f64)],
        mode: LinearSolveMode,
    ) -> Result<ForceScaledSolution, ForceScaledError> {
        let owned;
        let force = if self.force_scale.is_unscaled() {
            f
        } else {
            owned = f
                .force_scaled(self.force_scale)
                .map_err(ForceScaledError::refused)?;
            &owned
        };
        let solved = self.geometry(prescribed).and_then(|()| {
            let symmetry_basis = self.symmetry_basis();
            let system = StructuralSystem::assembled(
                k,
                force,
                free,
                prescribed,
                Some(&self.contributions),
                Some(SymmetryEvidence {
                    absolute_roundoff: &self.absolute_roundoff,
                    operation_counts: &self.operation_counts,
                    basis: &symmetry_basis,
                }),
            ).with_contribution_groups(&self.contribution_groups);
            solve_prepared(structural::prepare_assembled_structural(&system)?, mode)
        });
        force_scaled_outcome(solved, self.force_scale, f)
    }

    /// K2b (D1 §4.7): the force-scaled sibling of K-D5's linear entry
    /// `solve_assembled_with_formation_check`, with the same selection rule.
    /// `k`, `f` and the result are as in `solve_force_scaled`. The formation
    /// source holds the primitives at 2^b (the frames, connectors and springs this
    /// evidence was formed from; each curved slot matched to its macro element
    /// by the bits of the macro element's global matrix times 2^b, with E and
    /// G times 2^b), so K-D5's re-formation, its ρ and its record (in
    /// displacement units) are those of the scaled system. With `UNSCALED` it
    /// is `solve_assembled_with_formation_check`, unchanged.
    #[allow(clippy::too_many_arguments)]
    pub fn solve_force_scaled_with_formation_check(
        &self,
        k: &[Vec<f64>],
        f: &AssembledForce,
        free: &[usize],
        prescribed: &[(usize, f64)],
        mode: LinearSolveMode,
        curved_sources: &[CurvedBendMacroElement],
        selected: bool,
    ) -> Result<ForceScaledSolution, ForceScaledError> {
        if !selected {
            return self.solve_force_scaled(k, f, free, prescribed, mode);
        }
        let owned;
        let force = if self.force_scale.is_unscaled() {
            f
        } else {
            owned = f
                .force_scaled(self.force_scale)
                .map_err(ForceScaledError::refused)?;
            &owned
        };
        let screened = self.constrained_geometry(prescribed, curved_sources);
        let solved = screened.and_then(|()| {
            let symmetry_basis = self.symmetry_basis();
            let mut source =
                force_scaled_formation_source(&self.formation, curved_sources, self.force_scale);
            source.loads = force.load_primitives().into();
            let system = StructuralSystem::assembled(
                k,
                force,
                free,
                prescribed,
                Some(&self.contributions),
                Some(SymmetryEvidence {
                    absolute_roundoff: &self.absolute_roundoff,
                    operation_counts: &self.operation_counts,
                    basis: &symmetry_basis,
                }),
            ).with_contribution_groups(&self.contribution_groups)
            .with_formation_source(&source);
            solve_prepared(
                structural::prepare_formation_checked_structural(&system)?,
                mode,
            )
        });
        force_scaled_outcome(solved, self.force_scale, f)
    }
}

type FormationOutcome = Result<
    (
        Option<structural::FormationCheck>,
        Option<structural::MemberBoundInputs>,
    ),
    StructuralError,
>;
type ReactionBall = Result<structural::CertifiedRow, structural::RecoveryFailure>;

/// The confirmation attempt's evaluations (DEL-04-01
/// kd5-nonlinear-active-set.md §1.5), every one on the attempt's single
/// factor. It is built only inside `confirm_with_formation_check`.
pub struct ConfirmationContext<'a> {
    evaluate_at: &'a dyn Fn(&AssembledForce, &[f64], bool) -> FormationOutcome,
    reaction: &'a dyn Fn(&AssembledForce, usize, &[f64], &structural::MemberBoundInputs) -> ReactionBall,
}
impl ConfirmationContext<'_> {
    /// K-D5 (kd5 §2) on the system with this ledger force, at `u`; `judged`
    /// applies D5C-1.
    pub fn evaluate_at(&self, force: &AssembledForce, u: &[f64], judged: bool) -> FormationOutcome {
        (self.evaluate_at)(force, u, judged)
    }
    /// `certify_support_reaction` at `dof` on the system with this force.
    pub fn reaction(
        &self,
        force: &AssembledForce,
        dof: usize,
        u: &[f64],
        bound: &structural::MemberBoundInputs,
    ) -> ReactionBall {
        (self.reaction)(force, dof, u, bound)
    }
    /// The displacement or rotation ball at `dof` (§2.1).
    pub fn displacement(
        &self,
        dof: usize,
        u: &[f64],
        bound: &structural::MemberBoundInputs,
    ) -> ReactionBall {
        structural::certify_displacement(dof, u, bound)
    }
}

/// K1 (T3 D1 revision 5a.2 §4.8): the sparse `AssemblyEvidence`. It is built
/// by the same code as `AssemblyEvidence::new` (`EvidenceParts::new`), with
/// the formation allowances and operation counts indexed by the stiffness
/// pattern instead of n×n, so every allowance is the dense one bit for bit.
/// The contributions, S11-K's force terms, K-D5's formation primitives and
/// the geometry, qualified-family and rigid-body evidence are unchanged in
/// content.
///
/// Its solve entries take the pattern (`SparseStiffness`). In
/// `SparseInteractive` mode they run the M03 gate over the pattern; in
/// `DenseScrutiny` mode they materialize the dense view of the same values
/// and run today's dense Cholesky path, bit for bit.
#[derive(Debug, Clone)]
pub struct SparseAssemblyEvidence {
    refine_translations: bool,
    pub(super) balances: Option<Vec<structural::TranslationBalance>>,
    pub(super) repeated_contact: bool,
    pub(super) moving_contacts: Vec<usize>,
    pub(super) end_balance: Option<structural::EndBalance>,
    contributions: Vec<StiffnessContribution>,
    /// As `AssemblyEvidence::contribution_groups`.
    contribution_groups: Vec<usize>,
    pattern: SparsePattern,
    absolute_roundoff: Vec<f64>,
    operation_counts: Vec<usize>,
    coordinates: Vec<Option<[f64; 3]>>,
    edges: Vec<(usize, usize, bool)>,
    spring_ground: Vec<usize>,
    force_terms: Option<Vec<ForceTerm>>,
    formation: FormationPrimitives,
    /// K2b: as `AssemblyEvidence`'s.
    force_scale: ForceScale,
    /// R-6/R-7 (A-1): the case's skew basis; `None` on every other path. Set
    /// only by `new_with_restraint_basis`, whose one solve entry is the linear
    /// `solve_skew_with_formation_check`; no loop entry reads it.
    skew: Option<RestraintBasis>,
}

impl SparseAssemblyEvidence {
    /// `AssemblyEvidence::new` on the pattern of the assembled stiffness
    /// (`assemble_sparse_stiffness` of the same elements and springs).
    pub fn new(
        pattern: &SparsePattern,
        node_count: usize,
        frames: &[FrameElement],
        connectors: &[ObjectiveConnector],
        curved: &[CurvedBendStiffnessElement],
        springs: &[(usize, f64)],
    ) -> Result<Self, StructuralError> {
        Self::build(
            pattern,
            node_count,
            frames,
            connectors,
            curved,
            springs,
            &[],
            ForceScale::UNSCALED,
        )
    }

    #[allow(clippy::too_many_arguments)]
    fn build(
        pattern: &SparsePattern,
        node_count: usize,
        frames: &[FrameElement],
        connectors: &[ObjectiveConnector],
        curved: &[CurvedBendStiffnessElement],
        springs: &[(usize, f64)],
        node_blocks: &[(usize, [[f64; 3]; 3])],
        force_scale: ForceScale,
    ) -> Result<Self, StructuralError> {
        if Some(pattern.dimension()) != node_count.checked_mul(6) {
            return Err(StructuralError::InvalidInput("stiffness pattern dimension"));
        }
        let nnz = pattern.entry_count();
        let parts = EvidenceParts::new(
            node_count,
            frames,
            connectors,
            curved,
            springs,
            node_blocks,
            force_scale,
            SparseEvidenceStore {
                pattern: pattern.clone(),
                absolute_roundoff: vec![0.0; nnz],
                operation_counts: vec![0; nnz],
                magnitudes: vec![0.0; nnz],
                scatter_counts: vec![0; nnz],
            },
        )?;
        Ok(Self {
            refine_translations: false,
            balances: None,
            repeated_contact: false,
            moving_contacts: Vec::new(),
            end_balance: None,
            contributions: parts.contributions,
            contribution_groups: parts.groups,
            pattern: parts.store.pattern,
            absolute_roundoff: parts.store.absolute_roundoff,
            operation_counts: parts.store.operation_counts,
            coordinates: parts.coordinates,
            edges: parts.edges,
            spring_ground: parts.spring_ground,
            force_terms: None,
            formation: parts.formation,
            force_scale,
            skew: None,
        })
    }
    /// K2b: `AssemblyEvidence::new_force_scaled` on the pattern of the
    /// assembly formed at 2^b (the pattern does not depend on b).
    #[allow(clippy::too_many_arguments)]
    pub fn new_force_scaled(
        pattern: &SparsePattern,
        node_count: usize,
        frames: &[FrameElement],
        connectors: &[ObjectiveConnector],
        curved: &[CurvedBendStiffnessElement],
        springs: &[(usize, f64)],
        force_scale: ForceScale,
    ) -> Result<Self, StructuralError> {
        if force_scale.is_unscaled() {
            return Self::new(pattern, node_count, frames, connectors, curved, springs);
        }
        let (frames, curved, springs) =
            force_scaled_primitives(frames, curved, springs, force_scale)?;
        Self::build(
            pattern,
            node_count,
            &frames,
            connectors,
            &curved,
            &springs,
            &[],
            force_scale,
        )
    }
    /// K2b: the force scale this evidence was formed at.
    pub fn force_scale(&self) -> ForceScale {
        self.force_scale
    }
    /// `AssemblyEvidence::with_force_terms` (S11-K's C3-detect terms).
    pub fn with_force_terms(mut self, terms: &[ForceTerm]) -> Self {
        self.force_terms = Some(terms.to_vec());
        self
    }
    /// `AssemblyEvidence::with_frame_members` (T4-U8, Design §4 item 2).
    pub fn with_frame_members(mut self, members: &[String]) -> Self {
        self.formation.frame_members = members.to_vec();
        self
    }
    /// Retain the same translational equilibrium when the contact is
    /// absent or represented by a rigid guide in an ordinary frame solve.
    pub fn with_translation_refinement(mut self) -> Self {
        self.refine_translations = true;
        self
    }

    fn linear_balances(&self, force: &AssembledForce, prescribed: &[(usize, f64)]) -> Option<Vec<structural::TranslationBalance>> {
        use crate::DOF_PER_NODE;
        if !self.refine_translations
            || !self.formation.curved.is_empty()
            || !self.formation.connectors.is_empty()
            || self.skew.is_some()
            || force.len() != self.pattern.dimension()
            || prescribed.iter().any(|&(d, v)| d >= force.len() || v != 0.0)
        {
            return None;
        }
        // Why: A guide can carry the resultant only when no other restraint shares that direction.
        let mut fixed = vec![false; force.len()];
        for &(d, _) in prescribed {
            fixed[d] = true;
        }
        let mut guided = Vec::new();
        for (n, node) in fixed.chunks_mut(DOF_PER_NODE).enumerate() {
            if node.iter().all(|&v| v) { continue; }
            for (axis, held) in node.iter_mut().take(3).enumerate() {
                if *held {
                    guided.push(n * DOF_PER_NODE + axis);
                    *held = false;
                }
            }
        }
        let balances = (0..3).filter_map(|axis| {
            let balance = structural::TranslationBalance::from_terms(axis, &fixed, &self.contributions, force.values(), Some(force))?;
            guided.iter().all(|&d| d % DOF_PER_NODE != axis || d == balance.dof).then_some(balance)
        }).collect();
        structural::TranslationBalance::for_frame(balances, &self.formation.frames, &fixed)
    }

    pub fn qualified_passive_family(&self) -> bool {
        qualified_passive_family(&self.edges)
    }
    pub fn geometry(&self, prescribed: &[(usize, f64)]) -> Result<(), StructuralError> {
        BodyEvidence {
            coordinates: &self.coordinates,
            edges: &self.edges,
            spring_ground: &self.spring_ground,
            direction_rows: &[],
            w4: None,
        }
        .geometry(prescribed)
    }
    /// K5: `AssemblyEvidence::constrained_geometry` (the four selected
    /// branches only).
    fn constrained_geometry(
        &self,
        prescribed: &[(usize, f64)],
        curved_sources: &[CurvedBendMacroElement],
    ) -> Result<(), StructuralError> {
        BodyEvidence {
            coordinates: &self.coordinates,
            edges: &self.edges,
            spring_ground: &self.spring_ground,
            direction_rows: &[],
            w4: Some(W4Context {
                formation: &self.formation,
                curved_sources,
                force_scale: self.force_scale,
            }),
        }
        .geometry(prescribed)
    }
    pub fn pattern(&self) -> &SparsePattern {
        &self.pattern
    }
    /// The contributions, both triangles, in assembly order (as
    /// `AssemblyEvidence::contributions`).
    pub fn contributions(&self) -> &[StiffnessContribution] {
        &self.contributions
    }
    /// The formation allowance of each pattern entry.
    pub fn absolute_roundoff(&self) -> &[f64] {
        &self.absolute_roundoff
    }
    /// The operation count of each pattern entry.
    pub fn operation_counts(&self) -> &[usize] {
        &self.operation_counts
    }
    /// Deterministic storage counts: pattern entries and contributions.
    pub fn storage_counts(&self) -> SparseEvidenceCounts {
        SparseEvidenceCounts {
            pattern_entries: self.pattern.entry_count(),
            contributions: self.contributions.len(),
        }
    }
    /// The dense (n×n) view of the allowances and operation counts, as
    /// `AssemblyEvidence` holds them (0 where nothing is stored).
    pub fn dense_symmetry_view(&self) -> (Vec<Vec<f64>>, Vec<Vec<usize>>) {
        let n = self.pattern.dimension();
        let mut roundoff = vec![vec![0.0; n]; n];
        let mut counts = vec![vec![0; n]; n];
        for row in 0..n {
            for index in self.pattern.row_range(row) {
                let col = self.pattern.column(index);
                roundoff[row][col] = self.absolute_roundoff[index];
                counts[row][col] = self.operation_counts[index];
            }
        }
        (roundoff, counts)
    }
    /// As `AssemblyEvidence::contribution_groups`.
    pub fn contribution_groups(&self) -> &[usize] {
        &self.contribution_groups
    }

    /// RT-A3 P: the pattern sibling of `AssemblyEvidence::solve_binary64`, the
    /// nonlinear loop's named, unchanged binary64 solve (ROOT option (c)). In
    /// `SparseInteractive` it prepares on the pattern with the binary64 binding
    /// (`prepare_sparse_structural_binary64`) and orders, factors and finishes
    /// on the pattern; the prepared system is the dense one entry for entry, so
    /// the solution is the dense-derived sparse solve's bit for bit. In
    /// `DenseScrutiny` it materializes the dense view of the same values and
    /// allowances and runs `prepare_structural_binary64` and the dense
    /// Cholesky: `AssemblyEvidence::solve_binary64`, bit for bit.
    pub fn solve_binary64(
        &self,
        k: &SparseStiffness,
        f: &[f64],
        free: &[usize],
        prescribed: &[(usize, f64)],
        mode: LinearSolveMode,
    ) -> Result<StructuralSolution, StructuralError> {
        unscaled_evidence(self.force_scale)?;
        self.check_pattern(k)?;
        self.geometry(prescribed)?;
        let symmetry_basis = symmetry_basis(&self.edges);
        match mode {
            LinearSolveMode::DenseScrutiny => {
                let dense = k.to_dense();
                let (roundoff, counts) = self.dense_symmetry_view();
                let system = StructuralSystem {
                    stiffness: &dense,
                    force: f,
                    free_dofs: free,
                    prescribed,
                    contributions: Some(&self.contributions),
                    contribution_groups: Some(&self.contribution_groups),
                    symmetry: Some(SymmetryEvidence {
                        absolute_roundoff: &roundoff,
                        operation_counts: &counts,
                        basis: &symmetry_basis,
                    }),
                };
                let mut prepared = structural::prepare_structural_binary64(&system)?;
                prepared.moving_contacts = &self.moving_contacts;
                prepared.end_balance = self.end_balance;
                solve_prepared(prepared, mode)
            }
            LinearSolveMode::SparseInteractive => {
                let system = SparseStructuralSystem::new(
                    k,
                    f,
                    free,
                    prescribed,
                    Some(&self.contributions),
                    Some(self.sparse_symmetry(&symmetry_basis)),
                )
                .with_contribution_groups(&self.contribution_groups);
                let mut prepared = structural::prepare_sparse_structural_binary64(&system)?;
                prepared.moving_contacts = &self.moving_contacts;
                prepared.end_balance = self.end_balance;
                solve_sparse_prepared(prepared)
            }
        }
    }

    /// RT-A3 P step 3: `solve_binary64` in `SparseInteractive` on the iterate's
    /// one factor. The first call of an iterate factors (with the witness on a
    /// refused factor) and keeps the factor in `shared`; every later call
    /// prepares its own right-hand side and completes on that factor
    /// (`finish_sparse_structural_on`, which refuses a prepared matrix that is
    /// not the factor's bit for bit). Each result is the separate
    /// `solve_binary64`'s, bit for bit.
    pub fn solve_binary64_shared(
        &self,
        k: &SparseStiffness,
        f: &[f64],
        free: &[usize],
        prescribed: &[(usize, f64)],
        shared: &mut Option<SharedSparseFactor>,
    ) -> Result<StructuralSolution, StructuralError> {
        unscaled_evidence(self.force_scale)?;
        self.check_pattern(k)?;
        self.geometry(prescribed)?;
        let symmetry_basis = symmetry_basis(&self.edges);
        let system = SparseStructuralSystem::new(
            k,
            f,
            free,
            prescribed,
            Some(&self.contributions),
            Some(self.sparse_symmetry(&symmetry_basis)),
        )
        .with_contribution_groups(&self.contribution_groups);
        let mut prepared = structural::prepare_sparse_structural_binary64(&system)?;
        prepared.moving_contacts = &self.moving_contacts;
        prepared.end_balance = self.end_balance;
        prepared.contact = self.balances.as_deref().map(|balances| structural::ContactFrame {
            only_if_stalled: false,
            repeated_contact: self.repeated_contact,
            ledger: None,
            balances,
            elements: &self.formation.frames,
            springs: &self.formation.springs,
            terms: &self.contributions,
        });
        if let Some(factor) = shared.as_ref() {
            #[cfg(test)]
            SHARED_FACTOR_COUNTS.with(|c| c.set((c.get().0, c.get().1 + 1)));
            return structural::finish_sparse_structural_on(factor, &prepared);
        }
        #[cfg(test)]
        SHARED_FACTOR_COUNTS.with(|c| c.set((c.get().0 + 1, c.get().1)));
        // `solve_sparse_prepared`'s sequence, keeping the factor.
        let factor = match factor_sparse_structural_ldlt(&prepared) {
            Ok(factor) => factor,
            Err(error) => {
                return Err(structural::sparse_negative_pair_witness(&prepared)?.unwrap_or(error))
            }
        };
        let solution = structural::finish_sparse_structural(&factor);
        *shared = Some(factor.share());
        solution
    }

    /// RT-A3 P step 5: the pattern sibling of
    /// `AssemblyEvidence::confirm_with_formation_check` (DEL-04-01
    /// kd5-nonlinear-active-set.md §1.5), the sparse loop's single
    /// confirmation entry after convergence. The converged state's system is
    /// prepared on the pattern with `gate_force` as the typed linear solve
    /// prepares it (`prepare_assembled_sparse_structural`), factored once by the
    /// pattern's skyline LDL and completed by `finish_sparse_confirmation`;
    /// every K-D5 evaluation, reaction ball and displacement ball of the
    /// context reuses that factor, its scale exponents, Hager estimate and
    /// epsilon_E, reading K and the prepared matrix through the pattern. The
    /// prepared system is the dense one entry for entry (K1), so the attempt
    /// is the dense-derived sparse attempt's. Only `SparseInteractive`: dense
    /// scrutiny confirms on `AssemblyEvidence`.
    #[allow(clippy::too_many_arguments)]
    pub fn confirm_with_formation_check(
        &self,
        k: &SparseStiffness,
        gate_force: &AssembledForce,
        free: &[usize],
        prescribed: &[(usize, f64)],
        mode: LinearSolveMode,
        curved_sources: &[CurvedBendMacroElement],
        evaluate: impl FnOnce(&StructuralSolution, &ConfirmationContext<'_>) -> crate::confirmation::Confirmation,
    ) -> Result<crate::confirmation::Confirmation, StructuralError> {
        if mode != LinearSolveMode::SparseInteractive {
            return Err(StructuralError::InvalidInput(
                "pattern confirmation is sparse interactive only",
            ));
        }
        unscaled_evidence(self.force_scale)?;
        self.check_pattern(k)?;
        self.constrained_geometry(prescribed, curved_sources)?;
        let symmetry_basis = symmetry_basis(&self.edges);
        let gate = SparseStructuralSystem::assembled(
            k,
            gate_force,
            free,
            prescribed,
            Some(&self.contributions),
            Some(self.sparse_symmetry(&symmetry_basis)),
        )
        .with_contribution_groups(&self.contribution_groups);
        let prepared = structural::prepare_assembled_sparse_structural(&gate)?;
        let factor = match factor_sparse_structural_ldlt(&prepared) {
            Ok(factor) => factor,
            Err(error) => {
                return Err(structural::sparse_negative_pair_witness(&prepared)?.unwrap_or(error))
            }
        };
        let (solution, attempt) = structural::finish_sparse_confirmation(&factor)?;
        let evaluate_at = |force: &AssembledForce, u: &[f64], judged: bool| {
            let mut source = formation_source(&self.formation, curved_sources);
            source.loads = force.load_primitives().into();
            let system = SparseStructuralSystem::assembled(
                k,
                force,
                free,
                prescribed,
                Some(&self.contributions),
                Some(self.sparse_symmetry(&symmetry_basis)),
            )
            .with_contribution_groups(&self.contribution_groups)
            .with_formation_source(&source);
            attempt.evaluate_at(&system, u, judged)
        };
        let reaction = |force: &AssembledForce, dof: usize, u: &[f64], bound: &structural::MemberBoundInputs| {
            let mut source = formation_source(&self.formation, curved_sources);
            source.loads = force.load_primitives().into();
            structural::certify_support_reaction(&source, force, dof, u, bound)
        };
        let context = ConfirmationContext {
            evaluate_at: &evaluate_at,
            reaction: &reaction,
        };
        Ok(evaluate(&solution, &context))
    }

    /// RT-A3 P: the loop's product-equilibrium measurement (binary64 binding)
    /// on the pattern, over the same contributions and per-entry allowances
    /// as the dense loop's `product_equilibrium::evaluate`.
    pub(crate) fn product_equilibrium_binary64(
        &self,
        k: &SparseStiffness,
        f: &[f64],
        free: &[usize],
        prescribed: &[(usize, f64)],
        u: &[f64],
    ) -> Result<crate::product_equilibrium::ProductEquilibriumReport, StructuralError> {
        let system = SparseStructuralSystem::new(
            k,
            f,
            free,
            prescribed,
            Some(&self.contributions),
            Some(self.sparse_symmetry("same retained structural assembly evidence")),
        )
        .with_contribution_groups(&self.contribution_groups);
        crate::product_equilibrium::evaluate_sparse(&system, u)
    }

    fn check_pattern(&self, k: &SparseStiffness) -> Result<(), StructuralError> {
        if k.pattern() != &self.pattern {
            return Err(StructuralError::InvalidInput(
                "stiffness pattern differs from the assembly evidence",
            ));
        }
        Ok(())
    }

    /// The pattern-taking sibling of `AssemblyEvidence::solve_assembled`.
    pub fn solve_assembled(
        &self,
        k: &SparseStiffness,
        f: &AssembledForce,
        free: &[usize],
        prescribed: &[(usize, f64)],
        mode: LinearSolveMode,
    ) -> Result<StructuralSolution, StructuralError> {
        unscaled_evidence(self.force_scale)?;
        self.check_pattern(k)?;
        self.geometry(prescribed)?;
        let symmetry_basis = symmetry_basis(&self.edges);
        // Why: A refused preliminary solve prevents the active set starting, even for an undriven direction.
        let balances = self.linear_balances(f, prescribed);
        let contact = balances.as_deref().map(|balances| structural::ContactFrame {
            only_if_stalled: true,
            repeated_contact: false,
            ledger: Some(f),
            balances,
            elements: &self.formation.frames,
            springs: &self.formation.springs,
            terms: &self.contributions,
        });
        match mode {
            LinearSolveMode::DenseScrutiny => {
                let dense = k.to_dense();
                let (roundoff, counts) = self.dense_symmetry_view();
                let system = StructuralSystem::assembled(
                    &dense,
                    f,
                    free,
                    prescribed,
                    Some(&self.contributions),
                    Some(SymmetryEvidence {
                        absolute_roundoff: &roundoff,
                        operation_counts: &counts,
                        basis: &symmetry_basis,
                    }),
                ).with_contribution_groups(&self.contribution_groups);
                let mut prepared = structural::prepare_assembled_structural(&system)?;
                prepared.contact = contact;
                solve_prepared(prepared, mode)
            }
            LinearSolveMode::SparseInteractive => {
                let system = SparseStructuralSystem::assembled(
                    k,
                    f,
                    free,
                    prescribed,
                    Some(&self.contributions),
                    Some(self.sparse_symmetry(&symmetry_basis)),
                ).with_contribution_groups(&self.contribution_groups);
                let mut prepared = structural::prepare_assembled_sparse_structural(&system)?;
                prepared.contact = contact;
                solve_sparse_prepared(prepared)
            }
        }
    }

    /// The pattern-taking sibling of
    /// `AssemblyEvidence::solve_assembled_with_formation_check` (K-D5's linear
    /// entry): the same selection rule and the same formation source.
    #[allow(clippy::too_many_arguments)]
    pub fn solve_assembled_with_formation_check(
        &self,
        k: &SparseStiffness,
        f: &AssembledForce,
        free: &[usize],
        prescribed: &[(usize, f64)],
        mode: LinearSolveMode,
        curved_sources: &[CurvedBendMacroElement],
        selected: bool,
    ) -> Result<StructuralSolution, StructuralError> {
        if !selected {
            return self.solve_assembled(k, f, free, prescribed, mode);
        }
        unscaled_evidence(self.force_scale)?;
        self.check_pattern(k)?;
        self.constrained_geometry(prescribed, curved_sources)?;
        let symmetry_basis = symmetry_basis(&self.edges);
        let mut source = formation_source(&self.formation, curved_sources);
        source.loads = f.load_primitives().into();
        let balances = self.linear_balances(f, prescribed);
        let contact = balances.as_deref().map(|balances| structural::ContactFrame {
            only_if_stalled: false,
            repeated_contact: false,
            ledger: Some(f),
            balances,
            elements: &self.formation.frames,
            springs: &self.formation.springs,
            terms: &self.contributions,
        });
        match mode {
            LinearSolveMode::DenseScrutiny => {
                let dense = k.to_dense();
                let (roundoff, counts) = self.dense_symmetry_view();
                let system = StructuralSystem::assembled(
                    &dense,
                    f,
                    free,
                    prescribed,
                    Some(&self.contributions),
                    Some(SymmetryEvidence {
                        absolute_roundoff: &roundoff,
                        operation_counts: &counts,
                        basis: &symmetry_basis,
                    }),
                ).with_contribution_groups(&self.contribution_groups)
                .with_formation_source(&source);
                let mut prepared = structural::prepare_formation_checked_structural(&system)?;
                prepared.contact = contact;
                solve_prepared(prepared, mode)
            }
            LinearSolveMode::SparseInteractive => {
                let system = SparseStructuralSystem::assembled(
                    k,
                    f,
                    free,
                    prescribed,
                    Some(&self.contributions),
                    Some(self.sparse_symmetry(&symmetry_basis)),
                ).with_contribution_groups(&self.contribution_groups)
                .with_formation_source(&source);
                let mut prepared = structural::prepare_formation_checked_sparse_structural(&system)?;
                prepared.contact = contact;
                solve_sparse_prepared(prepared)
            }
        }
    }

    /// R-6/R-7 A-1 (DEL-04-03 Work `skew-restraints.md` §11, §15 step 6): `new`
    /// on the pattern of an assembly that holds the basis's skew spring blocks
    /// (`SparseAssemblyOptions::with_node_blocks`), whose nine contributions
    /// each follow the springs. The evidence keeps the basis for its one entry,
    /// the linear `solve_skew_with_formation_check`. The nonlinear loop never
    /// builds this evidence: skew with any nonlinear support is refused by name
    /// before any solve (§2.2 item 3), so a loop path carries no basis.
    #[allow(clippy::too_many_arguments)]
    pub fn new_with_restraint_basis(
        pattern: &SparsePattern,
        node_count: usize,
        frames: &[FrameElement],
        connectors: &[ObjectiveConnector],
        curved: &[CurvedBendStiffnessElement],
        springs: &[(usize, f64)],
        basis: &RestraintBasis,
    ) -> Result<Self, StructuralError> {
        if basis.node_count() != node_count {
            return Err(StructuralError::InvalidInput("restraint basis node count"));
        }
        let blocks: Vec<(usize, [[f64; 3]; 3])> = (0..basis.springs().len())
            .map(|s| (basis.springs()[s].node, basis.spring_block(s)))
            .collect();
        let mut evidence = Self::build(
            pattern,
            node_count,
            frames,
            connectors,
            curved,
            springs,
            &blocks,
            ForceScale::UNSCALED,
        )?;
        evidence.skew = Some(basis.clone());
        Ok(evidence)
    }

    /// Whether this evidence carries a skew basis (only `new_with_restraint_basis`'s).
    pub fn has_restraint_basis(&self) -> bool {
        self.skew.is_some()
    }

    /// R-6/R-7 A-1: the PF linear entry on the transformed system (§6, §10).
    /// `k` is the physical assembly (with the skew blocks), `f` the physical
    /// ledger and `prescribed` the physical axis restraints with their values,
    /// in `axis_restrained` order (zero at a stop's node; §2.2 item 9 is judged
    /// before). It forms K′ = QᵀKQ, f′ = Qᵀf and the coordinate partition, the
    /// coordinate contributions and §10.3's allowances, screens the geometry with
    /// the basis's direction rows (§9), and solves on coordinates through the
    /// M03 gate with K-D5 bound to the physical source (`SkewFormation`). The
    /// solution is in coordinates (v, and the coordinate member bound); the
    /// caller lifts it (`RestraintBasis::lift`, `lift_member_bound`).
    pub fn solve_skew_with_formation_check(
        &self,
        k: &SparseStiffness,
        f: &AssembledForce,
        prescribed: &[(usize, f64)],
        mode: LinearSolveMode,
        curved_sources: &[CurvedBendMacroElement],
    ) -> Result<StructuralSolution, StructuralError> {
        let basis = self.skew.as_ref().ok_or(StructuralError::InvalidInput("no restraint basis"))?;
        unscaled_evidence(self.force_scale)?;
        self.check_pattern(k)?;
        if prescribed.len() != basis.axis_restrained().len()
            || prescribed.iter().zip(basis.axis_restrained()).any(|(&(dof, _), &axis)| dof != axis)
        {
            return Err(StructuralError::InvalidInput("skew prescribed map"));
        }
        // §6.2: a transform product below the split range (P1) or a non-finite
        // rounding is refused on the ordinary failure path with the error named,
        // never rounded; a coordinate is not a physical DOF, so none is named.
        // Astra B4: so is the transformed load's or the reduced coordinate load's
        // range or non-finite failure, split on the typed variant (the ledger's
        // `Sum` with `NonRepresentable` or `NonFinite`; the reduction's
        // `NonFiniteInput`, which there can only be the adjusted force's rounding).
        // A shape or sum error (a ledger term's source or DOF, the accumulator's
        // capacity, a reduction length or DOF) is outside the entry's contract (the
        // backstop).
        let basis_error = |error| match error {
            BasisError::SplitRange { .. } => StructuralError::NumericallyUnresolved {
                reason: "restraint_basis: split range in the coordinate transform",
                global_dof: None,
            },
            BasisError::NonFinite { .. } => StructuralError::NumericallyUnresolved {
                reason: "restraint_basis: non-finite rounding in the coordinate transform",
                global_dof: None,
            },
            BasisError::Ledger(LedgerError::Sum { error: SumError::NonRepresentable | SumError::NonFinite, .. }) => {
                StructuralError::NumericallyUnresolved {
                    reason: "restraint_basis: the transformed load is outside binary64",
                    global_dof: None,
                }
            }
            BasisError::Reduction(FrameKernelError::NonFiniteInput { .. }) => StructuralError::NumericallyUnresolved {
                reason: "restraint_basis: the reduced coordinate load is outside binary64",
                global_dof: None,
            },
            _ => StructuralError::InvalidInput("restraint basis transform"),
        };
        let direction_rows: Vec<GroundRow> = basis
            .ground_rows()
            .into_iter()
            .filter(|row| matches!(row, GroundRow::Direction { .. }))
            .collect();
        BodyEvidence {
            coordinates: &self.coordinates,
            edges: &self.edges,
            spring_ground: &self.spring_ground,
            direction_rows: &direction_rows,
            w4: Some(W4Context {
                formation: &self.formation,
                curved_sources,
                force_scale: self.force_scale,
            }),
        }
        .geometry(prescribed)?;
        let k_prime = basis.transform_stiffness(k).map_err(basis_error)?;
        let values: Vec<f64> = prescribed.iter().map(|&(_, g)| g).collect();
        let coordinates = basis.reduce(&k_prime, f, Some(&values)).map_err(basis_error)?;
        let (contributions, groups) = basis
            .transform_contributions(&self.contributions, Some(&self.contribution_groups))
            .map_err(basis_error)?;
        let groups = groups.unwrap_or_default();
        let (roundoff, counts) = basis
            .transform_roundoff(k, &k_prime, &self.absolute_roundoff, &self.operation_counts)
            .map_err(basis_error)?;
        let skew = SkewFormation {
            basis,
            physical_force: f,
            physical_contributions: &self.contributions,
        };
        let mut source = formation_source(&self.formation, curved_sources);
        source.loads = f.load_primitives().into();
        source.restraint = Some(&skew);
        let symmetry_basis = symmetry_basis(&self.edges);
        let free = &coordinates.reduced.free_dofs;
        let coordinate_prescribed = &coordinates.reduced.prescribed;
        match mode {
            LinearSolveMode::DenseScrutiny => {
                let dense = k_prime.to_dense();
                let n = k_prime.dimension();
                let mut dense_roundoff = vec![vec![0.0; n]; n];
                let mut dense_counts = vec![vec![0; n]; n];
                for row in 0..n {
                    for index in k_prime.pattern().row_range(row) {
                        let col = k_prime.pattern().column(index);
                        dense_roundoff[row][col] = roundoff[index];
                        dense_counts[row][col] = counts[index];
                    }
                }
                let system = StructuralSystem::assembled(
                    &dense,
                    &coordinates.force,
                    free,
                    coordinate_prescribed,
                    Some(&contributions),
                    Some(SymmetryEvidence {
                        absolute_roundoff: &dense_roundoff,
                        operation_counts: &dense_counts,
                        basis: &symmetry_basis,
                    }),
                )
                .with_contribution_groups(&groups)
                .with_formation_source(&source);
                solve_prepared(structural::prepare_formation_checked_structural(&system)?, mode)
            }
            LinearSolveMode::SparseInteractive => {
                let system = SparseStructuralSystem::assembled(
                    &k_prime,
                    &coordinates.force,
                    free,
                    coordinate_prescribed,
                    Some(&contributions),
                    Some(SparseSymmetryEvidence {
                        absolute_roundoff: &roundoff,
                        operation_counts: &counts,
                        basis: &symmetry_basis,
                    }),
                )
                .with_contribution_groups(&groups)
                .with_formation_source(&source);
                solve_sparse_prepared(structural::prepare_formation_checked_sparse_structural(&system)?)
            }
        }
    }

    /// The pattern-taking sibling of the crate's `&[f64]` `solve` (C3-detect
    /// when `with_force_terms` is set), for this crate's tests.
    #[cfg(test)]
    pub(crate) fn solve(
        &self,
        k: &SparseStiffness,
        f: &[f64],
        free: &[usize],
        prescribed: &[(usize, f64)],
        mode: LinearSolveMode,
    ) -> Result<StructuralSolution, StructuralError> {
        unscaled_evidence(self.force_scale)?;
        self.check_pattern(k)?;
        self.geometry(prescribed)?;
        let symmetry_basis = symmetry_basis(&self.edges);
        match mode {
            LinearSolveMode::DenseScrutiny => {
                let dense = k.to_dense();
                let (roundoff, counts) = self.dense_symmetry_view();
                let system = StructuralSystem {
                    stiffness: &dense,
                    force: f,
                    free_dofs: free,
                    prescribed,
                    contributions: Some(&self.contributions),
                    contribution_groups: Some(&self.contribution_groups),
                    symmetry: Some(SymmetryEvidence {
                        absolute_roundoff: &roundoff,
                        operation_counts: &counts,
                        basis: &symmetry_basis,
                    }),
                };
                if let Some(terms) = &self.force_terms {
                    let prepared = structural::prepare_structural_with_force_terms(&system, terms)?;
                    return solve_prepared(prepared, mode);
                }
                structural::solve_structural_dense(&system)
            }
            LinearSolveMode::SparseInteractive => {
                let system = SparseStructuralSystem::new(
                    k,
                    f,
                    free,
                    prescribed,
                    Some(&self.contributions),
                    Some(self.sparse_symmetry(&symmetry_basis)),
                ).with_contribution_groups(&self.contribution_groups);
                match &self.force_terms {
                    Some(terms) => solve_sparse_prepared(
                        structural::prepare_sparse_structural_with_force_terms(&system, terms)?,
                    ),
                    None => solve_sparse_prepared(structural::prepare_sparse_structural(&system)?),
                }
            }
        }
    }

    /// K2b: the pattern-taking sibling of `AssemblyEvidence::solve_force_scaled`
    /// (the force-scaled `solve_assembled`): `k` formed at this evidence's
    /// 2^b, `f` the unscaled ledger force, the result unscaled for
    /// publication. With `UNSCALED` it is `solve_assembled`, unchanged.
    pub fn solve_force_scaled(
        &self,
        k: &SparseStiffness,
        f: &AssembledForce,
        free: &[usize],
        prescribed: &[(usize, f64)],
        mode: LinearSolveMode,
    ) -> Result<ForceScaledSolution, ForceScaledError> {
        let owned;
        let force = if self.force_scale.is_unscaled() {
            f
        } else {
            owned = f
                .force_scaled(self.force_scale)
                .map_err(ForceScaledError::refused)?;
            &owned
        };
        let solved = self
            .check_pattern(k)
            .and_then(|()| self.geometry(prescribed))
            .and_then(|()| {
                let symmetry_basis = symmetry_basis(&self.edges);
                match mode {
                    LinearSolveMode::DenseScrutiny => {
                        let dense = k.to_dense();
                        let (roundoff, counts) = self.dense_symmetry_view();
                        let system = StructuralSystem::assembled(
                            &dense,
                            force,
                            free,
                            prescribed,
                            Some(&self.contributions),
                            Some(SymmetryEvidence {
                                absolute_roundoff: &roundoff,
                                operation_counts: &counts,
                                basis: &symmetry_basis,
                            }),
                        ).with_contribution_groups(&self.contribution_groups);
                        solve_prepared(structural::prepare_assembled_structural(&system)?, mode)
                    }
                    LinearSolveMode::SparseInteractive => {
                        let system = SparseStructuralSystem::assembled(
                            k,
                            force,
                            free,
                            prescribed,
                            Some(&self.contributions),
                            Some(self.sparse_symmetry(&symmetry_basis)),
                        ).with_contribution_groups(&self.contribution_groups);
                        solve_sparse_prepared(structural::prepare_assembled_sparse_structural(
                            &system,
                        )?)
                    }
                }
            });
        force_scaled_outcome(solved, self.force_scale, f)
    }

    /// K2b: the pattern-taking sibling of
    /// `AssemblyEvidence::solve_force_scaled_with_formation_check`, with the
    /// same selection rule and the same force-scaled formation source. With
    /// `UNSCALED` it is `solve_assembled_with_formation_check`, unchanged.
    #[allow(clippy::too_many_arguments)]
    pub fn solve_force_scaled_with_formation_check(
        &self,
        k: &SparseStiffness,
        f: &AssembledForce,
        free: &[usize],
        prescribed: &[(usize, f64)],
        mode: LinearSolveMode,
        curved_sources: &[CurvedBendMacroElement],
        selected: bool,
    ) -> Result<ForceScaledSolution, ForceScaledError> {
        if !selected {
            return self.solve_force_scaled(k, f, free, prescribed, mode);
        }
        let owned;
        let force = if self.force_scale.is_unscaled() {
            f
        } else {
            owned = f
                .force_scaled(self.force_scale)
                .map_err(ForceScaledError::refused)?;
            &owned
        };
        let solved = self
            .check_pattern(k)
            .and_then(|()| self.constrained_geometry(prescribed, curved_sources))
            .and_then(|()| {
                let symmetry_basis = symmetry_basis(&self.edges);
                let mut source = force_scaled_formation_source(
                    &self.formation,
                    curved_sources,
                    self.force_scale,
                );
                source.loads = force.load_primitives().into();
                match mode {
                    LinearSolveMode::DenseScrutiny => {
                        let dense = k.to_dense();
                        let (roundoff, counts) = self.dense_symmetry_view();
                        let system = StructuralSystem::assembled(
                            &dense,
                            force,
                            free,
                            prescribed,
                            Some(&self.contributions),
                            Some(SymmetryEvidence {
                                absolute_roundoff: &roundoff,
                                operation_counts: &counts,
                                basis: &symmetry_basis,
                            }),
                        ).with_contribution_groups(&self.contribution_groups)
                        .with_formation_source(&source);
                        solve_prepared(
                            structural::prepare_formation_checked_structural(&system)?,
                            mode,
                        )
                    }
                    LinearSolveMode::SparseInteractive => {
                        let system = SparseStructuralSystem::assembled(
                            k,
                            force,
                            free,
                            prescribed,
                            Some(&self.contributions),
                            Some(self.sparse_symmetry(&symmetry_basis)),
                        ).with_contribution_groups(&self.contribution_groups)
                        .with_formation_source(&source);
                        solve_sparse_prepared(
                            structural::prepare_formation_checked_sparse_structural(&system)?,
                        )
                    }
                }
            });
        force_scaled_outcome(solved, self.force_scale, f)
    }

    pub(crate) fn sparse_symmetry<'e>(&'e self, basis: &'e str) -> SparseSymmetryEvidence<'e> {
        SparseSymmetryEvidence {
            absolute_roundoff: &self.absolute_roundoff,
            operation_counts: &self.operation_counts,
            basis,
        }
    }
}

/// Deterministic storage counts of a `SparseAssemblyEvidence`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SparseEvidenceCounts {
    pub pattern_entries: usize,
    pub contributions: usize,
}

/// K1: where `EvidenceParts::new` records its formation allowances and
/// operation counts: n×n arrays (the dense `AssemblyEvidence`) or one slot per
/// pattern entry (`SparseAssemblyEvidence`). The arithmetic is the builder's,
/// in `new` and `element`, unchanged.
trait EvidenceStore {
    /// The (allowance, operation count) slots of entry (row, col).
    fn slot(&mut self, row: usize, col: usize) -> Result<(&mut f64, &mut usize), StructuralError>;
    /// The scatter (magnitude, count) slots of entry (row, col).
    fn scatter_slot(
        &mut self,
        row: usize,
        col: usize,
    ) -> Result<(&mut f64, &mut usize), StructuralError>;
    /// Calls `f(allowance, magnitude, scatter count)` for every entry, in
    /// row-major order, stopping at the first error.
    fn visit(
        &mut self,
        f: &mut dyn FnMut(&mut f64, f64, usize) -> Result<(), StructuralError>,
    ) -> Result<(), StructuralError>;
}

struct DenseEvidenceStore {
    absolute_roundoff: Vec<Vec<f64>>,
    operation_counts: Vec<Vec<usize>>,
    magnitudes: Vec<Vec<f64>>,
    scatter_counts: Vec<Vec<usize>>,
}

impl EvidenceStore for DenseEvidenceStore {
    fn slot(&mut self, row: usize, col: usize) -> Result<(&mut f64, &mut usize), StructuralError> {
        Ok((
            &mut self.absolute_roundoff[row][col],
            &mut self.operation_counts[row][col],
        ))
    }
    fn scatter_slot(
        &mut self,
        row: usize,
        col: usize,
    ) -> Result<(&mut f64, &mut usize), StructuralError> {
        Ok((
            &mut self.magnitudes[row][col],
            &mut self.scatter_counts[row][col],
        ))
    }
    fn visit(
        &mut self,
        f: &mut dyn FnMut(&mut f64, f64, usize) -> Result<(), StructuralError>,
    ) -> Result<(), StructuralError> {
        let n = self.absolute_roundoff.len();
        for i in 0..n {
            for j in 0..n {
                f(
                    &mut self.absolute_roundoff[i][j],
                    self.magnitudes[i][j],
                    self.scatter_counts[i][j],
                )?;
            }
        }
        Ok(())
    }
}

struct SparseEvidenceStore {
    pattern: SparsePattern,
    absolute_roundoff: Vec<f64>,
    operation_counts: Vec<usize>,
    magnitudes: Vec<f64>,
    scatter_counts: Vec<usize>,
}

impl SparseEvidenceStore {
    fn index(&self, row: usize, col: usize) -> Result<usize, StructuralError> {
        self.pattern
            .find(row, col)
            .ok_or(StructuralError::InvalidInput(
                "assembly entry outside the stiffness pattern",
            ))
    }
}

impl EvidenceStore for SparseEvidenceStore {
    fn slot(&mut self, row: usize, col: usize) -> Result<(&mut f64, &mut usize), StructuralError> {
        let index = self.index(row, col)?;
        Ok((
            &mut self.absolute_roundoff[index],
            &mut self.operation_counts[index],
        ))
    }
    fn scatter_slot(
        &mut self,
        row: usize,
        col: usize,
    ) -> Result<(&mut f64, &mut usize), StructuralError> {
        let index = self.index(row, col)?;
        Ok((&mut self.magnitudes[index], &mut self.scatter_counts[index]))
    }
    /// Pattern entries are row-major. An unstored entry of the dense store
    /// has allowance 0 and scatter count 0, which the pass leaves at 0.
    fn visit(
        &mut self,
        f: &mut dyn FnMut(&mut f64, f64, usize) -> Result<(), StructuralError>,
    ) -> Result<(), StructuralError> {
        for index in 0..self.absolute_roundoff.len() {
            f(
                &mut self.absolute_roundoff[index],
                self.magnitudes[index],
                self.scatter_counts[index],
            )?;
        }
        Ok(())
    }
}

/// What `AssemblyEvidence::new` builds, for either store (K1).
struct EvidenceParts<S> {
    contributions: Vec<StiffnessContribution>,
    groups: Vec<usize>,
    coordinates: Vec<Option<[f64; 3]>>,
    edges: Vec<(usize, usize, bool)>,
    spring_ground: Vec<usize>,
    formation: FormationPrimitives,
    store: S,
}

impl<S: EvidenceStore> EvidenceParts<S> {
    /// `frames`, `curved` and `springs` are already at 2^b;
    /// `connectors` are given unscaled and formed here at `force_scale`.
    #[allow(clippy::too_many_arguments)]
    fn new(
        node_count: usize,
        frames: &[FrameElement],
        connectors: &[ObjectiveConnector],
        curved: &[CurvedBendStiffnessElement],
        springs: &[(usize, f64)],
        node_blocks: &[(usize, [[f64; 3]; 3])],
        force_scale: ForceScale,
        store: S,
    ) -> Result<Self, StructuralError> {
        let range = |_: FrameKernelError| {
            StructuralError::Range("force-scaled formation outside the normal range")
        };
        let scaled_connectors = connectors
            .iter()
            .map(|c| c.force_scaled(force_scale).map_err(range))
            .collect::<Result<Vec<_>, _>>()?;
        let n = node_count * 6;
        let mut result = Self {
            contributions: Vec::new(),
            groups: Vec::new(),
            coordinates: vec![None; node_count],
            edges: Vec::new(),
            spring_ground: Vec::new(),
            formation: FormationPrimitives {
                node_count,
                frames: frames.to_vec(),
                connectors: scaled_connectors,
                curved: curved
                    .iter()
                    .map(|e| CurvedSlot {
                        element_id: e.element_id.clone(),
                        node_i: e.node_i,
                        node_j: e.node_j,
                        global_stiffness: e.global_stiffness,
                        explicit: e.symmetry_formation.is_none(),
                    })
                    .collect(),
                springs: springs.to_vec(),
                frame_members: Vec::new(),
            },
            store,
        };
        for element in frames {
            let local = element
                .local_stiffness()
                .map_err(|_| StructuralError::InvalidInput("frame local stiffness"))?;
            let t = element
                .orientation()
                .map_err(|_| StructuralError::InvalidInput("frame orientation"))?
                .transformation_matrix();
            let evidence = structural::transform_roundoff(&local, &t)?;
            result.node(element.node_i.index, element.node_i.coordinates)?;
            result.node(element.node_j.index, element.node_j.coordinates)?;
            result.element(
                element.node_i.index,
                element.node_j.index,
                &element
                    .global_stiffness()
                    .map_err(|_| StructuralError::InvalidInput("frame stiffness"))?,
                &evidence.absolute_roundoff,
                &evidence.operation_counts,
                true,
            )?;
        }
        for connector in connectors {
            let (i, j) = (connector.node_i(), connector.node_j());
            let formed = connector
                .force_scaled_global_stiffness(force_scale)
                .map_err(range)?;
            let (bounds, counts) = connector
                .formation_roundoff()
                .map_err(|_| StructuralError::Range("connector formation allowance"))?;
            let bounds = force_scaled_matrix("connector allowance*2^b", &bounds, force_scale)
                .map_err(range)?;
            result.node(i.index, i.coordinates)?;
            result.node(j.index, j.coordinates)?;
            // A connector is no objective frame: its edge is unqualified (S4).
            result.element(i.index, j.index, &formed, &bounds, &counts, false)?;
        }
        // T4-U5b (S3): each connector's tie rods, after every connector and
        // before the curved elements, in connector then rod order: the order
        // in which the kernel assembles them and K-D5's intended-stiffness
        // pass walks them. Each is its own element: Ke formed at b = 0 times
        // 2^b, as the assembly adds it, with its formation allowance
        // (`TieRod::formation_roundoff`) times 2^b. A rod is no objective
        // frame: its edge, beside its connector's, is unqualified.
        for rod in connectors.iter().flat_map(|c| c.tie_rods()) {
            let (i, j) = (rod.node_i(), rod.node_j());
            let formed = rod.force_scaled_global_stiffness(force_scale).map_err(range)?;
            let (bounds, counts) = rod
                .formation_roundoff()
                .map_err(|_| StructuralError::Range("tie rod formation allowance"))?;
            let bounds = force_scaled_matrix("tie rod allowance*2^b", &bounds, force_scale)
                .map_err(range)?;
            result.node(i.index, i.coordinates)?;
            result.node(j.index, j.coordinates)?;
            result.element(i.index, j.index, &formed, &bounds, &counts, false)?;
        }
        for element in curved {
            let zero = [[0.0; 12]; 12];
            let counts = [[0; 12]; 12];
            let (bounds, operations) = element
                .symmetry_formation
                .as_ref()
                .map(|e| (&e.0, &e.1))
                .unwrap_or((&zero, &counts));
            // Explicit slots have no silently inferred objective/nullspace contract.
            result.element(
                element.node_i,
                element.node_j,
                &element.global_stiffness,
                bounds,
                operations,
                false,
            )?;
        }
        for &(dof, value) in springs {
            if dof >= n || !value.is_finite() || value < 0.0 {
                return Err(StructuralError::InvalidInput("ground spring"));
            }
            result.contributions.push(StiffnessContribution {
                row: dof,
                col: dof,
                value,
            });
            // Each ground spring is its own element.
            result.groups.push(result.contributions.len());
            *result.store.slot(dof, dof)?.1 += 1;
            if value > 0.0 {
                result.spring_ground.push(dof);
            }
        }
        // R-7 (DEL-04-03 Work `skew-restraints.md` §6.1, §10.3): each skew spring
        // block after every spring, nine contributions row-major, one absorption
        // group each; its formation allowance is gamma(4)|value| (n rounded once,
        // then three roundings), upward.
        for &(node, block) in node_blocks {
            if node >= node_count {
                return Err(StructuralError::InvalidInput("skew spring node"));
            }
            for (i, row) in block.iter().enumerate() {
                for (j, &value) in row.iter().enumerate() {
                    if !value.is_finite() {
                        return Err(StructuralError::InvalidInput("skew spring block"));
                    }
                    let (dof_i, dof_j) = (node * 6 + i, node * 6 + j);
                    result.contributions.push(StiffnessContribution { row: dof_i, col: dof_j, value });
                    let (bound, count) = result.store.slot(dof_i, dof_j)?;
                    *bound += (structural::gamma(4) * value.abs()).next_up();
                    *count += 4 + 1;
                }
            }
            result.groups.push(result.contributions.len());
        }
        // Sequential scatter adds are independent of transformation formation.
        for c in &result.contributions {
            let (magnitude, count) = result.store.scatter_slot(c.row, c.col)?;
            *magnitude += c.value.abs();
            *count += 1;
        }
        result.store.visit(&mut |roundoff, magnitude, count| {
            *roundoff += structural::gamma(count) * magnitude;
            if !roundoff.is_finite() {
                return Err(StructuralError::Range("assembly allowance"));
            }
            Ok(())
        })?;
        Ok(result)
    }
    fn node(&mut self, index: usize, point: [f64; 3]) -> Result<(), StructuralError> {
        let slot = self
            .coordinates
            .get_mut(index)
            .ok_or(StructuralError::InvalidInput("node index"))?;
        if slot.is_some_and(|old| old != point) {
            return Err(StructuralError::InvalidInput(
                "inconsistent node coordinates",
            ));
        }
        *slot = Some(point);
        Ok(())
    }
    fn element(
        &mut self,
        a: usize,
        b: usize,
        k: &Matrix12,
        bounds: &Matrix12,
        counts: &[[usize; 12]; 12],
        objective: bool,
    ) -> Result<(), StructuralError> {
        if a >= self.coordinates.len() || b >= self.coordinates.len() {
            return Err(StructuralError::InvalidInput("element endpoint"));
        }
        self.edges.push((a, b, objective));
        let map = element_dof_map(a, b);
        for i in 0..12 {
            for j in 0..12 {
                self.contributions.push(StiffnessContribution {
                    row: map[i],
                    col: map[j],
                    value: k[i][j],
                });
                let (bound, count) = self.store.slot(map[i], map[j])?;
                *bound += bounds[i][j];
                *count += counts[i][j] + 1;
            }
        }
        // The element's 144 contributions are one absorption group.
        self.groups.push(self.contributions.len());
        Ok(())
    }
}

/// The connected-body evidence `geometry` screens (K1: shared by both
/// evidences).
struct BodyEvidence<'e> {
    coordinates: &'e [Option<[f64; 3]>],
    edges: &'e [(usize, usize, bool)],
    spring_ground: &'e [usize],
    /// R-6/R-7: the skew basis's direction rows (stops and positive skewed
    /// springs, §9); empty on every other path, which is today's screen.
    direction_rows: &'e [GroundRow],
    /// K5 (W4): `Some` only in the four selected branches.
    w4: Option<W4Context<'e>>,
}

impl BodyEvidence<'_> {
    fn geometry(&self, prescribed: &[(usize, f64)]) -> Result<(), StructuralError> {
        let n = self.coordinates.len();
        let mut seen = vec![false; n];
        for seed in 0..n {
            if seen[seed] {
                continue;
            }
            let mut body = vec![seed];
            seen[seed] = true;
            let mut index = 0;
            while index < body.len() {
                let node = body[index];
                index += 1;
                for &(a, b, _) in self.edges {
                    let other = if a == node {
                        Some(b)
                    } else if b == node {
                        Some(a)
                    } else {
                        None
                    };
                    if let Some(other) = other {
                        if !seen[other] {
                            seen[other] = true;
                            body.push(other);
                        }
                    }
                }
            }
            let qualified = self
                .edges
                .iter()
                .filter(|(a, _, _)| body.contains(a))
                .all(|(_, _, q)| *q);
            // K5 (W4, the four selected branches only): a mixed body whose
            // connectors are positive definite and whose curved elements match
            // their macro source is assessed by `assess_constrained_bodies`; any other mixed
            // body is left to the matrix gate, as today.
            if !qualified {
                if let Some(w4) = &self.w4 {
                    w4.screen(self, &body, prescribed)?;
                }
            }
            // An unqualified family is still checked by the matrix gate, but cannot
            // turn a geometric null vector into a physical mechanism assertion.
            if !qualified || body.iter().any(|&i| self.coordinates[i].is_none()) {
                continue;
            }
            let coordinates = body
                .iter()
                .map(|&i| self.coordinates[i].unwrap())
                .collect::<Vec<_>>();
            let ground = prescribed
                .iter()
                .map(|&(d, _)| d)
                .chain(self.spring_ground.iter().copied())
                .filter_map(|d| body.iter().position(|&i| i == d / 6).map(|i| 6 * i + d % 6))
                .collect::<Vec<_>>();
            let assessment = if self.direction_rows.is_empty() {
                assess_rigid_body(
                    &coordinates,
                    &ground,
                    ObjectiveFamily::WeldedUnreleasedElasticFrames,
                )?
            } else {
                // §9: the body's axis rows as today, then its direction rows.
                let rows: Vec<GroundRow> = ground
                    .iter()
                    .map(|&d| GroundRow::Axis(d))
                    .chain(self.direction_rows.iter().filter_map(|row| match *row {
                        GroundRow::Direction { node, d } => body
                            .iter()
                            .position(|&i| i == node)
                            .map(|local| GroundRow::Direction { node: local, d }),
                        GroundRow::Axis(_) => None,
                    }))
                    .collect();
                assess_rigid_body_rows(&coordinates, &rows, ObjectiveFamily::WeldedUnreleasedElasticFrames)?
            };
            match assessment.status {
                RigidBodyStatus::Restrained => {}
                RigidBodyStatus::MechanismWitnessed => {
                    let mut direction = vec![0.0; 6 * n];
                    for (&global, motion) in body.iter().zip(assessment.node_motion.unwrap()) {
                        direction[6 * global..6 * global + 6].copy_from_slice(&motion);
                    }
                    return Err(StructuralError::Mechanism { direction });
                }
                _ => {
                    return Err(StructuralError::NumericallyUnresolved {
                        reason: "rigid-restraint rank unresolved",
                        global_dof: None,
                    })
                }
            }
        }
        Ok(())
    }
}

// ------------------------------------------------------------------ K5 (W4)

/// K5 (D1 §4.9, W4): what the selected branches pass to `BodyEvidence`: the
/// formation primitives (edge order: frames, connectors, curved), the macro
/// elements the curved slots were formed from, and the evidence's 2^b.
struct W4Context<'e> {
    formation: &'e FormationPrimitives,
    curved_sources: &'e [CurvedBendMacroElement],
    force_scale: ForceScale,
}

/// K5: W4's record for one mixed body. The reason for an unqualified body is
/// carried here, never in `StructuralReport` (D5C-3).
#[derive(Debug, Clone, PartialEq)]
pub(crate) enum W4Body {
    Unqualified(W4Unqualified),
    /// `nodes`: the body's global nodes, ascending (local node k is nodes[k]).
    Assessed {
        nodes: Vec<usize>,
        assessment: ConstrainedAssessment,
    },
}

/// K5: why a mixed body is not assessed by W4 (the matrix gate still runs).
#[derive(Debug, Clone, PartialEq)]
pub(crate) enum W4Unqualified {
    /// T4-U3 (S11): a connector whose stiffness is not positive definite
    /// (exact decision); `element` indexes the connectors.
    ConnectorSemidefinite { element: usize },
    /// A curved slot built by `CurvedBendStiffnessElement::new` (no source).
    CurvedExplicit { element_id: String },
    /// A curved slot matched to no macro element (Q2(b)).
    CurvedUnmatched { element_id: String },
    /// A matched macro element whose node coordinates differ from those
    /// recorded for the same node (a frame, a connector or another curved slot).
    CurvedCoordinates { element_id: String, node: usize },
    /// `assess_constrained_bodies` refused the input. Unreachable from built
    /// evidence (I14's RETURN derives it); the body is left to the matrix gate.
    Geometry(StructuralError),
}

impl W4Context<'_> {
    /// W4's outcome for one mixed body, mapped as the frame screen maps its own
    /// (a witnessed mechanism with its direction over the global DOFs, or the
    /// unresolved rank); an unqualified body passes to the matrix gate.
    fn screen(
        &self,
        evidence: &BodyEvidence<'_>,
        body: &[usize],
        prescribed: &[(usize, f64)],
    ) -> Result<(), StructuralError> {
        let W4Body::Assessed { nodes, assessment } = self.body(evidence, body, prescribed) else {
            return Ok(());
        };
        match assessment.status {
            RigidBodyStatus::Restrained => Ok(()),
            RigidBodyStatus::MechanismWitnessed => {
                let mut direction = vec![0.0; 6 * evidence.coordinates.len()];
                let motion = assessment.node_motion.unwrap_or_default();
                for (&global, motion) in nodes.iter().zip(motion) {
                    direction[6 * global..6 * global + 6].copy_from_slice(&motion);
                }
                Err(StructuralError::Mechanism { direction })
            }
            _ => Err(StructuralError::NumericallyUnresolved {
                reason: "constrained-body rank unresolved",
                global_dof: None,
            }),
        }
    }

    /// The per-body record: every edge of the body qualified (frames link,
    /// positive definite connectors link (T4-U3, S11), curved slots link when
    /// matched to their macro source with consistent coordinates), then
    /// `assess_constrained_bodies` over the body's nodes in ascending order,
    /// with the prescribed and positive-spring grounds as today.
    pub(crate) fn body(
        &self,
        evidence: &BodyEvidence<'_>,
        body: &[usize],
        prescribed: &[(usize, f64)],
    ) -> W4Body {
        let mut nodes = body.to_vec();
        nodes.sort_unstable();
        let local = |global: usize| nodes.binary_search(&global).ok();
        let frames = self.formation.frames.len();
        let connectors = frames + self.formation.connectors.len();
        // T4-U5b (S3): the connectors' tie rods' edges follow the connectors.
        let rods = connectors
            + self
                .formation
                .connectors
                .iter()
                .map(|c| c.tie_rods().len())
                .sum::<usize>();
        let mut curved_points: Vec<Option<[f64; 3]>> = vec![None; nodes.len()];
        let mut links = Vec::new();
        // T4-U3 (W4): the tie reduction stays; no element produces a tie now
        // (the user element and its tie rule are deleted).
        let ties: Vec<[usize; 2]> = Vec::new();
        for (index, &(a, b, _)) in evidence.edges.iter().enumerate() {
            let (Some(la), Some(lb)) = (local(a), local(b)) else {
                continue;
            };
            if index < frames {
                links.push([la, lb]);
            } else if index < connectors {
                // T4-U3 (S11): a positive definite connector links its ends
                // (its only zero-energy motions are the rigid ones); a
                // semidefinite one may be a mechanism and goes to the matrix
                // gate.
                let element = index - frames;
                match self.formation.connectors[element].definiteness() {
                    ConnectorDefiniteness::PositiveDefinite => links.push([la, lb]),
                    _ => {
                        return W4Body::Unqualified(W4Unqualified::ConnectorSemidefinite {
                            element,
                        })
                    }
                }
            } else if index < rods {
                // T4-U5b: a tie rod lies between its connector's end nodes,
                // which a positive definite connector already links; a
                // semidefinite connector has already left the body to the
                // matrix gate. The rod adds no link.
                continue;
            } else {
                let slot = &self.formation.curved[index - rods];
                let element_id = slot.element_id.clone();
                if slot.explicit {
                    return W4Body::Unqualified(W4Unqualified::CurvedExplicit { element_id });
                }
                let Some(source) = w4_curved_source(slot, self.curved_sources, self.force_scale)
                else {
                    return W4Body::Unqualified(W4Unqualified::CurvedUnmatched { element_id });
                };
                for (l, global, point) in [
                    (la, a, source.node_i.coordinates),
                    (lb, b, source.node_j.coordinates),
                ] {
                    let recorded = evidence.coordinates[global].or(curved_points[l]);
                    if recorded.is_some_and(|old| old != point) {
                        return W4Body::Unqualified(W4Unqualified::CurvedCoordinates {
                            element_id,
                            node: global,
                        });
                    }
                    curved_points[l] = Some(point);
                }
                links.push([la, lb]);
            }
        }
        let mut points = Vec::with_capacity(nodes.len());
        for (l, &global) in nodes.iter().enumerate() {
            match evidence.coordinates[global].or(curved_points[l]) {
                Some(point) => points.push(point),
                None => {
                    return W4Body::Unqualified(W4Unqualified::Geometry(
                        StructuralError::InvalidInput("constrained geometry"),
                    ))
                }
            }
        }
        let sub_bodies = match objective_sub_bodies(nodes.len(), &links) {
            Ok(sub_bodies) => sub_bodies,
            Err(error) => return W4Body::Unqualified(W4Unqualified::Geometry(error)),
        };
        let grounds = prescribed
            .iter()
            .map(|&(d, _)| d)
            .chain(evidence.spring_ground.iter().copied())
            .filter_map(|d| local(d / 6).map(|l| ConstrainedGround::Dof(6 * l + d % 6)))
            .collect::<Vec<_>>();
        match assess_constrained_bodies(&points, &sub_bodies, &ties, &grounds) {
            Ok(assessment) => W4Body::Assessed { nodes, assessment },
            Err(error) => W4Body::Unqualified(W4Unqualified::Geometry(error)),
        }
    }
}

/// K5 (Q2(b)): the macro element a curved slot was formed from, by K-D5's
/// predicate (`formation_source`; `force_scaled_formation_source` at 2^b):
/// the node indices, and the bits of the macro element's global matrix
/// (times 2^b) equal to the slot's; the first match in `curved_sources`.
/// A matched element's moduli need not scale normally (W4 uses its nodes).
fn w4_curved_source<'m>(
    slot: &CurvedSlot,
    curved_sources: &'m [CurvedBendMacroElement],
    force_scale: ForceScale,
) -> Option<&'m CurvedBendMacroElement> {
    curved_sources.iter().find(|m| {
        m.node_i.index == slot.node_i
            && m.node_j.index == slot.node_j
            && m.global_stiffness()
                .ok()
                .and_then(|g| {
                    if force_scale.is_unscaled() {
                        Some(g)
                    } else {
                        force_scaled_matrix("curved entry*2^b", &g, force_scale).ok()
                    }
                })
                .is_some_and(|g| {
                    g.iter()
                        .flatten()
                        .zip(slot.global_stiffness.iter().flatten())
                        .all(|(a, b)| a.to_bits() == b.to_bits())
                })
    })
}

fn qualified_passive_family(edges: &[(usize, usize, bool)]) -> bool {
    !edges.is_empty() && edges.iter().all(|(_, _, qualified)| *qualified)
}

fn symmetry_basis(edges: &[(usize, usize, bool)]) -> String {
    let family_basis = if edges.iter().all(|(_, _, qualified)| *qualified) {
        "objective welded unreleased straight-frame family"
    } else {
        "mixed or explicit-matrix family: physical rigid-null witness unqualified for bodies containing curved elements or connectors; matrix positivity remains mandatory"
    };
    format!("represented local matrices; two-stage 12-term frame transforms plus directed scatter; curved H*K and (H*K)*H^T six-term stages when traced; inverse accuracy not claimed; {family_basis}")
}

/// The formation source for an assembly, with each curved slot matched to
/// its macro element (or named as not re-formable).
fn formation_source<'a>(
    primitives: &FormationPrimitives,
    curved_sources: &[CurvedBendMacroElement],
) -> FormationSource<'a> {
    let mut source = FormationSource {
        node_count: primitives.node_count,
        loads: Default::default(),
        frames: primitives.frames.clone(),
        frame_members: primitives.frame_members.clone(),
        connectors: primitives.connectors.clone(),
        curved: Vec::new(),
        springs: primitives.springs.clone(),
        unavailable: Vec::new(),
        restraint: None,
    };
    for slot in &primitives.curved {
        if slot.explicit {
            source
                .unavailable
                .push(format!("curved_bend_explicit_matrix:{}", slot.element_id));
            continue;
        }
        let matched = curved_sources.iter().find(|m| {
            m.node_i.index == slot.node_i
                && m.node_j.index == slot.node_j
                && m.global_stiffness().is_ok_and(|g| {
                    g.iter()
                        .flatten()
                        .zip(slot.global_stiffness.iter().flatten())
                        .all(|(a, b)| a.to_bits() == b.to_bits())
                })
        });
        match matched {
            Some(m) => source.curved.push(CurvedFormation {
                node_i: m.node_i.index,
                node_j: m.node_j.index,
                coordinates_i: m.node_i.coordinates,
                coordinates_j: m.node_j.coordinates,
                radius: m.radius,
                y_reference: m.y_reference,
                elastic_modulus: m.elastic_modulus,
                shear_modulus: m.shear_modulus,
                area: m.area,
                second_moment: m.second_moment,
                torsion_constant: m.torsion_constant,
                in_plane_flexibility_factor: m.in_plane_flexibility_factor,
                out_of_plane_flexibility_factor: m.out_of_plane_flexibility_factor,
            }),
            None => source
                .unavailable
                .push(format!("curved_bend_source_unmatched:{}", slot.element_id)),
        }
    }
    source
}

// ------------------------------------------------------------------ K2b

/// K2b: the existing entries refuse an evidence formed at 2^b ≠ 1 (fail
/// closed); only its force-scaled entries unscale for publication. Every
/// evidence built by `new` is unscaled, so this never refuses one.
fn unscaled_evidence(force_scale: ForceScale) -> Result<(), StructuralError> {
    if force_scale.is_unscaled() {
        Ok(())
    } else {
        Err(StructuralError::InvalidInput(
            "force-scaled assembly evidence: use its force-scaled entry",
        ))
    }
}

type ForceScaledPrimitives = (
    Vec<FrameElement>,
    Vec<CurvedBendStiffnessElement>,
    Vec<(usize, f64)>,
);

/// K2b: the evidence primitives times 2^b, exactly (E and G of each frame;
/// each curved slot's global matrix and formation allowances; each spring),
/// in their given order. Connectors are scaled where they are formed.
fn force_scaled_primitives(
    frames: &[FrameElement],
    curved: &[CurvedBendStiffnessElement],
    springs: &[(usize, f64)],
    force_scale: ForceScale,
) -> Result<ForceScaledPrimitives, StructuralError> {
    let range = |_: FrameKernelError| {
        StructuralError::Range("force-scaled formation outside the normal range")
    };
    let frames = frames
        .iter()
        .map(|element| element.force_scaled(force_scale).map_err(range))
        .collect::<Result<Vec<_>, _>>()?;
    let curved = curved
        .iter()
        .map(|slot| {
            let symmetry_formation = match &slot.symmetry_formation {
                Some((bounds, counts)) => Some((
                    force_scaled_matrix("curved allowance*2^b", bounds, force_scale)
                        .map_err(range)?,
                    *counts,
                )),
                None => None,
            };
            Ok(CurvedBendStiffnessElement {
                element_id: slot.element_id.clone(),
                node_i: slot.node_i,
                node_j: slot.node_j,
                global_stiffness: force_scaled_matrix(
                    "curved entry*2^b",
                    &slot.global_stiffness,
                    force_scale,
                )
                .map_err(range)?,
                symmetry_formation,
            })
        })
        .collect::<Result<Vec<_>, StructuralError>>()?;
    let springs = springs
        .iter()
        .map(|&(dof, stiffness)| {
            force_scaled_value("spring stiffness*2^b", stiffness, force_scale)
                .map(|scaled| (dof, scaled))
                .map_err(range)
        })
        .collect::<Result<Vec<_>, _>>()?;
    Ok((frames, curved, springs))
}

/// K2b: the formation source of an evidence formed at 2^b. Its frames,
/// connectors and springs are already the scaled primitives. Each curved slot (formed at
/// 2^b) is matched to the macro element whose global matrix, times 2^b, has
/// its bits, and is re-formed with E and G times 2^b (K-D5's Wide<2>
/// re-formation then scales exactly: its exponent is 64-bit). A slot with no
/// match, an explicit slot, or a matched element whose E or G cannot be
/// scaled normally is named as not re-formable (fail closed). With
/// `UNSCALED` it is `formation_source`.
fn force_scaled_formation_source<'a>(
    primitives: &FormationPrimitives,
    curved_sources: &[CurvedBendMacroElement],
    force_scale: ForceScale,
) -> FormationSource<'a> {
    if force_scale.is_unscaled() {
        return formation_source(primitives, curved_sources);
    }
    let mut source = FormationSource {
        node_count: primitives.node_count,
        loads: Default::default(),
        frames: primitives.frames.clone(),
        frame_members: primitives.frame_members.clone(),
        connectors: primitives.connectors.clone(),
        curved: Vec::new(),
        springs: primitives.springs.clone(),
        unavailable: Vec::new(),
        restraint: None,
    };
    for slot in &primitives.curved {
        if slot.explicit {
            source
                .unavailable
                .push(format!("curved_bend_explicit_matrix:{}", slot.element_id));
            continue;
        }
        let matched = curved_sources.iter().find(|m| {
            m.node_i.index == slot.node_i
                && m.node_j.index == slot.node_j
                && m.global_stiffness()
                    .ok()
                    .and_then(|g| force_scaled_matrix("curved entry*2^b", &g, force_scale).ok())
                    .is_some_and(|g| {
                        g.iter()
                            .flatten()
                            .zip(slot.global_stiffness.iter().flatten())
                            .all(|(a, b)| a.to_bits() == b.to_bits())
                    })
        });
        let Some(m) = matched else {
            source
                .unavailable
                .push(format!("curved_bend_source_unmatched:{}", slot.element_id));
            continue;
        };
        let moduli = force_scaled_value("E*2^b", m.elastic_modulus, force_scale).and_then(|e| {
            force_scaled_value("G*2^b", m.shear_modulus, force_scale).map(|g| (e, g))
        });
        match moduli {
            Ok((elastic_modulus, shear_modulus)) => source.curved.push(CurvedFormation {
                node_i: m.node_i.index,
                node_j: m.node_j.index,
                coordinates_i: m.node_i.coordinates,
                coordinates_j: m.node_j.coordinates,
                radius: m.radius,
                y_reference: m.y_reference,
                elastic_modulus,
                shear_modulus,
                area: m.area,
                second_moment: m.second_moment,
                torsion_constant: m.torsion_constant,
                in_plane_flexibility_factor: m.in_plane_flexibility_factor,
                out_of_plane_flexibility_factor: m.out_of_plane_flexibility_factor,
            }),
            Err(_) => source
                .unavailable
                .push(format!("curved_bend_source_unscalable:{}", slot.element_id)),
        }
    }
    source
}

/// K2b: a force-scaled solve's result unscaled for publication, or its error
/// with the payload unscaled.
fn force_scaled_outcome(
    solved: Result<StructuralSolution, StructuralError>,
    force_scale: ForceScale,
    f: &AssembledForce,
) -> Result<ForceScaledSolution, ForceScaledError> {
    match solved {
        Ok(solution) => Ok(structural::unscale_structural_solution(
            solution,
            force_scale,
            f,
        )),
        Err(error) => Err(ForceScaledError::Structural(
            structural::unscale_structural_error(error, force_scale),
        )),
    }
}

/// K2b: the evidence representation `solve_with_force_scaling` uses.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EvidenceRepresentation {
    /// `AssemblyEvidence` on the dense view of the kernel's assembly (the
    /// product's representation today).
    Dense,
    /// `SparseAssemblyEvidence` on the pattern (K1).
    Pattern,
}

/// K2b: one linear case as the facade forms it, for `solve_with_force_scaling`.
#[derive(Clone, Copy)]
pub struct ForceScalingCase<'a> {
    pub node_count: usize,
    pub frames: &'a [FrameElement],
    /// T4-U8 (Design §4 item 2): each frame's member identity, parallel to
    /// `frames` (`AssemblyEvidence::with_frame_members`); empty when the
    /// producer names none.
    pub frame_members: &'a [String],
    /// T4-U3: objective connectors, unscaled (after the frames).
    pub connectors: &'a [ObjectiveConnector],
    /// Realized curved bends formed at b = 0, added to the stiffness as
    /// blocks in this order (after frames and connectors, before
    /// springs).
    pub curved: &'a [CurvedBendStiffnessElement],
    /// The macro elements of the curved slots, for K-D5's re-formation.
    pub curved_sources: &'a [CurvedBendMacroElement],
    pub springs: &'a [(usize, f64)],
    /// The case's ledger force, unscaled.
    pub force: &'a AssembledForce,
    /// Every boundary DOF with its value (0.0 for a restrained DOF); every
    /// other DOF is free.
    pub prescribed: &'a [(usize, f64)],
    pub mode: LinearSolveMode,
    /// K-D5's selection (false for an invocation with a nonlinear support).
    pub selected: bool,
    pub representation: EvidenceRepresentation,
}

/// K2b: the result of `solve_with_force_scaling`.
#[derive(Debug, Clone, PartialEq)]
pub struct ForceScalingOutcome {
    /// Unscaled for publication; `solution.force_scale` is the b used (0 when
    /// the evaluation at b = 0 succeeded).
    pub solution: ForceScaledSolution,
    /// The stiffness the solve used, formed at that 2^b (for the published
    /// reactions, `SparseStiffness::force_scaled_reactions`).
    pub stiffness: SparseStiffness,
}

/// One evaluation of a case at one scale.
enum Evaluation {
    /// A range trigger (D1 §4.7 step 1): K2a's `NumericalRange` at formation,
    /// or `StructuralError::Range` from the evidence or the M03 solve.
    Range(RangeTrigger),
    /// Any other outcome, as today.
    Failed(ForceScaledError),
}

/// The census of a case (steps 2–3's inputs): every frame, connector,
/// curved slot, spring and load term.
fn force_scale_census(case: &ForceScalingCase<'_>) -> Result<ForceScaleCensus, FrameKernelError> {
    let mut census = ForceScaleCensus::new();
    for element in case.frames {
        census.frame(element)?;
    }
    for connector in case.connectors {
        census.connector(connector)?;
    }
    for slot in case.curved {
        census.matrix(&slot.global_stiffness);
    }
    for &(_, stiffness) in case.springs {
        census.spring(stiffness);
    }
    for term in case.force.terms() {
        census.load_term(term);
    }
    Ok(census)
}

/// One evaluation at 2^b: the kernel's assembly formed at 2^b, the evidence
/// formed at 2^b in the case's representation, and the force-scaled
/// formation-checked solve, unscaled for publication.
fn evaluate_force_scaled(
    case: &ForceScalingCase<'_>,
    force_scale: ForceScale,
) -> Result<ForceScalingOutcome, Evaluation> {
    let blocks: Vec<StiffnessBlock> = case
        .curved
        .iter()
        .map(|slot| StiffnessBlock {
            node_i: slot.node_i,
            node_j: slot.node_j,
            stiffness: slot.global_stiffness,
        })
        .collect();
    let stiffness = assemble_sparse_stiffness(
        case.node_count,
        case.frames,
        case.connectors,
        &blocks,
        case.springs,
        &SparseAssemblyOptions::new().with_force_scale(force_scale),
    )
    .map_err(|error| match error {
        FrameKernelError::NumericalRange { .. } => {
            Evaluation::Range(RangeTrigger::Formation(error))
        }
        error => Evaluation::Failed(ForceScaledError::Formation(error)),
    })?;
    let mut boundary = vec![false; stiffness.dimension()];
    for &(dof, _) in case.prescribed {
        if let Some(slot) = boundary.get_mut(dof) {
            *slot = true;
        }
    }
    let free: Vec<usize> = (0..boundary.len()).filter(|&dof| !boundary[dof]).collect();
    let solved = match case.representation {
        EvidenceRepresentation::Dense => AssemblyEvidence::new_force_scaled(
            case.node_count,
            case.frames,
            case.connectors,
            case.curved,
            case.springs,
            force_scale,
        )
        .map_err(ForceScaledError::Structural)
        .and_then(|evidence| {
            evidence.with_frame_members(case.frame_members).solve_force_scaled_with_formation_check(
                &stiffness.to_dense(),
                case.force,
                &free,
                case.prescribed,
                case.mode,
                case.curved_sources,
                case.selected,
            )
        }),
        EvidenceRepresentation::Pattern => {
            SparseAssemblyEvidence::new_force_scaled(
                stiffness.pattern(),
                case.node_count,
                case.frames,
                case.connectors,
                case.curved,
                case.springs,
                force_scale,
            )
            .map_err(ForceScaledError::Structural)
            .and_then(|evidence| {
                evidence.with_frame_members(case.frame_members).solve_force_scaled_with_formation_check(
                    &stiffness,
                    case.force,
                    &free,
                    case.prescribed,
                    case.mode,
                    case.curved_sources,
                    case.selected,
                )
            })
        }
    };
    match solved {
        Ok(solution) => Ok(ForceScalingOutcome {
            solution,
            stiffness,
        }),
        Err(ForceScaledError::Structural(StructuralError::Range(reason))) => Err(
            Evaluation::Range(RangeTrigger::Evaluation(StructuralError::Range(reason))),
        ),
        Err(ForceScaledError::Refused(ForceScalingRefusal {
            reason: ForceScaleReason::ScaledEvaluation,
            ..
        })) => Err(Evaluation::Range(RangeTrigger::Evaluation(
            StructuralError::Range("force-scaled load terms outside the normal range"),
        ))),
        Err(error) => Err(Evaluation::Failed(error)),
    }
}

/// K2b (T3 D1 revision 5a.2 §4.7, W2, with ROOT's K2b rulings): one linear
/// case through the normative b-rule.
/// 1. **Evaluate at b = 0**, as today: the kernel's assembly, the evidence
///    and the formation-checked solve. A result, or any error other than a
///    range trigger (K2a's `NumericalRange` at formation;
///    `StructuralError::Range` from the evidence or the solve), is returned
///    as it is: the solution is then the unscaled entry's, byte for byte.
/// 2. **The census** (`ForceScaleCensus`): a subnormal input is refused.
/// 3. **The window** and the even b (`ForceScaleCensus::force_scale`).
/// 4. **Evaluate once at that b.** A range trigger again is refused as
///    "range: scaled evaluation outside normal range". There is no third
///    attempt.
/// 5. **Unscaling for publication** (inside the force-scaled entries): the
///    report's records are unscaled, each residual-record field with its
///    explicit outcome (ROOT's K2b checkpoint-A ruling B). The published
///    reactions (`SparseStiffness::force_scaled_reactions`, on the returned
///    stiffness) and actions (`structural::unscale_for_publication`) refuse a
///    value that would underflow or overflow, as "range: publication outside
///    binary64", never flushed.
///
/// Every refusal carries the step-1 trigger, so K2a's names survive.
pub fn solve_with_force_scaling(
    case: &ForceScalingCase<'_>,
) -> Result<ForceScalingOutcome, ForceScaledError> {
    let trigger = match evaluate_force_scaled(case, ForceScale::UNSCALED) {
        Ok(outcome) => return Ok(outcome),
        Err(Evaluation::Range(trigger)) => trigger,
        Err(Evaluation::Failed(error)) => return Err(error),
    };
    let refuse = |reason: ForceScaleReason| {
        ForceScaledError::Refused(ForceScalingRefusal {
            reason,
            trigger: Some(trigger.clone()),
        })
    };
    let force_scale = force_scale_census(case)
        .map_err(ForceScaledError::Formation)?
        .force_scale()
        .map_err(refuse)?;
    match evaluate_force_scaled(case, force_scale) {
        Ok(outcome) => Ok(outcome),
        Err(Evaluation::Range(_)) => Err(refuse(ForceScaleReason::ScaledEvaluation)),
        Err(Evaluation::Failed(ForceScaledError::Refused(refusal))) => Err(refuse(refusal.reason)),
        Err(Evaluation::Failed(error)) => Err(error),
    }
}

/// Named, unchanged binary64 variant of `sparse_direct::structural::
/// solve_structural_sparse` for the nonlinear active-set loop (ROOT option (c)):
/// the same prepare, skyline LDL, witness and completion sequence, on the
/// binary64 kernel path.
pub fn solve_structural_sparse_binary64(
    system: &StructuralSystem<'_>,
) -> Result<StructuralSolution, StructuralError> {
    solve_prepared(
        structural::prepare_structural_binary64(system)?,
        LinearSolveMode::SparseInteractive,
    )
}

fn solve_prepared(
    prepared: structural::PreparedSystem<'_>,
    mode: LinearSolveMode,
) -> Result<StructuralSolution, StructuralError> {
    let factor = match mode {
        LinearSolveMode::DenseScrutiny => structural::factor_structural_cholesky(&prepared),
        LinearSolveMode::SparseInteractive => {
            open_pipe_stress_sparse_direct::structural::factor_structural_ldlt(&prepared)
        }
    };
    let factor = match factor {
        Ok(factor) => factor,
        Err(error) => return Err(structural::negative_pair_witness(&prepared)?.unwrap_or(error)),
    };
    structural::finish_structural(&factor)
}

/// Trace the curved source's *symmetry* formation as CB forms it (T4-I33,
/// global-frame assembly): the explicitly symmetrized represented tip inverse
/// K_t, then P = K_t·A and Q = Aᵀ·P (A = blockdiag(axes, axes), six-term dots),
/// the symmetrized K_g = (Q + Qᵀ)/2, then C = H·K_g and C·Hᵀ (six-term dots)
/// with H over the global chord d = x_j − x_i; the 12×12 is
/// [[C·Hᵀ, −C], [−Cᵀ, K_g]]. K_t is taken as the represented operand (bound
/// 0). This does not bound inverse accuracy or qualify the curved physical
/// nullspace.
pub fn curved_formation(
    element: &open_pipe_stress_curved_bend::CurvedBendMacroElement,
) -> Result<(Matrix12, [[usize; 12]; 12]), crate::NonlinearIntegrationError> {
    let invalid = |error: open_pipe_stress_curved_bend::CurvedBendError| {
        crate::NonlinearIntegrationError::InvalidInput {
            detail: format!("curved symmetry formation: {error}"),
        }
    };
    let global = element.global_stiffness().map_err(invalid)?;
    let axes = element.geometry().map_err(invalid)?.local_axes;
    let tip = element.tip_stiffness().map_err(invalid)?;
    let chord = element.chord();
    let mut rotation = [[0.0; 6]; 6];
    for block in [0, 3] {
        for row in 0..3 {
            for col in 0..3 {
                rotation[block + row][block + col] = axes[row][col];
            }
        }
    }
    let mut h = [[0.0; 6]; 6];
    for (i, row) in h.iter_mut().enumerate() {
        row[i] = 1.0;
    }
    h[3][1] = -chord[2];
    h[3][2] = chord[1];
    h[4][0] = chord[2];
    h[4][2] = -chord[0];
    h[5][0] = -chord[1];
    h[5][1] = chord[0];
    type Block = [[f64; 6]; 6];
    let zero: Block = [[0.0; 6]; 6];
    // One stage fl(Σ_k left(i,k)·right(k,j)) over six terms, with its bound
    // γ6·Σ|left||right| plus the operands' inherited bounds carried through.
    let g = structural::gamma(6);
    let reserve = 1.0 + 64.0 * f64::EPSILON;
    let stage = |left: &Block,
                 left_bound: &Block,
                 right: &Block,
                 right_bound: &Block|
     -> Result<(Block, Block), StructuralError> {
        let mut value = [[0.0; 6]; 6];
        let mut bound = [[0.0; 6]; 6];
        for i in 0..6 {
            for j in 0..6 {
                let mut magnitude = 0.0;
                let mut inherited = 0.0;
                for k in 0..6 {
                    let term = structural::checked_product(left[i][k], right[k][j])?;
                    value[i][j] = structural::checked_value(value[i][j] + term)?;
                    magnitude = structural::checked_value(magnitude + term.abs())?;
                    inherited = structural::checked_value(
                        inherited
                            + structural::checked_product(left_bound[i][k], right[k][j].abs())?
                            + structural::checked_product(left[i][k].abs(), right_bound[k][j])?
                            + structural::checked_product(left_bound[i][k], right_bound[k][j])?,
                    )?;
                }
                bound[i][j] = structural::checked_product(
                    structural::checked_value(
                        inherited + structural::checked_product(g, magnitude)?,
                    )?,
                    reserve,
                )?;
            }
        }
        Ok((value, bound))
    };
    let transpose =
        |m: &Block| -> Block { std::array::from_fn(|i| std::array::from_fn(|j| m[j][i])) };
    let (p, p_bound) = stage(&tip, &zero, &rotation, &zero)?;
    let (q, q_bound) = stage(&transpose(&rotation), &zero, &p, &p_bound)?;
    // K_g: the symmetrized pair fl(0.5·fl(q_rc + q_cr)) off the diagonal.
    let mut tip_global = q;
    let mut tip_global_bound = q_bound;
    for r in 0..6 {
        for c in (r + 1)..6 {
            let average = 0.5 * structural::checked_value(q[r][c] + q[c][r])?;
            let bound = structural::checked_product(
                structural::checked_value(
                    0.5 * structural::checked_value(q_bound[r][c] + q_bound[c][r])?
                        + structural::checked_product(structural::gamma(1), average.abs())?,
                )?,
                reserve,
            )?;
            tip_global[r][c] = average;
            tip_global[c][r] = average;
            tip_global_bound[r][c] = bound;
            tip_global_bound[c][r] = bound;
        }
    }
    let (coupled, coupled_bound) = stage(&h, &zero, &tip_global, &tip_global_bound)?;
    let (anchored, anchored_bound) = stage(&coupled, &coupled_bound, &transpose(&h), &zero)?;
    let mut bounds = [[0.0; 12]; 12];
    for r in 0..6 {
        for c in 0..6 {
            // The trace re-forms CB's products in CB's order.
            if anchored[r][c].to_bits() != global[r][c].to_bits()
                || (-coupled[r][c]).to_bits() != global[r][c + 6].to_bits()
                || tip_global[r][c].to_bits() != global[r + 6][c + 6].to_bits()
            {
                return Err(crate::NonlinearIntegrationError::InvalidInput {
                    detail: "curved symmetry formation: the trace does not re-form the element's stiffness".to_string(),
                });
            }
            bounds[r][c] = anchored_bound[r][c];
            bounds[r][c + 6] = coupled_bound[r][c];
            bounds[r + 6][c] = coupled_bound[c][r];
            bounds[r + 6][c + 6] = tip_global_bound[r][c];
        }
    }
    // Longest formation path per entry: two rotation dots (24) and the
    // symmetrizing add and halving (2) for K_g; one more six-term dot (12) for
    // the coupling blocks, two (24) for the anchor block.
    let counts = std::array::from_fn(|i| {
        std::array::from_fn(|j| match (i < 6, j < 6) {
            (true, true) => 50,
            (false, false) => 26,
            _ => 38,
        })
    });
    Ok((bounds, counts))
}

/// A first inactive-contact seed may lack rank before its bounded all-active
/// trial. This permits initialization only; the trial and final state still
/// pass the full gate. Assembly loss, skew, range and negative energy cannot
/// be rescued by changing contact state.
pub fn permits_contact_seed_trial(error: &StructuralError, qualified_passive_family: bool) -> bool {
    match error {
        StructuralError::Mechanism { .. } => true,
        StructuralError::NumericallyUnresolved { reason, .. } if qualified_passive_family => {
            matches!(
                *reason,
                "rigid-restraint rank unresolved"
                    | "zero original diagonal; no physical nullity inferred"
                    | "nonpositive or cancellation-unresolved structural pivot"
                    | "scaled condition estimate at working-precision boundary"
            )
        }
        _ => false,
    }
}

// Bounded strict-gap integration. All values/projections below refer to the
// declared represented contribution equations, not unrecorded primitive loads.
use open_pipe_stress_frame_kernel::structural::exact_boundary as exact;
#[derive(Debug, Clone, PartialEq)]
pub enum StrictGapEvidence {
    NotApplicable,
    Qualified(ExactGapReport),
    Unsupported { reason: String, work: ExactGapWork },
}
#[derive(Debug, Clone, PartialEq, Default)]
pub struct ExactGapWork {
    pub preparation_and_solve_charged: Option<usize>,
    pub charged: usize,
    /// D6: the kernel's checked total of refused reservations (no saturation).
    pub rejected: open_pipe_stress_frame_kernel::structural::retained_api::WorkTotal,
    pub reserved_for_unobserved_failure: usize,
    pub attempts: Vec<(String, exact::WorkReport, Option<String>)>,
}
#[derive(Debug, Clone, PartialEq)]
pub struct GapDecision {
    pub support_id: String,
    pub global_dof: usize,
    pub sense: i8,
    pub gap: f64,
    pub prior: open_pipe_stress_nonlinear_supports::ActiveSetState,
    pub gap_sign: exact::Sign,
    pub reaction_sign: exact::Sign,
    pub state: open_pipe_stress_nonlinear_supports::ActiveSetState,
}
#[derive(Debug, Clone, PartialEq)]
pub struct GapProjection {
    pub quantity: exact::Quantity,
    pub global_dof: usize,
    pub value: f64,
    pub interval: [f64; 2],
    pub absolute_error_bound: f64,
    pub relative_error_bound: f64,
    pub criterion: f64,
    pub basis: exact::ProjectionBasis,
}
#[derive(Debug, Clone, PartialEq)]
pub struct ExactGapReport {
    retained: exact::RetainedResponse,
    admitted_limits: exact::Limits,
    ordinary_state: crate::open_pipe_stress_nonlinear_integration::LinearizedSolve,
    selected_state: SelectedProjectionState,
    decision_sources: Vec<GapDecision>,
    work_snapshot: ExactGapWork,
    pub source_identity: String,
    pub source_level: &'static str,
    pub free_dofs: Vec<usize>,
    pub prescribed: Vec<(usize, f64)>,
    pub decisions: Vec<GapDecision>,
    pub projections: Vec<GapProjection>,
    pub ordinary_displacements: Vec<f64>,
    pub corrected_coordinate_count: usize,
    pub work: ExactGapWork,
}
/// The selected projected state and its actual floating equilibrium report are
/// distinct from ordinary precondition state/report and exact retained ratios.
#[derive(Debug, Clone, PartialEq)]
struct SelectedProjectionState {
    displacements: Vec<f64>,
    reactions: Vec<f64>,
    equilibrium: crate::product_equilibrium::ProductEquilibriumReport,
}
impl ExactGapReport {
    pub fn retained(&self) -> &exact::RetainedResponse {
        &self.retained
    }
    pub fn ordinary_reactions(&self) -> &[f64] {
        &self.ordinary_state.reactions
    }
    pub fn ordinary_structural_report(&self) -> &structural::StructuralReport {
        &self.ordinary_state.structural_report
    }
    pub fn ordinary_equilibrium_report(
        &self,
    ) -> &crate::product_equilibrium::ProductEquilibriumReport {
        &self.ordinary_state.product_equilibrium
    }
    pub fn selected_displacements(&self) -> &[f64] {
        &self.selected_state.displacements
    }
    pub fn selected_reactions(&self) -> &[f64] {
        &self.selected_state.reactions
    }
    pub fn selected_equilibrium_report(
        &self,
    ) -> &crate::product_equilibrium::ProductEquilibriumReport {
        &self.selected_state.equilibrium
    }
    fn summaries_match(&self) -> bool {
        let bits = |a: &[f64], b: &[f64]| {
            a.len() == b.len() && a.iter().zip(b).all(|(x, y)| x.to_bits() == y.to_bits())
        };
        let source = self.retained.source_system();
        if self.admitted_limits != self.retained.limits()
            || self.work != self.work_snapshot
            || self.source_identity != self.retained.source_identity()
            || self.source_level != GAP_SOURCE_LEVEL
            || self.free_dofs != source.free_dofs
            || self.prescribed.len() != source.prescribed.len()
            || !self
                .prescribed
                .iter()
                .zip(source.prescribed)
                .all(|((i, a), (j, b))| i == j && a.to_bits() == b.to_bits())
            || !bits(
                &self.ordinary_displacements,
                &self.ordinary_state.displacements,
            )
            || self.decisions != self.decision_sources
            || self.decisions.len() != self.retained.contacts().len()
            || self.projections.len() != self.retained.projections().len()
        {
            return false;
        }
        for (d, c) in self.decisions.iter().zip(self.retained.contacts()) {
            if d.global_dof != c.dof()
                || d.sense != c.sense()
                || d.gap.to_bits() != c.gap().to_bits()
                || d.gap_sign != c.penetration_sign()
                || d.reaction_sign != c.reaction_sign()
            {
                return false;
            }
            use open_pipe_stress_nonlinear_supports::ActiveSetState;
            let active = if d.prior == ActiveSetState::Active {
                c.reaction_sign() != exact::Sign::Positive
            } else if d.prior == ActiveSetState::Inactive {
                c.penetration_sign() != exact::Sign::Negative
            } else {
                return false;
            };
            if (d.state == ActiveSetState::Active) != active
                || !matches!(d.state, ActiveSetState::Active | ActiveSetState::Inactive)
            {
                return false;
            }
        }
        for (p, r) in self.projections.iter().zip(self.retained.projections()) {
            if p.quantity != r.quantity()
                || p.global_dof != r.dof()
                || p.value.to_bits() != r.value().to_bits()
                || !bits(&p.interval, &r.interval())
                || p.absolute_error_bound.to_bits() != r.absolute_error_bound().to_bits()
                || p.relative_error_bound.to_bits() != r.relative_error_bound().to_bits()
                || p.criterion.to_bits() != r.relative_limit().to_bits()
                || p.criterion != GAP_PROJECTION_RELATIVE_LIMIT
                || p.basis != r.basis()
            {
                return false;
            }
            let values = match p.quantity {
                exact::Quantity::Displacement => &self.selected_state.displacements,
                exact::Quantity::Reaction => &self.selected_state.reactions,
            };
            if values.get(p.global_dof).map(|v| v.to_bits()) != Some(p.value.to_bits()) {
                return false;
            }
        }
        self.corrected_coordinate_count
            == self
                .ordinary_state
                .displacements
                .iter()
                .zip(&self.selected_state.displacements)
                .filter(|(a, b)| a.to_bits() != b.to_bits())
                .count()
    }
    /// Reserve the complete metadata comparison before inspecting string bytes.
    /// Both public and private sides count, so mutated larger summaries are also
    /// bounded. First accept/debit the O(1) container-length sizing prefix;
    /// then visit admitted entries to reserve dynamic comparison bytes. A late
    /// byte/overflow rejection retains the prefix charge and rejects only the
    /// unexecuted byte reservation (usize::MAX marks its saturated size).
    fn summary_comparison_charge(&self, limit: usize) -> Result<usize, exact::WorkReport> {
        fn add(total: &mut usize, count: usize, width: usize, limit: usize) -> Result<(), usize> {
            let amount = count.checked_mul(width).ok_or(usize::MAX)?;
            *total = total.checked_add(amount).ok_or(usize::MAX)?;
            if *total > limit {
                return Err(*total);
            }
            Ok(())
        }
        let source = self.retained.source_system();
        let mut total = 256;
        if total > limit {
            return Err(exact::WorkReport::new(0, total, limit));
        }
        // Fixed scalar fields, length checks, repeated numeric summary loops,
        // and construction of the expected-contact triples are covered here.
        for count in [
            self.free_dofs.len(),
            source.free_dofs.len(),
            self.prescribed.len(),
            source.prescribed.len(),
            self.ordinary_displacements.len(),
            self.ordinary_state.displacements.len(),
            self.selected_state.displacements.len(),
            self.selected_state.reactions.len(),
            self.decisions.len(),
            self.decision_sources.len(),
            self.retained.contacts().len(),
            self.projections.len(),
            self.retained.projections().len(),
            self.work.attempts.len(),
            self.work_snapshot.attempts.len(),
        ] {
            add(&mut total, count, 64, limit).map_err(|rejected| exact::WorkReport::new(0, rejected, limit))?;
        }
        // The complete sizing traversal is now conservatively charged, even if
        // it stops early. Dynamic comparison bytes have not yet been accepted.
        let prefix = total;
        let remaining = limit - prefix;
        let late_rejection = |rejected| exact::WorkReport::new(prefix, rejected, limit);
        let mut dynamic = 0;
        for bytes in [
            self.source_identity.len(),
            self.retained.source_identity().len(),
            self.source_level.len(),
            GAP_SOURCE_LEVEL.len(),
        ] {
            add(&mut dynamic, bytes, 1, remaining).map_err(late_rejection)?;
        }
        for work in [&self.work, &self.work_snapshot] {
            for (label, _, error) in &work.attempts {
                add(&mut dynamic, label.len(), 1, remaining).map_err(late_rejection)?;
                add(
                    &mut dynamic,
                    error.as_ref().map_or(0, String::len),
                    1,
                    remaining,
                )
                .map_err(late_rejection)?;
            }
        }
        for decisions in [&self.decisions, &self.decision_sources] {
            for decision in decisions {
                add(&mut dynamic, decision.support_id.len(), 1, remaining)
                    .map_err(late_rejection)?;
            }
        }
        // Bounds above establish prefix + dynamic <= limit without overflow.
        Ok(prefix + dynamic)
    }
    /// Private-owned retained evidence survives dropping Context. This verifies
    /// summaries and exact replay against independently supplied source; it does
    /// not emit a public method receipt or establish a passing case policy.
    pub fn replay_retained_against(
        &self,
        expected: &StructuralSystem<'_>,
        identity: &str,
        force_basis: exact::ForceBasis<'_>,
        work_limit: usize,
    ) -> exact::Attempt<exact::ReplayCheck> {
        let limit = work_limit.min(self.retained.limits().operations);
        let charge = match self.summary_comparison_charge(limit) {
            Ok(charge) => charge,
            Err(work) => {
                return exact::Attempt {
                    result: Err(exact::Error::Budget),
                    work,
                }
            }
        };
        if !self.summaries_match() {
            return exact::Attempt {
                result: Err(exact::Error::Invalid("retained adapter summary mismatch")),
                work: exact::WorkReport::new(charge, 0, limit),
            };
        }
        let contacts = self
            .decision_sources
            .iter()
            .map(|d| (d.global_dof, d.sense, d.gap))
            .collect::<Vec<_>>();
        let mut attempt = self.retained.replay_against(
            expected,
            identity,
            force_basis,
            &contacts,
            GAP_PROJECTION_RELATIVE_LIMIT,
            self.admitted_limits,
            limit - charge,
        );

        attempt.work.charged = attempt.work.charged.saturating_add(charge);
        attempt.work.limit = limit;
        attempt
    }
}
const GAP_SOURCE_LEVEL:&str="represented frame/spring contributions; declared aggregate nodal load entries; exact original Kfc and prescribed values";
const GAP_PROJECTION_RELATIVE_LIMIT: f64 = 1e-9;
pub(crate) const GAP_RUN_WORK_LIMIT: usize = 8_000_000;
fn gap_attempt<T>(
    attempt: exact::Attempt<T>,
    work: &mut ExactGapWork,
    label: String,
) -> Result<T, exact::Error> {
    work.charged = work.charged.saturating_add(attempt.work.charged);
    work.rejected = work.rejected + attempt.work.rejected;
    work.attempts.push((
        label,
        attempt.work,
        attempt.result.as_ref().err().map(|e| format!("{e:?}")),
    ));
    attempt.result
}
// Conservative copy reservations in bytes-as-work-units, including nested
// dynamic rows/strings. This is not a hardware operation or wall-time count.
fn state_retention_charge(
    ordinary: &crate::open_pipe_stress_nonlinear_integration::LinearizedSolve,
    projected: &crate::product_equilibrium::ProductEquilibriumReport,
    decisions: &[GapDecision],
    work: &ExactGapWork,
) -> usize {
    let mut n = std::mem::size_of_val(ordinary)
        .saturating_add(ordinary.displacements.len().saturating_mul(32))
        .saturating_add(ordinary.reactions.len().saturating_mul(24));
    let r = &ordinary.structural_report;
    for bytes in [
        std::mem::size_of_val(r.scale_exponents.as_slice()),
        std::mem::size_of_val(r.pivots.as_slice()),
        std::mem::size_of_val(r.residual_rows.as_slice()),
        std::mem::size_of_val(r.intended_residual_rows.as_slice()),
        std::mem::size_of_val(r.contribution_rounding.as_slice()),
    ] {
        n = n.saturating_add(bytes);
    }
    for c in &r.contribution_rounding {
        n = n.saturating_add(
            c.accumulated_expansion
                .len()
                .saturating_add(c.difference_expansion.len())
                .saturating_mul(8),
        );
    }
    n = n.saturating_add(r.symmetry_basis.as_ref().map_or(0, String::len));
    for e in [&ordinary.product_equilibrium, projected] {
        n = n
            .saturating_add(std::mem::size_of_val(e.rows.as_slice()))
            .saturating_add(std::mem::size_of_val(e.work_rows.as_slice()));
    }
    let sparse = &ordinary.sparse_evidence;
    for text in [
        &sparse.policy_ref,
        &sparse.solution_basis,
        &sparse.assembly_basis,
    ] {
        n = n.saturating_add(text.len());
    }
    n = n.saturating_add(sparse.failure_message.as_ref().map_or(0, String::len));
    for d in decisions {
        n = n
            .saturating_add(std::mem::size_of_val(d))
            .saturating_add(d.support_id.len());
    }
    for (label, _, error) in &work.attempts {
        n = n
            .saturating_add(label.len())
            .saturating_add(error.as_ref().map_or(0, String::len))
            .saturating_add(64);
    }
    n.saturating_mul(2).saturating_add(256)
}
/// No extra contact-state solve occurs here. Exact ratios correct/project the
/// response of this iteration's ORIGINAL partition, then ordinary counting runs.
/// RT-A3 P: what the strict-gap proof reads of the loop's assembled system.
/// The dense loop lends its K and `AssemblyEvidence`. The pattern loop lends
/// the dense view of its K and allowances when the system has at most
/// `EXACT_GAP_MAX_DOFS` DOFs, and empty views otherwise: the exact context refuses
/// such a system (`Budget`) before it reads K, so the evidence is the dense
/// loop's either way (`p_gap_scrutiny_on_the_pattern_equals_the_dense_loop`).
pub(crate) struct GapSource<'a> {
    pub(crate) qualified_passive_family: bool,
    pub(crate) stiffness: &'a [Vec<f64>],
    pub(crate) contributions: &'a [StiffnessContribution],
    pub(crate) contribution_groups: &'a [usize],
    pub(crate) absolute_roundoff: &'a [Vec<f64>],
    pub(crate) operation_counts: &'a [Vec<usize>],
}

impl<'a> GapSource<'a> {
    pub(crate) fn dense(assembly: &'a AssemblyEvidence, stiffness: &'a [Vec<f64>]) -> Self {
        Self {
            qualified_passive_family: assembly.qualified_passive_family(),
            stiffness,
            contributions: &assembly.contributions,
            contribution_groups: &assembly.contribution_groups,
            absolute_roundoff: &assembly.absolute_roundoff,
            operation_counts: &assembly.operation_counts,
        }
    }
}

#[cfg(test)]
thread_local! {
    /// Tests only (RT-A3 P step 3): (factorizations, completions on a kept
    /// factor) made by `solve_binary64_shared` on this thread.
    pub(crate) static SHARED_FACTOR_COUNTS: std::cell::Cell<(usize, usize)> =
        const { std::cell::Cell::new((0, 0)) };
}

/// The exact boundary context's dimension limit (`exact_boundary`'s
/// `Context::new` refuses n > 256 with `Budget` before reading K).
pub(crate) const EXACT_GAP_MAX_DOFS: usize = 256;

/// RT-A3 P: the dense views the pattern loop lends the strict-gap proof (see
/// `GapSource`): K and the allowances when the dimension is at most the exact
/// context's limit, empty otherwise.
pub(crate) struct GapViews {
    stiffness: Vec<Vec<f64>>,
    absolute_roundoff: Vec<Vec<f64>>,
    operation_counts: Vec<Vec<usize>>,
}

impl GapViews {
    pub(crate) fn new(assembly: &SparseAssemblyEvidence, stiffness: &SparseStiffness) -> Self {
        if stiffness.dimension() <= EXACT_GAP_MAX_DOFS {
            let (absolute_roundoff, operation_counts) = assembly.dense_symmetry_view();
            Self {
                stiffness: stiffness.to_dense(),
                absolute_roundoff,
                operation_counts,
            }
        } else {
            Self {
                stiffness: Vec::new(),
                absolute_roundoff: Vec::new(),
                operation_counts: Vec::new(),
            }
        }
    }
    pub(crate) fn source<'a>(&'a self, assembly: &'a SparseAssemblyEvidence) -> GapSource<'a> {
        GapSource {
            qualified_passive_family: assembly.qualified_passive_family(),
            stiffness: &self.stiffness,
            contributions: &assembly.contributions,
            contribution_groups: &assembly.contribution_groups,
            absolute_roundoff: &self.absolute_roundoff,
            operation_counts: &self.operation_counts,
        }
    }
}

pub(crate) fn scrutinize_gaps(
    input: &crate::NonlinearFrameSolveInput,
    assembly: &GapSource<'_>,
    boundary: &super::BoundaryState,
    prior: &[open_pipe_stress_nonlinear_supports::SupportStateRecord],
    iteration: usize,
    mode: crate::LinearSolveMode,
    solve: &mut super::SlidingIterationSolve,
    remaining_run_work: &mut usize,
) -> StrictGapEvidence {
    use open_pipe_stress_nonlinear_supports::{
        ActiveSetState, GapDirection, NonlinearSupportBehavior,
    };
    let has_gap = input
        .nonlinear_supports
        .iter()
        .any(|s| matches!(s.behavior, NonlinearSupportBehavior::Gap { .. }));
    if !has_gap {
        return StrictGapEvidence::NotApplicable;
    }
    let mut work = ExactGapWork::default();
    let unsupported =
        |reason: String, work: ExactGapWork| StrictGapEvidence::Unsupported { reason, work };
    // Why: The comparison puts its exact response into the solve, so switched off it must not start.
    if off(Step::ConfirmedState) {
        return unsupported("the exact comparison is switched off".into(), work);
    }
    if !input
        .nonlinear_supports
        .iter()
        .all(|s| matches!(s.behavior, NonlinearSupportBehavior::Gap { .. }))
        || !input.connectors.is_empty()
        || !input.curved_bend_elements.is_empty()
        || !assembly.qualified_passive_family
        || !input.friction_normal_reactions.is_empty()
        || !input.derived_friction_normal_reactions.is_empty()
        || !solve.applied_forces.is_empty()
    {
        return unsupported("strict-gap proof supports only gap-only objective straight-frame bodies with declared nodal loads and linear springs; mixed/curved/connector/affine source capability remains unqualified".into(),work);
    }
    let mut gap_dofs = std::collections::HashSet::new();
    if input
        .nonlinear_supports
        .iter()
        .any(|support| !gap_dofs.insert(crate::node_dof_index(support.node_index, support.dof)))
    {
        return unsupported(
            "duplicate gap DOFs cannot acquire exact-law qualification".into(),
            work,
        );
    }
    let per_call = exact::Limits::default().operations.min(*remaining_run_work);
    if per_call == 0 {
        return unsupported("strict-gap undertaking work budget exhausted".into(), work);
    }
    let outcome = (|| -> Result<ExactGapReport, exact::Error> {
        let prescribed = boundary
            .dofs
            .iter()
            .copied()
            .zip(boundary.displacements.iter().copied())
            .collect::<Vec<_>>();
        let free = (0..input.force.len())
            .filter(|d| !boundary.dofs.contains(d))
            .collect::<Vec<_>>();
        let mut force = input.force.clone();
        super::add_applied_forces(&mut force, &solve.applied_forces);
        let mut terms = input
            .force
            .iter()
            .enumerate()
            .map(|(dof, &value)| exact::ForceContribution {
                source: format!("declared input.force[{dof}]"),
                dof,
                value,
            })
            .collect::<Vec<_>>();
        for applied in &solve.applied_forces {
            terms.push(exact::ForceContribution {
                source: format!("selected affine {}", applied.support_id),
                dof: applied.global_dof,
                value: applied.force,
            });
        }
        let system = StructuralSystem {
            stiffness: assembly.stiffness,
            force: &force,
            free_dofs: &free,
            prescribed: &prescribed,
            contributions: Some(assembly.contributions),
            contribution_groups: Some(assembly.contribution_groups),
            symmetry: Some(SymmetryEvidence {
                absolute_roundoff: assembly.absolute_roundoff,
                operation_counts: assembly.operation_counts,
                basis: "original represented assembly, no symmetry projection in exact proof",
            }),
        };
        let identity=format!("nonlinear original partition iteration={iteration}; mode={}; declared-force-plus-selected-affine-source",mode.as_str());
        let context = exact::Context::new(
            &system,
            &identity,
            exact::ForceBasis::IdentifiedContributions(&terms),
            exact::Limits {
                operations: per_call,
                ..exact::Limits::default()
            },
        )?;
        if !context.matches(
            &system,
            &identity,
            exact::ForceBasis::IdentifiedContributions(&terms),
        ) {
            return Err(exact::Error::Invalid("exact source binding"));
        }
        let response = context.solve()?;
        work.preparation_and_solve_charged = Some(response.operations());
        work.charged = response.operations();
        let mut decisions = Vec::new();
        let mut contact_proofs = Vec::new();
        for support in &input.nonlinear_supports {
            let state = prior
                .iter()
                .find(|s| s.support_id == support.support_id)
                .ok_or(exact::Error::Invalid("missing prior gap state"))?
                .state;
            if !matches!(state, ActiveSetState::Active | ActiveSetState::Inactive) {
                return Err(exact::Error::Invalid("unsupported gap state"));
            }
            let sense = match support.behavior {
                NonlinearSupportBehavior::Gap {
                    closes_when: GapDirection::PositiveDisplacement,
                } => 1,
                NonlinearSupportBehavior::Gap {
                    closes_when: GapDirection::NegativeDisplacement,
                } => -1,
                _ => return Err(exact::Error::Invalid("gap source family")),
            };
            let clearance = support.gap.ok_or(exact::Error::Invalid("missing gap"))?;
            // W-16 stage 2 (R-b): a moved ground passes the effective clearance
            // sigma*p_s = c + sigma*g_s, exact in binary64 (validated), so the
            // proof forms sigma*(u - g_s) - c exactly; it may be negative.
            let gap = match crate::ground_offset(&input.ground_motion, &support.support_id) {
                Some(ground) => crate::exact_gap_closing_position(clearance, f64::from(sense), ground)
                    .ok_or(exact::Error::Invalid("inexact gap closing position"))?,
                None => clearance,
            };
            let dof = crate::node_dof_index(support.node_index, support.dof);
            let proof = gap_attempt(
                response.gap_proof_with_work(
                    dof,
                    sense,
                    gap,
                    per_call.saturating_sub(work.charged),
                ),
                &mut work,
                format!("gap operands {}", support.support_id),
            )?;
            let sign = proof.contact().penetration_sign();
            let reaction = proof.contact().reaction_sign();
            contact_proofs.push(proof);
            let active = if state == ActiveSetState::Active {
                reaction != exact::Sign::Positive
            } else {
                sign != exact::Sign::Negative
            };
            decisions.push(GapDecision {
                support_id: support.support_id.clone(),
                global_dof: dof,
                sense,
                gap,
                prior: state,
                gap_sign: sign,
                reaction_sign: reaction,
                state: if active {
                    ActiveSetState::Active
                } else {
                    ActiveSetState::Inactive
                },
            });
        }
        let mut u = Vec::with_capacity(input.force.len());
        let mut reactions = Vec::with_capacity(input.force.len());
        let mut projections = Vec::new();
        let mut projection_proofs = Vec::new();
        for dof in 0..input.force.len() {
            for quantity in [exact::Quantity::Displacement, exact::Quantity::Reaction] {
                let remaining = per_call.saturating_sub(work.charged);
                let attempt = match quantity {
                    exact::Quantity::Displacement => {
                        response.project_displacement(dof, GAP_PROJECTION_RELATIVE_LIMIT, remaining)
                    }
                    exact::Quantity::Reaction => {
                        response.project_reaction(dof, GAP_PROJECTION_RELATIVE_LIMIT, remaining)
                    }
                };
                let p = gap_attempt(
                    attempt,
                    &mut work,
                    format!("projection {quantity:?} dof={dof}"),
                )?;
                if !p.is_for(&response, quantity, dof)
                    || p.relative_limit() != GAP_PROJECTION_RELATIVE_LIMIT
                    || p.relative_error_bound() > GAP_PROJECTION_RELATIVE_LIMIT
                {
                    return Err(exact::Error::ProjectionUnresolved(
                        "projection identity/criterion",
                    ));
                }
                match quantity {
                    exact::Quantity::Displacement => u.push(p.value()),
                    exact::Quantity::Reaction => reactions.push(p.value()),
                };
                projections.push(GapProjection {
                    quantity,
                    global_dof: dof,
                    value: p.value(),
                    interval: p.interval(),
                    absolute_error_bound: p.absolute_error_bound(),
                    relative_error_bound: p.relative_error_bound(),
                    criterion: p.relative_limit(),
                    basis: p.basis(),
                });
                projection_proofs.push(p);
            }
        }
        let retained = gap_attempt(
            response.retain_with_work(
                &contact_proofs,
                &projection_proofs,
                per_call.saturating_sub(work.charged),
            ),
            &mut work,
            "retain source/minors/ratios/contact/projection".into(),
        )?;
        let equilibrium = crate::product_equilibrium::evaluate(&system, &u)?;
        if !equilibrium.passed {
            return Err(exact::Error::ProjectionUnresolved(
                "projected exact response fails original represented equilibrium gate",
            ));
        }
        let state_charge =
            state_retention_charge(&solve.linearized, &equilibrium, &decisions, &work);
        let remaining = per_call.saturating_sub(work.charged);
        gap_attempt(
            exact::Attempt {
                result: if state_charge <= remaining {
                    Ok(())
                } else {
                    Err(exact::Error::Budget)
                },
                work: exact::WorkReport::new(if state_charge <= remaining {
                        state_charge
                    } else {
                        0
                    }, if state_charge <= remaining {
                        0
                    } else {
                        state_charge
                    }, remaining),
            },
            &mut work,
            "retain ordinary/projected states and reports".into(),
        )?;
        let ordinary_state = solve.linearized.clone();
        let selected_state = SelectedProjectionState {
            displacements: u.clone(),
            reactions: reactions.clone(),
            equilibrium: equilibrium.clone(),
        };
        let ordinary = solve.linearized.displacements.clone();
        let corrected = ordinary
            .iter()
            .zip(&u)
            .filter(|(a, b)| a.to_bits() != b.to_bits())
            .count();
        solve.linearized.displacements = u;
        // Recover action from the SAME exact ratios, never from rounded u.
        solve.linearized.reactions = reactions.clone();
        solve.reactions = reactions;
        solve.linearized.max_abs_free_dof_force_residual = equilibrium
            .rows
            .iter()
            .filter(|r| r.global_dof % 6 < 3)
            .map(|r| r.residual.abs())
            .fold(0.0, f64::max);
        solve.linearized.max_abs_free_dof_moment_residual = equilibrium
            .rows
            .iter()
            .filter(|r| r.global_dof % 6 >= 3)
            .map(|r| r.residual.abs())
            .fold(0.0, f64::max);
        solve.linearized.max_abs_free_dof_work_residual = equilibrium
            .work_rows
            .iter()
            .map(|r| r.observed_work)
            .fold(0.0, f64::max);
        solve.linearized.product_equilibrium = equilibrium;
        Ok(ExactGapReport {
            admitted_limits: retained.limits(),
            retained,
            ordinary_state,
            selected_state,
            decision_sources: decisions.clone(),
            work_snapshot: work.clone(),
            source_identity: identity,
            source_level: GAP_SOURCE_LEVEL,
            free_dofs: free,
            prescribed,
            decisions,
            projections,
            ordinary_displacements: ordinary,
            corrected_coordinate_count: corrected,
            work: work.clone(),
        })
    })();
    // The helper exposes metered attempts and successful preparation/solve;
    // failed preparation/solve has no work return. Reserve that whole cap so
    // unknown consumed work cannot disappear from the undertaking budget.
    let debit = if work.preparation_and_solve_charged.is_some() {
        work.charged
    } else {
        work.reserved_for_unobserved_failure = per_call;
        per_call
    };
    *remaining_run_work = remaining_run_work.saturating_sub(debit);
    match outcome {Ok(report)=>StrictGapEvidence::Qualified(report),Err(error)=>unsupported(format!("strict-gap exact source/predicate/projection unresolved: {error:?}; unavailable preparation accounting reserves full {per_call} when applicable"),work)}
}

pub(crate) fn exact_gap_iteration(
    input: &crate::ActiveSetIterationInput,
    report: &ExactGapReport,
) -> Result<crate::ActiveSetIteration, crate::NonlinearIntegrationError> {
    use open_pipe_stress_nonlinear_supports::{ActiveSetState, SupportStateRecord};
    if !report.summaries_match() || report.decisions.len() != input.supports.len() {
        return Err(crate::NonlinearIntegrationError::InvalidInput {
            detail: "incomplete exact gap decision coverage".into(),
        });
    }
    let mut states = Vec::new();
    let mut changed = Vec::new();
    let mut ids = std::collections::HashSet::new();
    for support in &input.supports {
        let matches = report
            .decisions
            .iter()
            .filter(|d| d.support_id == support.support_id)
            .collect::<Vec<_>>();
        if matches.len() != 1 || !ids.insert(support.support_id.clone()) {
            return Err(crate::NonlinearIntegrationError::InvalidInput {
                detail: "duplicate or missing exact gap decision".into(),
            });
        }
        let decision = matches[0];
        let prior = input
            .prior_states
            .iter()
            .find(|p| p.support_id == support.support_id)
            .map(|p| p.state);
        if prior != Some(decision.prior)
            || !matches!(
                decision.state,
                ActiveSetState::Active | ActiveSetState::Inactive
            )
        {
            return Err(crate::NonlinearIntegrationError::InvalidInput {
                detail: "exact gap prior-state mismatch".into(),
            });
        }
        if decision.state != decision.prior {
            changed.push(support.support_id.clone());
        }
        states.push(SupportStateRecord::new(&support.support_id, decision.state));
    }
    states.sort_by(|a, b| a.support_id.cmp(&b.support_id));
    changed.sort();
    let residual = changed.len() as f64;
    let diagnostic = open_pipe_stress_solver_diagnostics::convergence_diagnostic(
        input.iteration,
        input.max_iterations,
        residual,
        input.tolerance,
    )
    .map_err(|e| crate::NonlinearIntegrationError::InvalidInput {
        detail: format!("exact gap count diagnostic: {e}"),
    })?;
    let mut diagnostics = Vec::new();
    if let Some(mut d) = diagnostic {
        d.message.push_str(&format!(
            "; exact gap decisions; changed_supports={changed:?}; states={states:?}"
        ));
        diagnostics.push(d);
    }
    Ok(crate::ActiveSetIteration {
        iteration: input.iteration,
        states,
        changed_supports: changed,
        residual_norm: residual,
        converged: residual <= input.tolerance,
        diagnostics,
    })
}

#[cfg(test)]
#[path = "structural_adapter/kd5_tests.rs"]
pub(crate) mod kd5_tests;

#[cfg(test)]
#[path = "structural_adapter/k1_tests.rs"]
mod k1_tests;

#[cfg(test)]
#[path = "structural_adapter/k2b_tests.rs"]
mod k2b_tests;

#[cfg(test)]
#[path = "structural_adapter/k5_tests.rs"]
mod k5_tests;

#[cfg(test)]
#[path = "structural_adapter/skew_tests.rs"]
mod skew_tests;

#[cfg(test)]
mod retention_tests {
    use super::*;
    use crate::open_pipe_stress_nonlinear_integration::{ConvergenceControl, ConvergencePolicyStatus, NonlinearFrameSolveInput};
    use open_pipe_stress_frame_kernel::{FrameDof, FrameNode, FrameSection};
    use open_pipe_stress_nonlinear_supports::{
        ActiveSetState, GapDirection, NonlinearSupport, SupportStateRecord,
    };
    fn adjacent_input() -> NonlinearFrameSolveInput {
        let section = FrameSection::new(100.0, 40.0, 1.0, 1.0, 1.0, 1.0).unwrap();
        let elements = (0..2)
            .map(|i| {
                FrameElement::new(
                    FrameNode::new(i, [i as f64, 0.0, 0.0]).unwrap(),
                    FrameNode::new(i + 1, [(i + 1) as f64, 0.0, 0.0]).unwrap(),
                    section,
                    [0.0, 1.0, 0.0],
                )
                .unwrap()
            })
            .collect();
        let mut force = vec![0.0; 18];
        force[12] = 12.5;
        NonlinearFrameSolveInput {
            base_prescribed: Vec::new(),
            ground_motion: Vec::new(),
            node_count: 3,
            elements,
            connectors: Vec::new(),
            curved_bend_elements: vec![],
            force,
            base_restrained_dofs: (0..18).filter(|&i| i != 6 && i != 12).collect(),
            nonlinear_supports: vec![
                NonlinearSupport::gap(
                    "g1",
                    1,
                    FrameDof::Ux,
                    f64::from_bits(0.125_f64.to_bits() - 1),
                    GapDirection::PositiveDisplacement,
                )
                .unwrap(),
                NonlinearSupport::gap(
                    "g2",
                    2,
                    FrameDof::Ux,
                    0.25,
                    GapDirection::PositiveDisplacement,
                )
                .unwrap(),
            ],
            initial_states: vec![
                SupportStateRecord::new("g1", ActiveSetState::Active),
                SupportStateRecord::new("g2", ActiveSetState::Inactive),
            ],
            friction_normal_reactions: vec![],
            derived_friction_normal_reactions: vec![],
            convergence: ConvergenceControl::new(
                "DEC-046-fixture-active-set-count-tightening",
                ConvergencePolicyStatus::Accepted,
                0.0,
                0.0,
                4,
            )
            .unwrap(),
        }
    }
    #[test]
    fn ret01_long_id_and_nested_error_are_reserved_before_summary_comparison() {
        let mut comparison_charges = Vec::new();
        for id in ["g1".to_string(), "x".repeat(4096)] {
            let mut input = adjacent_input();
            input.nonlinear_supports[0].support_id = id.clone();
            input.initial_states[0].support_id = id;
            let mode = LinearSolveMode::DenseScrutiny;
            let solved = crate::open_pipe_stress_nonlinear_integration::solve_active_set_frame_with_mode(&input, mode).unwrap();
            let iteration = solved.iterations.last().unwrap();
            let report = match &iteration.strict_gap {
                StrictGapEvidence::Qualified(r) => r,
                other => panic!("{other:?}"),
            };
            let stiffness = crate::assemble_global_stiffness_with_connectors(
                input.node_count,
                &input.elements,
                &[],
            )
            .unwrap();
            let assembly =
                AssemblyEvidence::new(input.node_count, &input.elements, &[], &[], &[]).unwrap();
            let fixed = (0..18)
                .filter(|&d| d != 12)
                .map(|d| {
                    (
                        d,
                        if d == 6 {
                            f64::from_bits(0.125_f64.to_bits() - 1)
                        } else {
                            0.0
                        },
                    )
                })
                .collect::<Vec<_>>();
            let terms = input
                .force
                .iter()
                .enumerate()
                .map(|(dof, &value)| exact::ForceContribution {
                    source: format!("declared input.force[{dof}]"),
                    dof,
                    value,
                })
                .collect::<Vec<_>>();
            let source = StructuralSystem {
                stiffness: &stiffness,
                force: &input.force,
                free_dofs: &[12],
                prescribed: &fixed,
                contributions: Some(&assembly.contributions),
                contribution_groups: Some(&assembly.contribution_groups),
                symmetry: Some(SymmetryEvidence {
                    absolute_roundoff: &assembly.absolute_roundoff,
                    operation_counts: &assembly.operation_counts,
                    basis: "original represented assembly, no symmetry projection in exact proof",
                }),
            };
            let identity=format!("nonlinear original partition iteration={}; mode={}; declared-force-plus-selected-affine-source",iteration.iteration,mode.as_str());
            let replay = |r: &ExactGapReport, limit| {
                r.replay_retained_against(
                    &source,
                    &identity,
                    exact::ForceBasis::IdentifiedContributions(&terms),
                    limit,
                )
            };
            let charge = report.summary_comparison_charge(usize::MAX).unwrap();
            comparison_charges.push(charge);
            // RET-01's old fixed prefix admitted 1088 and compared long strings.
            // The repaired reservation rejects before summaries_match instead.
            let tight = replay(report, 1088);
            assert!(matches!(tight.result, Err(exact::Error::Budget)));
            assert_eq!(tight.work.charged, 0);
            assert!(tight.work.rejected.exact().unwrap() > 1088);
            let before_comparison = replay(report, charge - 1);
            assert!(matches!(
                before_comparison.result,
                Err(exact::Error::Budget)
            ));
            assert!(before_comparison.work.charged > 0);
            assert!(before_comparison.work.charged < charge);
            assert_eq!(
                before_comparison.work.charged + before_comparison.work.rejected.exact().unwrap() as usize,
                charge
            );
            // Prefix accepted; only unexecuted dynamic bytes were rejected.
            let sizing_prefix = before_comparison.work.charged;
            let sufficient = replay(report, usize::MAX);
            assert!(sufficient.result.is_ok(), "{:?}", sufficient.result);
            assert!(sufficient.work.charged > charge);
            let one_short = replay(report, sufficient.work.charged - 1);
            assert!(matches!(one_short.result, Err(exact::Error::Budget)));
            assert!(one_short.work.rejected.exact().unwrap() > 0);
            assert!(one_short.work.charged >= charge);
            // Public failed-attempt strings are compared even though this honest
            // successful report had no errors. Mutated metadata must be sized
            // before rejecting its mismatch with the immutable work snapshot.
            let mut changed = report.clone();
            changed.work.attempts[0].2 = Some("e".repeat(4096));
            assert_eq!(
                changed.summary_comparison_charge(usize::MAX).unwrap(),
                charge + 4096
            );
            let denied = replay(&changed, charge);
            assert!(matches!(denied.result, Err(exact::Error::Budget)));
            assert_eq!(denied.work.charged, sizing_prefix);
            assert!(denied.work.rejected.exact().unwrap() as usize > charge - sizing_prefix);
            assert!(matches!(
                replay(&changed, usize::MAX).result,
                Err(exact::Error::Invalid("retained adapter summary mismatch"))
            ));
        }
        // Both decision IDs and work labels have public/private copies.
        assert!(comparison_charges[1] >= comparison_charges[0] + 4 * (4096 - 2));
    }
    #[test]
    fn actual_adapter_retains_adjacent_response_and_separate_ordinary_projected_states() {
        for mode in [
            LinearSolveMode::DenseScrutiny,
            LinearSolveMode::SparseInteractive,
        ] {
            let input = adjacent_input();
            let solved = crate::open_pipe_stress_nonlinear_integration::solve_active_set_frame_with_mode(&input, mode).unwrap();
            let iteration = solved.iterations.last().unwrap();
            let report = match &iteration.strict_gap {
                StrictGapEvidence::Qualified(r) => r,
                other => panic!("{other:?}"),
            };
            // scrutinize_gaps' temporary Context has already been dropped.
            let retained = report.retained();
            assert_eq!(retained.displacements().len(), 18);
            assert_eq!(retained.reactions().len(), 18);
            assert_eq!(report.selected_displacements()[12], 0.25);
            assert_eq!(report.selected_reactions()[6], -25.0 * 2.0_f64.powi(-54));
            assert_eq!(
                retained.contacts()[1].penetration_sign(),
                exact::Sign::Negative
            );
            assert_eq!(
                report.ordinary_structural_report(),
                &iteration.structural_report
            );
            assert_eq!(
                report.selected_equilibrium_report(),
                &iteration.product_equilibrium
            );
            assert!(!std::ptr::eq(
                report.ordinary_equilibrium_report(),
                report.selected_equilibrium_report()
            ));
            let stiffness = crate::assemble_global_stiffness_with_connectors(
                input.node_count,
                &input.elements,
                &[],
            )
            .unwrap();
            let assembly =
                AssemblyEvidence::new(input.node_count, &input.elements, &[], &[], &[]).unwrap();
            let fixed = (0..18)
                .filter(|&d| d != 12)
                .map(|d| {
                    (
                        d,
                        if d == 6 {
                            f64::from_bits(0.125_f64.to_bits() - 1)
                        } else {
                            0.0
                        },
                    )
                })
                .collect::<Vec<_>>();
            let terms = input
                .force
                .iter()
                .enumerate()
                .map(|(dof, &value)| exact::ForceContribution {
                    source: format!("declared input.force[{dof}]"),
                    dof,
                    value,
                })
                .collect::<Vec<_>>();
            let source = StructuralSystem {
                stiffness: &stiffness,
                force: &input.force,
                free_dofs: &[12],
                prescribed: &fixed,
                contributions: Some(&assembly.contributions),
                contribution_groups: Some(&assembly.contribution_groups),
                symmetry: Some(SymmetryEvidence {
                    absolute_roundoff: &assembly.absolute_roundoff,
                    operation_counts: &assembly.operation_counts,
                    basis: "original represented assembly, no symmetry projection in exact proof",
                }),
            };
            let identity=format!("nonlinear original partition iteration={}; mode={}; declared-force-plus-selected-affine-source",iteration.iteration,mode.as_str());
            let replay = report.replay_retained_against(
                &source,
                &identity,
                exact::ForceBasis::IdentifiedContributions(&terms),
                usize::MAX,
            );
            assert!(replay.result.is_ok(), "{:?}", replay.result);
            assert!(replay.work.charged > 0);
            let mut changed = report.clone();
            changed.projections[12].value += 1.0;
            assert!(changed
                .replay_retained_against(
                    &source,
                    &identity,
                    exact::ForceBasis::IdentifiedContributions(&terms),
                    usize::MAX
                )
                .result
                .is_err());
            let mut changed = report.clone();
            changed.decisions[0].gap_sign = exact::Sign::Positive;
            assert!(!changed.summaries_match());
            let mut changed = report.clone();
            changed.ordinary_displacements[12] = 0.5;
            assert!(!changed.summaries_match());
            let mut changed = report.clone();
            changed.work.charged += 1;
            assert!(!changed.summaries_match());
            assert!(report
                .replay_retained_against(
                    &source,
                    &identity,
                    exact::ForceBasis::IdentifiedContributions(&terms),
                    0
                )
                .result
                .is_err());
        }
    }
}

use crate::{open_pipe_stress_frame_kernel, open_pipe_stress_curved_bend, open_pipe_stress_sparse_direct, open_pipe_stress_nonlinear_supports, open_pipe_stress_solver_diagnostics};
