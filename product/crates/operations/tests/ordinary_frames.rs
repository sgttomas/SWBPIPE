//! Project ordinary actions through the kernel frame made from the stored ends.
#[path = "../../model-records/tests/support/cantilever.rs"]
mod beam;
#[path = "support/requests.rs"]
mod requests;
#[path = "support/weights.rs"]
mod weights;

use beam::{get, q, text};
use open_pipe_stress_canonical_json::model::{Draft, Model, Record};
use open_pipe_stress_frame_kernel::{FrameElement, FrameNode, FrameSection};
use open_pipe_stress_operation_applier::editor::Editor;
use requests::*;
use serde_json::{json, Value};
use weights::*;

const X: Point = [1., 0., 0.];
const Y: Point = [0., 1., 0.];
const Z: Point = [0., 0., 1.];

fn pipe(a: Point, b: Point, y: Option<Point>, loads: Vec<Record>) -> Draft {
    let mut d = pair([a, b, [4., 0., 0.]], [y, None], loads);
    d.records.retain(|r| r.id != "BC");
    d
}

fn distant(y: Point, loads: Vec<Record>) -> Draft {
    let mut d = pipe([0., 1e7, 0.], [2., 1e7, 0.], Some(y), loads);
    q(get(&mut d, "B"), "x", 2000., "mm");
    d
}

fn moves() -> [Value; 2] {
    let mut turn = rotate([0.; 3], Z, 90.);
    turn["angle"] = json!({"value":std::f64::consts::FRAC_PI_2-2e-10,"unit":"rad"});
    [turn, mirror([0.; 3], [1., -1. + 2e-10, 0.])]
}

fn action(force: Point, couple: Point) -> Record {
    let mut r = station("P", "AB", force, couple);
    r.fields.remove("is_weight");
    r
}

fn metres(n: &Record) -> Point {
    KEYS.map(|key| {
        let q = n.quantity(key).unwrap();
        q.value
            * match q.unit.as_str() {
                "m" => 1.,
                "mm" => 0.001,
                _ => unreachable!(),
            }
    })
}

fn axes(m: &Model, id: &str) -> [Point; 3] {
    let member = m.get(id).unwrap();
    let pipe = m.get(member.text("replaces_span").unwrap_or(id)).unwrap();
    let node = |index, key| FrameNode {
        index,
        coordinates: metres(m.get(pipe.text(key).unwrap()).unwrap()),
    };
    FrameElement {
        node_i: node(0, "from_node"),
        node_j: node(1, "to_node"),
        section: FrameSection::new(1., 1., 1., 1., 1., 1.).unwrap(),
        y_reference: read(member, "local_y_"),
    }
    .orientation()
    .unwrap()
    .local_axes
}

fn world(m: &Model, member: &str, id: &str, group: &str) -> Point {
    let frame = axes(m, member);
    let v = read(m.get(id).unwrap(), group);
    std::array::from_fn(|i| (0..3).map(|j| v[j] * frame[j][i]).sum())
}

fn refused(d: Draft, motion: Value, copy: bool, words: &[&str]) {
    let list = catalogue();
    let before = Model::from_records(d).unwrap();
    for actor in AUTHORS {
        let mut editor = Editor::new(&list, before.clone(), ()).unwrap();
        let why = reject(&mut editor, actor, &step(motion.clone(), copy));
        for word in words {
            assert!(why.contains(word), "missing {word} in {why}");
        }
    }
}

#[test]
fn a_rounded_turn_cannot_reverse_either_transverse_axis_or_swivel_it_sideways() {
    let none = [0.; 3];
    let mut offset = action(X, none);
    q(&mut offset, "eccentricity_z", 250., "mm");
    let mut couple = action(X, Z);
    couple.kind = "occasional_load".into();
    let mut distributed = line("P", "AB", [0., 0., -23.]);
    distributed.fields.remove("is_weight");
    // Why: Both ends round to the same model x, reversing the requested local y and z.
    for load in [
        action([0., 100., 0.], none),
        action([0., f64::from_bits(1), 0.], none),
        action(none, Y),
        couple,
        offset,
        distributed,
    ] {
        for motion in moves() {
            for copy in [false, true] {
                let d = distant([1., 1e-10, 0.], vec![load.clone()]);
                refused(d, motion.clone(), copy, &["P on AB", "local y"]);
            }
        }
    }
    // Why: First a right angle, then a near reversal whose sine is less than 1e-6.
    for z in [1e-10, 1e-18] {
        let skew = distant([1., 1e-10, z], vec![action(Y, none)]);
        refused(skew, moves()[0].clone(), false, &["P on AB", "local y"]);
    }
}

