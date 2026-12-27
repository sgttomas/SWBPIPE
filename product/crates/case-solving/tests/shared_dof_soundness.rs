//! DEL-04-04 REQ-014: each nonlinear support at a shared degree of freedom, where its rows
//! are published, is published on its own force WITH THE STATE ITS LAW GIVES THAT FORCE,
//! decided once (the group's allocation) and read by the labels, the derived normals and
//! the final re-check. These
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
//! - a spring on the group's degree of freedom is part of the structure: the reaction the
//!   group judges is what its nonlinear supports carry, whether the spring carries nothing
//!   (the shoe sticks at u = 0) or carries force beside a sliding shoe and a gap at its seat
//!   (independent reviews).
//! - free groups that independent reviews brought (two opposite open gaps; a shoe of
//!   0.002 N beside an open gap): each open member carries exact zero and the slider -mu N;
//! - a lone shoe beside a stiff stub publishes as main does, its rows bit for bit.
//! - a grouped shoe on a normal derived beside a stiff stub settles, its acting force within
//!   a regression pin near what it measures (DEL-04-04, Convergence);
//! - a stop that holds is never published inactive with its remainder dropped: a shoe on two
//!   axes beside a gap, free, pushed onto the gap and at the tie between, by statics.
//! - a group member whose own record also restrains a degree of freedom a spring acts on is
//!   withheld on the pressure-free route (its reaction and action rows; its state and its
//!   displacement are published), and its force published on the exact route.
//!
//! The expected values are statics of the model, or the first review's independent
//! derivation (its `rigid-normal.py`), stated beside each.
use open_pipe_stress_product_physics::{run_linear_static_preview_value_with_mode, PreviewSolverMode, MODEL_SCHEMA_VERSION};
use serde_json::{json, Value};

#[path = "common/iteration_cap_chain.rs"]
mod iteration_cap_chain;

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

/// A spring's reaction row at the tip, in the case's basis.
fn component(envelope: &Value, id: &str, comp: &str) -> f64 {
    let rows: Vec<&Value> = envelope["results"].as_array().unwrap().iter()
        .filter(|r| r["kind"] == "support_reaction_component_v2" && r["entity_ref"] == id && r["metadata"]["component"] == comp && r["basis_ref"]["ref_id"] == CASE).collect();
    assert_eq!(rows.len(), 1, "{id} {comp}");
    rows[0]["value"].as_f64().unwrap()
}

/// A spring at the tip on `dof`, in either form a record may take (its DOF named among its
/// restraints, or not).
fn spring(dof: &str, k: f64, named: bool) -> Value {
    let restraints = if named { json!([dof]) } else { json!([]) };
    json!({"id": "support:spring", "node": "node:S", "family": "spring", "restraints": restraints, "stiffness": {"dof": dof, "value": q(k, "N/m")}, "provenance": PROV})
}

const STARTS: [(&str, &str); 4] = [("inactive", "sliding"), ("inactive", "sticking"), ("active", "sliding"), ("active", "sticking")];

/// A soft spring on the group's DOF (independent reviews): a 6 m cantilever
/// (OD 0.12 m, wall 0.01 m, E 200 GPa, so I = pi/64 (0.12^4 - 0.10^4) = 5.2700e-6 m^4 and the
/// tip stiffness k_b = 3EI/L^3 = 14 638.95 N/m), +500 N on the tip's UZ, where a gap closing on
/// positive displacement (2 mm), a friction shoe and a spring act: mu 0.25 on 12 000 N (capacity
/// 3000 N) beside 125 N/m, and mu 0.3 on 10 000 N (capacity 3000 N) beside 100 N/m with the
/// spring's DOF not named among its restraints. By statics the shoe sticks at u = 0 and carries
/// -500 N (|500| <= 3000), the gap is open with 0, the spring carries 0 and the anchor 0. Sliding
/// either way would need u of the wrong sign ((500 -/+ 3000)/(k_b + k_s)); the gap closed at
/// +2 mm with the shoe sliding would need the gap to pull about +2530 N, which a gap closing on
/// positive displacement cannot. The spring is in the structure's stiffness, so the reaction
/// the group judges is what the nonlinear supports carry. Every start of the gap and the shoe
/// (the reviews' is the gap inactive, the shoe sliding), both routes and modes; the same
/// without the spring.
#[test]
fn a_spring_on_the_groups_dof_leaves_the_shoe_sticking() {
    for (mu, normal, k, named) in [(0.25, 12000.0, 125.0, true), (0.3, 10000.0, 100.0, false)] {
        for exact in [true, false] {
            for with_spring in [true, false] {
                for (gap0, shoe0) in STARTS {
                    let mut supports = vec![
                        nonlinear("stop", json!({"behavior": "gap", "dof": "UZ", "initial_state": gap0, "closes_when": "positive_displacement", "gap": q(0.002, "m")})),
                        nonlinear("shoe", json!({"behavior": "friction", "dof": "UZ", "initial_state": shoe0, "friction_coefficient": q(mu, "1"), "normal_reaction": q(normal, "N")})),
                    ];
                    if with_spring {
                        supports.push(spring("UZ", k, named));
                    }
                    let doc = document(exact, 6.0, 0.12, 0.01, 0.25, supports, &[("global_z", 500.0)]);
                    let passes = match (gap0, shoe0) {
                        ("inactive", "sliding") => 3.0,
                        ("active", "sliding") => 2.0,
                        _ => 1.0,
                    };
                    for mode in MODES {
                        let at = format!("mu={mu} k={k} exact={exact} spring={with_spring} start={gap0}/{shoe0} {mode:?}");
                        let env = solve(&doc, mode);
                        solved(&env, &at);
                        assert_eq!(row(&env, "nonlinear_support_active_set_iteration_count", "nonlinear_supports"), passes, "{at}");
                        assert_eq!(state(&env, "shoe"), "sticking", "{at}");
                        close(force(&env, "shoe"), -500.0, &at);
                        assert_eq!(state(&env, "stop"), "inactive", "{at}");
                        assert_eq!(force(&env, "stop"), 0.0, "{at}");
                        assert!(row(&env, "global_nodal_displacement_z", "node:S").abs() <= 1e-9, "{at}");
                        if with_spring {
                            assert_eq!(component(&env, "support:spring", "Fz").abs(), 0.0, "{at}: the spring carries nothing at u = 0");
                        }
                        assert!(component(&env, "support:anchor", "Fz").abs() <= 1e-6, "{at}: the anchor carries nothing");
                    }
                }
            }
        }
    }
}

