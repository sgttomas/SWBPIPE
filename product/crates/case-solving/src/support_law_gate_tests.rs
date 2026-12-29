//! The nonlinear support law gate on solved documents (DEL-04-07; C4 of the gate's
//! brief). Every test here is of the first kind: it runs a real document solve,
//! on both routes and in both solver modes, and alters one judged row or the node
//! total of the case before the same gate the case loop calls reads them
//! (`support_law_gate::ALTERATION`). The unaltered solve must publish; the altered
//! one must be refused with `NONLINEAR_SUPPORT_LAW_UNMET` and publish nothing
//! (the blocked document: `MODEL_INCOMPLETE`, no row of any case). They need no
//! product path that publishes a broken row, so they keep working after the
//! shared-DOF repair. The second kind, main's own shared-DOF rows, is in
//! `tests/support_law_gate.rs`.
use crate::support_law_gate::{Source, ALTERATION, RECORD};
use crate::{run_linear_static_preview_value_with_mode, PreviewSolverMode, ResultItem, ResultMetadata};
use open_pipe_stress_result_export::support_law::{Law, CODE};
use serde_json::{json, Value};

#[path = "../tests/common/support_law_faults.rs"]
mod faults;

const MODES: [PreviewSolverMode; 2] = [PreviewSolverMode::SparseInteractive, PreviewSolverMode::DenseScrutiny];
const PROV: &str = "support_law_gate_test_invented";
const STATE: &str = "nonlinear_support_active_set_state_code";
const DISPLACEMENT: &str = "nonlinear_support_final_displacement";
const REACTION: &str = "nonlinear_support_final_reaction";
const NORMAL_INPUT: &str = "nonlinear_support_friction_normal_reaction_input";
const NORMAL_DERIVED: &str = "nonlinear_support_friction_normal_reaction_derived";
/// The tip node's global DOF indices (node index 1, six per node).
const TIP_UY: usize = 7;

#[derive(Debug, Clone, Copy, PartialEq)]
enum Route {
    Exact,
    PressureFree,
}
const ROUTES: [Route; 2] = [Route::Exact, Route::PressureFree];

fn q(value: f64, unit: &str) -> Value {
    json!({"value": value, "unit": unit})
}

fn nonlinear(id: &str, spec: Value) -> Value {
    json!({"id": id, "node": "node:1", "family": "nonlinear", "restraints": [], "provenance": PROV, "nonlinear": spec})
}
fn one_way(id: &str, dof: &str, sense: &str, start: &str) -> Value {
    nonlinear(id, json!({"behavior": "one_way", "dof": dof, "initial_state": start, "active_when": format!("{sense}_reaction")}))
}
fn lift_off(id: &str, dof: &str, sense: &str, start: &str) -> Value {
    nonlinear(id, json!({"behavior": "lift_off", "dof": dof, "initial_state": start, "contact_when": format!("{sense}_reaction")}))
}
fn gap(id: &str, dof: &str, closes: &str, clearance_m: f64) -> Value {
    nonlinear(id, json!({"behavior": "gap", "dof": dof, "initial_state": "inactive", "closes_when": format!("{closes}_displacement"), "gap": q(clearance_m, "m")}))
}
fn shoe(id: &str, dof: &str, mu: f64, normal: Value) -> Value {
    let mut spec = json!({"behavior": "friction", "dof": dof, "initial_state": "sticking", "friction_coefficient": q(mu, "1")});
    match normal {
        Value::Number(_) => spec["normal_reaction"] = q(normal.as_f64().unwrap(), "N"),
        source => spec["normal_reaction_source"] = source,
    }
    nonlinear(id, spec)
}

/// An invented 1 m cantilever along X (OD 120 mm, wall 10 mm, E 200 GPa), anchored at
/// node:0, its nonlinear supports and loads at the tip node:1; one load case.
fn document(route: Route, supports: Vec<Value>, loads: &[(&str, f64)]) -> Value {
    document_at(route, (1.0, 0.0, 0.0), supports, loads)
}

/// The same cantilever with its tip at `tip` (m).
fn document_at(route: Route, tip: (f64, f64, f64), supports: Vec<Value>, loads: &[(&str, f64)]) -> Value {
    let exact = route == Route::Exact;
    let mut section = json!({"outside_diameter": q(0.12, "m"), "wall_thickness": q(0.01, "m")});
    let mut material = json!({"id": "material:m", "elastic_modulus": q(200e9, "Pa"), "provenance": PROV});
    if exact {
        section["mill_tolerance"] = q(0.0, "m");
        section["corrosion_allowance"] = q(0.0, "m");
        material["constitutive_basis"] = json!("homogeneous_isotropic_E_nu_v1");
        material["poisson_ratio"] = q(0.25, "1");
    } else {
        material["shear_modulus"] = q(80e9, "Pa");
    }
    let mut all = vec![json!({"id": "support:root", "node": "node:0", "family": "anchor", "restraints": ["UX", "UY", "UZ", "RX", "RY", "RZ"], "provenance": PROV})];
    all.extend(supports);
    let loads: Vec<Value> = loads
        .iter()
        .enumerate()
        .map(|(i, (axis, f))| json!({"id": format!("load:{i}"), "category": "concentrated_force", "target": {"type": "node", "node": "node:1"},
            "direction": format!("global_{axis}"), "magnitude": q(*f, "N"), "dimension": "force", "provenance": PROV}))
        .collect();
    let mut case = json!({"id": "case:c", "primitive_loads": loads, "provenance": PROV});
    let mut model = json!({"schema_version": "0.9.0", "document_kind": "openpipestress.product_preview.model",
        "project": {"id": "project:law", "units": {"length": "m", "force": "N", "angle": "rad", "pressure": "Pa", "stress": "Pa", "temperature": "degC"}},
        "analysis_status": {"mechanics": "ready_for_preview_diagnostics", "rule_check": "not_performed_user_rule_inputs_missing", "professional_acceptance": "not_provided"},
        "nodes": [{"id": "node:0", "position": {"x": 0.0, "y": 0.0, "z": 0.0}, "provenance": PROV}, {"id": "node:1", "position": {"x": tip.0, "y": tip.1, "z": tip.2}, "provenance": PROV}],
        "pipe_segments": [{"id": "pipe:0-1", "from": "node:0", "to": "node:1", "section": section, "material": "material:m", "y_reference": {"x": 0.0, "y": 1.0, "z": 0.0}, "provenance": PROV}],
        "materials": [material], "supports": all, "components": [], "load_cases": [], "combinations": []});
    if exact {
        model["pressure_contract"] = json!({"version": "3.0.0", "mode": "exact_pressure_v3", "shear_model": "euler_bernoulli"});
        case["pressure_regions"] = json!([]);
    }
    model["load_cases"] = json!([case]);
    json!({"model": model, "materials": []})
}

type Alter = fn(&str, bool, &mut Vec<ResultItem>, &mut Vec<f64>);

/// Solves `doc` with `alter` (if any) installed on the gate; the envelope and the
/// gate's findings, per call.
pub(crate) fn solve(doc: &Value, mode: PreviewSolverMode, alter: Option<Alter>) -> (Value, Vec<(String, bool, Vec<Law>)>) {
    let (envelope, calls) = solve_recorded(doc, mode, alter);
    (envelope, calls.into_iter().map(|c| (c.case, c.held, c.laws)).collect())
}

pub(crate) fn solve_recorded(doc: &Value, mode: PreviewSolverMode, alter: Option<Alter>) -> (Value, Vec<crate::support_law_gate::GateCall>) {
    RECORD.with(|f| f.borrow_mut().clear());
    ALTERATION.with(|a| *a.borrow_mut() = alter.map(|f| Box::new(f) as crate::support_law_gate::Alteration));
    let envelope = run_linear_static_preview_value_with_mode(doc.clone(), mode).expect("the entry accepts the document");
    ALTERATION.with(|a| *a.borrow_mut() = None);
    let calls = RECORD.with(|f| std::mem::take(&mut *f.borrow_mut()));
    (serde_json::to_value(envelope).unwrap(), calls)
}

fn set(rows: &mut [ResultItem], kind: &str, entity: &str, value: f64) {
    let row = rows.iter_mut().find(|r| r.kind == kind && r.entity_ref == entity).unwrap_or_else(|| panic!("no {kind} row of {entity}"));
    row.value = value;
}

/// A support's displacement published in every row that states it: its own row and
/// its node's row at its DOF (part B of round two holds the two equal).
fn set_motion(rows: &mut [ResultItem], support: &str, node: &str, value: f64) {
    let dof = rows.iter().find(|r| r.kind == DISPLACEMENT && r.entity_ref == support).and_then(|r| r.metadata.as_ref()).map(|m| m.location.to_ascii_uppercase()).unwrap_or_else(|| panic!("no displacement row of {support}"));
    let slot = ["UX", "UY", "UZ", "RX", "RY", "RZ"].iter().position(|d| *d == dof).unwrap_or_else(|| panic!("{support}: DOF {dof}"));
    for row in rows.iter_mut().filter(|r| (r.kind == DISPLACEMENT && r.entity_ref == support) || (r.kind == crate::support_law_gate::NODAL[slot] && r.entity_ref == node)) {
        row.value = value;
    }
}

fn set_component(rows: &mut [ResultItem], support: &str, component: &str, value: f64) {
    let row = rows
        .iter_mut()
        .find(|r| r.kind == "support_reaction_component_v2" && r.entity_ref == support && r.metadata.as_ref().is_some_and(|m| m.component == component))
        .unwrap_or_else(|| panic!("no {component} component of {support}"));
    row.value = value;
}

/// Sets a support's own force in every row that publishes it: its final reaction
/// and its signed component at its DOF (on the pressure-free route, its vector's).
fn set_force(rows: &mut [ResultItem], support: &str, component: &str, value: f64) {
    set(rows, REACTION, support, value);
    for r in rows.iter_mut().filter(|r| r.kind == "support_reaction_component_v2" && r.entity_ref == support && r.metadata.as_ref().is_some_and(|m| m.component == component)) {
        r.value = value;
    }
}

fn law_diagnostics(envelope: &Value) -> Vec<&Value> {
    envelope["diagnostics"].as_array().unwrap().iter().filter(|d| d["code"] == CODE).collect()
}

fn assert_published(envelope: &Value, label: &str) {
    assert_eq!(envelope["status"]["mechanics"], "MECHANICS_SOLVED", "{label}: {}", envelope["diagnostics"]);
    assert!(law_diagnostics(envelope).is_empty(), "{label}");
    assert!(!envelope["results"].as_array().unwrap().is_empty(), "{label}");
}

/// The refusal: one blocking law diagnostic naming the case and the support, the
/// blocked document, and nothing of any case published.
fn assert_refused(envelope: &Value, support: &str, law_sentence: &str, label: &str) {
    assert_eq!(envelope["status"]["mechanics"], "MODEL_INCOMPLETE", "{label}");
    assert!(envelope["results"].as_array().unwrap().is_empty(), "{label}");
    let found = law_diagnostics(envelope);
    assert_eq!(found.len(), 1, "{label}: {}", envelope["diagnostics"]);
    let d = found[0];
    assert_eq!(d["severity"], "blocking", "{label}");
    assert_eq!(d["id"], "diagnostic:nonlinear-support-law:case-c", "{label}");
    let message = d["message"].as_str().unwrap();
    assert!(message.starts_with("Load case case:c: "), "{label}: {message}");
    assert!(message.contains(law_sentence), "{label}: {message}");
    assert!(message.ends_with("No result of this document is published."), "{label}: {message}");
    assert!(message.len() <= open_pipe_stress_result_export::support_law::MESSAGE_BOUND, "{label}");
    let refs: Vec<&str> = d["affected_refs"].as_array().unwrap().iter().map(|r| r.as_str().unwrap()).collect();
    assert_eq!(refs.first(), Some(&"case:c"), "{label}");
    assert!(refs.contains(&support) && refs.contains(&"node:1"), "{label}: {refs:?}");
}

struct Alteration {
    name: &'static str,
    supports: fn() -> Vec<Value>,
    loads: &'static [(&'static str, f64)],
    alter: Alter,
    /// The laws the altered case breaks, in the gate's order.
    laws: &'static [Law],
    /// The support the first finding names.
    support: &'static str,
}

fn rest() -> Vec<Value> {
    vec![one_way("support:rest", "UY", "positive", "active")]
}
fn gap_up() -> Vec<Value> {
    vec![gap("support:gap", "UY", "positive", 0.001)]
}
fn entered_shoe() -> Vec<Value> {
    vec![shoe("support:shoe", "UY", 0.3, json!(10000.0))]
}
fn derived_shoe() -> Vec<Value> {
    vec![one_way("support:rest", "UZ", "positive", "active"), shoe("support:shoe", "UY", 0.3, json!({"support_ref": "support:rest", "dof": "UZ"}))]
}

/// One altered row per law, each on a model whose own rows meet every law.
const ALTERATIONS: &[Alteration] = &[
    // Load down onto the rest: active, +5,000 N.
    Alteration { name: "a stop pulling", supports: rest, loads: &[("y", -5000.0)], alter: |_, _, rows, total| { set_force(rows, "support:rest", "Fy", -5000.0); total[TIP_UY] = -5000.0; }, laws: &[Law::StopPulls, Law::GroupInfeasible], support: "support:rest" },
    Alteration { name: "an active stop off its seat", supports: rest, loads: &[("y", -5000.0)], alter: |_, _, rows, _| set_motion(rows, "support:rest", "node:1", 1.0), laws: &[Law::ActiveNotAtSeat], support: "support:rest" },
    Alteration { name: "a state not of its class", supports: rest, loads: &[("y", -5000.0)], alter: |_, _, rows, _| set(rows, STATE, "support:rest", 2.0), laws: &[Law::StateNotOfClass], support: "support:rest" },
    Alteration { name: "a node out of balance", supports: rest, loads: &[("y", -5000.0)], alter: |_, _, _, total| total[TIP_UY] += 10.0, laws: &[Law::NodeOutOfBalance], support: "support:rest" },
    // Load up, away from the rest: released.
    Alteration { name: "a released support with 1 N", supports: rest, loads: &[("y", 5000.0)], alter: |_, _, rows, _| set_force(rows, "support:rest", "Fy", 1.0), laws: &[Law::ReleasedCarriesForce, Law::NodeOutOfBalance], support: "support:rest" },
    Alteration { name: "a released support past its seat", supports: rest, loads: &[("y", 5000.0)], alter: |_, _, rows, _| set_motion(rows, "support:rest", "node:1", -1.0), laws: &[Law::ReleasedPenetrates], support: "support:rest" },
    // A 1 mm gap closed by 20 kN.
    Alteration { name: "a closed gap not at its clearance", supports: gap_up, loads: &[("y", 20000.0)], alter: |_, _, rows, _| set_motion(rows, "support:gap", "node:1", 1.5), laws: &[Law::GapClosedNotAtClearance], support: "support:gap" },
    Alteration { name: "a closed gap pulling", supports: gap_up, loads: &[("y", 20000.0)], alter: |_, _, rows, total| { set_force(rows, "support:gap", "Fy", 100.0); total[TIP_UY] = 100.0; }, laws: &[Law::GapClosedPulls, Law::GroupInfeasible], support: "support:gap" },
    // The same gap open under 1 kN.
    Alteration { name: "an open gap past its clearance", supports: gap_up, loads: &[("y", 1000.0)], alter: |_, _, rows, _| set_motion(rows, "support:gap", "node:1", 2.0), laws: &[Law::GapOpenPastClearance], support: "support:gap" },
    // A shoe of capacity 0.3 x 10,000 N sticking under 1 kN.
    Alteration { name: "a sticking support that slipped", supports: entered_shoe, loads: &[("y", 1000.0)], alter: |_, _, rows, _| set_motion(rows, "support:shoe", "node:1", 0.5), laws: &[Law::StickingSlipped], support: "support:shoe" },
    Alteration { name: "friction beyond capacity", supports: entered_shoe, loads: &[("y", 1000.0)], alter: |_, _, rows, total| { set_force(rows, "support:shoe", "Fy", -3001.0); total[TIP_UY] = -3001.0; }, laws: &[Law::StickingBeyondCapacity, Law::GroupInfeasible], support: "support:shoe" },
    Alteration { name: "a normal not as entered", supports: entered_shoe, loads: &[("y", 1000.0)], alter: |_, _, rows, _| set(rows, NORMAL_INPUT, "support:shoe", 9000.0), laws: &[Law::NormalNotEntered], support: "support:shoe" },
    // The same shoe sliding under 5 kN.
    Alteration { name: "a slider below its capacity", supports: entered_shoe, loads: &[("y", 5000.0)], alter: |_, _, rows, total| { set_force(rows, "support:shoe", "Fy", -2000.0); total[TIP_UY] = -2000.0; }, laws: &[Law::SlidingNotAtCapacity, Law::GroupInfeasible], support: "support:shoe" },
    Alteration { name: "a slider of the wrong sign", supports: entered_shoe, loads: &[("y", 5000.0)], alter: |_, _, rows, total| { set_force(rows, "support:shoe", "Fy", 3000.0); total[TIP_UY] = 3000.0; }, laws: &[Law::SlidingWithSlip, Law::GroupInfeasible], support: "support:shoe" },
    Alteration { name: "a slider with no slip", supports: entered_shoe, loads: &[("y", 5000.0)], alter: |_, _, rows, _| set_motion(rows, "support:shoe", "node:1", 0.0), laws: &[Law::SlidingWithoutSlip, Law::SlidingWithSlip], support: "support:shoe" },
    // A shoe whose normal is a rest's bearing force, the rest pressed by 10 kN.
    Alteration { name: "a normal that is not its source's force", supports: derived_shoe, loads: &[("z", -10000.0), ("y", 1000.0)], alter: |_, _, rows, _| set(rows, NORMAL_DERIVED, "support:shoe", 9000.0), laws: &[Law::NormalNotSourceForce], support: "support:shoe" },
    // The normal's source with no published state: the source is named (it was dropped
    // from judgment before round 1 of the review), and the normal it gives is not judged.
    Alteration { name: "a normal source with no published state", supports: derived_shoe, loads: &[("z", -10000.0), ("y", 1000.0)], alter: |_, _, rows, _| rows.retain(|r| !(r.kind == STATE && r.entity_ref == "support:rest")), laws: &[Law::StateUnknown], support: "support:rest" },
    // The rest lifted by 10 kN: released, and the shoe inactive with no normal.
    Alteration { name: "a normal taken from a released source", supports: derived_shoe, loads: &[("z", 10000.0), ("y", 1000.0)], alter: |_, _, rows, _| set(rows, NORMAL_DERIVED, "support:shoe", 1000.0), laws: &[Law::NormalNotSourceForce, Law::FrictionInactiveWithNormal], support: "support:shoe" },
];

