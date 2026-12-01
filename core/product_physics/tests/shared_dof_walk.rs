//! DEL-04-04 REQ-015, the walk, through the product: at the first repeat of the whole signature
//! the walk begins at once, unless the fourth clause changes that pass, in which case the
//! iteration goes on and the walk begins at the next whole repeat; where it has not begun by
//! the twelfth pass, it begins there. It changes one support, or one group's state (which may
//! change more than one of that group's supports), per pass, refuses as a cycle a whole signature
//! seen again among its own passes, and stops at four passes per nonlinear support. The loop's limit is one definition: twelve for a model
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

/// margin-4-1 from every device inactive has no whole repeat by the twelfth pass, where main
/// refused it ("did not converge after 12 iterations"). The walk begins there (DEL-04-04
/// REQ-015) and does not settle within its bound of 32 passes (8 supports): it is refused with
/// the bound's message opening on the twelfth pass, read whole.
#[test]
fn the_walk_begun_at_the_twelfth_pass_stops_at_its_bound_with_its_message() {
    let doc = margin(4, &["inactive"; 8]);
    for mode in MODES {
        let env = solve(&doc, mode);
        assert_eq!(env["status"]["mechanics"], "MODEL_INCOMPLETE", "{mode:?}");
        let messages: Vec<&str> = env["diagnostics"].as_array().unwrap().iter()
            .filter(|d| d["code"] == "NONLINEAR_SUPPORT_NONCONVERGENCE").map(|d| d["message"].as_str().unwrap()).collect();
        assert_eq!(messages, [concat!(
            "solver did not converge: after 12 iterations without settling it changed one support, or one group of supports that share a degree of freedom, per pass and reached its bound of 32 iterations ",
            "(four per nonlinear support, 8 supports) at iteration 43 without settling; another starting state may settle; active-set changed supports: support:shoe-0; ",
            "active-set states: support:limit-0=inactive,support:limit-1=inactive,support:limit-2=inactive,support:limit-3=inactive,",
            "support:shoe-0=sticking,support:shoe-1=sticking,support:shoe-2=sliding,support:shoe-3=sliding",
        )], "{mode:?}");
    }
}

