//! Compare moved weights with statics that never read the current project up.
#[path = "../../model-records/tests/support/cantilever.rs"]
mod beam;
#[path = "support/requests.rs"]
mod requests;
#[path = "support/weights.rs"]
mod weights;

use beam::{get, q, set, text};
use open_pipe_stress_canonical_json::model::{Author, Datum, Draft, Model};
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

/// Exercise each client directly and as the last step of a batch.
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
    let mut apart = pair(
        [[0., 9., 0.], [2., 9., 0.], [5., 9., 0.]],
        [None, None],
        vec![],
    )
    .records;
    for (r, id) in apart
        .iter_mut()
        .filter(|r| r.id.len() < 3)
        .zip(["D", "E", "F", "DE"])
    {
        r.id = id.into();
    }
    apart.retain(|r| ["D", "E", "DE"].contains(&r.id.as_str()));
    text(&mut apart[2], "from_node", "D");
    text(&mut apart[2], "to_node", "E");
    frameless.records.extend(apart);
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

#[test]
fn coordinate_rounding_cannot_tilt_a_neighbour_that_only_moved_sideways() {
    let mut data = pair(
        [[0.1, 0.2, 0.3], [0.4, 0.5, 0.7], [5., 0., 0.]],
        [Y, Y],
        vec![
            station("both", "BC", [3., 0., -20.], [0., 12., 0.]),
            line("line", "BC", [7., 0.1, -23.]),
        ],
    );
    text(get(&mut data, "BC"), "to_node", "A");
    q(get(&mut data, "both"), "distance", 0.1, "m");
    let before = model(data);
    everywhere(&before, &shift([1000.7, -333.3, 0.123]), false, |after| {
        for id in ["both", "line"] {
            assert_eq!(after.get(id), before.get(id));
        }
    });
}
