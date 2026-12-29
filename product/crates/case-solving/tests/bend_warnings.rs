//! A bend solves with a warning where it meets its pipe at a kink, and with a note when it has no stress factor.
#![cfg(not(swbpipe_replay))]
use open_pipe_stress_product_physics::{run_linear_static_preview_value_with_mode, PreviewSolverMode};
use serde_json::{json, Value};
use std::f64::consts::FRAC_PI_2;

const MODES: [PreviewSolverMode; 2] = [PreviewSolverMode::SparseInteractive, PreviewSolverMode::DenseScrutiny];
const RADIUS: f64 = 0.5;

fn qv(value: f64, unit: &str) -> Value {
    json!({"value": value, "unit": unit})
}
fn pipe(id: &str, from: &str, to: &str, y: [f64; 3]) -> Value {
    json!({"id": id, "from": from, "to": to, "material": "steel", "y_reference": {"x": y[0], "y": y[1], "z": y[2]}, "provenance": "invented",
        "section": {"outside_diameter": qv(0.1683, "m"), "wall_thickness": qv(0.00711, "m")}})
}
fn bend(id: &str, pipe: &str, node: &str) -> Value {
    json!({"id": id, "label": id, "kind": "bend", "node": node, "provenance": "invented",
        "geometry": {"bend_pipe_ref": pipe, "bend_radius": qv(RADIUS, "m"), "bend_angle": qv(FRAC_PI_2, "rad"),
            "bend_plane_orientation": "global_xy", "bend_geometry_source_reference": "invented"},
        "modifiers": {"flexibility_factor_user_value": qv(3.0, "none"), "source_reference": "invented"},
        "mechanics_interface": {"solver_consumption": "curved_bend_macro_element", "rule_check_consumption": "user_rule_pack_inputs_only"}})
}
fn line(nodes: &[(&str, [f64; 3])], pipes: Vec<Value>, anchors: &[&str], components: Vec<Value>, loaded: &str) -> Value {
    let nodes: Vec<Value> = nodes.iter().map(|(id, p)| json!({"id": id, "position": {"x": p[0], "y": p[1], "z": p[2]}, "provenance": "invented"})).collect();
    let supports: Vec<Value> = anchors.iter().map(|n| json!({"id": format!("anchor-{n}"), "node": n, "family": "anchor",
        "restraints": ["UX", "UY", "UZ", "RX", "RY", "RZ"], "provenance": "invented"})).collect();
    json!({"materials": [], "model": {"schema_version": "0.9.0", "document_kind": "openpipestress.product_preview.model",
        "project": {"id": "bends", "units": {"length": "m", "force": "N", "angle": "rad", "pressure": "Pa", "stress": "Pa", "temperature": "degC"}},
        "analysis_status": {"mechanics": "not_run", "rule_check": "not_run", "professional_acceptance": "not_requested"},
        "nodes": nodes, "pipe_segments": pipes, "supports": supports, "components": components, "combinations": [],
        "materials": [{"id": "steel", "elastic_modulus": qv(2.0e11, "Pa"), "shear_modulus": qv(2.0e11 / 2.6, "Pa"), "provenance": "invented"}],
        "load_cases": [{"id": "weight", "provenance": "invented", "primitive_loads": [{"id": "load", "category": "concentrated_force",
            "target": {"type": "node", "node": loaded}, "direction": "global_z", "magnitude": qv(-1000.0, "N"), "dimension": "force", "provenance": "invented"}]}]}})
}
fn one_bend(offset: f64) -> Value {
    line(&[("A", [0.0, offset, 0.0]), ("T1", [4.5, 0.0, 0.0]), ("T2", [5.0, 0.5, 0.0]), ("B", [5.0, 6.0, 0.0])],
        vec![pipe("A-T1", "A", "T1", [offset, 4.5, 0.0]), pipe("T1-T2", "T1", "T2", [1.0, -1.0, 0.0]), pipe("T2-B", "T2", "B", [1.0, 0.0, 0.0])],
        &["A", "B"], vec![bend("bend", "T1-T2", "T2")], "T2")
}
fn with_contract(mut wire: Value) -> Value {
    let model = &mut wire["model"];
    model["pressure_contract"] = json!({"version": "3.0.0", "mode": "exact_pressure_v3", "shear_model": "euler_bernoulli"});
    model["load_cases"][0]["pressure_regions"] = json!([]);
    model["materials"] = json!([{"id": "steel", "constitutive_basis": "homogeneous_isotropic_E_nu_v1", "elastic_modulus": qv(2.0e11, "Pa"), "poisson_ratio": qv(0.3, "1"), "provenance": "invented"}]);
    for pipe in model["pipe_segments"].as_array_mut().unwrap() {
        pipe["section"]["mill_tolerance"] = qv(0.0, "m");
        pipe["section"]["corrosion_allowance"] = qv(0.0, "m");
    }
    wire
}

