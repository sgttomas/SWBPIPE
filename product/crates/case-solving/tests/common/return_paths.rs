//! Closed feed and return paths under a free, guided or held tip.

use super::*;

// Why: Independent targets below use a cut at C, matching translations and rotations by member flexibility.
fn close_return(doc: &mut Value) {
    let mut pipe = doc["model"]["pipe_segments"][0].clone();
    pipe["id"] = json!("AC");
    pipe["to"] = json!("C");
    pipe["section"]["outside_diameter"]["value"] = json!(SLIM.0);
    pipe["section"]["wall_thickness"]["value"] = json!(SLIM.1);
    pipe["y_reference"] = json!({"x":0.,"y":0.,"z":1.});
    doc["model"]["pipe_segments"].as_array_mut().unwrap().push(pipe);
}

// Why: The two paths to C must agree in all six motions, so the return carries part of the tip load.
fn return_force(out: &MechanicsEnvelope, component: &str, expected: f64, at: &str) {
    let row = out
        .results
        .iter()
        .find(|r| {
            r.entity_ref == "AC"
                && r.kind == "element_global_end_force_v1"
                && r.metadata
                    .as_ref()
                    .is_some_and(|m| m.component == component && m.location == "end_j")
        })
        .unwrap();
    assert_eq!(row.unit, "N");
    assert!(
        (row.value - expected).abs() <= 1e-4 + 1e-6 * expected.abs(),
        "{at} {component} {}",
        row.value
    );
}

#[test]
fn a_short_arm_with_a_return_does_not_load_a_released_rest() {
    let mut doc = feed(
        2,
        &[(2., THICK), (4., PIPE), (10., THICK)],
        [0.005, 0., 10.],
        HEAVY,
        &[("C", "global_z", 1000.), ("C", "global_x", 1600.)],
    );
    close_return(&mut doc);
    solve(&doc, "return to the clamp", |out, at| {
        check_seat(out, false, 0., 3.946377328504483e-6, at);
        let rest = result(out, "rest", "support_reaction_component_v2", Some("Fz"), "N", at);
        assert_eq!(rest, 0., "{at}");
        return_force(out, "Fz", -140.69989993380727, at);
        let root = result(out, "root", "support_reaction_component_v2", Some("My"), "N*m", at);
        let moment = 10. * 1600. - 0.005 * 1000.;
        assert!((root + moment).abs() <= 1e-4 + 1e-6 * moment, "{at} My {root}");
    });
}

#[test]
fn reversing_the_load_on_a_closed_frame_seats_the_stop_without_losing_bending() {
    for sign in [1., -1.] {
        let mut doc = feed(
            1,
            &[(2., PIPE), (10., PIPE)],
            [0., 10., 0.005],
            PIPE,
            &[
                ("B", "global_y", -0.3 * sign),
                ("M0", "global_y", 3. * 0.3 * sign),
                ("C", "global_x", 1600. * sign),
            ],
        );
        doc["model"]["pipe_segments"][2]["y_reference"] = json!({"x":1.,"y":0.,"z":0.});
        doc["model"]["supports"][1]["nonlinear"] = json!({"behavior":"lift_off","dof":"UY",
            "initial_state":"active","contact_when":"negative_reaction"});
        close_return(&mut doc);
        solve(&doc, &format!("transverse load sign {sign}"), |out, at| {
            let ux = result(out, "B", "global_nodal_displacement_x", None, "mm", at);
            let expected = sign * 503.7628138337543;
            assert!((ux - expected).abs() <= 1e-9 + 1e-6 * expected.abs(), "{at} B ux {ux}");
            return_force(out, "Fx", sign * 7.095438987673725, at);
            if sign > 0. {
                check_seat(out, false, 0., -1.6171988541194984e-9, at);
            } else {
                check_seat(out, true, -0.12, 0., at);
            }
        });
    }
}

