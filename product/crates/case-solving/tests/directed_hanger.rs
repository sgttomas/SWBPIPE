//! A hanger whose record carries a direction (DEL-04-03 REQ-014, DEL-04-11 REQ-014),
//! against the frozen independent reference
//! `validation/references/hanger_sizing/preload_directed.json` (D-A; generator
//! `generate_preload_directed.py`, standard library only, imports no product code).
//! Nothing here derives an expectation from product code.
//!
//! n, the unit vector of the record's direction, is the direction in which the hanger
//! pushes the pipe. A variable spring hanger is a spring of rate k along n plus its cold
//! load F_cold n on the pipe at its node, in every case; its published force is
//! F_cold - k n.(u - g), acting along n. A constant-effort hanger is its force F n with
//! no stiffness. The four reference cases: (a) DA-INCLINED, a spring hanger along
//! (1, 0, 1)/sqrt(2); (b) DA-DOWN, an axis-aligned spring hanger whose direction is
//! {0, 0, -1}; (c) DA-CE, a constant-effort hanger along (3, 0, 4)/5; (d) DA-ACROSS, (a)'s
//! hanger loaded only across n. Each is authored as a one-case document from the
//! reference's own inputs and solved on the pressure-free route in both modes, and (b)
//! also on the exact route, where an axis-aligned direction of either sign is built.
//! Compared, at 1e-9 relative with a 1e-12 absolute floor (the hanger-sizing reference
//! tests' tolerance): every node's UX and UZ, the hanger's published force by component
//! (Fx, Fy, Fz), its along-direction row where the record is skewed, its applied force,
//! and the published forces of S-1 and S-5 (Fz) and G-1 (Fx).
//!
//! An inclined (skewed) hanger has the reach of every skewed restraint: it is refused on
//! a document with a pressure contract, in a model with a nonlinear support, and under
//! force scaling, by the existing skew codes, shown here by code.
//!
//! A mismatch is the product's to fix; the reference is never altered and the tolerance
//! never loosened.

use open_pipe_stress_product_physics::{result_export::reader_verdict, run_linear_static_preview_value_with_mode, PreviewSolverMode, MODEL_SCHEMA_VERSION};
use serde_json::{json, Value};
use sha2::{Digest, Sha256};

#[path = "common/spring_preload_model.rs"]
mod model;
use model::*;

const MODES: [PreviewSolverMode; 2] = [PreviewSolverMode::SparseInteractive, PreviewSolverMode::DenseScrutiny];
const DIRECTED: &str = include_str!("../../../reference/validation/references/hanger_sizing/preload_directed.json");
const SUMS: &str = include_str!("../../../reference/validation/references/hanger_sizing/SHA256SUMS");
const CASES: [&str; 4] = ["DA-INCLINED", "DA-DOWN", "DA-CE", "DA-ACROSS"];

fn solve(document: &Value, mode: PreviewSolverMode) -> Value {
    serde_json::to_value(run_linear_static_preview_value_with_mode(document.clone(), mode).expect("the entry accepts the document")).unwrap()
}

fn directed() -> Value {
    serde_json::from_str(DIRECTED).unwrap()
}

fn case(reference: &Value, id: &str) -> Value {
    reference["cases"].as_array().unwrap().iter().find(|c| c["id"] == id).unwrap_or_else(|| panic!("no case {id}")).clone()
}

/// The hanger record the case states, at N3, with its authored direction.
fn hanger(case: &Value) -> Value {
    let h = &case["hanger"];
    let refs = |mut record: Value| {
        record["hanger"]["source_reference"] = json!("invented directed hanger reference");
        record["hanger"]["manufacturer_reference"] = json!("invented_no_catalog");
        record["hanger"]["load_side_review_reference"] = json!("invented_review");
        record["direction"] = h["authored_direction"].clone();
        record["provenance"] = json!(PROV);
        record
    };
    match h["kind"].as_str().unwrap() {
        "variable_spring_hanger" => {
            let k = h["stiffness_n_per_m"].as_f64().unwrap();
            let cold = h["cold_load_n"].as_f64().unwrap();
            refs(json!({"id": "H-3", "node": "N3", "family": "variable_spring_hanger", "restraints": ["UZ"],
                "hanger": {"hanger_type": "variable_spring_hanger", "stiffness": {"dof": "UZ", "value": q(k, "N/m")},
                    "installed_load": q(cold, "N"), "cold_load": q(cold, "N"), "hot_load": q(cold, "N"),
                    "travel_range": q(0.05, "m")}}))
        }
        "constant_effort_support" => {
            let force = h["constant_load_n"].as_f64().unwrap();
            refs(json!({"id": "H-3", "node": "N3", "family": "constant_effort_support", "restraints": ["UZ"],
                "hanger": {"hanger_type": "constant_effort_support", "constant_load": q(force, "N"), "travel_range": q(0.05, "m")}}))
        }
        other => panic!("hanger kind {other}"),
    }
}