fn check(what: &str, wire: &Value, expected: &[([&str; 4], f64)]) {
    for mode in MODES {
        let out = serde_json::to_value(run_linear_static_preview_value_with_mode(wire.clone(), mode).unwrap()).unwrap();
        assert_eq!(out["status"]["mechanics"], "MECHANICS_SOLVED", "{what} {mode:?}: {}", out["diagnostics"]);
        let found: Vec<&Value> = out["diagnostics"].as_array().unwrap().iter().filter(|d| d["code"] == "CURVED_BEND_TANGENT_DISCONTINUITY").collect();
        assert_eq!(found.len(), expected.len(), "{what} {mode:?}: {found:#?}");
        for (names, degrees) in expected {
            let warning = found.iter().find(|w| w["affected_refs"] == json!(names)).unwrap_or_else(|| panic!("{what} {mode:?}: no warning for {names:?} in {found:#?}"));
            assert_eq!(warning["severity"], "warning");
            let message = warning["message"].as_str().unwrap();
            assert!(message.starts_with(&format!("bend {} does not meet {} in line at {}:", names[0], names[3], names[2])), "{message}");
            let stated: f64 = message.split(" rad (").nth(1).unwrap().split(' ').next().unwrap().parse().unwrap();
            assert!((stated - degrees).abs() < 1.0e-6, "{what} {mode:?}: {stated} and not {degrees}");
        }
    }
}

#[test]
fn a_bend_out_of_line_with_its_pipe_is_named_with_or_without_a_contract() {
    let kink = (1.0_f64 / 4.5).atan().to_degrees();
    for (what, form) in [("no contract", (|w| w) as fn(Value) -> Value), ("contract", with_contract)] {
        check(&format!("in line, {what}"), &form(one_bend(0.0)), &[]);
        check(&format!("kinked, {what}"), &form(one_bend(1.0)), &[(["bend", "T1-T2", "T1", "A-T1"], kink)]);
    }
}

#[test]
fn a_bend_turned_out_of_its_plane_is_named_at_both_ends() {
    let mut wire = one_bend(0.0);
    // Why: The bend then stands upright on its chord, and each tangent is 60 degrees from its pipe.
    wire["model"]["pipe_segments"][1]["y_reference"] = json!({"x": 0.0, "y": 0.0, "z": 1.0});
    check("upright", &wire, &[(["bend", "T1-T2", "T1", "A-T1"], 60.0), (["bend", "T1-T2", "T2", "T2-B"], 60.0)]);
}

#[test]
fn the_limit_is_the_one_used_when_a_bend_is_drawn() {
    check("0.0009 rad", &one_bend(4.5 * 0.0009_f64.tan()), &[]);
    check("0.0011 rad", &one_bend(4.5 * 0.0011_f64.tan()), &[(["bend", "T1-T2", "T1", "A-T1"], 0.0011_f64.to_degrees())]);
}