#[test]
fn a_skew_return_bends_the_feed_under_an_axial_load() {
    let mut doc = feed(
        0,
        &[(2., PIPE), (7., PIPE), (10., PIPE)],
        [10.002, -0.003, 0.004],
        PIPE,
        &[("B", "global_x", -1000.)],
    );
    doc["model"]["supports"][1]["nonlinear"] = json!({"behavior":"lift_off","dof":"UX",
        "initial_state":"active","contact_when":"negative_reaction"});
    close_return(&mut doc);
    solve(&doc, "skew return", |out, at| {
        check_seat(out, false, 0., -1.347684673135154e-5, at);
        return_force(out, "Fx", -68.54722093506845, at);
        let uy = result(out, "M1", "global_nodal_displacement_y", None, "mm", at);
        let expected = 1.1101981178453127e-3;
        assert!((uy - expected).abs() <= 1e-9 + 1e-6 * expected, "{at} M1 uy {uy}");
    });
}

fn add_return_clamp(doc: &mut Value) {
    close_return(doc);
    let model = &mut doc["model"];
    model["nodes"].as_array_mut().unwrap().push(json!({
        "id":"D","position":{"x":0.031,"y":0.,"z":0.},"provenance":"invented"
    }));
    let pipe = model["pipe_segments"].as_array_mut().unwrap().last_mut().unwrap();
    pipe["id"] = json!("DC");
    pipe["from"] = json!("D");
    let mut second = model["supports"][0].clone();
    second["id"] = json!("second");
    second["node"] = json!("D");
    model["supports"].as_array_mut().unwrap().push(second);
}

fn impose_return_motion(doc: &mut Value) {
    doc["model"]["load_cases"][0]["primitive_loads"]
        .as_array_mut()
        .unwrap()
        .push(json!({
            "id":"move","category":"imposed_displacement","dimension":"displacement","direction":"UX",
            "target":{"type":"support","support":"second","dof":"UX"},
            "magnitude":{"value":0.002,"unit":"m"},"provenance":"invented"
        }));
}

#[test]
fn a_separate_return_support_keeps_its_own_motion_and_reaction() {
    let mut frame = feed(
        1,
        &[(2., PIPE), (10., PIPE)],
        [0., 10., 0.005],
        PIPE,
        &[
            ("B", "global_y", -0.3),
            ("M0", "global_y", 3. * 0.3),
            ("C", "global_x", 1600.),
        ],
    );
    let model = &mut frame["model"];
    model["pipe_segments"][2]["y_reference"] = json!({"x":1.,"y":0.,"z":0.});
    model["supports"][1]["nonlinear"] = json!({"behavior":"lift_off","dof":"UY",
        "initial_state":"active","contact_when":"negative_reaction"});
    add_return_clamp(&mut frame);
    solve(&frame, "stationary return clamp", |out, at| {
        // Why: Compatibility at C now gives separate reactions at A and D. The offset puts B on the stop.
        check_seat(out, true, -7824.035199790721, 0., at);
        let y = result(out, "second", "support_reaction_component_v2", Some("Fy"), "N", at);
        let x = result(out, "B", "global_nodal_displacement_x", None, "mm", at);
        assert!(
            (y - 7824.155199790722).abs() <= 1e-4 + 1e-6 * 7824.155199790722,
            "{at} D reaction {y}"
        );
        assert!(
            (x - 496.12615356457485).abs() <= 1e-9 + 1e-6 * 496.12615356457485,
            "{at} B ux {x}"
        );
    });
    let mut guided = frame.clone();
    guided["model"]["supports"][2]["family"] = json!("guide");
    guided["model"]["supports"][2]["restraints"] = json!(["UX"]);
    solve(&guided, "guided return", |out, at| {
        let y = result(out, "D", "global_nodal_displacement_y", None, "mm", at);
        let reaction = result(out, "second", "support_reaction_component_v2", Some("Fx"), "N", at);
        assert!(
            (y + 1.5668860462439925).abs() <= 1e-9 + 1e-6 * 1.5668860462439925,
            "{at} D uy {y}"
        );
        assert!(
            (reaction - 3.5476664193793996).abs() <= 1e-4 + 1e-6 * 3.5476664193793996,
            "{at} D Fx {reaction}"
        );
    });
    impose_return_motion(&mut frame);
    solve(&frame, "moving return clamp", |out, at| {
        let x = result(out, "D", "global_nodal_displacement_x", None, "mm", at);
        assert_eq!(x, 2., "{at}");
    });
}