/// A spring that carries force beside the group (an independent review): a 1 m
/// cantilever (I as above, k_b = 3EI/L^3 = 3 162 013.0 N/m) with a 1000 N/m spring, a gap
/// closing on positive displacement (1 mm) and a friction shoe (mu 0.3 on 10 000 N, capacity
/// 3000 N) at the tip's UY. Sticking would need the shoe to carry the whole load, beyond its
/// capacity, so the shoe slides on positive u and carries -3000 N; then (k_b + k_s) u = P - 3000
/// while the gap is open. The tie load is the review's, P = 3000 + (k_b + k_s) x 1 mm =
/// 6163.0130058381255 N, at which u is the seat itself:
/// - P - 50: u = 3113.013 / 3 163 013 m = 0.984192 mm < 1 mm, the gap open with 0, the spring
///   -k_s u = -0.984192 N, the anchor -k_b u = -3112.0288 N;
/// - P + 50: u would pass the seat, so the gap is closed at u = 1 mm carrying -50 N, the spring
///   -1 N and the anchor -3162.013 N;
/// - P and the loads within a few units in its last place: u = 1 mm at the seat, the gap
///   carrying 0 to rounding in either state, the spring -1 N, the anchor -3162.013 N. The
///   reaction the group judges is the nonlinear supports' -3000 N; the beam and the spring
///   carry the rest.
/// At the tie the tests are exact (DEL-04-04, the classification paragraph): where u equals the
/// seat and the total at the seat exceeds -3000 N by rounding, neither state is accepted and the
/// case is refused as a cycle. Measured at this head, every start refusing alike, by units in the
/// last place of P: on the exact route the dense mode refuses at 0 and both modes at +1; on the
/// pressure-free route the sparse mode refuses at +3 and the dense mode at +4 and +5. A refusal is
/// allowed exactly there, as a cycle with no rows; at -1 to +7 elsewhere, and at P -/+ 50, every
/// start publishes the state above, on both routes and in both modes.
#[test]
fn a_spring_carrying_force_beside_the_group_is_part_of_the_structure() {
    let k_b = 3.0 * 2.0e11 * std::f64::consts::PI / 64.0 * (0.12f64.powi(4) - 0.10f64.powi(4));
    let tie = 6163.013_005_838_125_5_f64;
    let ulps = |n: i64| f64::from_bits((tie.to_bits() as i64 + n) as u64);
    // (load, the gap's force by statics, units in the last place from the tie or None away from it)
    let mut loads = vec![(tie - 50.0, 0.0, None), (tie + 50.0, -50.0, None)];
    loads.extend((-1..=7).map(|n| (ulps(n), 0.0, Some(n))));
    // Where the measured refusals are: (exact route, units in the last place, dense mode).
    // Why: The second set is the replay route. The ordinary route refuses at the first set, with or without a contract.
    let refused_at = |exact: bool, n: i64, dense: bool| match (exact || !cfg!(swbpipe_replay), n) {
        (true, 0) => dense,
        (true, 1) => true,
        (false, 3) => !dense,
        (false, 4 | 5) => dense,
        _ => false,
    };
    for (load, gap_force, at_tie) in loads {
        let u = ((load - 3000.0) / (k_b + 1000.0)).min(0.001);
        for exact in [true, false] {
            for (gap0, shoe0) in STARTS {
                let supports = vec![
                    spring("UY", 1000.0, false),
                    nonlinear("stop", json!({"behavior": "gap", "dof": "UY", "initial_state": gap0, "closes_when": "positive_displacement", "gap": q(0.001, "m")})),
                    nonlinear("shoe", json!({"behavior": "friction", "dof": "UY", "initial_state": shoe0, "friction_coefficient": q(0.3, "1"), "normal_reaction": q(10000.0, "N")})),
                ];
                let doc = document(exact, 1.0, 0.12, 0.01, 0.25, supports, &[("global_y", load)]);
                for mode in MODES {
                    let at = format!("P={load:?} exact={exact} start={gap0}/{shoe0} {mode:?}");
                    let env = solve(&doc, mode);
                    if env["status"]["mechanics"] != "MECHANICS_SOLVED" {
                        let dense = matches!(mode, PreviewSolverMode::DenseScrutiny);
                        assert!(at_tie.is_some_and(|n| refused_at(exact, n, dense)), "{at}: refused away from the measured tie: {}", env["diagnostics"]);
                        let cycle = env["diagnostics"].as_array().unwrap().iter().any(|d| d["code"] == "NONLINEAR_SUPPORT_NONCONVERGENCE" && d["message"].as_str().unwrap().contains("a state repeated again, a cycle"));
                        assert!(cycle, "{at}: refused, but not as a cycle: {}", env["diagnostics"]);
                        assert!(env["results"].as_array().is_none_or(|r| r.is_empty()), "{at}: a refused case publishes no row");
                        continue;
                    }
                    solved(&env, &at);
                    assert_eq!(state(&env, "shoe"), "sliding", "{at}");
                    close(force(&env, "shoe"), -3000.0, &at);
                    close(component(&env, "support:shoe", "Fy"), -3000.0, &at);
                    if at_tie.is_some() {
                        assert!(force(&env, "stop").abs() <= 1e-6, "{at}: the gap at its seat carries 0");
                    } else {
                        assert_eq!(state(&env, "stop"), if gap_force == 0.0 { "inactive" } else { "active" }, "{at}");
                        close(force(&env, "stop"), gap_force, &at);
                    }
                    close(component(&env, "support:stop", "Fy"), gap_force, &at);
                    close(row(&env, "global_nodal_displacement_y", "node:S"), u * 1000.0, &at);
                    close(component(&env, "support:spring", "Fy"), -1000.0 * u, &at);
                    close(component(&env, "support:anchor", "Fy"), -k_b * u, &at);
                }
            }
        }
    }
}

/// A review model committed under `tests/fixtures/shared_dof_reviews` (ids and numbers as the
/// reviews entered them; provenance neutral).
fn review_model(name: &str) -> Value {
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join(format!("tests/fixtures/shared_dof_reviews/{name}"));
    serde_json::from_str(&std::fs::read_to_string(&path).unwrap()).unwrap()
}

/// Every row of `kind` for `entity` (and `component`, if given) in `case`.
fn rows_of<'a>(envelope: &'a Value, case: &str, kind: &str, entity: &str, component: Option<&str>) -> Vec<&'a Value> {
    envelope["results"].as_array().unwrap().iter()
        .filter(|r| r["kind"] == kind && r["entity_ref"] == entity && r["basis_ref"]["ref_id"] == case && component.is_none_or(|c| r["metadata"]["component"] == c))
        .collect()
}

fn one(envelope: &Value, case: &str, kind: &str, entity: &str, component: Option<&str>) -> Value {
    let rows = rows_of(envelope, case, kind, entity, component);
    assert_eq!(rows.len(), 1, "{kind} {entity} {component:?}");
    rows[0].clone()
}