#[test]
fn each_law_refuses_its_altered_row_on_both_routes_and_publishes_the_unaltered_case() {
    for a in ALTERATIONS {
        for route in ROUTES {
            let doc = document(route, (a.supports)(), a.loads);
            for mode in MODES {
                let label = format!("{} [{route:?}, {mode:?}]", a.name);
                let (envelope, findings) = solve(&doc, mode, None);
                assert_published(&envelope, &label);
                assert!(findings.iter().all(|(_, _, laws)| laws.is_empty()), "{label}: {findings:?}");
                let (envelope, findings) = solve(&doc, mode, Some(a.alter));
                assert_eq!(findings, [("case:c".to_string(), false, a.laws.to_vec())], "{label}");
                assert_refused(&envelope, a.support, a.laws[0].sentence(), &label);
            }
        }
    }
}

/// Decision 6: the case that would break a narrow scale. Every nonlinear support
/// is released and the anchor carries the load, so the supports' own rows are
/// binary64 noise beside it; it publishes, and 1 N on a released support is refused.
#[test]
fn a_case_whose_nonlinear_supports_are_all_released_passes_and_one_newton_is_refused() {
    let supports = || vec![one_way("support:rest", "UY", "positive", "active"), gap("support:stop", "UZ", "positive", 0.002), lift_off("support:hold", "UX", "positive", "active")];
    for route in ROUTES {
        let doc = document(route, supports(), &[("y", 25000.0), ("z", 50.0), ("x", 100.0)]);
        for mode in MODES {
            let label = format!("all released [{route:?}, {mode:?}]");
            let (envelope, findings) = solve(&doc, mode, None);
            assert_published(&envelope, &label);
            assert_eq!(findings, [("case:c".to_string(), false, vec![])], "{label}");
            let states: Vec<f64> = envelope["results"].as_array().unwrap().iter().filter(|r| r["kind"] == STATE).map(|r| r["value"].as_f64().unwrap()).collect();
            assert_eq!(states, [0.0, 0.0, 0.0], "{label}");
            let (envelope, findings) = solve(&doc, mode, Some(|_, _, rows, _| set_force(rows, "support:stop", "Fz", 1.0)));
            assert_eq!(findings, [("case:c".to_string(), false, vec![Law::ReleasedCarriesForce, Law::NodeOutOfBalance])], "{label}");
            assert_refused(&envelope, "support:stop", Law::ReleasedCarriesForce.sentence(), &label);
        }
    }
}

/// Supports on one degree of freedom (a group) publish each its own force on both
/// routes (DEL-04-04's group law): each member is judged by its own law, the group
/// against the node total, and a right state publishes.
#[test]
fn group_shares_are_published_and_judged_against_the_node_total() {
    let pair = || vec![one_way("support:rest", "UY", "positive", "active"), lift_off("support:hold-down", "UY", "negative", "inactive")];
    let two_stops = || vec![gap("support:near", "UY", "positive", 0.001), one_way("support:far", "UY", "positive", "active")];
    for mode in MODES {
        let doc = document(Route::PressureFree, pair(), &[("y", 5000.0)]);
        let (envelope, findings) = solve(&doc, mode, None);
        assert_published(&envelope, "rest and hold-down");
        assert_eq!(findings, [("case:c".to_string(), false, vec![])]);
        for id in ["support:rest", "support:hold-down"] {
            assert!(envelope["results"].as_array().unwrap().iter().any(|r| r["kind"] == REACTION && r["entity_ref"] == id), "{id}'s force row is published");
        }
        // The hold-down published released while it carries the 5,000 N: its own law
        // refuses the force, and no admissible shares sum to the total.
        let (envelope, findings) = solve(&doc, mode, Some(|_, _, rows, _| set(rows, STATE, "support:hold-down", 0.0)));
        assert_eq!(findings, [("case:c".to_string(), false, vec![Law::ReleasedCarriesForce, Law::GroupInfeasible])]);
        assert_refused(&envelope, "support:hold-down", Law::ReleasedCarriesForce.sentence(), "hold-down released");
        // Two holders at different positions: the seat at 0 cannot hold where the gap closes at 1 mm.
        let doc = document(Route::PressureFree, two_stops(), &[("y", 20000.0)]);
        let (envelope, findings) = solve(&doc, mode, None);
        assert_published(&envelope, "two stops");
        assert_eq!(findings, [("case:c".to_string(), false, vec![])]);
        let (envelope, findings) = solve(&doc, mode, Some(|_, _, rows, _| set(rows, STATE, "support:far", 1.0)));
        assert_eq!(findings, [("case:c".to_string(), false, vec![Law::ActiveNotAtSeat])]);
        assert_refused(&envelope, "support:far", Law::ActiveNotAtSeat.sentence(), "two holders");
    }
}

/// The shapes PR 646's reviewer found at its head (B1, B3), written as altered
/// shares over main's own solve of the same model, so that the test needs no
/// product path that publishes them. On both routes the right shares publish and the
/// reviewer's are refused (since PR 646 the pressure-free route publishes the shares
/// too, so B1's labels there are refused by the hold-down's own law as on the exact
/// route, and by the states against the node total).
fn shares(rows: &mut [ResultItem], entries: &[(&str, f64, f64)]) {
    for (id, state, force) in entries {
        set(rows, STATE, id, *state);
        if rows.iter().any(|r| r.kind == REACTION && r.entity_ref == *id) {
            set(rows, REACTION, id, *force);
            if let Some(c) = rows.iter_mut().find(|r| r.kind == "support_reaction_component_v2" && r.entity_ref == *id && r.metadata.as_ref().is_some_and(|m| m.component == "Fy")) {
                c.value = *force;
            }
        }
    }
}

#[test]
fn the_reviewer_s_wrong_shares_are_refused_and_right_shares_publish() {
    let pair = || vec![one_way("support:rest", "UY", "positive", "active"), lift_off("support:hold-down", "UY", "negative", "inactive")];
    for mode in MODES {
        // B1 at +5,000 N: the right shares are the rest released at 0 and the hold-down bearing.
        let doc = document(Route::Exact, pair(), &[("y", 5000.0)]);
        let (envelope, findings) = solve(&doc, mode, Some(|_, _, rows, total| { total[TIP_UY] = -5000.0; shares(rows, &[("support:rest", 0.0, 0.0), ("support:hold-down", 1.0, -5000.0)]) }));
        assert_eq!(findings, [("case:c".to_string(), false, vec![])], "B1 right");
        assert_published(&envelope, "B1 right shares");
        let (envelope, findings) = solve(&doc, mode, Some(|_, _, rows, total| { total[TIP_UY] = -5000.0; shares(rows, &[("support:rest", 1.0, 0.0), ("support:hold-down", 0.0, -5000.0)]) }));
        assert_eq!(findings, [("case:c".to_string(), false, vec![Law::ReleasedCarriesForce, Law::GroupInfeasible])], "B1 exact");
        assert_refused(&envelope, "support:hold-down", Law::ReleasedCarriesForce.sentence(), "B1 exact");
        let doc = document(Route::PressureFree, pair(), &[("y", 5000.0)]);
        let (envelope, findings) = solve(&doc, mode, Some(|_, _, rows, _| shares(rows, &[("support:rest", 1.0, 0.0), ("support:hold-down", 0.0, -5000.0)])));
        assert_eq!(findings, [("case:c".to_string(), false, vec![Law::ReleasedCarriesForce, Law::GroupInfeasible])], "B1 pressure-free");
        assert_refused(&envelope, "support:hold-down", Law::ReleasedCarriesForce.sentence(), "B1 pressure-free");
        // B3: a closed 1 mm gap and a shoe sliding at 0.3 x 10 kN (its normal from a guide),
        // 10 kN across. Right shares: the shoe at -3,000 N and the gap at the rest.
        let doc = document(Route::Exact, vec![
            json!({"id": "support:guide", "node": "node:1", "family": "guide", "restraints": ["UZ"], "provenance": PROV}),
            gap("support:gap", "UY", "positive", 0.001),
            shoe("support:shoe", "UY", 0.3, json!({"support_ref": "support:guide", "dof": "UZ"})),
        ], &[("z", -10000.0), ("y", 10000.0)]);
        let (envelope, findings) = solve(&doc, mode, Some(|_, _, rows, total| { let t = total[TIP_UY]; shares(rows, &[("support:gap", 1.0, t + 3000.0), ("support:shoe", 3.0, -3000.0)]) }));
        assert_eq!(findings, [("case:c".to_string(), false, vec![])], "B3 right");
        assert_published(&envelope, "B3 right shares");
        let (envelope, findings) = solve(&doc, mode, Some(|_, _, rows, total| { let t = total[TIP_UY]; shares(rows, &[("support:gap", 1.0, t), ("support:shoe", 3.0, 0.0)]) }));
        assert_eq!(findings, [("case:c".to_string(), false, vec![Law::SlidingNotAtCapacity])], "B3");
        assert_refused(&envelope, "support:shoe", Law::SlidingNotAtCapacity.sentence(), "B3");
    }
}

// Why: A row's allowance is its `target` times its `denominator`, and the short message prints only one row.
fn reported_row_bound(global_dof: usize) -> f64 {
    crate::integrity_message::EQUILIBRIUM.with(|seen| {
        // Why: Taking it stops a later solve that gives no report from reading this one.
        let report = seen.borrow_mut().take().expect("the equilibrium report");
        let row = report.rows.iter().find(|r| r.global_dof == global_dof).expect("the row");
        row.target * row.denominator
    })
}

thread_local! {
    /// A value a test hands to its alteration (an `Alter` is a plain function).
    static HANDED: std::cell::Cell<f64> = const { std::cell::Cell::new(0.0) };
}

/// A released support on a free row whose terms cancel: a 1,000 m inclined member
/// under a 1e-6 N tip load, an open 1 mm gap at its tip on UX (the shape of the
/// rt_a3 reference test's inclined gap). Its published force is the free row's
/// binary64 residual, far above 1e-9 of the case's 1e-6 N scale and far below
/// the row's own stated bound: it publishes. The same force set to 100 times that
/// bound is refused. A released support on a degree of freedom another support
/// holds has no free row and is judged on the case scale alone.
#[test]
fn a_released_support_on_a_cancelling_free_row_is_judged_on_the_row_s_own_bound() {
    let lone_gap = || vec![gap("support:gap", "UX", "positive", 0.001)];
    for route in ROUTES {
        let doc = document_at(route, (1000.0, 1000.0 / 3.0, 1000.0 / 7.0), lone_gap(), &[("z", 1e-6)]);
        for mode in MODES {
            let label = format!("cancelling free row [{route:?}, {mode:?}]");
            let (envelope, calls) = solve_recorded(&doc, mode, None);
            assert_published(&envelope, &label);
            assert_eq!(calls.len(), 1);
            assert!(calls[0].laws.is_empty(), "{label}: {:?}", calls[0]);
            let bound = calls[0].bounds.iter().find(|(id, _)| id == "support:gap").and_then(|(_, b)| *b).expect("the gap's DOF is a free row");
            assert_eq!(bound, reported_row_bound(6), "{label}");
            let force = envelope["results"].as_array().unwrap().iter().find(|r| r["kind"] == REACTION && r["entity_ref"] == "support:gap").unwrap()["value"].as_f64().unwrap();
            assert!(force.abs() <= bound, "{label}: {force} within its row's bound {bound}");
            HANDED.with(|h| h.set(100.0 * bound));
            let (envelope, calls) = solve_recorded(&doc, mode, Some(|_, _, rows, total| {
                let f = HANDED.with(|h| h.get());
                set_force(rows, "support:gap", "Fx", f);
                total[6] = f;
            }));
            assert_eq!(calls[0].laws, [Law::ReleasedCarriesForce, Law::GroupInfeasible], "{label}");
            assert_refused(&envelope, "support:gap", Law::ReleasedCarriesForce.sentence(), &label);
        }
    }
    // On the same cancelling member, a released rest whose UY a hold-down holds: no
    // free row, so 1e-13 N on it is refused, though the gap's free row states a
    // bound above that (another row's bound is not this support's).
    let three = || vec![gap("support:gap", "UX", "positive", 0.001), one_way("support:rest", "UY", "positive", "active"), lift_off("support:hold-down", "UY", "negative", "inactive")];
    let doc = document_at(Route::Exact, (1000.0, 1000.0 / 3.0, 1000.0 / 7.0), three(), &[("z", 1e-6), ("y", 1e-6)]);
    for mode in MODES {
        let shared = |rest: f64| -> Alter {
            HANDED.with(|h| h.set(rest));
            |_, _, rows, total| {
                let rest = HANDED.with(|h| h.get());
                let t = total[TIP_UY];
                shares(rows, &[("support:rest", 0.0, rest), ("support:hold-down", 1.0, t - rest)]);
            }
        };
        let (_, calls) = solve_recorded(&doc, mode, Some(shared(0.0)));
        assert!(calls[0].laws.is_empty(), "{mode:?}: {calls:?}");
        let bound_of = |id: &str| calls[0].bounds.iter().find(|(s, _)| s == id).and_then(|(_, b)| *b);
        let gap_bound = bound_of("support:gap").expect("the gap's DOF is a free row");
        assert_eq!(bound_of("support:rest"), None, "the rest's DOF is held");
        assert!(gap_bound > 1e-13, "{gap_bound}");
        let (envelope, calls) = solve_recorded(&doc, mode, Some(shared(1e-13)));
        assert_eq!(calls[0].laws, [Law::ReleasedCarriesForce], "{mode:?}: {calls:?}");
        assert_refused(&envelope, "support:rest", Law::ReleasedCarriesForce.sentence(), "released rest on a held DOF of a cancelling member");
    }
    // A released rest beside a bearing hold-down: no free row, the case scale only.
    let pair = || vec![one_way("support:rest", "UY", "positive", "active"), lift_off("support:hold-down", "UY", "negative", "inactive")];
    for mode in MODES {
        let doc = document(Route::Exact, pair(), &[("y", 5000.0)]);
        let (_, calls) = solve_recorded(&doc, mode, Some(|_, _, rows, total| { total[TIP_UY] = -5000.0; shares(rows, &[("support:rest", 0.0, 0.0), ("support:hold-down", 1.0, -5000.0)]) }));
        assert!(calls[0].laws.is_empty(), "{calls:?}");
        assert!(calls[0].bounds.iter().all(|(_, b)| b.is_none()), "a held DOF is no free row: {calls:?}");
        // 1e-5 N on the released rest: above 1e-9 of the case's 5,000 N scale.
        let (envelope, calls) = solve_recorded(&doc, mode, Some(|_, _, rows, total| { total[TIP_UY] = -5000.0 + 1e-5; shares(rows, &[("support:rest", 0.0, 1e-5), ("support:hold-down", 1.0, -5000.0)]) }));
        assert_eq!(calls[0].laws, [Law::ReleasedCarriesForce], "{calls:?}");
        assert_refused(&envelope, "support:rest", Law::ReleasedCarriesForce.sentence(), "released rest on a held DOF");
    }
}

