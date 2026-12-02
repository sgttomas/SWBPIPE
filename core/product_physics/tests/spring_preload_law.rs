//! Targeted regressions for the variable spring preload (DEL-04-11 REQ-014,
//! AC-014): the combination gate, the not-applied statement, the installed-load
//! warning, the retired warning's absence, the refusal of a zero or negative
//! cold load, and the pressure-free refusal of a test condition with a spring
//! in the model. The model is the frozen preload reference's P-A
//! (`validation/references/hanger_sizing/preload.json`): SH-3 at N3 on UZ,
//! k = 150,000 N/m, F_cold = 6000 N. Every expected number is either the
//! reference's own or worked by hand in the test's comment; none is taken from
//! a product run. Invented data.

use open_pipe_stress_product_physics::{
    run_linear_static_preview_value_with_mode, PreviewSolverMode, MODEL_SCHEMA_VERSION,
};
use serde_json::{json, Value};

#[path = "common/spring_preload_model.rs"]
mod model;
use model::*;

const MODES: [PreviewSolverMode; 2] = [PreviewSolverMode::SparseInteractive, PreviewSolverMode::DenseScrutiny];
const RETIRED: &str = "SPRING_HANGER_LOAD_NOT_APPLIED_AS_PRELOAD";
const NOT_APPLIED: &str = "SPRING_HANGER_COLD_LOAD_NOT_APPLIED";
const INSTALLED_DIFFERS: &str = "SPRING_HANGER_INSTALLED_LOAD_DIFFERS_FROM_COLD_LOAD";
const GATE: &str = "CONSTANT_EFFORT_COMBINATION_REQUIRES_SOLVE";
const UNSIGNED: &str = "CONSTANT_EFFORT_UNSIGNED_COMBINATION_OPERAND";
const MIXED: &str = "CONSTANT_EFFORT_COMBINATION_OPERAND_MIXED";

fn solve(document: &Value, mode: PreviewSolverMode) -> Value {
    serde_json::to_value(run_linear_static_preview_value_with_mode(document.clone(), mode).expect("the entry accepts the document")).unwrap()
}

fn solved(document: &Value, mode: PreviewSolverMode, what: &str) -> Value {
    let envelope = solve(document, mode);
    assert_eq!(envelope["status"]["mechanics"], "MECHANICS_SOLVED", "{what}: {:#?}", envelope["diagnostics"]);
    envelope
}

fn diagnostics<'a>(envelope: &'a Value, code: &str) -> Vec<&'a Value> {
    envelope["diagnostics"].as_array().unwrap().iter().filter(|d| d["code"] == code).collect()
}

fn pa(case_id: &str, route: Route) -> Value {
    document(case_id, route, MODEL_SCHEMA_VERSION)
}

/// P-A with PA-WT and PA-B as two cases of one document and the given combinations.
fn pa_two_cases(route: Route, combinations: Value) -> Value {
    let mut wt = pa("PA-WT", route);
    let b = pa("PA-B", route);
    wt["model"]["load_cases"].as_array_mut().unwrap().push(b["model"]["load_cases"][0].clone());
    wt["model"]["combinations"] = combinations;
    wt
}

fn hanger_mut<'a>(document: &'a mut Value, id: &str) -> &'a mut Value {
    document["model"]["supports"].as_array_mut().unwrap().iter_mut().find(|s| s["id"] == id).unwrap()
}

fn combination_rows<'a>(envelope: &'a Value, id: &str) -> Vec<&'a Value> {
    envelope["results"].as_array().unwrap().iter()
        .filter(|r| r["basis_ref"]["ref_type"] == "combination" && r["basis_ref"]["ref_id"] == id).collect()
}

/// A combination row's value in SI (m, N).
fn si(row: &Value) -> f64 {
    let scale = match row["unit"].as_str().unwrap() { "m" | "N" => 1.0, "mm" => 1e-3, "kN" => 1e3, other => panic!("unit {other}") };
    row["value"].as_f64().unwrap() * scale
}

