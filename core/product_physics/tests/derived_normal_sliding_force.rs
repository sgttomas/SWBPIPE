//! DEL-04-04 friction law, DEL-04-07 nonlinear iteration: a sliding shoe whose
//! normal is derived from a rest carries the coefficient times the normal the
//! product publishes, to rounding, in both solver modes.
//!
//! The force acting on the shoe is taken by statics, not from the solver: the
//! anchor is the only other support carrying X, so the shoe's X reaction is
//! minus the anchor's published X reaction minus the applied X load. It is
//! compared with μ times the published derived normal.
//!
//! The model (invented): a 600 mm × 20 mm pipe, 4 m long, leaning off every
//! axis along (1, 0.2, 0.7), anchored at A; a 10 mm near-solid fitting
//! (OD 1.5 m, wall 0.7 m) from B to C; at C a one-way rest on UY bearing on a
//! positive reaction and a friction shoe on UX, μ = 0.3, its normal derived
//! from the rest. Loads at C: 1 MN down (−Y) and 0.5 MN along +X, so the shoe
//! slides. Before the repair the acting force differed from μN by 1.8e-1
//! relative (dense); after it, by 1.0e-8 (dense) and 3.7e-7 (sparse), on
//! aarch64 macOS. The bound, 1e-5, leaves a factor of about 27 for another
//! platform's rounding and is some 18000 times below the unrepaired value.

use open_pipe_stress_product_physics::{run_linear_static_preview_value_with_mode, PreviewSolverMode};
use serde_json::{json, Value};

const PROV: &str = "invented_derived_normal_sliding_force";
const MU: f64 = 0.3;
const BOUND: f64 = 1.0e-5;
const FX: f64 = 5.0e5;

fn request() -> Value {
    let norm = (1.0_f64 + 0.04 + 0.49).sqrt();
    let at = |s: f64| json!({"x": s / norm, "y": 0.2 * s / norm, "z": 0.7 * s / norm});
    let node = |id: &str, s: f64| json!({"id": id, "position": at(s), "provenance": PROV});
    let pipe = |id: &str, from: &str, to: &str, od: f64, wall: f64| json!({"id": id, "from": from, "to": to,
        "section": {"outside_diameter": {"value": od, "unit": "m"}, "wall_thickness": {"value": wall, "unit": "m"}},
        "material": "material:steel", "y_reference": {"x": 0.0, "y": 0.0, "z": 1.0}, "provenance": PROV});
    let force = |id: &str, direction: &str, value: f64| json!({"id": id, "category": "occasional",
        "target": {"type": "node", "node": "node:C"}, "direction": direction,
        "magnitude": {"value": value, "unit": "N"}, "dimension": "force", "provenance": PROV});
    json!({"model": {
        "schema_version": "0.9.0", "document_kind": "openpipestress.product_preview.model",
        "project": {"id": "project:derived-normal", "units": {"length": "m", "force": "N", "angle": "rad",
            "pressure": "Pa", "temperature": "degC", "stress": "MPa"}},
        "analysis_status": {"mechanics": "ready_for_preview_diagnostics",
            "rule_check": "not_performed_user_rule_inputs_missing", "professional_acceptance": "not_provided"},
        "materials": [{"id": "material:steel", "elastic_modulus": {"value": 200.0e9, "unit": "Pa"},
            "shear_modulus": {"value": 80.0e9, "unit": "Pa"},
            "thermal_expansion_coefficient": {"value": 1.2e-5, "unit": "1/degC"}, "provenance": PROV}],
        "nodes": [node("node:A", 0.0), node("node:B", 4.0), node("node:C", 4.01)],
        "pipe_segments": [pipe("pipe:AB", "node:A", "node:B", 0.6, 0.02), pipe("pipe:BC", "node:B", "node:C", 1.5, 0.7)],
        "supports": [
            {"id": "support:anchor", "node": "node:A", "family": "anchor",
             "restraints": ["UX", "UY", "UZ", "RX", "RY", "RZ"], "provenance": PROV},
            {"id": "support:rest", "node": "node:C", "family": "nonlinear", "restraints": [], "provenance": PROV,
             "nonlinear": {"behavior": "one_way", "dof": "UY", "initial_state": "active", "active_when": "positive_reaction"}},
            {"id": "support:shoe", "node": "node:C", "family": "nonlinear", "restraints": [], "provenance": PROV,
             "nonlinear": {"behavior": "friction", "dof": "UX", "initial_state": "sliding",
                "friction_coefficient": {"value": MU, "unit": "none"},
                "normal_reaction_source": {"support_ref": "support:rest", "dof": "UY"}}}],
        "components": [],
        "load_cases": [{"id": "load:C1", "label": "C1", "kind": "primitive_user_load", "status": "preview_only",
            "primitive_loads": [force("load:down", "global_y", -1.0e6), force("load:along", "global_x", FX)],
            "provenance": PROV}],
        "combinations": [], "diagnostics": []},
        "materials": []})
}

fn row(results: &[Value], kind: &str, entity: &str, component: Option<&str>) -> f64 {
    results
        .iter()
        .find(|r| {
            r["kind"] == kind
                && r["entity_ref"] == entity
                && component.is_none_or(|c| r["metadata"]["component"] == c)
        })
        .and_then(|r| r["value"].as_f64())
        .unwrap_or_else(|| panic!("no {kind} row for {entity} {component:?}"))
}

#[test]
fn the_acting_sliding_force_is_mu_times_the_published_derived_normal() {
    for mode in [PreviewSolverMode::DenseScrutiny, PreviewSolverMode::SparseInteractive] {
        let envelope = serde_json::to_value(run_linear_static_preview_value_with_mode(request(), mode).unwrap()).unwrap();
        let results = envelope["results"].as_array().unwrap_or_else(|| panic!("{mode:?}: no results: {:#}", envelope["diagnostics"]));
        let state = row(results, "nonlinear_support_active_set_state_code", "support:shoe", None);
        assert_eq!(state, 3.0, "{mode:?}: the shoe slides");
        let normal = row(results, "nonlinear_support_friction_normal_reaction_derived", "support:shoe", None);
        let anchor = row(results, "support_reaction_component_v2", "support:anchor", Some("Fx"));
        let acting = -anchor - FX;
        let relative = (acting.abs() - MU * normal) / (MU * normal);
        assert!(relative.abs() <= BOUND, "{mode:?}: acting {acting} N against mu N {} N, relative {relative:e}", MU * normal);
    }
}