/// The case's one-case document on `route`: P-A's span and section (the preload
/// reference's PA-EMPTY, which carries no load of its own), SH-3 replaced by the case's
/// hanger H-3, and the case's stored loads as nodal forces along global X or Z.
fn case_document(case: &Value, route: Route) -> Value {
    let mut document = document("PA-EMPTY", route, MODEL_SCHEMA_VERSION);
    let m = &mut document["model"];
    let supports = m["supports"].as_array_mut().unwrap();
    supports.retain(|s| s["id"] != "SH-3");
    supports.push(hanger(case));
    let loads: Vec<Value> = case["loads"].as_array().unwrap().iter().map(|l| {
        let axis = match l["direction"].as_str().unwrap() { "+X" => "global_x", "+Z" => "global_z", other => panic!("{other}") };
        json!({"id": l["id"], "category": "concentrated_force", "target": {"type": "node", "node": l["node"]},
            "direction": axis, "magnitude": q(l["value_n"].as_f64().unwrap(), "N"), "dimension": "force", "provenance": PROV})
    }).collect();
    m["load_cases"][0]["primitive_loads"] = Value::Array(loads);
    document
}

fn solved(document: &Value, mode: PreviewSolverMode, what: &str) -> Value {
    let envelope = solve(document, mode);
    assert_eq!(envelope["status"]["mechanics"], "MECHANICS_SOLVED", "{what}: {:#?}", envelope["diagnostics"]);
    assert!(!envelope["diagnostics"].as_array().unwrap().iter().any(|d| d["severity"] == "blocking"), "{what}");
    envelope
}

/// The one published row of `kind` for `entity` (component `component` when given), in N or m.
fn value(envelope: &Value, kind: &str, entity: &str, component: Option<&str>) -> f64 {
    let found = rows(envelope, kind, entity, component);
    assert_eq!(found.len(), 1, "{kind} {entity} {component:?}: {} rows", found.len());
    let scale = match found[0]["unit"].as_str().unwrap() { "m" | "N" => 1.0, "mm" => 1e-3, "kN" => 1e3, other => panic!("unit {other}") };
    found[0]["value"].as_f64().unwrap() * scale
}

fn compare(envelope: &Value, case: &Value, what: &str) {
    let expected = &case["expected"];
    for (node, u) in expected["u_nodes_m"].as_object().unwrap() {
        assert_close(value(envelope, "global_nodal_displacement_x", node, None), u["ux"].as_f64().unwrap(), &format!("{what} ux {node}"));
        assert_close(value(envelope, "global_nodal_displacement_z", node, None), u["uz"].as_f64().unwrap(), &format!("{what} uz {node}"));
    }
    for (component, force) in expected["hanger_force_components_n"].as_object().unwrap() {
        let observed = value(envelope, "support_reaction_component_v2", "H-3", Some(component));
        assert_close(observed, force.as_f64().unwrap(), &format!("{what} H-3 {component}"));
    }
    for (support, components) in expected["support_force_n"].as_object().unwrap() {
        for (component, force) in components.as_object().unwrap() {
            let observed = value(envelope, "support_reaction_component_v2", support, Some(component));
            assert_close(observed, force.as_f64().unwrap(), &format!("{what} {support} {component}"));
        }
    }
    let applied_kind = match case["hanger"]["kind"].as_str().unwrap() {
        "variable_spring_hanger" => APPLIED,
        _ => "constant_effort_support_applied_load",
    };
    assert_close(value(envelope, applied_kind, "H-3", None), expected["applied_force_along_n_n"].as_f64().unwrap(), &format!("{what} applied"));
    // A skewed record publishes its force along n as its along-direction row: an inclined
    // variable spring hanger its spring force, an inclined constant-effort hanger its constant
    // force (it never enters the basis, but the model-bound reader requires the row of every
    // skewed record that publishes component rows). The value is the frozen reference's
    // `hanger_force_along_n_n` for the case.
    let along = rows(envelope, "support_reaction_along_direction_v1", "H-3", None);
    let skewed = case["hanger"]["unit_direction"].as_array().unwrap().iter().filter(|c| c.as_f64().unwrap() != 0.0).count() > 1;
    if skewed {
        assert_eq!(along.len(), 1, "{what} along-direction row");
        assert_close(along[0]["value"].as_f64().unwrap(), expected["hanger_force_along_n_n"].as_f64().unwrap(), &format!("{what} along"));
    } else {
        assert!(along.is_empty(), "{what}: no along-direction row");
    }
}

