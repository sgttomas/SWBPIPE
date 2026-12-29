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
//! and the support action components), the model's support definitions (kind,
//! sense, DOF, node, clearance, coefficient, normal source and its DOF, the
//! record's own rigid restraints), the case's moved grounds, the pressure-free
//! route's published support rows (`preview_physics::published_support_rows`, the
//! one formation its render publishes: which supports' forces are attributed or
//! withheld is read from it, and the gate applies no withholding predicate of its
//! own), the reaction vector the case's rows were
//! published from, the final solve's free-row report, and the held-status
//! report's named supports and held states.
//!
//! - **One reading.** Every fact the law module lists (`law::FACTS`) is read
//!   through one function, `read`, from where `source` says it is: the judged
//!   rows of its kind naming its support, or the reaction vector at its DOF. The
//!   inputs that are not published rows (the model's values, the moved grounds,
//!   the free-row report, the held states) enter the judged rows as rows of kind
//!   `support_law_input_*` first, so they are read the same way and the probe can
//!   alter each; they are never published and never enter the scale. `read`
//!   only counts (absent, once, several); what is required, and what an absence
//!   means, is the law module's (`law::need`, `law::obtain`), and no value is
//!   supplied in place of a missing one.
//!
//! - **What is published is what is checked.** On the pressure-free route a
//!   support whose force rows the route withholds is given no force, and its
//!   withheld rows do not enter the scale.
//! - **The node total** of each node and DOF that nonlinear supports act on is
//!   the publication basis's reaction vector at that DOF (the loop's reactions,
//!   or the confirmed state's certified reactions where the case publishes
//!   those). For a refined free row without a shared or sliding force the
//!   support total is zero. Check the published forces independently against
//!   the unmodified equilibrium residual as well. A spring's rate and a
//!   variable spring hanger's rate are assembled into the stiffness, and a variable
//!   spring hanger's cold load and a constant-effort support's force are loads in
//!   the case's force (DEL-04-11 REQ-014), so the residual there is the nonlinear
//!   supports' total alone (the hand checks in `support_law_review_tests`). It is not formable only where the
//!   solve's rigid boundary restrains that DOF (which model validation refuses
//!   beside a nonlinear support, `SUPPORT_LINEAR_NONLINEAR_DOF_CONFLICT`), or the
//!   vector has no entry there; such a group is refused in an ordinary solve.
//! - **Every published row that names a nonlinear support** (and every action
//!   component of one) is passed to the law module, which refuses a row its kind
//!   does not publish (`law::belongs`).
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
pub(crate) static NODAL: [&str; 6] = [
    "global_nodal_displacement_x",
    "global_nodal_displacement_y",
    "global_nodal_displacement_z",
    "global_nodal_rotation_x",
    "global_nodal_rotation_y",
    "global_nodal_rotation_z",
];

