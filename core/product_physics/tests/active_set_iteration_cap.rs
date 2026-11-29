//! The product's active-set iteration cap (`DEC_046_PRODUCT_PREVIEW_ACTIVE_SET_MAX_ITERATIONS`,
//! twelve; DEL-09-03 REQ-007), pinned at its boundary in both solver modes: a model that settles
//! at iteration twelve solves, and its neighbour that needs thirteen is refused as not converged.
//! It is pinned on two families the iteration treats differently: a chain of gaps, and a gap-free
//! chain of friction supports, whose normal is derived from a one-way support or entered.
//!
//! **The gap chain.** Nodes at x = 0, 1, …, n m on one straight member per span
//! (OD 0.168 m, wall 0.007 m, E = 200 GPa, so k = EA/L ≈ 7.081·10⁸ N/m per span), anchored at
//! x = 0. Each node i = 1…n other than the anchor carries a gap support on UX that closes in the
//! positive sense with clearance c_i = 0.01·i(i+1)/2 mm, seeded closed (active), and is held out
//! of the axial line. Node 1's UY is a one-way support (bearing on a positive reaction, seeded
//! active) under 100 N downward, so it bears throughout and never changes state; it makes the
//! model more than gaps alone, so its result is published for inspection rather than met by the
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
//!
//! **The shoe chain** has no gap. The same bar and spans, anchored at x = 0, and at each node
//! i = 1…n other than the anchor: UZ, RX, RY and RZ held; a one-way support on UY (bearing on a
//! positive reaction, seeded active) under 40 N downward; and a friction support on UX, seeded
//! sticking, with μ = 0.25 and its normal either derived from that node's one-way support or
//! entered as 40 N. The tip, node n, carries P = 1000 N along +X, with P > n·10 N.
//!
//! **Its expected values, without the product.** Every UY is held by a bearing one-way support
//! and every rotation is held, so the transverse and axial problems are uncoupled: each one-way
//! support carries its own node's load, R = +40 N, and bears throughout. So each shoe's normal
//! is N = 40 N and its capacity μN = 10 N.
//!
//! **Why n shoes take n + 1 iterations.** In iteration 1 every shoe sticks, so every node is
//! held along X and the tip load is carried by the tip shoe alone: T_n = −1000 N, beyond its
//! capacity, so it slides, and every other shoe carries nothing and sticks. Once shoes
//! n, n − 1, …, m + 1 slide, each passes on its load less its capacity, so the outermost sticking
//! shoe m carries T_m = −(P − 10·(n − m)) N, beyond 10 N while m ≥ 1 because P > n·10 N: it
//! slides. A sliding shoe stays sliding: every span is in tension, so every node moves along +X
//! and the slip agrees with the force. So each iteration sets exactly the outermost sticking
//! shoe sliding; after n iterations every shoe slides, and the (n + 1)-th finds no change.
//! With the cap of twelve, n = 11 settles at iteration 12 and n = 12 would need 13.
//!
//! **The settled state** of n = 11: every shoe slides along +X with force −μN = −10 N on N = 40 N
//! (derived from, or equal to, its one-way support's +40 N); the anchor carries the rest of the
//! tip load, −(1000 − 11·10) = −890 N along X. Span j carries 1000 − 10·(12 − j) N, so node 1
//! moves 890/k ≈ 1.2569·10⁻³ mm and the tip 10340/k ≈ 1.4602·10⁻² mm, both along +X.
use open_pipe_stress_product_physics::{run_linear_static_preview_value_with_mode, PreviewSolverMode, MODEL_SCHEMA_VERSION};
use serde_json::{json, Value};

const MODES: [PreviewSolverMode; 2] = [PreviewSolverMode::SparseInteractive, PreviewSolverMode::DenseScrutiny];
const PROV: &str = "invented active-set cap boundary chain";
const CASE: &str = "case:tip";

fn q(value: f64, unit: &str) -> Value {
    json!({"value": value, "unit": unit})
}

fn load(id: &str, node: &str, direction: &str, value: f64) -> Value {
    json!({"id": id, "category": "concentrated_force", "target": {"type": "node", "node": node}, "direction": direction,
        "magnitude": q(value, "N"), "dimension": "force", "provenance": PROV})
}

