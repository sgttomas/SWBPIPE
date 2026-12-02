//! DEL-04-11 REQ-014 Diagnostics: a variable spring hanger's cold load is applied
//! in the solve, so no solve warns that a spring hanger's load is not applied as
//! preload (`SPRING_HANGER_LOAD_NOT_APPLIED_AS_PRELOAD` has no place), and a
//! warning is published where `installed_load` and `cold_load` differ
//! (`SPRING_HANGER_INSTALLED_LOAD_DIFFERS_FROM_COLD_LOAD`, once per support and
//! solve, here 460 N against 430 N). The hot load is review data and warns
//! nothing. On both routes and in the modal preparation. Invented inputs only.

use open_pipe_stress_product_physics::{modal_experimental_result_document, run_linear_static_preview_value_with_mode, PreviewSolverMode};
use serde_json::{json, Value};

const RETIRED: &str = "SPRING_HANGER_LOAD_NOT_APPLIED_AS_PRELOAD";
const CODE: &str = "SPRING_HANGER_INSTALLED_LOAD_DIFFERS_FROM_COLD_LOAD";
const MESSAGE: &str = "variable spring hanger support:SH: its installed load (460 N) differs from its cold load (430 N); the solve applies the cold load, and the installed load is review data only";
const HANGER: &str = "support:SH";
const PROV: &str = "invented_830_hanger_preload_input_no_library_data";
const EXACT: &str = include_str!("fixtures/shared_terminal_junction.request.json");
const MODES: [PreviewSolverMode; 2] = [
    PreviewSolverMode::SparseInteractive,
    PreviewSolverMode::DenseScrutiny,
];

fn q(value: f64, unit: &str) -> Value {
    json!({"value": value, "unit": unit})
}

fn hanger(node: &str) -> Value {
    json!({"id": HANGER, "node": node, "family": "variable_spring_hanger", "restraints": [],
        "hanger": {"hanger_type": "variable_spring_hanger",
                   "stiffness": {"dof": "UZ", "value": q(42_000.0, "N/m")},
                   "installed_load": q(460.0, "N"), "cold_load": q(430.0, "N"), "hot_load": q(390.0, "N"),
                   "travel_range": q(0.045, "m"),
                   "manufacturer_reference": "invented_user_entered_variable_hanger_reference_no_catalog",
                   "source_reference": "invented_user_entered_spring_hanger_values_no_catalog",
                   "load_side_review_reference": "invented_review_only_hot_cold_load_metadata",
                   "mechanics_consumption": "linear_spring_primitive_user_stiffness"},
        "provenance": PROV})
}

/// A pressure-free two-member cantilever along x, anchored at N0, with the
/// hanger at its tip and a downward tip load.
fn pressure_free() -> Value {
    let nodes: Vec<Value> = (0..=2)
        .map(|i| json!({"id": format!("N{i}"), "position": {"x": i as f64, "y": 0.0, "z": 0.0}, "provenance": PROV}))
        .collect();
    let pipes: Vec<Value> = (1..=2)
        .map(|i| {
            json!({"id": format!("M{i}"), "from": format!("N{}", i - 1), "to": format!("N{i}"), "material": "mat:H",
                   "y_reference": {"x": 0.0, "y": 1.0, "z": 0.0},
                   "section": {"outside_diameter": q(0.2, "m"), "wall_thickness": q(0.01, "m")},
                   "provenance": PROV})
        })
        .collect();
    json!({"model": {
        "schema_version": "0.9.0", "document_kind": "openpipestress.product_preview.model",
        "analysis_status": {"mechanics": "ready_for_preview_diagnostics",
                            "rule_check": "not_performed_user_rule_inputs_missing",
                            "professional_acceptance": "not_provided"},
        "project": {"id": "invented:830:hanger-preload",
                    "units": {"length": "m", "force": "N", "angle": "rad", "pressure": "Pa",
                              "temperature": "degC", "stress": "Pa"}},
        "nodes": nodes,
        "pipe_segments": pipes,
        "materials": [{"id": "mat:H", "elastic_modulus": q(2.0e11, "Pa"),
                       "shear_modulus": q(8.0e10, "Pa"), "provenance": PROV}],
        "supports": [
            {"id": "anchor:N0", "node": "N0", "family": "anchor",
             "restraints": ["UX", "UY", "UZ", "RX", "RY", "RZ"], "provenance": PROV},
            hanger("N2")],
        "load_cases": [{"id": "case", "label": "tip", "kind": "primitive_user_load",
                        "primitive_loads": [{"id": "load:tip", "category": "concentrated_force",
                            "target": {"type": "node", "node": "N2"},
                            "direction": "global_z", "magnitude": q(-500.0, "N"),
                            "dimension": "force", "provenance": PROV}],
                        "provenance": PROV}],
        "combinations": []
    }, "materials": []})
}

/// The exact-route tee of correction 1, every terminal transferring, with the
/// hanger at the branch end.
fn exact() -> Value {
    let mut document: Value = serde_json::from_str(EXACT).unwrap();
    for region in document["model"]["load_cases"][0]["pressure_regions"].as_array_mut().unwrap() {
        for terminal in region["terminals"].as_array_mut().unwrap() {
            terminal["closure_transfer"] = json!("transfers_to_wall");
        }
    }
    document["model"]["supports"].as_array_mut().unwrap().push(hanger("node:C"));
    document
}

