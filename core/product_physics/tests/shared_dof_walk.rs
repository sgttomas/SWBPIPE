//! DEL-04-04 REQ-015, the walk after a repeat, through the product: at the first repeat of
//! the whole signature the walk begins at once, unless the fourth clause changes that pass,
//! in which case the iteration goes on as at the head and the walk begins at the next whole
//! repeat; it changes one support, or one group's transition (which may change more than one of
//! that group's supports), per pass, refuses a second repeat as a cycle, and stops at
//! four passes per nonlinear support. The loop's limit is one definition: twelve for a model
//! without a group; with a group, twelve for the simultaneous phase and the walk's bound
//! after it. A model without a group takes the loop as on main
//! (`friction_one_way_normal_source.rs`, `a_model_without_a_group_that_repeats_is_refused_at_twelve_as_on_main`).
//!
//! The grouped models are the first review's margin family (`margin-n-1`): a straight pipe
//! from an anchor at x = 0 to nodes 1 … n, 0.45 m apart (OD 0.12 m, wall 0.01 m, E 200 GPa,
//! G 80 GPa). At node i a gap on UY with clearance 0.2·i mm, closing positive at odd i and
//! negative at even i, and a friction shoe on the same UY, mu 0.4, normal 4175 + 1575·i N
//! entered; load 4200 + 1600·i N on UY, positive at odd i and negative at even i. The
//! expected state of margin-3-1 is the first review's enumeration of the law over every
//! piece (`probe.py`'s `enumerate_law`): the only lawful state.
use open_pipe_stress_product_physics::{run_linear_static_preview_value_with_mode, PreviewSolverMode, MODEL_SCHEMA_VERSION};
use serde_json::{json, Value};

const MODES: [PreviewSolverMode; 2] = [PreviewSolverMode::SparseInteractive, PreviewSolverMode::DenseScrutiny];
const PROV: &str = "invented shared-DOF walk model (the first review's margin family)";
const CASE: &str = "case:walk";

fn q(value: f64, unit: &str) -> Value {
    json!({"value": value, "unit": unit})
}

/// margin-n-1 with each device's start, in model order (gap, shoe at node 1, then node 2, ...).
fn margin(n: usize, starts: &[&str]) -> Value {
    assert_eq!(starts.len(), 2 * n);
    let mut nodes = vec![json!({"id": "node:0", "position": {"x": 0.0, "y": 0.0, "z": 0.0}, "provenance": PROV})];
    let mut pipes = Vec::new();
    let mut supports = vec![json!({"id": "support:root", "node": "node:0", "family": "anchor", "restraints": ["UX", "UY", "UZ", "RX", "RY", "RZ"], "provenance": PROV})];
    let mut loads = Vec::new();
    for i in 1..=n {
        let node = format!("node:{i}");
        let x = [0.45, 0.9, 1.35, 1.8][i - 1];
        nodes.push(json!({"id": node, "position": {"x": x, "y": 0.0, "z": 0.0}, "provenance": PROV}));
        pipes.push(json!({"id": format!("pipe:{}-{i}", i - 1), "from": format!("node:{}", i - 1), "to": node,
            "section": {"outside_diameter": q(0.12, "m"), "wall_thickness": q(0.01, "m")}, "material": "material:m", "y_reference": {"x": 0.0, "y": 1.0, "z": 0.0}, "provenance": PROV}));
        let odd = i % 2 == 1;
        supports.push(json!({"id": format!("support:limit-{}", i - 1), "node": node, "family": "nonlinear", "restraints": [], "provenance": PROV,
            "nonlinear": {"behavior": "gap", "dof": "UY", "initial_state": starts[2 * (i - 1)], "gap": q(0.0002 * i as f64, "m"),
                "closes_when": if odd { "positive_displacement" } else { "negative_displacement" }}}));
        supports.push(json!({"id": format!("support:shoe-{}", i - 1), "node": node, "family": "nonlinear", "restraints": [], "provenance": PROV,
            "nonlinear": {"behavior": "friction", "dof": "UY", "initial_state": starts[2 * (i - 1) + 1], "friction_coefficient": q(0.4, "1"),
                "normal_reaction": q(4175.0 + 1575.0 * i as f64, "N")}}));
        let load = 4200.0 + 1600.0 * i as f64;
        loads.push(json!({"id": format!("load:{i}"), "category": "concentrated_force", "target": {"type": "node", "node": node}, "direction": "global_y",
            "magnitude": q(if odd { load } else { -load }, "N"), "dimension": "force", "provenance": PROV}));
    }
    let model = json!({"schema_version": MODEL_SCHEMA_VERSION, "document_kind": "openpipestress.product_preview.model",
        "project": {"id": "project:shared-dof-walk", "units": {"length": "m", "force": "N", "angle": "rad", "pressure": "Pa", "stress": "Pa", "temperature": "degC"}},
        "analysis_status": {"mechanics": "ready_for_preview_diagnostics", "rule_check": "not_performed_user_rule_inputs_missing", "professional_acceptance": "not_provided"},
        "nodes": nodes, "pipe_segments": pipes,
        "materials": [{"id": "material:m", "elastic_modulus": q(2.0e11, "Pa"), "shear_modulus": q(8.0e10, "Pa"), "provenance": PROV}],
        "supports": supports, "components": [], "load_cases": [{"id": CASE, "primitive_loads": loads, "provenance": PROV}], "combinations": []});
    json!({"model": model, "materials": []})
}

