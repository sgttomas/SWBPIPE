//! Turn a pipe through each edit that is not a connected transform. Expected values come from statics by hand.
#[path = "../../model-records/tests/support/cantilever.rs"]
mod beam;
#[path = "support/requests.rs"]
mod requests;
#[path = "support/weights.rs"]
mod weights;

use beam::{get, q, row, text};
use open_pipe_stress_canonical_json::model::{Author, Draft, Model, Record};
use open_pipe_stress_operation_applier::editor::{Editor, History, Travel};
use requests::*;
use serde_json::{json, Value};
use weights::*;

const Y: Option<Point> = Some([0., 1., 0.]);
// Why: AB runs 3 m along X, so moving one end 4 m turns it by a 3-4-5 triangle.
const POINTS: [Point; 3] = [[0., 0., 0.], [3., 0., 0.], [9., 0., 0.]];

fn close(actual: Point, expected: Point) {
    for (a, b) in actual.into_iter().zip(expected) {
        assert!((a - b).abs() <= 1e-9, "{actual:?} {expected:?}");
    }
}

fn study(y: Option<Point>, loads: Vec<Record>) -> Draft {
    let mut data = pair(POINTS, [y, Y], loads);
    let mut node = row("node", "D");
    for (key, value) in KEYS.into_iter().zip([0., 0., 3.]) {
        q(&mut node, key, value, "m");
    }
    data.records.push(node);
    data
}

fn model(data: Draft) -> Model {
    Model::from_records(data).unwrap()
}

fn place(node: &str, at: Point) -> Value {
    let values: serde_json::Map<_, _> = KEYS
        .into_iter()
        .zip(at)
        .map(|(key, value)| (key.into(), json!({"value":value,"unit":"m"})))
        .collect();
    json!({"id":format!("place {node} {at:?}"),"operation":"set_field",
        "arguments":{"target":node,"record":"node","values":values}})
}

// Why: Only a component can lose its local y. This arc of 2 m radius spans the 3 m chord of AB.
fn arc(data: &mut Draft) {
    let bend = get(data, "AB");
    bend.kind = "bend".into();
    text(bend, "geometry_source", "Invented arc");
    text(bend, "modifier_source", "Invented factors");
    q(bend, "radius", 2., "m");
    q(bend, "angle", 2. * 0.75_f64.asin(), "rad");
    q(bend, "flexibility_in_plane", 1.2, "1");
    q(bend, "flexibility_out_of_plane", 1.1, "1");
}

fn aim(pipe: &str, y: Point) -> Value {
    let values: serde_json::Map<_, _> = KEYS
        .into_iter()
        .zip(y)
        .map(|(key, value)| (format!("local_y_{key}"), json!({"value":value,"unit":"1"})))
        .collect();
    json!({"id":format!("aim {pipe} {y:?}"),"operation":"set_field",
        "arguments":{"target":pipe,"record":"pipe","values":values}})
}

fn unaimed() -> Value {
    json!({"id":"unaim","operation":"set_field","arguments":{"target":"AB","record":"bend","values":{},
        "remove":["local_y_x","local_y_y","local_y_z"]}})
}

fn join(end: &str, previous: &str, node: &str, y: Option<Point>) -> Value {
    let mut step = json!({"id":format!("{end} {previous} {node}"),"operation":"reconnect_pipe_run",
        "arguments":{"target":"AB","connection":{"end":end,"previous":previous,"node":node}}});
    if let Some(y) = y {
        step["arguments"]["connection"]["local_y"] = json!(y);
    }
    step
}

fn after(before: &Model, actor: Author, steps: &Value) -> Model {
    let list = catalogue();
    let mut editor = Editor::new(&list, before.clone(), ()).unwrap();
    apply(&mut editor, actor, steps);
    editor.model().clone()
}

fn becomes(before: &Model, steps: &Value, expected: &[(&str, &str, Point)]) {
    for actor in AUTHORS {
        let model = after(before, actor, steps);
        for (id, group, value) in expected {
            close(read(model.get(id).unwrap(), group), *value);
        }
    }
}

