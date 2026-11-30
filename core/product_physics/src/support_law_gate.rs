//! The producer's gate of the nonlinear support laws (DEL-04-04's state law;
//! DEL-04-07's publication): after a case's rows are formed and before anything of it
//! is published, every published nonlinear support is checked against its own
//! law and the node balance by `open_pipe_stress_result_export::support_law`,
//! which shares no function with the code that decides states or assigns
//! forces. A case with a finding is refused with one blocking diagnostic,
//! `NONLINEAR_SUPPORT_LAW_UNMET`; the case loop's existing blocking path then
//! publishes the blocked document (`MODEL_INCOMPLETE`, no row of any case), on
//! both routes. In a held-status solve the diagnostic is the held solve's own,
//! so its combination's operand is withheld by the existing held gate.
//!
//! This adapter only reads: the case's formed rows (each nonlinear support's
//! state, displacement, relative displacement, final reaction and normal rows,
//! and the support action components), the model's support definitions (sense,
//! clearance, coefficient, normal source), the pressure-free route's withholding
//! rule (`preview_physics::ambiguous_supports`, the same predicate its render
//! applies), the reaction vector the case's rows were published from, and the
//! held-status report's named supports.
//!
//! - **What is published is what is checked.** On the pressure-free route a
//!   support whose force rows the route withholds is given no force, and its
//!   withheld rows do not enter the scale.
//! - **The node total** of each node and DOF that nonlinear supports act on is
//!   the publication basis's reaction vector at that DOF (the loop's reactions,
//!   or the confirmed state's certified reactions where the case publishes
//!   those), the solved equilibrium's residual there. A spring or variable spring
//!   hanger is assembled into the stiffness and a constant-effort support's force
//!   is a load, so the residual there is the nonlinear supports' total alone (the
//!   hand checks in `support_law_review_tests`). It is not formable only where the
//!   solve's rigid boundary restrains that DOF (which model validation refuses
//!   beside a nonlinear support, `SUPPORT_LINEAR_NONLINEAR_DOF_CONFLICT`), or the
//!   vector has no entry there; such a group is refused in an ordinary solve.
//! - **Nothing is dropped.** A support with no known state, no displacement, or
//!   (on a route that does not withhold it) no force row is given a fact the law
//!   module names: an unknown state, or a value that is not a number.
//! - **Every row of a support's own force** at its DOF beside its final reaction
//!   (its signed action component, and on the pressure-free route its support
//!   vector's component) is passed as a restatement and held equal to it.
//! - **The scale** is admitted from every published row of the case in N, N*m,
//!   mm or rad and, on the pressure-free route, the force and moment magnitudes its
//!   render will publish from each published support vector (its rows are formed
//!   later, from those vectors); never from a row as the probe altered it.
use super::*;
use open_pipe_stress_result_export::support_law as law;
use std::borrow::Cow;

/// The refusal's code, raised here (`law::CODE`; a test holds them equal).
pub(crate) const CODE: &str = "NONLINEAR_SUPPORT_LAW_UNMET";
const STATE: &str = "nonlinear_support_active_set_state_code";
const DISPLACEMENT: &str = "nonlinear_support_final_displacement";
const RELATIVE: &str = "nonlinear_support_final_relative_displacement";
const REACTION: &str = "nonlinear_support_final_reaction";
const NORMAL_INPUT: &str = "nonlinear_support_friction_normal_reaction_input";
const NORMAL_DERIVED: &str = "nonlinear_support_friction_normal_reaction_derived";
const COMPONENT: &str = "support_reaction_component_v2";
const COMPONENTS: [&str; 6] = ["Fx", "Fy", "Fz", "Mx", "My", "Mz"];
const NODAL: [&str; 6] = [
    "global_nodal_displacement_x",
    "global_nodal_displacement_y",
    "global_nodal_displacement_z",
    "global_nodal_rotation_x",
    "global_nodal_rotation_y",
    "global_nodal_rotation_z",
];