#[test]
fn the_reference_is_the_frozen_bytes() {
    let digest: String = Sha256::digest(DIRECTED.as_bytes()).iter().map(|b| format!("{b:02x}")).collect();
    let line = SUMS.lines().find(|l| l.ends_with("  preload_directed.json")).expect("SHA256SUMS lists preload_directed.json");
    assert_eq!(&line[..64], digest);
}

/// Cases (a) to (d) on the pressure-free route, both modes.
#[cfg(swbpipe_replay)]
#[test]
fn every_directed_case_agrees_with_the_reference_on_the_pressure_free_route() {
    let reference = directed();
    for id in CASES {
        let case = case(&reference, id);
        for mode in MODES {
            let what = format!("{id} PF {mode:?}");
            let envelope = solved(&case_document(&case, Route::PressureFree), mode, &what);
            compare(&envelope, &case, &what);
        }
    }
}

/// Case (b), an axis-aligned hanger pushing along -Z, on the exact route, both modes.
#[test]
fn the_axis_aligned_hanger_pushing_along_minus_z_agrees_on_the_exact_route() {
    let reference = directed();
    let case = case(&reference, "DA-DOWN");
    for mode in MODES {
        let what = format!("DA-DOWN EX {mode:?}");
        let envelope = solved(&case_document(&case, Route::Exact), mode, &what);
        compare(&envelope, &case, &what);
    }
}

/// The document is refused by `code`, naming the case or H-3, with no published row.
fn refused_by(document: &Value, code: &str, what: &str) {
    for mode in MODES {
        let envelope = solve(document, mode);
        let what = format!("{what} {mode:?}");
        assert_ne!(envelope["status"]["mechanics"], "MECHANICS_SOLVED", "{what}");
        assert_eq!(envelope["results"].as_array().map(Vec::len), Some(0), "{what}");
        let codes: Vec<&Value> = envelope["diagnostics"].as_array().unwrap().iter().filter(|d| d["severity"] == "blocking").map(|d| &d["code"]).collect();
        assert!(codes.contains(&&json!(code)), "{what}: {codes:?}");
    }
}

/// An inclined hanger has the reach of every skewed restraint (DEL-04-03 skew-restraints
/// §2.2): refused on a document with a pressure contract, in a model with a nonlinear
/// support, and under force scaling, by the existing skew codes.
#[test]
fn an_inclined_hanger_is_refused_where_every_skewed_restraint_is() {
    let reference = directed();
    let inclined = case(&reference, "DA-INCLINED");
    refused_by(&case_document(&inclined, Route::Exact), "SUPPORT_DIRECTION_SKEW_EXACT_UNSUPPORTED", "inclined, exact route");
    #[cfg(swbpipe_replay)]
    inclined_hanger_preview_refusals(inclined);
}

