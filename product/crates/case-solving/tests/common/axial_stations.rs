//! Axial compatibility of a feed with intermediate actions and a transverse terminal arm.

use super::*;

#[path = "return_paths.rs"]
mod return_paths;

type Section = (f64, f64);
const PIPE: Section = (0.12, 0.01);
const SLIM: Section = (0.03, 0.003);
const THICK: Section = (0.5, 0.05);
const HEAVY: Section = (0.5, 0.249);

fn ea((od, wall): Section) -> f64 {
    200e9 * std::f64::consts::PI * wall * (od - wall)
}

fn feed(axis: usize, ends: &[(f64, Section)], tip: [f64; 3], arm: Section, forces: &[(&str, &str, f64)]) -> Value {
    let mut doc = request(1., 1., "active", Form::Original);
    let model = &mut doc["model"];
    let point = |[x, y, z]: [f64; 3]| json!({"x":x,"y":y,"z":z});
    let mut nodes = vec![model["nodes"][0].clone()];
    let mut pipes = Vec::new();
    let mut from = String::from("A");
    for (i, &(location, (od, wall))) in ends.iter().chain([(0., arm)].iter()).enumerate() {
        let last = i == ends.len();
        let to = if last {
            "C".into()
        } else if i + 1 == ends.len() {
            "B".into()
        } else {
            format!("M{i}")
        };
        let mut v = [0.; 3];
        v[axis] = location;
        nodes.push(json!({"id":to,"position":point(if last { tip } else { v }),"provenance":"invented"}));
        let mut pipe = model["pipe_segments"][0].clone();
        pipe["id"] = json!(format!("{from}{to}"));
        pipe["from"] = json!(from);
        pipe["to"] = json!(to);
        pipe["section"]["outside_diameter"]["value"] = json!(od);
        pipe["section"]["wall_thickness"]["value"] = json!(wall);
        pipe["y_reference"] = point(if !last && axis == 2 { [1., 0., 0.] } else { [0., 0., 1.] });
        pipes.push(pipe);
        from = to;
    }
    model["nodes"] = json!(nodes);
    model["pipe_segments"] = json!(pipes);
    model["supports"].as_array_mut().unwrap().pop();
    model["supports"][1]["nonlinear"]["dof"] = json!(["UX", "UY", "UZ"][axis]);
    model["load_cases"][0]["primitive_loads"] = Value::Array(
        forces
            .iter()
            .enumerate()
            .map(|(i, &(node, dir, f))| {
                let (category, dimension, unit) = if dir.starts_with("rotation") {
                    ("concentrated_moment", "moment", "N*m")
                } else {
                    ("concentrated_force", "force", "N")
                };
                json!({"id":format!("force{i}"),"target":{"type":"node","node":node},"category":category,
               "dimension":dimension,"direction":dir,"magnitude":{"value":f,"unit":unit},"provenance":"invented"})
            })
            .collect(),
    );
    doc
}

fn spring(doc: &mut Value, node: &str, axis: &str, k: f64) {
    doc["model"]["supports"].as_array_mut().unwrap().push(json!({
        "id":"spring","node":node,"family":"spring","restraints":[axis],"provenance":"invented",
        "stiffness":{"dof":axis,"value":{"unit":"N/m","value":k}}
    }));
}

fn check_seat(out: &MechanicsEnvelope, active: bool, reaction: f64, movement: f64, at: &str) {
    let state = result(
        out,
        "rest",
        "nonlinear_support_active_set_state_code",
        None,
        "state_code",
        at,
    );
    assert_eq!(state, if active { 1. } else { 0. }, "{at}");
    for (kind, unit, target) in [
        ("nonlinear_support_final_reaction", "N", reaction),
        ("nonlinear_support_final_displacement", "mm", movement * 1000.),
    ] {
        let got = result(out, "rest", kind, None, unit, at);
        assert!(
            (got - target).abs() <= target.abs() * 1e-6,
            "{at} {kind} got {got}, expected {target}"
        );
    }
}

