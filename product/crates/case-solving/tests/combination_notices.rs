//! A combination names the cases in which its supports ended in different states, and those whose checks did not pass.
#![cfg(not(swbpipe_replay))]
use open_pipe_stress_product_physics::{run_linear_static_preview_value_with_mode, PreviewSolverMode};
use serde_json::{json, Value};

const MODES: [PreviewSolverMode; 2] = [PreviewSolverMode::SparseInteractive, PreviewSolverMode::DenseScrutiny];
const STATES: &str = "COMBINATION_OPERAND_SUPPORT_STATES_DIFFER";
const CHECKS: &str = "COMBINATION_OPERAND_CHECKS_NOT_PASSED";
const INTENSIFIED: &str = "COMBINATION_INTENSIFIED_STRESS_UNAVAILABLE";
const COMBINATIONS: [&str; 7] = ["difference", "envelope", "absolute", "srss", "sum", "nested", "nested twice"];

fn q(value: f64, unit: &str) -> Value {
    json!({"value": value, "unit": unit})
}
fn line(nodes: Value, pipes: Value, supports: Value, components: Value, cases: Vec<Value>, combinations: Value) -> Value {
    json!({"materials": [], "model": {"schema_version": "0.9.0", "document_kind": "openpipestress.product_preview.model",
        "project": {"id": "notices", "units": {"length": "m", "force": "N", "angle": "rad", "pressure": "Pa", "stress": "Pa", "temperature": "degC"}},
        "analysis_status": {"mechanics": "not_run", "rule_check": "not_run", "professional_acceptance": "not_requested"},
        "nodes": nodes, "pipe_segments": pipes, "supports": supports, "components": components, "load_cases": cases, "combinations": combinations,
        "materials": [{"id": "steel", "constitutive_basis": "homogeneous_isotropic_E_nu_v1", "elastic_modulus": q(2.0e11, "Pa"), "poisson_ratio": q(0.3, "1"), "provenance": "invented"}]}})
}
fn node(id: &str, x: f64, y: f64) -> Value {
    json!({"id": id, "position": {"x": x, "y": y, "z": 0.0}, "provenance": "invented"})
}
fn pipe(id: &str, from: &str, to: &str) -> Value {
    json!({"id": id, "from": from, "to": to, "material": "steel", "y_reference": {"x": 0.0, "y": 0.0, "z": 1.0}, "provenance": "invented",
        "section": {"outside_diameter": q(0.1683, "m"), "wall_thickness": q(0.00711, "m")}})
}
fn anchor(node: &str) -> Value {
    json!({"id": format!("anchor-{node}"), "node": node, "family": "anchor", "restraints": ["UX", "UY", "UZ", "RX", "RY", "RZ"], "provenance": "invented"})
}
fn case(id: &str, node: &str, direction: &str, force: f64) -> Value {
    json!({"id": id, "provenance": "invented", "primitive_loads": [{"id": format!("load-{id}"), "category": "concentrated_force",
        "target": {"type": "node", "node": node}, "direction": direction, "magnitude": q(force, "N"), "dimension": "force", "provenance": "invented"}]})
}
fn every_kind(a: &str, b: &str) -> Value {
    let terms = |first: Value, second: Value| json!([first, second]);
    let (case_a, case_b) = (json!({"load_case": a, "factor": 1.0}), json!({"load_case": b, "factor": 1.0}));
    let of = |id: &str| json!({"combination": id, "factor": 1.0});
    json!([
        {"id": "difference", "basis": "result_state_subtraction", "minuend_id": a, "subtrahend_id": b, "terms": [], "provenance": "invented"},
        {"id": "envelope", "basis": "range_envelope", "mode": "max", "operand_ids": [a, b], "terms": [], "provenance": "invented"},
        {"id": "absolute", "basis": "absolute_sum", "terms": terms(case_a.clone(), case_b.clone()), "provenance": "invented"},
        {"id": "srss", "basis": "srss", "terms": terms(case_a.clone(), case_b), "provenance": "invented"},
        {"id": "sum", "basis": "mechanics", "terms": terms(case_a, of("difference")), "provenance": "invented"},
        {"id": "nested", "basis": "absolute_sum", "terms": terms(of("difference"), of("srss")), "provenance": "invented"},
        {"id": "nested twice", "basis": "range_envelope", "mode": "min", "operand_ids": ["nested", "sum"], "terms": [], "provenance": "invented"},
    ])
}

