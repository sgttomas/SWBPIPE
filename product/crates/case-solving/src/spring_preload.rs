//! Variable spring preload (DEL-04-03 REQ-014; DEL-04-11 REQ-014).
//!
//! A variable spring hanger is a spring of its entered rate plus its entered
//! `cold_load` as a constant force on the pipe along its line of action at its
//! node, in every load case: its record's direction (the way it pushes the
//! pipe), or the positive axis of its stiffness DOF where the record has none.
//! It then carries F_cold - k*n.(u - g), u the node's displacement from the
//! drawn geometry and g its base's displacement (zero unless the case moves it).
//!
//! [`dispositions`] is the one decision: which springs apply their cold load
//! and, for each that does not, why. Every site reads it: the case ledger
//! ([`add_loads`], beside the constant-effort seam, so that the dense, sparse
//! and nonlinear solves all see it as a load), the published support action
//! ([`with_cold_load`], and the certified row in `certified_publication`), the
//! applied-force rows and the not-applied warnings ([`append_results`]), the
//! combination gates ([`fixed_load_source`]), W2's admission and the source
//! recovery's force fold. The stiffness is unchanged (`build_model`).
//!
//! A hydrostatic test case that holds springs is solved on its replaced model
//! (`hydrostatic::held_model`), whose held spring carries no hanger member, so
//! no site here sees it there: neither its rate nor its cold load acts, and it
//! publishes no applied force. Its review rows say so ([`review_sign_convention`]).
//!
//! A record that carries a hanger may carry a direction (DEL-04-03 REQ-014): n,
//! its unit vector, is the direction in which the hanger pushes the pipe, and the
//! cold load acts as F_cold n. An axis-aligned direction keeps its sign through the
//! lowering (`document_members::lower_axis_aligned_directions`); a skewed one makes
//! the spring the skew basis's spring along n (`skew::skew_supports`). With no
//! direction, n is the positive axis of the record's stiffness DOF (or first
//! restraint), and every site keeps its bytes.
use super::*;

/// One spring that applies its cold load.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct Preload {
    pub node_index: usize,
    pub dof: FrameDof,
    pub cold_load_newtons: f64,
    /// The unit vector of the record's direction, or `None` without one (n is then
    /// the positive axis of `dof`).
    pub direction: Option<[f64; 3]>,
}

impl Preload {
    pub(crate) fn global_dof(&self) -> usize {
        self.node_index * DOF_PER_NODE + dof_index(self.dof)
    }

    /// The cold load's ledger terms: one per nonzero component of F_cold n, by
    /// global DOF (with no direction, the one term F_cold at the stiffness DOF).
    pub(crate) fn terms(&self) -> Vec<(usize, f64)> {
        direction_terms(self.node_index, self.global_dof(), self.cold_load_newtons, self.direction)
    }

    /// The component of n along a node's translation `slot` (0..2; 1 or 0 with no
    /// direction).
    pub(crate) fn along(&self, slot: usize) -> f64 {
        direction_component(dof_index(self.dof), self.direction, slot)
    }
}

/// The unit vector n of the direction of a record that carries a hanger, after the
/// lowering (a single-axis direction is kept for a hanger), or `None` without one.
///
/// n comes from the one routine the skew basis builds the hanger's stiffness from,
/// `restraint_basis::SkewDirection` (DEL-04-03 REQ-014): an inclined direction's
/// canonical d~ = 2^s d (an exact power-of-two scaling, max|d~_i| in [1, 2)) divided
/// by its correctly rounded norm nu (`scaled_norm`, the norm the basis publishes its
/// along-direction force with), so that n is the line along which the stiffness
/// acts at any scale of the authored vector. An axis-aligned direction (the one
/// nonzero component the lowering reads) is exactly its axis with its sign. A
/// direction that is zero, not finite or has a subnormal canonical component has no
/// n: the record rules and the skew admission refuse it by name
/// (`SUPPORT_DIRECTION_ZERO`, `SUPPORT_DIRECTION_INVALID`,
/// `SUPPORT_DIRECTION_RANGE_UNSUPPORTED`) before any site here reads it, so it is
/// never solved as if it had none.
pub(crate) fn hanger_direction(support: &PreviewSupport) -> Option<[f64; 3]> {
    if support.hanger.is_none() {
        return None;
    }
    let Some(document_members::DirectionInput::Vector(d)) = support.direction else { return None };
    unit_direction(d)
}