#[test]
fn a_shift_can_also_reverse_a_load_when_the_stored_rise_disappears() {
    // Why: A dyadic rise gives exactly -Y before the shift, with no rounding in normalisation.
    let d = pipe(
        [0.; 3],
        [2., 2_f64.powi(-41), 0.],
        Some([4096., 2_f64.powi(-31), 0.]),
        vec![action(Y, [0.; 3])],
    );
    let m = Model::from_records(d.clone()).unwrap();
    assert_eq!(world(&m, "AB", "P", "force_")[1], -1.);
    let decimal = pipe(
        [0.; 3],
        [2., 4e-13, 0.],
        Some([1e4, 1e-9, 0.]),
        vec![action(Y, [0.; 3])],
    );
    for draft in [d, decimal] {
        refused(draft, shift([0., 1e7, 0.]), false, &["P on AB", "local y"]);
    }
}

#[test]
fn a_zero_move_still_uses_the_existing_nodes_frame_at_a_converted_join() {
    let list = catalogue();
    // Why: This rise fits the position tolerance at 1e7 m, but reverses the transverse axes.
    let rise = 2_f64.powi(-23);
    let joined = |load| {
        let mut d = pipe(
            [0., 1e7, 0.],
            [2., 1e7, 0.],
            Some([1., 0., rise / 4.]),
            vec![load],
        );
        let target = get(&mut d, "C");
        q(target, "x", 2., "m");
        q(target, "y", 1e7, "m");
        q(target, "z", rise * 1000., "mm");
        Model::from_records(d).unwrap()
    };
    let weight = joined(line("W", "AB", [0., -8., 0.]));
    let load = joined(action(Y, [0.; 3]));
    for motion in [shift([0.; 3]), rotate([0.; 3], Z, 0.)] {
        let mut call = step(motion, true);
        let run = &mut call["arguments"]["run"];
        run["identities"]["B"] = json!("C");
        run["join"] = json!({"source":"B","target":"C"});
        for actor in AUTHORS {
            let mut editor = Editor::new(&list, weight.clone(), ()).unwrap();
            apply(&mut editor, actor, &call);
            let after = editor.model();
            assert_eq!(after.get("C"), weight.get("C"));
            assert_eq!(after.get("AB2").unwrap().text("to_node"), Some("C"));
            let fixed = world(after, "AB2", "AB2:W", "");
            for (actual, expected) in fixed.into_iter().zip([0., 0., -8.]) {
                assert!((actual - expected).abs() < 1e-12, "{fixed:?}");
            }
            let mut editor = Editor::new(&list, load.clone(), ()).unwrap();
            let why = reject(&mut editor, actor, &call);
            assert!(why.contains("P on AB") && why.contains("local y"), "{why}");
        }
    }
}

fn joint(a: Point, b: Point, y: Point) -> Draft {
    let mut d = pipe(a, b, Some(Y), vec![line("W", "joint", [0., -8., 0.])]);
    let mut joint = beam::row("expansion_joint", "joint");
    text(&mut joint, "replaces_span", "AB");
    for (axis, value) in KEYS.into_iter().zip(y) {
        q(&mut joint, &format!("local_y_{axis}"), value, "1");
    }
    d.records.push(joint);
    d
}

fn fixed(found: Point, expected: Point) {
    // Why: The kernel accepts up to 1e-12 overlap between axes.
    let tolerance = 1e-12 * expected.into_iter().fold(0_f64, f64::hypot);
    for (a, b) in found.into_iter().zip(expected) {
        assert!((a - b).abs() <= tolerance, "{found:?} versus {expected:?}");
    }
}