fn refuses(before: &Model, steps: &Value, words: &[&str]) {
    let list = catalogue();
    for actor in AUTHORS {
        let mut editor = Editor::new(&list, before.clone(), ()).unwrap();
        let reason = reject(&mut editor, actor, steps);
        for word in words {
            assert!(reason.contains(word), "{reason} lacks {word}");
        }
    }
}

fn hung() -> Vec<Record> {
    let mut thrust = line("thrust", "AB", [0., 0., -23.]);
    thrust.fields.remove("is_weight");
    vec![
        line("weight", "AB", [0., 0., -23.]),
        station("valve", "AB", [0., 0., -2000.], [0.; 3]),
        thrust,
    ]
}

#[test]
fn a_local_weight_keeps_its_direction_through_every_edit_that_turns_its_pipe() {
    let before = model(study(Y, hung()));
    let root = 0.5_f64.sqrt();
    let reverse = json!([
        join("from", "A", "D", None),
        join("to", "B", "A", None),
        join("from", "D", "B", None)
    ]);
    for (steps, unit) in [
        // Why: The chord becomes (0.6, 0, -0.8), so the third axis is (0.8, 0, 0.6).
        (place("A", [0., 0., 4.]), [0.8, 0., -0.6]),
        (place("B", [3., 0., -4.]), [0.8, 0., -0.6]),
        (aim("AB", [0., 0., 1.]), [0., -1., 0.]),
        (aim("AB", [0., -1., 0.]), [0., 0., 1.]),
        (join("from", "A", "D", None), [root, 0., -root]),
        (
            join("from", "A", "D", Some([1., 0., 1.])),
            [root, -root, 0.],
        ),
        (reverse, [0., 0., 1.]),
        (
            json!([place("A", [0., 0., 4.]), place("A", [0.; 3])]),
            [0., 0., -1.],
        ),
    ] {
        becomes(
            &before,
            &steps,
            &[
                ("weight", "", unit.map(|v| v * 23.)),
                ("valve", "force_", unit.map(|v| v * 2000.)),
                ("thrust", "", [0., 0., -23.]),
            ],
        );
    }
}

#[test]
fn an_offset_and_a_couple_turn_with_the_pipe_however_they_were_entered() {
    // Why: A 100 N weight hangs 0.3 m to the side of a level pipe. Its couple about X is that arm once more.
    for axes in ["model", "local"] {
        let mut valve = station("valve", "AB", [0., 0., -100.], [-30., 0., 0.]);
        text(&mut valve, "axes", axes);
        q(&mut valve, "eccentricity_x", 0., "m");
        q(&mut valve, "eccentricity_y", 0.3, "m");
        q(&mut valve, "eccentricity_z", 0., "m");
        let before = model(study(Y, vec![valve]));
        // Why: The pipe swings level from +X to (0.6, 0.8, 0). Its arm swings to (-0.8, 0.6, 0).
        let swing = place("B", [1.8, 2.4, 0.]);
        let (arm, couple, force) = if axes == "model" {
            ([-0.24, 0.18, 0.], [-18., -24., 0.], [0., 0., -100.])
        } else {
            ([0., 0.3, 0.], [-30., 0., 0.], [0., 0., -100.])
        };
        becomes(
            &before,
            &swing,
            &[
                ("valve", "eccentricity_", arm),
                ("valve", "moment_", couple),
                ("valve", "force_", force),
            ],
        );
        // Why: Local y names the axes. Changing it moves neither the pipe nor anything it carries.
        let (arm, couple, force) = if axes == "model" {
            ([0., 0.3, 0.], [-30., 0., 0.], [0., 0., -100.])
        } else {
            ([0., 0., -0.3], [-30., 0., 0.], [0., -100., 0.])
        };
        becomes(
            &before,
            &aim("AB", [0., 0., 1.]),
            &[
                ("valve", "eccentricity_", arm),
                ("valve", "moment_", couple),
                ("valve", "force_", force),
            ],
        );
        // Why: Lifting one end tips the unknown height of the arm behind the couple.
        let mut lift = step(shift([0., 0., 1.]), false);
        lift["arguments"]["target"] = json!("BC");
        lift["arguments"]["run"]["pipes"] = json!(["BC"]);
        for steps in [
            place("B", [3., 0., 4.]),
            join("to", "B", "D", Some([1., 0., 0.])),
            lift,
        ] {
            refuses(&before, &steps, &["valve", "AB", "moment arm"]);
        }
    }
}

