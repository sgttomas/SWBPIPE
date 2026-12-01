//! DEL-04-04 REQ-016: where two or more supports hold a shared degree of freedom at one
//! position, statics without history does not determine their shares; the product publishes
//! the decided convention, warns once with each holder's range, and states each range on the
//! holder's reaction row. These pins fail under a swapped convention and under a wrong bound:
//! each holder's published force is the convention's (not only within its range), and the
//! warning's text carries the expected forces and bounds, on both routes and in both modes.
//!
//! The model is a cantilever along +X, 1 m, OD 0.12 m, wall 0.01 m, E 200 GPa, anchored at A,
//! the supports at the tip S's UY. Every case holds the tip at u = 0, so the supports there
//! carry the tip's whole reaction R = -P for a load P on UY, whatever the beam (statics).
//! Forces are the support's on the pipe. A friction support's interval is [-mu*N, mu*N]; a
//! stop bearing a positive reaction (one-way, positive_reaction) has [0, inf); one bearing a
//! negative reaction (lift-off, negative_reaction) has (-inf, 0]. A holder's range is its
//! interval intersected with R less the others' intervals.
use open_pipe_stress_product_physics::{run_linear_static_preview_value_with_mode, PreviewSolverMode, MODEL_SCHEMA_VERSION};
use serde_json::{json, Value};

const MODES: [PreviewSolverMode; 2] = [PreviewSolverMode::SparseInteractive, PreviewSolverMode::DenseScrutiny];
const PROV: &str = "invented shared-DOF convention model";
const CASE: &str = "case:conv";
const SHARES: &str = "NONLINEAR_SUPPORT_SHARES_NOT_DETERMINED";

fn q(value: f64, unit: &str) -> Value {
    json!({"value": value, "unit": unit})
}

fn document(exact: bool, supports: Vec<Value>, load_y: f64) -> Value {
    let mut section = json!({"outside_diameter": q(0.12, "m"), "wall_thickness": q(0.01, "m")});
    let material = if exact {
        section["mill_tolerance"] = q(0.0, "m");
        section["corrosion_allowance"] = q(0.0, "m");
        json!({"id": "material:m", "constitutive_basis": "homogeneous_isotropic_E_nu_v1", "elastic_modulus": q(2.0e11, "Pa"), "poisson_ratio": q(0.3, "1"), "provenance": PROV})
    } else {
        json!({"id": "material:m", "elastic_modulus": q(2.0e11, "Pa"), "shear_modulus": q(2.0e11 / 2.6, "Pa"), "provenance": PROV})
    };
    let mut all = vec![json!({"id": "support:anchor", "node": "node:A", "family": "anchor", "restraints": ["UX", "UY", "UZ", "RX", "RY", "RZ"], "provenance": PROV})];
    all.extend(supports);
    let mut case = json!({"id": CASE, "primitive_loads": [{"id": "load:y", "category": "concentrated_force", "target": {"type": "node", "node": "node:S"},
        "direction": "global_y", "magnitude": q(load_y, "N"), "dimension": "force", "provenance": PROV}], "provenance": PROV});
    if exact {
        case["pressure_regions"] = json!([]);
    }
    let mut model = json!({"schema_version": MODEL_SCHEMA_VERSION, "document_kind": "openpipestress.product_preview.model",
        "project": {"id": "project:shared-dof-convention", "units": {"length": "m", "force": "N", "angle": "rad", "pressure": "Pa", "stress": "Pa", "temperature": "degC"}},
        "analysis_status": {"mechanics": "ready_for_preview_diagnostics", "rule_check": "not_performed_user_rule_inputs_missing", "professional_acceptance": "not_provided"},
        "nodes": [{"id": "node:A", "position": {"x": 0.0, "y": 0.0, "z": 0.0}, "provenance": PROV}, {"id": "node:S", "position": {"x": 1.0, "y": 0.0, "z": 0.0}, "provenance": PROV}],
        "pipe_segments": [{"id": "pipe:AS", "from": "node:A", "to": "node:S", "section": section, "material": "material:m", "y_reference": {"x": 0.0, "y": 0.0, "z": 1.0}, "provenance": PROV}],
        "materials": [material], "supports": all, "components": [], "load_cases": [case], "combinations": []});
    if exact {
        model["pressure_contract"] = json!({"version": "3.0.0", "mode": "exact_pressure_v3", "shear_model": "euler_bernoulli"});
    }
    json!({"model": model, "materials": []})
}

