//! Compare moved weights with statics that never read the current project up.
#[path = "../../model-records/tests/support/cantilever.rs"]
mod beam;
#[path = "support/requests.rs"]
mod requests;
#[path = "support/weights.rs"]
mod weights;

use beam::{get, q, set, text};
use open_pipe_stress_canonical_json::model::{Author, Datum, Draft, Model};
use open_pipe_stress_frame_kernel::FrameOrientation;
use open_pipe_stress_operation_applier::editor::Editor;
use requests::*;
use serde_json::{json, Value};
use weights::*;

fn close(actual: Point, expected: Point) {
    let scale = expected.iter().fold(1_f64, |m, v| m.max(v.abs()));
    for (a, b) in actual.into_iter().zip(expected) {
        assert!((a - b).abs() <= 1e-12 * scale, "{actual:?} {expected:?}");
    }
}

const ALONG: [Point; 3] = [[0., 0., 0.], [2., 0., 0.], [5., 0., 0.]];
const Y: Option<Point> = Some([0., 1., 0.]);

fn model(data: Draft) -> Model {
    Model::from_records(data).unwrap()
}

fn up(axis: &str) -> Value {
    json!({"id":"up","operation":"set_model_setting","arguments":{"target":"cantilever","values":{"up":axis}}})
}

fn moved(before: &Model, actor: Author, steps: &Value) -> Model {
    let list = catalogue();
    let mut editor = Editor::new(&list, before.clone(), ()).unwrap();
    apply(&mut editor, actor, steps);
    editor.model().clone()
}

fn everywhere(before: &Model, motion: &Value, copy: bool, check: impl Fn(&Model)) {
    for actor in AUTHORS {
        for steps in [
            step(motion.clone(), copy),
            json!([up("-Z"), step(motion.clone(), copy)]),
        ] {
            check(&moved(before, actor, &steps));
        }
    }
}

fn refused(before: &Model, motion: &Value, copy: bool, words: &[&str]) {
    let list = catalogue();
    for actor in AUTHORS {
        for steps in [
            step(motion.clone(), copy),
            json!([up("-Z"), step(motion.clone(), copy)]),
        ] {
            let mut editor = Editor::new(&list, before.clone(), ()).unwrap();
            let reason = reject(&mut editor, actor, &steps);
            for word in words {
                assert!(reason.contains(word), "{reason} lacks {word}");
            }
        }
    }
}

fn frame(chord: Point, y: Point) -> [Point; 3] {
    FrameOrientation::from_x_axis_and_y_reference(chord, y)
        .unwrap()
        .local_axes
}

fn out(axes: [Point; 3], v: Point) -> Point {
    std::array::from_fn(|i| (0..3).map(|j| axes[j][i] * v[j]).sum())
}

fn target(id: &str, copy: bool) -> String {
    if copy {
        format!("AB2:{id}")
    } else {
        id.into()
    }
}

#[test]
fn a_couple_turns_about_the_gravity_recorded_with_it_after_up_changes() {
    // Why: A 220 N weight acts 0.075 m to the side of the node, along negative Y.
    let couple = [16.5, 0., 0.];
    let weight = [0., 0., -220.];
    for loads in [
        vec![
            point("couple", "B", [0.; 3], couple),
            point("weight", "B", weight, [0.; 3]),
        ],
        vec![
            point("couple", "B", weight, couple),
            // Why: Another load in the case cannot replace the force entered with the couple.
            point("other", "A", [0., -9., 0.], [0.; 3]),
        ],
    ] {
        let mut data = pair(ALONG, [Y, Y], loads);
        for axis in ["+Z", "+Y", "-X"] {
            text(&mut data.project, "up", axis);
            let before = model(data.clone());
            for copy in [false, true] {
                for (motion, expected) in [
                    (mirror([0., 0., 6.], [0., 0., 1.]), couple),
                    (mirror([0., 6., 0.], [0., 1., 0.]), [-16.5, 0., 0.]),
                    (rotate([0.; 3], [0., 1., 0.], 180.), couple),
                    (rotate([0.; 3], [0., 0., 1.], 90.), [0., 16.5, 0.]),
                    (shift([1., 2., 3.]), couple),
                ] {
                    everywhere(&before, &motion, copy, |after| {
                        let load = after.get(&target("couple", copy)).unwrap();
                        close(read(load, "moment_"), expected);
                    });
                }
                let tilt = rotate([0.; 3], [0., 1., 0.], 90.);
                refused(&before, &tilt, copy, &["couple", "moment arm", "offset"]);
            }
        }
    }
}

