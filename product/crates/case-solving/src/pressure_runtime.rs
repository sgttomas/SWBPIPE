//! Explicit pressure regions, normalized evidence and load ownership.
//!
//! Only the pressure-Poisson eigenload enters `eigenloads`; thermal and
//! mechanical loads remain owned by the caller. Terminal cap transfer is a
//! distinct applied-load ledger and must never be subtracted in wall recovery.
//!
//! T4-U2 (H-2): under `3.0.0/exact_pressure_v3` a region may change direction
//! at realized bends and at explicitly mapped bend chords. Straight members
//! keep the pre-cancelled ledger and its collinearity guard per straight run.
//! Each arc carries its own state
//! (`ArcPressure`), its −c_b pair and, at each bend-adjacent junction, the
//! remainder +pAi(t_in − t_out) in the source groups; its K_b·u_free(ε_p) is
//! pushed by the case ledger (`lib.rs`), and `bend_pressure` recovers it.

use super::pressure_exact::{ExactSectionBases, InternalDifferentialPressure, IsotropicENu, SectionBasis};
use super::{
    diag, has_blocking, is_temperature_change_dimension,
    normalize_quantity, scalar_string, stable_suffix, BuiltModel, Diagnostic, LoadTargetInput, MaterialInput,
    PreviewLoadCase, PreviewModel, DOF_PER_NODE,
};
use open_pipe_stress_correct_norm::norm3;
use open_pipe_stress_units::Dimension;
use serde_json::{json, Value};
use std::collections::{BTreeMap, HashMap, HashSet};

pub(crate) use super::exact_admission::ExactContract;
use super::exact_admission::{self, component_family, support_family, Admission, ExactFamily};
/// The retired legacy and v2 contracts: recognized only so that they are refused by name.
const RETIRED_MODE: &str = "legacy_pressure_v1";
const RETIRED_VERSION: &str = "1.0.0";
const RETIRED_V2_MODE: &str = "exact_straight_pressure_v2";
const RETIRED_V2_VERSION: &str = "2.0.0";
const PRESSURE_BASIS: &str = "internal_differential_zero_external_v1";
const MATERIAL_BASIS: &str = "homogeneous_isotropic_E_nu_v1";
/// Representation agreement only, not an engineering geometry tolerance.
const REPRESENTATION_GUARD: f64 = 64.0 * f64::EPSILON;
/// T4-U2: the region rule at realized bends, as published in evidence.
const ARC_TANGENCY_RULE: &str = "a region changes direction only at a realized bend; each straight run keeps the 64*epsilon collinearity guard (a straight-straight kink is PRESSURE_REGION_NONCOLLINEAR); at each bend-adjacent junction theta = atan2(|t_in x t_out|, t_in . t_out) <= alpha_tan is admitted and carried exactly by the remainder pAi(t_in - t_out), and a larger theta is refused as a mitre (PRESSURE_REGION_MITRE_UNSUPPORTED)";
/// T4-U2 (D-D): the named refusal of a direction change above alpha_tan at a
/// realized bend's end; static text (T3 O-10).
const MITRE_UNSUPPORTED: &str = "PRESSURE_REGION_MITRE_UNSUPPORTED";
/// The exact contract's two shear models (DEL-05-03 Design §3, §5).
pub(crate) const EULER_BERNOULLI: &str = "euler_bernoulli";
pub(crate) const TIMOSHENKO_ANNULUS_ENERGY: &str = "timoshenko_annulus_energy_v1";

/// T4-U8 (DEL-05-03 Design §3.6): whether an exact-contract document selects
/// the Timoshenko straight member (per document; realized arcs stay
/// Euler-Bernoulli).
pub(crate) fn selects_timoshenko(model: &PreviewModel) -> bool {
    is_exact(model) && match &model.pressure_contract {
        Some(contract) => contract.shear_model.as_deref() == Some(TIMOSHENKO_ANNULUS_ENERGY),
        None => matches!(model.model_settings.as_ref().and_then(|settings| settings.shear_model),
            Some(crate::model_settings::ShearModelSetting::TimoshenkoAnnulusEnergyV1)),
    }
}

pub(super) fn without_pressure(model: &PreviewModel) -> bool {
    !crate::replaying() && model.load_cases.iter().all(|case| {
        !exact_admission::carries_pressure(case)
            && case.test_condition.is_none()
            && !case.primitive_loads.iter().any(|load| load.category == "pressure" || load.dimension == "pressure")
    })
}

pub use open_pipe_stress_canonical_json::records::pressure_runtime::{
    PressureContractInput, PressureRegionInput, PressureTerminalInput,
};

#[derive(Debug)]
pub(crate) struct ExactPressureCase {
    /// Indices address `BuiltModel::pipes`, never traversal-order indices.
    pub pipe_states: BTreeMap<usize, ExactPressurePipeState>,
    pub eigenloads: Vec<f64>,
    pub cap_loads: Vec<f64>,
    pub assembled_loads: Vec<f64>,
    /// S11 section 4.2: each source group's value, (dof, value, source), in
    /// group order. The case ledger pushes these operands, never the
    /// pre-summed `assembled_loads` total (kept as evidence).
    pub assembled_operands: Vec<(usize, f64, String)>,
    pub assembled_operand_bounds: Vec<f64>,
    /// Complete original factor-group source operands, before primitive collection.
    pub closure_sources: Vec<Vec<(String, open_pipe_stress_frame_kernel::structural::LoadFormula)>>,
    pub assembly_evidence: Value,
    pub evidence: Vec<Value>,
    pub joint_pressures: BTreeMap<String, f64>,
}

#[derive(Debug, Clone)]
pub(crate) struct ExactPressurePipeState {
    pub region_id: String,
    /// D-5: the member's nominal and reduced sections and its pressure bore;
    /// every pressure load and the wall force use the bore, stresses each basis.
    pub sections: ExactSectionBases,
    pub pressure: InternalDifferentialPressure,
    pub material: IsotropicENu,
    /// Pressure-only applied RHS pair in this pipe's authored local i/j frame
    /// (straight members; `[0, 0]` on a realized arc, whose eigenstrain is
    /// `arc.strain`).
    pub eigenload_pair: [f64; 2],
    /// T4-U2: a realized curved bend's pressure data (H-2); `None` on a
    /// straight member.
    pub arc: Option<ArcPressure>,
    /// RT-L2 (DEL-04-07): whether this case includes
    /// pressure elongation (`PreviewModel::pressure_elongation_included`). Included:
    /// κ = 2ν on a straight member and the arc's K_b·u_free(ε_p) push and
    /// u_free(ε_th + ε_p) recovery. Not included: κ = 1 (the cap pair alone), no arc
    /// push, u_free(ε_th) only, and N_w = N_m + pAi, S = N_m on a straight.
    pub elongation_included: bool,
}

/// RT-L2: the per-case evidence value of `pressure_elongation`.
pub(crate) fn pressure_elongation_token(included: bool) -> &'static str {
    if included { "included" } else { "not_included" }
}

/// T4-U2 (H-2): the pressure data of one realized arc in a v3 region. Its
/// member-owned term is K_b·u_free(ε_p) − c_b, with c_b = [−pAi·t_i,
/// +pAi·t_j]: the load pushes K_b·u_free(`strain`) (`bend_pressure`) and the
/// source groups carry −c_b; recovery subtracts u_free(`strain`) with the
/// thermal free expansion, then adds pAi to the axial force.
#[derive(Debug, Clone, Copy)]
pub(crate) struct ArcPressure {
    /// The arc's unit end tangents [t_i, t_j], oriented i → j (CB's shared
    /// `arc_geometry` through the element).
    pub tangents: [[f64; 3]; 2],
    /// ε_p = (1 − 2ν)pAi/(E·As) as represented (`arc_pressure_strain`): the
    /// one value the load and the recovery share. Exactly 0 in a case that does
    /// not include pressure elongation (RT-L2), where neither uses it.
    pub strain: f64,
}

/// T4-U2: a bend-adjacent junction of a region chain, in traversal order.
#[derive(Debug, Clone, Copy)]
struct Junction {
    node: usize,
    /// Traversal indices of the incoming and outgoing members.
    before: usize,
    after: usize,
    /// Traversal-oriented unit directions at the node.
    t_in: [f64; 3],
    t_out: [f64; 3],
    theta: f64,
}

/// The sole current exact contract selects this route.
pub(crate) fn is_exact(model: &PreviewModel) -> bool {
    ExactContract::of(model).is_some()
}

/// The exact contract a model declares, if it is on the exact route.
pub(crate) fn exact_contract(model: &PreviewModel) -> Option<ExactContract> {
    ExactContract::of(model)
}

fn problem(
    diagnostics: &mut Vec<Diagnostic>,
    code: &str,
    refs: &[&str],
    message: impl Into<String>,
) {
    finding(diagnostics, code, "blocking", refs, message);
}

fn finding(
    diagnostics: &mut Vec<Diagnostic>,
    code: &str,
    severity: &str,
    refs: &[&str],
    message: impl Into<String>,
) {
    let mut finding = diag(
        &format!(
            "diagnostic:pressure-runtime:{}:{code}",
            stable_suffix(&refs.join(":"))
        ),
        code,
        severity,
        message,
        refs.iter().map(|value| value.to_string()).collect(),
    );
    finding.source = Some("core/product_physics/src/pressure_runtime.rs".to_string());
    diagnostics.push(finding);
}

/// T4-U0 (A3): the exact route's pressure recovery decision for one straight
/// member of an exact pressure region. A region member recovers from its
/// straight mechanical/thermal end actions (returned). A region member without
/// them is refused by name through `problem` and `None` is returned: it is
/// never recovered on its chord. Called only from `lib.rs`'s
/// `append_exact_pressure_results`; since T4-U2 a realized arc takes
/// `bend_pressure::append_arc_pressure_results` instead, so this refusal is a
/// guard that no admitted path reaches.
pub(crate) fn exact_member_recovery<'m>(
    diagnostics: &mut Vec<Diagnostic>,
    case_id: &str,
    pipe_id: &str,
    state: &ExactPressurePipeState,
    mechanical: Option<&'m [f64]>,
) -> Option<&'m [f64]> {
    if mechanical.is_none() {
        problem(
            diagnostics,
            "EXACT_PRESSURE_REGION_MEMBER_NOT_STRAIGHT",
            &[case_id, &state.region_id, pipe_id],
            "a curved (realized) bend member in an exact pressure region has no straight-member pressure recovery; it is refused, not recovered on its chord",
        );
    }
    mechanical
}

fn present(value: &Option<String>) -> Option<&str> {
    value.as_deref().filter(|text| !text.trim().is_empty())
}

/// Validate the explicit profile and input namespace before unit conversion.
/// Region geometry is checked later against normalized, actually built pipes.
pub(crate) fn validate_profile(model: &PreviewModel, diagnostics: &mut Vec<Diagnostic>) {
    // T4-U3 (D-4): legacy joints are refused first, on every route and version.
    super::joint::refuse_legacy_joints(model, diagnostics);
    match model.schema_version.as_str() {
        crate::MODEL_SCHEMA_VERSION => {
            if let Some(contract) = &model.pressure_contract {
                let declared = (contract.version.as_deref(), contract.mode.as_deref());
                if declared == (Some(RETIRED_VERSION), Some(RETIRED_MODE))
                    || declared == (Some(RETIRED_V2_VERSION), Some(RETIRED_V2_MODE))
                {
                    // Retired contracts are refused by name with the re-author
                    // diagnostic (owner, 2026-10-10); nothing is reinterpreted.
                    problem(diagnostics, "PRESSURE_MODEL_REAUTHOR_REQUIRED", &["pressure_contract"],
                        "this pressure contract is retired; re-author the model with pressure_contract 3.0.0/exact_pressure_v3 (shear_model euler_bernoulli), an explicit corrosion_allowance on every pipe section, explicit pressure_regions (an explicit [] for an unpressurized case) and E/nu materials");
                } else if ExactContract::of(model).is_none() {
                    problem(diagnostics, "PRESSURE_CONTRACT_UNSUPPORTED", &["pressure_contract"],
                        format!("model document {} accepts only 3.0.0/exact_pressure_v3; incomplete or unknown contracts never fall back", crate::MODEL_SCHEMA_VERSION));
                } else {
                    match contract.shear_model.as_deref() {
                        None => problem(diagnostics, "EXACT_PRESSURE_SHEAR_MODEL_REQUIRED",
                            &["pressure_contract", "shear_model"], "an exact pressure contract requires an explicit shear_model"),
                        // T4-U8 (DEL-05-03 Design §5): both shear models are admitted.
                        Some(EULER_BERNOULLI | TIMOSHENKO_ANNULUS_ENERGY) => {}
                        Some(_) => problem(diagnostics, "PRESSURE_CONTRACT_UNSUPPORTED",
                            &["pressure_contract", "shear_model"], "unknown shear_model; no fallback is used"),
                    }
                }
            }
        }
        version if crate::is_retired_model_schema_version(version) => problem(
            diagnostics,
            crate::MODEL_SCHEMA_VERSION_RETIRED,
            &["schema_version"],
            crate::retired_model_schema_message(version),
        ),
        _ => problem(
            diagnostics,
            "PREVIEW_SCHEMA_VERSION_UNSUPPORTED",
            &["schema_version"],
            format!("direct mechanics solves support exactly model version {}", crate::MODEL_SCHEMA_VERSION),
        ),
    }
    let dry = without_pressure(model);
    if !dry && model.schema_version == crate::MODEL_SCHEMA_VERSION {
        for pipe in &model.pipe_segments {
            match (&model.pressure_contract, &pipe.section.corrosion_allowance) {
                (Some(_), None) => problem(diagnostics,
                    "EXACT_PRESSURE_CORROSION_ALLOWANCE_REQUIRED", &[&pipe.id, "corrosion_allowance"],
                    "an exact pressure member section requires an explicit corrosion_allowance; zero is an authored value, never a default"),
                (None, Some(_)) => problem(diagnostics,
                    "CORROSION_ALLOWANCE_WITHOUT_PRESSURE_CONTRACT", &[&pipe.id, "corrosion_allowance"],
                    "corrosion_allowance requires an explicit pressure_contract"),
                _ => {}
            }
        }
    }

    let v3 = exact_contract(model) == Some(ExactContract::PressureV3);
    for component in &model.components {
        if let Some(contract) = &component.objective_connector {
            // T4-U3: a v3 joint's connector goes to the joint classifier.
            if v3
                && component.kind == "expansion_joint"
                && contract.get("version").and_then(Value::as_str) == Some("1.0.0")
            {
                continue;
            }
            let code = if model.pressure_contract.is_none() {
                "PREVIEW_CONTRACT_VERSION_MISMATCH"
            } else if contract.get("version").and_then(Value::as_str) != Some("1.0.0") {
                "OBJECTIVE_CONNECTOR_VERSION_UNSUPPORTED"
            } else {
                "OBJECTIVE_CONNECTOR_NOT_IMPLEMENTED"
            };
            problem(diagnostics, code, &[&component.id, "objective_connector"],
                "an explicitly requested objective connector is not implemented in this pressure integration and is never ignored");
        }
    }
    let contract = exact_contract(model);
    let exact = contract.is_some();
    if let Some(contract) = contract {
        // T4-U2a: every non-base family goes through the admission seam, in
        // v2's emission order; under v2 the table returns v2's existing code
        // and text, under v3 it names the family. Each refusal is pushed here
        // through `problem`, as v2 did. Metadata-only fitting records are also
        // excluded: accepting one as a straight span would misrepresent the
        // explicit composition.
        for component in &model.components {
            // A legacy joint already carries its refusal; the seam skips it.
            if super::joint::is_legacy_joint(component) {
                continue;
            }
            if let Admission::Refused { code, message } =
                exact_admission::admission(contract, component_family(component))
            {
                problem(diagnostics, code, &[&component.id], message);
            }
        }
        // W-15 (DEL-03-05 Design `rigid-component-stiffness-scaling.md` §2.7)
        // with RT-A3 reducer 2a/2b: a reducer whose mapped member belongs to a
        // pressure region is refused case by case unless its topology is a
        // pressure step's; `assemble_pressure_case` judges the remaining ones
        // again with their normalized geometry (legacy step or W-15c branch).
        for refs in exact_admission::reducer_region_refusals(model) {
            problem(diagnostics, exact_admission::REDUCER_IN_REGION, &refs, exact_admission::REDUCER_IN_REGION_TEXT);
        }
        // RT-A3 increment 4 (R-4 §3.5 S5) and S6 (§3.7): a nonlinear support is
        // admitted on plain and load/reference-state documents and beside
        // objective connectors; the table judges every support family.
        for support in &model.supports {
            if let Some(family) = support_family(support) {
                if let Admission::Refused { code, message } = exact_admission::admission(contract, family) {
                    problem(diagnostics, code, &[&support.id], message);
                }
            }
        }
        check_suffixes(
            model.pipe_segments.iter().map(|pipe| pipe.id.as_str()),
            "pipe",
            diagnostics,
        );
        check_suffixes(
            model.nodes.iter().map(|node| node.id.as_str()),
            "node",
            diagnostics,
        );
        check_suffixes(
            model.supports.iter().map(|support| support.id.as_str()),
            "support",
            diagnostics,
        );
        if crate::replaying() {
            check_suffixes(
                model.load_cases.iter().map(|case| case.id.as_str()),
                "load_case",
                diagnostics,
            );
        }
        for combination in &model.combinations {
            if let Admission::Refused { code, message } =
                exact_admission::admission(contract, ExactFamily::Combination)
            {
                problem(diagnostics, code, &[&combination.id], message);
            }
        }
        if v3 {
            super::joint::classify_connectors(model, diagnostics);
        }
    }

    for case in &model.load_cases {
        if !exact || (!dry && model.pressure_contract.is_none()) {
            if case.pressure_regions.is_some() {
                problem(diagnostics, "PREVIEW_CONTRACT_VERSION_MISMATCH", &[&case.id, "pressure_regions"],
                    "pressure_regions requires the explicit exact pressure profile; legacy cases must omit the namespace");
            }
            // Legacy pressure is retired on every route: a pressure primitive of any
            // value, zero included, is refused in a document without the exact contract.
            for load in &case.primitive_loads {
                if load.category == "pressure" || load.dimension == "pressure" {
                    problem(diagnostics, "PRESSURE_MODEL_REAUTHOR_REQUIRED", &[&case.id, &load.id],
                        "legacy pressure primitives are retired, zero values included; remove the primitive, or re-author the model with pressure_contract 3.0.0/exact_pressure_v3 (shear_model euler_bernoulli), an explicit corrosion_allowance on every pipe section, explicit pressure_regions (an explicit [] for an unpressurized case) and E/nu materials");
                }
            }
            continue;
        }
        let contract = contract.expect("exact cases have a contract");
        if case.equivalent_static.is_some() {
            if let Admission::Refused { code, message } =
                exact_admission::admission(contract, ExactFamily::EquivalentStatic)
            {
                problem(diagnostics, code, &[&case.id, "equivalent_static"], message);
            }
            // On a load/reference-state document generation is admitted: it is
            // formed on the resolved effective case beside the declared source
            // ledger, at factor 1 (DEL-05-01 REQ-008; DEL-04-07 REQ-011).
        }
        for load in &case.primitive_loads {
            if load.category == "pressure" || load.dimension == "pressure" {
                problem(diagnostics, "EXACT_PRESSURE_REQUIRES_REGION", &[&case.id, &load.id],
                    "exact pressure is supplied only by pressure_regions; pressure-category or pressure-dimensional primitives are not a competing selector, including zero values");
            }
        }
        let Some(regions) = &case.pressure_regions else {
            if dry {
                continue;
            }
            problem(diagnostics, "EXACT_PRESSURE_REGIONS_REQUIRED", &[&case.id, "pressure_regions"],
                "every exact-profile case requires pressure_regions, including explicit [] when no pressure region is present");
            continue;
        };
        // Prospective runtime identity is (load_case_id, region_id); another
        // case may explicitly author the same named physical region.
        let mut region_ids = HashSet::new();
        let mut owned_pipes = HashSet::new();
        for (index, region) in regions.iter().enumerate() {
            let placeholder = format!("pressure_regions[{index}]");
            let id = present(&region.id).unwrap_or(&placeholder);
            if present(&region.id).is_none() {
                problem(
                    diagnostics,
                    "PRESSURE_REGION_INPUT_MISSING",
                    &[&case.id, id, "id"],
                    "pressure region requires a nonempty ID",
                );
            } else {
                if !region_ids.insert(id.to_string()) {
                    problem(
                        diagnostics,
                        "PRESSURE_REGION_ID_DUPLICATE",
                        &[&case.id, id],
                        "pressure region IDs must be unique within a load case",
                    );
                }
            }
            if region.pressure_basis.as_deref() != Some(PRESSURE_BASIS) {
                problem(diagnostics, "PRESSURE_REGION_BASIS_UNSUPPORTED", &[&case.id, id, "pressure_basis"],
                    "pressure region requires internal_differential_zero_external_v1; external/submerged pressure is not inferred");
            }
            if region
                .pressure
                .as_ref()
                .map_or(true, |pressure| !pressure.value.is_finite())
            {
                problem(
                    diagnostics,
                    "PRESSURE_REGION_INPUT_MISSING",
                    &[&case.id, id, "pressure"],
                    "pressure region requires an explicit finite signed pressure quantity",
                );
            }
            if present(&region.provenance).is_none() {
                problem(
                    diagnostics,
                    "PRESSURE_REGION_INPUT_MISSING",
                    &[&case.id, id, "provenance"],
                    "pressure region requires a nonempty source/provenance record",
                );
            }
            match &region.member_pipe_ids {
                Some(members) if !members.is_empty() => {
                    let mut local = HashSet::new();
                    for member in members {
                        if member.trim().is_empty() || !local.insert(member) {
                            problem(
                                diagnostics,
                                "PRESSURE_REGION_MEMBERS_INVALID",
                                &[&case.id, id, member],
                                "region members must be nonempty unique pipe IDs",
                            );
                        } else if !owned_pipes.insert(member) {
                            problem(
                                diagnostics,
                                "PRESSURE_REGION_PIPE_OVERLAP",
                                &[&case.id, id, member],
                                "a pipe may belong to only one pressure region in a load case",
                            );
                        }
                    }
                }
                _ => problem(
                    diagnostics,
                    "PRESSURE_REGION_INPUT_MISSING",
                    &[&case.id, id, "member_pipe_ids"],
                    "pressure region requires a nonempty member_pipe_ids list",
                ),
            }
            match &region.terminals {
                Some(terminals) if terminals.len() == 2 => {
                    for (terminal_index, terminal) in terminals.iter().enumerate() {
                        let field = format!("terminals[{terminal_index}]");
                        if present(&terminal.node_ref).is_none()
                            || present(&terminal.provenance).is_none()
                        {
                            problem(
                                diagnostics,
                                "PRESSURE_TERMINAL_INPUT_MISSING",
                                &[&case.id, id, &field],
                                "each terminal requires explicit node_ref and nonempty provenance",
                            );
                        }
                        if !matches!(
                            terminal.closure_transfer.as_deref(),
                            Some("transfers_to_wall" | "separately_supported_or_compensated")
                        ) {
                            problem(diagnostics, "PRESSURE_TERMINAL_CLOSURE_INVALID", &[&case.id, id, &field],
                                "each terminal requires transfers_to_wall or separately_supported_or_compensated; closure transfer is never inferred");
                        }
                    }
                }
                _ => problem(
                    diagnostics,
                    "PRESSURE_TERMINALS_INVALID",
                    &[&case.id, id, "terminals"],
                    "pressure region requires exactly two ordered, distinct physical terminals",
                ),
            }
        }
        refuse_compensated_shared_terminals(&case.id, regions, diagnostics);
    }
}