/// What the gate reads of one formed case.
pub(crate) struct Formed<'a> {
    pub model: &'a PreviewModel,
    pub built: &'a BuiltModel,
    pub restrained_dofs: &'a [usize],
    pub case_id: &'a str,
    pub results: &'a [ResultItem],
    /// The case.
    pub load_case: &'a PreviewLoadCase,
    /// The pressure-free route's side record (its support vectors), from which its
    /// renderer forms the support rows it publishes; `None` on the exact route,
    /// whose support rows are among `results`.
    #[cfg(any(test, swbpipe_replay))]
    pub preview: Option<&'a preview_physics::CaseRecord>,
    /// The reaction vector the case's rows were published from.
    pub reactions: &'a [f64],
    // Why: The original free-row imbalance must remain independently checkable after physical attribution.
    pub equilibrium_reactions: Option<&'a [f64]>,
    /// Whether this is a held-status solve, and the supports its report names as
    /// held against its solution.
    pub held: bool,
    pub held_named: &'a [String],
    /// A held-status solve's published held state of each support (its held-status
    /// record); a held solve publishes no state row.
    pub held_states: &'a [(String, law::State)],
    /// The case's moved grounds by support, SI (m or rad): the model's input.
    pub grounds: &'a [(String, f64)],
    /// The moved grounds the exact route's load-state record publishes, by support,
    /// SI; `None` where the route publishes no such record (formed before the gate).
    pub ground_evidence: Option<&'a [(String, f64)]>,
    /// Each free row of the final solve's free-row equilibrium report
    /// (`ProductEquilibriumReport`): its global DOF and its stated bound, the
    /// row's `target` times its `denominator`, as the report states them; `None`
    /// where the solve states no report (refused: `law::Fact::FreeRowReport`).
    pub free_rows: Option<&'a [(usize, f64)]>,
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
    /// The fact each finding names that cannot be judged, in order.
    pub facts: Vec<law::Fact>,
    pub bounds: Vec<(String, Option<f64>)>,
    /// Each node total the gate judged against: node, DOF token, value (`None` not formable).
    pub totals: Vec<(String, &'static str, Option<f64>)>,
    /// The separate raw equilibrium readings at nonlinear nodes on a refined loop basis.
    pub equilibrium_totals: Vec<(String, &'static str, Option<f64>)>,
    /// Each judged support: id, node, DOF token, state, friction capacity (where its
    /// normal is published) and free-row bound.
    pub supports: Vec<(String, String, &'static str, &'static str, Option<f64>, Option<f64>)>,
    /// Every fact the gate read of each support, what the law needs of it, where it
    /// read it (`source`), and the law that holds it to another published statement
    /// of the same fact (`law::restates`): what the tests' table alters.
    pub sources: Vec<(String, law::Fact, law::Need, Source, Option<law::Law>)>,
    /// The case's published scale per family (force, moment, translation, rotation).
    pub scale: [f64; 4],
}

#[cfg(any(test, feature = "support-law-probe"))]
thread_local! {
    /// Each gate call on this thread while recording (tests and the reviewer entry).
    pub(crate) static RECORD: std::cell::RefCell<Vec<GateCall>> = const { std::cell::RefCell::new(Vec::new()) };
}

/// The gate's inputs that are not published rows (model values, the case's moved
/// grounds and the solve's own record), entered among the judged rows under these
/// kinds before the probe's alteration, so that one function reads every fact
/// ([`source`], [`read`]) and the probe can alter each. They are never published
/// and never enter the scale.
pub(crate) const INPUT_CLEARANCE: &str = "support_law_input_clearance";
pub(crate) const INPUT_COEFFICIENT: &str = "support_law_input_friction_coefficient";
pub(crate) const INPUT_ENTERED_NORMAL: &str = "support_law_input_entered_normal";
pub(crate) const INPUT_GROUND: &str = "support_law_input_moved_ground";
/// The moved ground as the exact route's load-state record publishes it (contract
/// evidence, `support_components` of law `nonlinear_ground`), entered as a row.
pub(crate) const PUBLISHED_GROUND: &str = "support_law_published_ground_motion";
pub(crate) const INPUT_ROW_BOUND: &str = "support_law_input_free_row_bound";
pub(crate) const INPUT_HELD_STATE: &str = "support_law_input_held_state_code";
pub(crate) const INPUT_FREE_ROW_REPORT: &str = "support_law_input_free_row_report";

fn input_row(kind: &str, entity: &str, value: f64) -> ResultItem {
    ResultItem {
        component_body: None,
        id: format!("support-law-input:{kind}:{entity}"),
        kind: kind.to_string(),
        value,
        unit: String::new(),
        entity_ref: entity.to_string(),
        basis_ref: None,
        source_result_refs: Vec::new(),
        metadata: None,
    }
}

/// Where the gate reads one fact: the judged rows of these kinds that name this
/// entity (and, for a component, this axis), or the reaction vector at one DOF.
#[derive(Debug, Clone, PartialEq)]
pub enum Source {
    Rows { kinds: &'static [&'static str], entity: String, component: Option<&'static str> },
    Reaction(usize),
}

/// One nonlinear support as the gate places it.
struct Placed<'m> {
    support: &'m NonlinearSupport,
    node: &'m str,
    slot: usize,
    global: usize,
    friction_source: Option<&'m DerivedFrictionNormalReaction>,
}

