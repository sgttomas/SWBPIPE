//! Explicit gravity actions through the public editor, including connected runs.
#[path = "../../model-records/tests/support/cantilever.rs"]
mod beam;
#[path = "support/requests.rs"]
mod requests;

use beam::{get, list, q, row, set, text};
use open_pipe_stress_canonical_json::model::{Datum, Draft, Model, Record};
use open_pipe_stress_operation_applier::editor::Editor;
use requests::*;
use serde_json::{json, Value};

fn up(project: &str, axis: &str) -> Value {
    json!({"id":"up","operation":"set_model_setting","arguments":{"target":project,"values":{"up":axis}}})
}

fn loaded() -> Draft {
    let mut d = beam::loaded(0.);
    set(get(&mut d, "tip-action"), "is_weight", Datum::Flag(true));
    let mut point = row("point_load", "point");
    text(&mut point, "element", "pipe");
    text(&mut point, "axes", "model");
    q(&mut point, "distance", 1.5, "m");
    q(&mut point, "force_z", -2., "kN");
    q(&mut point, "moment_x", 0., "N*m");
    q(&mut point, "eccentricity_x", 0., "mm");
    q(&mut point, "eccentricity_y", 250., "mm");
    q(&mut point, "eccentricity_z", 0., "mm");
    let mut line = row("distributed_load", "line");
    text(&mut line, "element", "pipe");
    text(&mut line, "axes", "model");
    q(&mut line, "start", 200., "mm");
    q(&mut line, "end", 1.8, "m");
    q(&mut line, "z", -23., "N/m");
    for action in [point, line] {
        for (suffix, flag) in [("", Some(true)), ("-false", Some(false)), ("-plain", None)] {
            let mut r = action.clone();
            r.id.push_str(suffix);
            if let Some(value) = flag {
                set(&mut r, "is_weight", Datum::Flag(value));
            }
            d.records.push(r);
        }
    }
    list(
        get(&mut d, "case"),
        "loads",
        &[
            "tip-action",
            "point",
            "point-false",
            "point-plain",
            "line",
            "line-false",
            "line-plain",
        ],
    );
    d
}

#[test]
fn signed_up_marks_only_entered_weights_once_without_rewriting_any_action() {
    let list = catalogue();
    let mut data = loaded();
    text(get(&mut data, "line"), "axes", "local");
    q(get(&mut data, "point"), "force_y", 9., "N");
    let original = Model::from_records(data).unwrap();
    for actor in AUTHORS {
        let mut editor = Editor::new(&list, original.clone(), ()).unwrap();
        for axis in ["-Z", "+Y", "-Y", "+X", "-X", "+Z"] {
            let change = apply(&mut editor, actor, &up("cantilever", axis));
            assert_eq!(change[0].affected_loads, ["tip-action", "point", "line"]);
            assert_eq!(editor.model().records().records, original.records().records);
        }
    }
}

fn rotate(axis: [i32; 3]) -> Value {
    json!({"kind":"rotate","origin":{"x":0,"y":0,"z":0,"unit":"m"},
        "axis":{"x":axis[0],"y":axis[1],"z":axis[2]},"angle":{"value":90,"unit":"deg"}})
}

fn run(motion: Value, copy: bool) -> Value {
    let mut input = json!({"id":"move","operation":"transform_pipe_run","arguments":{"target":"pipe",
        "run":{"mode":"in_place","pipes":["pipe"],"transform":motion}}});
    if copy {
        input["arguments"]["run"]["mode"] = json!("copy");
        input["arguments"]["run"]["identities"] =
            json!({"pipe":"second","root":"begin","tip":"end"});
    }
    input
}

fn component(row: &Record, key: &str) -> f64 {
    row.quantity(key).map_or(0., |q| q.value)
}