#[test]
fn a_remote_transverse_force_does_not_seat_a_pulled_feed() {
    let force = 1e-12;
    let mut doc = feed(
        1,
        &[(1., PIPE), (4., SLIM), (10., PIPE)],
        [0., 10.03, 0.04],
        HEAVY,
        &[("B", "global_y", force), ("C", "global_z", 1600.)],
    );
    doc["model"]["supports"].as_array_mut().unwrap().insert(
        1,
        json!({
            "id":"tip","node":"C","family":"guide","restraints":["UX"],"provenance":"invented"
        }),
    );
    spring(&mut doc, "M0", "UY", 1000.);
    // Why: The guide cannot carry Y. The first metre and its spring act in parallel.
    let first = force / (ea(PIPE) + 1000.);
    let travel = first + force * (3. / ea(SLIM) + 6. / ea(PIPE));
    solve(&doc, "guided tip", |out, at| {
        check_seat(out, false, 0., travel, at);
        let f = result(out, "spring", "support_reaction_component_v2", Some("Fy"), "N", at);
        assert!((f + 1000. * first).abs() <= 1e-6 * 1000. * first, "{at} {f}");
    });
}

#[test]
fn an_intermediate_spring_takes_its_share_of_a_small_station_load() {
    let mut doc = feed(
        0,
        &[(0.05, SLIM), (0.1, HEAVY), (0.3, SLIM), (0.5, HEAVY)],
        [1.5, 2., -1.5],
        PIPE,
        &[
            ("B", "global_x", -1e-12),
            ("M0", "global_x", -5e-13),
            ("C", "global_z", 1600.),
        ],
    );
    doc["model"]["supports"][1]["nonlinear"] = json!({"behavior":"lift_off","dof":"UX",
        "initial_state":"inactive","contact_when":"positive_reaction"});
    spring(&mut doc, "M0", "UX", 5e10);
    let k = 1. / (0.25 / ea(HEAVY) + 0.2 / ea(SLIM));
    let share = 5e-13 * k / (ea(SLIM) / 0.05 + 5e10 + k);
    solve(&doc, "loaded spring", |out, at| {
        check_seat(out, true, 1e-12 + share, 0., at)
    });
}

#[test]
fn transfer_the_force_of_a_free_side_arm_at_its_own_station() {
    let mut doc = feed(
        2,
        &[(2., THICK), (10., THICK)],
        [0.005, 0., 10.],
        PIPE,
        &[("B", "global_z", -0.00016), ("T", "global_z", 0.0008)],
    );
    let model = &mut doc["model"];
    model["supports"][1]["nonlinear"] = json!({"behavior":"lift_off","dof":"UZ",
        "initial_state":"active","contact_when":"positive_reaction"});
    model["nodes"].as_array_mut().unwrap().push(json!({
        "id":"T","position":{"x":0.4,"y":0.,"z":2.},"provenance":"invented"
    }));
    let mut branch = model["pipe_segments"][2].clone();
    branch["id"] = json!("branch");
    branch["from"] = json!("M0");
    branch["to"] = json!("T");
    model["pipe_segments"].as_array_mut().unwrap().push(branch);
    // Why: The station force acts through one fifth of the feed. Rounding it first would lose the contact sign.
    let reaction = 0.00016_f64.mul_add(5., -0.0008) / 5.;
    assert!(reaction > 0.);
    solve(&doc, "loaded side arm", |out, at| {
        check_seat(out, true, reaction, 0., at)
    });
}

#[test]
fn nearly_opposing_thrusts_can_leave_a_small_opening() {
    let mut doc = feed(
        1,
        &[(0.05, THICK), (0.35, HEAVY), (0.5, THICK)],
        [0., 0.3, 0.5],
        THICK,
        &[
            ("C", "global_y", 0.00016),
            ("M0", "global_y", -0.00048000000000000007),
            ("M1", "global_y", -0.00016),
            ("C", "rotation_x", 40.),
        ],
    );
    doc["model"]["supports"][1]["nonlinear"]["initial_state"] = json!("inactive");
    // Why: The middle span carries zero thrust. The exact binary inputs give the following sum of thrust times span.
    let travel = 575019600422665. * 2_f64.powi(-119) / ea(THICK);
    solve(&doc, "opposing thrusts", |out, at| {
        check_seat(out, false, 0., travel, at)
    });
}