/// n of an authored direction, as [`hanger_direction`] states it.
pub(crate) fn unit_direction(d: [f64; 3]) -> Option<[f64; 3]> {
    use open_pipe_stress_frame_kernel::restraint_basis::{DirectionError, SkewDirection};
    match SkewDirection::new(d) {
        Ok(direction) => {
            let scaled = direction.scaled();
            let nu = direction.scaled_norm();
            Some(scaled.map(|component| component / nu))
        }
        Err(DirectionError::AxisAligned { axis }) => {
            let mut n = [0.0; 3];
            n[axis] = if d[axis] < 0.0 { -1.0 } else { 1.0 };
            Some(n)
        }
        Err(DirectionError::Zero | DirectionError::NonFinite | DirectionError::RangeUnsupported { .. }) => None,
    }
}

/// A constant force F along n at a node as ledger terms: with no direction, the one
/// term F at `axis_dof`; with one, a term per nonzero component.
pub(crate) fn direction_terms(node_index: usize, axis_dof: usize, force: f64, direction: Option<[f64; 3]>) -> Vec<(usize, f64)> {
    match direction {
        None => vec![(axis_dof, force)],
        Some(n) => (0..3).filter(|&c| n[c] != 0.0).map(|c| (node_index * DOF_PER_NODE + c, force * n[c])).collect(),
    }
}

/// The component of n along translation `slot`: with no direction, 1 at the axis
/// slot and 0 elsewhere.
pub(crate) fn direction_component(axis_slot: usize, direction: Option<[f64; 3]>, slot: usize) -> f64 {
    match direction {
        None => f64::from(u8::from(slot == axis_slot)),
        Some(n) => n.get(slot).copied().unwrap_or(0.0),
    }
}

/// Why a variable spring hanger does not apply its cold load. A missing,
/// zero, negative or non-finite cold load is refused before any solve
/// (`SPRING_HANGER_LOAD_MISSING`, blocking), and an unknown node too
/// (`SUPPORT_NODE_UNKNOWN`); they are decided here as well so that no site
/// applies a load the decision did not admit.
#[derive(Debug, Clone, PartialEq)]
pub(crate) enum NotApplied {
    /// The record carries a `nonlinear` member: its nonlinear law governs.
    NonlinearRecord,
    /// No entered `hanger.cold_load`.
    ColdLoadMissing,
    /// The entered cold load is not a finite positive force.
    ColdLoadNotPositive,
    /// No stiffness DOF can be read from the record.
    StiffnessDofUnreadable,
    /// The stiffness DOF is rotational, where a force cannot act.
    RotationalDof(FrameDof),
    /// The support node is not in the model.
    UnknownNode,
}

impl NotApplied {
    /// A fixed token per reason, for the review row's consumption key.
    pub(crate) fn token(&self) -> &'static str {
        match self {
            Self::NonlinearRecord => "nonlinear_record",
            Self::ColdLoadMissing => "cold_load_missing",
            Self::ColdLoadNotPositive => "cold_load_not_positive",
            Self::StiffnessDofUnreadable => "stiffness_dof_unreadable",
            Self::RotationalDof(_) => "rotational_dof",
            Self::UnknownNode => "unknown_node",
        }
    }

    pub(crate) fn reason(&self) -> String {
        match self {
            Self::NonlinearRecord => "the record carries a nonlinear member, whose own law governs its DOF".into(),
            Self::ColdLoadMissing => "no hanger.cold_load is entered".into(),
            Self::ColdLoadNotPositive => "the entered hanger.cold_load is not a finite positive force".into(),
            Self::StiffnessDofUnreadable => "no stiffness DOF can be read from the record".into(),
            Self::RotationalDof(dof) => format!("its stiffness DOF {} is rotational, and the cold load is a force", dof_name(*dof)),
            Self::UnknownNode => "the support node is not present in the model".into(),
        }
    }
}

/// The stiffness DOF as `build_model` chooses it, without its `UZ` fallback.
fn stiffness_dof(support: &PreviewSupport) -> Option<FrameDof> {
    support_stiffness_input(support)
        .and_then(|input| parse_dof(&input.dof).ok())
        .or_else(|| support.restraints.first().and_then(|token| parse_dof(token).ok()))
}