/// The fixed-load count of DEL-05-02 (Scope "Fixed-load count", REQ-011), worked by
/// hand. A load case's κ is 1, since the cold load acts in every case; a mechanics
/// combination's κ is the sum of factor times operand κ.
///
/// - `comb:twice` = 1.0·PA-WT + 1.0·PA-B: κ = 1 + 1 = 2 ≠ 1, so the cold load would be
///   counted twice: withheld under the unit factor-sum code, naming the spring.
/// - `comb:once` = 0.5·PA-WT + 0.5·PA-B: κ = 0.5 + 0.5 = 1 exactly: admitted, the cold
///   load counted once. Its rows are 0.5·a + 0.5·b of the two frozen cases (the
///   superposition of two solved states of one linear system): u_N3 =
///   0.5·(-0.0019236636147800458) + 0.5·(0.0033664113258650803), and so for every node
///   and support force; its applied force is 0.5·6000 + 0.5·6000 = 6000 N.
/// - `comb:abs` = |PA-WT| + |PA-B| (absolute sum): its operands' κ are 1, not exactly 0,
///   so each would count the cold load with its sign discarded: withheld under the
///   unsigned code.
#[test]
fn the_combination_gate_counts_the_cold_load_by_the_fixed_load_rule() {
    let combinations = json!([
        {"id": "comb:twice", "basis": "mechanics", "terms": [{"load_case": "PA-WT", "factor": 1.0}, {"load_case": "PA-B", "factor": 1.0}], "provenance": "invented"},
        {"id": "comb:once", "basis": "mechanics", "terms": [{"load_case": "PA-WT", "factor": 0.5}, {"load_case": "PA-B", "factor": 0.5}], "provenance": "invented"},
        {"id": "comb:abs", "basis": "absolute_sum", "terms": [{"load_case": "PA-WT", "factor": 1.0}, {"load_case": "PA-B", "factor": 1.0}], "provenance": "invented"}]);
    let reference = reference();
    let a = &model_of(&reference, "PA-WT").1["expected"];
    let b = &model_of(&reference, "PA-B").1["expected"];
    for route in ROUTES {
        for mode in MODES {
            let what = format!("gate {route:?} {mode:?}");
            let envelope = solved(&pa_two_cases(route, combinations.clone()), mode, &what);
            let twice = diagnostics(&envelope, GATE);
            assert_eq!(twice.len(), 1, "{what}: {:#?}", envelope["diagnostics"]);
            assert_eq!(twice[0]["affected_refs"], json!(["comb:twice"]), "{what}");
            assert_eq!(twice[0]["message"], "Combination withheld: a variable spring hanger's cold load would be counted by the sum of factors instead of once.", "{what}");
            let abs = diagnostics(&envelope, UNSIGNED);
            assert_eq!(abs.len(), 1, "{what}: {:#?}", envelope["diagnostics"]);
            assert_eq!(abs[0]["affected_refs"], json!(["comb:abs"]), "{what}");
            assert_eq!(abs[0]["message"], "Combination withheld: a variable spring hanger's cold load acts in every case state; an absolute sum or SRSS of operands whose fixed-load count is not exactly 0 would count it once per term with its sign discarded.", "{what}");
            assert!(combination_rows(&envelope, "comb:twice").is_empty(), "{what}");
            assert!(combination_rows(&envelope, "comb:abs").is_empty(), "{what}");
            let once = combination_rows(&envelope, "comb:once");
            let one = |kind: &str, entity: &str, component: Option<&str>| -> f64 {
                let found: Vec<&&Value> = once.iter().filter(|r| r["kind"] == kind && r["entity_ref"] == entity
                    && component.is_none_or(|c| r["metadata"]["component"] == c)).collect();
                assert_eq!(found.len(), 1, "{what}: comb:once {kind} {entity}");
                si(found[0])
            };
            for (node, u) in a["u_nodes_m"].as_object().unwrap() {
                let hand = 0.5 * u.as_f64().unwrap() + 0.5 * b["u_nodes_m"][node].as_f64().unwrap();
                assert_close(one("global_nodal_displacement_z", node, None), hand, &format!("{what} comb:once u {node}"));
            }
            for (support, force) in a["published_support_force_n"].as_object().unwrap() {
                let hand = 0.5 * force.as_f64().unwrap() + 0.5 * b["published_support_force_n"][support].as_f64().unwrap();
                assert_close(one("support_reaction_component_v2", support, Some("Fz")), hand, &format!("{what} comb:once {support}"));
            }
            // The applied force is a signed linear state (the tables' linear_state_kinds): the
            // admitted combination carries it once, 0.5·6000 + 0.5·6000 = 6000 N.
            assert_close(one(APPLIED, "SH-3", None), 6000.0, &format!("{what} comb:once applied"));
        }
    }
}