#[cfg(swbpipe_replay)]
fn inclined_hanger_preview_refusals(inclined: Value) {
    let mut nonlinear = case_document(&inclined, Route::PressureFree);
    nonlinear["model"]["supports"].as_array_mut().unwrap().push(json!({"id": "NL-2", "node": "N2", "family": "nonlinear",
        "restraints": [], "nonlinear": {"behavior": "one_way", "dof": "UZ"}, "provenance": PROV}));
    refused_by(&nonlinear, "SUPPORT_DIRECTION_SKEW_NONLINEAR_MODEL_UNSUPPORTED", "inclined, nonlinear model");
    // A cold load of 1e-307 N, with no other load: the ordinary formation leaves the
    // binary64 range, and force scaling is not built for skewed restraints.
    let mut scaled = case_document(&inclined, Route::PressureFree);
    scaled["model"]["load_cases"][0]["primitive_loads"] = json!([]);
    let h3 = scaled["model"]["supports"].as_array_mut().unwrap().iter_mut().find(|s| s["id"] == "H-3").unwrap();
    for field in ["installed_load", "cold_load", "hot_load"] {
        h3["hanger"][field] = q(1.0e-307, "N");
    }
    refused_by(&scaled, "SUPPORT_DIRECTION_SKEW_FORCE_SCALED_UNSUPPORTED", "inclined, force scaled");
}

/// An inclined constant-effort hanger (DA-CE, along (3, 0, 4)/5) is a skewed record and is
/// refused where every skewed restraint is, by the same codes as an inclined spring hanger.
#[test]
fn an_inclined_constant_effort_hanger_is_refused_where_every_skewed_restraint_is() {
    let reference = directed();
    let inclined = case(&reference, "DA-CE");
    refused_by(&case_document(&inclined, Route::Exact), "SUPPORT_DIRECTION_SKEW_EXACT_UNSUPPORTED", "inclined constant effort, exact route");
    #[cfg(swbpipe_replay)]
    inclined_constant_effort_preview_refusals(inclined);
}

#[cfg(swbpipe_replay)]
fn inclined_constant_effort_preview_refusals(inclined: Value) {
    let mut nonlinear = case_document(&inclined, Route::PressureFree);
    nonlinear["model"]["supports"].as_array_mut().unwrap().push(json!({"id": "NL-2", "node": "N2", "family": "nonlinear",
        "restraints": [], "nonlinear": {"behavior": "one_way", "dof": "UZ"}, "provenance": PROV}));
    refused_by(&nonlinear, "SUPPORT_DIRECTION_SKEW_NONLINEAR_MODEL_UNSUPPORTED", "inclined constant effort, nonlinear model");
    // A force of 1e-307 N, with no other load: the ordinary formation leaves the binary64 range.
    let mut scaled = case_document(&inclined, Route::PressureFree);
    scaled["model"]["load_cases"][0]["primitive_loads"] = json!([]);
    let h3 = scaled["model"]["supports"].as_array_mut().unwrap().iter_mut().find(|s| s["id"] == "H-3").unwrap();
    h3["hanger"]["constant_load"] = q(1.0e-307, "N");
    refused_by(&scaled, "SUPPORT_DIRECTION_SKEW_FORCE_SCALED_UNSUPPORTED", "inclined constant effort, force scaled");
}

/// A two-node cantilever whose one case's only load is 1e-307 N at its tip B, so that the
/// ordinary formation leaves the binary64 range and force scaling is reached, with one
/// record `extra` beside the anchor at A.
fn tiny_model(extra: Value) -> Value {
    json!({"model": {"schema_version": MODEL_SCHEMA_VERSION, "document_kind": "openpipestress.product_preview.model",
        "project": {"id": "invented:skew-force-scaled", "units": {"length": "m", "force": "N", "angle": "rad",
            "pressure": "Pa", "stress": "Pa", "temperature": "degC"}},
        "analysis_status": {"mechanics": "ready_for_preview_diagnostics",
            "rule_check": "not_performed_user_rule_inputs_missing", "professional_acceptance": "not_provided"},
        "nodes": [{"id": "A", "position": {"x": 0.0, "y": 0.0, "z": 0.0}, "provenance": PROV},
                  {"id": "B", "position": {"x": 4.0, "y": 0.0, "z": 0.0}, "provenance": PROV}],
        "pipe_segments": [{"id": "pipe:AB", "from": "A", "to": "B",
            "section": {"outside_diameter": q(0.206, "m"), "wall_thickness": q(0.011, "m")},
            "material": "material:p", "y_reference": {"x": 0.0, "y": 0.0, "z": 1.0}, "provenance": PROV}],
        "supports": [
            {"id": "anchor_A", "node": "A", "family": "anchor", "restraints": ["UX", "UY", "UZ", "RX", "RY", "RZ"], "provenance": PROV},
            extra],
        "components": [],
        "materials": [{"id": "material:p", "elastic_modulus": q(171_798_691_840.0, "Pa"),
            "shear_modulus": q(68_719_476_736.0, "Pa"), "provenance": PROV}],
        "load_cases": [{"id": "case:tiny", "primitive_loads": [{"id": "load:y", "category": "concentrated_force",
            "target": {"type": "node", "node": "B"}, "direction": "global_y", "magnitude": q(-1.0e-307, "N"),
            "dimension": "force", "provenance": PROV}], "provenance": PROV}],
        "combinations": []}, "materials": []})
}