fn decide(model: &PreviewModel, support: &PreviewSupport) -> Result<Preload, NotApplied> {
    if support.nonlinear.is_some() {
        return Err(NotApplied::NonlinearRecord);
    }
    let cold = support
        .hanger
        .as_ref()
        .and_then(|hanger| hanger.cold_load.as_ref())
        .ok_or(NotApplied::ColdLoadMissing)?;
    if !(cold.value.is_finite() && cold.value > 0.0) {
        return Err(NotApplied::ColdLoadNotPositive);
    }
    let dof = stiffness_dof(support).ok_or(NotApplied::StiffnessDofUnreadable)?;
    if !dof.is_translational() {
        return Err(NotApplied::RotationalDof(dof));
    }
    let node_index = node_index(model, &support.node).ok_or(NotApplied::UnknownNode)?;
    Ok(Preload { node_index, dof, cold_load_newtons: cold.value, direction: hanger_direction(support) })
}

/// The one decision: every variable spring hanger of `model`, in document
/// order, with its preload or the reason it has none. No reason depends on
/// the case: a held spring is absent from its held case's replaced model.
pub(crate) fn dispositions(model: &PreviewModel) -> Vec<(&PreviewSupport, Result<Preload, NotApplied>)> {
    model
        .supports
        .iter()
        .filter(|support| is_variable_spring_hanger(support))
        .map(|support| (support, decide(model, support)))
        .collect()
}

/// The preload of the support the caller already holds, if it is a variable
/// spring hanger that applies one: the same decision [`dispositions`] makes
/// for it, made for this support alone (one node search, not one per hanger).
/// Support IDs are unique in any model that is solved (`DUPLICATE_ID` blocks),
/// so this is the disposition [`dispositions`] gives the support's ID.
pub(crate) fn applied(model: &PreviewModel, support: &PreviewSupport) -> Option<Preload> {
    if !is_variable_spring_hanger(support) {
        return None;
    }
    decide(model, support).ok()
}

/// Whether any spring applies its cold load: a fixed-load source for the
/// combination gates' fixed-load count rule, as a consumed constant-effort
/// support is.
pub(crate) fn fixed_load_source(model: &PreviewModel) -> bool {
    dispositions(model).iter().any(|(_, disposition)| disposition.is_ok())
}

/// The case ledger's preload terms, one per applying spring (S11 section 4.2:
/// one term per application), beside the constant-effort seam.
pub(crate) fn add_loads(ledger: &mut LoadLedger, model: &PreviewModel) {
    for (support, disposition) in dispositions(model) {
        if let Ok(preload) = disposition {
            for (dof, value) in preload.terms() {
                ledger.push(&support.id, dof, value);
            }
        }
    }
}

/// The spring's published action on its DOF slot: the cold load's component there
/// (F_cold n_slot; F_cold with no direction) plus the spring term -k*(u - g) the
/// caller formed, where the spring applies its cold load.
pub(crate) fn with_cold_load(model: &PreviewModel, support: &PreviewSupport, slot: usize, spring_term: f64) -> f64 {
    match applied(model, support) {
        Some(preload) if preload.direction.is_none() => preload.cold_load_newtons + spring_term,
        Some(preload) => preload.cold_load_newtons * preload.along(slot) + spring_term,
        None => spring_term,
    }
}

/// A skewed spring hanger's published force (`skew::attribute`'s spring reaction,
/// -k n.(u - g) on the pipe, by global component and along n) with its cold load
/// added: F_cold n and F_cold along n.
pub(crate) fn with_skew_cold_load(model: &PreviewModel, support: &PreviewSupport, global: [f64; 3], along: f64) -> ([f64; 3], f64) {
    match applied(model, support).and_then(|preload| preload.direction.map(|n| (preload.cold_load_newtons, n))) {
        Some((cold, n)) => ([global[0] + cold * n[0], global[1] + cold * n[1], global[2] + cold * n[2]], along + cold),
        None => (global, along),
    }
}

/// W2's admission (F1b): a case with a preload term is outside the declared
/// subset, named as its own family.
pub(crate) const W2_FAMILY: &str = "variable_spring_hanger_preload";