#[test]
fn a_couple_without_one_recorded_gravity_axis_moves_only_where_no_axis_matters() {
    let couple = [16.5, 0., 0.];
    let weight = |id: &str, force| point(id, "B", force, [0.; 3]);
    // Why: The only weight force in this case lies across a separate pipe whose local y nobody entered.
    let mut frameless = pair(
        ALONG,
        [Y, Y],
        vec![
            point("couple", "B", [0.; 3], couple),
            line("turned", "DE", [0., 0., -23.]),
        ],
    );
    frameless.records.extend(apart([2., 0., 0.], None));
    let mut ordinary = weight("weight", [0., 0., -220.]);
    set(&mut ordinary, "is_weight", Datum::Flag(false));
    let mut elsewhere = pair(
        ALONG,
        [Y, Y],
        vec![point("couple", "B", [0.; 3], couple), ordinary],
    );
    elsewhere.records.push(weight("unused", [0., 0., -220.]));
    for (data, reason) in [
        (elsewhere, "no weight force"),
        (
            pair(
                ALONG,
                [Y, Y],
                vec![
                    point("couple", "B", [0.; 3], couple),
                    weight("one", [0., 0., -220.]),
                    weight("two", [0., 5., 0.]),
                ],
            ),
            "different axes",
        ),
        (
            pair(
                ALONG,
                [Y, Y],
                vec![
                    point("couple", "B", [0.; 3], couple),
                    weight("one", [7., 0., -220.]),
                ],
            ),
            "perpendicular",
        ),
        (
            pair(
                ALONG,
                [Y, Y],
                vec![point("couple", "B", [7., 0., -220.], couple)],
            ),
            "perpendicular",
        ),
        (frameless, "turned"),
    ] {
        let before = model(data);
        for copy in [false, true] {
            for motion in [
                mirror([0., 0., 6.], [0., 0., 1.]),
                mirror([0., 6., 0.], [0., 1., 0.]),
                rotate([0.; 3], [0., 0., 1.], 90.),
                rotate([0.; 3], [0., 0., 1.], 180.),
                rotate([0.; 3], [1., 0., 0.], 90.),
            ] {
                refused(&before, &motion, copy, &["couple", reason, "offset"]);
            }
            for (motion, sign) in [
                (shift([1., 2., 3.]), 1.),
                (rotate([0.; 3], [1., 0., 0.], 180.), -1.),
                (mirror([6., 0., 0.], [1., 0., 0.]), 1.),
            ] {
                everywhere(&before, &motion, copy, |after| {
                    let load = after.get(&target("couple", copy)).unwrap();
                    close(read(load, "moment_"), [sign * 16.5, 0., 0.]);
                });
            }
        }
    }
}

#[test]
fn a_weight_on_an_unselected_neighbour_stays_fixed_when_the_shared_node_moves() {
    let loads = vec![
        line("weight", "BC", [0., 0., -23.]),
        station("valve", "BC", [0., 0., -2000.], [0.; 3]),
        {
            let mut r = line("thrust", "BC", [0., 0., -23.]);
            r.fields.remove("is_weight");
            r
        },
        line("selected", "AB", [0., 0., -23.]),
    ];
    let before = model(pair(ALONG, [Y, Y], loads));
    let motion = shift([0., 0., 4.]);
    everywhere(&before, &motion, false, |after| {
        close(read(after.get("weight").unwrap(), ""), [18.4, 0., -13.8]);
        close(
            read(after.get("valve").unwrap(), "force_"),
            [1600., 0., -1200.],
        );
        // Why: The new local axes of BC are (0.6, 0, -0.8), Y and (0.8, 0, 0.6).
        let [x, _, z] = read(after.get("weight").unwrap(), "");
        close([0.6 * x + 0.8 * z, 0., -0.8 * x + 0.6 * z], [0., 0., -23.]);
        for id in ["thrust", "selected", "BC", "A2"] {
            assert_eq!(after.get(id), before.get(id));
        }
    });
    everywhere(&before, &motion, true, |after| {
        for id in ["weight", "valve", "thrust", "selected"] {
            assert_eq!(after.get(id), before.get(id));
        }
    });
}