/// A constant-effort hanger record with a skewed direction at `node`, on `family`.
fn skewed_constant_effort(node: &str, family: &str) -> Value {
    json!({"id": "ce", "node": node, "family": family, "restraints": ["UZ"], "direction": {"x": 1.0, "y": 0.0, "z": 1.0},
        "hanger": {"hanger_type": "constant_effort_support", "constant_load": q(500.0, "N"), "travel_range": q(0.05, "m"),
            "source_reference": "invented"}, "provenance": PROV})
}

/// The control: a skewed line_stop with no hanger, under force scaling, keeps its code and
/// its rows (none) from before the gate moved to the record (the parent deada86023): it is
/// in the basis, and the record gate holds for it as the basis gate did.
#[cfg(swbpipe_replay)]
#[test]
fn a_skewed_line_stop_under_force_scaling_keeps_its_refusal() {
    let stop = json!({"id": "stop_B", "node": "B", "family": "line_stop", "restraints": ["UY"],
        "direction": {"x": 3.0, "y": 4.0, "z": 0.0}, "provenance": PROV});
    refused_by(&tiny_model(stop), "SUPPORT_DIRECTION_SKEW_FORCE_SCALED_UNSUPPORTED", "skewed line_stop, force scaled");
}

/// The gate is main's basis membership (a skewed record at a model node), so a record a
/// user could enter on main keeps main's code: a skewed constant-effort hanger on the
/// line_stop family at a model node takes the skew code (it was a basis stop on main);
/// at an unknown node it was never in the basis and keeps the integrity code (a defect
/// left for later: its unknown node is not refused); on the spring family it is a family
/// conflict, before any solve.
#[cfg(swbpipe_replay)]
#[test]
fn force_scaling_refuses_a_skewed_record_at_a_model_node_as_main_did() {
    refused_by(&tiny_model(skewed_constant_effort("B", "line_stop")), "SUPPORT_DIRECTION_SKEW_FORCE_SCALED_UNSUPPORTED", "line_stop, known node");
    refused_by(&tiny_model(skewed_constant_effort("NOWHERE", "line_stop")), "NUMERICAL_INTEGRITY_UNRESOLVED", "line_stop, unknown node");
    for mode in MODES {
        let envelope = solve(&tiny_model(skewed_constant_effort("NOWHERE", "line_stop")), mode);
        assert!(!envelope["diagnostics"].as_array().unwrap().iter().any(|d| d["code"] == "SUPPORT_DIRECTION_SKEW_FORCE_SCALED_UNSUPPORTED"), "{mode:?}");
    }
    refused_by(&tiny_model(skewed_constant_effort("NOWHERE", "spring")), "SUPPORT_FAMILY_HANGER_CONFLICT", "spring, unknown node");
}

/// The control: P-A's hanger with no direction solves as the preload reference states,
/// on both routes and modes, byte for byte as before the direction was admitted.
#[test]
fn the_control_without_a_direction_solves_as_the_preload_reference_states() {
    let reference = reference();
    let (_, case) = model_of(&reference, "PA-WT");
    for route in ROUTES {
        for mode in MODES {
            let what = format!("control {route:?} {mode:?}");
            let envelope = solve(&document("PA-WT", route, MODEL_SCHEMA_VERSION), mode);
            assert_eq!(envelope["status"]["mechanics"], "MECHANICS_SOLVED", "{what}: {:#?}", envelope["diagnostics"]);
            compare_block(&envelope, &case["expected"], &what);
        }
    }
}

