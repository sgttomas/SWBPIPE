//! The two ordinary cases apply each cold load once.

//! The model is invented. A cantilever of length L along X is anchored at A;
//! at its tip B it carries two one-way supports and two variable spring
//! hangers, each spring a separate record beside its contact:
//!
//! - on UX, one-way NL-X (bearing when its reaction is positive) and spring
//!   SH-X (stiffness k_x, cold load F_x), with an authored force -1.5 F_x;
//! - on UZ, one-way NL-Z and spring SH-Z (k_z, F_z), with -0.5 F_z.
//!
//! If the cold load were counted n times, the bearing reactions would be
//! R_x = 1.5 F_x - n F_x and R_z = 0.5 F_z - n F_z. So n = 0 leaves both
//! bearing, n = 2 lifts both, and only n = 1 gives NL-X bearing and NL-Z
//! lifted. The expectations are closed forms, independent of the product. The
//! straight cantilever's axial and bending responses are uncoupled. With NL-X
//! bearing, u_x = 0 and R_x = 0.5 F_x. With NL-Z lifted, the tip's bending
//! stiffness is k_b = 3EI/L³ (Euler-Bernoulli, rotation free) and
//! u_z = (P_z + F_z)/(k_b + k_z). Criterion: |obs - exp| <= 1e-9 |exp|.
use open_pipe_stress_product_physics::{run_linear_static_preview_value_with_mode, PreviewSolverMode};
use serde_json::{json, Value};

const MODES: [PreviewSolverMode; 2] = [PreviewSolverMode::SparseInteractive, PreviewSolverMode::DenseScrutiny];
const PROV: &str = "invented_spring_preload_paths";
const L: f64 = 4.0;
const OD: f64 = 0.12;
const WALL: f64 = 0.01;
const E: f64 = 2.0e11;
const F_X: f64 = 1000.0;
const F_Z: f64 = 800.0;
const K_X: f64 = 2.0e5;
const K_Z: f64 = 1.0e5;
const COMB: &str = "comb:o-s-held";
/// O's added lift at the tip, as a fraction of F_z.
const EXTRA: f64 = 0.25;

fn q(value: f64, unit: &str) -> Value {
    json!({"value": value, "unit": unit})
}
fn force(id: &str, direction: &str, value: f64) -> Value {
    json!({"id": id, "category": "concentrated_force", "target": {"type": "node", "node": "node:b"}, "direction": direction,
        "magnitude": q(value, "N"), "dimension": "force", "provenance": PROV})
}
fn one_way(id: &str, dof: &str) -> Value {
    json!({"id": id, "node": "node:b", "family": "nonlinear", "restraints": [], "provenance": PROV,
        "nonlinear": {"behavior": "one_way", "dof": dof, "initial_state": "active", "active_when": "positive_reaction"}})
}
fn hanger(id: &str, dof: &str, k: f64, cold: f64) -> Value {
    json!({"id": id, "node": "node:b", "family": "variable_spring_hanger", "restraints": [dof], "provenance": PROV,
        "hanger": {"hanger_type": "variable_spring_hanger", "stiffness": {"dof": dof, "value": q(k, "N/m")},
            "installed_load": q(cold, "N"), "cold_load": q(cold, "N"), "hot_load": q(cold, "N"), "travel_range": q(0.05, "m"),
            "source_reference": "invented"}})
}
/// S: the two authored tip forces. O: S's loads and an added lift of EXTRA·F_z.
fn s_loads(suffix: &str) -> Vec<Value> {
    vec![force(&format!("px-{suffix}"), "global_x", -1.5 * F_X), force(&format!("pz-{suffix}"), "global_z", -0.5 * F_Z)]
}
fn document(combinations: Value, density: bool) -> Value {
    let mut section = json!({"outside_diameter": q(OD, "m"), "wall_thickness": q(WALL, "m")});
    if density {
        section["material_density"] = q(7850.0, "kg/m^3");
    }
    let mut o = s_loads("o");
    o.push(force("lift-o", "global_z", EXTRA * F_Z));
    json!({"model": {"schema_version": "0.9.0", "document_kind": "openpipestress.product_preview.model",
        "project": {"id": "project:spring-preload-paths", "units": {"length": "m", "force": "N", "angle": "rad", "pressure": "Pa", "stress": "Pa", "temperature": "degC"}},
        "analysis_status": {"mechanics": "ready_for_preview_diagnostics", "rule_check": "not_performed_user_rule_inputs_missing", "professional_acceptance": "not_provided"},
        "nodes": [{"id": "node:a", "position": {"x": 0.0, "y": 0.0, "z": 0.0}, "provenance": PROV}, {"id": "node:b", "position": {"x": L, "y": 0.0, "z": 0.0}, "provenance": PROV}],
        "pipe_segments": [{"id": "pipe:a-b", "from": "node:a", "to": "node:b", "section": section, "material": "material:m",
            "y_reference": {"x": 0.0, "y": 1.0, "z": 0.0}, "provenance": PROV}],
        "supports": [
            {"id": "support:a", "node": "node:a", "family": "anchor", "restraints": ["UX", "UY", "UZ", "RX", "RY", "RZ"], "provenance": PROV},
            one_way("support:NL-X", "UX"), one_way("support:NL-Z", "UZ"),
            hanger("support:SH-X", "UX", K_X, F_X), hanger("support:SH-Z", "UZ", K_Z, F_Z)],
        "components": [],
        "materials": [{"id": "material:m", "elastic_modulus": q(E, "Pa"), "shear_modulus": q(E / 2.6, "Pa"),
            "thermal_expansion_coefficient": q(1.2e-5, "1/degC"), "provenance": PROV}],
        "load_cases": [{"id": "case:S", "primitive_loads": s_loads("s"), "provenance": PROV}, {"id": "case:O", "primitive_loads": o, "provenance": PROV}],
        "combinations": combinations}, "materials": []})
}