/// §8.30 correction 1 (RT-A3; R-4 design C-1), kept by RT-A3 increment 1
/// (D-1: a junction is this shared node). A node where terminals of two or more regions of the
/// case meet is a pressure junction of their members. Each `transfers_to_wall`
/// cap there is p*Ai along its member's outward axis -s_k, so when every
/// terminal at the node transfers, the caps sum to the junction load
/// -sum(p*Ai*s_k). A `separately_supported_or_compensated` terminal at such a
/// node would omit its member's term, which no admitted representation restores,
/// so the node is refused, also where that term or the resultant is zero or
/// cancels (a zero-pressure compensated branch, equal opposed compensated caps). Every terminal transferring, a single region's
/// closure (beside unpressurized pipes included) and every other node are
/// unchanged.
fn refuse_compensated_shared_terminals(
    case_id: &str,
    regions: &[PressureRegionInput],
    diagnostics: &mut Vec<Diagnostic>,
) {
    let mut at_node: BTreeMap<&str, (Vec<&str>, Vec<&str>)> = BTreeMap::new();
    for region in regions {
        let (Some(id), Some(terminals)) = (present(&region.id), &region.terminals) else {
            continue;
        };
        for terminal in terminals {
            let Some(node) = present(&terminal.node_ref) else {
                continue;
            };
            let (ending, compensated) = at_node.entry(node).or_default();
            if !ending.contains(&id) {
                ending.push(id);
            }
            if terminal.closure_transfer.as_deref() == Some("separately_supported_or_compensated")
                && !compensated.contains(&id)
            {
                compensated.push(id);
            }
        }
    }
    for (node, (ending, compensated)) in at_node {
        if ending.len() < 2 || compensated.is_empty() {
            continue;
        }
        let mut refs = vec![case_id, node];
        refs.extend(&compensated);
        problem(diagnostics, exact_admission::SHARED_TERMINAL_JUNCTION, &refs, format!(
            "pressure regions {} each end at node {node}, so the node is a shared-terminal pressure junction, and separately_supported_or_compensated is declared there by {}; {}",
            ending.join(", "), compensated.join(", "), exact_admission::SHARED_TERMINAL_JUNCTION_TEXT));
    }
}

/// RT-A3 increment 1 (D-1, Agent 0, 2026-10-30): a pressure junction (a node
/// where terminals of two or more regions of the case meet) admits unequal
/// pressures and an incident pipe outside every region of the case. Each is a
/// closure at the fitting, whose load the caps already give exactly; each is
/// also a common modelling slip (a wrong region assignment or a forgotten
/// branch), so each carries its own named warning, naming the node and the
/// pressures or the pipe, for the person to confirm that the closure is
/// intended. Pressures compare in canonical Pa (a unit the normalization
/// cannot read compares as authored); region membership counts member pipes
/// and connector-replaced spans. Nothing is refused and no load changes.
///
/// Emitted once per solve entry (`lib.rs`, beside the entry's
/// `validate_profile`), not from `validate_profile`, which each case build
/// repeats.
pub(crate) fn junction_closure_warnings(model: &PreviewModel, diagnostics: &mut Vec<Diagnostic>) {
    if exact_contract(model).is_none() {
        return;
    }
    for case in &model.load_cases {
        if let Some(regions) = &case.pressure_regions {
            case_junction_closure_warnings(model, &case.id, regions, diagnostics);
        }
    }
}

fn case_junction_closure_warnings(
    model: &PreviewModel,
    case_id: &str,
    regions: &[PressureRegionInput],
    diagnostics: &mut Vec<Diagnostic>,
) {
    let mut at_node: BTreeMap<&str, Vec<&PressureRegionInput>> = BTreeMap::new();
    let mut members: HashSet<&str> = HashSet::new();
    for region in regions {
        members.extend(region.member_pipe_ids.iter().flatten().map(String::as_str));
        for connector in region.member_connector_ids.iter().flatten() {
            if let Some(spec) = model.components.iter().find(|c| &c.id == connector).and_then(super::joint::connector_spec) {
                if let Some(span) = model.pipe_segments.iter().find(|p| p.id == spec.span_id) {
                    members.insert(span.id.as_str());
                }
            }
        }
        let Some(terminals) = &region.terminals else { continue };
        for node in terminals.iter().filter_map(|terminal| present(&terminal.node_ref)) {
            let ending = at_node.entry(node).or_default();
            if !ending.iter().any(|other| std::ptr::eq(*other, region)) {
                ending.push(region);
            }
        }
    }
    for (node, ending) in at_node.into_iter().filter(|(_, ending)| ending.len() >= 2) {
        let pressures = ending.iter().map(|region| {
            let id = present(&region.id).unwrap_or("");
            let pa = region.pressure.clone().map(|mut quantity| {
                normalize_quantity(&mut quantity, Dimension::Pressure, "diagnostic:junction-pressure", Vec::new(), &mut Vec::new());
                (quantity.value.to_bits(), quantity.unit)
            });
            let authored = region.pressure.as_ref().map_or("absent".to_string(), |q| format!("{} {}", scalar_string(q.value), q.unit));
            (id, pa, authored)
        }).collect::<Vec<_>>();
        if pressures.iter().any(|(_, pa, _)| *pa != pressures[0].1) {
            let mut refs = vec![case_id, node];
            refs.extend(pressures.iter().map(|(id, _, _)| *id));
            let listed = pressures.iter().map(|(id, _, authored)| format!("{id} {authored}")).collect::<Vec<_>>().join(", ");
            warn(diagnostics, exact_admission::JUNCTION_PRESSURES_DIFFER, &refs, format!(
                "pressure regions end at node {node} in load case {case_id} with different pressures ({listed}); {}", exact_admission::JUNCTION_PRESSURES_DIFFER_TEXT));
        }
        for pipe in model.pipe_segments.iter().filter(|p| (p.from == node || p.to == node) && !members.contains(p.id.as_str())) {
            let regions = ending.iter().map(|region| present(&region.id).unwrap_or("")).collect::<Vec<_>>().join(", ");
            warn(diagnostics, exact_admission::JUNCTION_PIPE_OUTSIDE_REGIONS, &[case_id, node, &pipe.id], format!(
                "pipe {} meets the pressure junction at node {node} of regions {regions} in load case {case_id} but belongs to no pressure region of the case; {}", pipe.id, exact_admission::JUNCTION_PIPE_OUTSIDE_REGIONS_TEXT));
        }
    }
}

/// A named warning of this module (the `problem` id form, severity warning).
fn warn(diagnostics: &mut Vec<Diagnostic>, code: &str, refs: &[&str], message: impl Into<String>) {
    let mut finding = diag(
        &format!("diagnostic:pressure-runtime:{}:{code}", stable_suffix(&refs.join(":"))),
        code,
        "warning",
        message,
        refs.iter().map(|value| value.to_string()).collect(),
    );
    finding.source = Some("core/product_physics/src/pressure_runtime.rs".to_string());
    diagnostics.push(finding);
}

fn check_suffixes<'a>(
    ids: impl Iterator<Item = &'a str>,
    kind: &str,
    diagnostics: &mut Vec<Diagnostic>,
) {
    let mut seen = HashMap::new();
    for id in ids {
        if let Some(previous) = seen.insert(stable_suffix(id), id) {
            problem(diagnostics, "EXACT_PRESSURE_RESULT_ID_COLLISION", &[kind, previous, id],
                "exact pressure result identifiers must remain unique after stable-suffix normalization");
        }
    }
}

pub(crate) fn normalize_region_units(model: &mut PreviewModel, diagnostics: &mut Vec<Diagnostic>) {
    if !is_exact(model) {
        return;
    }
    for case in &mut model.load_cases {
        for (index, region) in case.pressure_regions.iter_mut().flatten().enumerate() {
            let placeholder = format!("pressure_regions[{index}]");
            let id = present(&region.id).unwrap_or(&placeholder);
            if let Some(pressure) = &mut region.pressure {
                if !pressure.value.is_finite() {
                    problem(
                        diagnostics,
                        "PRESSURE_REGION_PRESSURE_INVALID",
                        &[&case.id, id],
                        "pressure magnitude must be finite before normalization",
                    );
                    continue;
                }
                normalize_quantity(
                    pressure,
                    Dimension::Pressure,
                    &format!(
                        "diagnostic:unit-conversion:pressure-region:{}:{}",
                        stable_suffix(&case.id),
                        stable_suffix(id)
                    ),
                    vec![case.id.clone(), id.to_string(), "pressure".to_string()],
                    diagnostics,
                );
            }
        }
    }
}

struct TraversedPipe {
    pipe_index: usize,
    start_node: usize,
    end_node: usize,
    forward: bool,
}

/// Build from normalized geometry and the caller's already selected E/nu basis.
/// Errors return no partial case. Legacy mode returns None without exact loads.
pub(crate) fn build_pressure_case(
    model: &PreviewModel,
    built: &BuiltModel,
    materials: &[MaterialInput],
    case: &PreviewLoadCase,
    diagnostics: &mut Vec<Diagnostic>,
) -> Option<ExactPressureCase> {
    build_pressure_case_with_members(model, built, materials, case, None, diagnostics)
}

/// As `build_pressure_case`, but a resolved load/reference-state case supplies
/// each member's own selected E/nu pair by pipe ID. Thermal strain is owned by
/// the resolved member state and is never read from legacy primitives here.
pub(crate) fn build_pressure_case_with_members(
    model: &PreviewModel,
    built: &BuiltModel,
    materials: &[MaterialInput],
    case: &PreviewLoadCase,
    member_pairs: Option<&HashMap<String, IsotropicENu>>,
    diagnostics: &mut Vec<Diagnostic>,
) -> Option<ExactPressureCase> {
    validate_profile(model, diagnostics);
    if has_blocking(diagnostics) || !is_exact(model) {
        return None;
    }
    assemble_pressure_case(model, built, materials, case, member_pairs, diagnostics)
}