#[test]
fn a_joint_weight_uses_the_replaced_spans_joined_end_even_for_zero_travel() {
    let list = catalogue();
    let rise = 2_f64.powi(-23);
    let mut d = joint([0., 1e7, 0.], [2., 1e7, 0.], [1., 0., rise / 4.]);
    let target = get(&mut d, "C");
    q(target, "x", 2., "m");
    q(target, "y", 1e7, "m");
    q(target, "z", rise * 1000., "mm");
    let before = Model::from_records(d).unwrap();
    fixed(world(&before, "joint", "W", ""), [0., 0., -8.]);
    for motion in [shift([0.; 3]), rotate([0.; 3], Z, 0.)] {
        for (selected, copy) in [("AB", "copy:joint"), ("joint", "copy")] {
            let mut call = step(motion.clone(), true);
            call["arguments"]["target"] = json!(selected);
            let run = &mut call["arguments"]["run"];
            run["pipes"] = json!([selected]);
            run["identities"] = json!({(selected):"copy","A":"A2","B":"C"});
            run["join"] = json!({"source":"B","target":"C"});
            for actor in AUTHORS {
                let mut editor = Editor::new(&list, before.clone(), ()).unwrap();
                apply(&mut editor, actor, &call);
                let after = editor.model();
                let span = after.get(copy).unwrap().text("replaces_span").unwrap();
                assert_eq!(after.get(span).unwrap().text("to_node"), Some("C"));
                assert_eq!(after.get("copy:W").unwrap().text("element"), Some(copy));
                assert_eq!(after.get("W"), before.get("W"));
                fixed(world(after, copy, "copy:W", ""), [0., 0., -8.]);
            }
        }
    }
}

#[test]
fn a_joint_weight_stays_fixed_when_the_replaced_spans_rise_rounds_away() {
    let list = catalogue();
    let d = joint(
        [0.; 3],
        [2., 2_f64.powi(-41), 0.],
        [4096., 2_f64.powi(-31), 0.],
    );
    let before = Model::from_records(d).unwrap();
    fixed(world(&before, "joint", "W", ""), [0., 8., 0.]);
    for actor in AUTHORS {
        let mut editor = Editor::new(&list, before.clone(), ()).unwrap();
        apply(&mut editor, actor, &step(shift([0., 1e7, 0.]), false));
        assert_eq!(metres(editor.model().get("B").unwrap()), [2., 1e7, 0.]);
        fixed(world(editor.model(), "joint", "W", ""), [0., 8., 0.]);
    }
}

#[test]
fn a_joint_weight_turn_uses_the_joints_own_reference_and_its_pipes_chord() {
    let list = catalogue();
    let mut d = joint([0.; 3], [2., 0., 0.], Z);
    d.records.retain(|r| r.id != "W");
    beam::list(get(&mut d, "case"), "loads", &[]);
    let before = Model::from_records(d).unwrap();
    let mut load = create(
        "create_primitive_load",
        "W",
        0,
        json!({"element":"joint","is_weight":true,"axes":"local","y":{"value":-8,"unit":"N/m"}}),
    );
    load["arguments"]["case"] = json!("case");
    load["arguments"]["record"] = json!("distributed_load");
    for actor in AUTHORS {
        let mut editor = Editor::new(&list, Model::open(before.stored()).unwrap(), ()).unwrap();
        apply(&mut editor, actor, &load);
        fixed(world(editor.model(), "joint", "W", ""), [0., 0., -8.]);
        apply(&mut editor, actor, &step(rotate([0.; 3], X, 90.), false));
        fixed(
            read(editor.model().get("joint").unwrap(), "local_y_"),
            [0., -1., 0.],
        );
        fixed(world(editor.model(), "joint", "W", ""), [0., 0., -8.]);
    }
}

#[test]
fn a_shift_leaves_a_local_weight_without_a_second_end_as_entered() {
    let list = catalogue();
    let mut d = joint([0.; 3], [2., 0., 0.], Z);
    let part = get(&mut d, "joint");
    part.fields.remove("replaces_span");
    text(part, "from_node", "A");
    let before = Model::from_records(d).unwrap();
    let mut call = step(shift(Z), false);
    call["arguments"]["target"] = json!("joint");
    call["arguments"]["run"]["pipes"] = json!(["joint"]);
    for actor in AUTHORS {
        let mut editor = Editor::new(&list, before.clone(), ()).unwrap();
        apply(&mut editor, actor, &call);
        assert_eq!(metres(editor.model().get("A").unwrap()), Z);
        assert_eq!(editor.model().get("W"), before.get("W"));
    }
}