/// In an ordinary solve a friction support's normal row is what its friction law
/// is judged on: without it the case is refused, on both routes.
#[test]
fn an_ordinary_solve_without_a_friction_normal_row_is_refused() {
    for route in ROUTES {
        let doc = document(route, entered_shoe(), &[("y", 1000.0)]);
        for mode in MODES {
            let (envelope, calls) = solve_recorded(&doc, mode, Some(|_, _, rows, _| rows.retain(|r| r.kind != NORMAL_INPUT)));
            assert_eq!(calls[0].laws, [Law::NormalUnpublished], "{route:?} {mode:?}");
            assert_refused(&envelope, "support:shoe", Law::NormalUnpublished.sentence(), "normal dropped");
        }
    }
    let doc = document(Route::PressureFree, derived_shoe(), &[("z", -10000.0), ("y", 1000.0)]);
    let (_, calls) = solve_recorded(&doc, PreviewSolverMode::SparseInteractive, Some(|_, _, rows, _| rows.retain(|r| r.kind != NORMAL_DERIVED)));
    assert_eq!(calls[0].laws, [Law::NormalUnpublished]);
}

/// The held-status solve: the accounting laws hold for every support; the
/// admissibility of a state is suspended only for a support its report names.
/// The document's own cases publish; a refused held solve withholds its
/// combination by the existing held gate.
mod held {
    use super::*;

    const L: f64 = 4.0;
    const K: f64 = 1_048_576.0;
    const COMB: &str = "comb:o-s-held";

    fn modulus() -> f64 {
        let inner: f64 = 0.12 - 0.02;
        4.0 * K / (std::f64::consts::PI / 4.0 * (0.12 * 0.12 - inner * inner))
    }
    fn fx(id: &str, f: f64) -> Value {
        json!({"id": id, "category": "concentrated_force", "target": {"type": "node", "node": "node:b"}, "direction": "global_x", "magnitude": q(f, "N"), "dimension": "force", "provenance": PROV})
    }
    fn fz(id: &str, f: f64) -> Value {
        json!({"id": id, "category": "concentrated_force", "target": {"type": "node", "node": "node:b"}, "direction": "global_z", "magnitude": q(f, "N"), "dimension": "force", "provenance": PROV})
    }
    fn thermal(id: &str, dt: f64) -> Value {
        json!({"id": id, "category": "thermal", "target": {"type": "element", "pipe": "pipe:a-b"}, "direction": "global_x", "magnitude": q(dt, "degC"), "dimension": "temperature_interval", "provenance": PROV})
    }
    /// op_mf H-2 (validation/references/op_mf_held_status): a 4 m bar with a one-way
    /// support at its tip, held in S at O's state against S's own solution; and a
    /// second one-way support at the tip on UZ, pressed in both cases, which S's
    /// solution does not release.
    pub(super) fn document() -> Value {
        let tip = |id: &str, dof: &str| json!({"id": id, "node": "node:b", "family": "nonlinear", "restraints": [], "provenance": PROV,
            "nonlinear": {"behavior": "one_way", "dof": dof, "initial_state": "active", "active_when": "positive_reaction"}});
        let case = |id: &str, loads: Vec<Value>| json!({"id": id, "primitive_loads": loads, "provenance": PROV});
        json!({"model": {"schema_version": "0.9.0", "document_kind": "openpipestress.product_preview.model",
            "project": {"id": "project:held", "units": {"length": "m", "force": "N", "angle": "rad", "pressure": "Pa", "stress": "Pa", "temperature": "degC"}},
            "analysis_status": {"mechanics": "ready_for_preview_diagnostics", "rule_check": "not_performed_user_rule_inputs_missing", "professional_acceptance": "not_provided"},
            "nodes": [{"id": "node:a", "position": {"x": 0.0, "y": 0.0, "z": 0.0}, "provenance": PROV}, {"id": "node:b", "position": {"x": L, "y": 0.0, "z": 0.0}, "provenance": PROV}],
            "pipe_segments": [{"id": "pipe:a-b", "from": "node:a", "to": "node:b", "section": {"outside_diameter": q(0.12, "m"), "wall_thickness": q(0.01, "m")},
                "material": "material:m", "y_reference": {"x": 0.0, "y": 1.0, "z": 0.0}, "provenance": PROV}],
            "supports": [json!({"id": "support:a", "node": "node:a", "family": "anchor", "restraints": ["UX", "UY", "UZ", "RX", "RY", "RZ"], "provenance": PROV}), tip("support:t", "UX"), tip("support:v", "UZ")],
            "components": [],
            "materials": [{"id": "material:m", "elastic_modulus": q(modulus(), "Pa"), "shear_modulus": q(modulus() / 2.6, "Pa"),
                "thermal_expansion_coefficient": q(1.0 / 65_536.0, "1/degC"), "provenance": PROV}],
            "load_cases": [case("case:S", vec![fx("f-s", 512.0), fz("v-s", -1000.0)]), case("case:O", vec![fx("f-o", 512.0), fz("v-o", -1000.0), thermal("t-o", -16.0)])],
            "combinations": [{"id": COMB, "basis": "result_state_subtraction", "minuend_id": "case:O", "subtrahend_id": "case:S",
                "difference_basis": "operating_minus_sustained", "subtrahend_support_state": "minuend_final", "provenance": PROV}]}, "materials": []})
    }

    fn text(envelope: &Value) -> String {
        envelope.to_string()
    }

    #[test]
    fn the_report_names_supports_and_the_gate_suspends_only_their_admissibility() {
        for mode in MODES {
            let doc = document();
            let (envelope, findings) = solve(&doc, mode, None);
            assert_published(&envelope, "held");
            // Own cases S and O, then S's held solve, every call clean.
            let held: Vec<_> = findings.iter().filter(|(_, held, _)| *held).collect();
            assert_eq!(held.len(), 1, "{findings:?}");
            assert!(findings.iter().all(|(_, _, laws)| laws.is_empty()), "{findings:?}");
            // The report names support:t, held active against S's solution, and not support:v.
            let all = text(&envelope);
            assert!(all.contains("HELD_STATUS_RELEASED"), "{all}");
            assert!(all.contains("support:t held active, classified inactive"), "the report names the support");
            assert!(!all.contains("support:v held"), "support:v is not named");
            assert!(!all.contains("HELD_STATUS_SOLVE_FAILED"));

            // A named support's admissibility is suspended: its held state off its seat passes.
            let (envelope, findings) = solve(&doc, mode, Some(|_, held, rows, _| if held { set(rows, "global_nodal_displacement_x", "node:b", 1.0) }));
            assert!(findings.iter().all(|(_, _, laws)| laws.is_empty()), "{findings:?}");
            assert!(!text(&envelope).contains("HELD_STATUS_SOLVE_FAILED"));

            // An unnamed support's admissibility is not: support:v pulling is refused, and
            // the held operand is withheld while the document's own cases publish.
            let (envelope, findings) = solve(&doc, mode, Some(|_, held, rows, total| if held { set_component(rows, "support:v", "Fz", -1000.0); total[8] = -1000.0; }));
            let held_laws: Vec<_> = findings.iter().filter(|(_, h, _)| *h).map(|(_, _, l)| l.clone()).collect();
            assert_eq!(held_laws, [vec![Law::StopPulls, Law::GroupInfeasible]]);
            assert_eq!(envelope["status"]["mechanics"], "MECHANICS_SOLVED");
            assert!(text(&envelope).contains("HELD_STATUS_SOLVE_FAILED"), "the combination is withheld by the held gate");

            // The accounting laws hold for a named support: out of balance at its node.
            let (envelope, findings) = solve(&doc, mode, Some(|_, held, _, total| if held { total[6] += 10.0 }));
            let held_laws: Vec<_> = findings.iter().filter(|(_, h, _)| *h).map(|(_, _, l)| l.clone()).collect();
            assert_eq!(held_laws, [vec![Law::NodeOutOfBalance]]);
            assert!(text(&envelope).contains("HELD_STATUS_SOLVE_FAILED"));
        }
    }
}


#[test]
fn the_producer_raises_the_module_s_code() {
    assert_eq!(crate::support_law_gate::CODE, CODE);
}

/// On a confirmed nonlinear case the rows are published from the confirmed
/// state's certified reactions: the gate's node totals are those, bit for bit,
/// so a lone support's total equals its published reaction (kd5's confirmed
/// references, re-versioned as their own tests do).
#[test]
fn a_confirmed_case_is_judged_against_the_totals_its_rows_are_published_from() {
    let mut checked = 0;
    for request in [
        include_str!("../../../reference/validation/references/kd5_nonlinear/f1_request.json"),
        include_str!("../../../reference/validation/references/kd5_nonlinear/f1_explicit_request.json"),
        include_str!("../../../reference/validation/references/kd5_nonlinear/f2_request.json"),
        include_str!("../../../reference/validation/references/kd5_nonlinear/u1_request.json"),
        include_str!("../../../reference/validation/references/kd5_nonlinear/u1_rx_request.json"),
    ] {
        let mut doc: Value = serde_json::from_str(request).unwrap();
        doc["model"]["schema_version"] = json!(crate::MODEL_SCHEMA_VERSION);
        for mode in MODES {
            let (envelope, calls) = solve_recorded(&doc, mode, None);
            assert_eq!(envelope["status"]["mechanics"], "MECHANICS_SOLVED");
            let rows = envelope["results"].as_array().unwrap();
            for call in &calls {
                assert!(call.laws.is_empty(), "{call:?}");
                let confirmed = envelope["diagnostics"].as_array().unwrap().iter().any(|d| d["code"] == "NUMERICAL_INTEGRITY_CHECKS_PASSED" && d["affected_refs"].as_array().is_some_and(|r| r.iter().any(|x| x == call.case.as_str())));
                if !confirmed {
                    continue;
                }
                for (node, dof, total) in &call.totals {
                    let support = doc["model"]["supports"].as_array().unwrap().iter()
                        .filter(|s| s["node"] == node.as_str() && s["nonlinear"]["dof"].as_str().is_some_and(|d| d.eq_ignore_ascii_case(dof)))
                        .map(|s| s["id"].as_str().unwrap().to_string()).collect::<Vec<_>>();
                    if support.len() != 1 { continue; }
                    let published = rows.iter().find(|r| r["kind"] == REACTION && r["entity_ref"] == support[0].as_str() && r["basis_ref"]["ref_id"] == call.case.as_str())
                        .map(|r| r["value"].as_f64().unwrap());
                    if let (Some(total), Some(published)) = (total, published) {
                        assert_eq!(total.to_bits(), published.to_bits(), "{} {node} {dof}", call.case);
                        checked += 1;
                    }
                }
            }
        }
    }
    assert!(checked > 0, "no confirmed lone support was checked");
}

/// Round two of the independent review (PR 657): the gate's table of facts,
/// generated from what the gate reads (`GateCall::sources`, the gate's one
/// `source` per fact) and what the law needs of it (`law::need`), and the rows
/// that do not belong. Each fixture solves and publishes unaltered; then every
/// fact each gate call read is made absent (where the law requires it), not a
/// number, infinite either way and repeated, alone, and the call must name that
/// fact. Every fact of `law::FACTS` must be refused so on both routes, and the
/// relative row in a moved-ground case on each route.
mod table {
    use super::*;
    use crate::support_law_gate::{GateCall, INPUT_HELD_STATE};
    use faults::{apply, Fault, FAULTS};
    use open_pipe_stress_result_export::support_law::{Fact, Need, FACTS};
    use std::collections::HashSet;

    /// Solves with `alter` on the gate call of `case` (held or not) only.
    fn solve_altering(doc: &Value, mode: PreviewSolverMode, case: &str, held: bool, alter: impl Fn(&mut Vec<ResultItem>, &mut Vec<f64>) + 'static) -> Vec<GateCall> {
        let case = case.to_string();
        RECORD.with(|f| f.borrow_mut().clear());
        ALTERATION.with(|a| *a.borrow_mut() = Some(Box::new(move |c: &str, h: bool, rows: &mut Vec<ResultItem>, reactions: &mut Vec<f64>| if c == case && h == held { alter(rows, reactions) })));
        let envelope = run_linear_static_preview_value_with_mode(doc.clone(), mode).expect("the entry accepts the document");
        ALTERATION.with(|a| *a.borrow_mut() = None);
        let calls = RECORD.with(|f| std::mem::take(&mut *f.borrow_mut()));
        if !held && calls.iter().any(|call| !call.laws.is_empty() || !call.facts.is_empty()) {
            assert!(envelope.results.is_empty());
            assert!(envelope.diagnostics.iter().any(|d| d.code == CODE && d.severity == "blocking"));
        }
        calls
    }

    /// A committed request re-versioned as the reference tests do, kept to one case.
    fn committed(text: &str, case: &str, exact: bool) -> Value {
        let mut doc: Value = serde_json::from_str(text).unwrap();
        doc["model"]["schema_version"] = json!(crate::MODEL_SCHEMA_VERSION);
        doc["model"]["load_cases"].as_array_mut().unwrap().retain(|c| c["id"] == case);
        if exact {
            doc = crate::pressure_runtime::with_pressurised_cases_named(&doc);
        }
        doc
    }

    fn guide(id: &str, dof: &str) -> Value {
        json!({"id": id, "node": "node:1", "family": "guide", "restraints": [dof], "provenance": PROV})
    }

    fn explicit_motion_contract(mut doc: Value) -> Value {
        let model = &mut doc["model"];
        model["pressure_contract"] = json!({"version": "3.0.0", "mode": "exact_pressure_v3", "shear_model": "euler_bernoulli"});
        for case in model["load_cases"].as_array_mut().unwrap() {
            case["pressure_regions"] = json!([]);
        }
        for pipe in model["pipe_segments"].as_array_mut().unwrap() {
            pipe["section"]["corrosion_allowance"] = q(0.0, "m");
        }
        let material = &mut model["materials"][0];
        let e = material["elastic_modulus"]["value"].as_f64().unwrap();
        let g = material.as_object_mut().unwrap().remove("shear_modulus").unwrap()["value"].as_f64().unwrap();
        material["constitutive_basis"] = json!("homogeneous_isotropic_E_nu_v1");
        material["poisson_ratio"] = q(e / (2.0 * g) - 1.0, "1");
        doc
    }