/// A lone friction shoe beside a stiff stub (a 10 m pipe, a 0.05 m stub of OD 0.5 m, the shoe of
/// capacity 0.3 x 1000 = 300 N on UX at the pipe's end, 1000 N along and 100 N across at the
/// stub's end): a support alone on its degree of freedom takes main's path, so this change
/// publishes it as main does. Pinned against main 68ff7e780c's release runner on both routes and
/// in both modes: the status, the number of result rows, and every support, nonlinear-support and
/// nodal-displacement row with its value bit for bit. (The whole replies were compared byte for
/// byte, head against main, when this was captured; a whole-reply fixture would be 3 to 4 MB.)
#[test]
fn a_lone_shoe_beside_a_stiff_stub_publishes_as_main_does() {
    let expected: Value = review_model("lone_shoe_beside_stiff_stub_main_rows.json");
    for route in ["pf", "exact"] {
        let doc = review_model(&format!("lone_shoe_beside_stiff_stub_{route}.json"));
        for (mode, name) in [(PreviewSolverMode::SparseInteractive, "sparse_interactive"), (PreviewSolverMode::DenseScrutiny, "dense_scrutiny")] {
            let at = format!("{route}/{name}");
            // Why: On the ordinary route the line with no pressure contract publishes the rows of the line with one.
            let want = &expected["cases"][if cfg!(swbpipe_replay) { at.clone() } else { format!("exact/{name}") }];
            let env = solve(&doc, mode);
            assert_eq!(env["status"]["mechanics"], want["status"], "{at}");
            // Why: A line with no pressure contract has no reduced section, so it has no rows for one.
            let shown = env["results"].as_array().unwrap();
            let reduced = want["total_rows"].as_u64().unwrap() as usize - shown.len();
            assert_eq!(reduced, if cfg!(swbpipe_replay) || route == "exact" { 0 } else { 72 }, "{at}: the number of result rows");
            for row in want["rows"].as_array().unwrap() {
                let component = row["component"].as_str();
                let got = rows_of(&env, row["basis"].as_str().unwrap(), row["kind"].as_str().unwrap(), row["entity_ref"].as_str().unwrap(), component);
                assert_eq!(got.len(), 1, "{at}: {row}");
                let (g, w) = (got[0]["value"].as_f64().unwrap(), row["value"].as_f64().unwrap());
                assert_eq!(g.to_bits(), w.to_bits(), "{at}: {row}: {g:e}");
            }
        }
    }
}

/// Free groups that independent reviews brought, on which main publishes the row's total
/// under each member: two opposite gaps open at one tip's UX (clearances 61 and 72 mm, a load of
/// 8.1e-7 N across), on both routes; and a shoe of capacity 0.3 x 0.0066667 = 0.002 N beside a
/// gap open by 50 mm at a pipe's end, 1000 N along it (u = PL/EA = 1.45e-5 m). By REQ-014 each
/// open member carries exact zero and the slider -mu N against its slip; the anchor carries the
/// rest. Both modes, the reviews' start.
#[test]
fn open_members_of_a_free_group_carry_exact_zero_and_a_slider_mu_n() {
    for (file, case) in [("two_open_gaps_exact.json", "case:r2"), ("two_open_gaps_pf.json", "case:r2")] {
        let doc = review_model(file);
        for mode in MODES {
            let at = format!("{file} {mode:?}");
            let env = solve(&doc, mode);
            solved(&env, &at);
            for id in ["near", "far"] {
                let state = one(&env, case, "nonlinear_support_active_set_state_code", id, None);
                assert!(state["metadata"]["basis"].as_str().unwrap().contains("final_state=inactive"), "{at}: {id}");
                assert_eq!(one(&env, case, "nonlinear_support_final_reaction", id, None)["value"].as_f64().unwrap().to_bits(), 0.0f64.to_bits(), "{at}: {id}");
                for row in rows_of(&env, case, "support_reaction_component_v2", id, Some("Fx")) {
                    assert_eq!(row["value"].as_f64().unwrap(), 0.0, "{at}: {id}'s action");
                }
            }
        }
    }
    let doc = review_model("small_shoe_beside_open_gap_exact.json");
    let mu_n = 0.3 * doc["model"]["supports"].as_array().unwrap().iter().find(|s| s["id"] == "support:shoe").unwrap()["nonlinear"]["normal_reaction"]["value"].as_f64().unwrap();
    for mode in MODES {
        let at = format!("small shoe {mode:?}");
        let env = solve(&doc, mode);
        solved(&env, &at);
        let state = |id: &str| one(&env, "case:c", "nonlinear_support_active_set_state_code", id, None)["metadata"]["basis"].as_str().unwrap().to_string();
        assert!(state("support:shoe").contains("final_state=sliding"), "{at}");
        assert!(state("support:gap").contains("final_state=inactive"), "{at}");
        assert_eq!(one(&env, "case:c", "nonlinear_support_final_reaction", "support:shoe", None)["value"].as_f64().unwrap(), -mu_n, "{at}");
        assert_eq!(one(&env, "case:c", "support_reaction_component_v2", "support:shoe", Some("Fx"))["value"].as_f64().unwrap(), -mu_n, "{at}");
        assert_eq!(one(&env, "case:c", "nonlinear_support_final_reaction", "support:gap", None)["value"].as_f64().unwrap().to_bits(), 0.0f64.to_bits(), "{at}");
        for row in rows_of(&env, "case:c", "support_reaction_component_v2", "support:gap", Some("Fx")) {
            assert_eq!(row["value"].as_f64().unwrap(), 0.0, "{at}: the gap's action");
        }
        let anchor = one(&env, "case:c", "support_reaction_component_v2", "support:root", Some("Fx"))["value"].as_f64().unwrap();
        assert!((anchor - mu_n + 1000.0).abs() <= 1e-6 * 1000.0, "{at}: the anchor carries the rest: {anchor}");
        let u = one(&env, "case:c", "global_nodal_displacement_x", "node:1", None)["value"].as_f64().unwrap();
        assert!(u > 0.0 && u < 50.0, "{at}: u = {u} mm, inside the gap");
    }
}

/// The model, every material and section put on the exact route (a material's shear modulus
/// read as its Poisson ratio, E/(2G) - 1; no mill tolerance or corrosion; no pressure region).
fn on_the_exact_route(mut doc: Value) -> Value {
    let model = &mut doc["model"];
    model["pressure_contract"] = json!({"version": "3.0.0", "mode": "exact_pressure_v3", "shear_model": "euler_bernoulli"});
    for material in model["materials"].as_array_mut().unwrap() {
        if let Some(g) = material.as_object_mut().unwrap().remove("shear_modulus") {
            let e = material["elastic_modulus"]["value"].as_f64().unwrap();
            material["poisson_ratio"] = q(e / (2.0 * g["value"].as_f64().unwrap()) - 1.0, "1");
            material["constitutive_basis"] = json!("homogeneous_isotropic_E_nu_v1");
        }
    }
    for segment in model["pipe_segments"].as_array_mut().unwrap() {
        segment["section"]["mill_tolerance"] = q(0.0, "m");
        segment["section"]["corrosion_allowance"] = q(0.0, "m");
    }
    for case in model["load_cases"].as_array_mut().unwrap() {
        case["pressure_regions"] = json!([]);
    }
    doc
}