fn rest(id: &str, start: &str) -> Value {
    json!({"id": format!("support:{id}"), "node": "node:S", "family": "nonlinear", "restraints": [], "provenance": PROV,
        "nonlinear": {"behavior": "one_way", "dof": "UY", "initial_state": start, "active_when": "positive_reaction"}})
}

fn shoe(id: &str, start: &str, mu: f64, normal: f64) -> Value {
    json!({"id": format!("support:{id}"), "node": "node:S", "family": "nonlinear", "restraints": [], "provenance": PROV,
        "nonlinear": {"behavior": "friction", "dof": "UY", "initial_state": start, "friction_coefficient": q(mu, "1"), "normal_reaction": q(normal, "N")}})
}

fn solve(document: &Value, mode: PreviewSolverMode) -> Value {
    serde_json::to_value(run_linear_static_preview_value_with_mode(document.clone(), mode).expect("the entry accepts the document")).unwrap()
}

fn reaction(envelope: &Value, id: &str) -> (f64, String) {
    let rows: Vec<&Value> = envelope["results"].as_array().unwrap().iter()
        .filter(|r| r["kind"] == "nonlinear_support_final_reaction" && r["entity_ref"] == format!("support:{id}") && r["basis_ref"]["ref_id"] == CASE).collect();
    assert_eq!(rows.len(), 1, "reaction {id}");
    (rows[0]["value"].as_f64().unwrap(), rows[0]["metadata"]["basis"].as_str().unwrap().to_string())
}

fn warnings(envelope: &Value) -> Vec<&Value> {
    envelope["diagnostics"].as_array().unwrap().iter().filter(|d| d["code"] == SHARES).collect()
}

/// One case's expectation: each holder's published force and range, the warning's whole text.
struct Expected {
    forces: &'static [(&'static str, f64)],
    ranges: &'static [(&'static str, &'static str)],
    message: &'static str,
}

fn check(name: &str, supports: Vec<Value>, load_y: f64, expected: &Expected) {
    for exact in [true, false] {
        let doc = document(exact, supports.clone(), load_y);
        for mode in MODES {
            let at = format!("{name} exact={exact} {mode:?}");
            let env = solve(&doc, mode);
            assert_eq!(env["status"]["mechanics"], "MECHANICS_SOLVED", "{at}: {}", env["diagnostics"]);
            for (id, force) in expected.forces {
                assert_eq!(reaction(&env, id).0, *force, "{at}: {id}'s published force is the convention's");
            }
            for (id, range) in expected.ranges {
                let basis = reaction(&env, id).1;
                assert!(basis.contains(&format!("share_range={range}")), "{at}: {id}'s row states its range {range}: {basis}");
            }
            let w = warnings(&env);
            assert_eq!(w.len(), 1, "{at}: one warning");
            assert_eq!(w[0]["message"], expected.message, "{at}");
        }
    }
}

/// A rest bearing a positive reaction and a friction shoe (mu 0.3, N 10000 N, capacity
/// 3000 N) hold the tip under -5000 N, so R = +5000 N. The rest's range is [5000 - 3000,
/// 5000 + 3000] = [2000, 8000]; the shoe's is [-3000, 3000]. The convention: the stop carries
/// the whole, the shoe none. Swapped (the shoe at its capacity, the rest the rest) it would
/// publish 2000 and 3000.
#[test]
fn a_stop_bearing_in_its_sense_carries_the_whole_and_the_friction_none() {
    check("stop and shoe", vec![rest("rest", "active"), shoe("shoe", "sticking", 0.3, 10000.0)], -5000.0, &Expected {
        forces: &[("rest", 5000.0), ("shoe", 0.0)],
        ranges: &[("rest", "2000..8000"), ("shoe", "-3000..3000")],
        message: concat!("Load case case:conv: 2 supports hold node node:S direction UY at one position; statics without loading history does not determine how they share the total reaction 5000 N. ",
            "support support:rest carries 5000 N, range 2000 to 8000; support support:shoe carries 0 N, range -3000 to 3000. 0 more supports hold there. ",
            "Convention: a stop bearing in its direction carries the whole, a friction support beside it none; friction supports holding together share by capacity; of two stops of one direction, the first in model order. Each support's range is on its reaction row for this case, node and direction."),
    });
}