/// Case `id`'s document with its hanger's authored direction replaced by `direction`.
fn with_direction(case: &Value, direction: Value, route: Route) -> Value {
    let mut document = case_document(case, route);
    let h3 = document["model"]["supports"].as_array_mut().unwrap().iter_mut().find(|s| s["id"] == "H-3").unwrap();
    h3["direction"] = direction;
    document
}

/// The authored direction of `case` times `scale`, component by component.
fn scaled_direction(case: &Value, scale: f64) -> Value {
    let a = &case["hanger"]["authored_direction"];
    json!({"x": a["x"].as_f64().unwrap() * scale, "y": a["y"].as_f64().unwrap() * scale, "z": a["z"].as_f64().unwrap() * scale})
}

/// The rows of `scaled` are the rows of `unit`: the same ids, kinds, entities, bases and
/// metadata in the same order, and each value equal at the comparison's tolerance.
fn same_rows(unit: &Value, scaled: &Value, what: &str) {
    let (u, s) = (unit["results"].as_array().unwrap(), scaled["results"].as_array().unwrap());
    assert_eq!(u.len(), s.len(), "{what}: row count");
    for (a, b) in u.iter().zip(s) {
        for key in ["id", "kind", "entity_ref", "unit", "basis_ref", "metadata"] {
            assert_eq!(a[key], b[key], "{what}: {} {key}", a["id"]);
        }
        if let (Some(x), Some(y)) = (a["value"].as_f64(), b["value"].as_f64()) {
            assert_close(y, x, &format!("{what}: {}", a["id"]));
        }
    }
}

/// DEL-04-03 REQ-014: n does not depend on the scale of the authored direction. D-A's
/// (a) inclined spring hanger, (b) axis-aligned spring hanger pushing along -Z and (c)
/// inclined constant-effort hanger, authored at 1e-200 times the reference's direction
/// (where squaring the components underflows), give the rows of the reference's own
/// direction, in both modes, and agree with the reference; (b) also on the exact route.
/// The load acts along the line the stiffness is built along: (a)'s along-direction row
/// and N3's displacements, which follow both, are the reference's. (b) is also authored
/// as {0, 0, -5e-324}, a subnormal axis-aligned direction, which is exactly -Z.
#[test]
fn a_direction_at_any_scale_solves_as_its_unit_direction() {
    let reference = directed();
    for (id, routes) in [("DA-INCLINED", &[Route::PressureFree][..]), ("DA-DOWN", &ROUTES[..]), ("DA-CE", &[Route::PressureFree][..])] {
        let case = case(&reference, id);
        let mut directions = vec![("x1e-200", scaled_direction(&case, 1e-200))];
        if id == "DA-DOWN" {
            directions.push(("subnormal", json!({"x": 0.0, "y": 0.0, "z": -5e-324})));
        }
        for &route in routes {
            if !cfg!(swbpipe_replay) && matches!(route, Route::PressureFree) { continue; }
            for mode in MODES {
                let unit = solved(&case_document(&case, route), mode, &format!("{id} unit {route:?} {mode:?}"));
                for (label, direction) in &directions {
                    let what = format!("{id} {label} {route:?} {mode:?}");
                    let envelope = solved(&with_direction(&case, direction.clone(), route), mode, &what);
                    compare(&envelope, &case, &what);
                    same_rows(&unit, &envelope, &what);
                }
            }
        }
    }
}