fn k_b() -> f64 {
    let inner = OD - 2.0 * WALL;
    let i = std::f64::consts::PI * (OD.powi(4) - inner.powi(4)) / 64.0;
    3.0 * E * i / L.powi(3)
}
fn close(observed: f64, expected: f64, what: &str) {
    assert!(observed.is_finite() && (observed - expected).abs() <= 1e-9 * expected.abs(), "{what}: observed {observed:.17e} expected {expected:.17e}");
}
fn rows(v: &Value) -> &Vec<Value> {
    v["results"].as_array().unwrap()
}
fn metres(row: &Value) -> f64 {
    let scale = match row["unit"].as_str().unwrap() { "mm" => 1e-3, "m" => 1.0, u => panic!("{u}") };
    row["value"].as_f64().unwrap() * scale
}
fn row<'v>(v: &'v Value, kind: &str, entity: &str, case: &str) -> &'v Value {
    let hits: Vec<_> = rows(v).iter().filter(|r| {
        r["kind"] == kind && r["entity_ref"] == entity && r["basis_ref"]["ref_type"] == "load_case"
            && r["basis_ref"]["ref_id"] == case
    }).collect();
    assert_eq!(hits.len(), 1, "{kind} {entity} {case}: {hits:?}");
    hits[0]
}

#[test]
fn the_cases_apply_the_cold_load_once_and_withhold_the_held_difference() {
    let combination = json!([{"id": COMB, "basis": "result_state_subtraction", "minuend_id": "case:O", "subtrahend_id": "case:S",
        "difference_basis": "operating_minus_sustained", "subtrahend_support_state": "minuend_final", "provenance": PROV}]);
    let wire = document(combination, false);
    let stiffness = k_b() + K_Z;
    for mode in MODES {
        let solved = run_linear_static_preview_value_with_mode(wire.clone(), mode).unwrap();
        let v = serde_json::to_value(solved).unwrap();
        assert_eq!(v["status"]["mechanics"], "MECHANICS_SOLVED", "{mode:?}: {}", v["diagnostics"]);
        for (case, factor) in [("case:O", 0.5 + EXTRA), ("case:S", 0.5)] {
            let uz = row(&v, "global_nodal_displacement_z", "node:b", case);
            close(metres(uz), factor * F_Z / stiffness, case);
            for (support, state, force) in [("support:NL-X", 1.0, 0.5 * F_X), ("support:NL-Z", 0.0, 0.0)] {
                let code = row(&v, "nonlinear_support_active_set_state_code", support, case);
                assert_eq!(code["value"], state);
                let reaction = row(&v, "nonlinear_support_final_reaction", support, case);
                assert_eq!(reaction["unit"], "N");
                close(reaction["value"].as_f64().unwrap(), force, case);
            }
        }
        let findings: Vec<_> = v["diagnostics"].as_array().unwrap().iter()
            .filter(|d| d["code"] == "LOAD_COMBINATION_DECLARED_DIFFERENCE_WITHHELD").collect();
        assert_eq!(findings.len(), 1);
        assert_eq!(findings[0]["affected_refs"], json!([COMB]));
        assert!(v["contract_evidence"].get("held_status_derivation").is_none());
        assert!(rows(&v).iter().all(|r| r["basis_ref"]["ref_id"] != COMB));
    }
}