/// Two friction shoes sticking at the tip (mu 0.3; N 2000 N and 6000 N, capacities 600 N
/// and 1800 N) under +1000 N, so R = -1000 N. By capacity: -250 N and -750 N. Ranges: the
/// first [-600, 600] (R less the second's [-1800, 1800] is [-2800, 800]); the second
/// [-1600, -400] (R less [-600, 600]).
#[test]
fn friction_supports_holding_together_share_by_capacity() {
    check("two shoes", vec![shoe("f1", "sticking", 0.3, 2000.0), shoe("f2", "sticking", 0.3, 6000.0)], 1000.0, &Expected {
        forces: &[("f1", -250.0), ("f2", -750.0)],
        ranges: &[("f1", "-600..600"), ("f2", "-1600..-400")],
        message: concat!("Load case case:conv: 2 supports hold node node:S direction UY at one position; statics without loading history does not determine how they share the total reaction -1000 N. ",
            "support support:f1 carries -250 N, range -600 to 600; support support:f2 carries -750 N, range -1600 to -400. 0 more supports hold there. ",
            "Convention: a stop bearing in its direction carries the whole, a friction support beside it none; friction supports holding together share by capacity; of two stops of one direction, the first in model order. Each support's range is on its reaction row for this case, node and direction."),
    });
}

/// Two rests of one sense at the tip under -5000 N (R = +5000 N): each may carry [0, 5000].
/// The first in the model's order carries the whole, in either order.
#[test]
fn of_two_stops_of_one_sense_the_first_in_model_order_carries_the_whole() {
    for (first, second) in [("r1", "r2"), ("r2", "r1")] {
        let message = format!(concat!("Load case case:conv: 2 supports hold node node:S direction UY at one position; statics without loading history does not determine how they share the total reaction 5000 N. ",
            "support support:{} carries 5000 N, range 0 to 5000; support support:{} carries 0 N, range 0 to 5000. 0 more supports hold there. ",
            "Convention: a stop bearing in its direction carries the whole, a friction support beside it none; friction supports holding together share by capacity; of two stops of one direction, the first in model order. Each support's range is on its reaction row for this case, node and direction."), first, second);
        let message: &'static str = Box::leak(message.into_boxed_str());
        let forces: &'static [(&'static str, f64)] = Box::leak(vec![(first, 5000.0), (second, 0.0)].into_boxed_slice());
        check("two rests", vec![rest(first, "active"), rest(second, "active")], -5000.0, &Expected {
            forces,
            ranges: &[("r1", "0..5000"), ("r2", "0..5000")],
            message,
        });
    }
}