    /// (name, route, document): every kind and normal source on each route, a
    /// moved ground on each route, and a held-status solve.
    fn fixtures() -> Vec<(String, Route, Value)> {
        let mut out = Vec::new();
        for route in ROUTES {
            out.push((format!("rest, gap and entered shoe {route:?}"), route, document(route, vec![one_way("support:rest", "UY", "positive", "active"), gap("support:gap", "UX", "positive", 0.001), shoe("support:shoe", "UZ", 0.3, json!(1000.0))], &[("y", -5000.0), ("z", 100.0)])));
            out.push((format!("lift-off and bearing shoe {route:?}"), route, document(route, vec![lift_off("support:lift", "UY", "negative", "active"), shoe("support:shoe", "UZ", 0.3, json!({"support_ref": "support:lift", "dof": "UY"}))], &[("y", 5000.0), ("z", 100.0)])));
            out.push((format!("guide and linear shoe {route:?}"), route, document(route, vec![guide("support:guide", "UY"), shoe("support:shoe", "UZ", 0.3, json!({"support_ref": "support:guide", "dof": "UY"}))], &[("y", -5000.0), ("z", 100.0)])));
        }
        for (name, text, case) in [
            ("w16 b3 moved shoe", include_str!("../../../reference/validation/references/w16_nonlinear_motion/requests/b3.json"), "load:STICK"),
            ("w16 b1 moved lift-off", include_str!("../../../reference/validation/references/w16_nonlinear_motion/requests/b1.json"), "load:ACTIVE"),
        ] {
            let doc = committed(text, case, false);
            out.push((name.into(), Route::PressureFree, doc.clone()));
            out.push((name.into(), Route::Exact, explicit_motion_contract(doc)));
        }
        out.push(("rt_a3_s6 ls1_c5 moved lift-off".into(), Route::Exact, committed(include_str!("../../../reference/validation/references/rt_a3_s6/requests/ls1_c5.json"), "load:UNEQUAL", true)));
        out.push(("held".into(), Route::PressureFree, held::document()));
        out
    }

    #[test]
    fn round_two_every_fact_the_gate_reads_absent_or_not_finite_is_refused() {
        let mode = PreviewSolverMode::DenseScrutiny;
        let mut refused: HashSet<(String, Fact)> = HashSet::new();
        let mut relative: HashSet<String> = HashSet::new();
        let mut held_state = false;
        let mut pairs: HashSet<(String, Fact)> = HashSet::new();
        for (name, route, doc) in fixtures() {
            let (envelope, calls) = solve_recorded(&doc, mode, None);
            assert_eq!(envelope["status"]["mechanics"], "MECHANICS_SOLVED", "{name}");
            assert!(!calls.is_empty() && calls.iter().all(|c| c.laws.is_empty()), "{name}: {calls:?}");
            for call in &calls {
                for (support, fact, need, source, restates) in &call.sources {
                    if *need == Need::NotRead {
                        continue;
                    }
                    // A redundant published statement made to disagree.
                    if let (Some(law), Source::Rows { .. }) = (restates, source) {
                        let src = source.clone();
                        let altered = solve_altering(&doc, mode, &call.case, call.held, move |rows, _| {
                            faults::disagree(&src, rows);
                        });
                        let named = altered.iter().find(|c| c.case == call.case && c.held == call.held).is_some_and(|c| c.laws.contains(law));
                        assert!(named, "{name} [{}] {support} {fact:?} disagreeing via {source:?}: {:?}", call.case, altered);
                        pairs.insert((format!("{route:?}"), *fact));
                    }
                    for fault in FAULTS {
                        if fault == Fault::Absent && *need == Need::Optional {
                            continue;
                        }
                        let (src, applied) = (source.clone(), std::rc::Rc::new(std::cell::Cell::new(false)));
                        let flag = applied.clone();
                        let altered = solve_altering(&doc, mode, &call.case, call.held, move |rows, reactions| flag.set(apply(&src, fault, rows, reactions)));
                        if !applied.get() {
                            assert!(matches!(source, Source::Reaction(_)) || fault == Fault::Twice && *need == Need::Optional, "{name} {support} {fact:?} {fault:?}: nothing to alter");
                            continue;
                        }
                        let named = altered.iter().find(|c| c.case == call.case && c.held == call.held).is_some_and(|c| c.facts.contains(fact));
                        assert!(named, "{name} [{}{}] {support} {fact:?} {fault:?} via {source:?}: {:?}", call.case, if call.held { " held" } else { "" }, altered);
                        refused.insert((format!("{route:?}"), *fact));
                        if *fact == Fact::Relative && *need == Need::Required {
                            relative.insert(format!("{route:?}"));
                        }
                        held_state |= call.held && *fact == Fact::State && matches!(source, Source::Rows { kinds, .. } if kinds.contains(&INPUT_HELD_STATE));
                    }
                }
            }
        }
        for route in ROUTES {
            // The pressure-free route publishes no load-state record, so no published
            // ground motion (the exact route's, formed before the gate).
            let on_route = |f: &Fact| !(route == Route::PressureFree && *f == Fact::PublishedGround);
            let missing: Vec<Fact> = FACTS.into_iter().filter(on_route).filter(|f| !refused.contains(&(format!("{route:?}"), *f))).collect();
            assert!(missing.is_empty(), "{route:?}: facts the gate never refused: {missing:?}");
            assert!(relative.contains(&format!("{route:?}")), "{route:?}: no moved-ground case's relative row");
            for fact in [Fact::Component, Fact::NodalDisplacement, Fact::Relative, Fact::PublishedGround, Fact::Normal].into_iter().filter(on_route) {
                assert!(pairs.contains(&(format!("{route:?}"), fact)), "{route:?}: {fact:?} never made to disagree");
            }
        }
        assert!(held_state, "no held-status solve's held state");
    }

    /// F4 of the first round-two review: the pressure-free scale is the magnitude the
    /// renderer publishes (a certified or correctly rounded norm), never formed again.
    /// Over the reviewer's sweep of orthogonal tip loads (2,000 N and 3,000.1 to
    /// 3,002.4 N), a released gap carrying exactly 1e-9 of the published largest
    /// magnitude publishes and 1.01 times it is refused, in every case: before the
    /// repair the gate formed the norm by square, sum and square root, one last bit
    /// apart, and refused the inclusive boundary.
    #[test]
    fn round_two_the_pressure_free_scale_is_the_published_magnitude() {
        let mode = PreviewSolverMode::SparseInteractive;
        for offset in 1..25 {
            let doc = document_at(Route::PressureFree, (1.56, 0.0, 0.0), vec![gap("support:gap", "UX", "positive", 0.003)], &[("y", 2000.0), ("z", 3000.0 + f64::from(offset) / 10.0)]);
            let (envelope, calls) = solve_recorded(&doc, mode, None);
            assert_eq!(envelope["status"]["mechanics"], "MECHANICS_SOLVED");
            let published = envelope["results"].as_array().unwrap().iter().filter(|r| r["unit"] == "N").map(|r| r["value"].as_f64().unwrap().abs()).fold(0.0, f64::max);
            assert_eq!(calls[0].scale[0].to_bits(), published.to_bits(), "offset {offset}: the gate's scale is the published largest force");
            // The reviewer's M9: the moment magnitudes the renderer publishes are the moment scale.
            let moment = envelope["results"].as_array().unwrap().iter().filter(|r| r["unit"] == "N*m").map(|r| r["value"].as_f64().unwrap().abs()).fold(0.0, f64::max);
            let support_moment = envelope["results"].as_array().unwrap().iter().filter(|r| r["kind"] == "support_reaction_moment_magnitude_v2").map(|r| r["value"].as_f64().unwrap()).fold(0.0, f64::max);
            assert!(support_moment > 0.0 && support_moment == moment, "offset {offset}: the root's moment magnitude {support_moment} is the largest published moment {moment}");
            assert_eq!(calls[0].scale[1].to_bits(), moment.to_bits(), "offset {offset}: the gate's moment scale is the published largest moment");
            for (factor, refused) in [(1.0, false), (1.01, true)] {
                let f = factor * 1e-9 * published;
                let altered = solve_altering(&doc, mode, "case:c", false, move |rows, reactions| {
                    for r in rows.iter_mut().filter(|r| r.entity_ref == "support:gap" && (r.kind == REACTION || (r.kind == "support_reaction_component_v2" && r.metadata.as_ref().is_some_and(|m| m.component == "Fx")))) {
                        r.value = f;
                    }
                    reactions[6] = f;
                });
                assert_eq!(!altered[0].laws.is_empty(), refused, "offset {offset}, {factor} x: {:?}", altered[0].laws);
            }
        }
    }

    /// A derived normal whose bearing source shares its DOF with another nonlinear
    /// support (a group): since PR 646 the source's own force is published on the
    /// pressure-free route too, and the normal is compared with it. The right case
    /// publishes; the same case with the source published released is refused (a
    /// sticking support's normal does not bear on a released source); a false normal is
    /// refused.
    #[test]
    fn round_two_a_bearing_source_in_a_group_is_judged_by_its_published_force() {
        let doc = document(
            Route::PressureFree,
            vec![one_way("support:rest", "UY", "positive", "active"), lift_off("support:hold-down", "UY", "negative", "inactive"), shoe("support:shoe", "UZ", 0.3, json!({"support_ref": "support:rest", "dof": "UY"}))],
            &[("y", -10000.0), ("z", 1000.0)],
        );
        for mode in MODES {
            let (envelope, calls) = solve_recorded(&doc, mode, None);
            assert_published(&envelope, "bearing source in a group");
            let source = envelope["results"].as_array().unwrap().iter().find(|r| r["kind"] == REACTION && r["entity_ref"] == "support:rest").expect("the source's force is published")["value"].as_f64().unwrap();
            assert_eq!(source, 10000.0, "the source carries the vertical load");
            assert!(calls[0].laws.is_empty());
            let altered = solve_altering(&doc, mode, "case:c", false, |rows, _| set(rows, STATE, "support:rest", 0.0));
            assert!(altered[0].laws.contains(&Law::FrictionWithoutBearingNormal), "{:?}", altered[0].laws);
            // The normal is the source's published force, 10,000 N; a false one is refused.
            let normal = envelope["results"].as_array().unwrap().iter().find(|r| r["kind"] == NORMAL_DERIVED && r["entity_ref"] == "support:shoe").unwrap()["value"].as_f64().unwrap();
            assert_eq!(normal, 10000.0);
            let altered = solve_altering(&doc, mode, "case:c", false, |rows, _| set(rows, NORMAL_DERIVED, "support:shoe", 10100.0));
            assert_eq!(altered[0].laws, [Law::NormalNotSourceForce], "a false normal beside a source in a group");
        }
    }

    /// A nonlinear support whose own record also rigidly restrains a degree of freedom a
    /// spring acts on (a one-way rest on UY whose record also restrains UZ, beside a
    /// 1,000 N/m spring on UZ): on the pressure-free route its reaction and action rows
    /// are withheld (DEL-04-04's term; `SUPPORT_ACTION_ATTRIBUTION_WITHHELD` names it),
    /// so its force is not judged as a row and its state is judged against the node
    /// total; on the exact route its rows publish. By hand statics the rest fixes the
    /// tip's UY, where the only UY load (5 kN down) acts, so it bears the whole 5 kN.
    /// Both routes publish it active with no finding; the pressure-free route's rest
    /// published released, written in, is refused by the states against the total.
    #[test]
    fn a_withheld_nonlinear_support_is_judged_by_its_state_against_the_total() {
        let rest = json!({"id": "support:rest", "node": "node:1", "family": "nonlinear", "restraints": ["UZ"], "provenance": PROV,
            "nonlinear": {"behavior": "one_way", "dof": "UY", "initial_state": "active", "active_when": "positive_reaction"}});
        let spring = json!({"id": "support:spring", "node": "node:1", "family": "spring", "restraints": ["UZ"], "stiffness": {"dof": "UZ", "value": q(1000.0, "N/m")}, "provenance": PROV});
        for route in ROUTES {
            let doc = document(route, vec![rest.clone(), spring.clone()], &[("y", -5000.0), ("z", 300.0)]);
            for mode in MODES {
                let label = format!("[{route:?} {mode:?}]");
                let (envelope, calls) = solve_recorded(&doc, mode, None);
                assert_published(&envelope, &label);
                assert!(calls[0].laws.is_empty(), "{label}: {:?}", calls[0].laws);
                let results = envelope["results"].as_array().unwrap();
                let state = results.iter().find(|r| r["kind"] == STATE && r["entity_ref"] == "support:rest").unwrap()["value"].as_f64().unwrap();
                assert_eq!(state, 1.0, "{label}");
                let force = results.iter().find(|r| r["kind"] == REACTION && r["entity_ref"] == "support:rest").map(|r| r["value"].as_f64().unwrap());
                let warned = envelope["diagnostics"].as_array().unwrap().iter().any(|d| d["code"] == "SUPPORT_ACTION_ATTRIBUTION_WITHHELD" && d["message"].as_str().unwrap().contains("support:rest"));
                if route == Route::PressureFree {
                    assert!(force.is_none() && warned, "{label}: the rest's force is withheld and named");
                    let altered = solve_altering(&doc, mode, "case:c", false, |rows, _| set(rows, STATE, "support:rest", 0.0));
                    assert_eq!(altered[0].laws, [Law::GroupInfeasible], "{label} released");
                } else {
                    let force = force.expect("the exact route publishes the rest's force");
                    assert!((force - 5000.0).abs() <= 1e-9 * 5000.0, "{label}: {force}");
                }
            }
        }
    }

    /// A derived normal whose bearing source shares its degree of freedom with a second
    /// bearing support of the same sense (two rests on UY, 10 kN down, 1 kN across on
    /// UZ to a shoe whose normal is one of the rests'), the source first or second in
    /// the model's order. Statics does not divide the 10 kN between two rests at one
    /// position; DEL-04-04 REQ-016's convention does: "of two stops of one sense at one
    /// position, the first in the model's order carries the whole", and the other
    /// carries exactly zero (REQ-014). The normal follows its source's own force (the
    /// scope's friction normal source: "N = s·R while that support is active and
    /// s·R > 0, its bearing sense s, else +0"), and a friction support is "inactive
    /// while its normal does not bear". So with the first rest as the source the shoe
    /// bears 10 kN and sticks with the 1 kN across (capacity 3 kN, by hand); with the
    /// second it has no normal and is inactive. Each publishes with no finding, both
    /// routes and modes, in a state the lane's statics find lawful (`work/bearing_source.py`;
    /// main 653ebe3931 publishes the same replies byte for byte). The second rest's label
    /// is not fixed by the scope (it carries zero either way), so either is allowed. The
    /// shares swapped, written into the second source's rows, are refused: its published
    /// normal is no longer its source's force.
    #[test]
    fn round_two_a_bearing_source_beside_a_second_rest_takes_the_convention_s_share() {
        for (source, normal, shoe_state) in [("support:rest-a", 10000.0, 2.0), ("support:rest-b", 0.0, 0.0)] {
            for route in ROUTES {
                let doc = document(
                    route,
                    vec![one_way("support:rest-a", "UY", "positive", "active"), one_way("support:rest-b", "UY", "positive", "active"), shoe("support:shoe", "UZ", 0.3, json!({"support_ref": source, "dof": "UY"}))],
                    &[("y", -10000.0), ("z", 1000.0)],
                );
                for mode in MODES {
                    let label = format!("source {source} [{route:?} {mode:?}]");
                    let (envelope, calls) = solve_recorded(&doc, mode, None);
                    assert_published(&envelope, &label);
                    assert!(calls[0].laws.is_empty(), "{label}: {:?}", calls[0].laws);
                    let results = envelope["results"].as_array().unwrap();
                    let row = |kind: &str, id: &str| results.iter().find(|r| r["kind"] == kind && r["entity_ref"] == id).map(|r| r["value"].as_f64().unwrap());
                    let tolerance = 1e-9 * 10000.0;
                    assert_eq!(row(STATE, "support:rest-a"), Some(1.0), "{label}");
                    assert!((row(REACTION, "support:rest-a").unwrap() - 10000.0).abs() <= tolerance, "{label}");
                    assert!(matches!(row(STATE, "support:rest-b"), Some(0.0) | Some(1.0)) && row(REACTION, "support:rest-b") == Some(0.0), "{label}");
                    assert_eq!(row(NORMAL_DERIVED, "support:shoe"), Some(normal), "{label}");
                    assert_eq!(row(STATE, "support:shoe"), Some(shoe_state), "{label}");
                    let shoe_force = row(REACTION, "support:shoe").unwrap();
                    let expected = if shoe_state == 2.0 { -1000.0 } else { 0.0 };
                    assert!((shoe_force - expected).abs() <= tolerance, "{label}: the shoe at {shoe_force} N");
                    if source == "support:rest-b" {
                        let altered = solve_altering(&doc, mode, "case:c", false, |rows, _| {
                            set_force(rows, "support:rest-a", "Fy", 0.0);
                            set_force(rows, "support:rest-b", "Fy", 10000.0);
                            set(rows, STATE, "support:rest-b", 1.0);
                        });
                        assert!(altered[0].laws.contains(&Law::NormalNotSourceForce), "{label} shares swapped: {:?}", altered[0].laws);
                    }
                }
            }
        }
    }