#[test]
fn moving_the_return_clamp_changes_the_vertical_load_share() {
    let mut doc = feed(
        2,
        &[(2., THICK), (4., PIPE), (10., THICK)],
        [0.005, 0., 10.],
        HEAVY,
        &[("C", "global_z", -1000.), ("C", "global_x", -1600.)],
    );
    add_return_clamp(&mut doc);
    impose_return_motion(&mut doc);
    solve(&doc, "moving vertical return", |out, at| {
        // Why: Include D's 2 mm translation in compatibility at C before balancing the load at B.
        let x = result(out, "D", "global_nodal_displacement_x", None, "mm", at);
        assert_eq!(x, 2., "{at}");
        let d = result(out, "second", "support_reaction_component_v2", Some("Fz"), "N", at);
        let share = -2548.958371099342_f64;
        assert!((d - share).abs() <= 1e-4 + 1e-6 * share.abs(), "{at} D reaction {d}");
        check_seat(out, true, 1000. - share, 0., at);
    });
}

fn sensitive_solve(
    doc: &Value,
    label: &str,
    refusal: &str,
    check: impl Fn(&MechanicsEnvelope, &str),
) {
    for mode in [DenseScrutiny, SparseInteractive] {
        let value = run_linear_static_preview_value_with_mode(doc.clone(), mode).unwrap();
        let typed =
            run_linear_static_preview_with_mode(serde_json::from_value(doc.clone()).unwrap(), mode);
        for (entry, out) in [("value", value), ("typed", typed)] {
            let at = &format!("{label} {mode:?} {entry}");
            if mode == SparseInteractive {
                assert_eq!(out.status.mechanics, "MODEL_INCOMPLETE", "{at}");
                assert!(out.results.is_empty(), "{at}");
                assert!(
                    out.diagnostics
                        .iter()
                        .any(|d| d.code == "NUMERICAL_INTEGRITY_UNRESOLVED"
                            && d.message.contains(refusal)),
                    "{at} {:?}",
                    out.diagnostics
                );
            } else {
                assert_eq!(
                    out.status.mechanics, "MECHANICS_SOLVED",
                    "{at} {:?}",
                    out.diagnostics
                );
                check(&out, at);
            }
        }
    }
}

fn offset_return(doc: &mut Value, offset: [f64; 3], section: Section, vertical: bool) {
    add_return_clamp(doc);
    let m = &mut doc["model"];
    m["nodes"].as_array_mut().unwrap().last_mut().unwrap()["position"] =
        json!({"x":offset[0],"y":offset[1],"z":offset[2]});
    let pipe = m["pipe_segments"]
        .as_array_mut()
        .unwrap()
        .last_mut()
        .unwrap();
    pipe["section"]["outside_diameter"]["value"] = json!(section.0);
    pipe["section"]["wall_thickness"]["value"] = json!(section.1);
    if vertical {
        pipe["y_reference"] = json!({"x":1.,"y":0.,"z":0.});
    }
    m["supports"].as_array_mut().unwrap().pop();
}

#[test]
fn a_guided_return_remains_free_to_swing_beside_the_held_joint() {
    let mut doc = feed(
        2,
        &[(2., PIPE), (10., PIPE)],
        [0.005, 0., 10.],
        PIPE,
        &[("B", "global_z", 0.3), ("C", "global_x", 1600.)],
    );
    offset_return(&mut doc, [0., 0.031, 0.], SLIM, true);
    guide(&mut doc, "D", &["UZ"]);
    let m = &mut doc["model"];
    m["pipe_segments"][2]["y_reference"] = json!({"x":0.,"y":1.,"z":0.});
    m["supports"][1]["nonlinear"] = json!({"behavior":"lift_off","dof":"UZ","initial_state":"inactive","contact_when":"negative_reaction"});
    m["supports"].as_array_mut().unwrap().swap(1, 2);
    solve(&doc, "guided return", |out, at| {
        check_seat(out, true, -0.3, 0., at);
        check_force(out, "DC", "end_i", "Fz", 0., at);
        // Why: D follows the tip displacement and rotation of the cantilever without bending the return.
        let expected = -1000. * 1600. * 10_f64.powi(3) / (6. * rigidity(PIPE))
            + 1000. * 1600. * 0.005 / ea(PIPE);
        let dx = result(out, "D", "global_nodal_displacement_x", None, "mm", at);
        assert!(
            (dx - expected).abs() <= 1e-9 + 1e-6 * expected.abs(),
            "{at} D ux {dx}"
        );
    });
}

