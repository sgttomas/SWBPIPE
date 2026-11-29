//! The product's active-set iteration cap (`DEC_046_PRODUCT_PREVIEW_ACTIVE_SET_MAX_ITERATIONS`,
//! twelve; DEL-09-03 REQ-007), pinned at its boundary in both solver modes: a model that settles
//! at iteration twelve solves, and its neighbour that needs thirteen is refused as not converged.
//!
//! **The models.** An axial chain: nodes at x = 0, 1, …, n m on one straight member per span
//! (OD 0.168 m, wall 0.007 m, E = 200 GPa, so k = EA/L ≈ 7.081·10⁸ N/m per span), anchored at
//! x = 0. Each interior node i = 1…n carries a gap support on UX that closes in the positive
//! sense with clearance c_i = 0.01·i(i+1)/2 mm, seeded closed (active), and is held out of the
//! axial line. Node 1's UY is a one-way support (bearing on a positive reaction, seeded active)
//! under 100 N downward, so it bears throughout and never changes state; it makes the model
//! more than gaps alone, so its result is published for inspection rather than met by the
//! gap-only final qualification (LIM-017). The tip, node n, carries P = 1000 N along +X.
//!
//! **Why n gaps take n + 1 iterations.** While gaps 1…m are closed, node i sits at c_i, so span
//! i is stretched by Δ_i = c_i − c_{i−1} = 0.01·i mm. An interior closed gap i < m has reaction
//! k(Δ_i − Δ_{i+1}) = −k·0.01 mm ≈ −7081 N: it bears, and stays closed. The outermost closed
//! gap m has reaction kΔ_m − P ≈ 7081·m − 1000 N > 0: it would have to pull, so it opens. So
//! each iteration opens exactly the outermost closed gap. A gap that has opened stays open: the
//! nodes beyond gap m move by at most (i − m)·P/k ≈ 0.0014·(i − m) mm past c_m, less than
//! c_i − c_m = 0.005·(i − m)(i + m + 1) mm. After n iterations every gap is open, and the
//! (n + 1)-th finds the free bar (u_i = i·P/k ≈ 0.0014·i mm < c_i) with no change: converged.
//! With the cap of twelve, n = 11 settles at iteration 12 and n = 12 would need 13.
use open_pipe_stress_product_physics::{run_linear_static_preview_value_with_mode, PreviewSolverMode, MODEL_SCHEMA_VERSION};
use serde_json::{json, Value};

const MODES: [PreviewSolverMode; 2] = [PreviewSolverMode::SparseInteractive, PreviewSolverMode::DenseScrutiny];
const PROV: &str = "invented active-set cap boundary chain";
const CASE: &str = "case:tip";

fn q(value: f64, unit: &str) -> Value {
    json!({"value": value, "unit": unit})
}