pub(crate) const APPLIED_LOAD_KIND: &str = "variable_spring_hanger_applied_load";
/// The `combination_derivation` member stating that a spring applies its cold
/// load in the solve (a fixed-load source beside `consuming_constant_effort`);
/// present, and `true`, only where [`fixed_load_source`] holds, so that a
/// document without an applying spring keeps its bytes.
pub(crate) const COLD_LOAD_FACT: &str = "applying_variable_spring_cold_load";
pub(crate) const NOT_APPLIED: &str = "SPRING_HANGER_COLD_LOAD_NOT_APPLIED";
pub(crate) const INSTALLED_DIFFERS: &str = "SPRING_HANGER_INSTALLED_LOAD_DIFFERS_FROM_COLD_LOAD";
const APPLIED_SIGN_CONVENTION: &str = "positive value is the user-entered cold load of the variable spring hanger, applied as a constant force on the pipe along the positive axis of its translational stiffness DOF in this load case; the spring keeps its entered rate, and its published support force is this cold load minus the rate times the displacement relative to its base; no catalog or default value is supplied";
/// A directed hanger's applied row (DEL-04-03 REQ-014): the direction is the record's.
pub(crate) const DIRECTED_APPLIED_SIGN_CONVENTION: &str = "positive value is the user-entered cold load of the variable spring hanger, applied as a constant force on the pipe along its record's direction, the direction in which it pushes the pipe, in this load case; the spring keeps its entered rate along that direction, and its published support force, along that direction, is this cold load minus the rate times the displacement along that direction relative to its base; no catalog or default value is supplied";

fn text_or<'a>(value: Option<&'a str>, missing: &'a str) -> &'a str {
    value.filter(|value| !value.trim().is_empty()).unwrap_or(missing)
}

/// Per solved case: one applied-force row per applying spring, and one
/// non-blocking warning per spring whose cold load is not applied.
pub(crate) fn append_results(
    results: &mut Vec<ResultItem>,
    diagnostics: &mut Vec<Diagnostic>,
    model: &PreviewModel,
    case: &PreviewLoadCase,
) {
    for (support, disposition) in dispositions(model) {
        let suffix = stable_suffix(&support.id);
        match disposition {
            Ok(preload) => {
                let hanger = support.hanger.as_ref();
                let source = text_or(hanger.and_then(|h| h.source_reference.as_deref()), "source_reference_missing");
                let manufacturer = text_or(hanger.and_then(|h| h.manufacturer_reference.as_deref()), "manufacturer_reference_missing");
                let review = text_or(hanger.and_then(|h| h.load_side_review_reference.as_deref()), "load_side_review_reference_missing");
                let dof = dof_name(preload.dof);
                let directed = preload.direction.is_some();
                results.push(ResultItem {
                    component_body: None,
                    id: format!("result:spring-hanger:{suffix}:applied-load"),
                    kind: APPLIED_LOAD_KIND.to_string(),
                    value: preload.cold_load_newtons,
                    unit: "N".to_string(),
                    entity_ref: support.id.clone(),
                    basis_ref: None,
                    source_result_refs: Vec::new(),
                    metadata: Some(ResultMetadata {
                        component: APPLIED_LOAD_KIND.to_string(),
                        coordinate_system: "global".to_string(),
                        location: if directed { format!("{}:direction applied load", support.node) } else { format!("{}:{dof} applied load", support.node) },
                        basis: if directed {
                            format!("support_family=variable_spring_hanger;consumed_direction=record_direction;source={source};manufacturer={manufacturer};load_side_review={review};mechanics_consumption=assembled_solve_cold_load;dec_ref=DEC-049")
                        } else {
                            format!("support_family=variable_spring_hanger;consumed_dof={dof};source={source};manufacturer={manufacturer};load_side_review={review};mechanics_consumption=assembled_solve_cold_load;dec_ref=DEC-049")
                        },
                        sign_convention: if directed { DIRECTED_APPLIED_SIGN_CONVENTION } else { APPLIED_SIGN_CONVENTION }.to_string(),
                    }),
                });
            }
            Err(reason) => diagnostics.push(diag(
                &format!("diagnostic:spring-hanger:{suffix}:cold-load-not-applied:{}", stable_suffix(&case.id)),
                NOT_APPLIED,
                "warning",
                format!("variable spring hanger {}: its cold load is not applied in load case {}, because {}; the spring acts with its rate only, and no applied force is published for it in this case", support.id, case.id, reason.reason()),
                vec![support.id.clone(), case.id.clone()],
            )),
        }
    }
}