#[test]
fn a_joint_weight_supplies_the_gravity_axis_for_a_sibling_couple() {
    let list = catalogue();
    let mut d = joint([0.; 3], [2., 0., 0.], Z);
    d.records.extend(apart([2., 0., 0.], Some(Y)));
    let mut couple = station("MC", "DE", [0.; 3], [12., 0., 0.]);
    text(&mut couple, "axes", "model");
    d.records.push(couple);
    beam::list(get(&mut d, "case"), "loads", &["W", "MC"]);
    let before = Model::from_records(d).unwrap();
    for actor in AUTHORS {
        let mut editor = Editor::new(&list, before.clone(), ()).unwrap();
        let mut call = step(rotate([0.; 3], Z, 90.), true);
        call["arguments"]["target"] = json!("DE");
        let run = &mut call["arguments"]["run"];
        run["pipes"] = json!(["DE"]);
        run["identities"] = json!({"DE":"DE2","D":"D2","E":"E2"});
        apply(&mut editor, actor, &call);
        let after = editor.model();
        assert_eq!(after.get("W"), before.get("W"));
        assert_eq!(after.get("MC"), before.get("MC"));
        fixed(read(after.get("DE2:MC").unwrap(), "moment_"), [0., 12., 0.]);
        let mut editor = Editor::new(&list, before.clone(), ()).unwrap();
        call["arguments"]["run"]["transform"] = rotate([0.; 3], X, 90.);
        let why = reject(&mut editor, actor, &call);
        assert!(why.contains("MC") && why.contains("tilts"), "{why}");
    }
}

#[test]
fn one_millionth_radian_applies_to_the_actual_vector_not_the_frame() {
    let list = catalogue();
    for angle in [0.999e-6_f64, 1.001e-6] {
        let b = [2., 2. * angle.tan(), 0.];
        // Why: The rise rounds to zero. Local y stays along model Z, local z turns by angle.
        for dir in [Y, Z] {
            let mut p = action(dir, [0.; 3]);
            q(&mut p, "force_x", 0., "kN");
            let before = Model::from_records(pipe([0.; 3], b, Some(Z), vec![p])).unwrap();
            for actor in AUTHORS {
                let mut editor = Editor::new(&list, before.clone(), ()).unwrap();
                let call = step(shift([0., 1e12, 0.]), false);
                if dir == Z && angle > 1e-6 {
                    assert!(reject(&mut editor, actor, &call).contains("P on AB"));
                } else {
                    apply(&mut editor, actor, &call);
                    assert_eq!(editor.model().get("P"), before.get("P"));
                    let expected = if dir == Y { Z } else { [0., -1., 0.] };
                    assert_eq!(world(editor.model(), "AB", "P", "force_"), expected);
                }
            }
        }
    }
}

#[test]
fn an_unaffected_action_survives_and_an_explicit_weight_still_stays_fixed() {
    let list = catalogue();
    for ref_y in [[1., 1e-10, 0.], [1., 1e-4, 0.]] {
        let safe = ref_y[1] == 1e-4;
        let p = action(if safe { Y } else { X }, [0.; 3]);
        let mut model = action(Y, Z);
        model.id = "external".into();
        text(&mut model, "axes", "model");
        let w = line("W", "AB", [0., -13., 0.]);
        let before = Model::from_records(distant(ref_y, vec![p, model, w])).unwrap();
        for actor in AUTHORS {
            for (i, motion) in moves().into_iter().enumerate() {
                let mut editor = Editor::new(&list, before.clone(), ()).unwrap();
                apply(&mut editor, actor, &step(motion, false));
                let after = editor.model();
                assert_eq!(after.get("P"), before.get("P"));
                let sign = if i == 0 { -1. } else { 1. };
                let expected = if safe { [sign, 0., 0.] } else { Y };
                assert_eq!(world(after, "AB", "P", "force_"), expected);
                assert_eq!(world(after, "AB", "W", ""), [0., -13., 0.]);
                assert!((read(after.get("external").unwrap(), "force_")[0] - sign).abs() < 1e-14);
            }
        }
    }
}

#[test]
fn invalid_geometry_speaks_before_a_weight_even_on_a_copy() {
    for weights in [vec![], vec![line("W1", "AB", Y)]] {
        let d = distant([1., 2e-10, 0.], weights);
        for copy in [false, true] {
            for motion in moves() {
                refused(
                    d.clone(),
                    motion,
                    copy,
                    &["Invalid local y reference on AB"],
                );
            }
            refused(
                d.clone(),
                shift([1e18, 0., 0.]),
                copy,
                &["Cannot connect AB", "chord"],
            );
        }
    }
}