#[test]
fn rolling_a_run_moves_the_arm_but_only_ordinary_forces_turn_with_it() {
    let list = catalogue();
    let original = Model::from_records(loaded()).unwrap();
    for actor in AUTHORS {
        for copy in [false, true] {
            let mut editor = Editor::new(&list, original.clone(), ()).unwrap();
            apply(&mut editor, actor, &run(rotate([1, 0, 0]), copy));
            let after = editor.model();
            let loads = after.get("case").unwrap().list("loads").unwrap();
            assert_eq!(loads.len(), if copy { 14 } else { 7 });
            let action = |id: &str| {
                let name = if copy {
                    format!("second:{id}")
                } else {
                    id.into()
                };
                assert_eq!(loads.iter().filter(|s| **s == name).count(), 1);
                if copy {
                    assert_eq!(original.get(id), after.get(id));
                }
                after.get(&name).unwrap()
            };
            let tip = action("tip-action");
            assert_eq!(tip.text("node"), Some(if copy { "end" } else { "tip" }));
            assert_eq!(component(tip, "force_z"), -400.);
            assert_eq!(component(tip, "force_y"), 0.);
            for suffix in ["", "-false", "-plain"] {
                let point = action(&format!("point{suffix}"));
                let line = action(&format!("line{suffix}"));
                for r in [point, line] {
                    assert_eq!(
                        r.text("element"),
                        Some(if copy { "second" } else { "pipe" })
                    );
                }
                assert_eq!(component(point, "distance"), 1.5);
                assert_eq!(component(line, "start"), 200.);
                assert_eq!(component(line, "end"), 1.8);
                assert_eq!(component(point, "eccentricity_z"), 250.);
                if suffix.is_empty() {
                    assert_eq!(component(point, "force_z"), -2.);
                    assert_eq!(component(point, "force_y"), 0.);
                    assert_eq!(component(line, "z"), -23.);
                    assert_eq!(component(line, "y"), 0.);
                } else {
                    assert_eq!(component(point, "force_y"), 2.);
                    assert_eq!(component(line, "y"), 23.);
                }
            }
        }
    }
}

fn refused(original: &Model, motion: Value, detail: &str) {
    let list = catalogue();
    for actor in AUTHORS {
        for copy in [false, true] {
            let mut editor = Editor::new(&list, original.clone(), ()).unwrap();
            let step = run(motion.clone(), copy);
            let message = reject(&mut editor, actor, &step);
            assert!(message.contains(detail), "{message}");
            let batch = json!([up("cantilever", "-Z"), step]);
            let message = reject(&mut editor, actor, &batch);
            assert!(message.contains(detail), "{message}");
        }
    }
}

fn translate() -> Value {
    json!({"kind":"translate","translation":{"x":1,"y":2,"z":3,"unit":"m"}})
}

fn mirror(normal: [i32; 3]) -> Value {
    json!({"kind":"mirror","origin":{"x":0,"y":0,"z":0,"unit":"m"},
        "normal":{"x":normal[0],"y":normal[1],"z":normal[2]}})
}

#[test]
fn a_stored_weight_couple_requires_its_source_arm_for_a_tilt() {
    let mut data = loaded();
    let couple = get(&mut data, "tip-action");
    couple.fields.remove("force_z");
    couple.fields.remove("force_y");
    q(couple, "moment_x", 14., "N*m");
    let original = Model::from_records(data.clone()).unwrap();
    refused(&original, rotate([1, 0, 0]), "tip-action");
    refused(&original, mirror([0, 1, 1]), "moment arm");
    let list = catalogue();
    let mut half_turn = rotate([1, 0, 0]);
    half_turn["angle"]["value"] = json!(180);
    for actor in AUTHORS {
        for copy in [false, true] {
            // Why: Rebuild each moment from the moved arm of a seven newton weight instead of rotating the couple.
            for (axis, motion, arm, gravity) in [
                ("z", rotate([0, 0, 1]), [-2., 0., 5.], [0., 0., 7.]),
                ("z", mirror([0, 0, 1]), [0., 2., -5.], [0., 0., 7.]),
                ("z", half_turn.clone(), [0., -2., -5.], [0., 0., 7.]),
                ("y", mirror([0, 0, 1]), [0., 5., 2.], [0., 7., 0.]),
                ("y", translate(), [0., 5., 2.], [0., -7., 0.]),
            ] {
                // Why: The separate forces in the case record gravity. The later up points elsewhere.
                let mut entered = data.clone();
                for (id, prefix, unit) in [("point", "force_", "kN"), ("line", "", "N/m")] {
                    let force = get(&mut entered, id);
                    let value = component(force, &format!("{prefix}z"));
                    force.fields.remove(&format!("{prefix}z"));
                    q(force, &format!("{prefix}{axis}"), value, unit);
                }
                let entered = Model::from_records(entered).unwrap();
                let mut editor = Editor::new(&list, entered, ()).unwrap();
                apply(
                    &mut editor,
                    actor,
                    &json!([up("cantilever", "+X"), run(motion, copy)]),
                );
                let id = if copy {
                    "second:tip-action"
                } else {
                    "tip-action"
                };
                let action = editor.model().get(id).unwrap();
                let [x, y, z] = arm;
                let [fx, fy, fz] = gravity;
                for (key, expected) in [
                    ("moment_x", y * fz - z * fy),
                    ("moment_y", z * fx - x * fz),
                    ("moment_z", x * fy - y * fx),
                ] {
                    let actual = component(action, key);
                    if expected == 0. {
                        assert!(actual.abs() <= 64. * f64::EPSILON);
                    } else {
                        assert_eq!(actual, expected);
                    }
                }
            }
        }
    }
    data.project.fields.remove("up");
    let missing = Model::from_records(data).unwrap();
    let mut editor = Editor::new(&list, missing, ()).unwrap();
    apply(&mut editor, AUTHORS[0], &run(rotate([0, 0, 1]), false));
    let turned = editor.model().get("tip-action").unwrap();
    assert_eq!(component(turned, "moment_y"), 14.);
}