/// The same rule with both fixed-load sources: P-A plus a consumed constant-effort
/// support CE-2 (UZ at N2, 1000 N; exactly one translational restraint and a finite
/// positive constant load, DEC-049). `comb:twice` (κ = 2) is withheld once, and its
/// message names both sources.
#[test]
fn a_gate_with_both_fixed_load_sources_names_both() {
    let combinations = json!([
        {"id": "comb:twice", "basis": "mechanics", "terms": [{"load_case": "PA-WT", "factor": 1.0}, {"load_case": "PA-B", "factor": 1.0}], "provenance": "invented"}]);
    let constant = json!({"id": "CE-2", "node": "N2", "family": "constant_effort_support", "restraints": ["UZ"],
        "hanger": {"hanger_type": "constant_effort_support", "constant_load": q(1000.0, "N"), "travel_range": q(0.05, "m"), "source_reference": "invented"},
        "provenance": PROV});
    for route in ROUTES {
        for mode in MODES {
            let what = format!("both sources {route:?} {mode:?}");
            let mut doc = pa_two_cases(route, combinations.clone());
            doc["model"]["supports"].as_array_mut().unwrap().push(constant.clone());
            if let Some(state) = doc["model"]["load_cases"][0].get_mut("analysis_state") {
                state["support_states"].as_array_mut().unwrap().push(json!({"support_ref": "CE-2", "participation": {"kind": "active_model_device"}}));
            }
            let envelope = solved(&doc, mode, &what);
            let gate = diagnostics(&envelope, GATE);
            assert_eq!(gate.len(), 1, "{what}: {:#?}", envelope["diagnostics"]);
            assert_eq!(gate[0]["message"], "Combination withheld: a constant-effort support and a variable spring hanger's cold load would be counted by the sum of factors instead of once.", "{what}");
        }
    }
}

/// DEL-05-02's count rule for an operand whose fixed-load count is undefined, with the
/// spring's cold load the only fixed-load source: `c:sub` (PA-WT − PA-B) has
/// κ = 1 − 1 = 0; the range envelope `c:env_mixed` of PA-WT (κ = 1) and `c:sub` (κ = 0)
/// has no common κ, so its κ is undefined, and an envelope carries no gate of its own,
/// so it publishes; the mechanics combination `c:mech_of_env` (1.0·`c:env_mixed`) names
/// an operand with an undefined κ, its operand is not withheld (that rule is tested
/// first), and it is withheld under CONSTANT_EFFORT_COMBINATION_OPERAND_MIXED naming
/// the spring.
#[test]
fn a_mechanics_combination_of_an_operand_with_an_undefined_count_is_withheld_as_mixed() {
    let combinations = json!([
        {"id": "c:sub", "basis": "result_state_subtraction", "minuend_id": "PA-WT", "subtrahend_id": "PA-B", "provenance": "invented"},
        {"id": "c:env_mixed", "basis": "range_envelope", "operand_ids": ["PA-WT", "c:sub"], "mode": "max_abs", "provenance": "invented"},
        {"id": "c:mech_of_env", "basis": "mechanics", "terms": [{"combination": "c:env_mixed", "factor": 1.0}], "provenance": "invented"}]);
    for route in ROUTES {
        for mode in MODES {
            let what = format!("operand undefined {route:?} {mode:?}");
            let envelope = solved(&pa_two_cases(route, combinations.clone()), mode, &what);
            assert!(!combination_rows(&envelope, "c:sub").is_empty(), "{what}");
            assert!(!combination_rows(&envelope, "c:env_mixed").is_empty(), "{what}: an envelope carries no gate of its own");
            assert!(combination_rows(&envelope, "c:mech_of_env").is_empty(), "{what}");
            let mixed = diagnostics(&envelope, MIXED);
            assert_eq!(mixed.len(), 1, "{what}: {:#?}", envelope["diagnostics"]);
            assert_eq!(mixed[0]["affected_refs"], json!(["c:mech_of_env"]), "{what}");
            assert_eq!(mixed[0]["message"], "Combination withheld: an operand's fixed-load count is undefined, so the number of times this combination counts a variable spring hanger's cold load cannot be decided.", "{what}");
            for code in [GATE, UNSIGNED, "LOAD_COMBINATION_OPERAND_WITHHELD"] {
                assert!(diagnostics(&envelope, code).is_empty(), "{what}: {code}");
            }
        }
    }
}