#[test]
fn the_spring_on_a_return_takes_its_share_without_holding_the_other_directions() {
    let mut doc = feed(
        2,
        &[(2., THICK), (4., PIPE), (10., THICK)],
        [0.005, 0., 10.],
        PIPE,
        &[
            ("B", "global_z", -1e-12),
            ("C", "global_x", 1600.),
            ("M0", "global_z", 3e-12),
        ],
    );
    offset_return(&mut doc, [0., 0.031, 0.], SLIM, true);
    doc["model"]["pipe_segments"][3]["y_reference"] = json!({"x":0.,"y":1.,"z":0.});
    doc["model"]["supports"].as_array_mut().unwrap().pop();
    spring(&mut doc, "D", "UX", 5e7);
    solve(&doc, "sprung return", |out, at| {
        // Why: Releasing the spring and enforcing uD + Fx/k = 0 gives the reaction.
        let expected = 0.8912963935748336;
        let dx = result(out, "D", "global_nodal_displacement_x", None, "mm", at);
        assert!(
            (dx + 1000. * expected / 5e7).abs() <= 1e-9,
            "{at} D ux {dx}"
        );
        check_force(out, "DC", "end_i", "Fx", expected, at);
        check_force(out, "AM0", "end_i", "Fx", -1600. - expected, at);
    });
}

#[test]
fn a_guided_return_cannot_take_thrust_in_the_free_direction() {
    let mut doc = feed(
        2,
        &[(10., PIPE)],
        [0., 0.2, 10.],
        THICK,
        &[("C", "global_z", 1e-12), ("C", "global_y", 1600.)],
    );
    offset_return(&mut doc, [0., 0.031, 0.], THICK, true);
    guide(&mut doc, "D", &["UX", "UY"]);
    let m = &mut doc["model"];
    m["pipe_segments"][1]["y_reference"] = json!({"x":1.,"y":0.,"z":0.});
    m["supports"][1]["nonlinear"] = json!({"behavior":"gap","dof":"UZ","initial_state":"active","closes_when":"positive_displacement","gap":{"value":0.,"unit":"m"}});
    m["supports"].as_array_mut().unwrap().swap(1, 2);
    solve(&doc, "guided return with clearance", |out, at| {
        check_seat(out, true, -1e-12, 0., at);
        check_force(out, "DC", "end_i", "Fy", 797.539904602337, at);
    });
}

#[test]
fn skew_arms_bend_the_feed_beside_a_guide() {
    let mut fork = feed(
        2,
        &[(9.5, SLIM), (10., HEAVY)],
        [-0.003, 0.004, 10.002],
        THICK,
        &[
            ("B", "global_z", 1000.),
            ("C", "global_x", 1600.),
            ("E", "global_x", -300.),
        ],
    );
    second_arm(&mut fork, "B", [0., -0.3, 10.], THICK, &["UZ", "UX"]);
    fork["model"]["supports"].as_array_mut().unwrap().swap(1, 2);
    let mut back = feed(
        1,
        &[(1., SLIM), (9., HEAVY), (10., HEAVY)],
        [0.004, 10.002, -0.003],
        HEAVY,
        &[("B", "global_y", 1e-12), ("C", "global_z", 1600.)],
    );
    offset_return(&mut back, [0.031, 0., 0.], THICK, false);
    guide(&mut back, "D", &["UZ", "UX"]);
    let m = &mut back["model"];
    for span in &mut m["pipe_segments"].as_array_mut().unwrap()[..3] {
        span["y_reference"] = json!({"x":1.,"y":0.,"z":0.});
    }
    m["pipe_segments"][3]["y_reference"] = json!({"x":0.,"y":1.,"z":0.});
    m["supports"][1]["nonlinear"]["initial_state"] = json!("inactive");
    m["supports"].as_array_mut().unwrap().swap(1, 2);
    // Why: The largest translations are C along X for the fork and along Z for the return.
    for (doc, kind, target, peak_mm) in [
        (
            fork,
            "global_nodal_displacement_y",
            0.4153371374095977_f64,
            373.02595891821916,
        ),
        (
            back,
            "global_nodal_displacement_x",
            0.5739695420709054_f64,
            9040.665244649082,
        ),
    ] {
        sensitive_solve(
            &doc,
            kind,
            "nonpositive or cancellation-unresolved structural pivot",
            |out, at| {
                let state = result(
                    out,
                    "rest",
                    "nonlinear_support_active_set_state_code",
                    None,
                    "state_code",
                    at,
                );
                assert_eq!(state, 0., "{at}");
                let value = result(out, "C", kind, None, "mm", at);
                assert!(
                    (value - target).abs() <= 1e-9 + (1e-6_f64 * target.abs()).max(1e-8 * peak_mm),
                    "{at} C {value}"
                );
            },
        );
    }
}