/// A pressure-free support vector's component as the row its render publishes.
fn component_row(support: &str, slot: usize, value: f64) -> ResultItem {
    ResultItem {
        component_body: None,
        id: format!("support-law-gate:{support}:{}", COMPONENTS[slot]),
        kind: COMPONENT.to_string(),
        value,
        unit: if slot < 3 { "N" } else { "N*m" }.to_string(),
        entity_ref: support.to_string(),
        basis_ref: None,
        source_result_refs: Vec::new(),
        metadata: Some(ResultMetadata {
            component: COMPONENTS[slot].to_string(),
            coordinate_system: "global".to_string(),
            location: "node".to_string(),
            basis: "support vector".to_string(),
            sign_convention: "support on pipe".to_string(),
        }),
    }
}

/// What the gate reads of one formed case.
pub(crate) struct Formed<'a> {
    pub model: &'a PreviewModel,
    pub built: &'a BuiltModel,
    pub restrained_dofs: &'a [usize],
    pub case_id: &'a str,
    pub results: &'a [ResultItem],
    /// The pressure-free route's side record (its support vectors).
    pub support_vectors: Option<&'a [(String, [f64; 6])]>,
    /// The reaction vector the case's rows were published from.
    pub reactions: &'a [f64],
    /// Whether this is a held-status solve, and the supports its report names as
    /// held against its solution.
    pub held: bool,
    pub held_named: &'a [String],
    /// A held-status solve's published held state of each support (its held-status
    /// record); a held solve publishes no state row.
    pub held_states: &'a [(String, law::State)],
    /// The case's moved grounds by support, SI (m or rad).
    pub grounds: &'a [(String, f64)],
    /// Each free row of the final solve's free-row equilibrium report
    /// (`ProductEquilibriumReport`): its global DOF and its stated bound, the
    /// row's `target` times its `denominator`, as the report states them.
    pub free_rows: &'a [(usize, f64)],
}

fn law_dof(dof: FrameDof) -> law::Dof {
    match dof {
        FrameDof::Ux => law::Dof::Ux,
        FrameDof::Uy => law::Dof::Uy,
        FrameDof::Uz => law::Dof::Uz,
        FrameDof::Rx => law::Dof::Rx,
        FrameDof::Ry => law::Dof::Ry,
        FrameDof::Rz => law::Dof::Rz,
    }
}

fn sense(positive: bool) -> law::Sense {
    if positive {
        law::Sense::Positive
    } else {
        law::Sense::Negative
    }
}

#[cfg(any(test, feature = "support-law-probe"))]
pub(crate) type Alteration = Box<dyn Fn(&str, bool, &mut Vec<ResultItem>, &mut Vec<f64>)>;

#[cfg(any(test, feature = "support-law-probe"))]
thread_local! {
    /// The probe's alteration of a case's judged rows and reaction vector (module
    /// docs of `support_law_probe`); never set in a product build.
    pub(crate) static ALTERATION: std::cell::RefCell<Option<Alteration>> = const { std::cell::RefCell::new(None) };
}