#[test]
fn a_bend_at_a_tee_is_judged_by_the_pipe_it_continues() {
    let tee = |extra: [f64; 3], y: [f64; 3], offset: f64| {
        let mut wire = one_bend(offset);
        let model = &mut wire["model"];
        model["nodes"].as_array_mut().unwrap().push(json!({"id": "C", "position": {"x": extra[0], "y": extra[1], "z": extra[2]}, "provenance": "invented"}));
        model["pipe_segments"].as_array_mut().unwrap().push(pipe("T1-C", "T1", "C", y));
        let anchor = model["supports"][0].clone();
        model["supports"].as_array_mut().unwrap().push(anchor);
        model["supports"][2]["id"] = json!("anchor-C");
        model["supports"][2]["node"] = json!("C");
        wire
    };
    check("the bend continues the run", &tee([4.5, 0.0, 2.0], [0.0, 1.0, 0.0], 0.0), &[]);
    let kink = (1.0_f64 / 4.5).atan().to_degrees();
    check("the run is kinked at the tee", &tee([4.5, 0.0, 2.0], [0.0, 1.0, 0.0], 1.0), &[(["bend", "T1-T2", "T1", "A-T1"], kink)]);
    // Why: A now lies square to the bend, so A-T1-C is the run and the bend is the branch.
    let mut branch = tee([4.5, 0.0, 2.0], [0.0, 1.0, 0.0], 0.0);
    branch["model"]["nodes"][0]["position"] = json!({"x": 4.5, "y": 0.0, "z": -3.0});
    check("the bend is the branch", &branch, &[]);
}

#[test]
fn two_bends_in_a_row_are_judged_by_their_tangents_and_named_once() {
    let pair = |b: [f64; 3], y: [f64; 3]| {
        line(&[("A", [0.0; 3]), ("T1", [4.5, 0.0, 0.0]), ("T2", [5.0, 0.5, 0.0]), ("T3", b), ("B", [b[0] + if y[0] < 0.0 { 3.0 } else { -3.0 }, b[1], b[2]])],
            vec![pipe("A-T1", "A", "T1", [0.0, 1.0, 0.0]), pipe("T1-T2", "T1", "T2", [1.0, -1.0, 0.0]), pipe("T2-T3", "T2", "T3", y), pipe("T3-B", "T3", "B", [0.0, 1.0, 0.0])],
            &["A", "B"], vec![bend("first", "T1-T2", "T2"), bend("second", "T2-T3", "T3")], "T2")
    };
    check("an S", &pair([5.5, 1.0, 0.0], [-1.0, 1.0, 0.0]), &[]);
    let mut broken = pair([5.5, 1.0, 0.0], [-1.0, 1.0, 0.0]);
    // Why: Turned over, the second bend leaves T2 along X while the first arrives along Y, and meets its pipe at 90 degrees.
    broken["model"]["pipe_segments"][2]["y_reference"] = json!({"x": 1.0, "y": -1.0, "z": 0.0});
    check("the second bend turned over", &broken, &[(["first", "T1-T2", "T2", "T2-T3"], 90.0), (["second", "T2-T3", "T3", "T3-B"], 90.0)]);
}

fn beside(offset: Option<f64>) -> Value {
    let mut reducer = json!({"id": "reducer", "label": "reducer", "kind": "reducer", "node": "T2", "provenance": "invented",
        "geometry": {"rigid_pipe_ref": "body"}, "mechanics_interface": {"solver_consumption": "mechanics_geometry_only", "rule_check_consumption": "user_rule_pack_inputs_only"}});
    if let Some(offset) = offset {
        reducer["geometry"]["eccentric_offset"] = json!({"x": offset, "y": 0.0, "z": 0.0, "unit": "m"});
    }
    line(&[("A", [0.0; 3]), ("T1", [4.5, 0.0, 0.0]), ("T2", [5.0, 0.5, 0.0]), ("R", [5.025, 0.7, 0.0]), ("B", [5.025, 6.0, 0.0])],
        vec![pipe("A-T1", "A", "T1", [0.0, 1.0, 0.0]), pipe("T1-T2", "T1", "T2", [1.0, -1.0, 0.0]), pipe("body", "T2", "R", [1.0, 0.0, 0.0]), pipe("R-B", "R", "B", [1.0, 0.0, 0.0])],
        &["A", "B"], vec![bend("bend", "T1-T2", "T2"), reducer], "R")
}

#[test]
fn an_eccentric_reducer_beside_a_bend_is_not_a_kink() {
    check("the slant is the entered offset", &beside(Some(0.025)), &[]);
    check("no offset is entered", &beside(None), &[(["bend", "T1-T2", "T2", "body"], (0.025_f64 / 0.2).atan().to_degrees())]);
}