#[test]
fn the_guided_return_and_the_joint_balance_a_couple_with_a_small_thrust() {
    let mut doc = feed(
        1,
        &[(2., THICK), (4., PIPE), (10., THICK)],
        [0., 10., 0.005],
        THICK,
        &[
            ("C", "global_y", 0.00016),
            ("B", "global_z", -300.),
            ("C", "rotation_y", -40.),
        ],
    );
    offset_return(&mut doc, [0.031, 0., 0.], SLIM, false);
    guide(&mut doc, "D", &["UY"]);
    let m = &mut doc["model"];
    for span in &mut m["pipe_segments"].as_array_mut().unwrap()[..4] {
        span["y_reference"] = json!({"x":1.,"y":0.,"z":0.});
    }
    m["supports"][1]["nonlinear"] = json!({"behavior":"lift_off","dof":"UY","initial_state":"inactive","contact_when":"negative_reaction"});
    m["supports"].as_array_mut().unwrap().swap(1, 2);
    solve(&doc, "couple on guided return", |out, at| {
        check_seat(out, true, -0.00016000000001024223, 0., at);
        check_force(out, "DC", "end_i", "Fy", 1.024221077154215e-14, at);
        let moment = result(
            out,
            "root",
            "support_reaction_component_v2",
            Some("My"),
            "N*m",
            at,
        );
        assert!((moment - 40.).abs() <= 1e-4, "{at} My {moment}");
    });
}

#[test]
fn correcting_a_return_leaves_upstream_axial_and_torsional_motion_intact() {
    for sprung in [false, true] {
        let mut doc = feed(
            2,
            &[(2., PIPE), (10., PIPE)],
            [-0.003, 0.004, 10.002],
            HEAVY,
            if sprung {
                &[
                    ("B", "global_z", 1e-12),
                    ("B", "global_y", 1600.),
                    ("C", "rotation_x", -40.),
                ]
            } else {
                &[
                    ("B", "global_z", -1e-12),
                    ("C", "global_x", -300.),
                    ("M0", "global_z", 3e-12),
                ]
            },
        );
        offset_return(
            &mut doc,
            [0., 0.031, 0.],
            if sprung { SLIM } else { PIPE },
            true,
        );
        doc["model"]["supports"].as_array_mut().unwrap().pop();
        if sprung {
            spring(&mut doc, "D", "UX", 5e7);
        } else {
            guide(&mut doc, "D", &["UX", "UY"]);
        }
        sensitive_solve(
            &doc,
            "skew return on split feed",
            "nonpositive or cancellation-unresolved structural pivot",
            |out, at| {
                check_force(out, "BC", "end_i", "Fz", 0., at);
                check_force(
                    out,
                    "BC",
                    "end_i",
                    "Fx",
                    if sprung {
                        -5.097214682088594e-9
                    } else {
                        375.0199098151186
                    },
                    at,
                );
            },
        );
    }
}

fn check_force(out: &MechanicsEnvelope, pipe: &str, end: &str, axis: &str, target: f64, at: &str) {
    let row = out
        .results
        .iter()
        .find(|r| {
            r.kind == "element_global_end_force_v1"
                && r.entity_ref == pipe
                && r.metadata
                    .as_ref()
                    .is_some_and(|m| m.location == end && m.component == axis)
        })
        .unwrap();
    assert_eq!(row.unit, "N");
    assert!(
        (row.value - target).abs() <= 1e-4 + 1e-6 * target.abs(),
        "{at} {pipe} {end} {axis} got {}",
        row.value
    );
}