/// A bar of `spans` spans along X, anchored at n0, with the given supports and loads.
fn bar(spans: usize, project: &str, supports: Vec<Value>, loads: Vec<Value>) -> Value {
    let nodes: Vec<Value> = (0..=spans).map(|i| json!({"id": format!("n{i}"), "position": {"x": i as f64, "y": 0.0, "z": 0.0}, "provenance": PROV})).collect();
    let pipes: Vec<Value> = (1..=spans)
        .map(|i| json!({"id": format!("p{i}"), "from": format!("n{}", i - 1), "to": format!("n{i}"),
            "section": {"outside_diameter": q(0.168, "m"), "wall_thickness": q(0.007, "m")},
            "material": "m", "y_reference": {"x": 0.0, "y": 1.0, "z": 0.0}, "provenance": PROV}))
        .collect();
    let mut all = vec![json!({"id": "s:anchor", "node": "n0", "family": "anchor", "restraints": ["UX", "UY", "UZ", "RX", "RY", "RZ"], "provenance": PROV})];
    all.extend(supports);
    json!({"model": {"schema_version": MODEL_SCHEMA_VERSION, "document_kind": "openpipestress.product_preview.model",
        "project": {"id": project, "units": {"length": "m", "force": "N", "angle": "rad", "pressure": "Pa", "stress": "Pa", "temperature": "degC"}},
        "analysis_status": {"mechanics": "ready_for_preview_diagnostics", "rule_check": "not_performed_user_rule_inputs_missing", "professional_acceptance": "not_provided"},
        "nodes": nodes, "pipe_segments": pipes,
        "materials": [{"id": "m", "elastic_modulus": q(200e9, "Pa"), "shear_modulus": q(77e9, "Pa"), "provenance": PROV}],
        "supports": all, "components": [],
        "load_cases": [{"id": CASE, "primitive_loads": loads, "provenance": PROV}],
        "combinations": []},
        "materials": []})
}

/// The gap chain of `gaps` gaps described in the module comment.
fn chain(gaps: usize) -> Value {
    let mut supports = Vec::new();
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
    let loads = vec![load("load:tip", &format!("n{gaps}"), "global_x", 1000.0), load("load:rest", "n1", "global_y", -100.0)];
    bar(gaps, "project:cap-boundary", supports, loads)
}

/// How a shoe of the shoe chain takes its normal.
#[derive(Clone, Copy, Debug)]
enum Normal {
    Derived,
    Entered,
}