/// The one statement of where each fact of a support is read (`None` where its
/// kind has no such fact, or a total that cannot be formed): what [`read`] reads
/// and what the tests alter. A held-status solve publishes no nonlinear row: its
/// state is its held record's, its displacement the node's row and its force its
/// action component.
fn source(fact: law::Fact, p: &Placed<'_>, held: bool, case_id: &str, rigid: bool) -> Option<Source> {
    use law::Fact;
    let id = p.support.support_id.clone();
    let rows = |kinds: &'static [&'static str], entity: String| Some(Source::Rows { kinds, entity, component: None });
    let friction = matches!(p.support.behavior, NonlinearSupportBehavior::Friction);
    match fact {
        Fact::State => rows(if held { &[INPUT_HELD_STATE] } else { &[STATE] }, id),
        Fact::Displacement => {
            if held {
                rows(std::slice::from_ref(&NODAL[p.slot]), p.node.to_string())
            } else {
                rows(&[DISPLACEMENT], id)
            }
        }
        Fact::NodalDisplacement => rows(std::slice::from_ref(&NODAL[p.slot]), p.node.to_string()),
        Fact::Relative => rows(&[RELATIVE], id),
        Fact::Ground => rows(&[INPUT_GROUND], id),
        Fact::PublishedGround => rows(&[PUBLISHED_GROUND], id),
        Fact::Force if held => Some(Source::Rows { kinds: &[COMPONENT], entity: id, component: Some(COMPONENTS[p.slot]) }),
        Fact::Force => rows(&[REACTION], id),
        Fact::Component => Some(Source::Rows { kinds: &[COMPONENT], entity: id, component: Some(COMPONENTS[p.slot]) }),
        Fact::Normal => friction.then(|| Source::Rows { kinds: &[NORMAL_INPUT, NORMAL_DERIVED], entity: id, component: None }),
        Fact::Coefficient => friction.then(|| Source::Rows { kinds: &[INPUT_COEFFICIENT], entity: id, component: None }),
        Fact::EnteredNormal => friction.then(|| Source::Rows { kinds: &[INPUT_ENTERED_NORMAL], entity: id, component: None }),
        Fact::SourceComponent => p.friction_source.map(|d| Source::Rows { kinds: &[COMPONENT], entity: d.source_ref.clone(), component: Some(COMPONENTS[dof_index(d.source_dof)]) }),
        Fact::Clearance => matches!(p.support.behavior, NonlinearSupportBehavior::Gap { .. }).then(|| Source::Rows { kinds: &[INPUT_CLEARANCE], entity: id, component: None }),
        Fact::RowBound => rows(&[INPUT_ROW_BOUND], id),
        Fact::Total => (!rigid).then_some(Source::Reaction(p.global)),
        Fact::FreeRowReport => rows(&[INPUT_FREE_ROW_REPORT], case_id.to_string()),
    }
}