#[test]
fn an_unloaded_bend_keeps_its_bow_and_both_end_tangents_or_refuses() {
    let list = catalogue();
    let tangents = |model: &Model| {
        let [a, b] = ["A", "B"].map(|id| metres(model.get(id).unwrap()));
        let chord = std::array::from_fn(|i| b[i] - a[i]);
        let arc = open_pipe_stress_product_physics::arc_geometry(
            chord,
            2.,
            read(model.get("AB").unwrap(), "local_y_"),
        )
        .unwrap();
        [arc.tangent_i, arc.tangent_j]
    };
    for rise in [1e-10, 1e-4] {
        let mut d = distant([1., rise, 0.], vec![]);
        let bend = get(&mut d, "AB");
        bend.kind = "bend".into();
        text(bend, "geometry_source", "Invented arc");
        text(bend, "modifier_source", "Invented factors");
        q(bend, "radius", 2., "m");
        q(bend, "angle", std::f64::consts::FRAC_PI_3, "rad");
        q(bend, "flexibility_in_plane", 1.2, "1");
        q(bend, "flexibility_out_of_plane", 1.1, "1");
        for (i, motion) in moves().into_iter().enumerate() {
            if rise == 1e-10 {
                refused(d.clone(), motion, false, &["bow", "AB", "local y"]);
                continue;
            }
            let before = Model::from_records(d.clone()).unwrap();
            for actor in AUTHORS {
                let mut editor = Editor::new(&list, before.clone(), ()).unwrap();
                apply(&mut editor, actor, &step(motion.clone(), false));
                // Why: The chord is now +Y. Each tangent makes 30 degrees with it.
                let dx = if i == 0 { -0.5 } else { 0.5 };
                for (t, x) in tangents(editor.model()).into_iter().zip([dx, -dx]) {
                    assert!((t[0] - x).abs() < 1e-14);
                    assert!((t[1] - 3_f64.sqrt() / 2.).abs() < 1e-14);
                    assert_eq!(t[2], 0.);
                }
            }
        }
    }
}

#[test]
fn eccentric_force_and_couple_give_the_requested_root_moment_on_the_copy() {
    let list = catalogue();
    let mut load = action([0., 100., 0.], [0., 7., 11.]);
    q(&mut load, "eccentricity_z", 250., "mm");
    let before = Model::from_records(distant([1., 1e-4, 0.], vec![load])).unwrap();
    for actor in AUTHORS {
        for (i, motion) in moves().into_iter().enumerate() {
            let mut editor = Editor::new(&list, before.clone(), ()).unwrap();
            apply(&mut editor, actor, &step(motion, true));
            let after = editor.model();
            assert_eq!(after.get("P"), before.get("P"));
            let id = "AB2:P";
            let [fx, fy, fz] = world(after, "AB2", id, "force_");
            let [mx, my, mz] = world(after, "AB2", id, "moment_");
            let [dx, dy, dz] = world(after, "AB2", id, "eccentricity_").map(|x| x * 0.001);
            // Why: 0.5 m along +Y and 0.25 m along +Z. The free couple is axial.
            let distance = after.get(id).unwrap().quantity("distance").unwrap().value;
            assert_eq!([dx, dy, dz], [0., 0., 0.25]);
            assert_eq!([fy, fz], [0., 0.]);
            let about_a = [mx, my + dz * fx, mz - distance * fx];
            if i == 0 {
                assert_eq!(fx, -100.);
                assert_eq!(about_a, [-7., -25., 61.]);
            } else {
                assert_eq!(fx, 100.);
                assert_eq!(about_a, [-7., 25., -61.]);
            }
        }
    }
}

#[test]
fn a_missing_reference_stays_missing_and_only_the_axial_direction_is_known() {
    let list = catalogue();
    let draft = |load| pipe([0.; 3], [2., 4e-6, 0.], None, vec![load]);
    let motion = shift([0., 1e12, 0.]);
    refused(
        draft(action(X, [0.; 3])),
        motion.clone(),
        false,
        &["P on AB"],
    );
    for dir in [Y, [0.; 3]] {
        let mut p = action(dir, [0.; 3]);
        q(&mut p, "force_x", 0., "N");
        let before = Model::from_records(draft(p)).unwrap();
        for actor in AUTHORS {
            let mut editor = Editor::new(&list, before.clone(), ()).unwrap();
            apply(&mut editor, actor, &step(motion.clone(), false));
            for id in ["AB", "P"] {
                assert_eq!(editor.model().get(id), before.get(id));
            }
        }
    }
}