    /// J2 (third round), through the gate, by the reader's inputs: two rests on UY,
    /// 10 kN down, a shoe on UZ whose normal is the second rest's, 1 kN across. The
    /// second rest carries exactly zero (either label, as the test above holds) and the
    /// shoe is published inactive at a normal of exactly 0. A normal bears where it is
    /// above zero on the published number, whatever its source (DEL-04-04, REQ-014).
    /// Refused: the second rest labelled active at its seat (a tie: zero force) with the
    /// shoe relabelled sliding at N = 0 and F = 0 (as the reader built it), and the same
    /// with the shoe carrying 300 N (the reaction total at its DOF moved with it).
    /// Admitted: the unaltered case; the second rest labelled active with the shoe left
    /// inactive; and the tie on the bearing side: here through the test entry (the
    /// second rest carrying a hair of force, 1e-7 N, inside the case tolerance, its
    /// normal that hair, the shoe sliding at its hair of capacity, the totals moved with
    /// them), and from unaltered solves of one rest carrying that hair, the shoe sticking
    /// (nothing across) and sliding (1e-7 N across). A sticking label cannot be written
    /// onto the two-rest solve, whose shoe row the final solve left free (HolderOnFreeRow).
    #[test]
    fn round_three_a_shoe_on_a_released_bearing_source_has_no_bearing_normal() {
        const HAIR: f64 = 1e-7;
        for route in ROUTES {
            let doc = document(
                route,
                vec![one_way("support:rest-a", "UY", "positive", "active"), one_way("support:rest-b", "UY", "positive", "active"), shoe("support:shoe", "UZ", 0.3, json!({"support_ref": "support:rest-b", "dof": "UY"}))],
                &[("y", -10000.0), ("z", 1000.0)],
            );
            for mode in MODES {
                let label = format!("[{route:?} {mode:?}]");
                let (envelope, calls) = solve_recorded(&doc, mode, None);
                assert_published(&envelope, &label);
                assert!(calls[0].laws.is_empty(), "{label}: {:?}", calls[0].laws);
                let alter = |f: fn(&mut Vec<ResultItem>, &mut Vec<f64>)| solve_altering(&doc, mode, "case:c", false, f);
                let laws = alter(|rows, _| {
                    set(rows, STATE, "support:rest-b", 1.0);
                    set(rows, STATE, "support:shoe", 3.0);
                })[0].laws.clone();
                eprintln!("J2 as built {label}: {laws:?}");
                assert_eq!(laws, [Law::FrictionWithoutBearingNormal], "{label} the reader's case");
                let laws = alter(|rows, reactions| {
                    set(rows, STATE, "support:rest-b", 1.0);
                    set(rows, STATE, "support:shoe", 3.0);
                    set_force(rows, "support:shoe", "Fz", -300.0);
                    reactions[TIP_UY + 1] -= 300.0;
                })[0].laws.clone();
                eprintln!("J2 carrying a force {label}: {laws:?}");
                assert_eq!(laws.first(), Some(&Law::FrictionWithoutBearingNormal), "{label} carrying a force: {laws:?}");
                assert!(laws.contains(&Law::SlidingNotAtCapacity), "{label} carrying a force: {laws:?}");
                assert!(alter(|rows, _| set(rows, STATE, "support:rest-b", 1.0))[0].laws.is_empty(), "{label} the source relabelled at its tie, the shoe inactive");
                let laws = alter(|rows, reactions| {
                    set(rows, STATE, "support:rest-b", 1.0);
                    set_force(rows, "support:rest-b", "Fy", HAIR);
                    reactions[TIP_UY] += HAIR;
                    set(rows, NORMAL_DERIVED, "support:shoe", HAIR);
                    set(rows, STATE, "support:shoe", 3.0);
                    set_force(rows, "support:shoe", "Fz", -0.3 * HAIR);
                    reactions[TIP_UY + 1] -= 0.3 * HAIR;
                })[0].laws.clone();
                assert!(laws.is_empty(), "{label} the tie, sliding: {laws:?}");
            }
            // The tie from unaltered solves: one rest as the source carrying a hair
            // (1e-7 N down), the shoe with nothing across (sticking at its hair of
            // normal) or 1e-7 N across (beyond its 3e-8 N capacity: sliding at it).
            for (across, state) in [(None, 2.0), (Some(HAIR), 3.0)] {
                let mut loads = vec![("y", -HAIR)];
                loads.extend(across.map(|f| ("z", f)));
                let doc = document(route, vec![one_way("support:rest", "UY", "positive", "active"), shoe("support:shoe", "UZ", 0.3, json!({"support_ref": "support:rest", "dof": "UY"}))], &loads);
                for mode in MODES {
                    let label = format!("the tie, solved, across {across:?} [{route:?} {mode:?}]");
                    let (envelope, calls) = solve_recorded(&doc, mode, None);
                    assert_published(&envelope, &label);
                    assert!(calls[0].laws.is_empty(), "{label}: {:?}", calls[0].laws);
                    let results = envelope["results"].as_array().unwrap();
                    let row = |kind: &str, id: &str| results.iter().find(|r| r["kind"] == kind && r["entity_ref"] == id).unwrap()["value"].as_f64().unwrap();
                    let (force, normal, shoe_force) = (row(REACTION, "support:rest"), row(NORMAL_DERIVED, "support:shoe"), row(REACTION, "support:shoe"));
                    eprintln!("J2 {label}: rest {} at {force}, normal {normal}, shoe {} at {shoe_force}", row(STATE, "support:rest"), row(STATE, "support:shoe"));
                    assert_eq!(row(STATE, "support:rest"), 1.0, "{label}");
                    assert!(force > 0.0 && normal > 0.0 && (normal - HAIR).abs() <= 1e-9 * HAIR, "{label}: the source at {force}, the normal {normal}");
                    assert_eq!(row(STATE, "support:shoe"), state, "{label}");
                }
            }
        }
    }

    /// J3 (third round): a support whose force the pressure-free route withholds
    /// publishes its state and displacement rows and none of its reaction or action
    /// rows, on any axis (DEL-04-04, the withholding term; LIM-048;
    /// `preview_physics::support_rows_of` gives it no signed action row and the
    /// renderer removes its final reaction). The arrangement of
    /// `a_withheld_nonlinear_support_is_judged_by_its_state_against_the_total`: its
    /// published rows are admitted; a reaction row, or a component on its own DOF, on
    /// the axis its record restrains (99,999 N, the reader's case) or a zero on
    /// another axis, written in, is refused as a row out of place.
    #[test]
    fn round_three_a_withheld_support_publishes_no_reaction_or_action_row() {
        let rest = json!({"id": "support:rest", "node": "node:1", "family": "nonlinear", "restraints": ["UZ"], "provenance": PROV,
            "nonlinear": {"behavior": "one_way", "dof": "UY", "initial_state": "active", "active_when": "positive_reaction"}});
        let spring = json!({"id": "support:spring", "node": "node:1", "family": "spring", "restraints": ["UZ"], "stiffness": {"dof": "UZ", "value": q(1000.0, "N/m")}, "provenance": PROV});
        let doc = document(Route::PressureFree, vec![rest, spring], &[("y", -5000.0), ("z", 300.0)]);
        // A row of `kind` for the rest, formed from one of the anchor's (component) or
        // the rest's own state row (reaction), its value and component set.
        fn add(rows: &mut Vec<ResultItem>, kind: &str, component: Option<&str>, value: f64) {
            let mut row = match component {
                Some(c) => rows.iter().find(|r| r.kind == "support_reaction_component_v2" && r.entity_ref == "support:root" && r.metadata.as_ref().is_some_and(|m| m.component == c)).expect("the anchor's component").clone(),
                None => rows.iter().find(|r| r.kind == STATE && r.entity_ref == "support:rest").expect("the rest's state row").clone(),
            };
            row.kind = kind.to_string();
            row.entity_ref = "support:rest".to_string();
            row.id = format!("{}:injected", row.id);
            row.value = value;
            rows.push(row);
        }
        for mode in MODES {
            let (envelope, calls) = solve_recorded(&doc, mode, None);
            assert_published(&envelope, &format!("{mode:?}"));
            assert!(calls[0].laws.is_empty(), "{mode:?}: {:?}", calls[0].laws);
            let published: Vec<&str> = envelope["results"].as_array().unwrap().iter().filter(|r| r["entity_ref"] == "support:rest").map(|r| r["kind"].as_str().unwrap()).collect();
            assert!(published.contains(&STATE) && published.contains(&DISPLACEMENT), "{mode:?}: {published:?}");
            assert!(!published.iter().any(|k| *k == REACTION || k.starts_with("support_reaction_")), "{mode:?}: {published:?}");
            for (what, kind, component, value) in [
                ("a reaction row", REACTION, None, 5000.0),
                ("a component on its own DOF", "support_reaction_component_v2", Some("Fy"), 5000.0),
                ("a component on the axis its record restrains", "support_reaction_component_v2", Some("Fz"), 99_999.0),
                ("a zero component on another axis", "support_reaction_component_v2", Some("Fx"), 0.0),
            ] {
                let laws = solve_altering(&doc, mode, "case:c", false, move |rows, _| add(rows, kind, component, value))[0].laws.clone();
                eprintln!("J3 {what} [{mode:?}]: {laws:?}");
                assert_eq!(laws, [Law::RowOutOfPlace], "{what} [{mode:?}]");
            }
        }
    }

    /// J4 (third round): the gate judges a derived normal's sliding force on the
    /// solve's own capacity fraction. An exact- or pressure-free-route cantilever, a
    /// guide on UY as the normal's source, a shoe on UZ sliding on it (10 kN down,
    /// 5 kN across: N = 10 kN, capacity 3 kN). The shoe's force, its component and the
    /// reaction total at its DOF moved together off its capacity by 0.99 of the
    /// fraction of the capacity, either way, publish; by 1.01 of it they are refused
    /// (SlidingNotAtCapacity, and GroupInfeasible: the shoe alone at its DOF is a group
    /// whose set is its slider point widened by the same fraction). The edges are DEL-04-04's one hundredth, the number the
    /// gate passes in, so a gate passing any other number fails here.
    #[test]
    fn round_three_the_gate_judges_a_derived_slider_on_the_solve_s_fraction() {
        let guide = json!({"id": "support:guide", "node": "node:1", "family": "guide", "restraints": ["UY"], "provenance": PROV});
        let fraction = open_pipe_stress_nonlinear_integration::SLIDING_FORCE_CAPACITY_FRACTION;
        for route in ROUTES {
            let mut slider = shoe("support:shoe", "UZ", 0.3, json!({"support_ref": "support:guide", "dof": "UY"}));
            slider["nonlinear"]["initial_state"] = json!("sliding");
            let doc = document(route, vec![guide.clone(), slider], &[("y", -10000.0), ("z", 5000.0)]);
            for mode in MODES {
                let label = format!("[{route:?} {mode:?}]");
                let (envelope, calls) = solve_recorded(&doc, mode, None);
                assert_published(&envelope, &label);
                assert!(calls[0].laws.is_empty(), "{label}: {:?}", calls[0].laws);
                let results = envelope["results"].as_array().unwrap();
                let row = |kind: &str| results.iter().find(|r| r["kind"] == kind && r["entity_ref"] == "support:shoe").unwrap()["value"].as_f64().unwrap();
                assert_eq!(row(STATE), 3.0, "{label}");
                let capacity = 0.3 * row(NORMAL_DERIVED);
                assert!((capacity - 3000.0).abs() <= 1e-6, "{label}: capacity {capacity}");
                for (share, refused) in [(0.99, false), (-0.99, false), (1.01, true), (-1.01, true)] {
                    let delta = share * fraction * capacity;
                    let laws = solve_altering(&doc, mode, "case:c", false, move |rows, reactions| {
                        let f = rows.iter().find(|r| r.kind == REACTION && r.entity_ref == "support:shoe").unwrap().value;
                        set_force(rows, "support:shoe", "Fz", f - delta);
                        reactions[TIP_UY + 1] -= delta;
                    })[0].laws.clone();
                    if refused {
                        // Beyond the fraction the shoe's force is off its capacity, and the
                        // total at its DOF is outside its group's set, the derived slider's
                        // point widened by the same fraction (the module's group law).
                        assert_eq!(laws, [Law::SlidingNotAtCapacity, Law::GroupInfeasible], "{label} {share} of the fraction");
                    } else {
                        assert!(laws.is_empty(), "{label} {share} of the fraction: {laws:?}");
                    }
                }
            }
        }
    }

    /// Reader K's arrangement (round three, K1) as a model: a 3-node pipe along X
    /// (node:0 anchored, node:1 at 1 m, node:2 at 2 m). At node:1 a one-way rest on UY
    /// whose record also restrains UZ, beside a 1,000 N/m spring on UZ (so the
    /// pressure-free route withholds the rest's force), a slider on UY whose normal is
    /// derived from a guide at node:2 on UZ, and a shoe on UX whose normal is the
    /// rest's; 20 kN down and 1 kN along X at node:1, 10 kN down at node:2. `ground`
    /// moves the rest's ground on UY (m).
    fn k1_document(route: Route, ground: Option<f64>) -> Value {
        let mut doc = document_at(route, (1.0, 0.0, 0.0), vec![], &[("y", -20000.0), ("x", 1000.0)]);
        let model = &mut doc["model"];
        let pipe = model["pipe_segments"][0].clone();
        let mut second = pipe.clone();
        second["id"] = json!("pipe:1-2");
        second["from"] = json!("node:1");
        second["to"] = json!("node:2");
        model["pipe_segments"] = json!([pipe, second]);
        model["nodes"].as_array_mut().unwrap().push(json!({"id": "node:2", "position": {"x": 2.0, "y": 0.0, "z": 0.0}, "provenance": PROV}));
        let rest = json!({"id": "support:rest", "node": "node:1", "family": "nonlinear", "restraints": ["UZ"], "provenance": PROV,
            "nonlinear": {"behavior": "one_way", "dof": "UY", "initial_state": "active", "active_when": "positive_reaction"}});
        let spring = json!({"id": "support:spring", "node": "node:1", "family": "spring", "restraints": ["UZ"], "stiffness": {"dof": "UZ", "value": q(1000.0, "N/m")}, "provenance": PROV});
        let mut slider = shoe("support:slider", "UY", 0.3, json!({"support_ref": "support:guide", "dof": "UZ"}));
        slider["nonlinear"]["initial_state"] = json!("sliding");
        let guide = json!({"id": "support:guide", "node": "node:2", "family": "guide", "restraints": ["UZ"], "provenance": PROV});
        let supports = model["supports"].as_array_mut().unwrap();
        supports.extend([rest, spring, slider, shoe("support:shoe", "UX", 0.3, json!({"support_ref": "support:rest", "dof": "UY"})), guide]);
        let loads = model["load_cases"][0]["primitive_loads"].as_array_mut().unwrap();
        loads.push(json!({"id": "load:z2", "category": "concentrated_force", "target": {"type": "node", "node": "node:2"}, "direction": "global_z", "magnitude": q(-10000.0, "N"), "dimension": "force", "provenance": PROV}));
        if let Some(g) = ground {
            loads.push(json!({"id": "load:ground", "category": "imposed_displacement", "dimension": "displacement", "direction": "UY", "magnitude": q(g, "m"), "provenance": PROV, "target": {"type": "support", "support": "support:rest", "dof": "UY"}}));
        }
        doc
    }