#[test]
fn an_unselected_neighbour_refuses_the_whole_edit_when_its_weight_cannot_be_placed() {
    let motion = shift([0., 0., 4.]);
    let force = |y| {
        pair(
            ALONG,
            [Y, y],
            vec![station("valve", "BC", [0., 0., -2000.], [0.; 3])],
        )
    };
    refused(
        &model(force(None)),
        &motion,
        false,
        &["valve", "BC", "local y"],
    );
    let couple = pair(
        ALONG,
        [Y, Y],
        vec![
            station("couple", "BC", [0.; 3], [0., 12., 0.]),
            point("weight", "A", [0., 0., -9.], [0.; 3]),
        ],
    );
    refused(
        &model(couple.clone()),
        &motion,
        false,
        &["couple", "BC", "moment arm"],
    );
    // Why: Turning BC about vertical keeps the couple perpendicular to gravity in its own frame.
    let level = shift([0., 4., 0.]);
    let mut vertical = couple;
    for (key, value) in [("local_y_y", 0.), ("local_y_z", 1.)] {
        q(get(&mut vertical, "BC"), key, value, "1");
    }
    let load = get(&mut vertical, "couple");
    load.fields.remove("moment_y");
    q(load, "moment_z", 12., "N*m");
    let before = model(vertical);
    everywhere(&before, &level, false, |after| {
        assert_eq!(after.get("couple"), before.get("couple"));
    });
    // Why: Moving B along the same line leaves the frame alone. Moving it past C reverses the chord.
    let before = model(force(None));
    everywhere(&before, &shift([1., 0., 0.]), false, |after| {
        assert_eq!(after.get("valve"), before.get("valve"));
    });
    everywhere(&before, &shift([6., 0., 0.]), false, |after| {
        close(read(after.get("valve").unwrap(), "force_"), [0., 0., 2000.]);
    });
}

#[test]
fn a_missing_reference_blocks_only_the_turns_that_depend_on_it() {
    for (id, load, group) in [
        ("line", line("line", "AB", [-5., 7., -23.]), ""),
        (
            "point",
            station("point", "AB", [-5., 7., -23.], [0.; 3]),
            "force_",
        ),
    ] {
        let before = model(pair(ALONG, [None, Y], vec![load]));
        for copy in [false, true] {
            for (motion, expected) in [
                (mirror([1., 0., 0.], [1., 0., 0.]), [5., 7., 23.]),
                (rotate([0.; 3], [1., 0., 0.], 90.), [-5., -23., -7.]),
                (rotate([0.; 3], [-2., 0., 0.], 90.), [-5., 23., 7.]),
                (rotate([0.; 3], [1., 0., 0.], 180.), [-5., -7., 23.]),
                (rotate([0.; 3], [0., 0., 1.], 360.), [-5., 7., -23.]),
            ] {
                everywhere(&before, &motion, copy, |after| {
                    close(read(after.get(&target(id, copy)).unwrap(), group), expected);
                });
            }
            for motion in [
                mirror([0.; 3], [0., 1., 0.]),
                rotate([0.; 3], [0., 0., 1.], 180.),
                rotate([0.; 3], [0., 0., 1.], 90.),
            ] {
                refused(&before, &motion, copy, &[id, "AB", "local y"]);
            }
        }
    }
}

const FAR: f64 = 4194304.;
const SMALL: f64 = 1. / 67108864.;