/// The blocking codes of a refused case, and its non-convergence message.
fn refusal(envelope: &Value, at: &str) -> (Vec<String>, String) {
    assert_eq!(envelope["status"]["mechanics"], "MODEL_INCOMPLETE", "{at}");
    assert!(envelope["results"].as_array().is_none_or(|r| r.is_empty()), "{at}: a refused case publishes no row");
    let diagnostics = envelope["diagnostics"].as_array().unwrap();
    let mut codes: Vec<String> = diagnostics.iter().filter(|d| d["severity"] == "blocking").map(|d| d["code"].as_str().unwrap().to_string()).collect();
    codes.sort();
    let message = diagnostics.iter().find(|d| d["code"] == "NONLINEAR_SUPPORT_NONCONVERGENCE").map_or(String::new(), |d| d["message"].as_str().unwrap().to_string());
    (codes, message)
}

/// What a person meets when a case with a group is refused for not settling, on both routes
/// and in both modes: `NONLINEAR_SUPPORT_NONCONVERGENCE` with the refusal's own message, beside
/// `SOLVER_SYSTEM_BLOCKED`, and never `NONLINEAR_SUPPORT_LOOP_BLOCKED`. A cycle in the walk: the
/// seat tie one unit in the last place above the second review's load, on the exact route
/// (measured; see `a_spring_carrying_force_beside_the_group_is_part_of_the_structure`). The
/// walk's bound, from a repeat and from the twelfth pass, is pinned in `shared_dof_walk.rs`.
///
/// A model with a group is no longer stopped at the cap (DEL-04-04 REQ-015): with no repeat of
/// any kind by the twelfth pass, the walk begins there. The model with a group (two opposed gaps
/// that stay open) and the active-set cap chain (`common/iteration_cap_chain.rs`, one gap opening
/// per pass, so no state repeats and the fourth clause never acts), which main refused at twelve
/// with the cap's message, is settled by the walk from the twelfth pass and published.
#[test]
fn a_group_that_does_not_settle_is_refused_with_the_non_convergence_code() {
    let gaps = vec![
        nonlinear("g-pos", json!({"behavior": "gap", "dof": "UY", "initial_state": "inactive", "closes_when": "positive_displacement", "gap": q(0.002, "m")})),
        nonlinear("g-neg", json!({"behavior": "gap", "dof": "UY", "initial_state": "inactive", "closes_when": "negative_displacement", "gap": q(0.002, "m")})),
    ];
    let mut doc = document(false, 6.0, 0.12, 0.01, 0.25, gaps, &[("global_y", 10.0)]);
    iteration_cap_chain::add_cap_chain(&mut doc, &[CASE]);
    for (route, doc) in [("pressure-free", doc.clone()), ("exact", on_the_exact_route(doc))] {
        for mode in MODES {
            let at = format!("no repeat by twelve, {route} {mode:?}");
            let env = solve(&doc, mode);
            assert_eq!(env["status"]["mechanics"], "MECHANICS_SOLVED", "{at}: {}", env["diagnostics"]);
            let passes = env["results"].as_array().unwrap().iter().find(|r| r["kind"] == "nonlinear_support_active_set_iteration_count").unwrap()["value"].as_f64().unwrap();
            assert_eq!(passes, 13.0, "{at}: the walk begins at the twelfth pass and settles at the thirteenth");
            // By statics: the 1,000 N tip load runs through the chain's twelve 1 m members to its
            // anchor, so node i moves 1000 i / EA along X (EA of the 0.168 m x 0.007 m tube at
            // 200 GPa), every clearance (0.01 i(i+1)/2 mm) stays open, and each gap carries exactly
            // zero (a gap alone on its direction to rounding, within 1e-9 of the load; the group's
            // two members exactly); the rest at node 1 bears its 100 N; the group's two 2 mm gaps
            // stay open.
            let area = std::f64::consts::PI / 4.0 * (0.168f64.powi(2) - 0.154f64.powi(2));
            let state = |id: &str| one(&env, CASE, "nonlinear_support_active_set_state_code", id, None)["metadata"]["basis"].as_str().unwrap().to_string();
            let reaction = |id: &str| one(&env, CASE, "nonlinear_support_final_reaction", id, None)["value"].as_f64().unwrap();
            for id in (1..=12).map(|i| format!("support:cap-chain-gap-{i}")) {
                assert!(state(&id).contains("final_state=inactive"), "{at}: {id} open");
                assert!(reaction(&id).abs() <= 1e-9 * 1000.0, "{at}: {id} carries nothing: {}", reaction(&id));
            }
            for id in ["support:g-pos", "support:g-neg"] {
                assert!(state(id).contains("final_state=inactive"), "{at}: {id} open");
                assert_eq!(reaction(id).to_bits(), 0.0f64.to_bits(), "{at}: {id} carries exactly nothing");
            }
            assert!(state("support:cap-chain-rest").contains("final_state=active"), "{at}: the chain's rest bears");
            let rest = one(&env, CASE, "nonlinear_support_final_reaction", "support:cap-chain-rest", None)["value"].as_f64().unwrap();
            assert!((rest.abs() - 100.0).abs() <= 1e-6 * 100.0, "{at}: the chain's rest carries 100 N: {rest}");
            let tip = one(&env, CASE, "global_nodal_displacement_x", "node:cap-chain-12", None)["value"].as_f64().unwrap();
            let expected = 1000.0 * 12.0 / (200e9 * area) * 1000.0;
            assert!((tip - expected).abs() <= 1e-6 * expected, "{at}: the chain's tip moves {tip} mm, statics {expected} mm");
        }
    }
    let tie = f64::from_bits(6163.013_005_838_125_5_f64.to_bits() + 1);
    let supports = vec![
        spring("UY", 1000.0, false),
        nonlinear("stop", json!({"behavior": "gap", "dof": "UY", "initial_state": "active", "closes_when": "positive_displacement", "gap": q(0.001, "m")})),
        nonlinear("shoe", json!({"behavior": "friction", "dof": "UY", "initial_state": "sliding", "friction_coefficient": q(0.3, "1"), "normal_reaction": q(10000.0, "N")})),
    ];
    let doc = document(true, 1.0, 0.12, 0.01, 0.25, supports, &[("global_y", tie)]);
    for mode in MODES {
        let at = format!("a cycle in the walk, exact {mode:?}");
        let (codes, message) = refusal(&solve(&doc, mode), &at);
        assert_eq!(codes, ["NONLINEAR_SUPPORT_NONCONVERGENCE", "SOLVER_SYSTEM_BLOCKED"], "{at}");
        assert!(message.contains("a state repeated again, a cycle; the iteration does not settle from this starting state"), "{at}: {message}");
    }
}