    /// K1's reachability, answered by solving (Agent 0's condition): the active rest
    /// holds node:1's UY at its seat, so the slider beside it has no slip and is
    /// published sticking at 0 N (the share is then not determined, and not compared);
    /// both routes and modes publish with no finding. A moved ground on the rest, the
    /// one way to give the slider a slip beside it, is refused at input on both routes.
    /// Written into the solved pressure-free case through the test entry, K's rows
    /// (the slider sliding at -2,985 N, 0.5% inside its 3,000 N capacity, the node
    /// total moved with it) cannot be made consistent either: with the slider's own row
    /// slipped 0.1 mm, its displacement disagrees with the node's, which the rest
    /// holds (DisplacementRowsDisagree); with the node's row slipped too, the rest,
    /// published active, is off its seat (ActiveNotAtSeat). K1's share is reached only
    /// as the laws module's own case (`support_law::tests`).
    #[test]
    fn round_three_k1_s_arrangement_is_not_reached_by_a_solve() {
        for route in ROUTES {
            let doc = k1_document(route, None);
            for mode in MODES {
                let label = format!("[{route:?} {mode:?}]");
                let (envelope, calls) = solve_recorded(&doc, mode, None);
                assert_published(&envelope, &label);
                assert!(calls[0].laws.is_empty(), "{label}: {:?}", calls[0].laws);
                let results = envelope["results"].as_array().unwrap();
                let row = |kind: &str, id: &str| results.iter().find(|r| r["kind"] == kind && r["entity_ref"] == id).map(|r| r["value"].as_f64().unwrap());
                assert_eq!(row(STATE, "support:rest"), Some(1.0), "{label}");
                assert_eq!((row(STATE, "support:slider"), row(REACTION, "support:slider"), row(DISPLACEMENT, "support:slider")), (Some(2.0), Some(0.0), Some(0.0)), "{label}");
                let withheld = route == Route::PressureFree;
                assert_eq!(row(REACTION, "support:rest").is_none(), withheld, "{label}");
                if route == Route::PressureFree {
                    let laws = solve_altering(&doc, mode, "case:c", false, |rows, reactions| {
                        set(rows, STATE, "support:slider", 3.0);
                        set_force(rows, "support:slider", "Fy", -2985.0);
                        for r in rows.iter_mut().filter(|r| r.kind == DISPLACEMENT && r.entity_ref == "support:slider") {
                            r.value = 1e-4;
                        }
                        reactions[TIP_UY] -= 2985.0;
                    })[0].laws.clone();
                    eprintln!("K1 through the test entry, the slider's own row slipped {label}: {laws:?}");
                    assert_eq!(laws, [Law::DisplacementRowsDisagree], "{label}: the slider's row against the node's, which the rest holds");
                    let laws = solve_altering(&doc, mode, "case:c", false, |rows, reactions| {
                        set(rows, STATE, "support:slider", 3.0);
                        set_force(rows, "support:slider", "Fy", -2985.0);
                        set_motion(rows, "support:slider", "node:1", 1e-4);
                        for r in rows.iter_mut().filter(|r| r.kind == DISPLACEMENT && r.entity_ref == "support:rest") {
                            r.value = 1e-4;
                        }
                        reactions[TIP_UY] -= 2985.0;
                    })[0].laws.clone();
                    eprintln!("K1 through the test entry, the node slipped {label}: {laws:?}");
                    assert_eq!(laws, [Law::ActiveNotAtSeat], "{label}: the rest, published active, off its seat");
                }
            }
            for g in [1e-3, -1e-3] {
                let envelope = solve(&k1_document(route, Some(g)), PreviewSolverMode::SparseInteractive, None).0;
                let blocking: Vec<&str> = envelope["diagnostics"].as_array().unwrap().iter().filter(|d| d["severity"] == "blocking").map(|d| d["code"].as_str().unwrap()).collect();
                let refusal = "IMPOSED_DISPLACEMENT_COINCIDENT_RESTRAINT";
                assert_eq!(blocking, [refusal], "[{route:?}] ground {g}");
            }
        }
    }

    /// The second arrangement of the four solves counted (the 646 reviewer's group
    /// with a second stop, re-entered here): a sliding shoe on UY whose normal is a
    /// lift-off's on UZ, that lift-off the only holder beside a released rest, and two
    /// opposed open gaps on UY; the lift-off's own force published. Published; its
    /// normal the source's bearing force (5,000 N); a false normal refused.
    #[test]
    fn round_two_a_bearing_source_beside_a_released_rest_is_compared() {
        let friction = nonlinear("support:friction", json!({"behavior": "friction", "dof": "UY", "initial_state": "sliding", "friction_coefficient": q(0.5, "1"),
            "normal_reaction_source": {"support_ref": "support:hold-down", "dof": "UZ"}}));
        let doc = document(
            Route::PressureFree,
            vec![one_way("support:rest", "UZ", "positive", "active"), lift_off("support:hold-down", "UZ", "negative", "inactive"),
                gap("support:pos", "UY", "positive", 0.001953125), gap("support:neg", "UY", "negative", 0.001953125), friction],
            &[("y", 6000.0), ("z", 5000.0)],
        );
        for mode in MODES {
            let (envelope, calls) = solve_recorded(&doc, mode, None);
            assert_published(&envelope, "group with a second stop");
            assert!(calls[0].laws.is_empty());
            let normal = envelope["results"].as_array().unwrap().iter().find(|r| r["kind"] == NORMAL_DERIVED && r["entity_ref"] == "support:friction").unwrap()["value"].as_f64().unwrap();
            assert_eq!(normal, 5000.0);
            let altered = solve_altering(&doc, mode, "case:c", false, |rows, _| set(rows, NORMAL_DERIVED, "support:friction", 5100.0));
            assert!(altered[0].laws.contains(&Law::NormalNotSourceForce), "{:?}", altered[0].laws);
        }
    }

    /// Round two, C (ii), the tie pinned as observed through the runner on main
    /// 53040ed755 (the classifier not read): an entered normal of 0 or -1 N publishes
    /// the shoe inactive; 5e-324 and 1e-12 N publish it sliding under a tangential load
    /// and sticking under none; a guide with no load on its DOF gives a derived normal
    /// of exactly 0 and the shoe inactive, and ±1e-12 N on it gives 1e-12 N and the
    /// shoe sliding. Each publishes; the reviewer's zero normal relabelled sliding, and
    /// the same relabelling at an entered 0, are refused.
    #[test]
    fn round_two_the_friction_normal_s_tie_publishes_as_the_solve_classifies_it() {
        let shoe_entered = |n: f64| shoe("support:shoe", "UZ", 0.3, json!(n));
        let shoe_linear = || shoe("support:shoe", "UZ", 0.3, json!({"support_ref": "support:guide", "dof": "UY"}));
        let guide = json!({"id": "support:guide", "node": "node:1", "family": "guide", "restraints": ["UY"], "provenance": PROV});
        let cases: Vec<(&str, Vec<Value>, Vec<(&str, f64)>, f64)> = vec![
            ("entered 0, tangential load", vec![shoe_entered(0.0)], vec![("z", 100.0)], 0.0),
            ("entered -1, tangential load", vec![shoe_entered(-1.0)], vec![("z", 100.0)], 0.0),
            ("entered 5e-324, tangential load", vec![shoe_entered(5e-324)], vec![("z", 100.0)], 3.0),
            ("entered 5e-324, no tangential load", vec![shoe_entered(5e-324)], vec![("x", 1000.0)], 2.0),
            ("entered 1e-12, tangential load", vec![shoe_entered(1e-12)], vec![("z", 100.0)], 3.0),
            ("entered 1e-12, no tangential load", vec![shoe_entered(1e-12)], vec![("x", 1000.0)], 2.0),
            ("linear, guide unloaded", vec![guide.clone(), shoe_linear()], vec![("z", 100.0)], 0.0),
            ("linear, guide 1e-12 N", vec![guide.clone(), shoe_linear()], vec![("z", 100.0), ("y", 1e-12)], 3.0),
            ("linear, guide -1e-12 N", vec![guide.clone(), shoe_linear()], vec![("z", 100.0), ("y", -1e-12)], 3.0),
        ];
        for route in ROUTES {
            for mode in MODES {
                for (name, supports, loads, state) in &cases {
                    let doc = document(route, supports.clone(), loads);
                    let (envelope, calls) = solve_recorded(&doc, mode, None);
                    assert_published(&envelope, name);
                    assert!(calls[0].laws.is_empty(), "{name} [{route:?} {mode:?}]: {:?}", calls[0].laws);
                    let published = envelope["results"].as_array().unwrap().iter().find(|r| r["kind"] == STATE && r["entity_ref"] == "support:shoe").unwrap()["value"].as_f64().unwrap();
                    assert_eq!(published, *state, "{name} [{route:?} {mode:?}]");
                    if *state == 0.0 {
                        let altered = solve_altering(&doc, mode, "case:c", false, |rows, _| set(rows, STATE, "support:shoe", 3.0));
                        assert!(altered[0].laws.contains(&Law::FrictionWithoutBearingNormal), "{name} relabelled sliding [{route:?} {mode:?}]: {:?}", altered[0].laws);
                    }
                }
            }
        }
    }