/// The authored `hanger.mechanics_consumption` key's word when the document has none.
const AUTHORED_MISSING: &str = "mechanics_consumption_missing";

/// The load cases that hold `support` (DEL-05-01 REQ-014, DEL-04-07 REQ-011): a
/// hydrostatic test case that holds springs and constant-effort supports solves a held
/// variable spring as a rigid restraint, so neither its rate nor its cold load acts there.
fn held_cases(model: &PreviewModel, support: &PreviewSupport) -> Vec<String> {
    if !crate::hydrostatic::is_holdable_family(support) {
        return Vec::new();
    }
    model.load_cases.iter().filter(|case| crate::hydrostatic::holds_supports(case)).map(|case| case.id.clone()).collect()
}

/// Whether every one of the model's load cases holds `support`.
fn held_in_every_case(model: &PreviewModel, held: &[String]) -> bool {
    !model.load_cases.is_empty() && held.len() == model.load_cases.len()
}

/// "load case A holds" or "load cases A, B hold".
fn cases_hold(held: &[String]) -> String {
    if held.len() == 1 { format!("load case {} holds", held[0]) } else { format!("load cases {} hold", held.join(", ")) }
}

/// The sentence a review row adds for the cases that hold the support, or nothing.
fn held_clause(held: &[String]) -> String {
    if held.is_empty() {
        String::new()
    } else {
        format!("; {} the support as a rigid restraint, where neither its rate nor its cold load acts", cases_hold(held))
    }
}

/// The variable spring hanger stiffness review row's sign convention: the rate the
/// solve assembles at the stiffness DOF, and the cases that hold the support.
pub(crate) fn stiffness_sign_convention(model: &PreviewModel, support: &PreviewSupport) -> String {
    let held = held_cases(model, support);
    if held_in_every_case(model, &held) {
        return "positive value is the user-entered variable spring hanger stiffness; every load case holds the support as a rigid restraint, so the solve assembles it in no load case; no catalog/default value is supplied".to_string();
    }
    if hanger_direction(support).is_some() {
        return format!("positive value is the user-entered variable spring hanger stiffness, the spring rate the solve assembles along its record's direction{}; no catalog/default value is supplied", held_clause(&held));
    }
    format!("positive value is the user-entered variable spring hanger stiffness, the spring rate the solve assembles at its stiffness DOF{}; no catalog/default value is supplied", held_clause(&held))
}

/// A variable spring hanger review row's basis (DEL-04-11 REQ-014): the author's
/// `mechanics_consumption` under `authored_mechanics_consumption`, verbatim, and under
/// `mechanics_consumption` what the solve consumed, in the product's own words, from
/// [`dispositions`]. `field` is `None` for the stiffness row.
pub(crate) fn review_basis(
    model: &PreviewModel,
    support: &PreviewSupport,
    field: Option<&str>,
    source: &str,
    manufacturer: &str,
    load_side_review: &str,
) -> String {
    let authored = text_or(support.hanger.as_ref().and_then(|h| h.mechanics_consumption.as_deref()), AUTHORED_MISSING);
    let held = held_cases(model, support);
    let every = held_in_every_case(model, &held);
    match field {
        None => {
            let dof = support_stiffness_input(support).map_or("", |input| input.dof.as_str());
            let consumed = if every {
                "held_in_every_load_case".to_string()
            } else if held.is_empty() {
                "assembled_solve_spring_rate".to_string()
            } else {
                format!("assembled_solve_spring_rate_except_held_cases:{}", held.join(","))
            };
            format!("support_family=variable_spring_hanger;user_entered_dof={dof};source={source};manufacturer={manufacturer};authored_mechanics_consumption={authored};mechanics_consumption={consumed};dec_ref=DEC-049")
        }
        Some(field) => {
            let held_token = if held.is_empty() { String::new() } else { format!("_except_held_cases:{}", held.join(",")) };
            let consumed = match field {
                "cold-load" if every => "held_in_every_load_case".to_string(),
                "cold-load" => match decide(model, support) {
                    Ok(_) => format!("assembled_solve_cold_load{held_token}"),
                    Err(reason) => format!("cold_load_not_applied_{}{held_token}", reason.token()),
                },
                _ => "review_only".to_string(),
            };
            format!("support_family=variable_spring_hanger;field={field};source={source};manufacturer={manufacturer};load_side_review={load_side_review};authored_mechanics_consumption={authored};mechanics_consumption={consumed};dec_ref=DEC-049")
        }
    }
}