/// margin-4-1 from (the second and fourth shoes sticking, every other device inactive) first
/// repeats its whole state at the twelfth pass itself. No simultaneous pass remains for the fourth
/// clause there, so the walk begins at once, at that repeat (DEL-04-04 REQ-015), and its message
/// opens on the repeat, not on the twelfth pass; it does not settle within its bound of 32 passes.
#[test]
fn a_whole_repeat_at_the_twelfth_pass_begins_the_walk_as_a_repeat() {
    let doc = margin(4, &["inactive", "inactive", "inactive", "inactive", "inactive", "sticking", "inactive", "sticking"]);
    for mode in MODES {
        let env = solve(&doc, mode);
        assert_eq!(env["status"]["mechanics"], "MODEL_INCOMPLETE", "{mode:?}");
        let messages: Vec<&str> = env["diagnostics"].as_array().unwrap().iter()
            .filter(|d| d["code"] == "NONLINEAR_SUPPORT_NONCONVERGENCE").map(|d| d["message"].as_str().unwrap()).collect();
        assert_eq!(messages, [concat!(
            "solver did not converge: after a repeated support state at iteration 12 it changed one support, or one group of supports that share a degree of freedom, per pass and reached its bound of 32 iterations ",
            "(four per nonlinear support, 8 supports) at iteration 43 without settling; another starting state may settle; active-set changed supports: support:shoe-0; ",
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

/// Two groups and a lone shoe on one pipe: 3 m from the anchor, then 0.4 m and 0.15 m (OD
/// 0.3239 m, wall 0.0103 m, E 200 GPa), with 10 kN down and 8 kN along +Z at each of its three
/// nodes. At each node a one-way rest on UY gives a friction shoe on UZ (coefficient 0.3) its
/// normal; nodes 1 and 2 also have a gap of 0.1 mm on UZ closing upward, so each is a group,
/// and node 3's shoe is alone on its UZ. Entered: at node 1 the gap closed, the shoe sliding and
/// the rest lifted; at node 2 the gap open, the shoe inactive and the rest bearing; at node 3 the
/// shoe inactive and the rest bearing. (`fixtures/shared_dof_walk/two_groups_and_a_lone_shoe_*`,
/// the exact and the pressure-free route.)
///
/// Its one lawful state, by statics. Every node is held on UY, so each node's 10 kN goes
/// straight into its rest, 10,000 N, and each shoe can carry 0.3 x 10,000 = 3,000 N. Pushed
/// along +Z by 8 kN at each node, more than a shoe carries, every shoe slides at -3,000 N
/// against a slip along +Z. Node 2 reaches its gap at 0.1 mm, which holds; node 1 stays below
/// its own gap (0.0939 mm), so that gap is open; node 3 moves 0.1027 mm.
///
/// The walk's entry at the twelfth pass (DEL-04-04 REQ-015). The whole state first repeats at
/// pass 10, where the fourth clause acts (and again at pass 11, on a repeat of the state part),
/// so the simultaneous iteration goes on; no whole state repeats again by pass 12, which main
/// refused there ("did not converge after 12 iterations"). The walk begins at pass 12 and
/// settles the case at pass 13, on both routes and in both modes.
#[test]
fn with_no_whole_repeat_by_twelve_the_walk_begins_there_and_settles_two_groups_and_a_lone_shoe() {
    let fixtures = [
        ("exact", include_str!("fixtures/shared_dof_walk/two_groups_and_a_lone_shoe_exact.json")),
        ("pressure-free", include_str!("fixtures/shared_dof_walk/two_groups_and_a_lone_shoe_pf.json")),
    ];
    for (route, text) in fixtures {
        let doc: Value = serde_json::from_str(text).unwrap();
        for mode in MODES {
            let at = format!("{route} {mode:?}");
            let env = solve(&doc, mode);
            // This model's support ids carry no `support:` prefix.
            let state = |id: &str| {
                let rows: Vec<&Value> = env["results"].as_array().unwrap().iter()
                    .filter(|r| r["kind"] == "nonlinear_support_active_set_state_code" && r["entity_ref"] == id && r["basis_ref"]["ref_id"] == CASE).collect();
                assert_eq!(rows.len(), 1, "state {id}");
                rows[0]["metadata"]["basis"].as_str().unwrap().split("final_state=").nth(1).unwrap().split(';').next().unwrap().to_string()
            };
            assert_eq!(env["status"]["mechanics"], "MECHANICS_SOLVED", "{at}: {}", env["diagnostics"]);
            assert_eq!(passes(&env), 13.0, "{at}: the walk begins at pass 12 and settles at pass 13");
            for (id, expected) in [("gap1", "inactive"), ("gap2", "active"), ("rest1", "active"), ("rest2", "active"), ("rest3", "active"), ("shoe1", "sliding"), ("shoe2", "sliding"), ("shoe3", "sliding")] {
                assert_eq!(state(id), expected, "{at}: {id}");
            }
            for rest in ["rest1", "rest2", "rest3"] {
                close(row(&env, "nonlinear_support_final_reaction", rest), 10_000.0, &format!("{at}: {rest} carries its node's load"));
            }
            for shoe in ["shoe1", "shoe2", "shoe3"] {
                close(row(&env, "nonlinear_support_final_reaction", shoe), -3_000.0, &format!("{at}: {shoe} slides at its capacity against +Z"));
            }
            assert_eq!(row(&env, "nonlinear_support_final_reaction", "gap1"), 0.0, "{at}: gap 1 open carries nothing");
            assert!(row(&env, "nonlinear_support_final_reaction", "gap2") < 0.0, "{at}: gap 2 holds, bearing against +Z");
            let u = |node: &str| row(&env, "global_nodal_displacement_z", node);
            close(u("n2"), 0.1, &format!("{at}: node 2 at its gap"));
            assert!(0.0 < u("n1") && u("n1") < 0.1, "{at}: node 1 below its gap, slipping along +Z: {}", u("n1"));
            assert!(u("n3") > 0.0, "{at}: node 3 slipping along +Z: {}", u("n3"));
        }
    }
}

fn nonconvergence(envelope: &Value) -> Vec<String> {
    envelope["diagnostics"].as_array().unwrap().iter().filter(|d| d["code"] == "NONLINEAR_SUPPORT_NONCONVERGENCE").map(|d| d["message"].as_str().unwrap().to_string()).collect()
}

/// The published state of a support named without the `support:` prefix.
fn bare_state(envelope: &Value, id: &str) -> String {
    let rows: Vec<&Value> = envelope["results"].as_array().unwrap().iter()
        .filter(|r| r["kind"] == "nonlinear_support_active_set_state_code" && r["entity_ref"] == id && r["basis_ref"]["ref_id"] == CASE).collect();
    assert_eq!(rows.len(), 1, "state {id}");
    rows[0]["metadata"]["basis"].as_str().unwrap().split("final_state=").nth(1).unwrap().split(';').next().unwrap().to_string()
}

/// A support's published reaction component (`Fx`, `Fz`, ...).
fn component(envelope: &Value, id: &str, comp: &str) -> f64 {
    let rows: Vec<&Value> = envelope["results"].as_array().unwrap().iter()
        .filter(|r| r["kind"] == "support_reaction_component_v2" && r["entity_ref"] == id && r["metadata"]["component"] == comp && r["basis_ref"]["ref_id"] == CASE).collect();
    assert_eq!(rows.len(), 1, "{id} {comp}");
    rows[0]["value"].as_f64().unwrap()
}

/// A cycle in a walk begun at the twelfth pass, through the product (DEL-04-04 REQ-015): the
/// soundness test's seat tie (a 1 m cantilever, OD 0.12 m, wall 0.01 m, E 200 GPa, nu 0.25, on the
/// exact route, with a 1000 N/m spring, a 1 mm gap closing upward entered closed and a shoe of mu 0.3
/// on 10,000 N entered sliding at its tip's UY, under 6163.013005838126 N, one unit in the last
/// place above the second review's load; `shared_dof_soundness.rs`), beside the active-set cap
/// chain (`common/iteration_cap_chain.rs`, written out in the fixture), whose one gap opening per
/// pass keeps any whole state from repeating before the twelfth pass. An independent reader's
/// probe showed that such a case exists (round 1 of PR #672); this model is written to the same
/// idea. The walk begins at the twelfth pass and the tie's state comes round again at the
/// fourteenth: refused as a cycle with the message that names the twelfth pass and says "a state
/// repeated", without "again", read whole, in both modes. (`fixtures/shared_dof_walk/
/// tie_beside_the_cap_chain_exact.json`.)
#[test]
fn a_cycle_of_a_walk_begun_at_the_twelfth_pass_is_refused_with_its_message() {
    let doc: Value = serde_json::from_str(include_str!("fixtures/shared_dof_walk/tie_beside_the_cap_chain_exact.json")).unwrap();
    for mode in MODES {
        let env = solve(&doc, mode);
        assert_eq!(env["status"]["mechanics"], "MODEL_INCOMPLETE", "{mode:?}");
        assert_eq!(nonconvergence(&env), [concat!(
            "solver did not converge: after 12 iterations without settling it changed one support, or one group of supports that share a degree of freedom, ",
            "per pass, and at iteration 14 a state repeated, a cycle; the iteration does not settle from this starting state; active-set changed supports: support:stop; ",
            "active-set states: support:cap-chain-gap-1=active,support:cap-chain-gap-10=inactive,support:cap-chain-gap-11=inactive,support:cap-chain-gap-12=inactive,",
            "support:cap-chain-gap-2=inactive,support:cap-chain-gap-3=inactive,support:cap-chain-gap-4=inactive,support:cap-chain-gap-5=inactive,support:cap-chain-gap-6=inactive,",
            "support:cap-chain-gap-7=inactive,support:cap-chain-gap-8=inactive,support:cap-chain-gap-9=inactive,support:cap-chain-rest=active,support:shoe=sliding,support:stop=active",
        )], "{mode:?}");
    }
}

/// Two walk passes alike in everything the compared state carried before the slip direction of a
/// lone shoe was added to it, and differing in that direction, are not a cycle (DEL-04-04 REQ-015).
///
/// The model (`fixtures/shared_dof_walk/lone_shoe_direction_lever_{pf,exact}.json`): an L-shaped
/// lever of 0.1683 m x 0.00711 m pipe (E 200 GPa, G 76.92 GPa), from an anchor at the origin 0.4 m
/// along +X to n1, held on UZ by a vertical support, then up +Z to n2 (2 m), n3 (3 m), n4 (3.5 m) and
/// n5 (4 m). At n2 a friction shoe on UX, mu 0.8, takes its normal from n1's vertical support and is
/// alone on its DOF; at n3 two 50 mm gaps on UY closing either way (a group), a 60 mm and a 20 mm gap
/// on UX closing negative; at n4 a 10 mm gap on UX closing negative; at n5 a 0.2 mm gap on UX closing
/// positive. Loads: 150 kN along +X and 25 kN along -Z at n2, 500 N along +Y at n3. Beside it the
/// reader's 13-gap cap chain. Found by a seeded search over 3,000 variants of an independent
/// reader's lever (2 changed their outcome; 20 had two walk passes alike but for the direction).
///
/// At 082f92124a, before the direction was in the compared state, this model was refused on both
/// routes and in both modes, with `NONLINEAR_SUPPORT_NONCONVERGENCE` beside `SOLVER_SYSTEM_BLOCKED`:
/// "solver did not converge: after 12 iterations without settling it changed one support, or one
/// group of supports that share a degree of freedom, per pass, and at iteration 14 a state repeated,
/// a cycle; the iteration does not settle from this starting state; active-set changed supports:
/// sup_gx_pos; active-set states: cg01=active,cg02=active,cg03=inactive,cg04=inactive,cg05=inactive,
/// cg06=inactive,cg07=inactive,cg08=inactive,cg09=inactive,cg10=inactive,cg11=inactive,cg12=inactive,
/// cg13=inactive,sup_a_G=inactive,sup_gneg_y=inactive,sup_gpos_y=inactive,sup_gx_big=inactive,
/// sup_gx_pos=active,sup_gx_small=inactive,sup_shoe=sliding". Its passes 12 and 14 had equal
/// records, pieces, sliding sign (-1) and branch (+1), but the shoe slid with direction -1 at pass 12
/// (the normal's source reacting -230,000 N, outside its branch) and +1 at pass 14 (+164,286 N,
/// within it), and pass 14 would have changed another support. This test cannot run that compared
/// state; the head's replies are kept for the reviewers.
///
/// Now the walk goes on and settles at pass 17, on both routes and in both modes. Its state by
/// statics (the pressure-free sparse solve's numbers): the shoe slides along +X (+11.4575 mm) and
/// carries -mu N = -0.8 x 135,053.72 = -108,042.97 N, N being n1's vertical reaction; the 0.2 mm gap
/// at n5 holds at its clearance, bearing -13,641.60 N; every other gap is open with nothing, short
/// of its clearance in its closing sense (n3 +8.74 mm on UX against 60 and 20 mm closing negative,
/// +2.92 mm on UY against 50 mm either way; n4 +4.83 mm against 10 mm closing negative). The lever
/// is in balance: along X, 150,000 N in, out through the anchor (-28,315.43 N), the shoe and the
/// n5 gap; along Z, -25,000 N in, the vertical support +135,053.72 N and the anchor -110,053.72 N.
#[test]
fn two_passes_alike_but_for_a_lone_shoes_direction_are_not_a_cycle() {
    let fixtures = [
        ("pressure-free", include_str!("fixtures/shared_dof_walk/lone_shoe_direction_lever_pf.json")),
        ("exact", include_str!("fixtures/shared_dof_walk/lone_shoe_direction_lever_exact.json")),
    ];
    for (route, text) in fixtures {
        let doc: Value = serde_json::from_str(text).unwrap();
        for mode in MODES {
            let at = format!("{route} {mode:?}");
            let env = solve(&doc, mode);
            assert_eq!(env["status"]["mechanics"], "MECHANICS_SOLVED", "{at}: {}", env["diagnostics"]);
            assert_eq!(passes(&env), 17.0, "{at}: the walk begins at pass 12 and settles at pass 17");
            assert_eq!(bare_state(&env, "sup_shoe"), "sliding", "{at}");
            assert_eq!(bare_state(&env, "sup_gx_pos"), "active", "{at}");
            let force = |id: &str| row(&env, "nonlinear_support_final_reaction", id);
            let u = |id: &str| row(&env, "nonlinear_support_final_displacement", id);
            let normal = row(&env, "nonlinear_support_friction_normal_reaction_derived", "sup_shoe");
            close(normal, component(&env, "sup_norm", "Fz"), &format!("{at}: the shoe's normal is n1's vertical reaction"));
            assert!(u("sup_shoe") > 0.0, "{at}: the shoe slips along +X: {}", u("sup_shoe"));
            close(force("sup_shoe"), -0.8 * normal, &format!("{at}: the shoe slides at mu N against its slip"));
            close(u("sup_gx_pos"), 0.2, &format!("{at}: the n5 gap at its clearance"));
            assert!(force("sup_gx_pos") < 0.0, "{at}: the n5 gap bears against +X: {}", force("sup_gx_pos"));
            for (id, clearance_mm, closes_positive) in [("sup_gx_big", 60.0, false), ("sup_a_G", 20.0, false), ("sup_gx_small", 10.0, false), ("sup_gpos_y", 50.0, true), ("sup_gneg_y", 50.0, false)] {
                assert_eq!(bare_state(&env, id), "inactive", "{at}: {id}");
                assert!(force(id).abs() <= 1e-9 * 150_000.0, "{at}: {id} open carries nothing: {}", force(id));
                let toward = if closes_positive { u(id) } else { -u(id) };
                assert!(toward < clearance_mm, "{at}: {id} short of its clearance: {}", u(id));
            }
            for k in 1..=13 {
                assert_eq!(bare_state(&env, &format!("cg{k:02}")), "inactive", "{at}: cg{k:02}");
            }
            let along_x = 150_000.0 + component(&env, "sup_anc", "Fx") + force("sup_shoe") + force("sup_gx_pos");
            assert!(along_x.abs() <= 1e-6 * 150_000.0, "{at}: the lever in balance along X: {along_x}");
            let along_z = -25_000.0 + component(&env, "sup_anc", "Fz") + component(&env, "sup_norm", "Fz");
            assert!(along_z.abs() <= 1e-6 * 150_000.0, "{at}: the lever in balance along Z: {along_z}");
        }
    }
}

/// An independent reader's lever (round 1 of PR #672; `fixtures/shared_dof_walk/readers_lever_pf.json`):
/// the lever above with its shoe at mu 0.3, the normal's support 0.2 m from the anchor, gaps of 30,
/// 5 and 0.1 mm on UX and no 20 mm gap or cap chain, under 100 kN along +X and 100 kN along -Z at n2
/// and 500 N along +Y at n3. The walk begins at a repeat at pass 7. Passes 8 and 11 have equal
/// records, pieces, sliding sign and branch, but the shoe's direction is -1 at pass 8 and +1 at pass
/// 11; pass 11 settles, so the outcome was the same before the direction was compared. Settled at
/// pass 11 in both modes: the shoe sliding along +X (+6.97 mm) at -0.3 x 244,610.25 = -73,383.07 N,
/// the 0.1 mm gap at n5 holding, every other gap open.
#[test]
fn an_independent_readers_lever_settles_at_the_pass_its_old_compared_state_repeats() {
    let doc: Value = serde_json::from_str(include_str!("fixtures/shared_dof_walk/readers_lever_pf.json")).unwrap();
    for mode in MODES {
        let at = format!("{mode:?}");
        let env = solve(&doc, mode);
        assert_eq!(env["status"]["mechanics"], "MECHANICS_SOLVED", "{at}: {}", env["diagnostics"]);
        assert_eq!(passes(&env), 11.0, "{at}");
        for (id, expected) in [("sup_shoe", "sliding"), ("sup_gx_pos", "active"), ("sup_gx_big", "inactive"), ("sup_gx_small", "inactive"), ("sup_gpos_y", "inactive"), ("sup_gneg_y", "inactive")] {
            assert_eq!(bare_state(&env, id), expected, "{at}: {id}");
        }
        let normal = row(&env, "nonlinear_support_friction_normal_reaction_derived", "sup_shoe");
        close(normal, component(&env, "sup_norm", "Fz"), &format!("{at}: the shoe's normal is n1's vertical reaction"));
        assert!(row(&env, "nonlinear_support_final_displacement", "sup_shoe") > 0.0, "{at}: the shoe slips along +X");
        close(row(&env, "nonlinear_support_final_reaction", "sup_shoe"), -0.3 * normal, &format!("{at}: the shoe slides at mu N against its slip"));
        close(row(&env, "nonlinear_support_final_displacement", "sup_gx_pos"), 0.1, &format!("{at}: the n5 gap at its clearance"));
    }
}