    /// D1 (v) of round two, the stiff-neighbour family's committed grid (lone half):
    /// each nonlinear support kind alone on UX at the junction of a 10 m pipe and a
    /// neighbour (the same pipe, 10 m; N1's stub, OD 0.5 m, wall 0.05 m, 0.05 m; a
    /// near-solid stub, OD 0.5 m, wall 0.249 m, 9.49 mm, the shortest main solves in
    /// this family), in each state it can be published in, at 1e-3 and 1e3 N along the
    /// axis with a tenth of it across, both routes and modes: each publishes, in its
    /// state, with no finding; and friction's near ties at the shortest neighbour.
    /// The wide sweep (seven neighbours, five loads, main beside the head) is
    /// recorded with its commit in the pull request.
    #[test]
    fn round_two_a_lone_support_beside_a_stiff_neighbour_publishes() {
        let stubs = [(10.0, 0.12, 0.01), (0.05, 0.5, 0.05), (0.009488369010721408, 0.5, 0.249)];
        let doc = |route: Route, (length, od, wall): (f64, f64, f64), spec: Value, f: f64, along: f64| {
            let exact = route == Route::Exact;
            let section = |od: f64, wall: f64| {
                let mut s = json!({"outside_diameter": q(od, "m"), "wall_thickness": q(wall, "m")});
                if exact {
                    s["mill_tolerance"] = q(0.0, "m");
                    s["corrosion_allowance"] = q(0.0, "m");
                }
                s
            };
            let mut base = document(route, vec![], &[]);
            let model = &mut base["model"];
            let norm = (1.0f64 + 0.04).sqrt();
            model["nodes"].as_array_mut().unwrap()[1]["position"] = json!({"x": 10.0, "y": 0.0, "z": 0.0});
            model["nodes"].as_array_mut().unwrap().push(json!({"id": "node:2", "position": {"x": 10.0 + length / norm, "y": 0.2 * length / norm, "z": 0.0}, "provenance": PROV}));
            model["pipe_segments"][0]["section"] = section(0.12, 0.01);
            let stub = json!({"id": "pipe:stub", "from": "node:1", "to": "node:2", "section": section(od, wall), "material": "material:m", "y_reference": {"x": 0.0, "y": 0.0, "z": 1.0}, "provenance": PROV});
            model["pipe_segments"].as_array_mut().unwrap().push(stub);
            let mut spec = spec;
            spec["dof"] = json!("UX");
            model["supports"].as_array_mut().unwrap().push(json!({"id": "support:s", "node": "node:1", "family": "nonlinear", "restraints": [], "provenance": PROV, "nonlinear": spec}));
            let load = |i: usize, axis: &str, v: f64| json!({"id": format!("load:{i}"), "category": "concentrated_force", "target": {"type": "node", "node": "node:2"}, "direction": format!("global_{axis}"), "magnitude": q(v, "N"), "dimension": "force", "provenance": PROV});
            model["load_cases"][0]["primitive_loads"] = json!([load(0, "x", along * f), load(1, "y", 0.1 * f)]);
            base
        };
        type Config = (&'static str, fn(f64) -> Value, f64, f64);
        let configs: [Config; 8] = [
            ("gap open", |_| json!({"behavior": "gap", "initial_state": "inactive", "closes_when": "positive_displacement", "gap": q(10.0, "m")}), 1.0, 0.0),
            ("gap closed", |_| json!({"behavior": "gap", "initial_state": "inactive", "closes_when": "positive_displacement", "gap": q(0.0, "m")}), 1.0, 1.0),
            ("one-way bearing", |_| json!({"behavior": "one_way", "initial_state": "active", "active_when": "positive_reaction"}), -1.0, 1.0),
            ("one-way released", |_| json!({"behavior": "one_way", "initial_state": "active", "active_when": "positive_reaction"}), 1.0, 0.0),
            ("lift-off bearing", |_| json!({"behavior": "lift_off", "initial_state": "active", "contact_when": "negative_reaction"}), 1.0, 1.0),
            ("lift-off released", |_| json!({"behavior": "lift_off", "initial_state": "active", "contact_when": "negative_reaction"}), -1.0, 0.0),
            ("friction sticking", |f| json!({"behavior": "friction", "initial_state": "sticking", "friction_coefficient": q(0.3, "1"), "normal_reaction": q(2.0 * f / 0.3, "N")}), 1.0, 2.0),
            ("friction sliding", |f| json!({"behavior": "friction", "initial_state": "sliding", "friction_coefficient": q(0.3, "1"), "normal_reaction": q(0.5 * f / 0.3, "N")}), 1.0, 3.0),
        ];
        // The node's balance, recorded per document (Agent 0, round two): the lone
        // support's published force against the reaction total at node:1 UX, in units
        // of the balance law's own tolerance, so that a stiff neighbour moving it toward
        // its tolerance shows as a number and not first as a refusal.
        let mut balance: Vec<(String, f64)> = Vec::new();
        for route in ROUTES {
            for mode in MODES {
                for stub in stubs {
                    for f in [1e-3, 1e3] {
                        for (name, spec, along, state) in configs {
                            let doc = doc(route, stub, spec(f), f, along);
                            let (envelope, calls) = solve_recorded(&doc, mode, None);
                            let label = format!("{name}, neighbour {stub:?}, {f} N [{route:?} {mode:?}]");
                            assert_published(&envelope, &label);
                            assert!(calls[0].laws.is_empty(), "{label}: {:?}", calls[0].laws);
                            let published = envelope["results"].as_array().unwrap().iter().find(|r| r["kind"] == STATE && r["entity_ref"] == "support:s").unwrap()["value"].as_f64().unwrap();
                            assert_eq!(published, state, "{label}");
                            balance.push((label, balance_margin(&envelope, &calls[0])));
                        }
                    }
                }
                // The near ties at the shortest neighbour, 1,000 N: the entered capacity
                // at the tangential load times (1 + 1e-6), (1 + 1e-9), (1 - 1e-9) and
                // (1 - 1e-6). The state each expects is the one main 53040ed755 publishes
                // (near a tie either side may be right); each publishes with no finding.
                let f = 1e3;
                for (factor, sparse, dense) in [(1.0 + 1e-6, 2.0, 2.0), (1.0 + 1e-9, 2.0, 2.0), (1.0 - 1e-9, 2.0, 3.0), (1.0 - 1e-6, 2.0, 3.0)] {
                    let start = if factor > 1.0 { "sticking" } else { "sliding" };
                    let spec = json!({"behavior": "friction", "initial_state": start, "friction_coefficient": q(0.3, "1"), "normal_reaction": q(f * factor / 0.3, "N")});
                    let doc = doc(route, stubs[2], spec, f, 1.0);
                    let (envelope, calls) = solve_recorded(&doc, mode, None);
                    let label = format!("near tie x {factor}, shortest neighbour [{route:?} {mode:?}]");
                    assert_published(&envelope, &label);
                    assert!(calls[0].laws.is_empty(), "{label}: {:?}", calls[0].laws);
                    let published = envelope["results"].as_array().unwrap().iter().find(|r| r["kind"] == STATE && r["entity_ref"] == "support:s").unwrap()["value"].as_f64().unwrap();
                    let state = if mode == PreviewSolverMode::SparseInteractive { sparse } else { dense };
                    assert_eq!(published, state, "{label}");
                    balance.push((label, balance_margin(&envelope, &calls[0])));
                }
            }
        }
        balance.sort_by(|a, b| b.1.total_cmp(&a.1));
        for (label, margin) in &balance {
            eprintln!("node balance, in units of its tolerance: {margin:.3e}  {label}");
        }
        // Exactly zero, not merely small: a lone support's published force row and the
        // reaction total at its degree of freedom are one number (the publication basis's
        // reaction vector at that row). The grouped half, after 646, holds its largest
        // below a tenth of the tolerance instead.
        let (worst, margin) = &balance[0];
        assert!(*margin == 0.0, "the node's balance at {margin:.3e} of its tolerance (largest recorded): {worst}");
    }

    /// The stiff-neighbour family's grouped half: groups of nonlinear supports on UX at
    /// the junction of the lone half's 10 m pipe and its three neighbours, the loads at
    /// the neighbour's end (along X and across Y), at 1e-3 and 1e3 N, both routes and
    /// modes. Each publishes with no finding, in a state the laws accept. The expected
    /// states are my own statics' (the lane's `work/grouped.py`, which enumerates every
    /// lawful state of each document with a frame solve written from beam theory, no
    /// solver source read): where it finds one state, that state; where the group holds
    /// at one position and statics does not choose (a tie at a seat, shares not
    /// determined), any of its lawful states that is not sliding at zero slip (a sliding
    /// support moves; DEL-04-04's friction law). Main 653ebe3931 publishes every one of
    /// these 216 documents' solves in a lawful state by the same script.
    /// The node's balance (the members' published forces against the reaction total at
    /// node:1 UX), in units of the balance law's own tolerance, is held below a tenth of
    /// it, its largest recorded in the failure message (Agent 0, round two).
    #[test]
    fn round_two_a_group_beside_a_stiff_neighbour_publishes() {
        let stubs = [(10.0, 0.12, 0.01), (0.05, 0.5, 0.05), (0.009488369010721408, 0.5, 0.249)];
        let gap_open = || json!({"behavior": "gap", "initial_state": "inactive", "closes_when": "positive_displacement", "gap": q(10.0, "m")});
        let gap_zero = || json!({"behavior": "gap", "initial_state": "inactive", "closes_when": "positive_displacement", "gap": q(0.0, "m")});
        let rest = || json!({"behavior": "one_way", "initial_state": "active", "active_when": "positive_reaction"});
        let hold = || json!({"behavior": "lift_off", "initial_state": "inactive", "contact_when": "negative_reaction"});
        let shoe = |cap_over_f: f64, f: f64, start: &str| json!({"behavior": "friction", "initial_state": start, "friction_coefficient": q(0.3, "1"), "normal_reaction": q(cap_over_f * f / 0.3, "N")});
        let derived = |start: &str| json!({"behavior": "friction", "initial_state": start, "friction_coefficient": q(0.3, "1"), "normal_reaction_source": {"support_ref": "support:bearing", "dof": "UY"}});
        let at = |id: &str, dof: &str, spec: Value| (id.to_string(), dof.to_string(), spec);
        type Supports = Vec<(String, String, Value)>;
        // (name, supports at f, along, across, the allowed published states by id: 0
        // inactive, 1 active, 2 sticking, 3 sliding)
        let configs: Vec<(&str, Box<dyn Fn(f64) -> Supports>, f64, f64, Vec<Vec<(&str, f64)>>)> = vec![
            ("gap closed at zero beside a sticking shoe", Box::new(move |f| vec![at("support:gap", "UX", gap_zero()), at("support:shoe", "UX", shoe(2.0, f, "sticking"))]), 1.0, 0.1,
                vec![vec![("support:gap", 1.0), ("support:shoe", 2.0)], vec![("support:gap", 0.0), ("support:shoe", 2.0)]]),
            ("rest bearing beside an open gap", Box::new(move |_| vec![at("support:rest", "UX", rest()), at("support:gap", "UX", gap_open())]), -1.0, 0.1,
                vec![vec![("support:rest", 1.0), ("support:gap", 0.0)]]),
            ("rest and hold-down, the rest bearing", Box::new(move |_| vec![at("support:rest", "UX", rest()), at("support:hold", "UX", hold())]), -1.0, 0.1,
                vec![vec![("support:rest", 1.0), ("support:hold", 0.0)], vec![("support:rest", 1.0), ("support:hold", 1.0)]]),
            ("rest and hold-down, the hold-down bearing", Box::new(move |_| vec![at("support:rest", "UX", rest()), at("support:hold", "UX", hold())]), 1.0, 0.1,
                vec![vec![("support:rest", 0.0), ("support:hold", 1.0)], vec![("support:rest", 1.0), ("support:hold", 1.0)]]),
            ("shoe sticking beside an open gap", Box::new(move |f| vec![at("support:shoe", "UX", shoe(2.0, f, "sticking")), at("support:gap", "UX", gap_open())]), 1.0, 0.1,
                vec![vec![("support:shoe", 2.0), ("support:gap", 0.0)]]),
            ("shoe sliding beside an open gap", Box::new(move |f| vec![at("support:shoe", "UX", shoe(0.5, f, "sliding")), at("support:gap", "UX", gap_open())]), 1.0, 0.1,
                vec![vec![("support:shoe", 3.0), ("support:gap", 0.0)]]),
            ("two shoes sticking together", Box::new(move |f| vec![at("support:shoe", "UX", shoe(2.0, f, "sticking")), at("support:shoe-2", "UX", shoe(1.0, f, "sticking"))]), 1.0, 0.1,
                vec![vec![("support:shoe", 2.0), ("support:shoe-2", 2.0)]]),
            ("derived shoe sliding beside an open gap", Box::new(move |_| vec![at("support:bearing", "UY", rest()), at("support:shoe", "UX", derived("sliding")), at("support:gap", "UX", gap_open())]), 1.0, -1.0,
                vec![vec![("support:bearing", 1.0), ("support:shoe", 3.0), ("support:gap", 0.0)]]),
            ("derived shoe sticking beside an open gap", Box::new(move |_| vec![at("support:bearing", "UY", rest()), at("support:shoe", "UX", derived("sticking")), at("support:gap", "UX", gap_open())]), 0.1, -1.0,
                vec![vec![("support:bearing", 1.0), ("support:shoe", 2.0), ("support:gap", 0.0)]]),
        ];
        let doc = |route: Route, (length, od, wall): (f64, f64, f64), supports: Supports, f: f64, along: f64, across: f64| {
            let exact = route == Route::Exact;
            let section = |od: f64, wall: f64| {
                let mut s = json!({"outside_diameter": q(od, "m"), "wall_thickness": q(wall, "m")});
                if exact {
                    s["mill_tolerance"] = q(0.0, "m");
                    s["corrosion_allowance"] = q(0.0, "m");
                }
                s
            };
            let mut base = document(route, vec![], &[]);
            let model = &mut base["model"];
            let norm = (1.0f64 + 0.04).sqrt();
            model["nodes"].as_array_mut().unwrap()[1]["position"] = json!({"x": 10.0, "y": 0.0, "z": 0.0});
            model["nodes"].as_array_mut().unwrap().push(json!({"id": "node:2", "position": {"x": 10.0 + length / norm, "y": 0.2 * length / norm, "z": 0.0}, "provenance": PROV}));
            model["pipe_segments"][0]["section"] = section(0.12, 0.01);
            let stub = json!({"id": "pipe:stub", "from": "node:1", "to": "node:2", "section": section(od, wall), "material": "material:m", "y_reference": {"x": 0.0, "y": 0.0, "z": 1.0}, "provenance": PROV});
            model["pipe_segments"].as_array_mut().unwrap().push(stub);
            for (id, dof, mut spec) in supports {
                spec["dof"] = json!(dof);
                model["supports"].as_array_mut().unwrap().push(json!({"id": id, "node": "node:1", "family": "nonlinear", "restraints": [], "provenance": PROV, "nonlinear": spec}));
            }
            let load = |i: usize, axis: &str, v: f64| json!({"id": format!("load:{i}"), "category": "concentrated_force", "target": {"type": "node", "node": "node:2"}, "direction": format!("global_{axis}"), "magnitude": q(v, "N"), "dimension": "force", "provenance": PROV});
            model["load_cases"][0]["primitive_loads"] = json!([load(0, "x", along * f), load(1, "y", across * f)]);
            base
        };
        let mut balance: Vec<(String, f64)> = Vec::new();
        for route in ROUTES {
            for mode in MODES {
                for stub in stubs {
                    for f in [1e-3, 1e3] {
                        for (name, supports, along, across, allowed) in &configs {
                            let doc = doc(route, stub, supports(f), f, *along, *across);
                            let (envelope, calls) = solve_recorded(&doc, mode, None);
                            let label = format!("{name}, neighbour {stub:?}, {f} N [{route:?} {mode:?}]");
                            assert_published(&envelope, &label);
                            assert!(calls[0].laws.is_empty(), "{label}: {:?}", calls[0].laws);
                            let state = |id: &str| envelope["results"].as_array().unwrap().iter().find(|r| r["kind"] == STATE && r["entity_ref"] == id).unwrap()["value"].as_f64().unwrap();
                            let published: Vec<(&str, f64)> = allowed[0].iter().map(|(id, _)| (*id, state(id))).collect();
                            assert!(allowed.iter().any(|a| a.iter().all(|(id, code)| state(id) == *code)), "{label}: published {published:?}, allowed {allowed:?}");
                            let members: Vec<&str> = allowed[0].iter().map(|(id, _)| *id).filter(|id| *id != "support:bearing").collect();
                            balance.push((label, group_balance_margin(&envelope, &calls[0], &members)));
                        }
                    }
                }
            }
        }
        balance.sort_by(|a, b| b.1.total_cmp(&a.1));
        for (label, margin) in &balance {
            eprintln!("group balance, in units of its tolerance: {margin:.3e}  {label}");
        }
        let (worst, margin) = &balance[0];
        // A tenth is a margin over the largest measured (1.439e-3 of the tolerance over these
        // 216 solves), kept so that drift shows here first; it is not a requirement (AC-015
        // asks the balance within the check's tolerance, which the gate itself enforces).
        assert!(*margin < 0.1, "the group's balance at {margin:.3e} of its tolerance (largest recorded): {worst}");
    }

    /// A group's published forces at node:1 UX summed, against the reaction total the
    /// gate judged there, in units of the balance law's tolerance (the case's force
    /// tolerance, or, where no member holds, the members' largest free-row bound), as
    /// the module forms it.
    fn group_balance_margin(envelope: &Value, call: &GateCall, members: &[&str]) -> f64 {
        use open_pipe_stress_result_export::support_law as law;
        let total = call.totals.iter().find(|t| t.0 == "node:1" && t.1 == "UX").and_then(|t| t.2).expect("the node's total");
        let results = envelope["results"].as_array().unwrap();
        let sum: f64 = members.iter().map(|id| results.iter().find(|r| r["kind"] == "nonlinear_support_final_reaction" && r["entity_ref"] == *id).unwrap()["value"].as_f64().unwrap()).sum();
        let judged: Vec<_> = call.supports.iter().filter(|s| members.contains(&s.0.as_str())).collect();
        let holder = judged.iter().any(|s| matches!(s.3, "active" | "sticking"));
        let bound = judged.iter().filter_map(|s| s.5).reduce(f64::max);
        let scale = law::Scale { force: call.scale[0], moment: call.scale[1], translation: call.scale[2], rotation: call.scale[3] };
        let tol = law::tolerance(&scale, law::Fact::Total, law::Dof::Ux, law::free_row_total(law::Fact::Total, law::State::Inactive, bound.is_some(), holder), bound);
        (sum - total).abs() / tol
    }

    /// The lone support's published force at node:1 UX against the reaction total the
    /// gate judged there, in units of the balance law's tolerance (the column's: the
    /// case's force tolerance, or the free row's bound where no member holds the row).
    fn balance_margin(envelope: &Value, call: &GateCall) -> f64 {
        use open_pipe_stress_result_export::support_law as law;
        let total = call.totals.iter().find(|t| t.0 == "node:1" && t.1 == "UX").and_then(|t| t.2).expect("the node's total");
        let force = envelope["results"].as_array().unwrap().iter().find(|r| r["kind"] == "nonlinear_support_final_reaction" && r["entity_ref"] == "support:s").unwrap()["value"].as_f64().unwrap();
        let support = call.supports.iter().find(|s| s.0 == "support:s").expect("the judged support");
        let holder = matches!(support.3, "active" | "sticking");
        let scale = law::Scale { force: call.scale[0], moment: call.scale[1], translation: call.scale[2], rotation: call.scale[3] };
        let tol = law::tolerance(&scale, law::Fact::Total, law::Dof::Ux, law::free_row_total(law::Fact::Total, law::State::Active, support.5.is_some(), holder), support.5);
        (force - total).abs() / tol
    }

    /// Agent 0's rule on c7 (validation/references/w16_nonlinear_motion, re-versioned
    /// to 0.9.0): the pressure-free route withholds the guide support:N's force (a
    /// spring shares its UY), so the friction support's derived normal is compared with
    /// the reaction total at node:T UY, the guide being the only rigid holder there.
    /// Its hand working (N/4 = 35,330.281 N): the whole model's Y balance, anchor +
    /// guide + spring + P_y = 0, the spring support:KY standing on a base moved by
    /// g = 0.0009765625 m and so carrying k (g - u_y), with u_y = 0 at the guided node:
    /// guide = -(P_y + anchor F_y) - k g = 141,321.122 - 105,990.842 = 35,330.281 N.
    /// What is compared is the reaction vector at node:T UY, the rigidly held row's own
    /// total, which the guide alone carries (the spring acts through the stiffness and
    /// its base's load). The total compared is the guide's row's, not the total of
    /// every support at that node and direction (guide and spring together at node:T
    /// in Y, 141,321.122 N).
    /// It publishes, in both modes, the normal at the hand value and equal to the
    /// total bit for bit; a normal altered by 1 N is refused by the comparison.
    #[test]
    fn round_two_c7_s_withheld_guide_is_compared_with_its_total() {
        let mut doc: Value = serde_json::from_str(include_str!("../../../reference/validation/references/w16_nonlinear_motion/requests/c7.json")).unwrap();
        doc["model"]["schema_version"] = json!("0.9.0");
        let model = doc["model"].clone();
        let spring = model["supports"].as_array().unwrap().iter().find(|s| s["id"] == "support:KY").unwrap()["stiffness"]["value"]["value"].as_f64().unwrap();
        for mode in MODES {
            let (envelope, calls) = solve_recorded(&doc, mode, None);
            assert_published(&envelope, &format!("c7 {mode:?}"));
            let results = envelope["results"].as_array().unwrap();
            for (case, call) in model["load_cases"].as_array().unwrap().iter().zip(&calls) {
                let id = case["id"].as_str().unwrap();
                assert_eq!(call.case, id);
                assert!(call.laws.is_empty(), "{id}: {:?}", call.laws);
                let row = |kind: &str, entity: &str, component: Option<&str>| {
                    results
                        .iter()
                        .find(|r| r["kind"] == kind && r["entity_ref"] == entity && r["basis_ref"]["ref_id"] == id && component.is_none_or(|c| r["metadata"]["component"] == c))
                        .map(|r| r["value"].as_f64().unwrap())
                };
                let loads = case["primitive_loads"].as_array().unwrap();
                let py: f64 = loads.iter().filter(|l| l["direction"] == "global_y").map(|l| l["magnitude"]["value"].as_f64().unwrap()).sum();
                let ground = model_spring_ground(&model, id);
                let hand = -(py + row("support_reaction_component_v2", "support:ANCHOR", Some("Fy")).unwrap()) - spring * ground;
                let normal = row(NORMAL_DERIVED, "support:NL-F", None).unwrap();
                let total = call.totals.iter().find(|(n, d, _)| n == "node:T" && *d == "UY").and_then(|t| t.2).expect("the guide's total is formed");
                assert_eq!(normal.to_bits(), total.to_bits(), "{id} {mode:?}: normal {normal} total {total}");
                assert!((normal - hand).abs() <= 1e-9 * py.abs(), "{id} {mode:?}: normal {normal} hand {hand}");
                assert!(row("support_reaction_component_v2", "support:N", Some("Fy")).is_none(), "{id}: the route withholds the guide's force");
            }
            fn bump(_: &str, _: bool, rows: &mut Vec<ResultItem>, _: &mut Vec<f64>) {
                for r in rows.iter_mut().filter(|r| r.kind == NORMAL_DERIVED) {
                    r.value += 1.0;
                }
            }
            for request in [&doc, &explicit_motion_contract(doc.clone())] {
                let (intact, _) = solve_recorded(request, mode, None);
                assert_published(&intact, "c7 intact");
                let (blocked, altered) = solve_recorded(request, mode, Some(bump as Alter));
                assert_eq!(blocked["status"]["mechanics"], "MODEL_INCOMPLETE");
                assert!(blocked["results"].as_array().unwrap().is_empty());
                assert!(law_diagnostics(&blocked).iter().any(|d| d["severity"] == "blocking"));
                assert!(!altered.is_empty() && altered.iter().all(|c| c.laws.contains(&Law::NormalNotSourceForce)), "{altered:?}");
            }
        }
    }

    /// The ground motion a case imposes on c7's spring support:KY (m).
    fn model_spring_ground(model: &Value, case: &str) -> f64 {
        let c = model["load_cases"].as_array().unwrap().iter().find(|c| c["id"] == case).unwrap();
        c["primitive_loads"]
            .as_array()
            .unwrap()
            .iter()
            .filter(|l| l["category"] == "imposed_displacement" && l["target"]["support"] == "support:KY")
            .map(|l| l["magnitude"]["value"].as_f64().unwrap())
            .sum()
    }

    /// Round two, the second probe of the normal's test (main 68ff7e780c): what the law
    /// reads. (a) An entered normal is read as the solve holds it, after the unit's
    /// normalisation, never as the raw model value: 0.001 kN is published as 1.0 N
    /// (other bits than the model's 0.001) and passes; the published row altered back to
    /// 0.001 is refused (NormalNotEntered). (b) A bearing source released: the derived
    /// row is +0, whatever rounding the rest's own reaction carries, and the shoe is
    /// inactive and publishes; relabelled sliding it is refused (its source is not
    /// published active). Both routes and modes.
    #[test]
    fn round_two_the_law_reads_the_published_normal_row_and_the_normalised_entered_value() {
        let kn = nonlinear("support:shoe", json!({"behavior": "friction", "dof": "UY", "initial_state": "sticking", "friction_coefficient": q(0.3, "1"), "normal_reaction": q(0.001, "kN")}));
        let rest = one_way("support:rest", "UZ", "positive", "active");
        let derived = shoe("support:shoe", "UY", 0.3, json!({"support_ref": "support:rest", "dof": "UZ"}));
        let mut rounding = 0;
        for route in ROUTES {
            for mode in MODES {
                let doc = document(route, vec![kn.clone()], &[("y", 100.0)]);
                let (envelope, calls) = solve_recorded(&doc, mode, None);
                let label = format!("0.001 kN [{route:?} {mode:?}]");
                assert_published(&envelope, &label);
                assert!(calls[0].laws.is_empty(), "{label}: {:?}", calls[0].laws);
                let rows = envelope["results"].as_array().unwrap();
                let value = |kind: &str| rows.iter().find(|r| r["kind"] == kind && r["entity_ref"] == "support:shoe").unwrap()["value"].as_f64().unwrap();
                assert_eq!(value(NORMAL_INPUT).to_bits(), 1.0f64.to_bits(), "{label}");
                assert_eq!(value(STATE), 3.0, "{label}");
                let altered = solve_altering(&doc, mode, "case:c", false, |rows, _| set(rows, NORMAL_INPUT, "support:shoe", 0.001));
                assert!(altered[0].laws.contains(&Law::NormalNotEntered), "{label} with the raw model value: {:?}", altered[0].laws);
                // The released rest on the second probe's 6 m cantilever.
                let doc = document_at(route, (6.0, 0.0, 0.0), vec![rest.clone(), derived.clone()], &[("y", 500.0), ("z", 1000.0)]);
                let (envelope, calls) = solve_recorded(&doc, mode, None);
                let label = format!("released rest [{route:?} {mode:?}]");
                assert_published(&envelope, &label);
                assert!(calls[0].laws.is_empty(), "{label}: {:?}", calls[0].laws);
                let rows = envelope["results"].as_array().unwrap();
                let of = |kind: &str, id: &str| rows.iter().find(|r| r["kind"] == kind && r["entity_ref"] == id).map(|r| r["value"].as_f64().unwrap());
                assert_eq!(of(STATE, "support:rest"), Some(0.0), "{label}");
                assert_eq!(of(STATE, "support:shoe"), Some(0.0), "{label}");
                assert_eq!(of(NORMAL_DERIVED, "support:shoe").map(f64::to_bits), Some(0.0f64.to_bits()), "{label}: the derived row is +0");
                if of(REACTION, "support:rest").is_some_and(|f| f != 0.0) {
                    rounding += 1;
                }
                let altered = solve_altering(&doc, mode, "case:c", false, |rows, _| set(rows, STATE, "support:shoe", 3.0));
                assert!(altered[0].laws.contains(&Law::FrictionWithoutBearingNormal), "{label} relabelled sliding: {:?}", altered[0].laws);
            }
        }
        // The case the pin is for: the rest's own reaction carries rounding (main
        // 68ff7e780c: 3 of the 4 solves) while the derived row is +0.
        assert!(rounding > 0, "the released rest's reaction is exactly zero in every solve: the pin no longer exercises the rounding");
    }

    /// Part 3: a row the support's kind does not publish, through the gate, on
    /// both routes: a force on an axis it does not have, a normal row of a kind
    /// with no normal, a relative row with no moved ground, a state row on another
    /// DOF, and a nonlinear row naming no nonlinear support.
    #[test]
    fn round_two_a_row_where_it_does_not_belong_is_refused() {
        let mode = PreviewSolverMode::DenseScrutiny;
        for route in ROUTES {
            let doc = document(route, vec![one_way("support:rest", "UY", "positive", "active")], &[("y", -5000.0)]);
            let (envelope, calls) = solve_recorded(&doc, mode, None);
            assert_eq!(envelope["status"]["mechanics"], "MECHANICS_SOLVED");
            assert!(calls[0].laws.is_empty());
            type Edit = fn(&mut Vec<ResultItem>);
            let edits: [(&str, Edit); 6] = [
                ("a component naming a support the model does not have", |rows| {
                    let mut row = rows.iter().find(|r| r.kind == "support_reaction_component_v2" && r.entity_ref == "support:rest").unwrap().clone();
                    row.entity_ref = "support:ghost".to_string();
                    rows.push(row);
                }),
                ("a force on an axis it does not have", |rows| set_component(rows, "support:rest", "Fx", 1.0)),
                ("a normal row of a one-way support", |rows| {
                    let mut row = rows.iter().find(|r| r.kind == STATE && r.entity_ref == "support:rest").unwrap().clone();
                    row.kind = NORMAL_INPUT.to_string();
                    rows.push(row);
                }),
                ("a relative row with no moved ground", |rows| {
                    let mut row = rows.iter().find(|r| r.kind == DISPLACEMENT && r.entity_ref == "support:rest").unwrap().clone();
                    row.kind = "nonlinear_support_final_relative_displacement".to_string();
                    rows.push(row);
                }),
                ("a state row on another DOF", |rows| {
                    let row = rows.iter_mut().find(|r| r.kind == STATE && r.entity_ref == "support:rest").unwrap();
                    row.metadata.as_mut().unwrap().location = "UX".to_string();
                }),
                ("a row naming no nonlinear support", |rows| {
                    let mut row = rows.iter().find(|r| r.kind == STATE && r.entity_ref == "support:rest").unwrap().clone();
                    row.entity_ref = "support:root".to_string();
                    rows.push(row);
                }),
            ];
            for (what, edit) in edits {
                let altered = solve_altering(&doc, mode, "case:c", false, move |rows, _| edit(rows));
                assert_eq!(altered[0].laws, [Law::RowOutOfPlace], "{route:?}: {what}");
            }
        }
    }
}


use open_pipe_stress_frame_kernel::open_pipe_stress_nonlinear_integration;

thread_local! {
    static RESIDUAL_FAULT: std::cell::Cell<Option<(usize, f64)>> = const { std::cell::Cell::new(None) };
}

pub(super) fn perturb_residual(dof: usize, read: open_pipe_stress_result_export::support_law::Read)
    -> open_pipe_stress_result_export::support_law::Read
{
    match RESIDUAL_FAULT.with(|fault| fault.get()) {
        Some((d, value)) if d == dof => open_pipe_stress_result_export::support_law::Read::One(value),
        _ => read,
    }
}

fn refined_open_gap(length: f64, wall: f64) -> Value {
    let mut doc = document_at(Route::Exact, (10., 0., 0.), vec![gap("support:gap", "UX", "positive", 10.)],
        &[("x", 1000.), ("y", 100.)]);
    let model = &mut doc["model"];
    let norm = 1.04_f64.sqrt();
    model["nodes"].as_array_mut().unwrap().push(json!({
        "id":"tip","position":{"x":10.+length/norm,"y":0.2*length/norm,"z":0.},"provenance":PROV
    }));
    let mut arm = model["pipe_segments"][0].clone();
    arm["id"] = json!("arm");
    arm["from"] = json!("node:1");
    arm["to"] = json!("tip");
    arm["section"]["outside_diameter"] = q(0.5, "m");
    arm["section"]["wall_thickness"] = q(wall, "m");
    arm["y_reference"] = json!({"x":0.,"y":0.,"z":1.});
    model["pipe_segments"].as_array_mut().unwrap().push(arm);
    for load in model["load_cases"][0]["primitive_loads"].as_array_mut().unwrap() {
        load["target"]["node"] = json!("tip");
    }
    doc
}

#[test]
fn refined_open_gap_separates_action_total_and_equilibrium_residual() {
    use crate::corrected_displacement_tests::NONLINEAR_REACTION_PROBE;
    let doc = refined_open_gap(0.05, 0.05);
    for mode in MODES {
        let label = format!("refined free gap {mode:?}");
        NONLINEAR_REACTION_PROBE.with(|p| *p.borrow_mut() = Some(Vec::new()));
        let (out, calls) = solve_recorded(&doc, mode, None);
        let vectors = NONLINEAR_REACTION_PROBE.with(|p| p.borrow_mut().take().unwrap());
        assert_published(&out, &label);
        assert_eq!(calls.len(), 1);
        assert_eq!(vectors.len(), 1);
        let bound = reported_row_bound(6);
        assert_eq!(calls[0].bounds[0].1, Some(bound));
        assert_eq!(calls[0].totals, [("node:1".to_string(), "UX", Some(0.0))]);
        assert_eq!(vectors[0].published[6], 0.0);
        let raw = vectors[0].loop_reactions[6];
        assert_eq!(calls[0].equilibrium_totals, [("node:1".to_string(), "UX", Some(raw))]);
        assert!(raw != 0.0 && raw.abs() < bound, "{label}: residual {raw} bound {bound}");
        let force = out["results"].as_array().unwrap().iter().find(|row| row["kind"] == REACTION).unwrap();
        assert_eq!(force["value"], 0.0);

        HANDED.with(|h| h.set(100. * bound));
        let (wrong_total, calls) = solve_recorded(&doc, mode, Some(|_, _, _, totals| {
            totals[6] = HANDED.with(|h| h.get());
        }));
        assert!(calls[0].laws.contains(&Law::NodeOutOfBalance));
        assert_refused(&wrong_total, "support:gap", Law::NodeOutOfBalance.sentence(), &label);

        let (wrong_force, calls) = solve_recorded(&doc, mode, Some(|_, _, rows, _| {
            set_force(rows, "support:gap", "Fx", HANDED.with(|h| h.get()));
        }));
        assert_eq!(calls[0].totals[0].2, Some(0.0));
        assert!(calls[0].laws.contains(&Law::NodeOutOfBalance));
        assert_refused(&wrong_force, "support:gap", Law::ReleasedCarriesForce.sentence(), &label);

        RESIDUAL_FAULT.with(|fault| fault.set(Some((6, 100. * bound))));
        let (wrong_residual, calls) = solve_recorded(&doc, mode, None);
        RESIDUAL_FAULT.with(|fault| fault.set(None));
        assert_eq!(calls[0].totals[0].2, Some(0.0));
        assert!(calls[0].laws.contains(&Law::NodeOutOfBalance));
        assert_refused(&wrong_residual, "support:gap", Law::NodeOutOfBalance.sentence(), &label);
    }
}

#[test]
fn a_refined_open_gap_keeps_the_actual_free_row_bound() {
    let doc = refined_open_gap(0.009488369010721408, 0.249);
    for mode in MODES {
        let (out, calls) = solve_recorded(&doc, mode, None);
        assert_published(&out, "unmodified open gap");
        let bound = reported_row_bound(6);
        assert_eq!(calls[0].bounds[0].1, Some(bound));
        assert_eq!(calls[0].totals[0].2, Some(0.0));
        assert!(bound > 11.0, "{mode:?}: {bound}");
        for value in [11.0, 0.99 * bound, 1.01 * bound] {
            HANDED.with(|h| h.set(value));
            let change_total: Alter = |_, _, _, total| total[6] = HANDED.with(|h| h.get());
            let change_force: Alter = |_, _, rows, _| set_force(rows, "support:gap", "Fx", HANDED.with(|h| h.get()));
            let change_both: Alter = |_, _, rows, total| {
                total[6] = HANDED.with(|h| h.get());
                set_force(rows, "support:gap", "Fx", total[6]);
            };
            for change in [Some(change_total), Some(change_force), Some(change_both), None] {
                if change.is_none() {
                    RESIDUAL_FAULT.with(|fault| fault.set(Some((6, value))));
                }
                let (out, calls) = solve_recorded(&doc, mode, change);
                RESIDUAL_FAULT.with(|fault| fault.set(None));
                assert_eq!(calls[0].bounds[0].1, Some(bound));
                if change.is_none() {
                    assert_eq!(calls[0].equilibrium_totals[0].2, Some(value));
                }
                if value < bound {
                    assert_published(&out, "inside the row bound");
                } else {
                    assert_eq!(out["status"]["mechanics"], "MODEL_INCOMPLETE");
                    assert!(out["results"].as_array().unwrap().is_empty());
                    assert!(!calls[0].laws.is_empty());
                }
            }
        }
    }
}