/// The numerical standing of a case with supports that share a degree of freedom, on the exact
/// route: the confirmation of support states declines a support that shares its degree of
/// freedom ("shares its DOF with another restraint"), so a group without a gap reads `sensitive`
/// (`NUMERICAL_INTEGRITY_SENSITIVE`) where the same rest alone reads `checks_passed`; a group of
/// gaps reads `unresolved` (LIM-017). Both modes.
#[test]
fn a_shared_degree_of_freedom_keeps_the_case_short_of_checks_passed() {
    let rest = || nonlinear("rest", json!({"behavior": "one_way", "dof": "UY", "initial_state": "active", "active_when": "positive_reaction"}));
    let hold = nonlinear("hold", json!({"behavior": "lift_off", "dof": "UY", "initial_state": "active", "contact_when": "negative_reaction"}));
    let quality = |env: &Value| env["numerical_quality"]["status"].as_str().unwrap().to_string();
    for mode in MODES {
        let alone = solve(&document(true, 1.0, 0.12, 0.01, 0.25, vec![rest()], &[("global_y", -5000.0)]), mode);
        solved(&alone, "rest alone");
        assert_eq!(quality(&alone), "checks_passed", "{mode:?}: the rest alone");
        let shared = solve(&document(true, 1.0, 0.12, 0.01, 0.25, vec![rest(), hold.clone()], &[("global_y", -5000.0)]), mode);
        solved(&shared, "rest beside a hold-down");
        assert_eq!(quality(&shared), "sensitive", "{mode:?}: the rest beside a hold-down");
        let text = shared["diagnostics"].to_string();
        assert!(text.contains("NUMERICAL_INTEGRITY_SENSITIVE") && text.contains("shares its DOF with another restraint"), "{mode:?}: {text}");
        let gaps = solve(&review_model("two_open_gaps_exact.json"), mode);
        solved(&gaps, "two open gaps");
        assert_eq!(quality(&gaps), "unresolved", "{mode:?}: a group of gaps");
    }
}

/// The shares warning's references name the holders, the node and the load case, never a
/// combination (DEL-04-04 REQ-016): it is formed only in a load case's ordinary solve, from that
/// case's id (a held-status solve returns before it). Two shoes sticking together at the tip's UY
/// (statics does not divide 100 N between them) in two load cases, with a result-state subtraction
/// combination of the two, as entered and with the subtrahend held at the minuend's final support
/// state; both routes, both modes. Every shares warning in the reply names exactly its holders, the
/// node and its case, and none names a combination.
#[test]
fn the_shares_warning_names_its_case_node_and_holders_never_a_combination() {
    let shoe = |id: &str| nonlinear(id, json!({"behavior": "friction", "dof": "UY", "initial_state": "sticking", "friction_coefficient": q(0.3, "1"), "normal_reaction": q(1000.0, "N")}));
    for exact in [true, false] {
        // The second case's load is one of the first's (as a held combination's sustained part must be).
        let mut doc = document(exact, 1.0, 0.12, 0.01, 0.25, vec![shoe("f1"), shoe("f2")], &[("global_y", 100.0), ("global_y", -60.0)]);
        let mut second = doc["model"]["load_cases"][0].clone();
        second["id"] = json!("case:second");
        let sustained = second["primitive_loads"][1].clone();
        second["primitive_loads"] = json!([sustained]);
        second["primitive_loads"][0]["id"] = json!("load:second");
        doc["model"]["load_cases"].as_array_mut().unwrap().push(second);
        let plain = json!({"id": "comb:difference", "basis": "result_state_subtraction", "minuend_id": CASE, "subtrahend_id": "case:second", "provenance": PROV});
        let mut held = plain.clone();
        held["id"] = json!("comb:held");
        held["difference_basis"] = json!("operating_minus_sustained");
        held["subtrahend_support_state"] = json!("minuend_final");
        // A declared difference basis is refused on the exact route (LIM-038), so the held combination is
        // the pressure-free route's.
        let sets = if exact || !cfg!(swbpipe_replay) { vec![json!([plain.clone()])] } else { vec![json!([plain.clone()]), json!([plain.clone(), held.clone()])] };
        for combinations in sets {
            let mut doc = doc.clone();
            doc["model"]["combinations"] = combinations.clone();
            let ids: Vec<&str> = combinations.as_array().unwrap().iter().map(|c| c["id"].as_str().unwrap()).collect();
            for mode in MODES {
                let at = format!("exact={exact} {ids:?} {mode:?}");
                let env = solve(&doc, mode);
                let warnings: Vec<&Value> = env["diagnostics"].as_array().unwrap().iter().filter(|d| d["code"] == "NONLINEAR_SUPPORT_SHARES_NOT_DETERMINED").collect();
                let cases: Vec<&str> = warnings.iter().map(|w| w["affected_refs"].as_array().unwrap().last().unwrap().as_str().unwrap()).collect();
                assert!(cases.contains(&CASE) && cases.contains(&"case:second"), "{at}: a warning for each case: {warnings:?}");
                if ids.contains(&"comb:held") {
                    // The held combination reached its held-status solve (its record is in the reply).
                    assert!(env["contract_evidence"].get("held_status_derivation").is_some(), "{at}: {}", env["diagnostics"]);
                    assert_eq!(warnings.len(), 2, "{at}: the held-status solve adds no shares warning");
                }
                for warning in &warnings {
                    let refs: Vec<&str> = warning["affected_refs"].as_array().unwrap().iter().map(|r| r.as_str().unwrap()).collect();
                    let case = *refs.last().unwrap();
                    assert_eq!(refs, ["support:f1", "support:f2", "node:S", case], "{at}");
                    assert!(refs.iter().all(|r| !ids.contains(r)), "{at}: {refs:?}");
                    assert!(!warning["message"].as_str().unwrap().contains("comb:"), "{at}");
                }
            }
        }
    }
}