fn supported(support: Value, cases: Vec<Value>, combinations: Value) -> Value {
    line(json!([node("A", 0.0, 0.0), node("B", 1.0, 0.0)]), json!([pipe("AB", "A", "B")]),
        json!([anchor("A"), {"id": "shoe", "node": "B", "family": "nonlinear", "restraints": [], "nonlinear": support, "provenance": "invented"}]), json!([]), cases, combinations)
}
fn rest() -> Value {
    json!({"behavior": "one_way", "dof": "UY", "active_when": "positive_reaction", "initial_state": "active"})
}
fn gap() -> Value {
    json!({"behavior": "gap", "dof": "UY", "gap": q(1.0e-5, "m"), "closes_when": "negative_displacement", "initial_state": "inactive"})
}
fn friction() -> Value {
    json!({"behavior": "friction", "dof": "UX", "friction_coefficient": q(0.3, "1"), "normal_reaction": q(1000.0, "N"), "initial_state": "sticking"})
}
fn solve(wire: &Value, mode: PreviewSolverMode) -> Value {
    let out = serde_json::to_value(run_linear_static_preview_value_with_mode(wire.clone(), mode).unwrap()).unwrap();
    assert_eq!(out["status"]["mechanics"], "MECHANICS_SOLVED", "{mode:?}: {}", out["diagnostics"]);
    out
}
fn with_contract(wire: &Value) -> Value {
    let mut wire = wire.clone();
    let model = &mut wire["model"];
    model["pressure_contract"] = json!({"version": "3.0.0", "mode": "exact_pressure_v3", "shear_model": "euler_bernoulli"});
    for case in model["load_cases"].as_array_mut().unwrap() {
        case["pressure_regions"] = json!([]);
    }
    for pipe in model["pipe_segments"].as_array_mut().unwrap() {
        pipe["section"]["mill_tolerance"] = q(0.0, "m");
        pipe["section"]["corrosion_allowance"] = q(0.0, "m");
    }
    wire
}
fn read(out: &Value, wire: &Value) -> Value {
    open_pipe_stress_result_export::reader_verdict::validate("pressure", out, Some(&wire["model"]), None)
}
fn notes<'a>(out: &'a Value, code: &str) -> Vec<&'a Value> {
    out["diagnostics"].as_array().unwrap().iter().filter(|d| d["code"] == code).collect()
}

#[test]
fn every_kind_of_combination_names_the_support_and_the_cases_of_each_state() {
    let (up, down) = (case("operating", "B", "global_y", 500.0), case("weight", "B", "global_y", -1000.0));
    let (slide, still, back) = (case("hot", "B", "global_x", 1000.0), case("cold", "B", "global_x", 100.0), case("cooling", "B", "global_x", -1000.0));
    for (what, support, cases, words) in [
        ("a rest", rest(), [up.clone(), down.clone()], "shoe is lifted off in operating and resting in weight. "),
        ("a gap", gap(), [up, down], "shoe is open in operating and closed in weight. "),
        ("friction that slides once", friction(), [slide.clone(), still], "shoe is sliding toward +UX in hot and holding in cold. "),
        ("friction that slides both ways", friction(), [slide, back], "shoe is sliding toward +UX in hot and sliding toward -UX in cooling. "),
    ] {
        let ids = [cases[0]["id"].as_str().unwrap().to_string(), cases[1]["id"].as_str().unwrap().to_string()];
        let plain = supported(support, cases.to_vec(), every_kind(&ids[0], &ids[1]));
        for wire in [plain.clone(), with_contract(&plain)] {
            for mode in MODES {
                let out = solve(&wire, mode);
                let found = notes(&out, STATES);
                assert_eq!(found.len(), COMBINATIONS.len(), "{what} {mode:?}: {found:#?}");
                for id in COMBINATIONS {
                    let note = found.iter().find(|d| d["affected_refs"] == json!([id, "shoe"])).unwrap_or_else(|| panic!("{what} {mode:?}: nothing for {id}"));
                    assert_eq!(note["severity"], "info");
                    let start = format!("combination {id} takes cases in which supports ended in different states: ");
                    let message = note["message"].as_str().unwrap();
                    let turned = words.split(" and ").collect::<Vec<_>>();
                    assert!(message.starts_with(&start) && turned.iter().all(|part| message.contains(part.trim_start_matches("shoe is ").trim_end_matches(". "))), "{message}");
                    if id == "difference" {
                        assert!(message.starts_with(&(start + words)), "{message}");
                    }
                }
            }
        }
    }
}

