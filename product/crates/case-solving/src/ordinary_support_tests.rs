//! The ordinary route against `product/reference/supports`: every case of `motion.json`, in both
//! solver modes. The bound test of `skew.json` is in `skew_tests.rs`.
use super::*;
use crate::w16_nonlinear_motion_tests::{
    a3_kills, bound_pair, displacements_match, leaves_match, run_case, single_case, spring_actions_match, spring_ids, Request, R_A, R_B, R_C, R_D,
};
use serde_json::{json, Value};
use std::io::Write;

const MODES: [PreviewSolverMode; 2] = [PreviewSolverMode::SparseInteractive, PreviewSolverMode::DenseScrutiny];
const TOLERANCE: f64 = 1e-9;

// Why: A support exactly on its boundary may stop the solve (issue 962). No other case may end without a result.
const TIES: [(&str, &str); 15] = [
    ("a1", "load:BOUNDARY"), ("a1", "load:ROT-BOUNDARY"), ("a2", "load:BOUNDARY"), ("a2_translated", "load:BOUNDARY"),
    ("b1", "load:BOUNDARY"), ("b1_translated", "load:BOUNDARY"),
    ("b2", "load:EQUAL"), ("b2_positive", "load:EQUAL"), ("b2_translated", "load:EQUAL"),
    ("b3", "load:BOUNDARY"), ("b3_explicit", "load:BOUNDARY"), ("b3_px", "load:BOUNDARY"), ("b3_translated", "load:BOUNDARY"),
    ("d1", "load:BOUNDARY"), ("d1_translated", "load:BOUNDARY"),
];

fn motion() -> Value {
    serde_json::from_str(include_str!("../../../reference/supports/motion.json")).unwrap()
}

// Why: A unit-test build replays an undeclared model. tests/common/declared_no_pressure.rs shows the other form is equal.
pub(crate) fn declare_no_pressure(wire: &mut Value) {
    let model = &mut wire["model"];
    model["schema_version"] = json!(crate::MODEL_SCHEMA_VERSION);
    model["pressure_contract"] = json!({"version": "3.0.0", "mode": "exact_pressure_v3", "shear_model": "euler_bernoulli"});
    for material in model["materials"].as_array_mut().unwrap() {
        let modulus = |key: &str| material[key]["value"].as_f64().unwrap();
        let ratio = modulus("elastic_modulus") / (2.0 * modulus("shear_modulus")) - 1.0;
        material["poisson_ratio"] = json!({"value": ratio, "unit": "1"});
        material["constitutive_basis"] = json!("homogeneous_isotropic_E_nu_v1");
    }
    for pipe in model["pipe_segments"].as_array_mut().unwrap() {
        pipe["section"]["corrosion_allowance"] = json!({"value": 0.0, "unit": "m"});
    }
    for case in model["load_cases"].as_array_mut().unwrap() {
        case["pressure_regions"] = json!([]);
    }
}

fn ordinary(row: &Value) -> Value {
    let mut wire = row["document"].clone();
    declare_no_pressure(&mut wire);
    let model: PreviewModel = serde_json::from_value(wire["model"].clone()).unwrap();
    assert!(pressure_runtime::is_exact(&model));
    wire
}

fn requests() -> impl Iterator<Item = &'static Request> {
    R_A.iter().chain(&R_B).chain(&R_C).chain(&R_D)
}

fn reactions_match(output: &MechanicsEnvelope, wire: &Value, exact: &Value, at: &str) {
    for (node, components) in exact.as_object().unwrap() {
        let supports: Vec<_> = wire["model"]["supports"].as_array().unwrap().iter().filter(|s| s["node"] == *node).map(|s| s["id"].as_str().unwrap()).collect();
        for (index, name) in ["Fx", "Fy", "Fz", "Mx", "My", "Mz"].iter().enumerate() {
            let family = &components.as_array().unwrap()[index / 3 * 3..index / 3 * 3 + 3];
            let middle = |pair: &Value| { let (lo, hi) = bound_pair(pair); 0.5 * lo + 0.5 * hi };
            let scale = exact.as_object().unwrap().values().flat_map(|c| c.as_array().unwrap()[index / 3 * 3..index / 3 * 3 + 3].iter())
                .map(|pair| middle(pair).abs()).fold(0.0, f64::max);
            let rows: Vec<_> = output.results.iter().filter(|r| r.kind == "support_reaction_component_v2" && supports.contains(&r.entity_ref.as_str())
                && r.metadata.as_ref().is_some_and(|m| m.component == *name)).collect();
            assert_eq!(rows.len(), supports.len(), "{at}: {node} {name}");
            let observed: f64 = rows.iter().map(|r| r.value).sum();
            let expected = middle(&family[index % 3]);
            assert!((observed - expected).abs() <= TOLERANCE * scale, "{at}: {node} {name} {observed:e} exact {expected:e}");
        }
    }
}