/// The one way the gate reads a fact: every value its source states, counted
/// (`Absent` where there is no source).
fn read(judged: &[Cow<'_, ResultItem>], reactions: &[f64], source: Option<&Source>) -> law::Read {
    match source {
        None => law::Read::Absent,
        Some(Source::Reaction(global)) => law::Read::of(reactions.get(*global).copied()),
        Some(Source::Rows { kinds, entity, component }) => law::Read::of(
            judged
                .iter()
                .filter(|r| kinds.contains(&r.kind.as_str()) && &r.entity_ref == entity)
                .filter(|r| component.is_none_or(|c| r.metadata.as_ref().is_some_and(|m| m.component == c)))
                .map(|r| r.value),
        ),
    }
}

/// A friction support's derived normal source where it is a linear support (no
/// nonlinear support of the model by that id).
fn linear_source<'f>(p: &Placed<'f>, formed: &Formed<'f>) -> Option<&'f DerivedFrictionNormalReaction> {
    p.friction_source.filter(|d| !formed.built.nonlinear_supports.iter().any(|n| n.support_id == d.source_ref))
}

/// Where a linear normal source's reaction total is read: the reaction vector at
/// the source's degree of freedom ([`linear_source`]).
fn source_total(p: &Placed<'_>, formed: &Formed<'_>) -> Option<Source> {
    linear_source(p, formed).map(|d| Source::Reaction(d.source_node_index * DOF_PER_NODE + dof_index(d.source_dof)))
}

/// A published row of a nonlinear support's kind, or a component of a nonlinear
/// support or of an id that is no support of the model, as the law module's
/// [`law::Row`]; `None` for any other row (a linear support's component).
fn published_row<'r>(row: &'r ResultItem, nonlinear: &HashSet<&str>, model: &HashSet<&str>) -> Option<law::Row<'r>> {
    let location = || row.metadata.as_ref().and_then(|m| law::Dof::parse(&m.location));
    let (kind, dof) = match row.kind.as_str() {
        STATE => (law::RowKind::State, location()),
        DISPLACEMENT => (law::RowKind::Displacement, location()),
        RELATIVE => (law::RowKind::Relative, location()),
        REACTION => (law::RowKind::Reaction, location()),
        NORMAL_INPUT => (law::RowKind::NormalInput, location()),
        NORMAL_DERIVED => (law::RowKind::NormalDerived, location()),
        COMPONENT if nonlinear.contains(row.entity_ref.as_str()) || !model.contains(row.entity_ref.as_str()) => (
            law::RowKind::Component,
            row.metadata.as_ref().and_then(|m| COMPONENTS.iter().position(|c| *c == m.component)).map(|slot| law_dof(FRAME_DOFS[slot])),
        ),
        _ => return None,
    };
    Some(law::Row { support: row.entity_ref.as_str(), kind, dof, value: row.value })
}

const FRAME_DOFS: [FrameDof; 6] = [FrameDof::Ux, FrameDof::Uy, FrameDof::Uz, FrameDof::Rx, FrameDof::Ry, FrameDof::Rz];