/// B6: a friction shoe with no capacity (mu 0, started inactive) beside a bearing rest
/// alone makes no indeterminacy: no warning, the rest carries the whole. Beside a rest and a
/// capable shoe it is a holder at the position: the warning names it with its range, zero
/// width, and its row states that range, like every holder the warning names; the message
/// says how many holders it does not list, zero included.
#[test]
fn a_zero_capacity_holder_named_by_the_warning_has_its_range_on_its_row() {
    for exact in [true, false] {
        let alone = document(exact, vec![rest("rest", "active"), shoe("idle", "inactive", 0.0, 10000.0)], -5000.0);
        for mode in MODES {
            let at = format!("alone exact={exact} {mode:?}");
            let env = solve(&alone, mode);
            assert_eq!(env["status"]["mechanics"], "MECHANICS_SOLVED", "{at}: {}", env["diagnostics"]);
            assert_eq!(reaction(&env, "rest").0, 5000.0, "{at}");
            assert_eq!(reaction(&env, "idle").0, 0.0, "{at}");
            assert!(warnings(&env).is_empty(), "{at}: {:?}", warnings(&env));
        }
    }
    check("zero-capacity holder", vec![rest("rest", "active"), shoe("idle", "inactive", 0.0, 10000.0), shoe("shoe", "sticking", 0.3, 10000.0)], -5000.0, &Expected {
        forces: &[("rest", 5000.0), ("idle", 0.0), ("shoe", 0.0)],
        ranges: &[("rest", "2000..8000"), ("idle", "0..0"), ("shoe", "-3000..3000")],
        message: concat!("Load case case:conv: 3 supports hold node node:S direction UY at one position; statics without loading history does not determine how they share the total reaction 5000 N. ",
            "support support:rest carries 5000 N, range 2000 to 8000; support support:idle carries 0 N, range 0 to 0; support support:shoe carries 0 N, range -3000 to 3000. 0 more supports hold there. ",
            "Convention: a stop bearing in its direction carries the whole, a friction support beside it none; friction supports holding together share by capacity; of two stops of one direction, the first in model order. Each support's range is on its reaction row for this case, node and direction."),
    });
}

/// A group on a rotational degree of freedom (friction there is refused, so stops): two
/// one-way supports of one sense on the tip's RZ, both bearing, under a moment of -3000 N*m
/// about Z, so the tip's RZ is held and R = +3000 N*m. Each may carry [0, 3000]; the first in
/// the model's order carries the whole. The rows, the ranges and the warning are in newton
/// metres, the row's own unit.
#[test]
fn a_rotational_group_states_its_ranges_in_newton_metres() {
    let stop = |id: &str| json!({"id": format!("support:{id}"), "node": "node:S", "family": "nonlinear", "restraints": [], "provenance": PROV,
        "nonlinear": {"behavior": "one_way", "dof": "RZ", "initial_state": "active", "active_when": "positive_reaction"}});
    for exact in [true, false] {
        let mut doc = document(exact, vec![stop("m1"), stop("m2")], 0.0);
        doc["model"]["load_cases"][0]["primitive_loads"] = json!([{"id": "load:mz", "category": "concentrated_moment", "target": {"type": "node", "node": "node:S"},
            "direction": "rotation_z", "magnitude": q(-3000.0, "N*m"), "dimension": "moment", "provenance": PROV}]);
        for mode in MODES {
            let at = format!("exact={exact} {mode:?}");
            let env = solve(&doc, mode);
            assert_eq!(env["status"]["mechanics"], "MECHANICS_SOLVED", "{at}: {}", env["diagnostics"]);
            let rows: Vec<&Value> = env["results"].as_array().unwrap().iter()
                .filter(|r| r["kind"] == "nonlinear_support_final_reaction" && r["basis_ref"]["ref_id"] == CASE).collect();
            for (id, force, range) in [("m1", 3000.0, "0..3000"), ("m2", 0.0, "0..3000")] {
                let row = rows.iter().find(|r| r["entity_ref"] == format!("support:{id}")).unwrap_or_else(|| panic!("{at}: {id}"));
                assert_eq!(row["value"].as_f64().unwrap(), force, "{at}: {id}");
                assert_eq!(row["unit"], "N*m", "{at}: {id}'s row is in newton metres");
                assert!(row["metadata"]["basis"].as_str().unwrap().contains(&format!("share_range={range}")), "{at}: {id}: {}", row["metadata"]["basis"]);
            }
            let w = warnings(&env);
            assert_eq!(w.len(), 1, "{at}");
            assert_eq!(w[0]["message"], concat!("Load case case:conv: 2 supports hold node node:S direction RZ at one position; statics without loading history does not determine how they share the total reaction 3000 N*m. ",
                "support support:m1 carries 3000 N*m, range 0 to 3000; support support:m2 carries 0 N*m, range 0 to 3000. 0 more supports hold there. ",
                "Convention: a stop bearing in its direction carries the whole, a friction support beside it none; friction supports holding together share by capacity; of two stops of one direction, the first in model order. Each support's range is on its reaction row for this case, node and direction."), "{at}");
        }
    }
}