#[test]
fn a_small_turn_that_reverses_a_neighbour_is_corrected_anywhere() {
    for x in [0., FAR, -2. * FAR] {
        let points = [[x - 2., SMALL, 0.], [x, SMALL, 0.], [x + 0.5, 0., 0.]];
        let before = model(pair(
            points,
            [Y, Some([1., 0., 0.])],
            vec![
                line("line", "BC", [0., 0., -23.]),
                station("point", "BC", [0., 0., -2000.], [0.; 3]),
            ],
        ));
        // Why: Local y lies along X. The chord crosses it, so local Y and Z both reverse.
        everywhere(&before, &shift([0., -2. * SMALL, 0.]), false, |after| {
            close(read(after.get("line").unwrap(), ""), [0., 0., 23.]);
            close(read(after.get("point").unwrap(), "force_"), [0., 0., 2000.]);
        });
    }
}

#[test]
fn a_small_tilt_of_gravity_is_refused_anywhere() {
    for x in [0., FAR, -2. * FAR] {
        let points = [[x, 0., 0.], [x + 1., 0., 0.], [x + 5., 0., 0.]];
        let load = station("couple", "AB", [0., 0., -100.], [1., 0., 0.]);
        let before = model(pair(points, [Y, Y], vec![load]));
        for copy in [false, true] {
            let tilt = mirror([x, 0., 0.], [1., 0., 1e-8]);
            refused(&before, &tilt, copy, &["couple", "AB", "moment arm"]);
            everywhere(&before, &mirror([x, 0., 0.], [1., 0., 0.]), copy, |after| {
                let load = after.get(&target("couple", copy)).unwrap();
                close(read(load, "force_"), [0., 0., 100.]);
                close(read(load, "moment_"), [-1., 0., 0.]);
            });
        }
    }
}

#[test]
fn a_weight_on_the_same_pipe_gives_the_couple_its_gravity_without_local_y() {
    for weight in [
        line("weight", "AB", [0., -23., 0.]),
        station("weight", "AB", [0., -23., 0.], [0.; 3]),
    ] {
        let group = if weight.kind == "point_load" {
            "force_"
        } else {
            ""
        };
        let couple = station("couple", "AB", [0.; 3], [0., 0., 14.]);
        let before = model(pair(ALONG, [None, Y], vec![weight, couple]));
        for copy in [false, true] {
            for (motion, force, moment) in [
                (mirror([0.; 3], [1., 0., 0.]), [0., -23., 0.], [0., 0., 14.]),
                (
                    rotate([0.; 3], [1., 0., 0.], 180.),
                    [0., 23., 0.],
                    [0., 0., -14.],
                ),
            ] {
                everywhere(&before, &motion, copy, |after| {
                    let read = |id, group| read(after.get(&target(id, copy)).unwrap(), group);
                    close(read("weight", group), force);
                    close(read("couple", "moment_"), moment);
                });
            }
            let roll = rotate([0.; 3], [1., 0., 0.], 90.);
            refused(&before, &roll, copy, &["couple", "AB"]);
            let across = mirror([0.; 3], [0., 1., 0.]);
            refused(&before, &across, copy, &["AB", "local y"]);
        }
    }
}