/// One gate call as the tests and the reviewer entry see it: the case, whether
/// it is a held-status solve, the laws its findings name in order, and each
/// judged support's free-row bound (`None` where its DOF is not a free row).
#[cfg(any(test, feature = "support-law-probe"))]
#[derive(Debug, Clone, PartialEq)]
pub struct GateCall {
    pub case: String,
    pub held: bool,
    pub laws: Vec<law::Law>,
    pub bounds: Vec<(String, Option<f64>)>,
    /// Each node total the gate judged against: node, DOF token, value (`None` not formable).
    pub totals: Vec<(String, &'static str, Option<f64>)>,
    /// Each judged support: id, node, DOF token, state, friction capacity (where its
    /// normal is published) and free-row bound.
    pub supports: Vec<(String, String, &'static str, &'static str, Option<f64>, Option<f64>)>,
    /// The case's published scale per family (force, moment, translation, rotation).
    pub scale: [f64; 4],
}

#[cfg(any(test, feature = "support-law-probe"))]
thread_local! {
    /// Each gate call on this thread while recording (tests and the reviewer entry).
    pub(crate) static RECORD: std::cell::RefCell<Vec<GateCall>> = const { std::cell::RefCell::new(Vec::new()) };
}

/// The gate: `Some` blocking diagnostic when the case breaks a law.
pub(crate) fn gate(formed: &Formed<'_>) -> Option<Diagnostic> {
    if formed.built.nonlinear_supports.is_empty() {
        return None;
    }
    let exact = pressure_runtime::is_exact(formed.model);
    let withheld: HashSet<String> = if exact {
        HashSet::new()
    } else {
        let restrained: HashSet<usize> = formed.restrained_dofs.iter().copied().collect();
        preview_physics::ambiguous_supports(&formed.built.supports, &formed.built.nonlinear_supports, &restrained)
    };
    let is_withheld_row = |row: &ResultItem| row.kind == REACTION && withheld.contains(&row.entity_ref);
    // The judged rows: each nonlinear support's rows, the nodal displacements, every
    // support component, and on the pressure-free route each published support
    // vector's components as the rows its render forms from them.
    let mut judged: Vec<Cow<'_, ResultItem>> = formed
        .results
        .iter()
        .filter(|r| (matches!(r.kind.as_str(), STATE | DISPLACEMENT | RELATIVE | REACTION | NORMAL_INPUT | NORMAL_DERIVED | COMPONENT) || NODAL.contains(&r.kind.as_str())) && !is_withheld_row(r))
        .map(Cow::Borrowed)
        .collect();
    for (id, vector) in formed.support_vectors.unwrap_or(&[]).iter().filter(|(id, _)| !withheld.contains(id)) {
        judged.extend(vector.iter().enumerate().map(|(slot, value)| Cow::Owned(component_row(id, slot, *value))));
    }
    #[cfg_attr(not(any(test, feature = "support-law-probe")), allow(unused_mut))]
    let mut reactions: Cow<'_, [f64]> = Cow::Borrowed(formed.reactions);
    #[cfg(any(test, feature = "support-law-probe"))]
    ALTERATION.with(|alteration| {
        if let Some(alter) = alteration.borrow().as_ref() {
            let mut rows: Vec<ResultItem> = judged.iter().map(|r| r.as_ref().clone()).collect();
            let mut vector = reactions.to_vec();
            alter(formed.case_id, formed.held, &mut rows, &mut vector);
            judged = rows.into_iter().map(Cow::Owned).collect();
            reactions = Cow::Owned(vector);
        }
    });
    // The scale is taken from what is published, never from a row as altered: every
    // published row, and on the pressure-free route each published vector's
    // components and the force and moment magnitudes its render publishes from it
    // (a magnitude bounds its components, which the render also publishes).
    let mut scale = law::Scale::default();
    for row in formed.results.iter().filter(|r| !is_withheld_row(r)) {
        scale.admit(&row.unit, row.value);
    }
    for (_, v) in formed.support_vectors.unwrap_or(&[]).iter().filter(|(id, _)| !withheld.contains(id)) {
        scale.admit("N", (v[0] * v[0] + v[1] * v[1] + v[2] * v[2]).sqrt());
        scale.admit("N*m", (v[3] * v[3] + v[4] * v[4] + v[5] * v[5]).sqrt());
    }
    let row = |kind: &str, id: &str| judged.iter().find(|r| r.kind == kind && r.entity_ref == id).map(|r| r.value);
    // A support's published component at a DOF.
    let component = |id: &str, dof: FrameDof| {
        let slot = dof_index(dof);
        judged
            .iter()
            .find(|r| r.kind == COMPONENT && r.entity_ref == id && r.metadata.as_ref().is_some_and(|m| m.component == COMPONENTS[slot]))
            .map(|r| r.value)
    };
    let node_id = |index: usize| formed.model.nodes.get(index).map(|n| n.id.as_str());
    let mut supports = Vec::new();
    let mut restated = Vec::new();
    for s in &formed.built.nonlinear_supports {
        let id = s.support_id.as_str();
        let node = node_id(s.node_index);
        let slot = dof_index(s.dof);
        // An unknown or missing state is the law module's finding, never a skip.
        let state = match row(STATE, id) {
            Some(code) => law::State::from_code(code),
            None => formed.held_states.iter().find(|(h, _)| h == id).map(|(_, state)| *state),
        }
        .unwrap_or(law::State::Unknown);
        // A missing displacement (or node) is a fact that is not a number: a finding.
        let displacement = row(DISPLACEMENT, id)
            .or_else(|| node.and_then(|node| judged.iter().find(|r| r.kind == NODAL[slot] && r.entity_ref == node).map(|r| r.value)))
            .unwrap_or(f64::NAN);
        let node = node.unwrap_or("");
        let scale_motion = if s.dof.is_translational() { 1000.0 } else { 1.0 };
        let ground = formed.grounds.iter().find(|(g, _)| g == id).map_or(0.0, |(_, value)| *value);
        let mut entered = None;
        let kind = match s.behavior {
            NonlinearSupportBehavior::OneWay { active_when } => law::Kind::OneWay(sense(active_when == ActivationSense::PositiveReaction)),
            NonlinearSupportBehavior::LiftOff { contact_when } => law::Kind::LiftOff(sense(contact_when == ActivationSense::PositiveReaction)),
            NonlinearSupportBehavior::Gap { closes_when } => law::Kind::Gap {
                sense: sense(closes_when == GapDirection::PositiveDisplacement),
                clearance: s.gap.unwrap_or(0.0) * scale_motion,
            },
            NonlinearSupportBehavior::Friction => {
                let normal = if let Some(e) = formed.built.nonlinear_friction_normal_reactions.iter().find(|r| r.support_id == id) {
                    entered = Some(e.normal_reaction);
                    law::Normal::Entered(e.normal_reaction)
                } else if let Some(derived) = formed.built.nonlinear_derived_friction_normal_reactions.iter().find(|r| r.support_id == id) {
                    if formed.built.nonlinear_supports.iter().any(|n| n.support_id == derived.source_ref) {
                        law::Normal::Bearing(derived.source_ref.as_str())
                    } else {
                        law::Normal::Linear { source: derived.source_ref.as_str(), published: component(&derived.source_ref, derived.source_dof) }
                    }
                } else {
                    // No normal record: the law module names its source as absent.
                    law::Normal::Bearing("")
                };
                law::Kind::Friction { coefficient: s.friction_coefficient.unwrap_or(f64::NAN), normal }
            }
        };
        supports.push(law::Support {
            id,
            node,
            dof: law_dof(s.dof),
            kind,
            state,
            delta: row(RELATIVE, id).unwrap_or(displacement - ground * scale_motion),
            // A withheld force is not judged as a row; a held-status solve publishes no
            // reaction row (its force is its component); any other missing row is a
            // fact that is not a number.
            force: if withheld.contains(id) {
                None
            } else if formed.held {
                Some(component(id, s.dof).unwrap_or(f64::NAN))
            } else {
                Some(row(REACTION, id).unwrap_or(f64::NAN))
            },
            // Nor a normal row: an entered normal is the model's; a derived one is not published.
            normal: row(NORMAL_INPUT, id).or_else(|| row(NORMAL_DERIVED, id)).or(if formed.held { entered } else { None }),
            held_against_solution: formed.held_named.iter().any(|n| n == id),
            free_row_bound: formed.free_rows.iter().find(|(dof, _)| *dof == s.node_index * DOF_PER_NODE + slot).map(|(_, bound)| *bound),
        });
        // Every further published row of its own force at its DOF: its signed action
        // component(s) and (pressure-free) its vector's component. In a held-status
        // solve the component is the force itself.
        if !formed.held {
            for r in judged.iter().filter(|r| r.kind == COMPONENT && r.entity_ref == id && r.metadata.as_ref().is_some_and(|m| m.component == COMPONENTS[slot])) {
                restated.push(law::Restated { support: id, row: COMPONENT, force: r.value });
            }
        }
    }
    let mut totals = Vec::new();
    for s in &formed.built.nonlinear_supports {
        let (node, dof) = (node_id(s.node_index), law_dof(s.dof));
        if totals.iter().any(|t: &law::NodeTotal<'_>| t.node == node.unwrap_or("") && t.dof == dof) {
            continue;
        }
        let global = s.node_index * DOF_PER_NODE + dof_index(s.dof);
        // The solve's rigid boundary carries part of the residual there: not formable.
        let rigid = formed.restrained_dofs.contains(&global);
        let total = match reactions.get(global) {
            Some(&value) if !rigid => law::Total::Formed(value),
            _ => law::Total::NotFormable,
        };
        totals.push(law::NodeTotal { node: node.unwrap_or(""), dof, total });
    }
    let case = law::Case { id: formed.case_id, held: formed.held, supports, totals, scale, restated };
    let findings = law::check(&case);
    #[cfg(any(test, feature = "support-law-probe"))]
    RECORD.with(|r| {
        r.borrow_mut().push(GateCall {
            case: formed.case_id.to_string(),
            held: formed.held,
            laws: findings.iter().map(|x| x.law).collect(),
            bounds: case.supports.iter().map(|s| (s.id.to_string(), s.free_row_bound)).collect(),
            totals: case
                .totals
                .iter()
                .map(|t| (t.node.to_string(), t.dof.token(), match t.total { law::Total::Formed(v) => Some(v), law::Total::NotFormable => None }))
                .collect(),
            supports: case
                .supports
                .iter()
                .map(|s| {
                    let capacity = match (s.kind, s.normal) {
                        (law::Kind::Friction { coefficient, .. }, Some(n)) => Some(law::capacity(coefficient, n)),
                        _ => None,
                    };
                    (s.id.to_string(), s.node.to_string(), s.dof.token(), s.state.token(), capacity, s.free_row_bound)
                })
                .collect(),
            scale: [case.scale.force, case.scale.moment, case.scale.translation, case.scale.rotation],
        })
    });
    let first = findings.first()?;
    Some(diag(
        &format!("diagnostic:nonlinear-support-law:{}", stable_suffix(formed.case_id)),
        CODE,
        "blocking",
        if formed.held { law::message_held(formed.case_id, first, findings.len() - 1) } else { law::message(formed.case_id, first, findings.len() - 1) },
        law::references(formed.case_id, &findings),
    ))
}

/// A reviewer's entry to the gate on altered rows (feature `support-law-probe`;
/// no dev-dependency enables it, and `support_law_probe_is_off_in_the_ordinary_test_build`
/// asserts it is off there). [`with_alteration`] runs a document solve with
/// `alter` applied, in every case, to the rows the gate judges (each nonlinear
/// support's state, displacement, relative displacement, final reaction and
/// normal rows, the nodal displacements, and every support action component, on
/// the pressure-free route those of its support vectors; the flag says whether
/// the solve is a held-status solve) and to the reaction vector its node totals
/// come from, before the gate reads them. A support's force stands in each of
/// those rows of it and in the node total; to show a law of that force, alter
/// them all, since rows that disagree are refused first. The published rows are
/// the product's own; a case the gate refuses publishes nothing, exactly as in an
/// unaltered solve.
#[cfg(feature = "support-law-probe")]
pub mod probe {
    pub use super::GateCall;
    pub use crate::ResultItem;
    pub use open_pipe_stress_result_export::support_law::Law;
    /// Runs `solve` with `alter` installed on this thread, and removes it after;
    /// returns `solve`'s output and every gate call it made (its laws and each
    /// support's free-row bound).
    pub fn with_alteration<R>(alter: impl Fn(&str, bool, &mut Vec<ResultItem>, &mut Vec<f64>) + 'static, solve: impl FnOnce() -> R) -> (R, Vec<GateCall>) {
        super::RECORD.with(|r| r.borrow_mut().clear());
        super::ALTERATION.with(|a| *a.borrow_mut() = Some(Box::new(alter)));
        let out = solve();
        super::ALTERATION.with(|a| *a.borrow_mut() = None);
        (out, super::RECORD.with(|r| std::mem::take(&mut *r.borrow_mut())))
    }
    /// Runs `solve` unaltered and returns its gate calls.
    pub fn recorded<R>(solve: impl FnOnce() -> R) -> (R, Vec<GateCall>) {
        super::RECORD.with(|r| r.borrow_mut().clear());
        let out = solve();
        (out, super::RECORD.with(|r| std::mem::take(&mut *r.borrow_mut())))
    }
}