/// The gap-free shoe chain of `shoes` friction supports described in the module comment.
fn shoe_chain(shoes: usize, normal: Normal) -> Value {
    let mut supports = Vec::new();
    let mut loads = vec![load("load:tip", &format!("n{shoes}"), "global_x", 1000.0)];
    for i in 1..=shoes {
        supports.push(json!({"id": format!("s:hold{i}"), "node": format!("n{i}"), "family": "anchor", "restraints": ["UZ", "RX", "RY", "RZ"], "provenance": PROV}));
        supports.push(json!({"id": format!("s:rest{i}"), "node": format!("n{i}"), "family": "nonlinear", "restraints": [],
            "nonlinear": {"behavior": "one_way", "dof": "UY", "initial_state": "active", "active_when": "positive_reaction"}, "provenance": PROV}));
        let mut friction = json!({"behavior": "friction", "dof": "UX", "initial_state": "sticking", "friction_coefficient": q(0.25, "1")});
        match normal {
            Normal::Derived => friction["normal_reaction_source"] = json!({"support_ref": format!("s:rest{i}"), "dof": "UY"}),
            Normal::Entered => friction["normal_reaction"] = q(40.0, "N"),
        }
        supports.push(json!({"id": format!("s:shoe{i}"), "node": format!("n{i}"), "family": "nonlinear", "restraints": [], "nonlinear": friction, "provenance": PROV}));
        loads.push(load(&format!("load:rest{i}"), &format!("n{i}"), "global_y", -40.0));
    }
    bar(shoes, "project:cap-boundary-shoes", supports, loads)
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

/// The one row of `kind` for `entity`, of `component` where given.
fn row(envelope: &Value, kind: &str, entity: &str, component: Option<&str>) -> f64 {
    let found: Vec<&Value> = envelope["results"].as_array().unwrap().iter()
        .filter(|r| r["kind"] == kind && r["entity_ref"] == entity && component.is_none_or(|c| r["metadata"]["component"] == c))
        .collect();
    assert_eq!(found.len(), 1, "{kind} {entity} {component:?}: {} rows", found.len());
    found[0]["value"].as_f64().unwrap()
}

fn state(envelope: &Value, support: &str) -> String {
    let row = envelope["results"].as_array().unwrap().iter()
        .find(|r| r["kind"] == "nonlinear_support_active_set_state_code" && r["entity_ref"] == support)
        .unwrap_or_else(|| panic!("no state row for {support}"));
    row["metadata"]["basis"].as_str().unwrap().split("final_state=").nth(1).unwrap().split(';').next().unwrap().trim().to_string()
}

fn iterations(envelope: &Value) -> f64 {
    envelope["results"].as_array().unwrap().iter()
        .find(|r| r["kind"] == "nonlinear_support_active_set_iteration_count").unwrap()["value"].as_f64().unwrap()
}

fn close(actual: f64, expected: f64, what: &str) {
    assert!((actual - expected).abs() <= 1e-9 * expected.abs().max(1.0), "{what}: {actual} against {expected}");
}

/// The refusal at the cap: not converged after twelve iterations, and no result row.
fn assert_refused_at_the_cap(envelope: &Value, mode: PreviewSolverMode) {
    assert_eq!(envelope["status"]["mechanics"], "MODEL_INCOMPLETE", "{mode:?}");
    assert_eq!(blocking(envelope), ["NONLINEAR_SUPPORT_NONCONVERGENCE", "SOLVER_SYSTEM_BLOCKED"], "{mode:?}");
    let message = envelope["diagnostics"].as_array().unwrap().iter()
        .find(|d| d["code"] == "NONLINEAR_SUPPORT_NONCONVERGENCE").unwrap()["message"].as_str().unwrap().to_string();
    assert!(message.contains("did not converge after 12 iterations"), "{mode:?}: {message}");
    assert!(envelope["results"].as_array().unwrap().is_empty(), "{mode:?}");
}

#[test]
fn a_model_that_settles_at_iteration_twelve_solves() {
    let document = chain(11);
    for mode in MODES {
        let envelope = solve(&document, mode);
        assert_eq!(envelope["status"]["mechanics"], "MECHANICS_SOLVED", "{mode:?}: {:?}", blocking(&envelope));
        assert_eq!(iterations(&envelope), 12.0, "{mode:?}");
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
        assert_refused_at_the_cap(&solve(&document, mode), mode);
    }
}

#[test]
fn a_gap_free_shoe_chain_that_settles_at_iteration_twelve_solves() {
    for normal in [Normal::Derived, Normal::Entered] {
        let document = shoe_chain(11, normal);
        for mode in MODES {
            let envelope = solve(&document, mode);
            let at = format!("{normal:?} {mode:?}");
            assert_eq!(envelope["status"]["mechanics"], "MECHANICS_SOLVED", "{at}: {:?}", blocking(&envelope));
            assert_eq!(iterations(&envelope), 12.0, "{at}");
            for i in 1..=11 {
                let (rest, shoe) = (format!("s:rest{i}"), format!("s:shoe{i}"));
                assert_eq!(state(&envelope, &rest), "active", "{at} {rest}");
                close(row(&envelope, "support_reaction_component_v2", &rest, Some("Fy")), 40.0, &format!("{at} {rest} Fy"));
                assert_eq!(state(&envelope, &shoe), "sliding", "{at} {shoe}");
                let normal_kind = match normal {
                    Normal::Derived => "nonlinear_support_friction_normal_reaction_derived",
                    Normal::Entered => "nonlinear_support_friction_normal_reaction_input",
                };
                close(row(&envelope, normal_kind, &shoe, None), 40.0, &format!("{at} {shoe} N"));
                close(row(&envelope, "support_reaction_component_v2", &shoe, Some("Fx")), -10.0, &format!("{at} {shoe} Fx"));
                assert!(row(&envelope, "nonlinear_support_final_displacement", &shoe, None) > 0.0, "{at} {shoe} slips along +X");
            }
            close(row(&envelope, "support_reaction_component_v2", "s:anchor", Some("Fx")), -890.0, &format!("{at} anchor Fx"));
        }
    }
}

#[test]
fn a_gap_free_shoe_chain_that_needs_iteration_thirteen_is_refused_as_not_converged() {
    for normal in [Normal::Derived, Normal::Entered] {
        let document = shoe_chain(12, normal);
        for mode in MODES {
            assert_refused_at_the_cap(&solve(&document, mode), mode);
        }
    }
}