#[test]
fn an_unaffected_weight_never_blocks_a_move_however_incomplete() {
    let mut loose = station("loose-point", "AB", [0., 0., -5.], [0., 7., 0.]);
    let mut unnamed = line("loose-line", "AB", [0., 0., -5.]);
    for r in [&mut loose, &mut unnamed] {
        r.fields.remove("element");
    }
    let mut axeless = point("axeless", "B", [0.; 3], [0.; 3]);
    axeless.fields.remove("axes");
    q(&mut axeless, "force_z", 0., "N");
    // Why: Nobody has said where this pipe ends, so its weight has no direction to keep.
    let mut unfinished = pair(ALONG, [Y, None], vec![]).records;
    unfinished.retain(|r| r.id == "BC");
    unfinished[0].id = "BD".into();
    unfinished[0].fields.remove("to_node");
    let waiting = line("waiting", "BD", [0., 0., -5.]);
    let mut data = pair(
        ALONG,
        [Y, Y],
        vec![
            point("couple", "B", [0.; 3], [16.5, 0., 0.]),
            point("weight", "B", [0., 0., -220.], [0.; 3]),
        ],
    );
    data.records.extend(unfinished);
    let extra = [loose, unnamed, axeless, waiting];
    let ids = extra.each_ref().map(|r| r.id.clone());
    data.records.extend(extra);
    for assigned in [false, true] {
        if assigned {
            let mut loads: Vec<_> = ["couple", "weight"].map(String::from).to_vec();
            loads.extend(ids.clone());
            set(get(&mut data, "case"), "loads", Datum::List(loads));
        }
        let before = model(data.clone());
        for copy in [false, true] {
            for (motion, expected) in [
                (shift([0., 0., 4.]), [16.5, 0., 0.]),
                (rotate([0.; 3], [0., 0., 1.], 90.), [0., 16.5, 0.]),
            ] {
                everywhere(&before, &motion, copy, |after| {
                    let load = after.get(&target("couple", copy)).unwrap();
                    close(read(load, "moment_"), expected);
                    for id in &ids {
                        assert_eq!(after.get(id), before.get(id));
                    }
                });
            }
        }
    }
}

#[test]
fn a_selected_weight_follows_the_frame_its_rounded_nodes_store() {
    // Why: Above 4194304 m the half step on B rounds away. Local y lies close enough for that to roll the frame.
    let step = 1. / 1073741824.;
    let lean = 1. / 4096.;
    let points = [
        [0., FAR / 2., 0.],
        [0.5, FAR / 2. + lean + step / 2., lean],
        [5., 0., 0.],
    ];
    let before = model(pair(
        points,
        [Some([1., 0., 0.]), Y],
        vec![line("line", "AB", [0., 0., -23.])],
    ));
    let model_force = |m: &Model, id: &str, copy: bool| {
        let names = if copy { ["A2", "B2"] } else { ["A", "B"] };
        let [a, b] = names.map(|n| read(m.get(n).unwrap(), ""));
        let chord = std::array::from_fn(|i| b[i] - a[i]);
        let pipe = m.get(if copy { "AB2" } else { "AB" }).unwrap();
        out(
            frame(chord, read(pipe, "local_y_")),
            read(m.get(id).unwrap(), ""),
        )
    };
    let entered = model_force(&before, "line", false);
    for copy in [false, true] {
        let motion = shift([0., FAR / 2., 0.]);
        everywhere(&before, &motion, copy, |after| {
            let kept = model_force(after, &target("line", copy), copy);
            for (a, b) in kept.into_iter().zip(entered) {
                assert!((a - b).abs() < 1e-9, "{kept:?} {entered:?}");
            }
        });
    }
}

#[test]
fn a_second_edit_still_finds_the_gravity_axis_after_coordinates_round() {
    let points = [[300.1, 200.7, 5.3], [300.4, 201.1, 5.3], [307., 0., 0.]];
    let mut data = pair(
        points,
        [Some([0., 0., 1.]), Y],
        vec![
            line("line", "AB", [0., -23., 0.]),
            station("couple", "AB", [0.; 3], [3., 0., 12.]),
            point("weight", "A", [0., 0., -220.], [0.; 3]),
        ],
    );
    q(get(&mut data, "couple"), "distance", 0.1, "m");
    let before = model(data);
    let list = catalogue();
    for actor in AUTHORS {
        let mut editor = Editor::new(&list, before.clone(), ()).unwrap();
        for angle in [37., 11., 171., -219.] {
            let turn = rotate([1., 2., 3.], [0., 0., 1.], angle);
            apply(&mut editor, actor, &step(turn, false));
        }
        let after = editor.model();
        let nodes = ["A", "B"].map(|n| read(after.get(n).unwrap(), ""));
        for i in 0..3 {
            assert!((nodes[0][i] - points[0][i]).abs() < 1e-9);
        }
        for (id, group, expected) in [
            ("line", "", [0., -23., 0.]),
            ("couple", "moment_", [3., 0., 12.]),
        ] {
            let found = read(after.get(id).unwrap(), group);
            for (a, b) in found.into_iter().zip(expected) {
                assert!((a - b).abs() < 1e-9, "{found:?}");
            }
        }
    }
}