#[test]
fn a_spring_on_a_seated_rest_carries_no_force() {
    let mut doc = feed(
        1,
        &[(2., HEAVY)],
        [0.3, 2., 0.],
        THICK,
        &[
            ("B", "global_y", 1e-12),
            ("C", "global_z", 0.002),
            ("C", "global_x", -300.),
        ],
    );
    doc["model"]["supports"][1]["nonlinear"] = json!({"behavior":"lift_off","dof":"UY",
        "initial_state":"inactive","contact_when":"negative_reaction"});
    spring(&mut doc, "B", "UY", 1000.);
    solve(&doc, "spring at the seat", |out, at| {
        check_seat(out, true, -1e-12, 0., at);
        assert_eq!(
            result(out, "spring", "support_reaction_component_v2", Some("Fy"), "N", at),
            0.,
            "{at}"
        );
    });
}

#[test]
fn opposing_end_loads_shorten_only_the_feed_beyond_the_loaded_station() {
    let mut doc = feed(
        1,
        &[(0.05, THICK), (0.45, HEAVY), (0.5, PIPE)],
        [0.004, 0.502, -0.003],
        THICK,
        &[
            ("C", "global_y", -1e-12),
            ("M0", "global_y", 1e-12),
            ("C", "rotation_z", 40.),
        ],
    );
    doc["model"]["supports"][1]["nonlinear"] = json!({"behavior":"lift_off","dof":"UY",
        "initial_state":"active","contact_when":"negative_reaction"});
    spring(&mut doc, "M1", "UZ", 1000.);
    // Why: Both axial forces cancel on the first span. Neither the couple nor the transverse spring supplies thrust.
    let travel = -1e-12 * (0.4 / ea(HEAVY) + 0.05 / ea(PIPE));
    solve(&doc, "opposing end loads", |out, at| {
        check_seat(out, false, 0., travel, at)
    });
}

#[test]
fn a_tip_couple_cannot_reverse_a_compressive_feed_load() {
    let mut doc = feed(
        2,
        &[(0.2, HEAVY), (0.4, HEAVY), (0.8, THICK), (2., SLIM)],
        [-0.003, 0.004, 2.002],
        THICK,
        &[
            ("C", "global_z", -1e-12),
            ("M0", "global_x", -7.),
            ("M1", "global_z", -5e-13),
            ("C", "rotation_y", 40.),
        ],
    );
    doc["model"]["supports"][1]["nonlinear"]["initial_state"] = json!("inactive");
    let first = 0.4 / ea(HEAVY);
    let reaction = 1e-12 + 5e-13 * first / (first + 0.4 / ea(THICK) + 1.2 / ea(SLIM));
    for mode in [SparseInteractive, DenseScrutiny] {
        let value = run_linear_static_preview_value_with_mode(doc.clone(), mode).unwrap();
        let typed = run_linear_static_preview_with_mode(serde_json::from_value(doc.clone()).unwrap(), mode);
        for (entry, out) in [("value", value), ("typed", typed)] {
            let at = &format!("compressive feed {mode:?} {entry}");
            if out.status.mechanics == "MECHANICS_SOLVED" {
                check_seat(&out, true, reaction, 0., at);
            } else {
                // Why: A failed original-equation check must withhold the result, including the contact state.
                assert_eq!(out.status.mechanics, "MODEL_INCOMPLETE", "{at}");
                assert!(out.results.is_empty(), "{at}");
                assert!(
                    out.diagnostics
                        .iter()
                        .any(|d| d.code == "NUMERICAL_INTEGRITY_UNRESOLVED"
                            && d.message
                                .contains("original-equation residual failed after bounded refinement")),
                    "{at} {:?}",
                    out.diagnostics
                );
            }
        }
    }
}

#[test]
fn a_one_way_rest_releases_with_or_without_a_small_transverse_tip_load() {
    for force in [0., 1e-6] {
        let mut loads = vec![("B", "global_z", 0.00016)];
        if force != 0. {
            loads.push(("C", "global_y", force));
        }
        let doc = feed(2, &[(2., PIPE)], [0.05, 0., 2.], PIPE, &loads);
        solve(&doc, "one-way transverse arm", |out, at| {
            check_seat(out, false, 0., 0.00016 * 2. / ea(PIPE), at);
        });
    }
}

fn rigidity((diameter, wall): Section) -> f64 {
    200e9 * std::f64::consts::PI * (diameter.powi(4) - (diameter - 2. * wall).powi(4)) / 64.
}

