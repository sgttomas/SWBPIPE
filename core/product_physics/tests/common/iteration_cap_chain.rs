//! A model part that makes chosen load cases fail by non-convergence at the product's
//! active-set cap (`DEC_046_PRODUCT_PREVIEW_ACTIVE_SET_MAX_ITERATIONS`), and lets the other
//! cases settle on their first pass. It is built from the constant, so a test that uses it is
//! true at any cap without an edit. Test-only; the product never reads this file.
//!
//! **The part.** The axial gap chain of `tests/active_set_iteration_cap.rs` (PR #629), anchored
//! on its own and apart from the rest of the model (a disconnected part, which the model check
//! admits with `MODEL_TOPOLOGY_DISCONNECTED` as a warning): nodes at x = 0, 1, …, n m (n = the
//! cap) at y = `CHAIN_Y`, one straight member per span (OD 0.168 m, wall 0.007 m, of the chain's
//! own material `CHAIN_MATERIAL`, E = 200 GPa, so k = EA/L ≈ 7.081·10⁸ N/m whatever the rest of
//! the model is made of), each interior node held off the axial line and carrying a
//! gap on UX closing positive with clearance c_i = 0.01·i(i+1)/2 mm, seeded active, and node
//! 1's UY a one-way support under 100 N downward, which bears throughout. The one-way support
//! makes the part more than gaps alone, so a solved case is published for inspection rather
//! than met by the gap-only final qualification (LIM-017).
//!
//! **Why it fails where asked.** With a tip load P = 1000 N along +X each pass opens exactly the
//! outermost closed gap, so n gaps need n + 1 passes: one more than the cap, a non-convergence
//! (`NONLINEAR_SUPPORT_NONCONVERGENCE`, "did not converge after <cap> iterations"). With
//! P = 1 MN every gap bears (the outermost gap's reaction k·0.01·n mm − P < 0 for n ≤ 140), no
//! support changes state, and the case settles on its first pass.
#![allow(dead_code)]
use open_pipe_stress_product_physics::DEC_046_PRODUCT_PREVIEW_ACTIVE_SET_MAX_ITERATIONS as CAP;
use serde_json::{json, Value};

pub const CHAIN_Y: f64 = -10.0;
/// The chain's own material: its pass count rests on k = EA/L, so it never takes the model's.
pub const CHAIN_MATERIAL: &str = "material:cap-chain";
const PROV: &str = "invented active-set cap chain (test means only)";
/// The tip load under which the chain needs one pass more than the cap.
pub const FAILING_TIP_N: f64 = 1000.0;
/// The tip load under which every gap bears and the chain settles at once.
pub const SETTLED_TIP_N: f64 = 1.0e6;

fn q(value: f64, unit: &str) -> Value {
    json!({"value": value, "unit": unit})
}

fn node(i: usize) -> String {
    format!("node:cap-chain-{i}")
}

/// Adds the chain to `document` (a `{"model": …}` request), with its own material, and to each
/// load case the chain's loads: the failing tip load in the cases named in `failing`, the settling
/// one in every other.
pub fn add_cap_chain(document: &mut Value, failing: &[&str]) {
    let gaps = CAP;
    let model = &mut document["model"];
    model["materials"].as_array_mut().unwrap().push(json!({"id": CHAIN_MATERIAL, "elastic_modulus": q(200e9, "Pa"), "shear_modulus": q(77e9, "Pa"), "provenance": PROV}));
    for i in 0..=gaps {
        model["nodes"].as_array_mut().unwrap().push(json!({"id": node(i), "position": {"x": i as f64, "y": CHAIN_Y, "z": 0.0}, "provenance": PROV}));
    }
    for i in 1..=gaps {
        model["pipe_segments"].as_array_mut().unwrap().push(json!({"id": format!("pipe:cap-chain-{i}"), "from": node(i - 1), "to": node(i),
            "section": {"outside_diameter": q(0.168, "m"), "wall_thickness": q(0.007, "m")},
            "material": CHAIN_MATERIAL, "y_reference": {"x": 0.0, "y": 1.0, "z": 0.0}, "provenance": PROV}));
    }
    let supports = model["supports"].as_array_mut().unwrap();
    supports.push(json!({"id": "support:cap-chain-anchor", "node": node(0), "family": "anchor", "restraints": ["UX", "UY", "UZ", "RX", "RY", "RZ"], "provenance": PROV}));
    for i in 1..=gaps {
        let held = if i == 1 { json!(["UZ", "RX", "RY", "RZ"]) } else { json!(["UY", "UZ", "RX", "RY", "RZ"]) };
        supports.push(json!({"id": format!("support:cap-chain-hold-{i}"), "node": node(i), "family": "anchor", "restraints": held, "provenance": PROV}));
        supports.push(json!({"id": format!("support:cap-chain-gap-{i}"), "node": node(i), "family": "nonlinear", "restraints": [],
            "nonlinear": {"behavior": "gap", "dof": "UX", "initial_state": "active", "closes_when": "positive_displacement", "gap": q(0.01 * (i * (i + 1)) as f64 / 2.0, "mm")},
            "provenance": PROV}));
    }
    supports.push(json!({"id": "support:cap-chain-rest", "node": node(1), "family": "nonlinear", "restraints": [],
        "nonlinear": {"behavior": "one_way", "dof": "UY", "initial_state": "active", "active_when": "positive_reaction"}, "provenance": PROV}));
    for case in model["load_cases"].as_array_mut().unwrap() {
        let id = case["id"].as_str().unwrap().to_string();
        let tip = if failing.contains(&id.as_str()) { FAILING_TIP_N } else { SETTLED_TIP_N };
        // Load ids are unique in the model, so each carries its case's id.
        let load = |name: &str, at: String, direction: &str, value: f64| json!({"id": format!("load:cap-chain-{name}:{id}"), "category": "concentrated_force",
            "target": {"type": "node", "node": at}, "direction": direction, "magnitude": q(value, "N"), "dimension": "force", "provenance": PROV});
        let loads = case["primitive_loads"].as_array_mut().unwrap();
        loads.push(load("tip", node(gaps), "global_x", tip));
        loads.push(load("rest", node(1), "global_y", -100.0));
    }
}

/// The message the failing cases carry.
pub fn non_convergence_message() -> String {
    format!("did not converge after {CAP} iterations")
}