#[test]
fn a_bend_on_a_straight_chord_is_named_when_it_has_no_usable_stress_factor() {
    let form = |consumption: &str, factor: Option<f64>| {
        let mut wire = one_bend(0.0);
        let bend = &mut wire["model"]["components"][0];
        bend["mechanics_interface"]["solver_consumption"] = json!(consumption);
        if let Some(factor) = factor {
            bend["modifiers"]["sif_user_value"] = qv(factor, "none");
        }
        wire
    };
    let chord = "mechanics_geometry_only";
    for (consumption, factor, stated, stresses) in [
        (chord, None, Some("bend bend has no stress intensification factor. "), 0),
        (chord, Some(0.0), Some("bend bend has a stress intensification factor of 0, which is not above zero and is not used. "), 0),
        (chord, Some(-1.5), Some("bend bend has a stress intensification factor of -1.5, which is not above zero and is not used. "), 0),
        (chord, Some(1.5), None, 2),
        // Why: A curved bend takes a pair of factors, and another warning asks for it.
        ("curved_bend_macro_element", None, None, 0),
    ] {
        for wire in [form(consumption, factor), with_contract(form(consumption, factor))] {
            for mode in MODES {
                let out = serde_json::to_value(run_linear_static_preview_value_with_mode(wire.clone(), mode).unwrap()).unwrap();
                assert_eq!(out["status"]["mechanics"], "MECHANICS_SOLVED", "{consumption} {factor:?} {mode:?}: {}", out["diagnostics"]);
                let found: Vec<&Value> = out["diagnostics"].as_array().unwrap().iter().filter(|d| d["code"] == "COMPONENT_INTENSIFICATION_SIF_NOT_SUPPLIED").collect();
                assert_eq!(found.len(), usize::from(stated.is_some()), "{consumption} {factor:?} {mode:?}: {found:#?}");
                if let Some(text) = stated {
                    assert_eq!((&found[0]["severity"], &found[0]["affected_refs"]), (&json!("info"), &json!(["bend"])));
                    assert!(found[0]["message"].as_str().unwrap().starts_with(text), "{}", found[0]["message"]);
                }
                let intensified = out["results"].as_array().unwrap().iter()
                    .filter(|r| r["kind"] == "component_equal_factor_intensified_bending_stress_v1" && r["id"].as_str().unwrap().ends_with("nominal-section")).count();
                assert_eq!(intensified, stresses, "{consumption} {factor:?} {mode:?}");
            }
        }
    }
}

#[test]
fn an_unread_offset_cannot_change_the_bend_warning() {
    for x in [5.025, 5.2] {
        let mut line = beside(None);
        line["model"]["nodes"][3]["position"]["x"] = json!(x);
        line["model"]["components"][1]["mechanics_interface"]["solver_consumption"] = json!("not_solver_consumed");
        for plain in [line.clone(), with_contract(line)] {
            check("body direction", &plain, &[(["bend", "T1-T2", "T2", "body"], ((x - 5.0_f64) / 0.2).atan().to_degrees())]);
            for mode in MODES {
                let solve = |wire| serde_json::to_value(run_linear_static_preview_value_with_mode(wire, mode).unwrap()).unwrap();
                let expected = solve(plain.clone());
                for offset in [0.025, 0.5] {
                    let mut marked = plain.clone();
                    marked["model"]["components"][1]["geometry"]["eccentric_offset"] = json!({"x": offset, "y": 0.0, "z": 0.0, "unit": "m"});
                    assert!(solve(marked) == expected, "unread {offset} changed the reply at {x} in {mode:?}");
                }
            }
        }
    }
}

#[test]
fn consumed_reducer_offsets_still_require_agreement() {
    for form in [(|w| w) as fn(Value) -> Value, with_contract] {
        check("realized", &form(beside(Some(0.025))), &[]);
        for mode in MODES {
            let out = serde_json::to_value(run_linear_static_preview_value_with_mode(form(beside(Some(0.5))), mode).unwrap()).unwrap();
            assert!(out["diagnostics"].as_array().unwrap().iter().any(|d| d["code"] == "RIGID_COMPONENT_ECCENTRIC_OFFSET_MISMATCH"), "{}", out["diagnostics"]);
        }
    }
}