fn guide(doc: &mut Value, node: &str, directions: &[&str]) {
    doc["model"]["supports"].as_array_mut().unwrap().push(json!({
        "id":"guide","node":node,"family":"guide","restraints":directions,"provenance":"invented"
    }));
}

fn second_arm(doc: &mut Value, from: &str, end: [f64; 3], (od, wall): Section, directions: &[&str]) {
    let model = &mut doc["model"];
    model["nodes"].as_array_mut().unwrap().push(json!({
        "id":"E","position":{"x":end[0],"y":end[1],"z":end[2]},"provenance":"invented"
    }));
    let mut branch = model["pipe_segments"][1].clone();
    branch["id"] = json!(format!("{from}E"));
    branch["from"] = json!(from);
    branch["to"] = json!("E");
    branch["section"]["outside_diameter"]["value"] = json!(od);
    branch["section"]["wall_thickness"]["value"] = json!(wall);
    branch["y_reference"] = json!({"x":1.,"y":0.,"z":0.});
    model["pipe_segments"].as_array_mut().unwrap().push(branch);
    if !directions.is_empty() {
        guide(doc, "E", directions);
    }
}

#[test]
fn a_loaded_arm_must_balance_the_guide_and_bend_the_slim_first_span() {
    let mut doc = feed(
        1,
        &[(1., SLIM), (9., HEAVY), (10., HEAVY)],
        [0., 10., 0.005],
        HEAVY,
        &[
            ("B", "global_y", -0.00016),
            ("C", "global_x", -300.),
            ("C", "global_z", -300.),
        ],
    );
    doc["model"]["supports"][1]["nonlinear"] = json!({"behavior":"lift_off","dof":"UY",
        "initial_state":"inactive","contact_when":"negative_reaction"});
    doc["model"]["pipe_segments"][3]["y_reference"] = json!({"x":1.,"y":0.,"z":0.});
    guide(&mut doc, "M0", &["UX"]);
    spring(&mut doc, "M1", "UY", 5e10);

    // Why: Compatibility a metre from the clamp gives 300(3×10−1)/2 N and a slope of −675/EI there.
    let movement = -675. * 9. / rigidity(SLIM) - 300. * 9_f64.powi(3) / (3. * rigidity(HEAVY));
    let left = 1. / (1. / ea(SLIM) + 8. / ea(HEAVY));
    let travel = -0.00016 * (1. / (left + 5e10) + 1. / ea(HEAVY));
    // Why: The guide section has equal 2700 N m bending components and carries only the unsprung share of thrust.
    let stress =
        2700_f64.hypot(2700.) * 0.015 * 200e9 / rigidity(SLIM) + 0.00016 * left / (left + 5e10) * 200e9 / ea(SLIM);
    for mode in [SparseInteractive, DenseScrutiny] {
        let value = run_linear_static_preview_value_with_mode(doc.clone(), mode).unwrap();
        let typed = run_linear_static_preview_with_mode(serde_json::from_value(doc.clone()).unwrap(), mode);
        for (entry, out) in [("value", value), ("typed", typed)] {
            let at = &format!("slim span {mode:?} {entry}");
            if out.status.mechanics != "MECHANICS_SOLVED" {
                assert_eq!(mode, SparseInteractive, "{at} {:?}", out.diagnostics);
                assert_eq!(out.status.mechanics, "MODEL_INCOMPLETE", "{at}");
                assert!(out.results.is_empty(), "{at}");
                assert!(
                    out.diagnostics
                        .iter()
                        .any(|d| d.code == "NUMERICAL_INTEGRITY_UNRESOLVED"
                            && d.message
                                .contains("nonpositive or cancellation-unresolved structural pivot")),
                    "{at} {:?}",
                    out.diagnostics
                );
                continue;
            }
            let x = result(&out, "B", "global_nodal_displacement_x", None, "mm", at) / 1000.;
            let maximum = result(&out, "AM0", "pipe_elastic_normal_stress_maximum_v2", None, "Pa", at);
            let anchor = result(&out, "root", "support_reaction_component_v2", Some("Fx"), "N", at);
            let bearing = result(&out, "guide", "support_reaction_component_v2", Some("Fx"), "N", at);
            assert!(
                (x - movement).abs() <= 1e-12 + 1e-6 * movement.abs(),
                "{at} x {x}, expected {movement}"
            );
            assert!(
                (maximum - stress).abs() <= 0.1 + 1e-6 * stress,
                "{at} stress {maximum}, expected {stress}"
            );
            assert!((bearing - 4350.).abs() <= 1e-4 + 1e-6 * 4350., "{at} guide {bearing}");
            assert!(
                (anchor + bearing - 300.).abs() <= 1e-4 + 1e-6 * 300.,
                "{at} sum {}",
                anchor + bearing
            );
            check_seat(&out, false, 0., travel, at);
        }
    }
}