#[test]
fn nothing_is_said_when_the_states_agree() {
    let (some, more, up) = (case("some", "B", "global_y", -1000.0), case("more", "B", "global_y", -2000.0), case("up", "B", "global_y", 500.0));
    // Why: The rest lifts in a third case, which no combination takes.
    let resting = supported(rest(), vec![some, more, up], every_kind("some", "more"));
    let sliding = supported(friction(), vec![case("some", "B", "global_x", 1000.0), case("more", "B", "global_x", 2000.0)], every_kind("some", "more"));
    for wire in [resting, sliding] {
        for mode in MODES {
            let out = solve(&wire, mode);
            assert_eq!((notes(&out, STATES).len(), notes(&out, CHECKS).len()), (0, 0), "{mode:?}: {}", out["diagnostics"]);
        }
    }
}

#[test]
fn a_combination_names_each_case_whose_checks_did_not_pass() {
    let wire = supported(gap(), vec![case("some", "B", "global_y", -1000.0), case("more", "B", "global_y", -2000.0)], every_kind("some", "more"));
    for mode in MODES {
        let out = solve(&wire, mode);
        let found = notes(&out, CHECKS);
        assert_eq!(found.len(), COMBINATIONS.len(), "{mode:?}: {found:#?}");
        let difference = found.iter().find(|d| d["affected_refs"] == json!(["difference", "some", "more"])).unwrap();
        assert_eq!((&difference["severity"], &difference["message"]), (&json!("warning"),
            &json!("combination difference takes cases whose numerical checks did not pass: some (unresolved), more (unresolved). Use its values for inspection only")));
        let nested = found.iter().find(|d| d["affected_refs"][0] == "nested twice").unwrap();
        assert_eq!(nested["affected_refs"].as_array().unwrap().len(), 3, "{nested}");
    }
}

#[test]
fn the_sum_beside_a_bend_with_a_factor_says_that_it_leaves_out_the_intensified_stress() {
    let bend = |factor: Value| json!([{"id": "bend", "label": "bend", "kind": "bend", "node": "M", "provenance": "invented",
        "geometry": {"bend_pipe_ref": "AM", "bend_radius": q(0.5, "m"), "bend_angle": q(std::f64::consts::FRAC_PI_2, "rad"), "bend_plane_orientation": "global_xy", "bend_geometry_source_reference": "invented"},
        "modifiers": factor, "mechanics_interface": {"solver_consumption": "mechanics_geometry_only", "rule_check_consumption": "user_rule_pack_inputs_only"}}]);
    for (factor, expected) in [(json!({"sif_user_value": q(1.5, "none"), "source_reference": "invented"}), 1), (json!({"source_reference": "invented"}), 0)] {
        let wire = line(json!([node("A", 0.0, 0.0), node("M", 2.0, 0.0), node("B", 2.0, 2.0)]), json!([pipe("AM", "A", "M"), pipe("MB", "M", "B")]),
            json!([anchor("A"), anchor("B")]), bend(factor), vec![case("one", "M", "global_z", -1000.0), case("two", "M", "global_x", 500.0)],
            json!([{"id": "sum", "basis": "mechanics", "terms": [{"load_case": "one", "factor": 1.0}, {"load_case": "two", "factor": 1.0}], "provenance": "invented"}]));
        for wire in [wire.clone(), with_contract(&wire)] {
            for mode in MODES {
                assert_eq!(notes(&solve(&wire, mode), INTENSIFIED).len(), expected, "{mode:?}");
            }
        }
    }
}

#[test]
fn the_old_reader_takes_the_notices_and_refuses_a_missing_or_false_one() {
    let cases = |force: f64| vec![case("operating", "B", "global_y", force), case("weight", "B", "global_y", -1000.0)];
    for (support, force, code) in [(rest(), 500.0, STATES), (gap(), 500.0, STATES), (gap(), 500.0, CHECKS)] {
        let wire = with_contract(&supported(support, cases(force), every_kind("operating", "weight")));
        for mode in MODES {
            let out = solve(&wire, mode);
            assert_eq!(read(&out, &wire), json!({"ok": true}), "{mode:?} {code}");
            let at = out["diagnostics"].as_array().unwrap().iter().position(|d| d["code"] == code).unwrap();
            let mut missing = out.clone();
            missing["diagnostics"].as_array_mut().unwrap().remove(at);
            let mut renamed = out.clone();
            renamed["diagnostics"][at]["affected_refs"][1] = json!("anchor-A");
            for forged in [missing, renamed] {
                assert_ne!(read(&forged, &wire), json!({"ok": true}), "{mode:?} {code}");
            }
        }
    }
}