/// A friction support without a bearing normal is no holder (DEL-04-04: it is inactive and
/// free, and carries exactly zero). A rest bearing a positive reaction and a hold-down bearing
/// a negative one hold the tip's UY at the ground under +3700 N, so R = -3700 N: the rest may
/// carry [0, inf) and the hold-down (-inf, 0], so the rest's range is [0, inf) and the
/// hold-down's (-inf, -3700]; the convention gives the hold-down, the stop bearing in R's
/// sense, the whole. A shoe at the same DOF (mu 0.3) takes its normal from a rigid guide on
/// UZ that carries nothing, so it does not bear: it is published inactive at 0 N, its row
/// states no range, and the warning names two holders, not three.
#[test]
fn a_friction_support_without_a_bearing_normal_is_no_holder() {
    let hold = json!({"id": "support:hold", "node": "node:S", "family": "nonlinear", "restraints": [], "provenance": PROV,
        "nonlinear": {"behavior": "one_way", "dof": "UY", "initial_state": "active", "active_when": "negative_reaction"}});
    let free = json!({"id": "support:free", "node": "node:S", "family": "nonlinear", "restraints": [], "provenance": PROV,
        "nonlinear": {"behavior": "friction", "dof": "UY", "initial_state": "sticking", "friction_coefficient": q(0.3, "1"),
            "normal_reaction_source": {"support_ref": "support:guide", "dof": "UZ"}}});
    let guide = json!({"id": "support:guide", "node": "node:S", "family": "guide", "restraints": ["UZ"], "provenance": PROV});
    check("a shoe without a bearing normal", vec![rest("rest", "active"), hold, free, guide], 3700.0, &Expected {
        forces: &[("hold", -3700.0), ("rest", 0.0), ("free", 0.0)],
        ranges: &[("hold", "-inf..-3700"), ("rest", "0..inf")],
        message: concat!("Load case case:conv: 2 supports hold node node:S direction UY at one position; statics without loading history does not determine how they share the total reaction -3700 N. ",
            "support support:hold carries -3700 N, range -inf to -3700; support support:rest carries 0 N, range 0 to inf. 0 more supports hold there. ",
            "Convention: a stop bearing in its direction carries the whole, a friction support beside it none; friction supports holding together share by capacity; of two stops of one direction, the first in model order. Each support's range is on its reaction row for this case, node and direction."),
    });
    for exact in [true, false] {
        let doc = document(exact, vec![rest("rest", "active"), json!({"id": "support:hold", "node": "node:S", "family": "nonlinear", "restraints": [], "provenance": PROV,
            "nonlinear": {"behavior": "one_way", "dof": "UY", "initial_state": "active", "active_when": "negative_reaction"}}),
            json!({"id": "support:free", "node": "node:S", "family": "nonlinear", "restraints": [], "provenance": PROV,
            "nonlinear": {"behavior": "friction", "dof": "UY", "initial_state": "sticking", "friction_coefficient": q(0.3, "1"),
                "normal_reaction_source": {"support_ref": "support:guide", "dof": "UZ"}}}),
            json!({"id": "support:guide", "node": "node:S", "family": "guide", "restraints": ["UZ"], "provenance": PROV})], 3700.0);
        for mode in MODES {
            let at = format!("exact={exact} {mode:?}");
            let env = solve(&doc, mode);
            let basis = reaction(&env, "free").1;
            assert!(!basis.contains("share_range="), "{at}: the free shoe's row states no range: {basis}");
            assert!(basis.contains("final_state=inactive"), "{at}: it is published inactive: {basis}");
            let refs = warnings(&env)[0]["affected_refs"].as_array().unwrap().clone();
            assert!(!refs.iter().any(|r| r == "support:free"), "{at}: the warning does not name it: {refs:?}");
        }
    }
}
