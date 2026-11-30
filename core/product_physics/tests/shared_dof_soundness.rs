//! DEL-04-04 REQ-014: each nonlinear support at a shared degree of freedom is published
//! on its own force WITH THE STATE ITS LAW GIVES THAT FORCE, decided once (the group's
//! allocation) and read by the labels, the derived normals and the final re-check. These
//! are the first-round reviews' defects, each as the model that showed it, on both
//! routes and in both solver modes:
//!
//! - opposed stops at one position (a rest beside a hold-down, both at the ground): the
//!   stop that bears the reaction is active and carries it, the other is inactive with
//!   exact zero, in either model order and for either load sign (the first review's B1;
//!   the second's F-2);
//! - a friction support whose normal is a grouped hold-down's reaction takes that
//!   support's own force, also when the friction support is alone on its degree of
//!   freedom (the second review's F-3);
//! - a grouped friction support sliding on a normal derived from a rigid restraint
//!   carries mu*N against its slip, also from a start that enters it sliding (the first
//!   review's B3; the second's F-1);
//! - a grouped friction support whose derived normal is exactly zero is inactive with
//!   exact zero, and the case solves (the second review's F-4);
//! - a pass whose applied sliding force was formed from a source's record that the pass
//!   then changed is no evidence against the group's piece: the case goes on to the
//!   lawful state (the six starts the first soundness commit refused).
//!
//! The expected values are statics of the model, or the first review's independent
//! derivation (its `rigid-normal.py`), stated beside each.
use open_pipe_stress_product_physics::{run_linear_static_preview_value_with_mode, PreviewSolverMode, MODEL_SCHEMA_VERSION};
use serde_json::{json, Value};

const MODES: [PreviewSolverMode; 2] = [PreviewSolverMode::SparseInteractive, PreviewSolverMode::DenseScrutiny];
const PROV: &str = "invented shared-DOF soundness model";
const CASE: &str = "case:sound";

fn q(value: f64, unit: &str) -> Value {
    json!({"value": value, "unit": unit})
}

/// A cantilever of length `length` along +X, anchored at node A, tip node S.
fn document(exact: bool, length: f64, od: f64, wall: f64, nu: f64, supports: Vec<Value>, loads: &[(&str, f64)]) -> Value {
    let mut section = json!({"outside_diameter": q(od, "m"), "wall_thickness": q(wall, "m")});
    let material = if exact {
        section["mill_tolerance"] = q(0.0, "m");
        section["corrosion_allowance"] = q(0.0, "m");
        json!({"id": "material:m", "constitutive_basis": "homogeneous_isotropic_E_nu_v1", "elastic_modulus": q(2.0e11, "Pa"), "poisson_ratio": q(nu, "1"), "provenance": PROV})
    } else {
        json!({"id": "material:m", "elastic_modulus": q(2.0e11, "Pa"), "shear_modulus": q(2.0e11 / (2.0 * (1.0 + nu)), "Pa"), "provenance": PROV})
    };
    let mut all = vec![json!({"id": "support:anchor", "node": "node:A", "family": "anchor", "restraints": ["UX", "UY", "UZ", "RX", "RY", "RZ"], "provenance": PROV})];
    all.extend(supports);
    let primitive_loads: Vec<Value> = loads
        .iter()
        .enumerate()
        .map(|(k, (direction, value))| json!({"id": format!("load:{k}"), "category": "concentrated_force", "target": {"type": "node", "node": "node:S"},
            "direction": direction, "magnitude": q(*value, "N"), "dimension": "force", "provenance": PROV}))
        .collect();
    let mut case = json!({"id": CASE, "primitive_loads": primitive_loads, "provenance": PROV});
    if exact {
        case["pressure_regions"] = json!([]);
    }
    let mut model = json!({"schema_version": MODEL_SCHEMA_VERSION, "document_kind": "openpipestress.product_preview.model",
        "project": {"id": "project:shared-dof-soundness", "units": {"length": "m", "force": "N", "angle": "rad", "pressure": "Pa", "stress": "Pa", "temperature": "degC"}},
        "analysis_status": {"mechanics": "ready_for_preview_diagnostics", "rule_check": "not_performed_user_rule_inputs_missing", "professional_acceptance": "not_provided"},
        "nodes": [{"id": "node:A", "position": {"x": 0.0, "y": 0.0, "z": 0.0}, "provenance": PROV}, {"id": "node:S", "position": {"x": length, "y": 0.0, "z": 0.0}, "provenance": PROV}],
        "pipe_segments": [{"id": "pipe:AS", "from": "node:A", "to": "node:S", "section": section, "material": "material:m", "y_reference": {"x": 0.0, "y": 1.0, "z": 0.0}, "provenance": PROV}],
        "materials": [material], "supports": all, "components": [], "load_cases": [case], "combinations": []});
    if exact {
        model["pressure_contract"] = json!({"version": "3.0.0", "mode": "exact_pressure_v3", "shear_model": "euler_bernoulli"});
    }
    json!({"model": model, "materials": []})
}