/// The gate: `Some` blocking diagnostic when the case breaks a law.
pub(crate) fn gate(formed: &Formed<'_>) -> Option<Diagnostic> {
    if formed.built.nonlinear_supports.is_empty() {
        return None;
    }
    // On the pressure-free route, the support rows its renderer publishes, formed
    // by the renderer's own formation: the gate reads the published magnitudes and
    // which supports' forces are published, and forms neither again.
    #[cfg(any(test, swbpipe_replay))]
    let rendered = formed.preview.map(|record| preview_physics::published_support_rows(formed.model, formed.built, formed.restrained_dofs, formed.load_case, record));
    #[cfg(any(test, swbpipe_replay))]
    let withheld: HashSet<String> = rendered.iter().flat_map(|r| r.withheld.iter().map(|(id, _)| id.clone())).collect();
    #[cfg(any(test, swbpipe_replay))]
    let removed: HashSet<String> = rendered.as_ref().map(|r| r.withheld_nonlinear.clone()).unwrap_or_default();
    #[cfg(not(any(test, swbpipe_replay)))]
    let (withheld, removed, published_support_rows): (HashSet<String>, HashSet<String>, Vec<&ResultItem>) =
        (HashSet::new(), HashSet::new(), Vec::new());
    let is_withheld_row = |row: &ResultItem| row.kind == REACTION && removed.contains(&row.entity_ref);
    #[cfg(any(test, swbpipe_replay))]
    let published_support_rows: Vec<&ResultItem> = rendered.iter().flat_map(|r| r.rows.values().flatten()).collect();
    let placed: Vec<Placed<'_>> = formed
        .built
        .nonlinear_supports
        .iter()
        .map(|s| {
            let slot = dof_index(s.dof);
            Placed {
                support: s,
                node: formed.model.nodes.get(s.node_index).map_or("", |n| n.id.as_str()),
                slot,
                global: s.node_index * DOF_PER_NODE + slot,
                friction_source: formed.built.nonlinear_derived_friction_normal_reactions.iter().find(|r| r.support_id == s.support_id),
            }
        })
        .collect();
    // The judged rows: each nonlinear support's rows, the nodal displacements, every
    // support component (on the pressure-free route, the rows its renderer
    // publishes), and the inputs.
    let mut judged: Vec<Cow<'_, ResultItem>> = formed
        .results
        .iter()
        .filter(|r| (matches!(r.kind.as_str(), STATE | DISPLACEMENT | RELATIVE | REACTION | NORMAL_INPUT | NORMAL_DERIVED | COMPONENT) || NODAL.contains(&r.kind.as_str())) && !is_withheld_row(r))
        .map(Cow::Borrowed)
        .collect();
    judged.extend(published_support_rows.iter().filter(|r| r.kind == COMPONENT).map(|r| Cow::Owned((*r).clone())));
    for p in &placed {
        let s = p.support;
        let id = s.support_id.as_str();
        let motion = if s.dof.is_translational() { 1000.0 } else { 1.0 };
        let mut input = |kind: &str, value: f64| judged.push(Cow::Owned(input_row(kind, id, value)));
        if let (NonlinearSupportBehavior::Gap { .. }, Some(gap)) = (s.behavior, s.gap) {
            input(INPUT_CLEARANCE, gap * motion);
        }
        if let (NonlinearSupportBehavior::Friction, Some(mu)) = (s.behavior, s.friction_coefficient) {
            input(INPUT_COEFFICIENT, mu);
        }
        for e in formed.built.nonlinear_friction_normal_reactions.iter().filter(|e| e.support_id == id) {
            input(INPUT_ENTERED_NORMAL, e.normal_reaction);
        }
        for (_, ground) in formed.grounds.iter().filter(|(g, _)| g == id) {
            input(INPUT_GROUND, ground * motion);
        }
        for (_, ground) in formed.ground_evidence.unwrap_or(&[]).iter().filter(|(g, _)| g == id) {
            input(PUBLISHED_GROUND, ground * motion);
        }
        for (_, bound) in formed.free_rows.unwrap_or(&[]).iter().filter(|(dof, _)| *dof == p.global) {
            input(INPUT_ROW_BOUND, *bound);
        }
        for (_, state) in formed.held_states.iter().filter(|(h, _)| h == id) {
            input(INPUT_HELD_STATE, state.code());
        }
    }
    if let Some(free_rows) = formed.free_rows {
        judged.push(Cow::Owned(input_row(INPUT_FREE_ROW_REPORT, formed.case_id, free_rows.len() as f64)));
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
    // published row of the case, and on the pressure-free route every support row
    // its renderer publishes (components and magnitudes, as published).
    let mut scale = law::Scale::default();
    for row in formed.results.iter().filter(|r| !is_withheld_row(r)).chain(published_support_rows.iter().copied()) {
        scale.admit(&row.unit, row.value);
    }
    let rigid = |p: &Placed<'_>| formed.restrained_dofs.contains(&p.global);
    let fact = |fact: law::Fact, p: &Placed<'_>| read(&judged, &reactions, source(fact, p, formed.held, formed.case_id, rigid(p)).as_ref());
    let mut supports = Vec::new();
    for p in &placed {
        let s = p.support;
        let id = s.support_id.as_str();
        let kind = match s.behavior {
            NonlinearSupportBehavior::OneWay { active_when } => law::Kind::OneWay(sense(active_when == ActivationSense::PositiveReaction)),
            NonlinearSupportBehavior::LiftOff { contact_when } => law::Kind::LiftOff(sense(contact_when == ActivationSense::PositiveReaction)),
            NonlinearSupportBehavior::Gap { closes_when } => law::Kind::Gap { sense: sense(closes_when == GapDirection::PositiveDisplacement), clearance: fact(law::Fact::Clearance, p) },
            NonlinearSupportBehavior::Friction => {
                // The normal's source is the model's: an entered record, a derived one, or none.
                let normal = if formed.built.nonlinear_friction_normal_reactions.iter().any(|e| e.support_id == id) {
                    law::Normal::Entered(fact(law::Fact::EnteredNormal, p))
                } else if let Some(derived) = p.friction_source {
                    if formed.built.nonlinear_supports.iter().any(|n| n.support_id == derived.source_ref) {
                        law::Normal::Bearing(derived.source_ref.as_str())
                    } else {
                        law::Normal::Linear { source: derived.source_ref.as_str(), dof: law_dof(derived.source_dof), published: fact(law::Fact::SourceComponent, p), withheld: withheld.contains(&derived.source_ref) }
                    }
                } else {
                    // No normal record: the law module names its source as absent.
                    law::Normal::Bearing("")
                };
                law::Kind::Friction { coefficient: fact(law::Fact::Coefficient, p), normal }
            }
        };
        supports.push(law::Support {
            id,
            node: p.node,
            dof: law_dof(s.dof),
            kind,
            state: fact(law::Fact::State, p),
            displacement: fact(law::Fact::Displacement, p),
            nodal: fact(law::Fact::NodalDisplacement, p),
            relative: fact(law::Fact::Relative, p),
            ground: fact(law::Fact::Ground, p),
            ground_published: formed.ground_evidence.is_some(),
            published_ground: fact(law::Fact::PublishedGround, p),
            force: fact(law::Fact::Force, p),
            withheld: withheld.contains(id),
            component: fact(law::Fact::Component, p),
            normal: fact(law::Fact::Normal, p),
            held_against_solution: formed.held_named.iter().any(|n| n == id),
            free_row_bound: fact(law::Fact::RowBound, p),
            restrains: formed.built.supports.iter().filter(|l| l.support_id == id).flat_map(|l| l.restrained_dofs.iter().map(|d| law_dof(*d))).collect(),
        });
    }
    let mut totals: Vec<law::NodeTotal<'_>> = Vec::new();
    let mut equilibrium = Vec::new();
    for p in &placed {
        let dof = law_dof(p.support.dof);
        if totals.iter().any(|t| t.node == p.node && t.dof == dof) {
            continue;
        }
        let total = fact(law::Fact::Total, p);
        if let Some(raw) = formed.equilibrium_reactions {
            let residual = read(&judged, raw, source(law::Fact::Total, p, formed.held, formed.case_id, rigid(p)).as_ref());
            #[cfg(test)]
            let residual = super::support_law_gate_tests::perturb_residual(p.global, residual);
            equilibrium.push(law::NodeTotal { node: p.node, dof, total: residual });
        }
        totals.push(law::NodeTotal { node: p.node, dof, total });
    }
    // A linear normal source's reaction total at its degree of freedom: what its
    // derived normal is compared with where the route withholds the source's force
    // and the model makes it the only support whose force is in that total.
    for p in &placed {
        let Some(src) = linear_source(p, formed) else { continue };
        let node = formed.model.nodes.get(src.source_node_index).map_or("", |n| n.id.as_str());
        let dof = law_dof(src.source_dof);
        if !totals.iter().any(|t| t.node == node && t.dof == dof) {
            totals.push(law::NodeTotal { node, dof, total: read(&judged, &reactions, source_total(p, formed).as_ref()) });
        }
    }
    // The model's rigid restraints (the third list): each rigidly restrained degree of
    // freedom of an anchor, guide, line stop, vertical support or imposed displacement
    // record (a nonlinear record's own rigid restraints are guides there); a spring
    // record acts through the stiffness and is none.
    let holders: Vec<law::Holder<'_>> = formed
        .built
        .supports
        .iter()
        .filter(|l| !matches!(l.family, SupportFamily::Spring))
        .flat_map(|l| {
            let node = formed.model.nodes.get(l.node_index).map_or("", |n| n.id.as_str());
            l.restrained_dofs.iter().map(move |d| law::Holder { support: l.support_id.as_str(), node, dof: law_dof(*d) })
        })
        .collect();
    let nonlinear: HashSet<&str> = placed.iter().map(|p| p.support.support_id.as_str()).collect();
    let model_supports: HashSet<&str> = formed.model.supports.iter().map(|s| s.id.as_str()).collect();
    let rows: Vec<law::Row<'_>> = judged.iter().filter_map(|r| published_row(r, &nonlinear, &model_supports)).collect();
    // The case's free-row report, read as every other fact (any support places it).
    let free_row_report = placed.first().map_or(law::Read::Absent, |p| fact(law::Fact::FreeRowReport, p));
    // phi is the solve's own constant, passed in so that the check and the solve read
    // one number (the module declares none; its docs, "Where `phi` lives").
    let capacity_fraction = open_pipe_stress_nonlinear_integration::SLIDING_FORCE_CAPACITY_FRACTION;
    let case = law::Case { id: formed.case_id, held: formed.held, supports, holders, totals, scale, rows, free_row_report, capacity_fraction };
    let mut findings = law::check(&case);
    // Why: The physical total alone cannot reveal a bad free-row residual. Both readings must pass the same law.
    if findings.is_empty() && !case.totals.starts_with(&equilibrium) {
        let mut raw = case.clone();
        raw.totals[..equilibrium.len()].copy_from_slice(&equilibrium);
        findings = law::check(&raw);
    }
    #[cfg(any(test, feature = "support-law-probe"))]
    RECORD.with(|r| {
        let one = |read: law::Read| read.one();
        r.borrow_mut().push(GateCall {
            case: formed.case_id.to_string(),
            held: formed.held,
            laws: findings.iter().map(|x| x.law).collect(),
            facts: findings.iter().filter_map(|x| match x.quantity { law::Quantity::Fact(f) => Some(f), _ => None }).collect(),
            bounds: case.supports.iter().map(|s| (s.id.to_string(), one(s.free_row_bound))).collect(),
            totals: case.totals.iter().map(|t| (t.node.to_string(), t.dof.token(), one(t.total))).collect(),
            equilibrium_totals: equilibrium.iter().map(|t| (t.node.to_string(), t.dof.token(), one(t.total))).collect(),
            supports: case
                .supports
                .iter()
                .map(|s| {
                    let state = one(s.state).and_then(law::State::from_code).unwrap_or(law::State::Unknown);
                    let capacity = match (s.kind, one(s.normal)) {
                        (law::Kind::Friction { coefficient: law::Read::One(mu), .. }, Some(n)) => Some(law::capacity(mu, n)),
                        _ => None,
                    };
                    (s.id.to_string(), s.node.to_string(), s.dof.token(), state.token(), capacity, one(s.free_row_bound))
                })
                .collect(),
            sources: placed
                .iter()
                .zip(&case.supports)
                .flat_map(|(p, s)| {
                    law::FACTS.into_iter().filter_map(move |f| {
                        let need = match f {
                            law::Fact::Total | law::Fact::FreeRowReport => law::need_of_case(f, formed.held),
                            _ => law::need(f, s, formed.held),
                        };
                        source(f, p, formed.held, formed.case_id, rigid(p)).map(|src| (s.id.to_string(), f, need, src, law::restates(f, s, formed.held)))
                    })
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
/// the pressure-free route those of its support vectors, and the inputs entered
/// as rows of kind `support_law_input_*`; the flag says whether the solve is a
/// held-status solve) and to the reaction vector its node totals come from,
/// before the gate reads them. `GateCall::sources` says where each fact was read. A support's force stands in each of
/// those rows of it and in the node total; to show a law of that force, alter
/// them all, since rows that disagree are refused first. The published rows are
/// the product's own; a case the gate refuses publishes nothing, exactly as in an
/// unaltered solve.
#[cfg(feature = "support-law-probe")]
pub mod probe {
    pub use super::{GateCall, Source};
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

use open_pipe_stress_frame_kernel::open_pipe_stress_nonlinear_integration;