#[test]
fn transverse_weights_need_a_frame_even_when_a_turn_preserves_up() {
    let list = catalogue();
    for id in ["point", "line"] {
        let mut data = loaded();
        text(get(&mut data, id), "axes", "local");
        get(&mut data, "pipe")
            .fields
            .retain(|k, _| !k.starts_with("local_y_"));
        let original = Model::from_records(data).unwrap();
        refused(&original, mirror([0, 1, 1]), "local");
        // Why: On a pipe along X, local Z could point along model Y and turn with the pipe.
        refused(&original, rotate([0, 0, 1]), id);
        refused(&original, mirror([0, 1, 0]), id);
        for actor in AUTHORS {
            let mut editor = Editor::new(&list, original.clone(), ()).unwrap();
            apply(&mut editor, actor, &run(translate(), false));
            assert_eq!(editor.model().get(id), original.get(id));
            // Why: Every local Z turns by the same angle when the pipe rolls about its own line.
            apply(&mut editor, actor, &run(rotate([1, 0, 0]), false));
            let (y, z) = if id == "point" {
                ("force_y", "force_z")
            } else {
                ("y", "z")
            };
            let load = editor.model().get(id).unwrap();
            assert_eq!(component(load, y), component(original.get(id).unwrap(), z));
            assert!(component(load, z).abs() <= 64. * f64::EPSILON);
        }
    }
}

#[test]
fn changing_up_cannot_redirect_an_axial_weight_on_a_later_turn() {
    let list = catalogue();
    for (id, x, z, magnitude, unit) in [
        ("line", "x", "z", -23., "N/m"),
        ("point", "force_x", "force_z", -2., "kN"),
    ] {
        let mut data = loaded();
        text(&mut data.project, "up", "+X");
        get(&mut data, "pipe")
            .fields
            .retain(|k, _| !k.starts_with("local_y_"));
        let load = get(&mut data, id);
        text(load, "axes", "local");
        load.fields.remove(z);
        q(load, x, magnitude, unit);
        let original = Model::from_records(data).unwrap();
        for actor in AUTHORS {
            for copy in [false, true] {
                let mut editor = Editor::new(&list, original.clone(), ()).unwrap();
                let turn = run(rotate([0, 0, 1]), copy);
                // Why: Carrying local X around this corner would turn a -X force into -Y.
                let batch = json!([up("cantilever", "+Z"), turn]);
                let problem = reject(&mut editor, actor, &batch);
                assert!(
                    problem.contains(id) && problem.contains("pipe") && problem.contains("local y"),
                    "{problem}"
                );
                apply(&mut editor, actor, &up("cantilever", "+Z"));
                assert_eq!(editor.model().get(id), original.get(id));
                let reopened = Model::open(editor.model().stored()).unwrap();
                let mut editor = Editor::new(&list, reopened.clone(), ()).unwrap();
                reject(&mut editor, actor, &turn);
                reject(&mut editor, actor, &run(mirror([1, 1, 0]), copy));

                let mut half_turn = rotate([0, 0, 1]);
                half_turn["angle"]["value"] = json!(180);
                for (motion, sign) in [
                    (rotate([1, 0, 0]), 1.),
                    (mirror([0, 1, 0]), 1.),
                    (mirror([1, 0, 0]), -1.),
                    (half_turn, -1.),
                ] {
                    let mut editor = Editor::new(&list, reopened.clone(), ()).unwrap();
                    apply(&mut editor, actor, &run(motion, copy));
                    let target = if copy {
                        format!("second:{id}")
                    } else {
                        id.to_owned()
                    };
                    let action = editor.model().get(&target).unwrap();
                    let axial = action.quantity(x).unwrap();
                    assert_eq!(axial.unit, unit);
                    assert_eq!(axial.value * sign, magnitude);
                    assert!(action.entered(z).is_none());
                    assert_eq!(action.text("axes"), Some("local"));
                }
            }
        }
    }
}