/// A variable spring hanger whose stiffness DOF is rotational (RY at N2): a cold load is
/// a force, so it cannot act there. Each solved case states it was not applied and why,
/// and publishes no applied force for it; SH-3 still applies its own 6000 N.
#[test]
fn a_spring_that_does_not_apply_its_cold_load_says_so_and_publishes_no_applied_force() {
    let rotational = json!({"id": "SH-R", "node": "N2", "family": "variable_spring_hanger", "restraints": ["RY"],
        "hanger": {"hanger_type": "variable_spring_hanger", "stiffness": {"dof": "RY", "value": q(1.0e6, "N*m/rad")},
            "installed_load": q(500.0, "N"), "cold_load": q(500.0, "N"), "hot_load": q(500.0, "N"),
            "travel_range": q(0.05, "m"), "source_reference": "invented"},
        "provenance": "invented"});
    for route in ROUTES {
        for mode in MODES {
            let what = format!("not applied {route:?} {mode:?}");
            let mut doc = pa("PA-WT", route);
            doc["model"]["supports"].as_array_mut().unwrap().push(rotational.clone());
            if let Some(state) = doc["model"]["load_cases"][0].get_mut("analysis_state") {
                state["support_states"].as_array_mut().unwrap().push(json!({"support_ref": "SH-R", "participation": {"kind": "active_model_device"}}));
            }
            let envelope = solved(&doc, mode, &what);
            let named = diagnostics(&envelope, NOT_APPLIED);
            assert_eq!(named.len(), 1, "{what}: {:#?}", envelope["diagnostics"]);
            assert_eq!(named[0]["severity"], "warning", "{what}");
            assert_eq!(named[0]["affected_refs"], json!(["SH-R", "PA-WT"]), "{what}");
            assert!(named[0]["message"].as_str().unwrap().contains("stiffness DOF RY is rotational"), "{what}");
            assert!(rows(&envelope, APPLIED, "SH-R", None).is_empty(), "{what}");
            assert_close(applied(&envelope, "SH-3"), 6000.0, &what);
        }
    }
}

/// REQ-014 Diagnostics, by the rule on invented inputs: a warning where `installed_load`
/// and `cold_load` differ, none where they are equal after unit normalization (6 kN is
/// 6000 N), and none for a differing hot load (review data); the retired code is never
/// emitted. The warning changes nothing solved: SH-3's force is still the reference's.
#[test]
fn an_installed_load_that_differs_from_the_cold_load_warns_and_nothing_else_does() {
    let reference = reference();
    let expected = &model_of(&reference, "PA-WT").1["expected"];
    for route in ROUTES {
        for mode in MODES {
            let what = format!("installed {route:?} {mode:?}");
            let mut quiet = pa("PA-WT", route);
            hanger_mut(&mut quiet, "SH-3")["hanger"]["installed_load"] = q(6.0, "kN");
            hanger_mut(&mut quiet, "SH-3")["hanger"]["hot_load"] = q(7100.0, "N");
            let envelope = solved(&quiet, mode, &what);
            assert!(diagnostics(&envelope, INSTALLED_DIFFERS).is_empty(), "{what}");
            assert!(diagnostics(&envelope, RETIRED).is_empty(), "{what}");
            let mut differs = pa("PA-WT", route);
            hanger_mut(&mut differs, "SH-3")["hanger"]["installed_load"] = q(6500.0, "N");
            let envelope = solved(&differs, mode, &what);
            let named = diagnostics(&envelope, INSTALLED_DIFFERS);
            assert_eq!(named.len(), 1, "{what}");
            assert_eq!(named[0]["severity"], "warning", "{what}");
            assert_eq!(named[0]["affected_refs"], json!(["SH-3", "hanger.installed_load", "hanger.cold_load"]), "{what}");
            assert_eq!(named[0]["message"], "variable spring hanger SH-3: its installed load (6500 N) differs from its cold load (6000 N); the solve applies the cold load, and the installed load is review data only", "{what}");
            assert!(diagnostics(&envelope, RETIRED).is_empty(), "{what}");
            assert_close(applied(&envelope, "SH-3"), 6000.0, &what);
            assert_close(fz(&envelope, "SH-3"), expected["published_support_force_n"]["SH-3"].as_f64().unwrap(), &what);
        }
    }
}

/// Only a finite positive cold load is applied, and a zero or negative one never reaches
/// the solve: the record is refused before any solve by the existing input rule
/// (`SPRING_HANGER_LOAD_MISSING`, blocking: installed, cold and hot loads must each be
/// finite and positive), on both routes, and nothing is published.
#[test]
fn a_zero_or_negative_cold_load_is_refused_before_any_solve() {
    for cold in [0.0, -6000.0] {
        for route in ROUTES {
            for mode in MODES {
                let what = format!("cold {cold} {route:?} {mode:?}");
                let mut doc = pa("PA-WT", route);
                hanger_mut(&mut doc, "SH-3")["hanger"]["cold_load"] = q(cold, "N");
                let envelope = solve(&doc, mode);
                assert_ne!(envelope["status"]["mechanics"], "MECHANICS_SOLVED", "{what}");
                let refused = diagnostics(&envelope, "SPRING_HANGER_LOAD_MISSING");
                assert_eq!(refused.len(), 1, "{what}: {:#?}", envelope["diagnostics"]);
                assert_eq!(refused[0]["severity"], "blocking", "{what}");
                assert!(rows(&envelope, APPLIED, "SH-3", None).is_empty(), "{what}");
            }
        }
    }
}