fn solve(document: &Value, mode: PreviewSolverMode) -> Value {
    serde_json::to_value(run_linear_static_preview_value_with_mode(document.clone(), mode).expect("the entry accepts the document")).unwrap()
}

fn row(envelope: &Value, kind: &str, entity: &str) -> f64 {
    let rows: Vec<&Value> = envelope["results"].as_array().unwrap().iter().filter(|r| r["kind"] == kind && r["entity_ref"] == entity && r["basis_ref"]["ref_id"] == CASE).collect();
    assert_eq!(rows.len(), 1, "{kind} {entity}");
    rows[0]["value"].as_f64().unwrap()
}

fn state(envelope: &Value, id: &str) -> String {
    let rows: Vec<&Value> = envelope["results"].as_array().unwrap().iter()
        .filter(|r| r["kind"] == "nonlinear_support_active_set_state_code" && r["entity_ref"] == format!("support:{id}") && r["basis_ref"]["ref_id"] == CASE).collect();
    assert_eq!(rows.len(), 1, "state {id}");
    rows[0]["metadata"]["basis"].as_str().unwrap().split("final_state=").nth(1).unwrap().split(';').next().unwrap().to_string()
}

fn passes(envelope: &Value) -> f64 {
    row(envelope, "nonlinear_support_active_set_iteration_count", "nonlinear_supports")
}

fn close(actual: f64, expected: f64, at: &str) {
    assert!((actual - expected).abs() <= 1e-6 * expected.abs().max(1.0), "{at}: {actual} != {expected}");
}

/// margin-3-1's lawful state (the first review's enumeration): every gap open with nothing,
/// shoe-0 sticking at -1735 N, shoe-1 and shoe-2 sliding at their capacities -2930 N and
/// -3560 N; node 2 at +0.10612474 mm and node 3 at +0.53372171 mm on UY.
fn is_margin_3_1_state(envelope: &Value, at: &str) {
    assert_eq!(envelope["status"]["mechanics"], "MECHANICS_SOLVED", "{at}: {}", envelope["diagnostics"]);
    for gap in ["limit-0", "limit-1", "limit-2"] {
        assert_eq!(state(envelope, gap), "inactive", "{at}: {gap}");
        assert_eq!(row(envelope, "nonlinear_support_final_reaction", &format!("support:{gap}")), 0.0, "{at}: {gap}");
    }
    assert_eq!(state(envelope, "shoe-0"), "sticking", "{at}");
    assert_eq!(state(envelope, "shoe-1"), "sliding", "{at}");
    assert_eq!(state(envelope, "shoe-2"), "sliding", "{at}");
    close(row(envelope, "nonlinear_support_final_reaction", "support:shoe-0"), -1735.0, at);
    close(row(envelope, "nonlinear_support_final_reaction", "support:shoe-1"), -2930.0, at);
    close(row(envelope, "nonlinear_support_final_reaction", "support:shoe-2"), -3560.0, at);
    close(row(envelope, "global_nodal_displacement_y", "node:2"), 0.10612474138481735, at);
    close(row(envelope, "global_nodal_displacement_y", "node:3"), 0.5337217136311791, at);
}

/// From (every device inactive but the third gap, active), margin-3-1 repeats its whole
/// signature at pass 7 with the clause unable to act there; the walk begins at once and
/// settles at pass 23, beyond twelve, and the case is published: the loop's limit, the
/// classifiers' diagnostic and the completion check read the one limit (before they did,
/// such a case was refused at twelve with NUMERICAL_INTEGRITY_UNRESOLVED).
#[test]
fn the_walk_settles_a_grouped_case_beyond_twelve_and_it_is_published() {
    let doc = margin(3, &["inactive", "inactive", "inactive", "inactive", "active", "inactive"]);
    for mode in MODES {
        let at = format!("{mode:?}");
        let env = solve(&doc, mode);
        is_margin_3_1_state(&env, &at);
        assert_eq!(passes(&env), 23.0, "{at}: the walk begins at pass 7 and settles at pass 23, beyond the cap");
    }
}