/// The grouped stiff-neighbour family (DEL-04-04, Convergence): a sliding shoe in a group
/// whose normal is derived from a rest beside a stiff stub. A pipe 10 m along X from the
/// anchor at node A to node S; a stub from S to node T leaning along (1, 0.2, 0); at S a
/// one-way rest on UY, a friction shoe (coefficient 0.3) on UX whose normal is derived
/// from the rest, and a gap on UX open by 10 m, so the shoe is in a group. The load -F
/// along Y at T makes the normal, and 0.6 F along X at S makes the shoe slide (its
/// capacity is at most 0.3 F's share at the rest). Five arrangements (pipe; stub section
/// and length; F): 120 x 10 mm with a near-solid stub (OD 0.5 m, wall 0.249 m) 0.01 m long
/// at 1 N and at 100 kN, and 1 m long at 1 kN; 120 x 10 mm with a stub of its own section
/// 1 m long at 1 kN; 600 x 20 mm with a near-solid stub (OD 1.5 m, wall 0.747 m) 0.01 m
/// long at 1 MN; each on both routes and in both modes, twenty solves.
///
/// Each settles with the shoe sliding and the gap inactive with exact zero. The force
/// acting on the shoe is taken by statics, not from the solver (the anchor alone carries X
/// beside the shoe and the open gap: minus the anchor's Fx, minus the load along X), and
/// agrees with the coefficient times the published derived normal within 1e-6 of that
/// capacity, a regression pin for this family near what it measures (8.76e-9), far inside
/// the check's own tolerance. The failure message gives the largest relative difference.
#[test]
fn a_grouped_shoe_on_a_normal_derived_beside_a_stiff_stub_settles_within_a_millionth_of_its_capacity() {
    let family: [(f64, f64, f64, f64, f64, f64, &str); 5] = [
        (0.12, 0.01, 0.5, 0.249, 0.01, 1.0, "120 mm, near-solid stub 0.01 m, 1 N"),
        (0.12, 0.01, 0.5, 0.249, 0.01, 1.0e5, "120 mm, near-solid stub 0.01 m, 100 kN"),
        (0.12, 0.01, 0.5, 0.249, 1.0, 1.0e3, "120 mm, near-solid stub 1 m, 1 kN"),
        (0.12, 0.01, 0.12, 0.01, 1.0, 1.0e3, "120 mm, own-section stub 1 m, 1 kN"),
        (0.6, 0.02, 1.5, 0.747, 0.01, 1.0e6, "600 mm, near-solid stub 0.01 m, 1 MN"),
    ];
    let lean = (1.0_f64 + 0.04).sqrt();
    // A regression pin for this family, not the law's tolerance: the largest relative
    // difference measured on this host is 8.76e-9 (600 mm, 1 MN, exact, sparse); the bound
    // is the smallest power of ten at least a hundred times that.
    let bound = 1.0e-6;
    let mut largest = (0.0_f64, String::new());
    for (pipe_od, pipe_wall, stub_od, stub_wall, stub_length, load, name) in family {
        let tangential = 0.6 * load;
        let section = |od: f64, wall: f64| json!({"outside_diameter": q(od, "m"), "wall_thickness": q(wall, "m")});
        let node = |id: &str, x: f64, y: f64| json!({"id": id, "position": {"x": x, "y": y, "z": 0.0}, "provenance": PROV});
        let load_at = |id: &str, at: &str, direction: &str, value: f64| json!({"id": id, "category": "concentrated_force",
            "target": {"type": "node", "node": at}, "direction": direction, "magnitude": q(value, "N"), "dimension": "force", "provenance": PROV});
        let doc = json!({"model": {"schema_version": MODEL_SCHEMA_VERSION, "document_kind": "openpipestress.product_preview.model",
            "project": {"id": "project:shared-dof-soundness", "units": {"length": "m", "force": "N", "angle": "rad", "pressure": "Pa", "stress": "Pa", "temperature": "degC"}},
            "analysis_status": {"mechanics": "ready_for_preview_diagnostics", "rule_check": "not_performed_user_rule_inputs_missing", "professional_acceptance": "not_provided"},
            "nodes": [node("node:A", 0.0, 0.0), node("node:S", 10.0, 0.0), node("node:T", 10.0 + stub_length / lean, 0.2 * stub_length / lean)],
            "pipe_segments": [
                {"id": "pipe:AS", "from": "node:A", "to": "node:S", "section": section(pipe_od, pipe_wall), "material": "material:m", "y_reference": {"x": 0.0, "y": 1.0, "z": 0.0}, "provenance": PROV},
                {"id": "pipe:ST", "from": "node:S", "to": "node:T", "section": section(stub_od, stub_wall), "material": "material:m", "y_reference": {"x": 0.0, "y": 0.0, "z": 1.0}, "provenance": PROV}],
            "materials": [{"id": "material:m", "elastic_modulus": q(2.0e11, "Pa"), "shear_modulus": q(8.0e10, "Pa"), "provenance": PROV}],
            "supports": [
                {"id": "support:anchor", "node": "node:A", "family": "anchor", "restraints": ["UX", "UY", "UZ", "RX", "RY", "RZ"], "provenance": PROV},
                {"id": "support:rest", "node": "node:S", "family": "nonlinear", "restraints": [], "provenance": PROV,
                 "nonlinear": {"behavior": "one_way", "dof": "UY", "initial_state": "active", "active_when": "positive_reaction"}},
                {"id": "support:shoe", "node": "node:S", "family": "nonlinear", "restraints": [], "provenance": PROV,
                 "nonlinear": {"behavior": "friction", "dof": "UX", "initial_state": "sliding", "friction_coefficient": q(0.3, "1"),
                    "normal_reaction_source": {"support_ref": "support:rest", "dof": "UY"}}},
                {"id": "support:gap", "node": "node:S", "family": "nonlinear", "restraints": [], "provenance": PROV,
                 "nonlinear": {"behavior": "gap", "dof": "UX", "initial_state": "inactive", "closes_when": "positive_displacement", "gap": q(10.0, "m")}}],
            "components": [],
            "load_cases": [{"id": CASE, "primitive_loads": [load_at("load:down", "node:T", "global_y", -load), load_at("load:along", "node:S", "global_x", tangential)], "provenance": PROV}],
            "combinations": []}, "materials": []});
        for (route, doc) in [("pressure-free", doc.clone()), ("exact", on_the_exact_route(doc))] {
            for mode in MODES {
                let at = format!("{name}, {route}, {mode:?}");
                let envelope = solve(&doc, mode);
                solved(&envelope, &at);
                assert_eq!(state(&envelope, "shoe"), "sliding", "{at}");
                assert_eq!(state(&envelope, "gap"), "inactive", "{at}");
                assert_eq!(force(&envelope, "gap"), 0.0, "{at}");
                let anchor_fx: Vec<f64> = envelope["results"].as_array().unwrap().iter()
                    .filter(|r| r["kind"] == "support_reaction_component_v2" && r["entity_ref"] == "support:anchor" && r["metadata"]["component"] == "Fx" && r["basis_ref"]["ref_id"] == CASE)
                    .map(|r| r["value"].as_f64().unwrap()).collect();
                assert_eq!(anchor_fx.len(), 1, "{at}: the anchor's Fx");
                let acting = -anchor_fx[0] - tangential;
                let capacity = 0.3 * row(&envelope, "nonlinear_support_friction_normal_reaction_derived", "support:shoe");
                let relative = (acting.abs() - capacity).abs() / capacity;
                if relative > largest.0 {
                    largest = (relative, at.clone());
                }
            }
        }
    }
    assert!(largest.0 < bound, "the largest relative difference of the family is {:e} ({}), above its regression pin {bound:e}", largest.0, largest.1);
}