/// DEL-05-01 REQ-014: a hydrostatic test case is solved on the exact pressure route only,
/// so on the pressure-free route its test condition is refused by name before any solve,
/// with a variable spring in the model as without one (the held spring on the exact route
/// is `spring_preload_references::the_test_cases_hold_the_spring_rigid_without_preload_and_none_applies_it`).
#[test]
fn a_test_condition_with_a_spring_in_the_model_is_refused_on_the_pressure_free_route() {
    for mode in MODES {
        let what = format!("test condition PressureFree {mode:?}");
        let mut doc = pa("PA-WT", Route::PressureFree);
        doc["model"]["load_cases"][0]["test_condition"] = json!({"kind": "hydrostatic", "held_supports": "springs_and_constant_effort"});
        let envelope = solve(&doc, mode);
        assert_ne!(envelope["status"]["mechanics"], "MECHANICS_SOLVED", "{what}");
        let refused = diagnostics(&envelope, "LOAD_CASE_TEST_CONDITION_PRESSURE_FREE");
        assert_eq!(refused.len(), 1, "{what}: {:#?}", envelope["diagnostics"]);
        assert_eq!(refused[0]["severity"], "blocking", "{what}");
        assert!(envelope["results"].as_array().is_none_or(|r| r.is_empty()), "{what}: a refused document publishes no row");
    }
}

/// A variable spring hanger named as a friction support's normal source, under the law.
/// Since pull request 684 (DEL-04-04 Scope "Friction normal source"; LIM-017) a spring,
/// spring hanger, variable spring hanger or constant-effort support is refused as a
/// source at input, before any solve, by `NONLINEAR_FRICTION_NORMAL_SOURCE_INVALID`: it
/// acts through the stiffness or the loads, so the reaction at its DOF is the solve's
/// residual, not its force (before that rule the gate refused the document after the
/// solve, `NONLINEAR_SUPPORT_LAW_UNMET`). The law does not change that: SH-3 is refused at
/// input on both routes and in both modes, named as a variable spring hanger, the gate
/// is never reached, and nothing is published.
#[test]
fn a_variable_spring_hanger_as_a_friction_normal_source_is_refused_at_input() {
    for route in ROUTES {
        for mode in MODES {
            let what = format!("normal source {route:?} {mode:?}");
            let mut doc = pa("PA-WT", route);
            doc["model"]["supports"].as_array_mut().unwrap().push(json!({"id": "NL-F", "node": "N3", "family": "nonlinear", "restraints": [], "provenance": PROV,
                "nonlinear": {"behavior": "friction", "dof": "UY", "friction_coefficient": {"unit": "none", "value": 0.25}, "initial_state": "sliding",
                    "normal_reaction_source": {"dof": "UZ", "support_ref": "SH-3"}}}));
            doc["model"]["load_cases"][0]["primitive_loads"].as_array_mut().unwrap().push(json!({"id": "push", "category": "concentrated_force",
                "target": {"type": "node", "node": "N3"}, "direction": "global_y", "magnitude": q(100.0, "N"), "dimension": "force", "provenance": PROV}));
            if let Some(state) = doc["model"]["load_cases"][0].get_mut("analysis_state") {
                state["support_states"].as_array_mut().unwrap().push(json!({"support_ref": "NL-F", "participation": {"kind": "active_model_device"}}));
            }
            let envelope = solve(&doc, mode);
            assert_ne!(envelope["status"]["mechanics"], "MECHANICS_SOLVED", "{what}: {:#?}", envelope["diagnostics"]);
            assert!(envelope["results"].as_array().unwrap().is_empty(), "{what}: nothing is published");
            assert!(diagnostics(&envelope, "NONLINEAR_SUPPORT_LAW_UNMET").is_empty(), "{what}: the gate is never reached");
            let refused = diagnostics(&envelope, "NONLINEAR_FRICTION_NORMAL_SOURCE_INVALID");
            assert_eq!(refused.len(), 1, "{what}: {:#?}", envelope["diagnostics"]);
            assert_eq!(refused[0]["severity"], "blocking", "{what}");
            assert_eq!(refused[0]["affected_refs"], json!(["NL-F", "SH-3"]), "{what}");
            let message = refused[0]["message"].as_str().unwrap();
            assert!(message.starts_with("friction normal_reaction_source SH-3 is a variable spring hanger, which acts on UZ through its stiffness or its load"), "{what}: {message}");
        }
    }
}