/// A variable spring hanger load review row's sign convention: the cold load's row
/// says what the solve did with it; every other row keeps the review sentence.
pub(crate) fn review_sign_convention(model: &PreviewModel, support: &PreviewSupport, field: &str) -> String {
    if field != "cold-load" {
        return "positive value is user-entered variable spring hanger input evidence; load-side and travel review remain human-reviewed preview metadata".to_string();
    }
    let held = held_cases(model, support);
    if held_in_every_case(model, &held) {
        return "positive value is the user-entered variable spring hanger cold load; every load case holds the support as a rigid restraint, so the solve applies it in no load case".to_string();
    }
    let others = if held.is_empty() { "every load case" } else { "every other load case" };
    match decide(model, support) {
        Ok(preload) if preload.direction.is_some() => format!("positive value is the user-entered variable spring hanger cold load, applied in the solve as a constant force on the pipe along its record's direction, the direction in which it pushes the pipe, in {others}{}", held_clause(&held)),
        Ok(_) => format!("positive value is the user-entered variable spring hanger cold load, applied in the solve as a constant force on the pipe along the positive axis of its stiffness DOF in {others}{}", held_clause(&held)),
        Err(reason) => format!("positive value is the user-entered variable spring hanger cold load, not applied in the solve because {}; the spring acts with its rate only{}", reason.reason(), held_clause(&held)),
    }
}

/// Once per solve, on normalized values: a warning for each variable spring
/// hanger whose entered installed load differs from its cold load. The hot
/// load is review data and warns nothing.
pub(crate) fn append_model_diagnostics(model: &PreviewModel, diagnostics: &mut Vec<Diagnostic>) {
    for support in model.supports.iter().filter(|support| is_variable_spring_hanger(support)) {
        let Some(hanger) = support.hanger.as_ref() else { continue };
        let (Some(installed), Some(cold)) = (hanger.installed_load.as_ref(), hanger.cold_load.as_ref()) else { continue };
        if installed.value != cold.value || installed.unit != cold.unit {
            diagnostics.push(diag(
                &format!("diagnostic:spring-hanger:{}:installed-differs-from-cold", stable_suffix(&support.id)),
                INSTALLED_DIFFERS,
                "warning",
                format!("variable spring hanger {}: its installed load ({} {}) differs from its cold load ({} {}); the installed load is review data only", support.id, installed.value, installed.unit, cold.value, cold.unit),
                vec![support.id.clone(), "hanger.installed_load".to_string(), "hanger.cold_load".to_string()],
            ));
        }
    }
}

/// The message of a fixed-load gate code, naming its actual source. A model
/// whose only fixed-load source is a constant-effort support keeps the
/// existing text byte for byte; with an applying spring the sentence names
/// the spring's cold load in the same form.
pub(crate) fn fixed_load_gate_message(code: &str, constant_effort: bool, springs: bool, existing: &str) -> String {
    if !springs {
        return existing.to_string();
    }
    let (source, acts, each, counted) = if constant_effort {
        ("a constant-effort support's force and a variable spring hanger's cold load", "act", "each", "a constant-effort support and a variable spring hanger's cold load would be")
    } else {
        ("a variable spring hanger's cold load", "acts", "it", "a variable spring hanger's cold load would be")
    };
    match code {
        combination_messages::CONSTANT_EFFORT_UNSIGNED_OPERAND => format!("Combination withheld: {source} {acts} in every case state; an absolute sum or SRSS of operands whose fixed-load count is not exactly 0 would count {each} once per term with its sign discarded."),
        combination_messages::CONSTANT_EFFORT_OPERAND_MIXED => format!("Combination withheld: an operand's fixed-load count is undefined, so the number of times this combination counts {source} cannot be decided."),
        combination_messages::CONSTANT_EFFORT_REQUIRES_SOLVE => format!("Combination withheld: {counted} counted by the sum of factors instead of once."),
        _ => existing.to_string(),
    }
}

#[cfg(test)]
#[path = "spring_preload_tests.rs"]
pub(crate) mod tests;