/// The chain of `gaps` gaps described in the module comment.
fn chain(gaps: usize) -> Value {
    let nodes: Vec<Value> = (0..=gaps).map(|i| json!({"id": format!("n{i}"), "position": {"x": i as f64, "y": 0.0, "z": 0.0}, "provenance": PROV})).collect();
    let pipes: Vec<Value> = (1..=gaps)
        .map(|i| json!({"id": format!("p{i}"), "from": format!("n{}", i - 1), "to": format!("n{i}"),
            "section": {"outside_diameter": q(0.168, "m"), "wall_thickness": q(0.007, "m")},
            "material": "m", "y_reference": {"x": 0.0, "y": 1.0, "z": 0.0}, "provenance": PROV}))
        .collect();
    let mut supports = vec![json!({"id": "s:anchor", "node": "n0", "family": "anchor", "restraints": ["UX", "UY", "UZ", "RX", "RY", "RZ"], "provenance": PROV})];
    for i in 1..=gaps {
        let held = if i == 1 { json!(["UZ", "RX", "RY", "RZ"]) } else { json!(["UY", "UZ", "RX", "RY", "RZ"]) };
        supports.push(json!({"id": format!("s:hold{i}"), "node": format!("n{i}"), "family": "anchor", "restraints": held, "provenance": PROV}));
        let clearance = 0.01 * (i * (i + 1)) as f64 / 2.0;
        supports.push(json!({"id": format!("s:gap{i}"), "node": format!("n{i}"), "family": "nonlinear", "restraints": [],
            "nonlinear": {"behavior": "gap", "dof": "UX", "initial_state": "active", "closes_when": "positive_displacement", "gap": q(clearance, "mm")},
            "provenance": PROV}));
    }
    supports.push(json!({"id": "s:rest1", "node": "n1", "family": "nonlinear", "restraints": [],
        "nonlinear": {"behavior": "one_way", "dof": "UY", "initial_state": "active", "active_when": "positive_reaction"}, "provenance": PROV}));
    let load = |id: &str, node: String, direction: &str, value: f64| json!({"id": id, "category": "concentrated_force",
        "target": {"type": "node", "node": node}, "direction": direction, "magnitude": q(value, "N"), "dimension": "force", "provenance": PROV});
    json!({"model": {"schema_version": MODEL_SCHEMA_VERSION, "document_kind": "openpipestress.product_preview.model",
        "project": {"id": "project:cap-boundary", "units": {"length": "m", "force": "N", "angle": "rad", "pressure": "Pa", "stress": "Pa", "temperature": "degC"}},
        "analysis_status": {"mechanics": "ready_for_preview_diagnostics", "rule_check": "not_performed_user_rule_inputs_missing", "professional_acceptance": "not_provided"},
        "nodes": nodes, "pipe_segments": pipes,
        "materials": [{"id": "m", "elastic_modulus": q(200e9, "Pa"), "shear_modulus": q(77e9, "Pa"), "provenance": PROV}],
        "supports": supports, "components": [],
        "load_cases": [{"id": CASE, "primitive_loads": [load("load:tip", format!("n{gaps}"), "global_x", 1000.0), load("load:rest", "n1".to_string(), "global_y", -100.0)], "provenance": PROV}],
        "combinations": []},
        "materials": []})
}

fn solve(document: &Value, mode: PreviewSolverMode) -> Value {
    serde_json::to_value(run_linear_static_preview_value_with_mode(document.clone(), mode).expect("the entry accepts the document")).unwrap()
}

fn blocking(envelope: &Value) -> Vec<String> {
    let mut codes: Vec<String> = envelope["diagnostics"].as_array().unwrap().iter()
        .filter(|d| d["severity"] == "blocking").map(|d| d["code"].as_str().unwrap().to_string()).collect();
    codes.sort_unstable();
    codes
}

fn state(envelope: &Value, support: &str) -> String {
    let row = envelope["results"].as_array().unwrap().iter()
        .find(|r| r["kind"] == "nonlinear_support_active_set_state_code" && r["entity_ref"] == support)
        .unwrap_or_else(|| panic!("no state row for {support}"));
    row["metadata"]["basis"].as_str().unwrap().split("final_state=").nth(1).unwrap().split(';').next().unwrap().trim().to_string()
}

#[test]
fn a_model_that_settles_at_iteration_twelve_solves() {
    let document = chain(11);
    for mode in MODES {
        let envelope = solve(&document, mode);
        assert_eq!(envelope["status"]["mechanics"], "MECHANICS_SOLVED", "{mode:?}: {:?}", blocking(&envelope));
        let iterations = envelope["results"].as_array().unwrap().iter()
            .find(|r| r["kind"] == "nonlinear_support_active_set_iteration_count").unwrap()["value"].as_f64().unwrap();
        assert_eq!(iterations, 12.0, "{mode:?}");
        for i in 1..=11 {
            assert_eq!(state(&envelope, &format!("s:gap{i}")), "inactive", "{mode:?} gap {i}");
        }
        assert_eq!(state(&envelope, "s:rest1"), "active", "{mode:?}");
    }
}

#[test]
fn a_model_that_needs_iteration_thirteen_is_refused_as_not_converged() {
    let document = chain(12);
    for mode in MODES {
        let envelope = solve(&document, mode);
        assert_eq!(envelope["status"]["mechanics"], "MODEL_INCOMPLETE", "{mode:?}");
        assert_eq!(blocking(&envelope), ["NONLINEAR_SUPPORT_NONCONVERGENCE", "SOLVER_SYSTEM_BLOCKED"], "{mode:?}");
        let message = envelope["diagnostics"].as_array().unwrap().iter()
            .find(|d| d["code"] == "NONLINEAR_SUPPORT_NONCONVERGENCE").unwrap()["message"].as_str().unwrap().to_string();
        assert!(message.contains("did not converge after 12 iterations"), "{mode:?}: {message}");
        assert!(envelope["results"].as_array().unwrap().is_empty(), "{mode:?}");
    }
}