fn nonlinear(id: &str, record: Value) -> Value {
    json!({"id": format!("support:{id}"), "node": "node:S", "family": "nonlinear", "restraints": [], "nonlinear": record, "provenance": PROV})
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
    let basis = rows[0]["metadata"]["basis"].as_str().unwrap();
    basis.split("final_state=").nth(1).unwrap().split(';').next().unwrap().to_string()
}

fn force(envelope: &Value, id: &str) -> f64 {
    row(envelope, "nonlinear_support_final_reaction", &format!("support:{id}"))
}

fn solved(envelope: &Value, at: &str) {
    assert_eq!(envelope["status"]["mechanics"], "MECHANICS_SOLVED", "{at}: {}", envelope["diagnostics"]);
}

fn close(actual: f64, expected: f64, at: &str) {
    assert!((actual - expected).abs() <= 1e-6 * expected.abs().max(1.0), "{at}: {actual} != {expected}");
}

/// Opposed stops at one position: a rest (one-way, bearing a positive reaction) and a
/// hold-down (lift-off, bearing a negative one) at the tip's UY, both at the ground. The
/// tip is held at u = 0 whichever bears, so the two carry the tip's whole reaction R,
/// and only the one whose sense R has can carry it: under +5000 N (R = -5000 N) the
/// hold-down, under -5000 N the rest. The other is inactive with exact zero. Both model
/// orders, both starts the first review used, both load signs.
#[test]
fn the_stop_that_bears_is_active_and_the_other_is_inactive_with_zero() {
    let rest = |start: &str| nonlinear("rest", json!({"behavior": "one_way", "dof": "UY", "initial_state": start, "active_when": "positive_reaction"}));
    let hold = |start: &str| nonlinear("hold", json!({"behavior": "lift_off", "dof": "UY", "initial_state": start, "contact_when": "negative_reaction"}));
    for exact in [true, false] {
        for (load, bearer, idle) in [(5000.0, "hold", "rest"), (-5000.0, "rest", "hold")] {
            for (rest_start, hold_start) in [("active", "inactive"), ("inactive", "active"), ("active", "active")] {
                for order in 0..2 {
                    let supports = if order == 0 { vec![rest(rest_start), hold(hold_start)] } else { vec![hold(hold_start), rest(rest_start)] };
                    let doc = document(exact, 1.0, 0.12, 0.01, 0.3, supports, &[("global_y", load)]);
                    for mode in MODES {
                        let at = format!("exact={exact} load={load} start=({rest_start},{hold_start}) order={order} {mode:?}");
                        let env = solve(&doc, mode);
                        solved(&env, &at);
                        assert_eq!(state(&env, bearer), "active", "{at}");
                        assert_eq!(state(&env, idle), "inactive", "{at}");
                        close(force(&env, bearer), -load, &at);
                        assert_eq!(force(&env, idle), 0.0, "{at}: the stop that does not bear carries exact zero");
                    }
                }
            }
        }
    }
}