#[test]
fn a_weight_without_a_known_direction_refuses_by_action_and_pipe() {
    let open = model(study(None, hung()));
    for steps in [
        place("A", [0., 0., 4.]),
        join("from", "A", "D", None),
        join("from", "A", "D", Some([0., 1., 0.])),
    ] {
        refuses(&open, &steps, &["weight", "AB", "local y"]);
    }
    // Why: Nothing gave these components a direction before, and the first local y does.
    for steps in [aim("AB", [0., 0., 1.]), place("A", [-5., 0., 0.])] {
        becomes(
            &open,
            &steps,
            &[
                ("weight", "", [0., 0., -23.]),
                ("valve", "force_", [0., 0., -2000.]),
            ],
        );
    }
    let mut known = study(Y, hung());
    arc(&mut known);
    let known = model(known);
    let mut later = aim("AB", [0., 0., 1.]);
    later["arguments"]["record"] = json!("bend");
    for steps in [unaimed(), json!([unaimed(), later])] {
        refuses(&known, &steps, &["weight", "AB", "local y"]);
    }
    let mut along = study(Y, vec![line("weight", "AB", [-23., 0., 0.])]);
    arc(&mut along);
    becomes(&model(along), &unaimed(), &[("weight", "", [-23., 0., 0.])]);
    let mut side = station("valve", "AB", [0., 0., -100.], [0.; 3]);
    text(&mut side, "axes", "model");
    let plain = model(study(None, vec![side.clone()]));
    becomes(
        &plain,
        &place("A", [0., 0., 4.]),
        &[("valve", "force_", [0., 0., -100.])],
    );
    for (key, value) in [("x", 0.), ("y", 0.3), ("z", 0.)] {
        q(&mut side, &format!("eccentricity_{key}"), value, "m");
    }
    let offset = model(study(None, vec![side]));
    refuses(
        &offset,
        &place("A", [0., 0., 4.]),
        &["valve", "AB", "local y", "offset"],
    );
    becomes(
        &offset,
        &place("A", [-4., 0., 0.]),
        &[("valve", "eccentricity_", [0., 0.3, 0.])],
    );
}

#[test]
fn a_later_couple_still_finds_the_gravity_axis_after_its_pipe_turned() {
    let before = model(study(
        Y,
        vec![
            line("weight", "AB", [0., 0., -23.]),
            point("couple", "C", [0.; 3], [16.5, 0., 0.]),
        ],
    ));
    let mut turn = step(rotate([9., 0., 0.], [0., 0., 1.], 90.), false);
    turn["arguments"]["target"] = json!("BC");
    turn["arguments"]["run"]["pipes"] = json!(["BC"]);
    let steps = json!([
        place("A", [0., 0., 4.]),
        aim("AB", [0., 0., 1.]),
        place("A", [0.; 3]),
        turn
    ]);
    becomes(&before, &steps, &[("couple", "moment_", [0., 16.5, 0.])]);
}

#[test]
fn a_refusal_inside_a_batch_leaves_every_earlier_step_out() {
    let before = model(study(None, hung()));
    let steps = json!([place("C", [9., 1., 0.]), place("A", [0., 0., 4.])]);
    refuses(&before, &steps, &["weight", "AB", "local y"]);
}