/// A member of a group whose own record also rigidly restrains a degree of freedom a
/// spring acts on (DEL-04-04 REQ-014's exception; LIM-048). At the tip of a 2 m cantilever
/// (OD 120 mm, wall 10 mm) two gaps share UY: "mixed", closing upwards at 1 mm, whose
/// record also restrains UZ rigidly, and "lower", closing downwards at 1 mm; a spring of
/// 92,000 N/m acts on UZ. Under 3,700 N up and 6,100 N down along Z, "mixed" closes and
/// carries, by statics, R = −(3,700 − k·0.001) N with k = 3EI/L³ the tip's bending
/// stiffness; "lower" stays open with exact zero.
///
/// On the pressure-free route the rigid UZ restraint beside the spring makes "mixed"
/// ambiguous by its support id, so all its rows are withheld, its final reaction
/// included: no final reaction and no action rows, and `SUPPORT_ACTION_ATTRIBUTION_WITHHELD`
/// names it. "lower" publishes its own row. The exact route publishes "mixed"'s force.
/// Publishing the gap's row on the pressure-free route is a later change, which opens
/// the contract with the result's reader; that change makes this test fail, and changes
/// it with its reason.
#[test]
fn a_group_member_whose_record_also_restrains_a_spring_dof_is_withheld_on_the_pressure_free_route() {
    let (length, od, wall, clearance, up) = (2.0_f64, 0.12_f64, 0.01_f64, 0.001, 3700.0);
    let inertia = std::f64::consts::PI / 64.0 * (od.powi(4) - (od - 2.0 * wall).powi(4));
    let k = 3.0 * 2.0e11 * inertia / length.powi(3);
    let expected = -(up - k * clearance);
    let gap = |id: &str, closes: &str, start: &str| nonlinear(id, json!({"behavior": "gap", "dof": "UY", "gap": q(clearance, "m"), "closes_when": closes, "initial_state": start}));
    let mut mixed = gap("mixed", "positive_displacement", "active");
    mixed["restraints"] = json!(["UZ"]);
    let spring = json!({"id": "support:k", "node": "node:S", "family": "spring", "restraints": [], "stiffness": {"dof": "UZ", "value": q(92000.0, "N/m")}, "provenance": PROV});
    let supports = vec![mixed, gap("lower", "negative_displacement", "inactive"), spring];
    for exact in [false, true] {
        let doc = document(exact, length, od, wall, 0.3, supports.clone(), &[("global_y", up), ("global_z", -6100.0)]);
        for mode in MODES {
            let at = format!("{} {mode:?}", if exact { "exact" } else { "pressure-free" });
            let envelope = solve(&doc, mode);
            solved(&envelope, &at);
            assert_eq!(state(&envelope, "mixed"), "active", "{at}");
            assert_eq!(state(&envelope, "lower"), "inactive", "{at}");
            assert_eq!(force(&envelope, "lower"), 0.0, "{at}: the open member publishes its own exact zero");
            let rows_of = |id: &str, kind: &str| envelope["results"].as_array().unwrap().iter().filter(|r| r["kind"] == kind && r["entity_ref"] == id).count();
            let named: Vec<&Value> = envelope["diagnostics"].as_array().unwrap().iter()
                .filter(|d| d["code"] == "SUPPORT_ACTION_ATTRIBUTION_WITHHELD" && d["affected_refs"][0] == "support:mixed").collect();
            if exact || !cfg!(swbpipe_replay) {
                close(force(&envelope, "mixed"), expected, &at);
                assert!(named.is_empty(), "{at}: the ordinary route withholds nothing");
            } else {
                assert_eq!(rows_of("support:mixed", "nonlinear_support_final_reaction"), 0, "{at}: the loaded member's final reaction is withheld");
                assert_eq!(rows_of("support:mixed", "support_reaction_component_v2"), 0, "{at}: and its action rows");
                assert_eq!(named.len(), 1, "{at}: the warning names it");
                assert!(rows_of("support:lower", "support_reaction_component_v2") > 0, "{at}: the other member publishes its action rows");
            }
        }
    }
}

/// A shoe on two axes beside a gap (the second review's arrangement): a pipe 4 m from the
/// anchor at A to S, then a stub of `fitting` m to T, all along `lean`; at S a one-way rest
/// on UY, friction shoes (0.3) on UX and on UZ whose normals are derived from the rest, and
/// on UX a gap closing upwards at `clearance`; loads -`down` N along Y at T, `fx` along X at
/// S and `fz` along Z at S.
#[allow(clippy::too_many_arguments)]
fn two_axis(exact: bool, lean: [f64; 3], stub: (f64, f64, f64), shear_modulus: f64, clearance: f64, gap_start: &str, down: f64, fx: f64, fz: f64) -> Value {
    let n = (lean[0] * lean[0] + lean[1] * lean[1] + lean[2] * lean[2]).sqrt();
    let at = |s: f64| json!({"x": s * lean[0] / n, "y": s * lean[1] / n, "z": s * lean[2] / n});
    let node = |id: &str, s: f64| json!({"id": id, "position": at(s), "provenance": PROV});
    let section = |od: f64, wall: f64| json!({"outside_diameter": q(od, "m"), "wall_thickness": q(wall, "m")});
    let load = |id: &str, node: &str, direction: &str, value: f64| json!({"id": id, "category": "concentrated_force",
        "target": {"type": "node", "node": node}, "direction": direction, "magnitude": q(value, "N"), "dimension": "force", "provenance": PROV});
    let shoe = |id: &str, dof: &str| nonlinear(id, json!({"behavior": "friction", "dof": dof, "initial_state": "sliding", "friction_coefficient": q(0.3, "1"),
        "normal_reaction_source": {"support_ref": "support:rest", "dof": "UY"}}));
    let doc = json!({"model": {"schema_version": MODEL_SCHEMA_VERSION, "document_kind": "openpipestress.product_preview.model",
        "project": {"id": "project:shared-dof-soundness", "units": {"length": "m", "force": "N", "angle": "rad", "pressure": "Pa", "stress": "Pa", "temperature": "degC"}},
        "analysis_status": {"mechanics": "ready_for_preview_diagnostics", "rule_check": "not_performed_user_rule_inputs_missing", "professional_acceptance": "not_provided"},
        "nodes": [node("node:A", 0.0), node("node:S", 4.0), node("node:T", 4.0 + stub.0)],
        "pipe_segments": [
            {"id": "pipe:AS", "from": "node:A", "to": "node:S", "section": section(0.12, 0.01), "material": "material:m", "y_reference": {"x": 0.0, "y": 1.0, "z": 0.0}, "provenance": PROV},
            {"id": "pipe:ST", "from": "node:S", "to": "node:T", "section": section(stub.1, stub.2), "material": "material:m", "y_reference": {"x": 0.0, "y": 1.0, "z": 0.0}, "provenance": PROV}],
        "materials": [{"id": "material:m", "elastic_modulus": q(2.0e11, "Pa"), "shear_modulus": q(shear_modulus, "Pa"), "provenance": PROV}],
        "supports": [
            {"id": "support:anchor", "node": "node:A", "family": "anchor", "restraints": ["UX", "UY", "UZ", "RX", "RY", "RZ"], "provenance": PROV},
            nonlinear("rest", json!({"behavior": "one_way", "dof": "UY", "initial_state": "active", "active_when": "positive_reaction"})),
            shoe("shoex", "UX"),
            nonlinear("gapx", json!({"behavior": "gap", "dof": "UX", "initial_state": gap_start, "closes_when": "positive_displacement", "gap": q(clearance, "m")})),
            shoe("shoez", "UZ")],
        "components": [],
        "load_cases": [{"id": CASE, "primitive_loads": [load("load:down", "node:T", "global_y", -down), load("load:x", "node:S", "global_x", fx), load("load:z", "node:S", "global_z", fz)], "provenance": PROV}],
        "combinations": []}, "materials": []});
    if exact { on_the_exact_route(doc) } else { doc }
}