/// A friction support on UY whose normal is the hold-down's reaction on UZ, the rest and
/// the hold-down sharing UZ (the second review's model: 12 m cantilever, OD 0.25 m, wall
/// 1/64 m, nu 0.25). Under +5000 N on UZ the hold-down bears -5000 N, so the normal is
/// 5000 N and the capacity mu*N = 1500 N; under +500 N on UY the friction support
/// sticks and carries -500 N. The normal row is the hold-down's own force, read from the
/// allocation, not the absolute nodal reaction and not a label that says it is released.
#[test]
fn a_normal_taken_from_a_grouped_stop_is_that_stops_own_force() {
    for exact in [true, false] {
        let doc = document(exact, 12.0, 0.25, 1.0 / 64.0, 0.25, vec![
            nonlinear("rest-z", json!({"behavior": "one_way", "dof": "UZ", "initial_state": "active", "active_when": "positive_reaction"})),
            nonlinear("hold-z", json!({"behavior": "one_way", "dof": "UZ", "initial_state": "active", "active_when": "negative_reaction"})),
            nonlinear("fric-y", json!({"behavior": "friction", "dof": "UY", "initial_state": "sticking", "friction_coefficient": q(0.3, "1"),
                "normal_reaction_source": {"support_ref": "support:hold-z", "dof": "UZ"}})),
        ], &[("global_z", 5000.0), ("global_y", 500.0)]);
        for mode in MODES {
            let at = format!("exact={exact} {mode:?}");
            let env = solve(&doc, mode);
            solved(&env, &at);
            assert_eq!(state(&env, "hold-z"), "active", "{at}");
            assert_eq!(state(&env, "rest-z"), "inactive", "{at}");
            close(force(&env, "hold-z"), -5000.0, &at);
            assert_eq!(force(&env, "rest-z"), 0.0, "{at}");
            close(row(&env, "nonlinear_support_friction_normal_reaction_derived", "support:fric-y"), 5000.0, &at);
            assert_eq!(state(&env, "fric-y"), "sticking", "{at}");
            close(force(&env, "fric-y"), -500.0, &at);
        }
    }
}

/// A grouped friction support (mu 0.3) beside a +1 mm upper gap on the tip's UY, its
/// normal derived from a rigid guide on UZ under -10,000 N (so N = 10,000 N and
/// mu*N = 3000 N), +10,000 N on UY (the first review's model: 1 m cantilever, OD 0.12 m,
/// wall 0.01 m). The gap holds the tip at +1 mm; the friction support slides along +UY
/// and carries -3000 N; the gap carries the rest, -3837.986994 N (the first review's
/// independent derivation). From every start, including the one that enters the gap
/// active and the shoe sliding, whose first pass cannot yet form the derived force.
#[test]
fn a_grouped_shoe_on_a_rigid_derived_normal_carries_mu_n_from_every_start() {
    for exact in [true, false] {
        for (gap_start, shoe_start) in [("active", "sliding"), ("inactive", "sliding"), ("inactive", "sticking"), ("active", "sticking"), ("inactive", "inactive"), ("active", "inactive")] {
            let doc = document(exact, 1.0, 0.12, 0.01, 0.3, vec![
                json!({"id": "support:guide-z", "node": "node:S", "family": "guide", "restraints": ["UZ"], "provenance": PROV}),
                nonlinear("gap", json!({"behavior": "gap", "dof": "UY", "initial_state": gap_start, "closes_when": "positive_displacement", "gap": q(0.001, "m")})),
                nonlinear("shoe", json!({"behavior": "friction", "dof": "UY", "initial_state": shoe_start, "friction_coefficient": q(0.3, "1"),
                    "normal_reaction_source": {"support_ref": "support:guide-z", "dof": "UZ"}})),
            ], &[("global_z", -10000.0), ("global_y", 10000.0)]);
            for mode in MODES {
                let at = format!("exact={exact} start=({gap_start},{shoe_start}) {mode:?}");
                let env = solve(&doc, mode);
                solved(&env, &at);
                close(row(&env, "global_nodal_displacement_y", "node:S"), 1.0, &at);
                close(row(&env, "nonlinear_support_friction_normal_reaction_derived", "support:shoe"), 10000.0, &at);
                assert_eq!(state(&env, "shoe"), "sliding", "{at}");
                close(force(&env, "shoe"), -3000.0, &at);
                assert_eq!(state(&env, "gap"), "active", "{at}");
                close(force(&env, "gap"), -3837.986994161871, &at);
            }
        }
    }
}