#[test]
fn undo_and_redo_never_turn_a_weight_that_a_kept_step_entered() {
    let list = catalogue();
    for actor in AUTHORS {
        let start = || {
            let model = model(study(Y, vec![line("weight", "AB", [0., 0., -23.])]));
            History::new(Editor::new(&list, model, ()).unwrap())
        };
        let mut history = start();
        let opened = history.model().stored().to_owned();
        for turn in [place("A", [0., 0., 4.]), aim("AB", [0., 0., 1.])] {
            history.apply(actor, "turn", &turn.to_string()).unwrap();
            let turned = history.model().stored().to_owned();
            history.travel(actor, "back", Travel::Undo).unwrap();
            assert_eq!(history.model().stored(), opened);
            history.travel(actor, "again", Travel::Redo).unwrap();
            assert_eq!(history.model().stored(), turned);
            history.travel(actor, "back", Travel::Undo).unwrap();
        }
        let force = |z| {
            json!({"id":"force","operation":"update_load","arguments":{"target":"weight",
            "record":"distributed_load","values":{"z":{"value":z,"unit":"N/m"}}}})
        };
        let added = create(
            "create_primitive_load",
            "added",
            0,
            json!({"element":"AB","axes":"local","is_weight":true,"z":{"value":-5,"unit":"N/m"}}),
        );
        let added = {
            let mut added = added;
            added["arguments"]["record"] = json!("distributed_load");
            added["arguments"]["case"] = json!("case");
            added
        };
        for entry in [force(-7.), added] {
            for turn in [aim("AB", [0., 0., 1.]), place("A", [0., 0., 4.])] {
                let mut history = start();
                history.apply(actor, "turn", &turn.to_string()).unwrap();
                history.apply(actor, "enter", &entry.to_string()).unwrap();
                let held = history.model().stored().to_owned();
                let reason = history
                    .travel(actor, "back", Travel::UndoStep(1))
                    .unwrap_err();
                for word in ["weight ", " on AB", "undo step"] {
                    assert!(reason.contains(word), "{reason}");
                }
                assert_eq!(history.model().stored(), held);
                // Why: Entered before the turn is redone, the same components would name another direction.
                let mut history = start();
                history.apply(actor, "turn", &turn.to_string()).unwrap();
                history.travel(actor, "back", Travel::Undo).unwrap();
                history.apply(actor, "enter", &entry.to_string()).unwrap();
                let held = history.model().stored().to_owned();
                let reason = history
                    .travel(actor, "again", Travel::RedoStep(1))
                    .unwrap_err();
                for word in ["weight ", " on AB", "undo step"] {
                    assert!(reason.contains(word), "{reason}");
                }
                assert_eq!(history.model().stored(), held);
            }
        }
    }
}

fn load(id: &str, y: f64) -> Value {
    json!({"id":format!("force {id} {y}"),"operation":"update_load","arguments":{"target":id,
        "record":"distributed_load","values":{"y":{"value":y,"unit":"N/m"}}}})
}

fn added(id: &str, pipe: &str) -> Value {
    let mut step = create(
        "create_primitive_load",
        id,
        0,
        json!({"element":pipe,"axes":"local","is_weight":true,"z":{"value":-5,"unit":"N/m"}}),
    );
    step["arguments"]["record"] = json!("distributed_load");
    step["arguments"]["case"] = json!("case");
    step
}

// Why: The expected model is built without the undone step, so it never depends on how history works.
fn undoes(before: &Model, steps: &[Value], undone: usize) {
    let list = catalogue();
    for actor in AUTHORS {
        let mut history = History::new(Editor::new(&list, before.clone(), ()).unwrap());
        let mut without = Editor::new(&list, before.clone(), ()).unwrap();
        for (i, step) in steps.iter().enumerate() {
            history.apply(actor, "one", &step.to_string()).unwrap();
            if i + 1 != undone {
                without.apply(actor, "one", &step.to_string()).unwrap();
            }
        }
        let applied = history.model().stored().to_owned();
        let step = undone as u64;
        history
            .travel(actor, "back", Travel::UndoStep(step))
            .unwrap_or_else(|reason| panic!("{reason} {steps:?}"));
        assert_eq!(history.model().stored(), without.model().stored());
        history
            .travel(actor, "again", Travel::RedoStep(step))
            .unwrap();
        assert_eq!(history.model().stored(), applied);
        while history.travel(actor, "back", Travel::Undo).is_ok() {}
        assert!(history.steps().all(|s| !s.applied));
        assert_eq!(history.model().stored(), before.stored());
        while history.travel(actor, "again", Travel::Redo).is_ok() {}
        assert_eq!(history.model().stored(), applied);
    }
}

