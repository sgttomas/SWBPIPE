//! The reviewer entry of the nonlinear support law gate, compiled only with
//! `--features support-law-probe` (no dev-dependency enables it):
//!
//! ```text
//! cargo test --manifest-path core/product_physics/Cargo.toml --features support-law-probe --test support_law_probe
//! ```
//!
//! `support_law_probe::with_alteration(alter, || solve)` runs a document solve with
//! `alter(case_id, held_solve, rows, reactions)` applied, in every case, to the
//! rows the gate judges (each nonlinear support's state, displacement, relative
//! displacement, final reaction and normal rows, the nodal displacements, and every
//! support action component, the pressure-free route's support vectors included)
//! and to the reaction vector its node totals come from (global DOF = 6 × node
//! index + DOF, UX..RZ = 0..5). The published rows are the product's own; a case the
//! gate refuses publishes nothing. A reviewer writes their own cases in a file like
//! this one, outside the product's sources.
#![cfg(feature = "support-law-probe")]
use open_pipe_stress_product_physics::{run_linear_static_preview_value_with_mode, support_law_probe, PreviewSolverMode};
use serde_json::{json, Value};

fn q(value: f64, unit: &str) -> Value {
    json!({"value": value, "unit": unit})
}

/// A 1 m pressure-free cantilever with a one-way rest at its tip, lifted by 5 kN.
fn document() -> Value {
    let p = "support_law_probe_example_invented";
    json!({"model": {"schema_version": "0.9.0", "document_kind": "openpipestress.product_preview.model",
        "project": {"id": "project:probe", "units": {"length": "m", "force": "N", "angle": "rad", "pressure": "Pa", "stress": "Pa", "temperature": "degC"}},
        "analysis_status": {"mechanics": "ready_for_preview_diagnostics", "rule_check": "not_performed_user_rule_inputs_missing", "professional_acceptance": "not_provided"},
        "nodes": [{"id": "node:0", "position": {"x": 0.0, "y": 0.0, "z": 0.0}, "provenance": p}, {"id": "node:1", "position": {"x": 1.0, "y": 0.0, "z": 0.0}, "provenance": p}],
        "pipe_segments": [{"id": "pipe:0-1", "from": "node:0", "to": "node:1", "section": {"outside_diameter": q(0.12, "m"), "wall_thickness": q(0.01, "m")}, "material": "material:m", "y_reference": {"x": 0.0, "y": 1.0, "z": 0.0}, "provenance": p}],
        "materials": [{"id": "material:m", "elastic_modulus": q(200e9, "Pa"), "shear_modulus": q(80e9, "Pa"), "provenance": p}],
        "supports": [{"id": "support:root", "node": "node:0", "family": "anchor", "restraints": ["UX", "UY", "UZ", "RX", "RY", "RZ"], "provenance": p},
            {"id": "support:rest", "node": "node:1", "family": "nonlinear", "restraints": [], "provenance": p, "nonlinear": {"behavior": "one_way", "dof": "UY", "initial_state": "active", "active_when": "positive_reaction"}}],
        "components": [],
        "load_cases": [{"id": "case:c", "primitive_loads": [{"id": "load:0", "category": "concentrated_force", "target": {"type": "node", "node": "node:1"}, "direction": "global_y", "magnitude": q(5000.0, "N"), "dimension": "force", "provenance": p}], "provenance": p}],
        "combinations": []}, "materials": []})
}

#[test]
fn a_released_rest_carrying_one_newton_is_refused() {
    let solve = || serde_json::to_value(run_linear_static_preview_value_with_mode(document(), PreviewSolverMode::SparseInteractive).unwrap()).unwrap();
    let right = solve();
    assert_eq!(right["status"]["mechanics"], "MECHANICS_SOLVED");
    let altered = support_law_probe::with_alteration(
        |_case, _held, rows, _reactions| {
            let row = rows.iter_mut().find(|r| r.kind == "nonlinear_support_final_reaction" && r.entity_ref == "support:rest").unwrap();
            row.value = 1.0;
        },
        solve,
    );
    assert_eq!(altered["status"]["mechanics"], "MODEL_INCOMPLETE");
    assert!(altered["results"].as_array().unwrap().is_empty());
    assert!(altered["diagnostics"].as_array().unwrap().iter().any(|d| d["code"] == "NONLINEAR_SUPPORT_LAW_UNMET"));
}