#[test]
fn a_fork_at_a_closed_stop_uses_the_seated_motion_for_its_end_forces() {
    let mut doc = feed(
        2,
        &[(2., THICK), (4., PIPE), (10., THICK)],
        [0.005, 0., 10.],
        HEAVY,
        &[
            ("B", "global_z", 1000.),
            ("C", "global_x", -1600.),
            ("C", "rotation_y", -40.),
            ("M0", "global_z", 0.9),
            ("E", "global_z", 1e-12),
        ],
    );
    second_arm(&mut doc, "B", [0., -0.3, 10.], HEAVY, &["UX", "UY"]);
    let m = &mut doc["model"];
    m["pipe_segments"][3]["y_reference"] = json!({"x":0.,"y":1.,"z":0.});
    m["supports"][1]["nonlinear"] = json!({"behavior":"gap","dof":"UZ","initial_state":"inactive",
        "closes_when":"positive_displacement","gap":{"value":0.,"unit":"m"}});
    m["supports"].as_array_mut().unwrap().swap(1, 2);
    // Why: The stop takes the load at B. Only the 0.9 N at M0 divides between the two axial stiffnesses.
    let left = ea(THICK) / 2.;
    let right = 1. / (2. / ea(PIPE) + 6. / ea(THICK));
    let share = 0.9 * right / (left + right);
    solve(&doc, "arm on stop", |out, at| {
        check_seat(out, true, -1000. - share - 1e-12, 0., at);
        for (pipe, target) in [("AM0", share - 0.9), ("M0M1", share), ("M1B", share)] {
            check_force(out, pipe, "end_i", "Fz", target, at);
            check_force(out, pipe, "end_j", "Fz", -target, at);
        }
    });
}

#[test]
fn a_pure_couple_on_the_free_branch_does_not_create_a_transverse_force() {
    let mut doc = feed(
        0,
        &[(1., SLIM), (9., HEAVY), (10., HEAVY)],
        [10., 0.005, 0.],
        THICK,
        &[
            ("B", "global_x", 0.3),
            ("B", "global_z", -300.),
            ("C", "rotation_x", -40.),
            ("E", "global_x", 1600.),
        ],
    );
    second_arm(&mut doc, "B", [10., 0., -0.05], THICK, &[]);
    let m = &mut doc["model"];
    for span in &mut m["pipe_segments"].as_array_mut().unwrap()[..3] {
        span["y_reference"] = json!({"x":0.,"y":1.,"z":0.});
    }
    m["pipe_segments"][3]["y_reference"] = json!({"x":1.,"y":0.,"z":0.});
    m["supports"][1]["nonlinear"] = json!({"behavior":"lift_off","dof":"UX","initial_state":"inactive",
        "contact_when":"negative_reaction"});
    sensitive_solve(
        &doc,
        "pure couple on BC",
        "scaled condition estimate at working-precision boundary",
        |out, at| {
            check_seat(out, true, -1600.3, 0., at);
            for end in ["end_i", "end_j"] {
                check_force(out, "BC", end, "Fz", 0., at);
            }
            check_force(out, "BE", "end_j", "Fx", 1600., at);
        },
    );
}

#[test]
fn a_fork_releases_an_initially_closed_clearance() {
    let mut doc = feed(
        2,
        &[(2., PIPE), (10., PIPE)],
        [0.005, 0., 10.],
        PIPE,
        &[("C", "global_x", 300.)],
    );
    second_arm(&mut doc, "B", [0.3, -0.3, 10.], PIPE, &["UX"]);
    let m = &mut doc["model"];
    m["pipe_segments"][2]["y_reference"] = json!({"x":0.,"y":1.,"z":0.});
    m["pipe_segments"][3]["y_reference"] = json!({"x":0.,"y":0.,"z":1.});
    m["supports"][1]["nonlinear"] = json!({"behavior":"gap","dof":"UZ","initial_state":"active",
        "closes_when":"positive_displacement","gap":{"value":10.,"unit":"m"}});
    m["supports"].as_array_mut().unwrap().swap(1, 2);
    // Why: Compatibility at E shares the transverse load between the guide and the anchor.
    solve(&doc, "initially held gap", |out, at| {
        let state = result(
            out,
            "rest",
            "nonlinear_support_active_set_state_code",
            None,
            "state_code",
            at,
        );
        assert_eq!(state, 0., "{at}");
        let guide = result(
            out,
            "guide",
            "support_reaction_component_v2",
            Some("Fx"),
            "N",
            at,
        );
        let target = -298.97923875529017_f64;
        assert!(
            (guide - target).abs() <= 1e-4 + 1e-6 * target.abs(),
            "{at} guide {guide}"
        );
        check_force(out, "BC", "end_j", "Fx", 300., at);
    });
}