#[test]
fn an_eccentric_pull_bears_on_the_rest_despite_a_larger_orthogonal_force() {
    let mut doc = feed(
        0,
        &[(2., THICK)],
        [2.002, -0.003, 0.004],
        HEAVY,
        &[("C", "global_x", 1e-12), ("C", "global_y", -300.)],
    );
    doc["model"]["supports"][1]["nonlinear"] = json!({"behavior":"one_way","dof":"UX",
        "initial_state":"inactive","active_when":"negative_reaction"});
    second_arm(&mut doc, "B", [2., 0., 0.2], THICK, &["UZ", "UX"]);
    // Why: At the held seat the tip force causes a small Y moment. The guided arm shares that moment.
    let (l, h) = (2_f64, 0.2_f64);
    let ei = rigidity(THICK);
    let arm = 3. * ei / h;
    let feed = 4. * ei / l - (6. * ei / l.powi(2)).powi(2) / (12. * ei / l.powi(3) + ea(THICK) / h);
    let angle = 0.004 * 1e-12 / (feed + arm);
    let reaction = arm * angle / h - 1e-12;
    assert!(reaction < 0.);
    solve(&doc, "guided pull", |out, at| check_seat(out, true, reaction, 0., at));
}

#[test]
fn guided_arm_rotation_leaves_the_rest_open() {
    let mut doc = feed(
        1,
        &[(10., PIPE)],
        [-1.5, 11., 2.],
        PIPE,
        &[
            ("B", "global_y", 1e-12),
            ("C", "rotation_y", 40.),
            ("E", "global_x", 1600.),
        ],
    );
    doc["model"]["supports"][1]["nonlinear"] = json!({"behavior":"lift_off","dof":"UZ",
        "initial_state":"inactive","contact_when":"negative_reaction"});
    second_arm(&mut doc, "B", [0., 10., -0.05], THICK, &["UY", "UX"]);
    // Why: The guide sees Y travel plus arm length times rotation. Free Z travel is half the span times rotation.
    let (l, h) = (10., 0.05_f64);
    let arm = 3. * rigidity(THICK) / h.powi(3);
    let rotation = -h * 1e-12 / ((ea(PIPE) / l) * (rigidity(PIPE) / (l * arm) + h * h) + rigidity(PIPE) / l);
    let travel = l * rotation / 2.;
    assert!(travel < 0.);
    solve(&doc, "rotated guide", |out, at| check_seat(out, false, 0., travel, at));
}

#[test]
fn a_zero_clearance_stop_distinguishes_a_tie_from_push_and_pull() {
    for initial in ["active", "inactive"] {
        for force in [0., 0.00016, -0.00016] {
            let mut loads = vec![("C", "global_y", 1600.)];
            if force != 0. {
                loads.push(("B", "global_x", force));
            }
            let mut doc = feed(0, &[(10., PIPE)], [10., 0.005, 0.], THICK, &loads);
            doc["model"]["supports"][1]["nonlinear"] = json!({"behavior":"gap","dof":"UX",
                "initial_state":initial,"closes_when":"positive_displacement","gap":{"value":0.,"unit":"m"}});
            // Why: At zero thrust either contact label can carry zero force at the stop.
            solve(&doc, "zero clearance", |out, at| {
                let state = result(
                    out,
                    "rest",
                    "nonlinear_support_active_set_state_code",
                    None,
                    "state_code",
                    at,
                );
                let closed = if force == 0. { state == 1. } else { force > 0. };
                check_seat(out, closed, -force.max(0.), force.min(0.) * 10. / ea(PIPE), at);
                let y = result(out, "B", "global_nodal_displacement_y", None, "mm", at) / 1000.;
                let reference = 1600. * 10_f64.powi(3) / (3. * rigidity(PIPE));
                assert!((y - reference).abs() <= 1e-6 * reference, "{at} y={y}");
            });
        }
    }
}