/// From (shoe-1 sticking, every other device inactive) the whole signature repeats at
/// pass 6; the walk begins at that repeat and settles within the cap.
#[test]
fn the_walk_begins_at_the_first_whole_repeat_and_settles() {
    let doc = margin(3, &["inactive", "inactive", "inactive", "sticking", "inactive", "inactive"]);
    for mode in MODES {
        let at = format!("{mode:?}");
        let env = solve(&doc, mode);
        is_margin_3_1_state(&env, &at);
        assert_eq!(passes(&env), 7.0, "{at}: the walk begins at pass 6 and settles at pass 7");
    }
}

/// margin-4-1 from (the second gap active and the last two shoes sticking, every other
/// device inactive) repeats at pass 10 and the walk does not settle within its bound of
/// 32 passes (8 supports): it is refused with the bound's message, read whole.
#[test]
fn the_walk_stops_at_its_bound_with_its_message() {
    let doc = margin(4, &["inactive", "inactive", "active", "inactive", "inactive", "sticking", "inactive", "sticking"]);
    for mode in MODES {
        let env = solve(&doc, mode);
        assert_eq!(env["status"]["mechanics"], "MODEL_INCOMPLETE", "{mode:?}");
        let messages: Vec<&str> = env["diagnostics"].as_array().unwrap().iter()
            .filter(|d| d["code"] == "NONLINEAR_SUPPORT_NONCONVERGENCE").map(|d| d["message"].as_str().unwrap()).collect();
        assert_eq!(messages, [concat!(
            "solver did not converge: after a repeated support state at iteration 10 it changed one support, or one group of supports that share a degree of freedom, per pass and reached its bound of 32 iterations ",
            "(four per nonlinear support, 8 supports) at iteration 41 without settling; another starting state may settle; active-set changed supports: support:shoe-0; ",
            "active-set states: support:limit-0=inactive,support:limit-1=inactive,support:limit-2=inactive,support:limit-3=inactive,",
            "support:shoe-0=sticking,support:shoe-1=sticking,support:shoe-2=sliding,support:shoe-3=sliding",
        )], "{mode:?}");
    }
}

/// The same start of margin-4-1 on the exact route (each material's shear modulus read as its
/// Poisson ratio, E/(2G) - 1, no mill tolerance, corrosion or pressure region): refused at the
/// walk's bound with `NONLINEAR_SUPPORT_NONCONVERGENCE` and the bound's message, beside
/// `SOLVER_SYSTEM_BLOCKED`, in both modes; never `NONLINEAR_SUPPORT_LOOP_BLOCKED`.
#[test]
fn the_walk_stops_at_its_bound_on_the_exact_route_too() {
    let mut doc = margin(4, &["inactive", "inactive", "active", "inactive", "inactive", "sticking", "inactive", "sticking"]);
    let model = &mut doc["model"];
    model["pressure_contract"] = json!({"version": "3.0.0", "mode": "exact_pressure_v3", "shear_model": "euler_bernoulli"});
    for material in model["materials"].as_array_mut().unwrap() {
        let g = material.as_object_mut().unwrap().remove("shear_modulus").unwrap()["value"].as_f64().unwrap();
        let e = material["elastic_modulus"]["value"].as_f64().unwrap();
        material["poisson_ratio"] = q(e / (2.0 * g) - 1.0, "1");
        material["constitutive_basis"] = json!("homogeneous_isotropic_E_nu_v1");
    }
    for segment in model["pipe_segments"].as_array_mut().unwrap() {
        segment["section"]["mill_tolerance"] = q(0.0, "m");
        segment["section"]["corrosion_allowance"] = q(0.0, "m");
    }
    for case in model["load_cases"].as_array_mut().unwrap() {
        case["pressure_regions"] = json!([]);
    }
    for mode in MODES {
        let env = solve(&doc, mode);
        assert_eq!(env["status"]["mechanics"], "MODEL_INCOMPLETE", "{mode:?}");
        let mut codes: Vec<&str> = env["diagnostics"].as_array().unwrap().iter().filter(|d| d["severity"] == "blocking").map(|d| d["code"].as_str().unwrap()).collect();
        codes.sort();
        assert_eq!(codes, ["NONLINEAR_SUPPORT_NONCONVERGENCE", "SOLVER_SYSTEM_BLOCKED"], "{mode:?}");
        let message = env["diagnostics"].as_array().unwrap().iter().find(|d| d["code"] == "NONLINEAR_SUPPORT_NONCONVERGENCE").unwrap()["message"].as_str().unwrap();
        assert!(message.contains("it changed one support, or one group of supports that share a degree of freedom, per pass and reached its bound of 32 iterations (four per nonlinear support, 8 supports)"), "{mode:?}: {message}");
        assert!(message.contains("another starting state may settle"), "{mode:?}: {message}");
    }
}