fn anchor_fx(envelope: &Value) -> f64 {
    let rows: Vec<f64> = envelope["results"].as_array().unwrap().iter()
        .filter(|r| r["kind"] == "support_reaction_component_v2" && r["entity_ref"] == "support:anchor" && r["metadata"]["component"] == "Fx" && r["basis_ref"]["ref_id"] == CASE)
        .map(|r| r["value"].as_f64().unwrap()).collect();
    assert_eq!(rows.len(), 1);
    rows[0]
}

/// The second review's Finding 1, on a well-conditioned twin (a 1 m stub of the pipe's own
/// section, lean (1, 0.2, 0.7), 10 kN down at T, 6 kN along Z, the gap 0.05 mm, from the
/// gap's open start), judged by statics and by each support's own law on both routes and
/// in both modes: the anchor is the only other support carrying X, so the anchor's Fx, the
/// shoe's and the gap's forces and the load along X balance.
/// - 8 kN along X: the pipe stops short of the gap (0.0367 mm), which is open with zero,
///   and the shoe slides at 0.3 N;
/// - 12 kN: the pipe is held at 0.05 mm by the gap, which bears (R < 0);
/// - the tie, located from two open solves (8 and 8.5 kN) by linearity, and the loads 1 N and
///   up to four units in the last place either side: the gap never pulls, a gap left open
///   stands short of or at its position, and the forces always balance.
/// The bounds are regression pins for this model, the smallest power of ten at least a
/// hundred times the figure measured on this host: the shoe against 0.3 N, 4.4e-15 of the
/// capacity, pinned at 1e-12; the X balance, 2.7e-10 N, pinned at 1e-7 N.
#[test]
fn a_stop_that_holds_is_never_published_open_with_its_remainder_dropped() {
    let lean = [1.0, 0.2, 0.7];
    let stub = (1.0, 0.12, 0.01);
    for exact in [false, true] {
        for mode in MODES {
            let solve_at = |fx: f64| solve(&two_axis(exact, lean, stub, 8.0e10, 0.00005, "inactive", 10000.0, fx, 6000.0), mode);
            let ux = |e: &Value| row(e, "global_nodal_displacement_x", "node:S");
            let check = |fx: f64, at: &str| -> Value {
                let e = solve_at(fx);
                solved(&e, at);
                let (gap, shoe) = (force(&e, "gapx"), force(&e, "shoex"));
                let normal = row(&e, "nonlinear_support_friction_normal_reaction_derived", "support:shoex");
                assert_eq!(state(&e, "shoex"), "sliding", "{at}");
                assert!((shoe.abs() - 0.3 * normal).abs() <= 1.0e-12 * 0.3 * normal, "{at}: the shoe {shoe} against 0.3 N = {}", 0.3 * normal);
                let balance = anchor_fx(&e) + shoe + gap + fx;
                assert!(balance.abs() <= 1.0e-7, "{at}: X does not balance by {balance:e} N");
                assert!(gap <= 0.0, "{at}: the gap pulls with {gap} N");
                match state(&e, "gapx").as_str() {
                    "active" => assert_eq!(ux(&e), 0.05, "{at}: held at the gap"),
                    "inactive" => {
                        assert_eq!(gap, 0.0, "{at}");
                        assert!(ux(&e) <= 0.05, "{at}: an open gap behind the pipe at {} mm", ux(&e));
                    }
                    other => panic!("{at}: gap {other}"),
                }
                e
            };
            let route = if exact { "exact" } else { "pressure-free" };
            let free = check(8000.0, &format!("{route} {mode:?} 8 kN"));
            assert_eq!(state(&free, "gapx"), "inactive");
            assert!(ux(&free) < 0.05);
            let pushed = check(12000.0, &format!("{route} {mode:?} 12 kN"));
            assert_eq!(state(&pushed, "gapx"), "active");
            assert!(force(&pushed, "gapx") < -1000.0, "the gap bears the push");
            let (u1, u2) = (ux(&free) / 1000.0, ux(&check(8500.0, &format!("{route} {mode:?} 8.5 kN"))) / 1000.0);
            let tie = 8000.0 + (0.00005 - u1) * 500.0 / (u2 - u1);
            let mut loads = vec![tie - 1.0, tie + 1.0];
            loads.extend((-4..=4).map(|n: i64| f64::from_bits((tie.to_bits() as i64 + n) as u64)));
            for fx in loads {
                check(fx, &format!("{route} {mode:?} at the tie {fx:?}"));
            }
        }
    }
}

/// The same defect beside a stiff part (the second review's own arrangement: a 5 mm fitting,
/// OD 0.5 m, wall 0.24 m, lean (1, 1, 1), Poisson's ratio 0.3, 100 kN down at T, 80 kN along
/// -Z, the gap 50 mm, from the gap's active start). Its statics close only to about 0.7 N here (measured), so
/// it is judged on its states: a solved case never has the pipe held at the gap's position
/// with the gap open (the head before this repair published exactly that on the exact route,
/// sparse mode, at the review's load, 55 530.41 N along -X, dropping 0.47 N), and a refusal,
/// where the free and the held solves disagree within their own rounding near the tie, is
/// the walk's cycle, never a published wrong state. Measured on this host from 36 starts, refusals
/// fall at isolated loads within about 1.6 N beyond the tie in sparse mode and about 1.1 N in dense mode.
#[test]
fn beside_a_stiff_part_a_held_position_is_never_published_with_the_stop_open() {
    for exact in [false, true] {
        for mode in MODES {
            for fx in [-55530.41168885329, -60000.0, -50000.0, -55530.7, -55531.3] {
                let at = format!("exact={exact} {mode:?} {fx:?}");
                let e = solve(&two_axis(exact, [1.0, 1.0, 1.0], (0.005, 0.5, 0.24), 2.0e11 / 2.6, 0.05, "active", 100000.0, fx, -80000.0), mode);
                if e["status"]["mechanics"] != "MECHANICS_SOLVED" {
                    let (codes, message) = refusal(&e, &at);
                    assert_eq!(codes, ["NONLINEAR_SUPPORT_NONCONVERGENCE", "SOLVER_SYSTEM_BLOCKED"], "{at}");
                    assert!(message.contains("a state repeated again, a cycle"), "{at}: {message}");
                    assert!(fx > -55532.0 && fx < -55529.0, "{at}: refused away from the tie");
                    continue;
                }
                let ux = row(&e, "global_nodal_displacement_x", "node:S");
                if ux == 50.0 {
                    assert_eq!(state(&e, "gapx"), "active", "{at}: the pipe is held at the gap, so the gap holds it");
                    assert!(force(&e, "gapx") <= 0.0, "{at}: and bears");
                } else {
                    assert!(ux < 50.0, "{at}: the pipe beyond the gap at {ux} mm");
                    assert_eq!(state(&e, "gapx"), "inactive", "{at}");
                }
            }
        }
    }
}