#[test]
fn a_free_arm_with_only_transverse_forces_cannot_load_an_axial_stop() {
    let mut doc = feed(
        0,
        &[(0.35, HEAVY), (0.5, PIPE)],
        [0.53, 0.04, 0.],
        THICK,
        &[("C", "global_z", 1600.), ("C", "global_y", 0.002)],
    );
    doc["model"]["supports"][1]["nonlinear"]["initial_state"] = json!("inactive");
    solve(&doc, "transverse forces", |out, at| {
        let x = result(out, "rest", "nonlinear_support_final_displacement", None, "mm", at);
        let f = result(out, "rest", "nonlinear_support_final_reaction", None, "N", at);
        assert!(x.abs() <= 1e-9 && f.abs() <= 1e-4, "{at} movement {x}, reaction {f}");
        let z = result(out, "root", "support_reaction_component_v2", Some("Fz"), "N", at);
        assert!((z + 1600.).abs() <= 1e-6 * 1600., "{at} Fz={z}");
    });
}

#[test]
fn a_guide_on_a_side_branch_takes_load_at_its_own_station() {
    let mut doc = feed(
        1,
        &[(4., THICK), (10., THICK)],
        [0.004, 10.002, -0.003],
        THICK,
        &[("B", "global_y", 1000.), ("M0", "global_y", -3000.)],
    );
    doc["model"]["supports"][1]["nonlinear"]["active_when"] = json!("negative_reaction");
    second_arm(&mut doc, "M0", [0., 4., 0.4], PIPE, &["UY"]);
    // Why: Each unit of guide load bends the branch and turns its base on the first four metres of feed.
    let arm = 1. / (0.4_f64.powi(3) / (3. * rigidity(PIPE)) + 0.4 * 0.4 * 4. / rigidity(THICK));
    let at_branch = -2000. / (ea(THICK) / 4. + arm);
    let travel = at_branch + 1000. * 6. / ea(THICK);
    solve(&doc, "side guide", |out, at| {
        check_seat(out, false, 0., travel, at);
        let f = result(out, "guide", "support_reaction_component_v2", Some("Fy"), "N", at);
        let expected = -at_branch * arm;
        assert!(
            (f - expected).abs() <= 1e-6 * expected.abs(),
            "{at} force {f}, expected {expected}"
        );
    });
}

#[test]
fn a_small_eccentric_thrust_can_seat_a_fork_beside_a_transverse_load() {
    let mut doc = feed(
        0,
        &[(10., PIPE)],
        [10.03, 0.04, 0.],
        HEAVY,
        &[
            ("C", "global_x", 1e-12),
            ("C", "rotation_y", 40.),
            ("E", "global_z", -300.),
        ],
    );
    doc["model"]["supports"][1]["nonlinear"] = json!({"behavior":"lift_off","dof":"UY",
        "initial_state":"inactive","contact_when":"positive_reaction"});
    second_arm(&mut doc, "B", [10., 0.3, 0.3], PIPE, &[]);
    // Why: Only the axial pull acts about Z. The held tip of the feed carries 3M/(2L).
    let reaction = 1e-12 * 0.04 * 3. / 20.;
    solve(&doc, "eccentric thrust", |out, at| {
        check_seat(out, true, reaction, 0., at)
    });
}

#[test]
fn a_couple_nearly_cancelling_the_moment_of_a_tip_load_keeps_its_sign() {
    let mut doc = feed(
        2,
        &[(0.8, PIPE), (2., PIPE)],
        [0.04, 0., 2.03],
        HEAVY,
        &[
            ("C", "global_z", 1000.),
            ("C", "rotation_y", 40.),
            ("E", "global_x", 1600.),
        ],
    );
    doc["model"]["supports"][1]["nonlinear"] = json!({"behavior":"lift_off","dof":"UX",
        "initial_state":"inactive","contact_when":"positive_reaction"});
    second_arm(&mut doc, "B", [0., 0.2, 2.], PIPE, &["UX"]);
    // Why: The guide takes the direct load at E. The net Y moment at B comes only from the other arm.
    let moment = (-1000_f64).mul_add(0.04, 40.);
    let reaction = -3. * moment / 4.;
    assert!(reaction > 0.);
    solve(&doc, "opposed couple", |out, at| {
        check_seat(out, true, reaction, 0., at)
    });
}
