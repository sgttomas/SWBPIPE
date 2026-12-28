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