/// DEL-04-03 REQ-014: a hanger's direction that is present but unusable is refused by name
/// with no rows, and never solved as if it had none: zero (`SUPPORT_DIRECTION_ZERO`), not
/// three finite numbers (`SUPPORT_DIRECTION_INVALID`; a JSON number cannot be non-finite,
/// so a non-number component stands for it), or with a subnormal canonical component
/// (`SUPPORT_DIRECTION_RANGE_UNSUPPORTED`; only an inclined direction can have one, as an
/// axis-aligned direction's canonical component is its axis). On each hanger of D-A, in
/// an axis-aligned and an inclined form where the form exists.
#[cfg(swbpipe_replay)]
#[test]
fn an_unusable_hanger_direction_is_refused_by_name() {
    let reference = directed();
    for id in ["DA-INCLINED", "DA-DOWN", "DA-CE"] {
        let case = case(&reference, id);
        for (label, direction, code) in [
            ("zero", json!({"x": 0.0, "y": 0.0, "z": 0.0}), "SUPPORT_DIRECTION_ZERO"),
            ("axis-aligned, not a number", json!({"x": 0.0, "y": 0.0, "z": "-1"}), "SUPPORT_DIRECTION_INVALID"),
            ("inclined, not a number", json!({"x": "1", "y": 0.0, "z": 1.0}), "SUPPORT_DIRECTION_INVALID"),
            ("inclined, subnormal canonical component", json!({"x": 5e-324, "y": 0.0, "z": 1.0}), "SUPPORT_DIRECTION_RANGE_UNSUPPORTED"),
        ] {
            refused_by(&with_direction(&case, direction, Route::PressureFree), code, &format!("{id} {label}"));
        }
    }
}

/// On the exact route, a directed constant-effort support (DA-CE's force pushing along
/// -Z, an axis-aligned direction the exact route builds) publishes its applied-load row
/// with the directed sign convention, word for word, and the exact reader accepts the
/// document with its model. Both modes.
#[test]
fn a_directed_constant_effort_row_on_the_exact_route_states_its_direction() {
    const DIRECTED_SIGN: &str = "positive value is the user-entered constant support force applied along its record's direction, the direction in which it pushes the pipe, in every solved load case; the ideal constant-effort element contributes zero stiffness and adds no solve restraint row; no gravity coupling, catalog/default value, or inferred direction is supplied";
    let reference = directed();
    let case = case(&reference, "DA-CE");
    let document = with_direction(&case, json!({"x": 0.0, "y": 0.0, "z": -1.0}), Route::Exact);
    for mode in MODES {
        let what = format!("DA-CE along -Z, exact {mode:?}");
        let envelope = solved(&document, mode, &what);
        let applied = rows(&envelope, "constant_effort_support_applied_load", "H-3", None);
        assert_eq!(applied.len(), 1, "{what}: one applied row");
        assert_eq!(applied[0]["metadata"]["sign_convention"], DIRECTED_SIGN, "{what}");
        assert_eq!(applied[0]["metadata"]["location"], "N3:direction applied load", "{what}");
        let verdict = reader_verdict::validate("pressure", &envelope, Some(&document["model"]), None);
        assert_eq!(verdict["ok"], true, "{what}: {verdict:#}");
    }
}

/// The decisive path a consumer takes: every directed case's result, solved at the unit,
/// tiny and very tiny scales of its authored direction, is accepted by the model-bound
/// reader that every consumer applies, with the real model, in both modes, on the
/// pressure-free route (and the axis-aligned case on the exact route as well). Before the
/// along-direction row of a skewed constant-effort hanger was published, DA-CE was refused
/// here by `ALONG_DIRECTION_MISSING` although its rows matched the reference.
#[test]
fn every_directed_result_is_accepted_by_the_model_bound_reader() {
    let reference = directed();
    for id in CASES {
        let case = case(&reference, id);
        let inclined = case["hanger"]["unit_direction"].as_array().unwrap().iter().filter(|c| c.as_f64().unwrap() != 0.0).count() > 1;
        for scale in [1.0, 1.0e-160, 1.0e-200] {
            for route in [#[cfg(swbpipe_replay)] Route::PressureFree, Route::Exact] {
                if inclined && matches!(route, Route::Exact) {
                    continue; // an inclined hanger is refused on the exact route (LIM-054)
                }
                let document = with_direction(&case, scaled_direction(&case, scale), route);
                let reader = if matches!(route, Route::Exact) { "pressure" } else { "preview-physics" };
                for mode in MODES {
                    let what = format!("{id} x{scale:e} {route:?} {mode:?}");
                    let envelope = solved(&document, mode, &what);
                    let verdict = reader_verdict::validate(reader, &envelope, Some(&document["model"]), None);
                    assert_eq!(verdict["ok"], true, "{what}: {verdict:#}");
                }
            }
        }
    }
}