/// A grouped friction support whose derived normal is exactly zero (its rigid source on
/// UZ carries nothing: no load on UZ) beside a +1 mm upper gap, +5000 N on UY (the second
/// review's model). Its capacity is zero: it is inactive with exact zero, the gap holds
/// the tip at +1 mm and carries the whole reaction, and the case solves (it was refused at
/// the final re-check, which judged "bears" by another rule than the loop).
#[test]
fn a_grouped_shoe_on_a_zero_derived_normal_is_inactive_and_the_case_solves() {
    for exact in [true, false] {
        let doc = document(exact, 12.0, 0.25, 1.0 / 64.0, 0.25, vec![
            json!({"id": "support:lin-z", "node": "node:S", "family": "guide", "restraints": ["UZ"], "provenance": PROV}),
            nonlinear("gap-pos", json!({"behavior": "gap", "dof": "UY", "initial_state": "inactive", "closes_when": "positive_displacement", "gap": q(0.001, "m")})),
            nonlinear("fric-y", json!({"behavior": "friction", "dof": "UY", "initial_state": "sticking", "friction_coefficient": q(0.3, "1"),
                "normal_reaction_source": {"support_ref": "support:lin-z", "dof": "UZ"}})),
        ], &[("global_y", 5000.0)]);
        for mode in MODES {
            let at = format!("exact={exact} {mode:?}");
            let env = solve(&doc, mode);
            solved(&env, &at);
            assert_eq!(row(&env, "nonlinear_support_friction_normal_reaction_derived", "support:fric-y"), 0.0, "{at}");
            assert_eq!(state(&env, "fric-y"), "inactive", "{at}");
            assert_eq!(force(&env, "fric-y"), 0.0, "{at}");
            assert_eq!(state(&env, "gap-pos"), "active", "{at}");
            close(row(&env, "global_nodal_displacement_y", "node:S"), 1.0, &at);
            let total = force(&env, "gap-pos");
            assert!(total < 0.0 && total > -5000.0, "{at}: the gap carries the load less the beam's share, {total}");
        }
    }
}

/// The first review's derived-30000-2500 model: a 0.12 m by 0.01 m pipe from the anchor to
/// a tip at (0.9, 0.4, 0.35) m, +30,000 N in Y and +2,500 N in Z at the tip. On the tip's
/// UY a +1 mm gap (near), a -1 mm gap (far) and a friction shoe (mu 0.55) whose normal is
/// the reaction of a lift-off rest on UZ, alone on its DOF. The +2,500 N lifts the tip off
/// the rest, so the normal is zero and the shoe is inactive; the near gap holds the tip at
/// +1 mm. From a start with the rest bearing, the second pass's solve still applies the
/// shoe's sliding force formed from the rest's starting record (mu times about 2,024 N);
/// that pass does not converge, and the next one applies none. The state and pass counts
/// are those of the commit before the first soundness repair (3377c693a9), where the law
/// check accepts the published state; the published solve carries no sliding force.
#[test]
fn a_stale_sliding_force_does_not_move_the_group_and_the_case_solves() {
    let starts: [([&str; 4], f64); 6] = [
        (["inactive", "inactive", "inactive", "inactive"], 3.0),
        (["inactive", "inactive", "inactive", "active"], 3.0),
        (["inactive", "inactive", "sliding", "inactive"], 3.0),
        (["inactive", "inactive", "sliding", "active"], 3.0),
        (["active", "inactive", "inactive", "active"], 2.0),
        (["active", "inactive", "sliding", "active"], 2.0),
    ];
    for exact in [true, false] {
        for ([near, far, shoe, rest], passes) in starts {
            let mut doc = document(exact, 1.0, 0.12, 0.01, 0.25, vec![
                nonlinear("near", json!({"behavior": "gap", "dof": "UY", "initial_state": near, "closes_when": "positive_displacement", "gap": q(0.001, "m")})),
                nonlinear("far", json!({"behavior": "gap", "dof": "UY", "initial_state": far, "closes_when": "negative_displacement", "gap": q(0.001, "m")})),
                nonlinear("shoe", json!({"behavior": "friction", "dof": "UY", "initial_state": shoe, "friction_coefficient": q(0.55, "1"),
                    "normal_reaction_source": {"support_ref": "support:rest", "dof": "UZ"}})),
                nonlinear("rest", json!({"behavior": "lift_off", "dof": "UZ", "initial_state": rest, "contact_when": "positive_reaction"})),
            ], &[("global_y", 30000.0), ("global_z", 2500.0)]);
            doc["model"]["nodes"][1]["position"] = json!({"x": 0.9, "y": 0.4, "z": 0.35});
            for mode in MODES {
                let at = format!("exact={exact} start=({near},{far},{shoe},{rest}) {mode:?}");
                let env = solve(&doc, mode);
                solved(&env, &at);
                assert_eq!(row(&env, "nonlinear_support_active_set_iteration_count", "nonlinear_supports"), passes, "{at}");
                assert_eq!(state(&env, "near"), "active", "{at}");
                assert_eq!(state(&env, "far"), "inactive", "{at}");
                assert_eq!(state(&env, "shoe"), "inactive", "{at}");
                assert_eq!(state(&env, "rest"), "inactive", "{at}");
                close(row(&env, "global_nodal_displacement_y", "node:S"), 1.0, &at);
                assert_eq!(row(&env, "nonlinear_support_friction_normal_reaction_derived", "support:shoe"), 0.0, "{at}");
                assert_eq!(force(&env, "shoe"), 0.0, "{at}: the published solve carries no sliding force on the inactive shoe");
                assert_eq!(force(&env, "far"), 0.0, "{at}");
                assert!(force(&env, "rest").abs() <= 1e-9 * 30000.0, "{at}: the lifted rest carries nothing");
                assert!(force(&env, "near") < 0.0, "{at}: the near gap holds the tip against the +Y load");
            }
        }
    }
}