#[test]
fn the_chord_alone_resolves_a_reversed_oblique_axial_weight_without_up() {
    let list = catalogue();
    let mut data = loaded();
    data.project.fields.remove("up");
    get(&mut data, "pipe")
        .fields
        .retain(|k, _| !k.starts_with("local_y_"));
    let tip = get(&mut data, "tip");
    q(tip, "x", 3000., "mm");
    q(tip, "y", 4., "m");
    let line = get(&mut data, "line");
    text(line, "axes", "local");
    line.fields.remove("z");
    q(line, "x", -25., "N/m");
    let original = Model::from_records(data).unwrap();
    for actor in AUTHORS {
        let mut editor = Editor::new(&list, original.clone(), ()).unwrap();
        reject(&mut editor, actor, &run(mirror([3, -4, 0]), false));
        apply(&mut editor, actor, &run(mirror([3, 4, 0]), false));
        let after = editor.model();
        let tip = after.get("tip").unwrap();
        let axial = component(after.get("line").unwrap(), "x");
        assert_eq!(axial, 25.);
        let x = component(tip, "x") / 1000.;
        let y = component(tip, "y");
        let length = x.hypot(y);
        // Why: The two model components are -15 and -20 N/m before and after reflection.
        for (distance, expected) in [(x, -15.), (y, -20.)] {
            let projected = axial * distance / length;
            assert!((projected - expected).abs() <= 64. * f64::EPSILON * axial);
        }
    }
}

#[test]
fn a_known_local_frame_resolves_the_same_weight_in_the_moved_axes() {
    let list = catalogue();
    let mut data = loaded();
    for id in ["point", "line"] {
        text(get(&mut data, id), "axes", "local");
    }
    q(get(&mut data, "point"), "force_x", 0., "kN");
    q(get(&mut data, "point"), "force_y", 0., "N");
    let original = Model::from_records(data).unwrap();
    for actor in AUTHORS {
        for copy in [false, true] {
            for (motion, point_key, line_key, sign) in [
                (rotate([1, 0, 0]), "force_y", "y", -1.),
                (rotate([0, 1, 0]), "force_x", "x", 1.),
                (rotate([0, 0, 1]), "force_z", "z", -1.),
                (mirror([1, 0, 0]), "force_z", "z", 1.),
                (mirror([0, 0, 1]), "force_z", "z", -1.),
            ] {
                let mut editor = Editor::new(&list, original.clone(), ()).unwrap();
                apply(&mut editor, actor, &run(motion, copy));
                let point = editor
                    .model()
                    .get(if copy { "second:point" } else { "point" })
                    .unwrap();
                let line = editor
                    .model()
                    .get(if copy { "second:line" } else { "line" })
                    .unwrap();
                assert_eq!(point.text("axes"), Some("local"));
                assert_eq!(line.text("axes"), Some("local"));
                let force = point.quantity(point_key).unwrap();
                if point_key == "force_y" {
                    assert_eq!(force.unit, "N");
                    assert_eq!(force.value, sign * 2000.);
                } else {
                    assert_eq!(force.unit, "kN");
                    assert_eq!(force.value, sign * 2.);
                }
                assert_eq!(component(line, line_key), sign * 23.);
                assert_eq!(component(point, "eccentricity_y"), 250.);
            }
        }
    }
}

#[test]
fn a_tilt_moves_the_node_and_stations_while_the_entered_model_components_stay_fixed() {
    let list = catalogue();
    let mut data = loaded();
    q(get(&mut data, "point"), "force_y", 9., "N");
    let pipe = get(&mut data, "pipe");
    q(pipe, "local_y_y", 0., "1");
    q(pipe, "local_y_z", 1., "1");
    let line = get(&mut data, "line");
    text(line, "axes", "local");
    line.fields.remove("z");
    q(line, "y", -23., "N/m");
    let original = Model::from_records(data).unwrap();
    for actor in AUTHORS {
        for copy in [false, true] {
            let mut editor = Editor::new(&list, original.clone(), ()).unwrap();
            apply(&mut editor, actor, &run(rotate([0, 1, 0]), copy));
            let after = editor.model();
            let tip = after.get(if copy { "end" } else { "tip" }).unwrap();
            assert_eq!(component(tip, "z"), -2.);
            let node_load = after
                .get(if copy {
                    "second:tip-action"
                } else {
                    "tip-action"
                })
                .unwrap();
            assert_eq!(node_load.text("node"), Some(tip.id.as_str()));
            assert_eq!(component(node_load, "force_z"), -400.);
            let point = after
                .get(if copy { "second:point" } else { "point" })
                .unwrap();
            for key in ["force_x", "force_y", "force_z", "distance", "is_weight"] {
                assert_eq!(
                    point.entered(key),
                    original.get("point").unwrap().entered(key)
                );
            }
            let line = after
                .get(if copy { "second:line" } else { "line" })
                .unwrap();
            assert_eq!(component(line, "x"), 23.);
            assert_eq!(component(line, "z"), 0.);
        }
    }
}