#[test]
fn an_undo_keeps_going_when_no_later_entry_depends_on_the_turn() {
    let before = model(study(
        Y,
        vec![
            line("weight", "AB", [0., 0., -23.]),
            line("beside", "BC", [0., 0., -9.]),
        ],
    ));
    let mut neighbour = step(shift([0., 0., 1.]), false);
    neighbour["arguments"]["target"] = json!("BC");
    neighbour["arguments"]["run"]["pipes"] = json!(["BC"]);
    let lift = place("A", [0., 0., 4.]);
    for steps in [
        // Why: Each later turn corrects the same weight again. Nobody entered it in between.
        vec![lift.clone(), place("B", [3., 1., 0.])],
        vec![lift.clone(), aim("AB", [0., 1., 1.])],
        vec![aim("AB", [0., 0., 1.]), lift.clone()],
        vec![lift.clone(), neighbour],
        // Why: These weights are entered on a pipe that the undone step never turned.
        vec![lift.clone(), load("beside", -7.)],
        vec![lift.clone(), added("added", "BC")],
        // Why: A bare force in model axes does not depend on where its pipe points.
        vec![lift.clone(), {
            let mut fixed = added("added", "AB");
            fixed["arguments"]["values"]["axes"] = json!("model");
            fixed
        }],
    ] {
        undoes(&before, &steps, 1);
    }
}

#[test]
fn a_new_local_y_on_a_bend_names_each_weight_with_an_offset_or_a_couple() {
    let hang = |id: &str, axes: &str, arm: Point, couple: Point| {
        let mut row = station(id, "AB", [0., 0., -100.], couple);
        text(&mut row, "axes", axes);
        for (key, value) in KEYS.into_iter().zip(arm) {
            q(&mut row, &format!("eccentricity_{key}"), value, "m");
        }
        row
    };
    let mut applied = hang("applied", "model", [0., 0.3, 0.], [0.; 3]);
    applied.fields.remove("is_weight");
    let mut data = study(
        Y,
        vec![
            hang("offset", "model", [0., 0.3, 0.], [0.; 3]),
            hang("couple", "model", [0.; 3], [-30., 0., 0.]),
            hang("own", "local", [0., 0.3, 0.], [0.; 3]),
            hang("bare", "model", [0.; 3], [0.; 3]),
            applied,
        ],
    );
    let straight = model(data.clone());
    arc(&mut data);
    let curved = model(data);
    let list = catalogue();
    let named = |before: &Model, actor, edit: &Value| {
        let mut editor = Editor::new(&list, before.clone(), ()).unwrap();
        let mut edit = edit.clone();
        if edit["arguments"]["record"] == "pipe" {
            edit["arguments"]["record"] = json!(before.get("AB").unwrap().kind);
        }
        let change = apply(&mut editor, actor, &edit).remove(0);
        for id in ["offset", "couple"] {
            // Why: The edit states nothing about these, so their values keep their own source.
            assert_eq!(editor.model().get(id), before.get(id));
        }
        let own = editor.model().get("own");
        let rewritten = own != before.get("own");
        let entry = own.unwrap().fields["eccentricity_z"].entered.as_ref();
        let marked = rewritten && actor == Author::Assistant;
        assert_eq!(entry.unwrap().source.pending, marked);
        change.affected_loads
    };
    for actor in AUTHORS {
        let swings = aim("AB", [0., 0., 1.]);
        assert_eq!(named(&curved, actor, &swings), ["offset", "couple", "own"]);
        assert!(named(&straight, actor, &swings).is_empty());
        // Why: This reference still points the arc the same way.
        assert!(named(&curved, actor, &aim("AB", [0.5, 2., 0.])).is_empty());
    }
}