/// DEL-04-04 AC-005 (and REQ-014's "a group's stops are at their entered clearances, which are
/// not negative, and its law is never inconsistent"): a gap with a negative clearance is
/// refused with a blocking finding that names the support, alone on its DOF and in a group,
/// on both routes and in both modes; nothing is published. A clearance of zero is admitted.
#[test]
fn a_negative_gap_clearance_is_refused_naming_the_support() {
    let gap = |id: &str, clearance: f64, closes: &str| nonlinear(id, json!({"behavior": "gap", "dof": "UY", "initial_state": "inactive", "closes_when": closes, "gap": q(clearance, "m")}));
    for exact in [true, false] {
        for (name, supports) in [
            ("alone", vec![gap("neg", -0.001, "positive_displacement")]),
            ("in a group", vec![gap("neg", -0.001, "positive_displacement"), gap("other", 0.001, "negative_displacement")]),
        ] {
            let doc = document(exact, 1.0, 0.12, 0.01, 0.3, supports, &[("global_y", 1000.0)]);
            for mode in MODES {
                let at = format!("{name} exact={exact} {mode:?}");
                let env = solve(&doc, mode);
                assert_eq!(env["status"]["mechanics"], "MODEL_INCOMPLETE", "{at}");
                assert!(env["results"].as_array().unwrap().is_empty(), "{at}: nothing is published");
                let blocking: Vec<&Value> = env["diagnostics"].as_array().unwrap().iter().filter(|d| d["severity"] == "blocking").collect();
                assert_eq!(blocking.len(), 1, "{at}: {blocking:?}");
                assert_eq!(blocking[0]["code"], "NONLINEAR_SUPPORT_INPUT_INVALID", "{at}");
                assert_eq!(blocking[0]["affected_refs"], json!(["support:neg"]), "{at}: the finding names the support");
                assert!(blocking[0]["message"].as_str().unwrap().contains("gap clearance must be nonnegative"), "{at}: {}", blocking[0]["message"]);
            }
        }
        let zero = document(exact, 1.0, 0.12, 0.01, 0.3, vec![gap("zero", 0.0, "positive_displacement")], &[("global_y", 1000.0)]);
        for mode in MODES {
            assert_eq!(solve(&zero, mode)["status"]["mechanics"], "MECHANICS_SOLVED", "a zero clearance is admitted, exact={exact} {mode:?}");
        }
    }
}