#[test]
fn a_shift_of_a_neighbour_with_both_nodes_in_the_run_keeps_its_weights() {
    for exact in [true, false] {
        let mut data = pair(
            [[0.1, 0.2, 0.3], [0.4, 0.5, 0.7], [5., 0., 0.]],
            [Y, Y],
            vec![
                station("both", "BC", [3., 0., -20.], [0., 12., 0.]),
                line("line", "BC", [7., 0.1, -23.]),
            ],
        );
        if exact {
            for (id, x) in [("A", 0.25), ("B", 0.75)] {
                for key in KEYS {
                    q(get(&mut data, id), key, x, "m");
                }
            }
            q(get(&mut data, "B"), "z", 1.5, "m");
        }
        text(get(&mut data, "BC"), "to_node", "A");
        q(get(&mut data, "both"), "distance", 0.1, "m");
        let before = model(data);
        let by = if exact {
            [1024., -512., 0.125]
        } else {
            [1000.7, -333.3, 0.123]
        };
        everywhere(&before, &shift(by), false, |after| {
            for (id, group) in [("both", "force_"), ("both", "moment_"), ("line", "")] {
                let [old, new] = [&before, after].map(|m| read(m.get(id).unwrap(), group));
                close(new, old);
                assert!(!exact || after.get(id) == before.get(id));
            }
        });
    }
}

#[test]
fn an_attached_weight_without_a_known_direction_leaves_no_gravity_evidence() {
    let across = line("across", "AB", [0., -23., 0.]);
    let local = station("couple", "AB", [0.; 3], [0., 0., 14.]);
    let mut opposed = pair(
        ALONG,
        [None, Y],
        vec![across, local, line("open", "DE", [23., -1., 0.])],
    );
    opposed.records.extend(apart([2., 0., 0.], None));
    let opposed = model(opposed);
    for copy in [false, true] {
        for motion in [
            mirror([0.; 3], [1., 0., 0.]),
            rotate([0.; 3], [1., 0., 0.], 180.),
        ] {
            refused(
                &opposed,
                &motion,
                copy,
                &["couple", "across", "AB", "local y"],
            );
        }
    }
}

#[test]
fn an_invalid_reference_or_unit_leaves_a_weight_without_a_known_direction() {
    let known = || {
        vec![
            point("couple", "B", [0.; 3], [16.5, 0., 0.]),
            point("weight", "A", [0., 0., -220.], [0.; 3]),
        ]
    };
    let mut cases = Vec::new();
    for y in [Some([0., 0., 1.]), None] {
        for force in [[0., -220., 0.], [-220., 0., 0.]] {
            let mut loads = known();
            loads.push(line("open", "DE", force));
            let mut data = pair(ALONG, [Y, Y], loads);
            data.records.extend(apart([0., 0., 2.], y));
            // Why: Without local y the axis along the pipe is still known, and it agrees here.
            if y.is_some() || force[0] == 0. {
                cases.push((data, vec!["couple", "open", "DE", "local y"]));
            }
        }
    }
    let mut loads = known();
    loads.push(line("open", "DE", [0., -220., 0.]));
    let mut data = pair(ALONG, [Y, Y], loads);
    data.records.extend(apart([0., 0., 2.], Some([0., 1., 0.])));
    q(get(&mut data, "D"), "x", 5e-324, "mm");
    cases.push((data, vec!["couple", "open", "D.x"]));
    let mut lost = point("lost", "D", [0.; 3], [0.; 3]);
    q(&mut lost, "force_x", 0., "kN");
    q(&mut lost, "force_z", -5e-324, "N");
    let mut loads = known();
    loads.push(lost);
    let mut data = pair(ALONG, [Y, Y], loads);
    data.records.extend(apart([0., 0., 2.], None));
    cases.push((data, vec!["couple", "lost", "Conversion"]));
    let mut loads = known();
    loads.push(point("axeless", "D", [0., 0., -9.], [0.; 3]));
    let mut data = pair(ALONG, [Y, Y], loads);
    data.records.extend(apart([0., 0., 2.], None));
    get(&mut data, "axeless").fields.remove("axes");
    cases.push((data, vec!["couple", "axeless", "axes"]));
    for (data, words) in cases {
        let before = model(data);
        for copy in [false, true] {
            refused(&before, &rotate([0.; 3], [0., 0., 1.], 90.), copy, &words);
            everywhere(
                &before,
                &mirror([6., 0., 0.], [1., 0., 0.]),
                copy,
                |after| {
                    let load = after.get(&target("couple", copy)).unwrap();
                    close(read(load, "moment_"), [16.5, 0., 0.]);
                },
            );
        }
    }
}