/// The pressure producer after profile and connector classification. Kept
/// separate from document admission: B7b owns the 0.5.0 activation boundary.
fn assemble_pressure_case(
    model: &PreviewModel,
    built: &BuiltModel,
    materials: &[MaterialInput],
    case: &PreviewLoadCase,
    member_pairs: Option<&HashMap<String, IsotropicENu>>,
    diagnostics: &mut Vec<Diagnostic>,
) -> Option<ExactPressureCase> {
    let regions = case.pressure_regions.as_deref().unwrap_or_default();
    // RT-A3 reducer 2a/2b: every reducer listed in a region of this case is
    // refused unless its step topology holds and one geometric branch admits it.
    if refuse_reducers_outside_step(model, built, case, diagnostics) {
        return None;
    }
    let mut output = ExactPressureCase {
        pipe_states: BTreeMap::new(),
        eigenloads: vec![0.0; built.nodes.len() * DOF_PER_NODE],
        cap_loads: vec![0.0; built.nodes.len() * DOF_PER_NODE],
        assembled_loads: vec![0.0; built.nodes.len() * DOF_PER_NODE],
        assembled_operands: Vec::new(),
        assembled_operand_bounds: Vec::new(),
        closure_sources: Vec::new(),
        assembly_evidence: Value::Null,
        evidence: Vec::new(),
        joint_pressures: BTreeMap::new(),
    };
    // RT-L2: one boolean per case.
    let elongation_included = model.pressure_elongation_included(&case.id);
    let mut factor_groups = BTreeMap::new();
    let mut cap_terms = vec![Vec::new(); output.cap_loads.len()];
    let mut eigen_terms = vec![Vec::new(); output.eigenloads.len()];
    let mut material_map = HashMap::new();
    for material in materials {
        if material_map
            .insert(material.id.as_str(), material)
            .is_some()
        {
            problem(diagnostics, "EXACT_PRESSURE_MATERIAL_AMBIGUOUS", &[&material.id],
                "selected material list contains duplicate IDs; no material-list merge is performed");
        }
    }
    if has_blocking(diagnostics) {
        return None;
    }

    for region in regions {
        let id = region.id.as_deref()?;
        let Some((traversal, junctions)) = traverse_region(model, built, case, region, diagnostics)
        else {
            continue;
        };
        let input_pressure = region.pressure.as_ref()?;
        if input_pressure.unit != "Pa" {
            problem(
                diagnostics,
                "PRESSURE_REGION_NOT_NORMALIZED",
                &[&case.id, id],
                "pressure assembly requires canonical Pa input after the public normalization seam",
            );
            continue;
        }
        let pressure = match InternalDifferentialPressure::new(input_pressure.value) {
            Ok(value) => value,
            Err(error) => {
                problem(
                    diagnostics,
                    "PRESSURE_REGION_PRESSURE_INVALID",
                    &[&case.id, id],
                    format!("invalid normalized pressure: {error:?}"),
                );
                continue;
            }
        };
        let mut geometry = Vec::new();
        let mut material_evidence = Vec::new();
        let mut load_evidence = Vec::new();
        let mut first_bore: Option<f64> = None;
        let mut region_states = Vec::new();
        for step in &traversal {
            let pipe = &built.pipes[step.pipe_index];
            let authored = model
                .pipe_segments
                .iter()
                .find(|p| p.id == pipe.element_id)?;
            let Some(_section) = built.sections.get(&pipe.element_id) else {
                problem(
                    diagnostics,
                    "PRESSURE_REGION_SECTION_MISSING",
                    &[&case.id, id, &pipe.element_id],
                    "built pipe section is missing",
                );
                continue;
            };
            let Some(&sections) = built.exact_sections.get(&pipe.element_id) else {
                problem(
                    diagnostics,
                    "PRESSURE_REGION_SECTION_MISSING",
                    &[&case.id, id, &pipe.element_id],
                    "built exact source-annulus geometry is missing",
                );
                continue;
            };
            // D-5: the equal-bore check compares pressure bores r_i,r.
            let bore = sections.pressure_bore_radius_m();
            if let Some(reference) = first_bore {
                let scale = reference.abs().max(bore.abs());
                if (reference - bore).abs() > REPRESENTATION_GUARD * scale {
                    problem(diagnostics, "PRESSURE_REGION_BORE_MISMATCH", &[&case.id, id, &pipe.element_id],
                        format!("region requires equal normalized bore; radius difference exceeds 64*epsilon*radius_scale (scale={scale:e} m); this is a representation guard, not a physical reducer allowance"));
                    continue;
                }
            } else {
                first_bore = Some(bore);
            }
            let resolved_pair = member_pairs.map(|pairs| pairs.get(&pipe.element_id));
            if resolved_pair == Some(None) {
                problem(
                    diagnostics,
                    "LOAD_STATE_MEMBER_MATERIAL_MISSING",
                    &[&case.id, id, &pipe.element_id],
                    "the resolved case does not supply this pressure member's selected E/nu pair",
                );
                continue;
            }
            let Some(material_input) = material_map.get(authored.material.as_str()) else {
                problem(
                    diagnostics,
                    "EXACT_PRESSURE_MATERIAL_MISSING",
                    &[&case.id, id, &authored.material],
                    "the selected material list does not cover a pressure member",
                );
                continue;
            };
            let material = if let Some(Some(&pair)) = resolved_pair {
                pair
            } else {
            let Some(nu) = &material_input.poisson_ratio else {
                problem(
                    diagnostics,
                    "EXACT_PRESSURE_POISSON_RATIO_REQUIRED",
                    &[&case.id, &authored.material],
                    "selected exact material requires explicit Poisson ratio",
                );
                continue;
            };
            if material_input.constitutive_basis.as_deref() != Some(MATERIAL_BASIS)
                || material_input.elastic_modulus.unit != "Pa"
                || nu.unit != "1"
            {
                problem(diagnostics, "EXACT_PRESSURE_MATERIAL_BASIS_REQUIRED", &[&case.id, &authored.material],
                    "region assembly requires a normalized common homogeneous_isotropic_E_nu_v1 material basis (E in Pa, nu in 1)");
                continue;
            }
            match IsotropicENu::new(material_input.elastic_modulus.value, nu.value) {
                Ok(value) => value,
                Err(error) => {
                    problem(
                        diagnostics,
                        "EXACT_PRESSURE_MATERIAL_INVALID",
                        &[&case.id, &authored.material],
                        format!("selected E/nu pair is invalid: {error:?}"),
                    );
                    continue;
                }
            }
            };
            let thermal_consumed = member_pairs.is_none() && case.primitive_loads.iter().any(|load| {
                load.category == "thermal"
                    && is_temperature_change_dimension(&load.dimension)
                    && matches!(&load.target, LoadTargetInput::Element { pipe: target } if target == &pipe.element_id)
            });
            let alpha = thermal_consumed
                .then(|| material_input.thermal_expansion_coefficient.as_ref())
                .flatten();
            if thermal_consumed && alpha.map_or(true, |quantity| !quantity.value.is_finite()) {
                problem(diagnostics, "THERMAL_EXPANSION_INPUT_MISSING", &[&case.id, &authored.material, &pipe.element_id],
                    "thermal pressure-region composition requires finite alpha from the same selected material basis; absence is not zero");
                continue;
            }
            // D-5: the Poisson pair and caps on the pressure bore; each
            // basis's own surface stresses must be representable. RT-L2: a case
            // that does not include pressure elongation carries the κ = 1 pair
            // ±pAi, the exact negation of the cap pair (the cap pair −c alone).
            let loads = if elongation_included {
                sections
                    .poisson_eigenload_pair(material, pressure)
                    .and_then(|eigen| sections.cap_pair(pressure).map(|caps| (eigen, caps)))
            } else {
                sections.cap_pair(pressure).map(|caps| ([-caps[0], -caps[1]], caps))
            }
                .and_then(|pairs| {
                    for basis in SectionBasis::BOTH {
                        sections.surface_stresses(basis, pressure)?;
                    }
                    Ok(pairs)
                });
            let (eigen, caps) = match loads {
                Ok(pairs) => pairs,
                Err(error) => {
                    problem(
                        diagnostics,
                        "EXACT_PRESSURE_OUTPUT_UNREPRESENTABLE",
                        &[&case.id, id, &pipe.element_id],
                        format!("pressure load or surface stress cannot be represented: {error:?}"),
                    );
                    continue;
                }
            };
            let direction = match pipe
                .frame_element()
                .map_err(|error| error.to_string())
                .and_then(|frame| frame.orientation().map_err(|error| error.to_string()))
            {
                Ok(orientation) => orientation.local_axes[0],
                Err(error) => {
                    problem(
                        diagnostics,
                        "PRESSURE_REGION_GEOMETRY_INVALID",
                        &[&case.id, id, &pipe.element_id],
                        error.to_string(),
                    );
                    continue;
                }
            };
            // T4-U2: a realized arc in a v3 region (bends never reach here
            // under v2: the seam refuses them). Its end directions are the
            // arc's end tangents; a straight member's are its local x.
            let arc_build = super::realized_arc(built, step.pipe_index);
            let arc = match arc_build {
                None => None,
                Some(bend) => match (
                    bend.macro_element.end_tangents(),
                    // RT-L2: no free pressure strain on the arc when not included.
                    if elongation_included { sections.arc_pressure_strain(material, pressure) } else { Ok(0.0) },
                ) {
                    (Ok(tangents), Ok(strain)) => Some(ArcPressure { tangents, strain }),
                    (Err(_), _) => {
                        problem(diagnostics, "PRESSURE_REGION_GEOMETRY_INVALID", &[&case.id, id, &pipe.element_id],
                            "the realized bend's end tangents cannot be formed from its chord, radius and y_reference");
                        continue;
                    }
                    (_, Err(_)) => {
                        problem(diagnostics, "EXACT_PRESSURE_OUTPUT_UNREPRESENTABLE", &[&case.id, id, &pipe.element_id],
                            "the realized bend's pressure strain (1-2nu)pAi/(E As) cannot be represented");
                        continue;
                    }
                },
            };
            let end_directions = arc.map_or([direction, direction], |arc| arc.tangents);
            let mut member_geometry = super::exact_section_evidence(&pipe.element_id, sections);
            member_geometry["traversal_forward"] = json!(step.forward);
            if let Some(arc) = &arc {
                super::mark_realized_arc(&mut member_geometry);
                member_geometry["arc_end_tangents_global"] = json!(arc.tangents);
                // T4-U4b (§2.5): R, an operand of the toroidal hoop rows.
                member_geometry["bend_radius_m"] = json!(arc_build.expect("a realized arc").bend_radius);
            }
            geometry.push(member_geometry);
            material_evidence.push(json!({"pipe_id":pipe.element_id,"material_id":material_input.id,
                "E_pa":material.elastic_modulus_pa(),"nu":material.poisson_ratio(),"G_pa":material.shear_modulus_pa(),
                "constitutive_basis":MATERIAL_BASIS,"temperature_basis":if member_pairs.is_some() { json!("resolved_member_state") } else { temperature_basis(case) },"provenance":material_input.provenance,
                "thermal_consumed":thermal_consumed,"alpha_per_kelvin":alpha.map(|quantity|quantity.value)}));
            match &arc {
                None => load_evidence.push(json!({"pipe_id":pipe.element_id,"eigenload_pair_local_n":eigen,
                    "mathematical_cap_pair_local_n":caps,"local_x_global":direction,"thermal_included":false})),
                Some(arc) => load_evidence.push(json!({"pipe_id":pipe.element_id,
                    "bend_term":"K_b*u_free(eps_p)-c_b","arc_pressure_strain":arc.strain,
                    "arc_pressure_strain_definition":"(1-2nu)pAi/(E As)",
                    "mathematical_cap_pair_local_n":caps,"arc_end_tangents_global":arc.tangents,
                    "bend_cap_pair_removed_global_n":[arc.tangents[0].map(|v| -v * caps[0]), arc.tangents[1].map(|v| -v * caps[1])],
                    "thermal_included":false})),
            }
            region_states.push((
                step,
                ExactPressurePipeState {
                    region_id: id.to_string(),
                    sections,
                    pressure,
                    material,
                    eigenload_pair: if arc.is_some() { [0.0, 0.0] } else { eigen },
                    arc,
                    elongation_included,
                },
                caps,
                end_directions,
            ));
        }
        if region_states.len() != traversal.len() || has_blocking(diagnostics) {
            continue;
        }
        let terminals = region.terminals.as_ref()?;
        let mut terminal_evidence = Vec::new();
        for (index, terminal) in terminals.iter().enumerate() {
            let (step, _, caps, directions) = if index == 0 {
                &region_states[0]
            } else {
                region_states.last()?
            };
            let node = if index == 0 {
                step.start_node
            } else {
                step.end_node
            };
            let pipe = &built.pipes[step.pipe_index];
            let local_slot = if node == pipe.node_i.index { 0 } else { 1 };
            let cap_global = directions[local_slot].map(|value| value * caps[local_slot]);
            let transfers = terminal.closure_transfer.as_deref() == Some("transfers_to_wall");
            let transferred = if transfers { cap_global } else { [0.0; 3] };
            for axis in 0..3 {
                cap_terms[node * DOF_PER_NODE + axis].push(transferred[axis]);
            }
            terminal_evidence.push(
                json!({"node_ref":terminal.node_ref,"closure_transfer":terminal.closure_transfer,
                "provenance":terminal.provenance,"closure_pressure_load_global_n":cap_global,
                "pipe_cap_transfer_global_n":transferred,"remote_closure_support_reaction_global_n":
                    if transfers { Value::Null } else { json!(cap_global.map(|value| -value)) },
                "remote_closure_excluded_from_pipe_solve":!transfers}),
            );
        }
        // T4-U2 (H-2): at each bend-adjacent junction the remainder
        // +pAi(t_in - t_out), in traversal order. Each direction's term is
        // keyed with the state of the member it belongs to, so the arc's own
        // tangent term cancels its -c_b term exactly (same key, coefficients
        // +1 and -1): an admitted kink is carried exactly, never snapped.
        let mut junction_evidence = Vec::new();
        let mut chord_ends = HashSet::new();
        for junction in &junctions {
            if region_states[junction.before].1.arc.is_none() && region_states[junction.after].1.arc.is_none() {
                for index in [junction.before, junction.after] {
                    let (step, _, caps, directions) = &region_states[index];
                    chord_ends.insert((step.pipe_index, junction.node));
                    let slot = usize::from(junction.node == built.pipes[step.pipe_index].node_j.index);
                    for axis in 0..3 {
                        cap_terms[junction.node * DOF_PER_NODE + axis].push(directions[slot][axis] * caps[slot]);
                    }
                }
                continue;
            }
            for (traversal_index, t, coefficient) in
                [(junction.before, junction.t_in, 1.0), (junction.after, junction.t_out, -1.0)]
            {
                let (step, state, _, _) = &region_states[traversal_index];
                let pipe = &built.pipes[step.pipe_index];
                let source_zero = source_zero_axes(built, step.pipe_index);
                for axis in 0..3 {
                    add_factor_term(
                        &mut factor_groups,
                        junction.node * DOF_PER_NODE + axis,
                        state,
                        t[axis],
                        source_zero[axis],
                        coefficient,
                        id,
                        &pipe.element_id,
                        "kink_remainder",
                    );
                }
            }
            junction_evidence.push(json!({"node_ref":model.nodes[junction.node].id,
                "pipe_in":built.pipes[region_states[junction.before].0.pipe_index].element_id,
                "pipe_out":built.pipes[region_states[junction.after].0.pipe_index].element_id,
                "t_in_global":junction.t_in,"t_out_global":junction.t_out,"theta_rad":junction.theta}));
        }
        let has_arc = region_states.iter().any(|(_, state, _, _)| state.arc.is_some());
        for (step, state, _, directions) in region_states {
            let pipe = &built.pipes[step.pipe_index];
            let source_zero = source_zero_axes(built, step.pipe_index);
            for (end, node) in [pipe.node_i.index, pipe.node_j.index]
                .into_iter()
                .enumerate()
            {
                let direction = directions[end];
                for axis in 0..3 {
                    let sign = if end == 0 { 1.0 } else { -1.0 };
                    if state.arc.is_none() {
                        eigen_terms[node * DOF_PER_NODE + axis]
                            .push(direction[axis] * state.eigenload_pair[end]);
                        add_factor_term(
                            &mut factor_groups,
                            node * DOF_PER_NODE + axis,
                            &state,
                            direction[axis],
                            source_zero[axis],
                            // RT-L2: κ = 2ν when the case includes pressure
                            // elongation (today's expression), else κ = 1.
                            if state.elongation_included { sign * 2.0 * state.material.poisson_ratio() } else { sign },
                            id,
                            &pipe.element_id,
                            "poisson_eigen",
                        );
                    } else {
                        // -c_b: +pAi t_i at node i, -pAi t_j at node j (H-2).
                        add_factor_term(
                            &mut factor_groups,
                            node * DOF_PER_NODE + axis,
                            &state,
                            direction[axis],
                            source_zero[axis],
                            sign,
                            id,
                            &pipe.element_id,
                            "bend_cap_removed",
                        );
                    }
                    let node_ref = &model.nodes[node].id;
                    if chord_ends.contains(&(step.pipe_index, node)) || terminals.iter().any(|terminal| {
                        terminal.node_ref.as_ref() == Some(node_ref)
                            && terminal.closure_transfer.as_deref() == Some("transfers_to_wall")
                    }) {
                        add_factor_term(
                            &mut factor_groups,
                            node * DOF_PER_NODE + axis,
                            &state,
                            direction[axis],
                            source_zero[axis],
                            -sign,
                            id,
                            &pipe.element_id,
                            "terminal_cap",
                        );
                    }
                }
            }
            if output.pipe_states.insert(step.pipe_index, state).is_some() {
                problem(
                    diagnostics,
                    "PRESSURE_REGION_PIPE_OVERLAP",
                    &[&case.id, id, &pipe.element_id],
                    "multiple pressure regions own the same built pipe",
                );
            }
        }
        let contract = model.pressure_contract.as_ref().and_then(|contract| ExactContract::from_declared(contract.version.as_deref(), contract.mode.as_deref())).expect("classified exact pressure contract");
        output.evidence.push(json!({"region_id":id,"load_case_id":case.id,"profile_version":contract.version(),
            "profile_mode":contract.mode(),"member_pipe_ids":traversal.iter().map(|step| built.pipes[step.pipe_index].element_id.as_str()).collect::<Vec<_>>(),
            "terminals":terminal_evidence,"pressure_basis":PRESSURE_BASIS,"p_pa":pressure.pressure_pa(),"geometry":geometry,
            "materials":material_evidence,"applied_loads":load_evidence,"provenance":region.provenance,
            "approximation":"long_straight_annulus_small_strain_v2","external_pressure_increment_pa":0.0,
            "pressure_elongation":pressure_elongation_token(elongation_included),
            "geometry_representation_guard":{"epsilon_multiplier":64,"meaning":"arithmetic_representation_only"}}));
        if has_arc {
            // T4-U2: only a region with a realized arc carries these keys, so
            // a straight-only region's evidence is unchanged (SP-1).
            let evidence = output.evidence.last_mut().expect("pushed above");
            evidence["approximation"] = json!("straight_lame_annulus_and_realized_arc_member_term_h2_small_strain_v3");
            evidence["tangency_tolerance_rad"] = json!(super::TANGENCY_TOLERANCE_RAD);
            evidence["tangency_rule"] = json!(ARC_TANGENCY_RULE);
            evidence["bend_adjacent_junctions"] = json!(junction_evidence);
            // T4-U4b (§2.5): the two arc definitions and what each neglects.
            evidence["arc_stress_definitions"] = super::u4b_rows::arc_stress_definitions();
        }
        add_joint_terms(model, built, case, region, pressure, &mut output, &mut factor_groups, diagnostics);
    }
    for dof in 0..output.cap_loads.len() {
        match (
            crate::pressure_sum::exact_sum(cap_terms[dof].iter().copied()),
            crate::pressure_sum::exact_sum(eigen_terms[dof].iter().copied()),
        ) {
            (Ok(cap), Ok(eigen)) => {
                output.cap_loads[dof] = cap;
                output.eigenloads[dof] = eigen;
            }
            _ => problem(
                diagnostics,
                "PRESSURE_LEDGER_SUM_UNREPRESENTABLE",
                &[&case.id],
                "rounded observational cap/eigen ledger sum is not representable",
            ),
        }
    }
    finish_source_groups(model, built, case, &mut output, factor_groups, diagnostics);
    if output
        .eigenloads
        .iter()
        .chain(&output.cap_loads)
        .any(|value| !value.is_finite())
    {
        problem(
            diagnostics,
            "EXACT_PRESSURE_OUTPUT_UNREPRESENTABLE",
            &[&case.id],
            "assembled pressure load vector contains a nonfinite sum",
        );
    }
    if has_blocking(diagnostics) {
        None
    } else {
        Some(output)
    }
}

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum FactorArea { Bore(u64, u64), Joint(u64) }
type FactorKey = (usize, u64, FactorArea, u64);
struct FactorGroup {
    geometry: Option<ExactSectionBases>,
    pressure: InternalDifferentialPressure,
    direction: f64,
    terms: Vec<(f64, String, String, &'static str)>,
}

fn add_joint_terms(
    model: &PreviewModel,
    built: &BuiltModel,
    case: &PreviewLoadCase,
    region: &PressureRegionInput,
    pressure: InternalDifferentialPressure,
    output: &mut ExactPressureCase,
    groups: &mut BTreeMap<FactorKey, FactorGroup>,
    diagnostics: &mut Vec<Diagnostic>,
) {
    let Some(ids) = region.member_connector_ids.as_ref().filter(|ids| !ids.is_empty()) else { return; };
    let region_id = region.id.as_deref().expect("classified region");
    let mut edges = Vec::new();
    for id in ids {
        let Some(index) = built.connector_records.iter().position(|record| &record.component_id == id) else {
            problem(diagnostics, super::joint::PRESSURE_INTERFACE_UNRESOLVED, &[&case.id, region_id, id], "listed joint was not built");
            continue;
        };
        let connector = &built.connectors[index];
        let Some(area) = built.connector_records[index].pressure.as_ref() else {
            problem(diagnostics, super::joint::PRESSURE_INTERFACE_UNRESOLVED, &[&case.id, region_id, id], "listed joint has no effective-area law");
            continue;
        };
        let mut faces = Vec::new();
        for node in [connector.node_i().index, connector.node_j().index] {
            let face = output.pipe_states.iter().filter(|(index, state)| {
                let pipe = &built.pipes[**index];
                state.region_id == region_id && state.arc.is_none() && [pipe.node_i.index, pipe.node_j.index].contains(&node)
            }).map(|(index, _)| *index).collect::<Vec<_>>();
            if face.len() != 1 { break; }
            faces.push(face[0]);
        }
        if faces.len() != 2 {
            problem(diagnostics, super::joint::PRESSURE_INTERFACE_UNRESOLVED, &[&case.id, region_id, id], "each joint face needs exactly one built straight pressure member");
            continue;
        }
        let pe = pressure.pressure_pa() * area.effective_area;
        if !pe.is_finite() {
            problem(diagnostics, "EXACT_PRESSURE_OUTPUT_UNREPRESENTABLE", &[&case.id, region_id, id], "joint pressure force is not representable");
            continue;
        }
        let mut pair = [[0.0; 3]; 2];
        let mut differences = [0.0; 2];
        let mut bore = [0.0; 2];
        for (end, node) in [connector.node_i().index, connector.node_j().index].into_iter().enumerate() {
            let sign = if end == 0 { -1.0 } else { 1.0 };
            let face_index = faces[end];
            let pipe = &built.pipes[face_index];
            let state = &output.pipe_states[&face_index];
            let direction = pipe.frame_element().expect("classified face frame").orientation().expect("classified face orientation").local_axes[0];
            let face_sign = if node == pipe.node_i.index { -1.0 } else { 1.0 };
            let source_zero = source_zero_axes(built, face_index);
            bore[end] = state.sections.pressure_bore_area_m2();
            let cap = state.sections.pressure_group_value(pressure, 1.0, 1.0).expect("validated face cap");
            differences[end] = crate::pressure_sum::exact_sum([pe, -cap]).expect("finite area difference");
            for axis in 0..3 {
                let dof = node * DOF_PER_NODE + axis;
                let d = connector.axes()[axis][0];
                // Authored zero only. A nonzero source whose fold is zero
                // retains the complete source and its closure identity.
                if d != 0.0 {
                    groups.entry((dof, pressure.pressure_pa().to_bits(), FactorArea::Joint(area.effective_area.to_bits()), d.abs().to_bits()))
                        .or_insert_with(|| FactorGroup { geometry: None, pressure, direction: d.abs(), terms: Vec::new() })
                        .terms.push((sign * if d.is_sign_negative() { -1.0 } else { 1.0 }, region_id.into(), id.clone(), "joint_effective_area"));
                }
                add_factor_term(groups, dof, state, direction[axis], source_zero[axis], face_sign, region_id, &pipe.element_id, "joint_face_cap");
                pair[end][axis] = crate::pressure_sum::exact_sum([sign * pe * d, face_sign * cap * direction[axis]]).expect("finite attachment pair");
            }
        }
        output.joint_pressures.insert(id.clone(), pressure.pressure_pa());
        edges.push(json!({"connector_id":id,"node_i_ref":model.nodes[connector.node_i().index].id,"node_j_ref":model.nodes[connector.node_j().index].id,
            "face_i_pipe_id":built.pipes[faces[0]].element_id,"face_j_pipe_id":built.pipes[faces[1]].element_id,"p_pa":pressure.pressure_pa(),
            "effective_area_m2":area.effective_area,"face_bore_area_m2":bore,"joint_pressure_force_n":pe,"area_difference_force_n":differences,
            "attachment_pair_global_n":pair,"representation":"B: p(Ae - Ai) at the attachments; joint_effective_area + joint_face_cap"}));
    }
    let evidence = output.evidence.last_mut().expect("region evidence");
    evidence["member_connector_ids"] = json!(ids);
    evidence["joint_edges"] = json!(edges);
    evidence["approximation"] = json!(if evidence.get("bend_adjacent_junctions").is_some() {
        "straight_lame_annulus_realized_arc_and_joint_area_difference_h2_small_strain_v3"
    } else { "straight_lame_annulus_and_joint_area_difference_h2_small_strain_v3" });
}
/// The global axes on which a member's direction component is source-known
/// exactly zero: its chord has a zero component there and, on a realized
/// arc, so has its y_reference. Then the component's p re-formation
/// (`PressureOperand`, from the same chord, radius and y_reference) is exactly
/// zero with a zero enclosure radius. Any other component is formed, and
/// DEL-04-01 `kd5-member-relative-bound.md` section 1 ("One ε") forbids
/// omitting it because its binary64 fold is zero: such a summand keeps its
/// zero-valued group and its closure operand, so the ordinary force bits are
/// unchanged and the formed load enters the closed residual.
fn source_zero_axes(built: &BuiltModel, pipe_index: usize) -> [bool; 3] {
    let zero = |xi: [f64; 3], xj: [f64; 3], yr: Option<[f64; 3]>| {
        [0, 1, 2].map(|k| xi[k] == xj[k] && yr.map_or(true, |yr| yr[k] == 0.0))
    };
    match built
        .curved_bend_elements
        .iter()
        .find(|bend| bend.pipe_index == pipe_index)
    {
        Some(bend) => {
            let m = &bend.macro_element;
            zero(m.node_i.coordinates, m.node_j.coordinates, Some(m.y_reference))
        }
        None => built.pipes[pipe_index]
            .frame_element()
            .map_or([false; 3], |frame| zero(frame.node_i.coordinates, frame.node_j.coordinates, None)),
    }
}
#[allow(clippy::too_many_arguments)]
fn add_factor_term(
    groups: &mut BTreeMap<FactorKey, FactorGroup>,
    dof: usize,
    state: &ExactPressurePipeState,
    direction: f64,
    source_zero: bool,
    coefficient: f64,
    region: &str,
    pipe: &str,
    kind: &'static str,
) {
    if source_zero && direction == 0.0 {
        return;
    } // Only a source-known zero is omitted (K-D5 "One ε"); a formed component whose binary64 fold is zero is kept.
    let (hi, lo) = state.sections.source_bore_key();
    let magnitude = direction.abs();
    let key = (
        dof,
        state.pressure.pressure_pa().to_bits(),
        FactorArea::Bore(hi, lo),
        magnitude.to_bits(),
    );
    groups
        .entry(key)
        .or_insert_with(|| FactorGroup {
            geometry: Some(state.sections),
            pressure: state.pressure,
            direction: magnitude,
            terms: Vec::new(),
        })
        .terms
        .push((
            if direction.is_sign_negative() {
                -coefficient
            } else {
                coefficient
            },
            region.to_string(),
            pipe.to_string(),
            kind,
        ));
}
/// K-D5's load closure (DEL-04-01 `kd5-member-relative-bound.md` section 1,
/// "T4-U2 pressure operand groups"): one `PressureOperand` per factor-group
/// summand, bound to its own pipe, coefficient and direction, from the
/// producer's enumeration of the group (never from the supplied primitives).
///
/// - A straight member's summand (`poisson_eigen`, `terminal_cap`,
///   `kink_remainder`) acts along its chord (local x).
/// - A realized arc's summand (`bend_cap_removed`, `terminal_cap`,
///   `kink_remainder`) acts along its end tangent at the group's node,
///   formed at p from the arc's chord, radius and y_reference as K_int,arc is
///   (T4-U2 H-2: c_b and the remainders lie along the end tangents).
///
/// The coefficient's sign is the summand's signed contribution relative to
/// the binary64 direction the producer used; its magnitude is 1 for caps and
/// remainders and 2|nu| for the straight Poisson pair (1, a constant, in a case
/// that does not include pressure elongation: RT-L2), so the re-formed value
/// is p*pi*r_i^2 times the summand's signed coefficient times the direction.
fn closure_source(
    built: &BuiltModel,
    output: &ExactPressureCase,
    dof: usize,
    term: &(f64, String, String, &'static str),
) -> (String, open_pipe_stress_frame_kernel::structural::LoadFormula) {
    use open_pipe_stress_frame_kernel::structural::{
        LoadFormula, PressureCoefficient, PressureDirection, PressureGeometry,
    };
    if term.3 == "joint_effective_area" {
        let index = built.connector_records.iter().position(|record| record.component_id == term.2).expect("classified joint pressure source");
        let connector = &built.connectors[index];
        let model = built.connector_records[index].pressure.as_ref().expect("classified joint area");
        let axis = dof % DOF_PER_NODE;
        let end = usize::from(dof / DOF_PER_NODE == connector.node_j().index);
        let direction = connector.axes()[axis][0];
        let sign = if term.0.is_sign_negative() == direction.is_sign_negative() { 1.0 } else { -1.0 };
        // The case's owning region is the sole pressure authority.
        let pressure = output.evidence.iter().find(|region| region["region_id"] == term.1).and_then(|region| region["p_pa"].as_f64()).expect("joint pressure region");
        return (format!("{}:{}:{}", term.1, term.2, term.3), LoadFormula::JointEffectiveArea {
            connector: connector.clone(), end, pressure, effective_area: model.effective_area, axis, sign,
        });
    }
    let pipe_index = built
        .pipes
        .iter()
        .position(|pipe| pipe.element_id == term.2)
        .expect("pressure source pipe");
    let pipe = &built.pipes[pipe_index];
    let state = &output.pipe_states[&pipe_index];
    let axis = dof % DOF_PER_NODE;
    let (geometry, direction, binary64) = match (
        state.arc,
        built
            .curved_bend_elements
            .iter()
            .find(|bend| bend.pipe_index == pipe_index),
    ) {
        (Some(arc), Some(bend)) => {
            let end_j = dof / DOF_PER_NODE == pipe.node_j.index;
            (
                PressureGeometry::Curved { arc: super::curved_formation_of(bend) },
                PressureDirection::Tangent { end_j, axis },
                arc.tangents[usize::from(end_j)][axis],
            )
        }
        _ => {
            let frame = pipe.frame_element().expect("validated pressure frame");
            let direction = frame.orientation().expect("validated orientation").local_axes[0][axis];
            (PressureGeometry::Straight { frame }, PressureDirection::Chord { axis }, direction)
        }
    };
    let sign = if term.0.is_sign_negative() == binary64.is_sign_negative() { 1.0 } else { -1.0 };
    // RT-L2: a case without pressure elongation forms κ = 1 as a constant.
    let coefficient = if term.3 == "poisson_eigen" && state.elongation_included {
        PressureCoefficient::Poisson {
            poisson_ratio: state.material.poisson_ratio(),
            sign: sign * 2.0 * if state.material.poisson_ratio().is_sign_negative() { -1.0 } else { 1.0 },
        }
    } else {
        PressureCoefficient::Constant(sign)
    };
    // T4-U8 (DEL-05-03 Design §4 item 2): a straight operand's identity begins
    // with its member's identity (`member:{len}:{pipe}:`), so K-D5 binds its
    // frame to that member's formation-source frame; an arc operand keeps its
    // region-first identity.
    let identity = match geometry {
        PressureGeometry::Straight { .. } => format!("{}{}:{}", super::member_prefix(&term.2), term.1, term.3),
        _ => format!("{}:{}:{}", term.1, term.2, term.3),
    };
    (
        identity,
        LoadFormula::PressureOperand {
            geometry,
            pressure: state.pressure.pressure_pa(),
            // D-5: Ai on the pressure bore, D/2 - t_r.
            outer_diameter: state.sections.outside_diameter_m(),
            wall_thickness: state.sections.pressure_wall_m(),
            coefficient,
            direction,
        },
    )
}
fn finish_source_groups(
    model: &PreviewModel,
    built: &BuiltModel,
    case: &PreviewLoadCase,
    output: &mut ExactPressureCase,
    groups: BTreeMap<FactorKey, FactorGroup>,
    diagnostics: &mut Vec<Diagnostic>,
) {
    let mut by_dof = vec![Vec::new(); output.assembled_loads.len()];
    let mut evidence = Vec::new();
    // Borrowed: the cancellation exception below reads the groups after this
    // loop, and only when the original screen fails.
    for (&(dof, pbits, area, _), group) in &groups {
        let coefficient =
            match crate::pressure_sum::exact_sum(group.terms.iter().map(|term| term.0)) {
                Ok(value) => value,
                Err(error) => {
                    problem(
                        diagnostics,
                        "PRESSURE_ASSEMBLY_COEFFICIENT_UNREPRESENTABLE",
                        &[&case.id],
                        format!("source coefficient sum cannot be represented: {error:?}"),
                    );
                    continue;
                }
            };
        let formed = match area {
            FactorArea::Bore(..) => group.geometry.expect("bore geometry").pressure_group_value(group.pressure, coefficient, group.direction),
            FactorArea::Joint(bits) => {
                use super::pressure_exact::{Scaled, ExactPressureError};
                let value = Scaled::from_f64(group.pressure.pressure_pa()).mul(Scaled::from_f64(f64::from_bits(bits))).mul(Scaled::from_f64(coefficient)).mul(Scaled::from_f64(group.direction)).to_f64();
                if value.is_finite() { Ok(value) } else { Err(ExactPressureError::NonRepresentableLoad) }
            }
        };
        let value = match formed {
                Ok(value) => value,
                Err(error) => {
                    problem(
                        diagnostics,
                        "PRESSURE_ASSEMBLY_SOURCE_UNREPRESENTABLE",
                        &[&case.id],
                        format!("source-group pressure load cannot be represented: {error:?}"),
                    );
                    continue;
                }
            };
        by_dof[dof].push(value);
        let source = group
            .terms
            .first()
            .map_or_else(|| case.id.clone(), |term| term.1.clone());
        // Enumerate every original source constituent. This list is independent
        // of the primitive vector attached later by the ledger producer.
        let sources = group.terms.iter().map(|term| closure_source(built, output, dof, term)).collect();
        output.closure_sources.push(sources);
        output.assembled_operands.push((dof, value, source));
        let bound = if matches!(area, FactorArea::Joint(_)) && value == 0.0
            && group.pressure.pressure_pa() != 0.0 && coefficient != 0.0 && group.direction != 0.0
        {
            // A nonzero authored product may underflow at its final binary64
            // fold. Retain its source and one absolute subnormal reserve.
            f64::from_bits(1)
        } else { super::exact_pressure_operand_bound(value) };
        output.assembled_operand_bounds.push(bound);
        // The published groups observe the binary64 RHS. A formed group whose
        // binary64 direction folds to zero (K-D5 "One ε") adds exactly zero
        // to it: it stays a formed ledger term with its closure operands
        // above, and the observation lists, as before, only groups with a
        // nonzero binary64 direction (the reader's RHS_DIRECTION).
        if group.direction == 0.0 {
            continue;
        }
        let mut group_evidence = json!({"node_ref":model.nodes[dof/DOF_PER_NODE].id,"component":(["Fx","Fy","Fz"][dof%DOF_PER_NODE]),
            "pressure_bits":format!("{pbits:016x}"),
            "direction_component_magnitude":group.direction,"coefficient_sum":coefficient,"assembled_force_n":value,
            "terms":group.terms.iter().map(|term| {
                let mut evidence = json!({"coefficient":term.0,"region_id":term.1,"kind":term.3});
                evidence[if term.3 == "joint_effective_area" { "connector_id" } else { "pipe_id" }] = json!(term.2);
                evidence
            }).collect::<Vec<_>>()});
        match area {
            FactorArea::Bore(hi, lo) => {
                group_evidence["source_inner_radius_hi_bits"] = json!(format!("{hi:016x}"));
                group_evidence["source_inner_radius_lo_bits"] = json!(format!("{lo:016x}"));
            }
            FactorArea::Joint(bits) => group_evidence["effective_area_bits"] = json!(format!("{bits:016x}")),
        }
        evidence.push(group_evidence);
    }
    for (dof, values) in by_dof.iter().enumerate() {
        match crate::pressure_sum::exact_sum(values.iter().copied()) {
            Ok(total) => output.assembled_loads[dof] = total,
            Err(_) => problem(
                diagnostics,
                "PRESSURE_ASSEMBLY_SOURCE_UNREPRESENTABLE",
                &[&case.id],
                "pressure source group sum cannot be represented",
            ),
        }
    }
    let max_rhs = output
        .assembled_loads
        .iter()
        .enumerate()
        .filter(|(dof, _)| dof % DOF_PER_NODE < 3)
        .fold(0.0_f64, |m, (_, v)| m.max(v.abs()));
    // Normalize each positive magnitude first: an overflowing unnormalized sum
    // must not manufacture a failure when the screening ratio is representable.
    let mut maximum_ratio = 0.0_f64;
    for values in &by_dof {
        if max_rhs == 0.0 {
            if values.iter().any(|v| *v != 0.0) {
                maximum_ratio = f64::INFINITY;
                break;
            }
        } else {
            match crate::pressure_sum::exact_sum(values.iter().map(|v| v.abs() / max_rhs)) {
                Ok(ratio) => maximum_ratio = maximum_ratio.max(ratio),
                Err(_) => {
                    maximum_ratio = f64::INFINITY;
                    break;
                }
            }
        }
    }
    let screen = 32.0 * f64::EPSILON * maximum_ratio;
    // The original screen stays as it is. Only when it fails, and only for a
    // case of the structural family below, is the case admitted, after the
    // consistency check of `cap_remainder_record`; the case is then solved
    // with the formed load, not with a zeroed RHS, so the published groups
    // still sum to the assembled load.
    let mut exception = None;
    if !screen.is_finite() || screen > 1e-9 {
        match cancellation_exception(model, built, case, output, &groups) {
            Some(admitted) => exception = Some(admitted),
            None => problem(diagnostics,"PRESSURE_ASSEMBLY_CANCELLATION_UNRESOLVED",&[&case.id],"different source factors strongly cancel beyond the bounded pressure-RHS screening domain; no source-accuracy or Current result is inferred from a small residual of rounded loads"),
        }
    }
    // Nothing below reads the groups: they go before the assembly evidence is formed.
    drop(groups);
    output.assembly_evidence = json!({"method":"source_factor_grouped_pressure_rhs_v1","load_case_id":case.id,
        "node_order":model.nodes.iter().map(|node|&node.id).collect::<Vec<_>>(),"dof_order":["Fx","Fy","Fz","Mx","My","Mz"],
        "assembled_pressure_rhs_global":output.assembled_loads,"groups":evidence,"rounded_cap_and_eigen_ledgers_are_observational":true,
        "rounded_cap_rhs_global":output.cap_loads,"rounded_poisson_rhs_global":output.eigenloads,"dof_units":["N","N","N","N*m","N*m","N*m"],
        "cancellation_screen":if screen.is_finite(){Some(screen)}else{None},"screen_limit":1e-9,"screen_roundoff_multiplier":32,
        "screen_is_not_numerical_qualification":true});
    if let Some((record, (_, interior))) = exception {
        #[cfg(test)]
        exception_probe::admitted();
        cap_remainder_warning(model, case, &interior, &record, diagnostics);
        output.assembly_evidence["cancellation_screen_exception"] = record;
    }
    // RT-L2: a case with pressure regions states
    // whether it includes pressure elongation; a pressure-free case is unchanged.
    if case.pressure_regions.as_ref().is_some_and(|regions| !regions.is_empty()) {
        output.assembly_evidence["pressure_elongation"] =
            json!(pressure_elongation_token(model.pressure_elongation_included(&case.id)));
    }
}

/// The fixed token naming the family a cancellation-screen exception is
/// admitted for (`cancellation_screen_exception.basis`): interior cap pairs
/// of straight regions without pressure elongation, whose formed load, the
/// remainder of adjacent members' cap loads, is retained.
pub(crate) const CANCELLATION_EXCEPTION_BASIS: &str = "straight_region_interior_cap_pairs_cap_remainder_retained";

/// DEL-04-07 (REQ-009's scope, the cancellation screen): the warning every case
/// admitted under the screen's exception carries, whatever its standing. Its
/// references are the case, the region and the node the exception record names.
pub(crate) const CAP_REMAINDER_WARNING_CODE: &str = "PRESSURE_REGION_CAP_REMAINDER_RETAINED";
/// The warning's fixed opening, its first four sentences. The whole message
/// is this followed by one sentence formed from the exception record
/// ([`cap_remainder_warning_message`]).
pub(crate) const CAP_REMAINDER_WARNING_MESSAGE: &str = "At interior nodes of this case's pressure regions the cap loads of adjacent members are formed separately and need not cancel exactly in this model. The remainder comes from small differences in bore or alignment within each region's representation limits, from the rounding of each member's direction and bore area, or both. The solver retains it as a pressure load. The exception to the pressure cancellation screen that admitted this case does not establish that its effect is negligible; the case's numerical standing concerns the recorded geometry as computed, not an idealised region in which those loads cancel.";

/// The cancellation-screen exception's work, entered only when the original
/// screen fails: the family's eligibility ([`cancellation_exception_eligible`]),
/// its nodes and the consistency check's record. `None` refuses the case.
fn cancellation_exception(
    model: &PreviewModel,
    built: &BuiltModel,
    case: &PreviewLoadCase,
    output: &ExactPressureCase,
    groups: &BTreeMap<FactorKey, FactorGroup>,
) -> Option<(Value, FamilyNodes)> {
    #[cfg(test)]
    exception_probe::entered();
    let chains = exception_chains(model, built, output)?;
    if !cancellation_exception_eligible(model, built, case, output, &chains, groups) {
        return None;
    }
    let family = family_nodes(model, case, &chains, groups)?;
    let record = cap_remainder_record(model, built, case, output, &family)?;
    Some((record, family))
}

/// Test-only observation, per thread, of the cancellation-screen exception:
/// how many times its work was entered, and how many cases it admitted (an
/// exception record set on the case's assembly evidence), whether or not the
/// case is published afterwards.
#[cfg(test)]
pub(crate) mod exception_probe {
    use std::cell::Cell;
    thread_local! {
        static ENTERED: Cell<usize> = const { Cell::new(0) };
        static ADMITTED: Cell<usize> = const { Cell::new(0) };
    }
    pub(crate) fn entered() {
        ENTERED.with(|count| count.set(count.get() + 1));
    }
    pub(crate) fn admitted() {
        ADMITTED.with(|count| count.set(count.get() + 1));
    }
    /// Resets the count and returns what it was.
    pub(crate) fn take_entered() -> usize {
        ENTERED.with(|count| count.replace(0))
    }
    /// Resets the count and returns what it was.
    pub(crate) fn take_admitted() -> usize {
        ADMITTED.with(|count| count.replace(0))
    }
}

/// Pushes [`CAP_REMAINDER_WARNING_CODE`] for a case whose exception record
/// is being set: the region is the one whose two members meet at the record's node.
fn cap_remainder_warning(
    model: &PreviewModel,
    case: &PreviewLoadCase,
    interior: &[(usize, String, [usize; 2])],
    record: &Value,
    diagnostics: &mut Vec<Diagnostic>,
) {
    let node = record["node_ref"].as_str().unwrap_or_default();
    let force = record["remainder_force_n"].as_f64().unwrap_or(f64::NAN);
    if let Some((_, region, _)) = interior.iter().find(|(index, ..)| model.nodes[*index].id == node) {
        finding(diagnostics, CAP_REMAINDER_WARNING_CODE, "warning", &[&case.id, region, node], cap_remainder_warning_message(&case.id, node, force));
    }
}

/// The warning's whole message for the case `case` whose exception record
/// names `node` and the force `force`: [`CAP_REMAINDER_WARNING_MESSAGE`] and
/// one sentence stating the case, the node at which the retained remainder is
/// largest relative to the pressure force on the bore, that force in newtons,
/// and that it is not a bound on the resulting displacement. The case and the node are
/// written as their ids, as the document holds them (`load_case_id`, the
/// record's `node_ref`), because the report's Diagnostics table shows a
/// message and not its references. The producer writes the force by `{:e}`
/// (`LowerExp` without a precision), as `d[.ddd]e<exponent>` with no `+` and no
/// leading zeros in the exponent (`2.197357159078235e-1`, `0e0`, `5e-324`).
/// The readers do not re-form that text, they parse it and require the value:
/// everything else in the message is re-formed and compared exactly, and the
/// force's text must be in that shape and read back exactly to the record's
/// `remainder_force_n` (result export `cap_remainder_warning_states`; the
/// Python twin `tests/verifiers/pressure_3.py`). At a value halfway between two
/// shortest decimal candidates (2^-25) Rust and Python choose different
/// candidates; both read back to the value and both are accepted.
pub(crate) fn cap_remainder_warning_message(case: &str, node: &str, force: f64) -> String {
    format!("{CAP_REMAINDER_WARNING_MESSAGE} In case {case}, the retained remainder is largest relative to the pressure force on the bore at node {node}, where it is {force:e} N; that force is not a bound on the resulting displacement.")
}

/// DEL-04-07, the consistency check of the cancellation-screen exception.
///
/// What it is. Inside the family of [`cancellation_exception_eligible`] the
/// only formed pressure load is, at each interior node N, the remainder of the
/// cap loads of the two members meeting there: F = p(A2 u2 − A1 u1), with A_k
/// the bore area and u_k the traversal-direction unit vector of member k, each
/// as formed in binary64. The remainder has two possible sources, which the
/// product does not tell apart and either of which can be the whole of it:
/// the bore and alignment differences between the two members that the
/// region's representation guards admit, and the rounding of each member's
/// separately formed direction and bore area (members exactly collinear and of
/// equal bore in the recorded coordinates can still leave a remainder). A
/// region with one member for each straight run has no interior node and so
/// no remainder. The product solves the recorded geometry as computed, with F
/// retained. The check below shows only that the formed |F| is consistent
/// with what the guards and the formation admit together. It
/// is a consistency check on the evidence, not a filter: every case that
/// passed the region guards is expected to pass it, and a case above it means
/// the code or the evidence disagrees with the guards (it is refused with
/// PRESSURE_ASSEMBLY_CANCELLATION_UNRESOLVED). It says nothing about whether
/// the response to F is acceptable or accurate, and does not bound it. The
/// original screen's protection does not operate inside the family; what
/// stands in its place is the structural eligibility, this record, and the
/// standing the product's own integrity checks give the response.
///
/// The guards as implemented (this file).
/// - Equal bore (`PRESSURE_REGION_BORE_MISMATCH`, in the region loop): each
///   member's pressure-bore radius r (binary64 D/2 − t_r) against the first
///   member's in traversal, r_ref: |r_ref − r| ≤ 64ε·max(r_ref, r). The
///   subtraction is exact (Sterbenz) and 64ε·max is exact (a power of two), so
///   the guard holds exactly. It is not pairwise and not on diameter.
/// - Collinearity (`collinear_run`, `PRESSURE_REGION_NONCOLLINEAR`): in a
///   region without a realized arc, one chain from the first listed terminal O
///   to the second E, of span S = |E − O|; for each step's end node P, with
///   x = (P − O)/S, the computed normal part of x against the computed chord
///   direction is at most 64ε, and the computed projections increase strictly
///   along the traversal. It is relative to the span, not per member or pair.
///
/// The bound, with u = ε/2 and A_hi = π·max(r1, r2)². |F| ≤ p|A2 − A1| +
/// pA1|u2 − u1| (F = p[(A2 − A1)u2 + A1(u2 − u1)], |u2| = 1).
/// - Bore term, c_b = 256ε. Both radii are within 64ε·max(r_ref, r_k) of
///   r_ref. If r1 and r2 lie on one side of r_ref, |r1 − r2| ≤ 64ε·r_ref; if
///   on opposite sides, r_ref ≤ r_hi and |r1 − r2| ≤ 2·64ε·r_hi (the first
///   factor of two: both members may differ from the reference, in opposite
///   directions). With r_ref above both, r_ref ≤ r_hi/(1 − 64ε), so in every
///   case |r1 − r2| ≤ 128ε·r_hi. Then |A2 − A1| = π|r2 − r1|(r1 + r2) ≤
///   π·128ε·r_hi·2r_hi = 256ε·A_hi (the second factor of two: the area is
///   quadratic in r).
/// - Alignment term, c_d = 2H with H = 76ε. The guard's computed normal part
///   differs from the true one, |x − (x·ĉ)ĉ| against the exact chord direction
///   ĉ, by at most 20u·|x| + u·h to first order: the chord, the span and the
///   delta are each formed with relative error at most 4u per component
///   (subtraction, correctly rounded norm, division), the three-term
///   projection adds 3u, its product with the direction u, and the final
///   subtraction and norm u each. With |x| ≤ 1 + 64ε, every node's true
///   distance from the chord line is at most (64ε + 10ε)S = 74ε·S; H = 76ε
///   leaves 2ε for every second-order term and for the binary64 evaluation of
///   S/L below (relative error at most 6u). A member's vector is ℓĉ + w with
///   w ⊥ ĉ and |w| ≤ 2H·S (the third factor of two: its two ends may lie on
///   opposite sides of the chord), so ω = |w|/L ≤ c_d·S/L. For ℓ ≥ 0,
///   |u − ĉ| ≤ ω/√(1 − ω²/2) ≤ ω(1 + ω²) while ω ≤ 1/2. A member whose
///   true axial advance is negative (ℓ < 0) despite the strictly increasing
///   computed projections, which carry at most 11u error each, has
///   L² ≤ (22u·S)² + (2H·S)², so ω ≥ 0.997: it falls in the branch ω > 1/2,
///   which takes |u − ĉ| ≤ 2. Then |u2 − u1| ≤ min(2, D1 + D2) with D_k =
///   ω_k(1 + ω_k²) for ω_k ≤ 1/2 and 2 otherwise. A short member enters
///   through S/L: a member of a millionth of the span admits a direction
///   change of about 152ε·10⁶, and the bound grows with it; this is what the
///   collinearity guard admits, since it is not relative to member length.
/// - Formation allowance, c_r = 32ε. Each group value is
///   ±p·fl(fl(π̂·r)·r)·|d̃| with π̂ = binary64 π: the area carries at most 3u
///   (π̂, two products), the product with p and with |d̃| u each, and the
///   formed unit direction d̃ (a chord subtraction and two normalizations)
///   at most 9u per component against the exact unit vector, so each formed
///   term is within 14u of its exact counterpart, componentwise and hence as
///   a vector. The two terms at N give at most 28u·pA_hi = 14ε·pA_hi, and
///   the correctly rounded sum per component adds u·|F|. The binary64
///   evaluation of |F| (correctly rounded), of pA_hi (at most 5u) and of the
///   bound adds at most 8u·(c_b + 2) = 8ε·pA_hi at its largest. 14ε + 8ε
///   rounds up to 32ε. Every product here is homogeneous in p, so the bound
///   holds for any magnitude of p, of either sign (|p| is used; two regions
///   never share an interior node in the family). Where values are
///   subnormal, the roundings are absolute: at most 2^-1075 per group value
///   and per sum, and per product of the bound, so an absolute allowance of
///   8·2^-1074 is added.
///
/// The check: at each interior node, |F| ≤ fl(fl(pA_hi·β) + 8·2^-1074) with
/// β = c_b + min(2, D1 + D2) + c_r and |F| the correctly rounded norm of the
/// assembled translational load there. At a transferring terminal the
/// member's own cap pair shares one group and cancels exactly: the assembled
/// load there must be exactly zero.
///
/// An axis on which one member's term is omitted. Where a member's chord has
/// a zero component (equal source coordinates on that axis), its formed
/// direction component is exactly zero (0 times the rounded reciprocals) and
/// its term there is omitted in grouping; the family admits the other
/// member's term alone on that axis. The omitted term is exactly the zero it
/// stands for, and its exact counterpart is zero too (the exact chord has the
/// same zero component), so it contributes neither load nor formation error:
/// the assembled component there is the other member's term alone, |F| is
/// the norm of the same three components as if the zero were summed, and the
/// derivation above (written for both terms on every axis) holds unchanged,
/// with one term's 14u fewer on that axis.
///
/// A formed zero that is not a source zero. The converse does not hold: a
/// formed direction component of exactly zero does not imply that the two
/// nodes' source coordinates are equal on that axis, because normalisation can
/// underflow a nonzero component to zero (a chord component of 2^-1074 on a
/// member longer than 2 m, whose reciprocal length is below one half). The
/// producer keeps such a term as a formed group of value exactly zero (it is
/// not a source zero, [`source_zero_axes`]); the published groups omit it
/// (its binary64 direction is zero), so a reader sees one member's term alone
/// beside a published zero. Its exact counterpart is p·A·d_k with |d_k| below
/// 2^-1074 to first order (the formed component rounded to zero), so the term
/// lost is below p·A_hi·2^-1074 and the two members together below
/// p·A_hi·2^-1073. That is formation error, inside the formation allowance:
/// the allowance's 32ε covers 22ε of first-order terms, and the 10ε·pA_hi left
/// exceeds p·A_hi·2^-1073 for every p, since both are relative to pA_hi.
/// `core/product_physics/tests/pressure_grouping_limits.rs` admits a run whose
/// interior node is off the axis by the smallest subnormal and reads it.
pub(crate) const BORE_DEPARTURE_RATIO: f64 = 256.0 * f64::EPSILON;
/// c_d of [`BORE_DEPARTURE_RATIO`]'s derivation: 2·76ε.
pub(crate) const ALIGNMENT_DEPARTURE_RATIO: f64 = 152.0 * f64::EPSILON;
/// c_r of [`BORE_DEPARTURE_RATIO`]'s derivation.
pub(crate) const FORMATION_ALLOWANCE_RATIO: f64 = 32.0 * f64::EPSILON;
/// The absolute allowance for subnormal roundings, 8·2^-1074.
pub(crate) const SUBNORMAL_ALLOWANCE: f64 = f64::from_bits(8);

/// β of [`BORE_DEPARTURE_RATIO`]'s derivation for one interior node: the
/// bound on |F|/(|p|·A_hi) from the region span and the two members' lengths.
pub(crate) fn consistency_bound_ratio(span: f64, lengths: [f64; 2]) -> f64 {
    let member = |length: f64| {
        let omega = ALIGNMENT_DEPARTURE_RATIO * span / length;
        if omega <= 0.5 { omega * (1.0 + omega * omega) } else { 2.0 }
    };
    BORE_DEPARTURE_RATIO + (member(lengths[0]) + member(lengths[1])).min(2.0) + FORMATION_ALLOWANCE_RATIO
}

/// DEL-04-07, the family that may be admitted when the original cancellation
/// screen fails: a case whose only formed pressure load is the remainder of
/// the cap loads of adjacent members of a closed straight region
/// ([`BORE_DEPARTURE_RATIO`]), decided from the terms as they are grouped
/// (member kind, region membership, node role, term kind) and from the
/// members' formed directions, never from the terms' values. The case does
/// not include pressure elongation (κ = 1, so a member's Poisson pair is its
/// cap pair alone); no member of its regions is a realized arc and no region
/// lists a connector; every group is a bore group at a translational degree
/// of freedom; and every node that carries a group is one of:
///
/// - a transferring terminal of exactly one region of the case, each of whose
///   degrees of freedom that carries a group holds one group of exactly two
///   terms of one member of that region: its `poisson_eigen` end term and its
///   `terminal_cap`, which share the group key and cancel there by
///   construction (the member's closed end); or
/// - an interior node of a region's chain: the node where two consecutive
///   members of the region's traversal meet ([`exception_chains`]), which is
///   no region's terminal, where exactly those two pressurised members of
///   the case meet (the code's own members, not the published groups), and
///   where at each of the three axes the terms are exactly both members'
///   `poisson_eigen` end terms (the cap pair of each member's end there), or
///   one member's alone when the other member's direction component on that
///   axis, as the region loop formed it from the source, is exactly zero (its
///   term is then omitted in grouping, see [`source_zero_axes`]), or none
///   when both components are exactly zero. An axis holding one term whose
///   partner's component is not exactly zero, or a term of any member other
///   than the two, leaves the family.
///
/// The interior nodes are enumerated from the chains, never from the groups,
/// so every one is examined whether or not it carries a group, and a group at
/// a node that is neither a terminal nor a chain's interior node leaves the
/// family.
///
/// Anything else anywhere in the case (an uncancelled cap at a terminal that
/// does not transfer, a kink remainder, a bend term, a joint term, a junction
/// of regions or a reducer step between them, a second region's term at a
/// node, an included elongation) makes the case ineligible, and it is judged
/// by the original screen alone.
fn cancellation_exception_eligible(
    model: &PreviewModel,
    built: &BuiltModel,
    case: &PreviewLoadCase,
    output: &ExactPressureCase,
    chains: &[ExceptionChain<'_>],
    groups: &BTreeMap<FactorKey, FactorGroup>,
) -> bool {
    if model.pressure_elongation_included(&case.id)
        || output.pipe_states.values().any(|state| state.arc.is_some() || state.elongation_included)
    {
        return false;
    }
    let regions = case.pressure_regions.as_deref().unwrap_or_default();
    if regions.iter().any(|region| region.member_connector_ids.as_ref().is_some_and(|ids| !ids.is_empty())) {
        return false;
    }
    // Every terminal of every region of the case: (region, node, transfers).
    let mut terminals = Vec::new();
    for region in regions {
        for terminal in region.terminals.as_deref().unwrap_or_default() {
            let Some(node) = model.nodes.iter().position(|node| Some(&node.id) == terminal.node_ref.as_ref()) else {
                return false;
            };
            terminals.push((region.id.as_deref(), node, terminal.closure_transfer.as_deref() == Some("transfers_to_wall")));
        }
    }
    // The case's pressurised members as the code holds them, and each one's
    // direction as the region loop formed it (its frame's local x), formed
    // again only where an interior axis lacks a term.
    let members = output.pipe_states.iter().map(|(&index, state)| {
        let pipe = &built.pipes[index];
        ExceptionMember { pipe: pipe.element_id.as_str(), region: state.region_id.as_str(), ends: [pipe.node_i.index, pipe.node_j.index], index }
    }).collect::<Vec<_>>();
    let direction = |index: usize| {
        built.pipes[index].frame_element().ok().and_then(|frame| frame.orientation().ok()).map(|orientation| orientation.local_axes[0])
    };
    cancellation_exception_terms_eligible(&terminals, &members, chains, groups, direction)
}

/// A pressurised member of the case for [`cancellation_exception_terms_eligible`]:
/// its pipe, its region, its two end nodes and its built pipe index.
struct ExceptionMember<'a> {
    pipe: &'a str,
    region: &'a str,
    ends: [usize; 2],
    index: usize,
}

/// One region's member chain for [`cancellation_exception_terms_eligible`]:
/// its members in traversal order, each as (pipe, [start node, end node]).
struct ExceptionChain<'a> {
    region: &'a str,
    steps: Vec<(&'a str, [usize; 2])>,
}

/// Each region's member chain as the region loop traversed it
/// (`traverse_region`): the members in the order the region's evidence lists
/// them (`member_pipe_ids`, formed from the traversal and from nothing else),
/// each walked from the region's first terminal as the traversal walks it, so
/// that each step starts where the previous one ended. Entered only behind
/// the failing original screen. `None` (the case is refused) when a listed
/// member is not built or does not continue the chain.
fn exception_chains<'a>(model: &PreviewModel, built: &'a BuiltModel, output: &'a ExactPressureCase) -> Option<Vec<ExceptionChain<'a>>> {
    let mut chains = Vec::new();
    for evidence in &output.evidence {
        let region = evidence["region_id"].as_str()?;
        let first = evidence["terminals"][0]["node_ref"].as_str()?;
        let mut current = model.nodes.iter().position(|node| node.id == first)?;
        let mut steps = Vec::new();
        for id in evidence["member_pipe_ids"].as_array()? {
            let pipe = built.pipes.iter().find(|pipe| Some(pipe.element_id.as_str()) == id.as_str())?;
            let next = if pipe.node_i.index == current {
                pipe.node_j.index
            } else if pipe.node_j.index == current {
                pipe.node_i.index
            } else {
                return None;
            };
            steps.push((pipe.element_id.as_str(), [current, next]));
            current = next;
        }
        chains.push(ExceptionChain { region, steps });
    }
    Some(chains)
}

/// The term-structure part of [`cancellation_exception_eligible`]: every
/// group is a bore group at a translational degree of freedom, every node
/// that carries a group is a transferring terminal's closed member end or an
/// interior node of a chain, and every interior node of every chain is one of
/// two members as stated there, whether or not it carries a group.
/// `terminals` lists every terminal of every region of the case as (region,
/// node, transfers), `members` every pressurised member of the case, `chains`
/// each region's traversal ([`exception_chains`]), and `direction` gives a
/// member's formed direction from its built pipe index.
fn cancellation_exception_terms_eligible(
    terminals: &[(Option<&str>, usize, bool)],
    members: &[ExceptionMember<'_>],
    chains: &[ExceptionChain<'_>],
    groups: &BTreeMap<FactorKey, FactorGroup>,
    direction: impl Fn(usize) -> Option<[f64; 3]>,
) -> bool {
    let mut by_dof: BTreeMap<usize, Vec<&FactorGroup>> = BTreeMap::new();
    for ((dof, _, area, _), group) in groups {
        if !matches!(area, FactorArea::Bore(..)) || dof % DOF_PER_NODE >= 3 {
            return false;
        }
        by_dof.entry(*dof).or_default().push(group);
    }
    // The interior nodes, from the chains alone: where step k ends and step
    // k + 1 begins, with the region and its two members in traversal order. A
    // chain node that is any region's terminal (a junction of regions or a
    // reducer step between them), or that two chains share, leaves the family.
    let mut interior: BTreeMap<usize, (&str, [&str; 2])> = BTreeMap::new();
    for chain in chains {
        for pair in chain.steps.windows(2) {
            let node = pair[0].1[1];
            if pair[1].1[0] != node
                || terminals.iter().any(|terminal| terminal.1 == node)
                || interior.insert(node, (chain.region, [pair[0].0, pair[1].0])).is_some()
            {
                return false;
            }
        }
    }
    for (&dof, at_dof) in &by_dof {
        let node = dof / DOF_PER_NODE;
        let ending = terminals.iter().filter(|terminal| terminal.1 == node).collect::<Vec<_>>();
        if ending.is_empty() {
            // A group at a node that is no chain's interior node.
            if !interior.contains_key(&node) {
                return false;
            }
            continue;
        }
        let terms = at_dof.iter().flat_map(|group| &group.terms).collect::<Vec<_>>();
        let [a, b] = terms[..] else { return false };
        let mut kinds = [a.3, b.3];
        kinds.sort_unstable();
        let admitted = at_dof.len() == 1
            && kinds == ["poisson_eigen", "terminal_cap"]
            && a.1 == b.1
            && a.2 == b.2
            && matches!(ending[..], [&(Some(region), _, true)] if region == a.1.as_str());
        if !admitted {
            return false;
        }
    }
    // Every interior node of every chain, with or without groups. A node with
    // no group at all has both members' terms absent on all three axes, which
    // is admitted only if both members' formed direction components are
    // exactly zero on every axis. A member's formed direction is its chord
    // normalised, whose largest component has magnitude at least 1/sqrt(3)
    // and cannot be zero, so such a node, the whole node omitted, always leaves
    // the family; the code refuses it here, by the same rule as any other axis.
    for (&node, &(region, pipes)) in &interior {
        let meeting = members.iter().filter(|member| member.ends.contains(&node)).collect::<Vec<_>>();
        if meeting.len() != 2 || pipes[0] == pipes[1] {
            return false;
        }
        let [Some(first), Some(second)] = pipes.map(|pipe| meeting.iter().copied().find(|member| member.pipe == pipe)) else {
            return false;
        };
        if first.region != region || second.region != region {
            return false;
        }
        let pair = [first, second];
        let mut formed: [Option<[f64; 3]>; 2] = [None, None];
        for axis in 0..3 {
            let terms = by_dof.get(&(node * DOF_PER_NODE + axis)).into_iter().flatten().flat_map(|group| &group.terms).collect::<Vec<_>>();
            if terms.iter().any(|term| term.3 != "poisson_eigen" || term.1 != first.region) {
                return false;
            }
            let present = pair.map(|member| terms.iter().filter(|term| term.2 == member.pipe).count());
            if present[0] + present[1] != terms.len() || present.iter().any(|&count| count > 1) {
                return false;
            }
            for slot in 0..2 {
                if present[slot] == 1 {
                    continue;
                }
                // Absent: admitted only where the member's component on this
                // axis is exactly zero, read here from its direction as the
                // producer forms it from its end nodes' coordinates (its
                // frame's local x, `direction`), never from the absence of a
                // group, a flag or a term count. A formed zero does not imply
                // equal source coordinates on the axis (normalisation can
                // underflow a nonzero component to zero; see
                // [`BORE_DEPARTURE_RATIO`], "A formed zero that is not a
                // source zero"). Here that case does not arise: grouping
                // omits a term only for a source-known zero
                // ([`add_factor_term`]); an underflowed component keeps its
                // zero-valued group and its term is present.
                if formed[slot].is_none() {
                    formed[slot] = direction(pair[slot].index);
                }
                if formed[slot].is_none_or(|formed| formed[axis] != 0.0) {
                    return false;
                }
            }
        }
    }
    true
}

/// The nodes of a case of the family: (closed member ends at transferring
/// terminals, interior nodes as (node, region, the two members' model pipe
/// indices in the order the region's published evidence lists them, its
/// traversal order, which is the order the readers re-derive)). The interior
/// nodes are the chains' ([`exception_chains`]), in node order, the same set
/// the eligibility examined; the closed ends are the terminals that carry a
/// group. `None` when a chain's member is not a model pipe.
type FamilyNodes = (Vec<usize>, Vec<(usize, String, [usize; 2])>);

fn family_nodes(model: &PreviewModel, case: &PreviewLoadCase, chains: &[ExceptionChain<'_>], groups: &BTreeMap<FactorKey, FactorGroup>) -> Option<FamilyNodes> {
    let terminal_nodes = case.pressure_regions.as_deref().unwrap_or_default().iter()
        .flat_map(|region| region.terminals.as_deref().unwrap_or_default())
        .filter_map(|terminal| model.nodes.iter().position(|node| Some(&node.id) == terminal.node_ref.as_ref()))
        .collect::<HashSet<_>>();
    let mut closed = groups.keys().map(|key| key.0 / DOF_PER_NODE).filter(|node| terminal_nodes.contains(node)).collect::<Vec<_>>();
    closed.dedup();
    let index = |id: &str| model.pipe_segments.iter().position(|pipe| pipe.id == id);
    let mut interior = Vec::new();
    for chain in chains {
        for pair in chain.steps.windows(2) {
            interior.push((pair[0].1[1], chain.region.to_string(), [index(pair[0].0)?, index(pair[1].0)?]));
        }
    }
    interior.sort_unstable_by_key(|entry| entry.0);
    Some((closed, interior))
}

/// The record of the cancellation-screen exception, or `None` (refused) when
/// the check of [`BORE_DEPARTURE_RATIO`] fails anywhere or cannot be formed.
/// The record states the interior node of the largest |F|/(|p|·A_hi), that
/// ratio, |F| itself there in newtons (`remainder_force_n`, the correctly
/// rounded norm of the assembled translational load at the node, the
/// numerator of the ratio), the bound β there, and the operands β is formed
/// from (the region's span and the two members' lengths, in metres), so that
/// a reader recomputes these numbers from the envelope and, given the model,
/// from its geometry.
fn cap_remainder_record(
    model: &PreviewModel,
    built: &BuiltModel,
    case: &PreviewLoadCase,
    output: &ExactPressureCase,
    (closed, interior): &FamilyNodes,
) -> Option<Value> {
    let load = |node: usize| [0, 1, 2].map(|axis| output.assembled_loads[node * DOF_PER_NODE + axis]);
    if closed.iter().any(|&node| load(node).iter().any(|value| *value != 0.0)) {
        return None;
    }
    let distance = |a: [f64; 3], b: [f64; 3]| norm3(b[0] - a[0], b[1] - a[1], b[2] - a[2]);
    let mut largest: Option<(f64, Value)> = None;
    for (node, region_id, pipes) in interior {
        let region = case.pressure_regions.as_deref().unwrap_or_default().iter().find(|region| region.id.as_deref() == Some(region_id.as_str()))?;
        let ends = region.terminals.as_deref().unwrap_or_default().iter()
            .map(|terminal| model.nodes.iter().position(|node| Some(&node.id) == terminal.node_ref.as_ref()))
            .collect::<Option<Vec<_>>>()?;
        let [o, e] = ends[..] else { return None };
        let span = distance(built.nodes.get(o)?.coordinates, built.nodes.get(e)?.coordinates);
        let mut lengths = [0.0; 2];
        let mut bore_force = 0.0_f64;
        for (slot, pipe) in pipes.iter().enumerate() {
            let built_index = built.pipes.iter().position(|candidate| candidate.element_id == model.pipe_segments[*pipe].id)?;
            let member = &built.pipes[built_index];
            lengths[slot] = distance(member.node_i.coordinates, member.node_j.coordinates);
            let state = output.pipe_states.get(&built_index)?;
            bore_force = bore_force.max(state.sections.pressure_group_value(state.pressure, 1.0, 1.0).ok()?.abs());
        }
        let [x, y, z] = load(*node);
        let force = norm3(x, y, z);
        let ratio = consistency_bound_ratio(span, lengths);
        if !(span.is_finite() && span > 0.0 && lengths.iter().all(|l| l.is_finite() && *l > 0.0) && ratio.is_finite())
            || !(force <= bore_force * ratio + SUBNORMAL_ALLOWANCE)
        {
            return None;
        }
        let measured = if force == 0.0 { 0.0 } else { force / bore_force };
        if largest.as_ref().is_none_or(|(value, _)| measured > *value) {
            largest = Some((measured, json!({"basis":CANCELLATION_EXCEPTION_BASIS,"node_ref":model.nodes[*node].id,
                "member_pipe_ids":pipes.map(|pipe| model.pipe_segments[pipe].id.clone()),"member_lengths_m":lengths,"region_span_m":span,
                "remainder_to_bore_force_ratio":measured,"remainder_force_n":force,"consistency_bound_ratio":ratio})));
        }
    }
    largest.map(|(_, record)| record)
}

fn temperature_basis(case: &PreviewLoadCase) -> Value {
    if let Some(id) = &case.modulus_basis_ref {
        json!({"selection":"exact_point","point_id":id})
    } else if let Some(temperature) = &case.modulus_basis_temperature {
        json!({"selection":"interpolation","temperature_value":temperature.value,"temperature_unit":temperature.unit})
    } else {
        json!({"selection":"base_material"})
    }
}

/// The region's chain in traversal order and, where it contains a realized
/// arc, its bend-adjacent junctions (T4-U2). A region without an arc takes
/// exactly the pre-T4-U2 path: one collinear chain between its terminals.
fn traverse_region(
    model: &PreviewModel,
    built: &BuiltModel,
    case: &PreviewLoadCase,
    region: &PressureRegionInput,
    diagnostics: &mut Vec<Diagnostic>,
) -> Option<(Vec<TraversedPipe>, Vec<Junction>)> {
    let id = region.id.as_deref()?;
    let refs = [&*case.id, id];
    let pipe_members = region.member_pipe_ids.as_ref()?;
    // A joint is a graph edge, represented here only by its replaced span's
    // endpoints. The span never becomes a member pipe or a load producer.
    let joint_records = built.connector_records.iter().filter(|record| region.member_connector_ids.as_ref().is_some_and(|ids| ids.contains(&record.component_id))).collect::<Vec<_>>();
    let joint_spans = joint_records.iter().map(|record| record.span_index).collect::<HashSet<_>>();
    let mut members = pipe_members.clone();
    members.extend(joint_records.iter().map(|record| record.span_id.clone()));
    let terminals = region.terminals.as_ref()?;
    if members.is_empty() || terminals.len() != 2 {
        return None;
    }
    let node_map = model
        .nodes
        .iter()
        .enumerate()
        .map(|(index, node)| (node.id.as_str(), index))
        .collect::<HashMap<_, _>>();
    let terminal_nodes = terminals
        .iter()
        .map(|terminal| {
            terminal
                .node_ref
                .as_deref()
                .and_then(|name| node_map.get(name))
                .copied()
        })
        .collect::<Option<Vec<_>>>();
    let Some(terminal_nodes) = terminal_nodes else {
        problem(
            diagnostics,
            "PRESSURE_TERMINAL_NODE_UNKNOWN",
            &refs,
            "pressure terminals must reference existing model nodes",
        );
        return None;
    };
    if terminal_nodes[0] == terminal_nodes[1] {
        problem(
            diagnostics,
            "PRESSURE_TERMINALS_INVALID",
            &refs,
            "pressure terminals must be distinct chain endpoints",
        );
        return None;
    }
    let pipe_map = built
        .pipes
        .iter()
        .enumerate()
        .map(|(index, pipe)| (pipe.element_id.as_str(), index))
        .collect::<HashMap<_, _>>();
    let mut adjacency: BTreeMap<usize, Vec<usize>> = BTreeMap::new();
    let member_set = members.iter().map(String::as_str).collect::<HashSet<_>>();
    for member in &members {
        let Some(&index) = pipe_map.get(member.as_str()) else {
            problem(
                diagnostics,
                "PRESSURE_REGION_MEMBER_UNKNOWN",
                &[&case.id, id, member],
                "region member must reference an actually built straight pipe",
            );
            return None;
        };
        let pipe = &built.pipes[index];
        for node in [pipe.node_i.index, pipe.node_j.index] {
            adjacency.entry(node).or_default().push(index);
        }
    }
    for (&node, edges) in &adjacency {
        let terminal = terminal_nodes.contains(&node);
        if edges.len() != if terminal { 1 } else { 2 } {
            problem(diagnostics,"PRESSURE_REGION_TOPOLOGY_INVALID",&refs,"region must be one acyclic chain with the declared terminals as its only degree-one nodes");
            return None;
        }
        if !terminal
            && model.pipe_segments.iter().any(|pipe| {
                !member_set.contains(pipe.id.as_str())
                    && (node_map.get(pipe.from.as_str()) == Some(&node)
                        || node_map.get(pipe.to.as_str()) == Some(&node))
            })
        {
            problem(diagnostics,"PRESSURE_REGION_INTERNAL_BRANCH",&refs,"a pressure-region internal node cannot connect to an external pipe; pressure membership and closure are never inferred");
            return None;
        }
    }
    if !terminal_nodes
        .iter()
        .all(|node| adjacency.contains_key(node))
    {
        problem(
            diagnostics,
            "PRESSURE_TERMINALS_INVALID",
            &refs,
            "declared terminal is not a region chain endpoint",
        );
        return None;
    }
    let mut traversal = Vec::new();
    let mut seen = HashSet::new();
    let mut current = terminal_nodes[0];
    while current != terminal_nodes[1] {
        let candidates = adjacency
            .get(&current)?
            .iter()
            .filter(|index| !seen.contains(*index))
            .copied()
            .collect::<Vec<_>>();
        if candidates.len() != 1 {
            break;
        }
        let index = candidates[0];
        seen.insert(index);
        let pipe = &built.pipes[index];
        let forward = current == pipe.node_i.index;
        let next = if forward {
            pipe.node_j.index
        } else {
            pipe.node_i.index
        };
        traversal.push(TraversedPipe {
            pipe_index: index,
            start_node: current,
            end_node: next,
            forward,
        });
        current = next;
    }
    if current != terminal_nodes[1] || traversal.len() != members.len() {
        problem(diagnostics,"PRESSURE_REGION_TOPOLOGY_INVALID",&refs,"region is disconnected, cyclic, or does not traverse every member exactly once between its terminals");
        return None;
    }
    // T4-U2: each arc member's end tangents [t_i, t_j] (i -> j).
    let mut arc_tangents = HashMap::new();
    for step in &traversal {
        if let Some(bend) = built
            .curved_bend_elements
            .iter()
            .find(|bend| bend.pipe_index == step.pipe_index)
        {
            let Ok(tangents) = bend.macro_element.end_tangents() else {
                problem(diagnostics, "PRESSURE_REGION_GEOMETRY_INVALID", &refs,
                    "a realized bend's end tangents cannot be formed from its chord, radius and y_reference");
                return None;
            };
            arc_tangents.insert(step.pipe_index, tangents);
        }
    }
    let chord_ids = model.components.iter()
        .filter(|component| component_family(component) == ExactFamily::GeometryOnlyBend)
        .filter_map(|component| component.geometry.as_ref()?.bend_pipe_ref.as_deref())
        .collect::<HashSet<_>>();
    let chord = |step: &TraversedPipe| {
        !joint_spans.contains(&step.pipe_index)
            && chord_ids.contains(built.pipes[step.pipe_index].element_id.as_str())
    };
    let bend = |step: &TraversedPipe| arc_tangents.contains_key(&step.pipe_index) || chord(step);
    if !traversal.iter().any(bend) {
        collinear_run(built, &traversal, terminal_nodes[0], terminal_nodes[1], &refs, diagnostics)?;
        return Some((traversal.into_iter().filter(|step| !joint_spans.contains(&step.pipe_index)).collect(), Vec::new()));
    }
    let mut run_start = None;
    for (index, step) in traversal.iter().enumerate() {
        if bend(step) {
            continue;
        }
        let start = *run_start.get_or_insert(index);
        let run_ends = traversal
            .get(index + 1)
            .is_none_or(bend);
        if run_ends {
            let steps = &traversal[start..=index];
            collinear_run(built, steps, steps[0].start_node, step.end_node, &refs, diagnostics)?;
            run_start = None;
        }
    }
    // The traversal-oriented directions of a member at its start and end.
    let directions = |step: &TraversedPipe| -> Option<[[f64; 3]; 2]> {
        let [t_i, t_j] = match arc_tangents.get(&step.pipe_index) {
            Some(&tangents) => tangents,
            None => {
                let axis = built.pipes[step.pipe_index]
                    .frame_element()
                    .ok()?
                    .orientation()
                    .ok()?
                    .local_axes[0];
                [axis, axis]
            }
        };
        Some(if step.forward {
            [t_i, t_j]
        } else {
            [t_j.map(|value| -value), t_i.map(|value| -value)]
        })
    };
    let mut junctions = Vec::new();
    for before in 0..traversal.len().saturating_sub(1) {
        let after = before + 1;
        let (incoming, outgoing) = (&traversal[before], &traversal[after]);
        if !bend(incoming) && !bend(outgoing) {
            continue;
        }
        if joint_spans.contains(&incoming.pipe_index) || joint_spans.contains(&outgoing.pipe_index) {
            problem(diagnostics, "PRESSURE_REGION_GEOMETRY_INVALID", &refs,
                "a bend cannot transfer its pressure cap through a virtual connector span");
            return None;
        }
        let pipes = [
            built.pipes[incoming.pipe_index].element_id.as_str(),
            built.pipes[outgoing.pipe_index].element_id.as_str(),
        ];
        let node_id = model.nodes[incoming.end_node].id.as_str();
        let junction_refs = [&*case.id, id, node_id, pipes[0], pipes[1]];
        let (Some([_, t_in]), Some([t_out, _])) = (directions(incoming), directions(outgoing)) else {
            problem(diagnostics, "PRESSURE_REGION_GEOMETRY_INVALID", &junction_refs,
                "a bend-adjacent member's direction cannot be formed");
            return None;
        };
        let Ok(theta) = super::kink(t_in, t_out) else {
            problem(diagnostics, "PRESSURE_REGION_GEOMETRY_INVALID", &junction_refs,
                "the direction change at a bend-adjacent junction is not defined");
            return None;
        };
        let at_arc = arc_tangents.contains_key(&incoming.pipe_index)
            || arc_tangents.contains_key(&outgoing.pipe_index);
        if at_arc && !(theta <= super::TANGENCY_TOLERANCE_RAD) {
            problem(diagnostics, MITRE_UNSUPPORTED, &junction_refs,
                "the direction change at a realized bend's end exceeds the tangency tolerance alpha_tan = 1e-3 rad (theta = atan2(|t_in x t_out|, t_in . t_out)); a mitre is not admitted under 3.0.0/exact_pressure_v3, so the region is refused; make the bend tangent to its neighbours");
            return None;
        }
        junctions.push(Junction { node: incoming.end_node, before, after, t_in, t_out, theta });
    }
    // No joint is arc-adjacent (classifier). Reindex each arc junction after
    // removing the virtual edges so the remaining member-state list stays exact.
    for junction in &mut junctions {
        junction.before -= traversal[..junction.before].iter().filter(|step| joint_spans.contains(&step.pipe_index)).count();
        junction.after -= traversal[..junction.after].iter().filter(|step| joint_spans.contains(&step.pipe_index)).count();
    }
    Some((traversal.into_iter().filter(|step| !joint_spans.contains(&step.pipe_index)).collect(), junctions))
}

/// RT-A3 reducer increments 2a and 2b (DEL-04-07 `pressure-contract.md`,
/// "Concentric reducer pressure-bore step" and "Eccentric reducer pressure
/// step"): each reducer whose mapped member is listed in a pressure region of
/// `case`, with the step topology `exact_admission::reducers_in_regions`
/// decides, is admitted by either of two branches, each judged whole:
///
/// - **Legacy 2a concentric step, unchanged:** no authored nonzero offset
///   (`legacy_offset`) and, at each body end on the built (normalized)
///   coordinates, the unit direction into the body and the unit direction
///   into its one neighbour opposite, with a negative dot product and a
///   cross-product norm at most 64*epsilon: the representation guard of a
///   collinear chain, not W-15c's placement tolerance or the 1e-3 rad
///   tangency tolerance. It is not W-15c run evidence.
/// - **2b W-15c branch:** `rigid_component::pressure_step_run_evidence`
///   accepts the body with W-15c's whole run-evidence, uncertainty and offset
///   method, and the run passes through the body: at each end the neighbour
///   leaves the shared node on the far side of the body along W-15c's
///   governing axis t (oriented by the body, so D·t > 0), a sign test with no
///   tolerance (`step_end_passes_through`). This keeps 2a's "continuing in
///   the opposite direction" topology, since W-15c's run axis is undirected
///   and would otherwise accept a folded-back neighbour. An eccentric or
///   slanted body is admitted only here; a failed W-15c verdict never falls
///   back to the legacy branch's looser reading of an absent or zero offset,
///   because the legacy branch needs its own collinear geometry.
///
/// Neither branch moves a cap: each region keeps its caps at its actual
/// terminal nodes along its own members, so an eccentric step's force and
/// moment are those caps' resultant, with no averaged axis and no added
/// p*A*e term. Every other listed reducer is refused by name with its (case,
/// region, reducer, member). Returns whether any was refused.
fn refuse_reducers_outside_step(
    model: &PreviewModel,
    built: &BuiltModel,
    case: &PreviewLoadCase,
    diagnostics: &mut Vec<Diagnostic>,
) -> bool {
    let mut refused = false;
    for reducer in exact_admission::reducers_in_regions(model, case) {
        let admitted = reducer.step.is_some_and(|step| {
            let legacy = step.legacy_offset && step.ends.iter().all(|end| step_end_is_collinear(model, built, end));
            legacy
                || super::rigid_component::pressure_step_run_evidence(model, reducer.component).is_ok_and(|axes| {
                    step.ends.iter().all(|end| axes.iter().all(|axis| step_end_passes_through(model, built, end, *axis)))
                })
        });
        if !admitted {
            problem(diagnostics, exact_admission::REDUCER_IN_REGION, &reducer.refs, exact_admission::REDUCER_IN_REGION_TEXT);
            refused = true;
        }
    }
    refused
}

/// One step end on the built coordinates: the body and the neighbour leave the
/// shared node in opposite directions within the representation guard.
fn step_end_is_collinear(model: &PreviewModel, built: &BuiltModel, end: &exact_admission::ReducerStepEnd) -> bool {
    let Some((into_body, into_neighbour)) = step_end_directions(model, built, end) else {
        return false;
    };
    // Written out: a three-term geometric predicate, not an accumulation.
    let dot = into_body[0] * into_neighbour[0] + into_body[1] * into_neighbour[1] + into_body[2] * into_neighbour[2];
    let cross = [
        into_body[1] * into_neighbour[2] - into_body[2] * into_neighbour[1],
        into_body[2] * into_neighbour[0] - into_body[0] * into_neighbour[2],
        into_body[0] * into_neighbour[1] - into_body[1] * into_neighbour[0],
    ];
    dot < 0.0 && norm3(cross[0], cross[1], cross[2]) <= REPRESENTATION_GUARD
}

/// RT-A3 reducer 2b: one step end of the W-15c branch on the built
/// coordinates: the body and the neighbour leave the shared node on opposite
/// sides along the run axis `t`, each with a nonzero component (a strict sign
/// test, no tolerance). With D·t > 0 the neighbour at N runs back along −t
/// and the neighbour at F on along +t: the run passes through the body.
fn step_end_passes_through(model: &PreviewModel, built: &BuiltModel, end: &exact_admission::ReducerStepEnd, t: [f64; 3]) -> bool {
    let Some((into_body, into_neighbour)) = step_end_directions(model, built, end) else {
        return false;
    };
    let along = |v: [f64; 3]| v[0] * t[0] + v[1] * t[1] + v[2] * t[2];
    let (body, neighbour) = (along(into_body), along(into_neighbour));
    (body > 0.0 && neighbour < 0.0) || (body < 0.0 && neighbour > 0.0)
}

/// The unit directions from a step end's shared node into the body and into
/// its neighbour, on the built coordinates.
fn step_end_directions(model: &PreviewModel, built: &BuiltModel, end: &exact_admission::ReducerStepEnd) -> Option<([f64; 3], [f64; 3])> {
    let node = model.nodes.iter().position(|candidate| candidate.id == end.node)?;
    // The unit direction from the shared node into a built member.
    let leaving = |pipe_id: &str| -> Option<[f64; 3]> {
        let pipe = built.pipes.iter().find(|pipe| pipe.element_id == pipe_id)?;
        let (at, far) = if pipe.node_i.index == node {
            (pipe.node_i.coordinates, pipe.node_j.coordinates)
        } else if pipe.node_j.index == node {
            (pipe.node_j.coordinates, pipe.node_i.coordinates)
        } else {
            return None;
        };
        let chord = std::array::from_fn::<_, 3, _>(|axis| far[axis] - at[axis]);
        let length = norm3(chord[0], chord[1], chord[2]);
        (length.is_finite() && length > 0.0).then(|| chord.map(|value| value / length))
    };
    Some((leaving(end.body)?, leaving(end.neighbour)?))
}

/// One collinear chain of straight members between two nodes: today's
/// representation guard (64ε of the span), unchanged; the whole region when
/// it has no realized arc.
fn collinear_run(
    built: &BuiltModel,
    steps: &[TraversedPipe],
    origin_node: usize,
    end_node: usize,
    refs: &[&str],
    diagnostics: &mut Vec<Diagnostic>,
) -> Option<()> {
    let origin = built.nodes.get(origin_node)?.coordinates;
    let end = built.nodes.get(end_node)?.coordinates;
    let chord = std::array::from_fn::<_, 3, _>(|axis| end[axis] - origin[axis]);
    let length = norm3(chord[0], chord[1], chord[2]);
    if !length.is_finite() || length <= 0.0 {
        problem(
            diagnostics,
            "PRESSURE_REGION_GEOMETRY_INVALID",
            refs,
            "region terminal span must be finite and nonzero",
        );
        return None;
    }
    let direction = chord.map(|value| value / length);
    let mut previous = 0.0;
    for step in steps {
        let point = built.nodes.get(step.end_node)?.coordinates;
        let delta = std::array::from_fn::<_, 3, _>(|axis| (point[axis] - origin[axis]) / length);
        let projection = delta.iter().zip(direction).map(|(a, b)| a * b).sum::<f64>();
        let normal =
            std::array::from_fn::<_, 3, _>(|axis| delta[axis] - projection * direction[axis]);
        let residual = norm3(normal[0], normal[1], normal[2]);
        if !projection.is_finite()
            || !residual.is_finite()
            || residual > REPRESENTATION_GUARD
            || projection <= previous
            || projection > 1.0 + REPRESENTATION_GUARD
        {
            problem(diagnostics,"PRESSURE_REGION_NONCOLLINEAR",refs,
                format!("region must be a nonoverlapping collinear chain; perpendicular error exceeds 64*epsilon*terminal_span or traversal backtracks (reference_scale={length:e} m, normalized_error={residual:e}); this is a representation guard, not an engineering fit tolerance"));
            return None;
        }
        previous = projection;
    }
    Some(())
}

#[cfg(test)]
#[path = "joint_pressure_tests.rs"]
mod joint_pressure_tests;

/// RT-L2 test support (DEL-04-07): a pre-switch
/// test model's meaning on the current engine, every pressurised case including
/// pressure elongation. A no-op without a pressure contract, without a pressurised
/// case, or when the model already states the setting.
#[cfg(test)]
pub(crate) fn name_every_pressurised_case(model: &mut Value) {
    if model.get("pressure_contract").is_none()
        || model.get("model_settings").and_then(|s| s.get("pressure_elongation")).is_some()
    {
        return;
    }
    let cases: Vec<Value> = model["load_cases"].as_array().into_iter().flatten()
        .filter(|c| c["pressure_regions"].as_array().is_some_and(|r| !r.is_empty()))
        .map(|c| c["id"].clone()).collect();
    if !cases.is_empty() {
        let settings = model.as_object_mut().expect("a model object").entry("model_settings").or_insert_with(|| json!({}));
        settings["pressure_elongation"] = json!({"operating_load_cases": cases});
    }
}

/// [`name_every_pressurised_case`] on a request's `model`.
#[cfg(test)]
pub(crate) fn with_pressurised_cases_named(request: &Value) -> Value {
    let mut request = request.clone();
    name_every_pressurised_case(&mut request["model"]);
    request
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::f64::consts::PI;

    fn input() -> Value {
        json!({
            "schema_version":"0.9.0", "document_kind":"openpipestress.product_preview.model",
            "pressure_contract":{"version":"3.0.0","mode":"exact_pressure_v3","shear_model":"euler_bernoulli"},
            "project":{"id":"project:region-test","units":{"length":"m"}},
            "analysis_status":{"mechanics":"not_run","rule_check":"not_run","professional_acceptance":"not_requested"},
            "nodes":[
                {"id":"node:A","position":{"x":0.0,"y":0.0,"z":0.0}},
                {"id":"node:B","position":{"x":2.0,"y":0.0,"z":0.0}},
                {"id":"node:C","position":{"x":5.0,"y":0.0,"z":0.0}}
            ],
            "pipe_segments":[
                {"id":"pipe:A","from":"node:A","to":"node:B","material":"material:A","y_reference":{"x":0.0,"y":1.0,"z":0.0},
                 "section":{"outside_diameter":{"value":4.0,"unit":"m"},"wall_thickness":{"value":1.0,"unit":"m"},
                    "corrosion_allowance":{"value":0.0,"unit":"m"}}},
                {"id":"pipe:B","from":"node:B","to":"node:C","material":"material:A","y_reference":{"x":0.0,"y":1.0,"z":0.0},
                 "section":{"outside_diameter":{"value":4.0,"unit":"m"},"wall_thickness":{"value":1.0,"unit":"m"},
                    "corrosion_allowance":{"value":0.0,"unit":"m"}}}
            ],
            "materials":[{"id":"material:A","constitutive_basis":"homogeneous_isotropic_E_nu_v1",
                "elastic_modulus":{"value":120.0,"unit":"Pa"},"poisson_ratio":{"value":0.25,"unit":"1"},
                "shear_modulus":{"value":48.0,"unit":"Pa"},"provenance":"independent rational fixture"}],
            "supports":[],"components":[],"combinations":[],
            "load_cases":[{"id":"case:A","primitive_loads":[],"pressure_regions":[{
                "id":"region:A","member_pipe_ids":["pipe:B","pipe:A"],
                "pressure_basis":"internal_differential_zero_external_v1","pressure":{"value":3.0,"unit":"Pa"},
                "terminals":[
                    {"node_ref":"node:A","closure_transfer":"transfers_to_wall","provenance":"explicit left closure"},
                    {"node_ref":"node:C","closure_transfer":"transfers_to_wall","provenance":"explicit right closure"}
                ],"provenance":"independent rational fixture"}]}]
        })
    }

    fn parse(value: Value) -> PreviewModel {
        serde_json::from_value(value).unwrap()
    }

    fn assemble(mut value: Value) -> (Option<ExactPressureCase>, Vec<Diagnostic>) {
        super::name_every_pressurised_case(&mut value);
        let model = parse(value);
        let mut diagnostics = Vec::new();
        let built = super::super::build_model(&model, &model.materials, &mut diagnostics).unwrap();
        let output = build_pressure_case(
            &model,
            &built,
            &model.materials,
            &model.load_cases[0],
            &mut diagnostics,
        );
        (output, diagnostics)
    }

    fn expect_rejected(value: Value, code: &str) {
        let (output, diagnostics) = assemble(value);
        assert!(output.is_none(), "unexpected assembled pressure case");
        assert!(
            diagnostics.iter().any(|d| d.code == code),
            "{code} absent: {diagnostics:?}"
        );
    }

    fn assert_close(actual: f64, expected: f64, scale: f64) {
        // Local adapter arithmetic check; no protected solver tolerance changes.
        assert!(actual.is_finite());
        assert!(
            (actual - expected).abs() <= 128.0 * f64::EPSILON * scale,
            "actual={actual:e}; expected={expected:e}; scale={scale:e}"
        );
    }

    #[test]
    fn region_load_ledgers_are_separate_and_orientation_invariant() {
        for mask in 0..4 {
            let mut value = input();
            for index in 0..2 {
                if mask & (1 << index) != 0 {
                    let from = value["pipe_segments"][index]["from"].take();
                    value["pipe_segments"][index]["from"] =
                        value["pipe_segments"][index]["to"].take();
                    value["pipe_segments"][index]["to"] = from;
                }
            }
            let (result, diagnostics) = assemble(value);
            assert!(!has_blocking(&diagnostics), "{diagnostics:?}");
            let result = result.unwrap();
            assert_eq!(result.pipe_states.len(), 2);
            for dof in 0..18 {
                let expected_eigen = match dof {
                    0 => 1.5 * PI,
                    12 => -1.5 * PI,
                    _ => 0.0,
                };
                let expected_cap = match dof {
                    0 => -3.0 * PI,
                    12 => 3.0 * PI,
                    _ => 0.0,
                };
                assert_close(result.eigenloads[dof], expected_eigen, 3.0 * PI);
                assert_close(result.cap_loads[dof], expected_cap, 3.0 * PI);
            }
            assert_eq!(
                result.evidence[0]["member_pipe_ids"],
                json!(["pipe:A", "pipe:B"])
            );
            assert_eq!(
                result.evidence[0]["approximation"],
                "long_straight_annulus_small_strain_v2"
            );
        }
    }

    #[test]
    fn pressure_at_a_mapped_chord_uses_each_members_signed_cap() {
        let mut value = input();
        value["nodes"][2]["position"] = json!({"x":2.0, "y":0.0, "z":3.0});
        expect_rejected(value.clone(), "PRESSURE_REGION_NONCOLLINEAR");
        value["components"] = json!([{
            "id":"component:bend", "kind":"bend", "node":"node:B",
            "geometry":{"bend_pipe_ref":"pipe:B"},
            "mechanics_interface":{"solver_consumption":"mechanics_geometry_only"}
        }]);
        for reverse in [false, true] {
            if reverse {
                value["load_cases"][0]["pressure_regions"][0]["terminals"].as_array_mut().unwrap().reverse();
            }
            let (result, diagnostics) = assemble(value.clone());
            assert!(!has_blocking(&diagnostics), "{diagnostics:?}");
            let result = result.unwrap();
            for (dof, &actual) in result.assembled_loads.iter().enumerate() {
                let expected = match dof {
                    0 | 8 => -1.5 * PI,
                    6 | 14 => 1.5 * PI,
                    _ => 0.0,
                };
                assert_close(actual, expected, 3.0 * PI);
                assert_close(result.cap_loads[dof], 2.0 * expected, 3.0 * PI);
            }
        }
    }

    #[test]
    fn closure_ledger_excludes_remote_supports_and_does_not_invent_second_cap() {
        for separate in [1usize, 2, 3] {
            let mut value = input();
            for terminal in 0..2 {
                if separate & (1 << terminal) != 0 {
                    value["load_cases"][0]["pressure_regions"][0]["terminals"][terminal]
                        ["closure_transfer"] = json!("separately_supported_or_compensated");
                }
            }
            let (result, diagnostics) = assemble(value);
            assert!(!has_blocking(&diagnostics), "{diagnostics:?}");
            let result = result.unwrap();
            for (terminal, node, pressure_force) in [(0, 0, -3.0 * PI), (1, 2, 3.0 * PI)] {
                let remote = separate & (1 << terminal) != 0;
                assert_close(
                    result.cap_loads[node * 6],
                    if remote { 0.0 } else { pressure_force },
                    3.0 * PI,
                );
                let evidence = &result.evidence[0]["terminals"][terminal];
                assert_eq!(evidence["remote_closure_excluded_from_pipe_solve"], remote);
                if remote {
                    assert_close(
                        evidence["remote_closure_support_reaction_global_n"][0]
                            .as_f64()
                            .unwrap(),
                        -pressure_force,
                        3.0 * PI,
                    );
                }
            }
            assert_close(result.eigenloads[0], 1.5 * PI, 3.0 * PI);
        }
    }

    #[test]
    fn unequal_wall_and_material_preserve_bore_caps_and_local_poisson_loads() {
        let mut value = input();
        value["materials"].as_array_mut().unwrap().push(
            json!({"id":"material:B","constitutive_basis":MATERIAL_BASIS,
            "elastic_modulus":{"value":240.0,"unit":"Pa"},"poisson_ratio":{"value":0.1,"unit":"1"},
            "shear_modulus":{"value":240.0/2.2,"unit":"Pa"}}),
        );
        value["pipe_segments"][1]["material"] = json!("material:B");
        value["pipe_segments"][1]["section"]["outside_diameter"]["value"] = json!(6.0);
        value["pipe_segments"][1]["section"]["wall_thickness"]["value"] = json!(2.0);
        let (result, diagnostics) = assemble(value);
        assert!(!has_blocking(&diagnostics), "{diagnostics:?}");
        let result = result.unwrap();
        assert_close(result.cap_loads[0], -3.0 * PI, 3.0 * PI);
        assert_close(result.cap_loads[12], 3.0 * PI, 3.0 * PI);
        assert_close(result.eigenloads[6], -0.9 * PI, 3.0 * PI);
        assert_close(
            result.pipe_states[&1].sections.nominal().wall_area_m2(),
            8.0 * PI,
            8.0 * PI,
        );
        assert_eq!(result.evidence[0]["materials"][1]["E_pa"], 240.0);
    }

    #[test]
    fn zero_poisson_limit_does_not_include_thermal_load() {
        // T4-U0: the input's p = +3 replaces the former p = -3, which v2
        // refused by name (B7b deleted v2; see
        // `negative_pressure_assembles_under_the_current_contract`);
        // the cap load at node A is -p*Ai = -3*pi with Ai = pi.
        let mut value = input();
        value["materials"][0]["poisson_ratio"]["value"] = json!(0.0);
        value["materials"][0]["shear_modulus"]["value"] = json!(60.0);
        value["materials"][0]["thermal_expansion_coefficient"] =
            json!({"value":0.00001,"unit":"1/K"});
        value["load_cases"][0]["primitive_loads"] = json!([{"id":"thermal:A","category":"thermal","dimension":"temperature_interval",
            "target":{"type":"element","pipe":"pipe:A"},"direction":"global_x","magnitude":{"value":20.0,"unit":"K"}}]);
        let (result, diagnostics) = assemble(value);
        assert!(!has_blocking(&diagnostics), "{diagnostics:?}");
        let result = result.unwrap();
        assert!(result.eigenloads.iter().all(|value| *value == 0.0));
        assert_close(result.cap_loads[0], -3.0 * PI, 3.0 * PI);
    }

    /// T4-U0 A2.6 under the current contract: B7b deleted v2's named refusal of
    /// p < 0; `3.0.0/exact_pressure_v3` assembles a negative differential (its
    /// external-pressure stability is not assessed, as its formulation states)
    /// and both signed zeros, with no negative-pressure finding.
    #[test]
    fn negative_pressure_assembles_under_the_current_contract() {
        for pressure in [-3.0, -5e-324, -0.0, 0.0] {
            let mut value = input();
            value["load_cases"][0]["pressure_regions"][0]["pressure"]["value"] = json!(pressure);
            let (result, diagnostics) = assemble(value);
            assert!(
                !diagnostics.iter().any(|d| d.code == "PRESSURE_REGION_PRESSURE_NEGATIVE"),
                "{pressure:e}: {diagnostics:?}"
            );
            assert!(!has_blocking(&diagnostics), "{pressure:e}: {diagnostics:?}");
            let result = result.expect("the current contract assembles a signed pressure");
            if pressure == 0.0 {
                assert!(result.cap_loads.iter().all(|value| *value == 0.0));
            }
        }
    }

    fn pipe_state(region_id: &str) -> ExactPressurePipeState {
        ExactPressurePipeState {
            region_id: region_id.to_string(),
            sections: ExactSectionBases::derive(4.0, 1.0, 0.0, 0.0).unwrap(),
            pressure: InternalDifferentialPressure::new(3.0).unwrap(),
            material: IsotropicENu::new(120.0, 0.25).unwrap(),
            eigenload_pair: [0.0, 0.0],
            arc: None,
            elongation_included: true,
        }
    }

    /// T4-U0 A3 (Option 1): pins the recovery decision only. Its call site
    /// (`lib.rs`'s `append_exact_pressure_results`, reached only for a member
    /// of an exact pressure region) is unreachable through the public entry
    /// until T4-U2a lifts the component refusal; the end-to-end wiring test (no
    /// panic, named refusal, no maximum row) lands with T4-U2a.
    #[test]
    fn region_member_without_straight_recovery_is_refused_by_name() {
        let state = pipe_state("region:A");
        let mechanical = [0.0; 12];
        // A curved (realized) bend in a region: no straight mechanical recovery.
        let mut diagnostics = Vec::new();
        assert!(
            exact_member_recovery(&mut diagnostics, "case:A", "pipe:bend", &state, None).is_none(),
            "a region member without straight recovery is not recovered"
        );
        assert_eq!(diagnostics.len(), 1, "{diagnostics:?}");
        let refusal = &diagnostics[0];
        assert_eq!(refusal.code, "EXACT_PRESSURE_REGION_MEMBER_NOT_STRAIGHT");
        assert_eq!(refusal.severity, "blocking");
        assert_eq!(refusal.affected_refs, ["case:A", "region:A", "pipe:bend"]);
        assert_eq!(
            refusal.id,
            "diagnostic:pressure-runtime:case-A-region-A-pipe-bend:EXACT_PRESSURE_REGION_MEMBER_NOT_STRAIGHT"
        );
        assert_eq!(
            refusal.source.as_deref(),
            Some("core/product_physics/src/pressure_runtime.rs")
        );
        assert!(refusal.message.ends_with("it is refused, not recovered on its chord"));
        // A straight region member recovers from its own mechanical actions,
        // with no finding.
        let mut diagnostics = Vec::new();
        let actions = exact_member_recovery(
            &mut diagnostics,
            "case:A",
            "pipe:A",
            &state,
            Some(&mechanical),
        )
        .expect("a straight region member recovers");
        assert!(std::ptr::eq(actions, &mechanical[..]));
        assert!(diagnostics.is_empty(), "{diagnostics:?}");
    }

    #[test]
    fn profile_dispatch_requires_explicit_regions_and_refuses_legacy_pressure() {
        let mut missing = input();
        missing["load_cases"][0]
            .as_object_mut()
            .unwrap()
            .remove("pressure_regions");
        if crate::replaying() {
            expect_rejected(missing, "EXACT_PRESSURE_REGIONS_REQUIRED");
        } else {
            assert!(assemble(missing).0.unwrap().pipe_states.is_empty());
        }
        let mut mixed = input();
        mixed["load_cases"].as_array_mut().unwrap().push(json!({"id":"case:B","primitive_loads":[]}));
        expect_rejected(mixed, "EXACT_PRESSURE_REGIONS_REQUIRED");
        let mut empty = input();
        empty["load_cases"][0]["pressure_regions"] = json!([]);
        assert!(assemble(empty).0.unwrap().pipe_states.is_empty());
        // Regions without the contract (B7b: the current document's pressure-free
        // form) are a namespace mismatch, never ignored.
        let mut old = input();
        old.as_object_mut().unwrap().remove("pressure_contract");
        for pipe in old["pipe_segments"].as_array_mut().unwrap() {
            pipe["section"].as_object_mut().unwrap().remove("corrosion_allowance");
        }
        expect_rejected(old, "PREVIEW_CONTRACT_VERSION_MISMATCH");
        let mut old = input();
        old.as_object_mut().unwrap().remove("pressure_contract");
        for pipe in old["pipe_segments"].as_array_mut().unwrap() {
            pipe["section"].as_object_mut().unwrap().remove("corrosion_allowance");
        }
        old["load_cases"][0]
            .as_object_mut()
            .unwrap()
            .remove("pressure_regions");
        old["load_cases"][0]["primitive_loads"] = json!([{"id":"pressure:A","category":"pressure","dimension":"pressure",
            "target":{"type":"element","pipe":"pipe:A"},"direction":"global_x","magnitude":{"value":3.0,"unit":"Pa"}}]);
        let mut diagnostics = Vec::new();
        validate_profile(&parse(old.clone()), &mut diagnostics);
        assert!(diagnostics
            .iter()
            .any(|d| d.code == "PRESSURE_MODEL_REAUTHOR_REQUIRED"));
        // Retired product-wide (U3, D-2 A1): a zero-valued pressure primitive is
        // refused too, by the same code, with the re-author text.
        old["load_cases"][0]["primitive_loads"][0]["magnitude"]["value"] = json!(0.0);
        diagnostics.clear();
        validate_profile(&parse(old.clone()), &mut diagnostics);
        assert_eq!(diagnostics.len(), 1, "{diagnostics:?}");
        assert_eq!(diagnostics[0].code, "PRESSURE_MODEL_REAUTHOR_REQUIRED");
        // B7b A5: the re-author text names the current contract.
        assert!(diagnostics[0].message.contains("3.0.0/exact_pressure_v3"), "{}", diagnostics[0].message);
        // Without the primitive, the 0.9.0 document is pressure-free and admitted.
        old["load_cases"][0]["primitive_loads"] = json!([]);
        diagnostics.clear();
        validate_profile(&parse(old.clone()), &mut diagnostics);
        assert!(diagnostics.is_empty(), "{diagnostics:?}");
        // B7a: the retired 0.1.0 and 0.2.0 are refused by name with the re-author text,
        // with or without a contract; nothing is migrated or reinterpreted.
        for retired in crate::RETIRED_MODEL_SCHEMA_VERSIONS {
            let mut value = old.clone();
            value["schema_version"] = json!(retired);
            diagnostics.clear();
            validate_profile(&parse(value), &mut diagnostics);
            assert_eq!(diagnostics.iter().map(|d| d.code.as_str()).collect::<Vec<_>>(), [crate::MODEL_SCHEMA_VERSION_RETIRED], "{retired}: {diagnostics:?}");
            assert_eq!(diagnostics[0].affected_refs, ["schema_version"]);
            assert!(diagnostics[0].message.contains(retired) && diagnostics[0].message.contains("re-author"), "{}", diagnostics[0].message);
        }
        // An unknown contract stays unsupported on the current document; the two
        // retired labels (1.0.0/legacy_pressure_v1 and, since B7b,
        // 2.0.0/exact_straight_pressure_v2) take the re-author code below.
        let mut unknown = input();
        unknown["pressure_contract"] = json!({"version":"1.0.1","mode":"legacy_pressure_v1"});
        expect_rejected(unknown, "PRESSURE_CONTRACT_UNSUPPORTED");
        // B7b deleted RV127 N-7's 0.3.0-era namespace pins (their documents are
        // retired by version, above); the retired labels' refusal is checked below.
    }

    /// U3 (D-2 A1): the retired 1.0.0/legacy_pressure_v1 label is refused with
    /// the re-author code; B7b: so is the retired 2.0.0/exact_straight_pressure_v2
    /// label. Either can only appear on the current 0.9.0 document now.
    #[test]
    fn retired_legacy_pressure_label_takes_the_reauthor_code() {
        for label in [
            json!({"version":"1.0.0","mode":"legacy_pressure_v1"}),
            json!({"version":"2.0.0","mode":"exact_straight_pressure_v2"}),
        ] {
            let mut labelled = input();
            labelled["pressure_contract"] = label.clone();
            labelled["load_cases"][0].as_object_mut().unwrap().remove("pressure_regions");
            let mut diagnostics = Vec::new();
            validate_profile(&parse(labelled), &mut diagnostics);
            assert_eq!(
                diagnostics.iter().map(|d| d.code.as_str()).collect::<Vec<_>>(),
                ["PRESSURE_MODEL_REAUTHOR_REQUIRED"],
                "{label}: {diagnostics:?}"
            );
            assert_eq!(diagnostics[0].affected_refs, ["pressure_contract"]);
            assert!(diagnostics[0].message.contains("retired") && diagnostics[0].message.contains("3.0.0/exact_pressure_v3"));
        }
    }

    #[test]
    fn malformed_pressure_namespaces_and_competing_selectors_never_fall_back() {
        let mut value = input();
        value["pressure_contract"]["unexpected"] = json!(true);
        assert!(serde_json::from_value::<PreviewModel>(value).is_err());
        let mut value = input();
        value["load_cases"][0]["pressure_regions"][0]["terminals"][0]["guessed_closure"] =
            json!(true);
        assert!(serde_json::from_value::<PreviewModel>(value).is_err());
        for (category, dimension) in [("pressure", "force"), ("occasional", "pressure")] {
            let mut value = input();
            value["load_cases"][0]["primitive_loads"] = json!([{"id":"pressure:A","category":category,"dimension":dimension,
                "target":{"type":"element","pipe":"pipe:A"},"direction":"global_x","magnitude":{"value":0.0,"unit":"Pa"}}]);
            expect_rejected(value, "EXACT_PRESSURE_REQUIRES_REGION");
        }
    }

    #[test]
    fn explicit_terminals_members_and_pressure_basis_are_required() {
        let mutations = [
            (
                "/load_cases/0/pressure_regions/0/terminals/0/closure_transfer",
                json!("invented_default"),
                "PRESSURE_TERMINAL_CLOSURE_INVALID",
            ),
            (
                "/load_cases/0/pressure_regions/0/terminals",
                json!([]),
                "PRESSURE_TERMINALS_INVALID",
            ),
            (
                "/load_cases/0/pressure_regions/0/terminals/0/node_ref",
                json!("node:unknown"),
                "PRESSURE_TERMINAL_NODE_UNKNOWN",
            ),
            (
                "/load_cases/0/pressure_regions/0/terminals/1/node_ref",
                json!("node:A"),
                "PRESSURE_TERMINALS_INVALID",
            ),
            (
                "/load_cases/0/pressure_regions/0/member_pipe_ids",
                json!(["pipe:missing"]),
                "PRESSURE_REGION_MEMBER_UNKNOWN",
            ),
            (
                "/load_cases/0/pressure_regions/0/member_pipe_ids",
                json!(["pipe:A", "pipe:A"]),
                "PRESSURE_REGION_MEMBERS_INVALID",
            ),
            (
                "/load_cases/0/pressure_regions/0/pressure_basis",
                json!("external_pressure"),
                "PRESSURE_REGION_BASIS_UNSUPPORTED",
            ),
        ];
        for (pointer, replacement, code) in mutations {
            let mut value = input();
            *value.pointer_mut(pointer).unwrap() = replacement;
            expect_rejected(value, code);
        }
    }

    #[test]
    fn chain_geometry_and_region_ownership_reject_ambiguous_composition() {
        let mut value = input();
        value["nodes"][1]["position"]["y"] = json!(0.1);
        expect_rejected(value, "PRESSURE_REGION_NONCOLLINEAR");
        let mut value = input();
        value["nodes"][1]["position"]["x"] = json!(6.0);
        expect_rejected(value, "PRESSURE_REGION_NONCOLLINEAR");
        let mut value = input();
        value["pipe_segments"][1]["section"]["wall_thickness"]["value"] = json!(0.5);
        expect_rejected(value, "PRESSURE_REGION_BORE_MISMATCH");
        let mut value = input();
        let mut duplicate = value["load_cases"][0]["pressure_regions"][0].clone();
        duplicate["id"] = json!("region:B");
        value["load_cases"][0]["pressure_regions"]
            .as_array_mut()
            .unwrap()
            .push(duplicate);
        expect_rejected(value, "PRESSURE_REGION_PIPE_OVERLAP");
        let mut value = input();
        value["nodes"]
            .as_array_mut()
            .unwrap()
            .push(json!({"id":"node:D","position":{"x":2.0,"y":0.0,"z":2.0}}));
        let mut branch = value["pipe_segments"][0].clone();
        branch["id"] = json!("pipe:D");
        branch["from"] = json!("node:B");
        branch["to"] = json!("node:D");
        value["pipe_segments"].as_array_mut().unwrap().push(branch);
        expect_rejected(value, "PRESSURE_REGION_INTERNAL_BRANCH");
    }

    #[test]
    fn normalized_unit_path_and_nonrepresentable_output_are_explicit() {
        let mut value = input();
        value["load_cases"][0]["pressure_regions"][0]["pressure"] =
            json!({"value":3.0,"unit":"MPa"});
        let mut model = parse(value);
        let mut diagnostics = Vec::new();
        normalize_region_units(&mut model, &mut diagnostics);
        assert!(!has_blocking(&diagnostics), "{diagnostics:?}");
        let pressure = model.load_cases[0].pressure_regions.as_ref().unwrap()[0]
            .pressure
            .as_ref()
            .unwrap();
        assert_eq!(pressure.unit, "Pa");
        assert_eq!(pressure.value, 3e6);
        let mut value = input();
        value["load_cases"][0]["pressure_regions"][0]["pressure"]["value"] = json!(f64::MAX);
        expect_rejected(value, "EXACT_PRESSURE_OUTPUT_UNREPRESENTABLE");
    }

    #[test]
    fn region_identity_and_pipe_ownership_are_scoped_to_the_case() {
        let mut value = input();
        let mut second = value["load_cases"][0].clone();
        second["id"] = json!("case:B");
        second["pressure_regions"][0]["id"] = json!("region:B");
        value["load_cases"].as_array_mut().unwrap().push(second);
        let mut diagnostics = Vec::new();
        validate_profile(&parse(value.clone()), &mut diagnostics);
        assert!(!has_blocking(&diagnostics), "{diagnostics:?}");
        value["load_cases"][1]["pressure_regions"][0]["id"] = json!("region:A");
        validate_profile(&parse(value.clone()), &mut diagnostics);
        assert!(!has_blocking(&diagnostics), "{diagnostics:?}");
        let duplicate = value["load_cases"][0]["pressure_regions"][0].clone();
        value["load_cases"][0]["pressure_regions"]
            .as_array_mut()
            .unwrap()
            .push(duplicate);
        validate_profile(&parse(value), &mut diagnostics);
        assert!(diagnostics
            .iter()
            .any(|d| d.code == "PRESSURE_REGION_ID_DUPLICATE"));
    }

    #[test]
    fn generic_node_and_support_row_suffix_collisions_block_exact_publication() {
        for kind in ["node", "support"] {
            let mut value = input();
            if kind == "node" {
                let mut node = value["nodes"][0].clone();
                node["id"] = json!("node-A");
                value["nodes"].as_array_mut().unwrap().push(node);
            } else {
                value["supports"] = json!([
                    {"id":"support:A","node":"node:A","restraints":["UX"]},
                    {"id":"support-A","node":"node:C","restraints":["UX"]}
                ]);
            }
            let mut diagnostics = Vec::new();
            validate_profile(&parse(value), &mut diagnostics);
            assert!(
                diagnostics.iter().any(|finding| {
                    finding.code == "EXACT_PRESSURE_RESULT_ID_COLLISION"
                        && finding
                            .affected_refs
                            .iter()
                            .any(|reference| reference == kind)
                }),
                "{diagnostics:?}"
            );
        }
    }
}

#[cfg(test)]
mod grouping_identity_tests {
    use super::*;
    use crate::pressure_exact::SourceAnnulus;
    #[test]
    fn source_bore_identity_does_not_round_distinct_sources_to_match() {
        let a = SourceAnnulus::from_od_wall(5.0 / 32.0, 1.0 / 64.0).unwrap();
        let b = SourceAnnulus::from_od_wall(3.0 / 16.0, 1.0 / 32.0).unwrap();
        assert_eq!(a.source_bore_key(), b.source_bore_key());
        let wall = 1e-12_f64;
        let c = SourceAnnulus::from_od_wall(0.12, wall).unwrap();
        let d = SourceAnnulus::from_od_wall(0.12, f64::from_bits(wall.to_bits() + 1)).unwrap();
        assert_eq!(c.inner_radius_m(), d.inner_radius_m());
        assert_ne!(c.source_bore_key(), d.source_bore_key());
    }
    #[test]
    fn either_source_known_zero_direction_sign_contributes_no_force_group() {
        let sections = ExactSectionBases::derive(0.12, 0.01, 0.0, 0.0).unwrap();
        let material = IsotropicENu::new(200e9, 0.3).unwrap();
        let pressure = InternalDifferentialPressure::new(2e6).unwrap();
        let state = ExactPressurePipeState {
            region_id: "r".to_string(),
            sections,
            material,
            pressure,
            eigenload_pair: sections.poisson_eigenload_pair(material, pressure).unwrap(),
            arc: None,
            elongation_included: true,
        };
        let mut groups = BTreeMap::new();
        for zero in [-0.0, 0.0] {
            add_factor_term(&mut groups, 0, &state, zero, true, 1.0, "r", "p", "terminal_cap");
        }
        assert!(groups.is_empty());
    }
    /// K-D5 "One ε": a formed direction component whose binary64 fold is
    /// zero is kept, both signs in the one zero-magnitude group with their
    /// signed coefficients, and its group value is zero.
    #[test]
    fn a_formed_direction_folded_to_zero_keeps_its_force_group() {
        let sections = ExactSectionBases::derive(0.12, 0.01, 0.0, 0.0).unwrap();
        let annulus = sections.reduced();
        let material = IsotropicENu::new(200e9, 0.3).unwrap();
        let pressure = InternalDifferentialPressure::new(2e6).unwrap();
        let state = ExactPressurePipeState {
            region_id: "r".to_string(),
            sections,
            material,
            pressure,
            eigenload_pair: [0.0, 0.0],
            arc: None,
            elongation_included: true,
        };
        let mut groups = BTreeMap::new();
        for zero in [-0.0, 0.0] {
            add_factor_term(&mut groups, 0, &state, zero, false, 1.0, "r", "p", "bend_cap_removed");
        }
        assert_eq!(groups.len(), 1);
        let group = groups.values().next().unwrap();
        assert_eq!(group.direction.to_bits(), 0.0_f64.to_bits());
        assert_eq!(group.terms.iter().map(|term| term.0).collect::<Vec<_>>(), [-1.0, 1.0]);
        assert_eq!(annulus.pressure_group_value(pressure, 0.0, group.direction).unwrap(), 0.0);
    }
}

#[cfg(test)]
mod cancellation_exception_tests {
    //! The term-structure part of the cancellation-screen exception's family,
    //! one excluded kind at a time, on groups formed as the producer forms them.
    use super::*;

    const X: f64 = 1.0;

    fn state(od: f64) -> ExactPressurePipeState {
        let sections = ExactSectionBases::derive(od, 0.01, 0.0, 0.0).unwrap();
        let material = IsotropicENu::new(200e9, 0.3).unwrap();
        let pressure = InternalDifferentialPressure::new(2e6).unwrap();
        ExactPressurePipeState {
            region_id: "r".to_string(),
            sections,
            material,
            pressure,
            eigenload_pair: sections.poisson_eigenload_pair(material, pressure).unwrap(),
            arc: None,
            elongation_included: false,
        }
    }

    type Terminals = Vec<(Option<&'static str>, usize, bool)>;
    type Members = Vec<ExceptionMember<'static>>;
    type Directions = Vec<[f64; 3]>;

    fn member(pipe: &'static str, region: &'static str, ends: [usize; 2], index: usize) -> ExceptionMember<'static> {
        ExceptionMember { pipe, region, ends, index }
    }

    /// Region "r"'s chain A(0)-M(1)-B(2), as `exception_chains` forms it.
    fn chain_r() -> ExceptionChain<'static> {
        ExceptionChain { region: "r", steps: vec![("p:A-M", [0, 1]), ("p:M-B", [1, 2])] }
    }

    fn eligible(terminals: &Terminals, members: &Members, groups: &BTreeMap<FactorKey, FactorGroup>, directions: &Directions) -> bool {
        eligible_with(&[chain_r()], terminals, members, groups, directions)
    }

    fn eligible_with(chains: &[ExceptionChain<'_>], terminals: &Terminals, members: &Members, groups: &BTreeMap<FactorKey, FactorGroup>, directions: &Directions) -> bool {
        cancellation_exception_terms_eligible(terminals, members, chains, groups, |index| directions.get(index).copied())
    }

    /// A closed run A(0)-M(1)-B(2) of region "r" along x, outside diameters
    /// one ulp apart, both terminals transferring: the exception's family.
    /// Each member's y and z components are source-known zeros, so no group
    /// is formed there.
    fn closed_run() -> (Terminals, Members, BTreeMap<FactorKey, FactorGroup>, Directions) {
        let (a, b) = (state(0.12), state(f64::from_bits(0.12_f64.to_bits() + 1)));
        let mut groups = BTreeMap::new();
        add_factor_term(&mut groups, 0, &a, X, false, 1.0, "r", "p:A-M", "poisson_eigen");
        add_factor_term(&mut groups, 0, &a, X, false, -1.0, "r", "p:A-M", "terminal_cap");
        add_factor_term(&mut groups, DOF_PER_NODE, &a, X, false, -1.0, "r", "p:A-M", "poisson_eigen");
        add_factor_term(&mut groups, DOF_PER_NODE, &b, X, false, 1.0, "r", "p:M-B", "poisson_eigen");
        add_factor_term(&mut groups, 2 * DOF_PER_NODE, &b, X, false, -1.0, "r", "p:M-B", "poisson_eigen");
        add_factor_term(&mut groups, 2 * DOF_PER_NODE, &b, X, false, 1.0, "r", "p:M-B", "terminal_cap");
        let members = vec![member("p:A-M", "r", [0, 1], 0), member("p:M-B", "r", [1, 2], 1)];
        (vec![(Some("r"), 0, true), (Some("r"), 2, true)], members, groups, vec![[X, 0.0, 0.0], [X, 0.0, 0.0]])
    }

    /// The reviewer's chain at its first interior node M: A-M along x (y a
    /// source-known zero, its term omitted), M-B with a small nonzero y. At M's
    /// y axis only M-B's term is formed.
    fn axis_zero_run() -> (Terminals, Members, BTreeMap<FactorKey, FactorGroup>, Directions) {
        let (terminals, members, mut groups, mut directions) = closed_run();
        let b = state(f64::from_bits(0.12_f64.to_bits() + 1));
        let y = 1e-13;
        directions[1] = [X, y, 0.0];
        add_factor_term(&mut groups, DOF_PER_NODE + 1, &b, y, false, 1.0, "r", "p:M-B", "poisson_eigen");
        add_factor_term(&mut groups, 2 * DOF_PER_NODE + 1, &b, y, false, -1.0, "r", "p:M-B", "poisson_eigen");
        add_factor_term(&mut groups, 2 * DOF_PER_NODE + 1, &b, y, false, 1.0, "r", "p:M-B", "terminal_cap");
        (terminals, members, groups, directions)
    }

    #[test]
    fn a_closed_straight_run_is_of_the_family() {
        let (terminals, members, groups, directions) = closed_run();
        assert!(eligible(&terminals, &members, &groups, &directions));
        // One member's term alone on an axis where the other's formed component is exactly zero.
        let (terminals, members, groups, directions) = axis_zero_run();
        assert!(eligible(&terminals, &members, &groups, &directions));
        // A formed component of -0.0 is exactly zero too.
        let mut negative = directions.clone();
        negative[0][1] = -0.0;
        assert!(eligible(&terminals, &members, &groups, &negative));
    }

    #[test]
    fn a_missing_term_whose_partner_component_is_not_exactly_zero_leaves_the_family() {
        // M's y axis holds M-B's term alone, but A-M's formed y component is not zero.
        let (terminals, members, groups, mut directions) = axis_zero_run();
        for y in [f64::from_bits(1), 1e-300, 1e-13] {
            directions[0][1] = y;
            assert!(!eligible(&terminals, &members, &groups, &directions), "{y}");
        }
        // Both terms absent on an axis where a component is nonzero.
        let (terminals, members, groups, mut directions) = closed_run();
        directions[1][2] = 1e-13;
        assert!(!eligible(&terminals, &members, &groups, &directions));
        // A member's term removed where its component is the nonzero x.
        let (terminals, members, mut groups, directions) = closed_run();
        let key = *groups.keys().find(|key| key.0 == DOF_PER_NODE).unwrap();
        groups.get_mut(&key).unwrap().terms.retain(|term| term.2 != "p:A-M");
        assert!(!eligible(&terminals, &members, &groups, &directions));
        // A member whose direction cannot be formed.
        let (terminals, members, groups, mut directions) = axis_zero_run();
        directions.truncate(0);
        assert!(!eligible(&terminals, &members, &groups, &directions));
    }

    #[test]
    fn every_other_kind_of_term_or_node_role_leaves_the_family() {
        let a = state(0.12);
        let bent = state(0.12);
        type Change = Box<dyn Fn(&mut Terminals, &mut Members, &mut BTreeMap<FactorKey, FactorGroup>)>;
        // Each foreign structure on the run with M's lone y term (`axis_zero_run`),
        // and, where it can stand there, as the lone term of an axis whose other
        // member's component is exactly zero (M's z axis, both members' z zero).
        let cases: Vec<(&str, Change)> = vec![
            // A terminal that does not transfer: its member's uncancelled cap.
            ("uncancelled terminal cap", Box::new(|terminals, _, groups| {
                terminals[1].2 = false;
                let key = *groups.keys().find(|key| key.0 == 2 * DOF_PER_NODE).unwrap();
                groups.get_mut(&key).unwrap().terms.retain(|term| term.3 != "terminal_cap");
            })),
            ("uncancelled terminal cap on the lone-term axis", Box::new(|terminals, _, groups| {
                terminals[1].2 = false;
                let key = *groups.keys().find(|key| key.0 == 2 * DOF_PER_NODE + 1).unwrap();
                groups.get_mut(&key).unwrap().terms.retain(|term| term.3 != "terminal_cap");
            })),
            ("kink remainder", Box::new(move |_, _, groups| add_factor_term(groups, DOF_PER_NODE, &a, X, false, 1.0, "r", "p:A-M", "kink_remainder"))),
            ("kink remainder alone on a zero axis", Box::new(move |_, _, groups| add_factor_term(groups, DOF_PER_NODE + 2, &state(0.12), 0.5, false, 1.0, "r", "p:A-M", "kink_remainder"))),
            ("bend term", Box::new(move |_, _, groups| add_factor_term(groups, DOF_PER_NODE, &bent, 0.5, false, 1.0, "r", "p:BEND", "bend_cap_removed"))),
            ("bend term of a member alone on a zero axis", Box::new(|_, _, groups| add_factor_term(groups, DOF_PER_NODE + 2, &state(0.12), 0.5, false, 1.0, "r", "p:M-B", "bend_cap_removed"))),
            ("terminal cap at an interior node alone on a zero axis", Box::new(|_, _, groups| add_factor_term(groups, DOF_PER_NODE + 2, &state(0.12), 0.5, false, 1.0, "r", "p:M-B", "terminal_cap"))),
            ("joint face cap", Box::new(|_, _, groups| add_factor_term(groups, 2 * DOF_PER_NODE, &state(0.12), X, false, 1.0, "r", "p:M-B", "joint_face_cap"))),
            ("joint face cap alone on a zero axis", Box::new(|_, _, groups| add_factor_term(groups, DOF_PER_NODE + 2, &state(0.12), 0.5, false, 1.0, "r", "p:M-B", "joint_face_cap"))),
            ("joint effective area", Box::new(|_, _, groups| {
                groups.insert((2 * DOF_PER_NODE, 2e6_f64.to_bits(), FactorArea::Joint(0.004_f64.to_bits()), X.to_bits()),
                    FactorGroup { geometry: None, pressure: InternalDifferentialPressure::new(2e6).unwrap(), direction: X, terms: vec![(1.0, "r".into(), "c:J".into(), "joint_effective_area")] });
            })),
            ("joint effective area alone on a zero axis", Box::new(|_, _, groups| {
                groups.insert((DOF_PER_NODE + 2, 2e6_f64.to_bits(), FactorArea::Joint(0.004_f64.to_bits()), 0.5_f64.to_bits()),
                    FactorGroup { geometry: None, pressure: InternalDifferentialPressure::new(2e6).unwrap(), direction: 0.5, terms: vec![(1.0, "r".into(), "c:J".into(), "joint_effective_area")] });
            })),
            ("second region's term at an interior node", Box::new(|_, members, groups| {
                members.push(member("p:M-C", "s", [1, 3], 2));
                add_factor_term(groups, DOF_PER_NODE, &state(0.2), X, false, 1.0, "s", "p:M-C", "poisson_eigen");
            })),
            ("second region's member alone on a zero axis (a crossing region)", Box::new(|_, members, groups| {
                members.push(member("p:M-C", "s", [1, 3], 2));
                add_factor_term(groups, DOF_PER_NODE + 2, &state(0.12), X, false, 1.0, "s", "p:M-C", "poisson_eigen");
            })),
            ("a crossing region's two members alone on a zero axis", Box::new(|_, members, groups| {
                members.push(member("p:M-C", "s", [1, 3], 2));
                members.push(member("p:D-M", "s", [4, 1], 3));
                add_factor_term(groups, DOF_PER_NODE + 2, &state(0.12), X, false, 1.0, "s", "p:M-C", "poisson_eigen");
                add_factor_term(groups, DOF_PER_NODE + 2, &state(0.12), X, false, -1.0, "s", "p:D-M", "poisson_eigen");
            })),
            ("a third member at an interior node", Box::new(|_, members, groups| {
                members.push(member("p:M-C", "r", [1, 3], 2));
                add_factor_term(groups, DOF_PER_NODE, &state(0.2), X, false, 1.0, "r", "p:M-C", "poisson_eigen");
            })),
            ("a third member (a tee) alone on a zero axis", Box::new(|_, members, groups| {
                members.push(member("p:M-C", "r", [1, 3], 2));
                add_factor_term(groups, DOF_PER_NODE + 2, &state(0.12), X, false, 1.0, "r", "p:M-C", "poisson_eigen");
            })),
            ("a term of a pipe that is not one of the two members", Box::new(|_, _, groups| add_factor_term(groups, DOF_PER_NODE + 2, &state(0.12), X, false, 1.0, "r", "p:elsewhere", "poisson_eigen"))),
            ("one member's two terms on one axis", Box::new(|_, _, groups| add_factor_term(groups, DOF_PER_NODE + 1, &state(0.2), 1e-13, false, 1.0, "r", "p:M-B", "poisson_eigen"))),
            ("junction of regions at a terminal", Box::new(|terminals, members, groups| {
                terminals.push((Some("s"), 2, true));
                members.push(member("p:B-C", "s", [2, 3], 2));
                let other = state(0.14);
                add_factor_term(groups, 2 * DOF_PER_NODE, &other, X, false, 1.0, "s", "p:B-C", "poisson_eigen");
                add_factor_term(groups, 2 * DOF_PER_NODE, &other, X, false, -1.0, "s", "p:B-C", "terminal_cap");
            })),
            ("a reducer step (junction closure) at the interior node", Box::new(|terminals, members, groups| {
                terminals.push((Some("s"), 1, true));
                members.push(member("p:M-C", "s", [1, 3], 2));
                let other = state(0.14);
                add_factor_term(groups, DOF_PER_NODE + 2, &other, X, false, 1.0, "s", "p:M-C", "poisson_eigen");
                add_factor_term(groups, DOF_PER_NODE + 2, &other, X, false, -1.0, "s", "p:M-C", "terminal_cap");
            })),
            ("pressure moment", Box::new(|_, _, groups| add_factor_term(groups, DOF_PER_NODE + 3, &state(0.12), X, false, 1.0, "r", "p:A-M", "poisson_eigen"))),
        ];
        for (label, change) in cases {
            let (mut terminals, mut members, mut groups, mut directions) = axis_zero_run();
            directions.extend([[0.0, 0.0, X], [0.0, 0.0, X]]);
            change(&mut terminals, &mut members, &mut groups);
            assert!(!eligible(&terminals, &members, &groups, &directions), "{label}");
        }
    }

    /// The third review's predicate test, maintained: every group at the
    /// interior node M removed (both members, the nonzero x and y terms).
    /// The node is enumerated from the chain, not from the groups, so its
    /// absent terms are examined and the case leaves the family.
    #[test]
    fn a_whole_interior_node_omitted_leaves_the_family() {
        let (terminals, members, mut groups, directions) = axis_zero_run();
        assert!(eligible(&terminals, &members, &groups, &directions));
        groups.retain(|key, _| key.0 / DOF_PER_NODE != 1);
        assert!(!eligible(&terminals, &members, &groups, &directions));
        // Both terms of M's x axis removed, the y axis left: the x components are not zero.
        let (terminals, members, mut groups, directions) = axis_zero_run();
        groups.retain(|key, _| key.0 != DOF_PER_NODE);
        assert!(!eligible(&terminals, &members, &groups, &directions));
        // Without the chain, M's groups stand at a node that is no chain's interior node.
        let (terminals, members, groups, directions) = axis_zero_run();
        assert!(!eligible_with(&[], &terminals, &members, &groups, &directions));
        // A chain whose steps do not meet, or that names a member that does not meet there.
        let broken = ExceptionChain { region: "r", steps: vec![("p:A-M", [0, 1]), ("p:M-B", [3, 2])] };
        assert!(!eligible_with(&[broken], &terminals, &members, &groups, &directions));
        let foreign = ExceptionChain { region: "r", steps: vec![("p:A-M", [0, 1]), ("p:elsewhere", [1, 2])] };
        assert!(!eligible_with(&[foreign], &terminals, &members, &groups, &directions));
    }

    /// A run A(0)-M(1)-N(2)-B(3) along x, outside diameters one ulp apart
    /// member to member, and a second region's run C(4)-D(5)-E(6) along x:
    /// each interior node omitted whole, one at a time.
    #[test]
    fn one_interior_node_omitted_of_several_or_in_a_second_region_leaves_the_family() {
        let od = |ulps: u64| f64::from_bits(0.12_f64.to_bits() + ulps);
        let build = || {
            let mut groups = BTreeMap::new();
            for (ulps, region, pipe, [i, j], closed) in [(0, "r", "p:A-M", [0, 1], [true, false]), (1, "r", "p:M-N", [1, 2], [false, false]),
                (2, "r", "p:N-B", [2, 3], [false, true]), (0, "s", "p:C-D", [4, 5], [true, false]), (3, "s", "p:D-E", [5, 6], [false, true])] {
                let s = state(od(ulps));
                add_factor_term(&mut groups, i * DOF_PER_NODE, &s, X, false, 1.0, region, pipe, "poisson_eigen");
                add_factor_term(&mut groups, j * DOF_PER_NODE, &s, X, false, -1.0, region, pipe, "poisson_eigen");
                if closed[0] { add_factor_term(&mut groups, i * DOF_PER_NODE, &s, X, false, -1.0, region, pipe, "terminal_cap"); }
                if closed[1] { add_factor_term(&mut groups, j * DOF_PER_NODE, &s, X, false, 1.0, region, pipe, "terminal_cap"); }
            }
            groups
        };
        let groups = build();
        let members = vec![member("p:A-M", "r", [0, 1], 0), member("p:M-N", "r", [1, 2], 1), member("p:N-B", "r", [2, 3], 2),
            member("p:C-D", "s", [4, 5], 3), member("p:D-E", "s", [5, 6], 4)];
        let terminals: Terminals = vec![(Some("r"), 0, true), (Some("r"), 3, true), (Some("s"), 4, true), (Some("s"), 6, true)];
        let chains = [ExceptionChain { region: "r", steps: vec![("p:A-M", [0, 1]), ("p:M-N", [1, 2]), ("p:N-B", [2, 3])] },
            ExceptionChain { region: "s", steps: vec![("p:C-D", [4, 5]), ("p:D-E", [5, 6])] }];
        let directions = vec![[X, 0.0, 0.0]; 5];
        assert!(eligible_with(&chains, &terminals, &members, &groups, &directions));
        for omitted in [1, 2, 5] {
            let mut without = build();
            without.retain(|key, _| key.0 / DOF_PER_NODE != omitted);
            assert!(!eligible_with(&chains, &terminals, &members, &without, &directions), "node {omitted} omitted");
        }
    }

    /// The warning's force is written by `{:e}`, and the result-export former
    /// (used for expectations in the report and desktop tests) writes the same
    /// expression. The readers do not compare against either: they parse the
    /// force's text and require the record's value.
    #[test]
    fn the_warning_s_sentence_writes_the_force_as_the_readers_re_form_it() {
        for (value, text) in [(0.2197357159078235, "2.197357159078235e-1"), (0.0, "0e0"), (f64::from_bits(1), "5e-324"), (1.0, "1e0"),
            (1234.5, "1.2345e3"), (1e22, "1e22"), (1e-7, "1e-7"), (3.637978807091713e-12, "3.637978807091713e-12"),
            (15707.963267948964, "1.5707963267948964e4"), (0.1, "1e-1"), (2.5e-310, "2.5e-310"), (123.0, "1.23e2"), (f64::MAX, "1.7976931348623157e308")] {
            assert_eq!(format!("{value:e}"), text);
            let message = cap_remainder_warning_message("case:P", "node:1", value);
            assert_eq!(message, format!("{CAP_REMAINDER_WARNING_MESSAGE} In case case:P, the retained remainder is largest relative to the pressure force on the bore at node node:1, where it is {text} N; that force is not a bound on the resulting displacement."));
            assert_eq!(message, open_pipe_stress_result_export::cap_remainder_warning_message("case:P", "node:1", value));
        }
    }

    #[test]
    fn the_consistency_bound_is_the_bore_term_the_alignment_terms_and_the_allowance() {
        let eps = f64::EPSILON;
        // Equal span and lengths: omega = 152ε per member, its cube negligible.
        assert_eq!(consistency_bound_ratio(1.0, [1.0, 1.0]), 256.0 * eps + (152.0 * eps * (1.0 + (152.0 * eps) * (152.0 * eps))) * 2.0 + 32.0 * eps);
        // A member of a millionth of the span: its own term grows with S/L.
        let short = consistency_bound_ratio(1.0, [1e-6, 1.0]);
        assert!(short > 152.0 * eps * 1e6 && short < 152.0 * eps * 1.0e6 * 1.001 + 512.0 * eps, "{short}");
        // Beyond omega = 1/2 a member's direction may differ from the chord by
        // anything up to a reversal (2), and the two members' difference by at most 2.
        let tiny = 152.0 * eps;
        assert_eq!(consistency_bound_ratio(1.0, [tiny, 1.0]), 256.0 * eps + 2.0 + 32.0 * eps);
        assert_eq!(consistency_bound_ratio(1.0, [tiny, tiny]), 256.0 * eps + 2.0 + 32.0 * eps);
    }
}

use open_pipe_stress_frame_kernel::open_pipe_stress_correct_norm;