#[test]
fn typed_nonfinite_factors_are_not_reported_as_finite_values() {
    use open_pipe_stress_product_physics::{LinearStaticPreviewRequest, run_linear_static_preview_with_mode};
    let mut wire = one_bend(0.0);
    wire["model"]["components"][0]["mechanics_interface"]["solver_consumption"] = json!("mechanics_geometry_only");
    wire["model"]["components"][0]["modifiers"]["sif_user_value"] = qv(1.5, "none");
    for input in [wire.clone(), with_contract(wire)] {
        for factor in [f64::INFINITY, f64::NEG_INFINITY, f64::NAN] {
            let mut request: LinearStaticPreviewRequest = serde_json::from_value(input.clone()).unwrap();
            request.model.components[0].modifiers.as_mut().unwrap().sif_user_value.as_mut().unwrap().value = factor;
            for mode in MODES {
                let out = run_linear_static_preview_with_mode(request.clone(), mode);
                let note = out.diagnostics.iter().find(|d| d.code == "COMPONENT_INTENSIFICATION_SIF_NOT_SUPPLIED").unwrap();
                assert!(note.message.starts_with("bend bend has a non-finite stress intensification factor, which is not used."), "{}", note.message);
                assert!(!out.results.iter().any(|r| r.kind == "component_equal_factor_intensified_bending_stress_v1"));
            }
        }
    }
}

fn tee_mapping(header: &str, side: &str) -> Value {
    json!({"id":"tee", "kind":"tee", "node":"T1", "provenance":"invented",
        "geometry":{"branch_header_pipe_ref":header,"branch_branch_pipe_ref":side,
            "branch_run_size":qv(0.1683,"m"),"branch_header_size":qv(0.1683,"m"),
            "branch_connection_angle":qv(FRAC_PI_2,"rad"),"branch_connection_type":"tee",
            "branch_reinforcement_reference":"invented","branch_geometry_source_reference":"invented"},
        "modifiers":{"branch_header_sif_user_value":qv(1.5,"none"),"branch_branch_sif_user_value":qv(1.6,"none"),
            "flexibility_factor_user_value":qv(1.0,"none"),"source_reference":"invented"},
        "mechanics_interface":{"solver_consumption":"mechanics_geometry_only","rule_check_consumption":"user_rule_pack_inputs_only"}})
}

#[test]
fn a_kink_in_the_header_does_not_turn_a_side_branch_into_a_run() {
    let mut wire = one_bend(0.0);
    let m = &mut wire["model"];
    m["nodes"][0]["position"] = json!({"x":4.5,"y":3.0*0.002_f64.tan(),"z":-3.0});
    m["nodes"].as_array_mut().unwrap().push(json!({"id":"C","position":{"x":4.5,"y":0.0,"z":2.0},"provenance":"invented"}));
    m["pipe_segments"].as_array_mut().unwrap().push(pipe("T1-C","T1","C",[0.0,1.0,0.0]));
    let mut anchor=m["supports"][0].clone();
    anchor["id"]=json!("anchor-C");
    anchor["node"]=json!("C");
    m["supports"].as_array_mut().unwrap().push(anchor);
    for form in [(|w| w) as fn(Value) -> Value, with_contract] {
        let mut declared = form(wire.clone());
        declared["model"]["components"].as_array_mut().unwrap().push(tee_mapping("A-T1","T1-T2"));
        check("mapped branch", &declared, &[]);
        check("unmarked branch", &form(wire.clone()), &[]);
        let mut ambiguous = form(wire.clone());
        ambiguous["model"]["nodes"][0]["position"] = json!({"x":4.5,"y":3.0,"z":0.0});
        ambiguous["model"]["pipe_segments"][0]["y_reference"] = json!({"x":1.0,"y":0.0,"z":0.0});
        check("three mutually perpendicular legs", &ambiguous, &[]);
        // Why: The declared side now leaves a kink in the run even though the other pair is straighter.
        declared["model"]["components"][1] = tee_mapping("A-T1","T1-C");
        check("mapped run", &declared, &[(["bend","T1-T2","T1","A-T1"], 90.0)]);
        declared["model"]["components"][1]["mechanics_interface"]["solver_consumption"] = json!("not_solver_consumed");
        check("ignored mapping", &declared, &[]);
        declared["model"]["components"][1] = tee_mapping("T2-B","T1-C");
        check("nonincident header", &declared, &[]);
    }
}