fn unreferenced(points: [Point; 3], bridge: bool) -> Model {
    let pipe = if bridge { "BC" } else { "AB" };
    let mut data = pair(
        points,
        if bridge {
            [Some([0., 0., 1.]), None]
        } else {
            [None, Some([0., 0., 1.])]
        },
        vec![line("weight", pipe, [100., 0., -23.])],
    );
    if bridge {
        text(get(&mut data, "BC"), "to_node", "A");
    }
    model(data)
}

#[test]
fn coordinates_that_cannot_hold_a_move_refuse_a_weight_without_local_y() {
    let far = 34359738368.;
    for bridge in [false, true] {
        let pipe = if bridge { "BC" } else { "AB" };
        let words = ["weight", pipe, "local y", "origin"];
        let modes: &[bool] = if bridge { &[false] } else { &[false, true] };
        for &copy in modes {
            // Why: The stored pipe turns by 8.13 degrees because each coordinate rounds separately.
            let turned = unreferenced([[0.; 3], [0.2, 0.2, 0.], [5., 0., 0.]], bridge);
            refused(&turned, &shift([1e15, 5e14, 0.]), copy, &words);
            // Why: The small offset of B rounds away, so the stored turn equals that offset.
            let above = unreferenced([[0.; 3], [1., 1.01e-6, 0.], [5., 0., 0.]], bridge);
            refused(&above, &shift([0., far, 0.]), copy, &words);
            let below = unreferenced([[0.; 3], [1., 0.99e-6, 0.], [5., 0., 0.]], bridge);
            let site = [
                [1e7 + 0.1, 5e6, 30.],
                [1e7 + 0.3, 5e6 + 0.1, 30.],
                [1e7, 0., 0.],
            ];
            let site = unreferenced(site, bridge);
            for (before, by) in [(&below, [0., far, 0.]), (&site, [0.7, 4e6 + 0.3, 0.1])] {
                everywhere(before, &shift(by), copy, |after| {
                    let node = |m: &Model, id: &str| read(m.get(id).unwrap(), "");
                    let names = if copy { ["A2", "B2"] } else { ["A", "B"] };
                    let [a, b] = names.map(|id| node(after, id));
                    let [c, d] = ["A", "B"].map(|id| node(before, id));
                    assert!((0..3).any(|i| b[i] - a[i] != d[i] - c[i]));
                    let load = after.get(&target("weight", copy)).unwrap();
                    assert_eq!(read(load, ""), [100., 0., -23.]);
                });
            }
        }
    }
}

#[test]
fn a_neighbour_whose_stored_ends_do_not_change_keeps_its_weight() {
    for (z, held) in [(0., false), (FAR, true)] {
        let points = [[-2., 0., z], [0., 0., z], [1., 0., z]];
        let load = line("weight", "BC", [0., 0., -23.]);
        let before = model(pair(points, [Y, None], vec![load]));
        let motion = shift([0., 0., 1e-10]);
        if held {
            everywhere(&before, &motion, false, |after| {
                assert_eq!(after.get("weight"), before.get("weight"));
            });
        } else {
            refused(&before, &motion, false, &["weight", "BC", "local y"]);
        }
    }
}