fn solved(document: &Value, mode: PreviewSolverMode) -> Value {
    let envelope = serde_json::to_value(run_linear_static_preview_value_with_mode(document.clone(), mode).unwrap()).unwrap();
    assert_eq!(envelope["status"]["mechanics"], "MECHANICS_SOLVED", "{mode:?}: {:#?}", envelope["diagnostics"]);
    envelope
}

/// One installed-load warning, by the rule, and not the retired code.
fn warned_once(diagnostics: &[Value], what: &str) {
    assert!(!diagnostics.iter().any(|d| d["code"] == RETIRED), "{what}: the retired code has no place: {diagnostics:#?}");
    let named: Vec<&Value> = diagnostics.iter().filter(|d| d["code"] == CODE).collect();
    assert_eq!(named.len(), 1, "{what}: {diagnostics:#?}");
    assert_eq!(named[0]["severity"], "warning", "{what}");
    assert_eq!(named[0]["id"], "diagnostic:spring-hanger:support-SH:installed-differs-from-cold", "{what}");
    assert_eq!(named[0]["affected_refs"], json!([HANGER, "hanger.installed_load", "hanger.cold_load"]), "{what}");
    assert_eq!(named[0]["message"], MESSAGE, "{what}");
}

fn row<'a>(envelope: &'a Value, kind: &str, entity: &str, component: Option<&str>) -> &'a Value {
    let found: Vec<&Value> = envelope["results"].as_array().unwrap().iter()
        .filter(|r| r["kind"] == kind && r["entity_ref"] == entity && component.is_none_or(|c| r["metadata"]["component"] == c)).collect();
    assert_eq!(found.len(), 1, "{kind} {entity}");
    found[0]
}

/// The pressure-free cantilever: the warning, and the cold load applied. Oracle by
/// statics: the 2 m tip's vertical stiffness is k_b = 3EI/L³ (Euler-Bernoulli,
/// D = 0.2 m, t = 0.01 m, E = 2e11 Pa), the hanger adds k = 42,000 N/m in parallel and
/// its cold load 430 N to the -500 N tip load, so u = (-500 + 430)/(k_b + k), and the
/// hanger's published force is 430 - k·u; its applied force is 430 N.
#[test]
fn the_pressure_free_route_warns_once_and_applies_the_cold_load() {
    let (d, t, e, l, k, cold, load) = (0.2_f64, 0.01_f64, 2.0e11_f64, 2.0_f64, 42_000.0_f64, 430.0_f64, -500.0_f64);
    let i = std::f64::consts::PI * (d.powi(4) - (d - 2.0 * t).powi(4)) / 64.0;
    let u = (load + cold) / (3.0 * e * i / l.powi(3) + k);
    let close = |observed: f64, expected: f64, what: &str| assert!((observed - expected).abs() <= 1e-9 * expected.abs(), "{what}: {observed:e} against {expected:e}");
    for mode in MODES {
        let envelope = solved(&pressure_free(), mode);
        warned_once(envelope["diagnostics"].as_array().unwrap(), &format!("{mode:?}"));
        let tip = row(&envelope, "global_nodal_displacement_z", "N2", None);
        assert_eq!(tip["unit"], "mm");
        close(tip["value"].as_f64().unwrap() / 1000.0, u, &format!("{mode:?} tip u"));
        close(row(&envelope, "support_reaction_component_v2", HANGER, Some("Fz"))["value"].as_f64().unwrap(), cold - k * u, &format!("{mode:?} hanger force"));
        assert_eq!(row(&envelope, "variable_spring_hanger_applied_load", HANGER, None)["value"], json!(430.0), "{mode:?}");
    }
}

#[test]
fn the_exact_route_warns_once_and_publishes_the_applied_force() {
    for mode in MODES {
        let envelope = solved(&exact(), mode);
        warned_once(envelope["diagnostics"].as_array().unwrap(), &format!("exact {mode:?}"));
        assert_eq!(row(&envelope, "variable_spring_hanger_applied_load", HANGER, None)["value"], json!(430.0), "{mode:?}");
    }
}

/// Equal installed and cold loads warn nothing, whatever the hot load.
#[test]
fn equal_installed_and_cold_loads_warn_nothing() {
    let mut document = pressure_free();
    document["model"]["supports"][1]["hanger"]["installed_load"] = q(430.0, "N");
    for mode in MODES {
        let envelope = solved(&document, mode);
        let diagnostics = envelope["diagnostics"].as_array().unwrap();
        assert!(!diagnostics.iter().any(|d| d["code"] == CODE || d["code"] == RETIRED), "{mode:?}: {diagnostics:#?}");
    }
}

/// The modal preparation states the same warning once.
#[test]
fn the_modal_preparation_warns_once() {
    let mut request = pressure_free();
    for pipe in request["model"]["pipe_segments"].as_array_mut().unwrap() {
        pipe["section"]["material_density"] = q(7850.0, "kg/m^3");
    }
    request["mode_count"] = json!(2);
    let document = modal_experimental_result_document(&request);
    assert_eq!(document["status"], "solved", "{document:#}");
    // The modal document's diagnostics table names a row's id `diagnostic_id`.
    let diagnostics: Vec<Value> = document["tables"]["diagnostics"]["rows"].as_array().unwrap_or_else(|| panic!("{document:#}")).iter()
        .map(|row| {
            let mut row = row.clone();
            row["id"] = row["diagnostic_id"].clone();
            row
        })
        .collect();
    warned_once(&diagnostics, "modal");
}