fn tie_solves(wire: &Value, exact: &Value, case: &str, mode: PreviewSolverMode, at: &str) -> bool {
    let wire = single_case(wire, case);
    let output = run_linear_static_preview_value_with_mode(wire.clone(), mode).unwrap();
    if output.status.mechanics != "MECHANICS_SOLVED" {
        assert_eq!(output.status.mechanics, "MODEL_INCOMPLETE", "{at}");
        let blocking: Vec<_> = output.diagnostics.iter().filter(|d| d.severity == "blocking").map(|d| d.code.as_str()).collect();
        assert_eq!(blocking, ["NONLINEAR_SUPPORT_NONCONVERGENCE", "SOLVER_SYSTEM_BLOCKED"], "{at}");
        assert!(output.results.is_empty(), "{at}: a refusal publishes nothing");
        return false;
    }
    displacements_match(&output, &exact["tie"]["displacements"], at);
    reactions_match(&output, &wire, &exact["tie"]["reactions"], at);
    let code = |state: &Value| ["inactive", "active", "sticking", "sliding"].iter().position(|name| state == name).unwrap() as f64;
    let admitted = exact["weak_states"].as_array().unwrap().iter().any(|states| {
        states.as_object().unwrap().iter().all(|(support, state)| output.results.iter()
            .any(|r| r.kind == "nonlinear_support_active_set_state_code" && &r.entity_ref == support && r.value == code(state)))
    });
    assert!(admitted, "{at}: the published states are not admitted");
    let gap = wire["model"]["supports"].as_array().unwrap().iter().any(|s| !s["nonlinear"]["gap"].is_null());
    let standing = &output.diagnostics.iter().find(|d| d.id == integrity_diagnostic_id(case)).unwrap().code;
    let expected = if gap { "NUMERICAL_INTEGRITY_RECOVERY_BASIS_UNQUALIFIED" } else { "NUMERICAL_INTEGRITY_SENSITIVE" };
    assert_eq!(standing, expected, "{at}");
    true
}

#[test]
fn every_motion_case_matches_its_exact_reference() {
    let doc = motion();
    let mut ties = Vec::new();
    let mut stopped = Vec::new();
    assert_eq!(requests().count(), doc["requests"].as_object().unwrap().len());
    for request in requests() {
        let row = &doc["requests"][request.name];
        let wire = ordinary(row);
        leaves_match(&wire, &doc);
        assert_eq!(row["cases"].as_object().unwrap().len(), request.expected.len(), "{}", request.name);
        let springs = spring_ids(&wire);
        for &(case, expect) in request.expected {
            let exact = &row["cases"][case];
            let named = TIES.contains(&(request.name, case));
            assert_eq!(named, exact["strict_states"].as_array().unwrap().is_empty(), "{} {case}", request.name);
            assert_eq!(named, exact["weak_states"].as_array().unwrap().len() == 2, "{} {case}", request.name);
            if named {
                ties.push((request.name, case));
            }
            for mode in MODES {
                let at = format!("{} {case} {mode:?}", request.name);
                if named {
                    if !tie_solves(&wire, exact, case, mode, &at) {
                        stopped.push(at);
                    }
                    continue;
                }
                let (output, records) = run_case(request, &wire, row, case, expect, mode);
                let state = &exact["strict_states"][0];
                spring_actions_match(&output, &records, state, &springs, &wire, &at);
                each_support_matches(&output, state, &at);
            }
        }
    }
    ties.sort_unstable();
    assert_eq!(ties, TIES, "every tie by name");
    // Why: The test harness hides the output of a passing test unless it is written past it.
    writeln!(std::io::stderr(), "{} of {} tie solves did not converge (issue #962): {}", stopped.len(), 2 * TIES.len(), stopped.join(", ")).unwrap();
}

// Why: A total for the node would hide a wrong share between two supports that hold the same direction.
fn each_support_matches(output: &MechanicsEnvelope, state: &Value, at: &str) {
    for (support, signed) in state["signed"].as_object().unwrap() {
        let exact: Vec<f64> = signed["components"].as_array().unwrap().iter().map(|pair| { let (lo, hi) = bound_pair(pair); 0.5 * lo + 0.5 * hi }).collect();
        for (index, name) in ["Fx", "Fy", "Fz", "Mx", "My", "Mz"].iter().enumerate() {
            let rows: Vec<_> = output.results.iter().filter(|r| r.kind == "support_reaction_component_v2" && &r.entity_ref == support
                && r.metadata.as_ref().is_some_and(|m| m.component == *name)).collect();
            assert_eq!(rows.len(), 1, "{at}: {support} {name}");
            // Why: An exact zero has no size of its own, so the largest value of its kind in the case sets the scale.
            let scale = state["signed"].as_object().unwrap().values().flat_map(|s| s["components"].as_array().unwrap()[index / 3 * 3..index / 3 * 3 + 3].iter())
                .map(|pair| bound_pair(pair).1.abs().max(bound_pair(pair).0.abs())).fold(0.0, f64::max);
            assert!((rows[0].value - exact[index]).abs() <= TOLERANCE * scale, "{at}: {support} {name} {:e} exact {:e}", rows[0].value, exact[index]);
        }
    }
}

#[test]
fn the_coupled_friction_force_is_told_from_both_wrong_motions() {
    let doc = motion();
    let row = &doc["requests"]["a3"];
    a3_kills(&ordinary(row), row, &doc["a3_reduced_closed_form"]);
}

#[test]
fn the_hanger_publishes_its_cold_load() {
    let doc = motion();
    let row = &doc["requests"]["c1_hanger"];
    let wire = ordinary(row);
    for case in row["cases"].as_object().unwrap().keys() {
        for mode in MODES {
            let output = run_linear_static_preview_value_with_mode(single_case(&wire, case), mode).unwrap();
            let applied: Vec<_> = output.results.iter().filter(|r| r.kind == "variable_spring_hanger_applied_load" && r.entity_ref == "support:K").map(|r| r.value).collect();
            assert_eq!(applied, [bound_pair(&row["applied_force"][case]).0], "{case} {mode:?}");
        }
    }
}
