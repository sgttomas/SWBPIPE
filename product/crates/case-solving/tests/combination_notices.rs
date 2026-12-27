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
fn validate(out: &Value, model: Option<&Value>) -> Value {
    open_pipe_stress_result_export::reader_verdict::validate("pressure", out, model, None)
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
            let checked = verify(&with_contract(&wire), mode);
            assert!(notes(&checked, STATES).is_empty());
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

fn chord(factor: Value) -> Value {
    let bend = |factor: Value| json!([{"id": "bend", "label": "bend", "kind": "bend", "node": "M", "provenance": "invented",
        "geometry": {"bend_pipe_ref": "AM", "bend_radius": q(0.5, "m"), "bend_angle": q(std::f64::consts::FRAC_PI_2, "rad"), "bend_plane_orientation": "global_xy", "bend_geometry_source_reference": "invented"},
        "modifiers": factor, "mechanics_interface": {"solver_consumption": "mechanics_geometry_only", "rule_check_consumption": "user_rule_pack_inputs_only"}}]);
    line(json!([node("A", 0.0, 0.0), node("M", 2.0, 0.0), node("B", 2.0, 2.0)]), json!([pipe("AM", "A", "M"), pipe("MB", "M", "B")]),
        json!([anchor("A"), anchor("B")]), bend(factor), vec![case("one", "M", "global_z", -1000.0), case("two", "M", "global_x", 500.0)],
        json!([{"id": "sum", "basis": "mechanics", "terms": [{"load_case": "one", "factor": 1.0}, {"load_case": "two", "factor": 1.0}], "provenance": "invented"}]))
}

fn intensified_chord() -> Value {
    chord(json!({"sif_user_value": q(1.5, "none"), "source_reference": "invented"}))
}

#[test]
fn the_chord_notice_and_uncombined_case_values_survive_the_table_reader() {
    let wire = intensified_chord();
    let plain = chord(json!({"source_reference": "invented"}));
    for mode in MODES {
        for input in [&wire, &with_contract(&wire)] {
            let out = solve(input, mode);
            assert_eq!(notes(&out, INTENSIFIED).len(), 1);
            check_chord_table(&out);
        }
        for input in [&plain, &with_contract(&plain)] {
            assert!(notes(&solve(input, mode), INTENSIFIED).is_empty());
        }
    }
}

#[test]
fn the_legacy_pressure_reader_still_refuses_the_derived_direct_rows() {
    let wire = with_contract(&intensified_chord());
    for mode in MODES {
        let out = solve(&wire, mode);
        for model in [None, Some(&wire["model"])] {
            let verdict = validate(&out, model);
            assert_eq!(verdict["error"]["code"], "SOURCE_PHYSICS_DERIVED_ROWS_UNSUPPORTED", "{verdict}");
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
            for model in [None, Some(&wire["model"])] {
                assert_eq!(validate(&out, model), json!({"ok": true}), "{mode:?} {code}");
                let at = out["diagnostics"].as_array().unwrap().iter().position(|d| d["code"] == code).unwrap();
                let mut missing = out.clone();
                missing["diagnostics"].as_array_mut().unwrap().remove(at);
                let refuse = |source: &Value| {
                    let verdict = validate(source, model);
                    assert_ne!(verdict["ok"], true, "{mode:?} {code} model={} accepted {}", model.is_some(), source["diagnostics"][at]);
                };
                refuse(&missing);
                for (field, value) in [
                    ("affected_refs", json!(["difference", "anchor-A"])), ("source", json!("elsewhere")),
                    ("severity", json!("blocking")), ("id", json!("wrong")), ("code", json!("wrong")),
                    ("message", json!("All checks passed. The states agree.")), ("message", json!("")),
                    ("message", Value::Null), ("message", json!(4)),
                ] {
                    let mut forged = out.clone();
                    forged["diagnostics"][at][field] = value;
                    refuse(&forged);
                }
            }
        }
    }
}

// Why: The app reads the frame even when the evidence verifier refuses derived direct rows.
fn check_chord_table(out: &Value) {
    use open_pipe_stress_result_export::reader::{Basis, Builder, Filter, Frame, Held, Identity, Kinds, Query};
    use std::path::Path;
    let kind = "component_equal_factor_intensified_bending_stress_v1";
    let rows = out["results"].as_array().unwrap();
    let context = json!({"model_ref":out["model_ref"],"status":out["status"],"diagnostics":out["diagnostics"]});
    let mut builder = Builder::with_context(rows.len(), usize::MAX, context.to_string()).unwrap();
    for row in rows {
        builder.push(serde_json::from_value(row.clone()).unwrap()).unwrap();
    }
    let key = Identity { solve: out["run_id"].as_str().unwrap().into(), state: out["model_ref"].as_str().unwrap().into(), revision: 1 };
    let kinds = Kinds::discover(&Path::new(env!("CARGO_MANIFEST_DIR")).join("../results/kinds")).unwrap();
    let held = Held::new(key, Frame::open(builder.finish().unwrap()).unwrap(), kinds.into()).unwrap();
    let saved: Value = serde_json::from_str(&held.context().unwrap()).unwrap();
    assert_eq!(notes(&saved, INTENSIFIED), notes(out, INTENSIFIED));
    assert_eq!(notes(&saved, INTENSIFIED)[0]["severity"], "info");
    let sum = Basis::new("combination", "sum");
    let warnings = held.warnings(std::slice::from_ref(&sum)).unwrap();
    assert!(!warnings.of(&sum).any(|code| code == INTENSIFIED));
    assert_eq!(notes(&saved, INTENSIFIED)[0]["affected_refs"], json!(["sum"]));
    for offset in (0..rows.len()).step_by(100) {
        let page = held.page(&Query { filter: Filter::default(), sort: None, offset, limit: 100, locate: None }).unwrap();
        assert_eq!(page.rows.len(), 100.min(rows.len()-offset));
        for (i, entry) in page.rows.iter().enumerate() {
            assert_eq!(serde_json::to_value(&entry.row).unwrap(), rows[offset+i]);
        }
    }
    for case in ["one", "two"] {
        let array = held.array(&Basis::new("load_case", case), kind).unwrap();
        assert!(!array.entries.is_empty());
        for entry in array.entries {
            assert!(!entry.row.source_result_refs.is_empty());
            assert_eq!(serde_json::to_value(&entry.row).unwrap(), rows[entry.ordinal]);
        }
    }
    assert!(rows.iter().any(|r| r["basis_ref"]["ref_id"] == "sum"));
    assert!(held.array(&Basis::new("combination", "sum"), kind).unwrap().entries.is_empty());
}

fn verify(wire: &Value, mode: PreviewSolverMode) -> Value {
    let out = solve(wire, mode);
    for model in [None, Some(&wire["model"])] {
        let verdict = validate(&out, model);
        assert_eq!(verdict["ok"], true, "{mode:?} {verdict}");
    }
    out
}

fn difference() -> Value {
    json!([{"id":"difference","basis":"result_state_subtraction","minuend_id":"operating","subtrahend_id":"weight","terms":[],"provenance":"invented"}])
}

#[test]
fn swapping_a_rest_and_zero_gap_requires_the_same_contact_words() {
    let mut zero = gap();
    zero["gap"] = q(0.0, "m");
    zero["initial_state"] = json!("active");
    for mode in MODES {
        for contract in [false, true] {
            let pair = |first: Value, mut second: Value| {
                let mut cases = vec![case("operating","B","global_y",1000.0), case("weight","B","global_y",-1000.0)];
                for (i, c) in cases.iter_mut().enumerate() {
                    let z = case(&format!("z{i}"),"B","global_z",if i == 0 { 500.0 } else { -500.0 });
                    c["primitive_loads"].as_array_mut().unwrap().push(z["primitive_loads"][0].clone());
                }
                let mut line = supported(first, cases, difference());
                second["dof"] = json!("UZ");
                line["model"]["supports"].as_array_mut().unwrap().push(json!({"id":"side","node":"B","family":"nonlinear","restraints":[],"nonlinear":second,"provenance":"invented"}));
                if contract { verify(&with_contract(&line),mode) } else { solve(&line,mode) }
            };
            let a = pair(rest(),zero.clone());
            let b = pair(zero.clone(),rest());
            assert!(a == b, "swapping the laws changed the reply in {mode:?}");
            let note = notes(&a, STATES)[0];
            assert_eq!(note["affected_refs"], json!(["difference","shoe","side"]));
            let text = note["message"].as_str().unwrap();
            for name in ["shoe","side"] {
                assert!(text.contains(&format!("{name} is out of contact in operating and in contact in weight")), "{text}");
            }
            assert_eq!(text.matches("In contact means").count(), 1);
        }
    }
}

#[test]
fn three_friction_states_use_the_ground_and_the_canonical_axis() {
    let mut sliding = friction();
    sliding["dof"] = json!("Ux");
    let mut positive = case("forward","B","global_x",-100.0);
    positive["primitive_loads"].as_array_mut().unwrap().push(json!({"id":"ground","category":"imposed_displacement",
        "target":{"type":"support","support":"shoe","dof":"UX"},"direction":"UX","magnitude":q(-0.001,"m"),
        "dimension":"displacement","provenance":"invented"}));
    let line = supported(sliding,vec![positive,case("back","B","global_x",-1000.0),case("still","B","global_x",100.0)],
        json!([{"id":"all","basis":"absolute_sum","terms":[{"load_case":"forward","factor":1.0},{"load_case":"still","factor":1.0},{"load_case":"back","factor":1.0}],"provenance":"invented"}]));
    for mode in MODES {
        let mut fixed = line.clone();
        fixed["model"]["load_cases"][0] = case("forward","B","global_x",1000.0);
        let ordinary = verify(&with_contract(&fixed),mode);
        // Why: The pressure verifier rejects this ground motion before reaching the combinations.
        let out = solve(&with_contract(&line),mode);
        let displacement = |kind: &str| out["results"].as_array().unwrap().iter().find(|r| r["kind"]==kind && r["basis_ref"]["ref_id"]=="forward").unwrap()["value"].as_f64().unwrap();
        assert!(displacement("nonlinear_support_final_displacement") < 0.0 && displacement("nonlinear_support_final_relative_displacement") > 0.0);
        assert_eq!(notes(&ordinary, STATES), notes(&out, STATES));
        let text = notes(&out,STATES)[0]["message"].as_str().unwrap();
        assert!(text.contains("sliding toward +UX in forward, holding in still, and sliding toward -UX in back"), "{text}");
    }
}

#[test]
fn clipped_cases_follow_the_expression_and_keep_all_failed_references() {
    let mut cases = vec![case("up","B","global_y",500.0)];
    cases.extend((0..10).map(|i| case(&format!("c{i}"),"B","global_y",-1000.0)));
    let ids = ["c7","c3","c9","c2","c5","c6","c8","c4","c1","c0","up"];
    let terms = ids.map(|id| json!({"load_case":id,"factor":1.0}));
    let line = supported(gap(),cases,json!([
        {"id":"all","basis":"absolute_sum","terms":terms,"provenance":"invented"},
        {"id":"max","basis":"range_envelope","operand_ids":ids,"mode":"max","terms":[],"provenance":"invented"}]));
    let mut sorted = ids;
    sorted.sort_unstable();
    for mode in MODES {
        let out = verify(&with_contract(&line),mode);
        for (id, order) in [("all",ids),("max",sorted)] {
            let find = |code| notes(&out,code).into_iter().find(|n| n["affected_refs"][0]==id).unwrap();
            assert_eq!(find(CHECKS)["affected_refs"],json!(std::iter::once(id).chain(order).collect::<Vec<_>>()));
            assert!(find(CHECKS)["message"].as_str().unwrap().contains("and 3 more."));
            assert!(find(STATES)["message"].as_str().unwrap().contains(&format!("closed in {} and 2 more",order[..8].join(", "))));
            let record = out["contract_evidence"]["exact_combinations"].as_array().unwrap().iter().find(|r| r["combination_id"]==id).unwrap();
            for case in &order[8..10] {
                assert!(record["operands"].as_array().unwrap().iter().any(|r| r["load_case_id"]==*case));
                assert!(out["results"].as_array().unwrap().iter().any(|r| r["entity_ref"]=="shoe" && r["kind"]=="nonlinear_support_active_set_state_code" && r["basis_ref"]["ref_id"]==*case && r["value"]==1.0));
            }
        }
    }
}

#[test]
fn clipped_supports_remain_in_the_references_in_name_order() {
    let mut line = supported(rest(), vec![case("operating","B","global_y",500.0),case("weight","B","global_y",-1000.0)], difference());
    let m = &mut line["model"];
    m["supports"][1]["id"] = json!("shoe0");
    for index in 1..10 {
        let next = format!("B{index}");
        let last = m["nodes"][index]["id"].as_str().unwrap();
        let span = pipe(&format!("span{index}"),last,&next);
        m["nodes"].as_array_mut().unwrap().push(node(&next, (index+1) as f64, 0.0));
        m["pipe_segments"].as_array_mut().unwrap().push(span);
        let mut shoe = m["supports"][1].clone();
        shoe["node"] = json!(next);
        shoe["id"] = json!(format!("shoe{index}"));
        m["supports"].as_array_mut().unwrap().push(shoe);
        for c in m["load_cases"].as_array_mut().unwrap() {
            let mut load = c["primitive_loads"][0].clone();
            load["target"]["node"] = json!(next);
            load["id"] = json!(format!("load{index}-{}",c["id"].as_str().unwrap()));
            c["primitive_loads"].as_array_mut().unwrap().push(load);
        }
    }
    m["supports"].as_array_mut().unwrap().reverse();
    for mode in MODES {
        let out = verify(&with_contract(&line),mode);
        let message = notes(&out,STATES)[0];
        let names: Vec<_> = std::iter::once("difference".to_string()).chain((0..10).map(|i| format!("shoe{i}"))).collect();
        assert_eq!(message["affected_refs"], json!(names));
        let text = message["message"].as_str().unwrap();
        assert!(text.contains("shoe7") && text.contains("and 2 more.") && !text.contains("shoe8") && !text.contains("shoe9"));
    }
}
