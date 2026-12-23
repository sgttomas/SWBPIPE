//! Hold a weight fixed where rounding, units or a nearly parallel local y make the pipe's axes hard to read.
#[path = "../../model-records/tests/support/cantilever.rs"]
mod beam;
#[path = "support/requests.rs"]
mod requests;
#[path = "support/weights.rs"]
mod weights;

use beam::{get, q};
use open_pipe_stress_canonical_json::model::{Author, Draft, Model, Origin, Record};
use open_pipe_stress_frame_kernel::{FrameElement, FrameNode, FrameSection};
use open_pipe_stress_operation_applier::editor::{Catalogue, Editor, History, Travel};
use requests::*;
use serde_json::{json, Value};
use weights::*;

fn model(ends: [Point; 2], y: Point, loads: Vec<Record>) -> Draft {
    let far = std::array::from_fn(|i| 2. * ends[1][i] - ends[0][i]);
    let mut data = pair([ends[0], ends[1], far], [Some(y), None], loads);
    data.records.retain(|r| r.id != "BC");
    data
}

// Why: The solver converts each coordinate to metres and asks its own element for the axes.
fn in_space(model: &Model, id: &str, group: &str) -> Point {
    let load = model.get(id).unwrap();
    let pipe = model.get(load.text("element").unwrap()).unwrap();
    let node = |index, key| {
        let row = model.get(pipe.text(key).unwrap()).unwrap();
        let coordinates = KEYS.map(|k| {
            let at = row.quantity(k).unwrap();
            at.value * if at.unit == "mm" { 0.001 } else { 1. }
        });
        FrameNode { index, coordinates }
    };
    let element = FrameElement {
        node_i: node(0, "from_node"),
        node_j: node(1, "to_node"),
        section: FrameSection::new(1., 1., 1., 1., 1., 1.).unwrap(),
        y_reference: read(pipe, "local_y_"),
    };
    let axes = element.orientation().unwrap().local_axes;
    let v = read(load, group);
    std::array::from_fn(|i| (0..3).map(|j| axes[j][i] * v[j]).sum())
}

fn close(a: Point, b: Point) {
    let size = b.iter().fold(0_f64, |m, x| m.max(x.abs()));
    assert!(
        (0..3).all(|i| (a[i] - b[i]).abs() <= 1e-9 * size),
        "{a:?} {b:?}"
    );
}

fn set(target: &str, record: &str, values: Value) -> Value {
    json!({"id":format!("{target} {values}"),"operation":"set_field",
        "arguments":{"target":target,"record":record,"values":values}})
}

fn vector(prefix: &str, v: Point, unit: &str) -> Value {
    KEYS.into_iter()
        .zip(v)
        .map(|(key, value)| (format!("{prefix}{key}"), json!({"value":value,"unit":unit})))
        .collect()
}

fn aim(y: Point) -> Value {
    set("AB", "pipe", vector("local_y_", y, "1"))
}

fn stays(before: Draft, step: &Value, ids: [&str; 2]) {
    let before = Model::from_records(before).unwrap();
    let list = catalogue();
    for actor in AUTHORS {
        let mut editor = Editor::new(&list, before.clone(), ()).unwrap();
        apply(&mut editor, actor, step);
        for id in ids {
            close(in_space(editor.model(), id, ""), in_space(&before, "W", ""));
        }
    }
}

#[test]
fn a_nearly_parallel_local_y_still_gives_the_axes_the_solver_uses() {
    let weight = || vec![line("W", "AB", [0., 0., -17.])];
    let data = model([[0.; 3], [4., 5., 5.]], [4.000001, 5., 5.], weight());
    stays(data, &aim([-1., 0., 0.]), ["W"; 2]);
    let data = model([[0.; 3], [1., 1., 6.]], [1.00001, 1., 6.], weight());
    stays(data, &aim([-1.00001, -1., -6.]), ["W"; 2]);
}

#[test]
fn a_split_whose_join_rounds_keeps_the_direction_on_both_parts() {
    let base = 10_000_000_f64;
    let split = json!({"id":"cut","operation":"split_pipe_run","arguments":{"target":"AB",
        "split":{"fraction":0.4,"new_node":"J","new_pipe":"T"}}});
    for (rise, y) in [
        (base.next_up(), [1., 1e-5, 0.]),
        (base + 0.01234567, [0., 1., 0.]),
    ] {
        let ends = [[0., 0., base], [2., 0., rise]];
        let mut data = model(ends, y, vec![line("W", "AB", [0., 0., -23.])]);
        let entry = get(&mut data, "W").fields.get_mut("z").unwrap();
        entry.entered.as_mut().unwrap().source.note = Some("Stated on the drawing".into());
        stays(data.clone(), &split, ["W", "T:W"]);
        let list = catalogue();
        let before = Model::from_records(data).unwrap();
        let mut editor = Editor::new(&list, before.clone(), ()).unwrap();
        apply(&mut editor, Author::Assistant, &split);
        for id in ["W", "T:W"] {
            let entry =
                |m: &Model, id: &str| m.get(id).unwrap().fields["z"].entered.clone().unwrap();
            assert_eq!(entry(editor.model(), id).source, entry(&before, "W").source);
        }
    }
}

#[test]
fn a_coordinate_restated_in_another_unit_changes_no_weight() {
    let far = 10_000_000_000_f64;
    let weight = vec![line("W", "AB", [0., 0., -23.])];
    let mut data = model([[0., 0., far], [2., 0., far]], [1., 2e-6, 0.], weight);
    for (node, z) in [("A", far), ("B", far.next_up())] {
        q(get(&mut data, node), "z", z, "mm");
    }
    let before = Model::from_records(data.clone()).unwrap();
    let list = catalogue();
    let restate = set("A", "node", json!({"z":{"value":10_000_000,"unit":"m"}}));
    for actor in AUTHORS {
        let mut editor = Editor::new(&list, before.clone(), ()).unwrap();
        apply(&mut editor, actor, &restate);
        assert_eq!(editor.model().get("W"), before.get("W"));
    }
    stays(data, &aim([0., 1., 0.]), ["W"; 2]);
}

#[test]
fn an_unchanged_component_keeps_its_note_and_the_assistants_mark() {
    let mut valve = station("V", "AB", [0., 0., -100.], [0.; 3]);
    for (key, value) in [("x", 1.), ("y", 0.), ("z", 0.)] {
        q(&mut valve, &format!("eccentricity_{key}"), value, "m");
        let field = valve.fields.get_mut(&format!("eccentricity_{key}"));
        let source = &mut field.unwrap().entered.as_mut().unwrap().source;
        source.note = Some("Taken from the vendor".into());
        source.pending = true;
        source.author = Author::Assistant;
        source.origin = Origin::EnteredByAssistant {};
    }
    let before =
        Model::from_records(model([[0.; 3], [1., 1., 0.]], [0., 0., 1.], vec![valve])).unwrap();
    let list = catalogue();
    for actor in AUTHORS {
        let mut editor = Editor::new(&list, before.clone(), ()).unwrap();
        apply(&mut editor, actor, &aim([1., -1., 0.]));
        let [old, new] = [&before, editor.model()].map(|m| m.get("V").unwrap().clone());
        for key in ["eccentricity_x", "eccentricity_y", "eccentricity_z"] {
            assert_eq!(old.fields[key], new.fields[key]);
        }
        assert_ne!(old.fields["force_z"], new.fields["force_z"]);
    }
}

#[test]
fn a_component_that_cannot_be_converted_is_refused_by_action_and_pipe() {
    let mut lost = station("V", "AB", [0., 0., -100.], [0.; 3]);
    q(&mut lost, "force_x", 0., "kN");
    q(&mut lost, "force_z", 1e-322, "N");
    let before =
        Model::from_records(model([[0.; 3], [2., 0., 0.]], [0., 1., 0.], vec![lost])).unwrap();
    let list = catalogue();
    for actor in AUTHORS {
        let mut editor = Editor::new(&list, before.clone(), ()).unwrap();
        let reason = reject(&mut editor, actor, &aim([0., 0., 1.]));
        assert!(reason.contains("V") && reason.contains("AB"), "{reason}");
    }
}

#[test]
fn an_added_operation_that_removes_a_coordinate_is_refused_by_action_and_pipe() {
    let clear = json!({"name":"clear_height","description":"Clear the height of a node",
        "effect":{"action":"clear_fields","record":"node","fields":["z"]},"example":{"target":"B"}});
    let list = Catalogue::from_resources([("clear.json".into(), clear.to_string())]).unwrap();
    let weight = vec![line("W", "AB", [0., 0., -23.])];
    let before = model([[0.; 3], [2., 0., 0.]], [0., 1., 0.], weight);
    let before = Model::from_records(before).unwrap();
    for actor in AUTHORS {
        let mut editor = Editor::new(&list, before.clone(), ()).unwrap();
        let reason = reject(&mut editor, actor, &call("clear_height", "B"));
        assert!(reason.contains("Weight W on AB"), "{reason}");
    }
}

fn entry(axes: &str, force: Point) -> Value {
    let mut values = vector("", force, "N/m");
    values["element"] = json!("AB");
    values["axes"] = json!(axes);
    values["is_weight"] = json!(true);
    let mut step = create("create_primitive_load", "added", 0, values);
    step["arguments"]["record"] = json!("distributed_load");
    step["arguments"]["case"] = json!("case");
    step
}

fn removal() -> Value {
    let mut step = call("delete_primitive_load", "added");
    step["arguments"]["record"] = json!("distributed_load");
    step["arguments"]["case"] = json!("case");
    step
}

fn begin(list: &Catalogue, ends: [Point; 2], y: Point) -> History<'_, ()> {
    let model = Model::from_records(model(ends, y, vec![])).unwrap();
    History::new(Editor::new(list, model, ()).unwrap())
}

#[test]
fn history_tells_opposite_axes_apart_under_a_nearly_parallel_local_y() {
    let list = catalogue();
    let turn = aim([-1.00001, -1., -6.]).to_string();
    let weight = entry("local", [0., 0., -17.]).to_string();
    for actor in AUTHORS {
        for redo in [false, true] {
            let mut history = begin(&list, [[0.; 3], [1., 1., 6.]], [1.00001, 1., 6.]);
            history.apply(actor, "turn", &turn).unwrap();
            if redo {
                history.travel(actor, "back", Travel::Undo).unwrap();
            }
            history.apply(actor, "enter", &weight).unwrap();
            let held = history.model().stored().to_owned();
            let alone = if redo {
                Travel::RedoStep(1)
            } else {
                Travel::UndoStep(1)
            };
            let reason = history.travel(actor, "alone", alone).unwrap_err();
            assert!(reason.contains("Weight added on AB"), "{reason}");
            assert_eq!(history.model().stored(), held);
        }
    }
}

#[test]
fn only_the_latest_entry_of_a_weight_can_hold_an_undo_back() {
    let list = catalogue();
    let along = json!({"id":"along","operation":"update_load","arguments":{"target":"added",
        "record":"distributed_load","values":vector("", [-4., 0., 0.], "N/m")}});
    let mut again = entry("model", [0., 0., -9.]);
    again["id"] = json!("again");
    let mut gone = removal();
    gone["id"] = json!("gone");
    for later in [vec![along], vec![gone, again]] {
        for actor in AUTHORS {
            let mut history = begin(&list, [[0.; 3], [2., 0., 0.]], [0., 1., 0.]);
            let first = [aim([0., 0., 1.]), entry("local", [0., 0., -17.])];
            for step in first.iter().chain(&later) {
                history.apply(actor, "one", &step.to_string()).unwrap();
            }
            let force = read(history.model().get("added").unwrap(), "");
            history.travel(actor, "alone", Travel::UndoStep(1)).unwrap();
            assert_eq!(read(history.model().get("added").unwrap(), ""), force);
            assert_eq!(
                read(history.model().get("AB").unwrap(), "local_y_"),
                [0., 1., 0.]
            );
        }
    }
}

#[test]
fn every_step_a_refusal_names_can_be_taken_even_past_later_edits() {
    let list = catalogue();
    let actor = Author::Person;
    let place = |node: &str, at: Point| set(node, "node", vector("", at, "m")).to_string();
    let mut history = begin(&list, [[0.; 3], [2., 0., 0.]], [0., 1., 0.]);
    let opened = history.model().stored().to_owned();
    history
        .apply(actor, "1", &aim([0., 0., 1.]).to_string())
        .unwrap();
    history.travel(actor, "back", Travel::Undo).unwrap();
    history
        .apply(actor, "2", &entry("local", [0., 0., -17.]).to_string())
        .unwrap();
    history
        .apply(actor, "3", &place("A", [0., 0., 2.]))
        .unwrap();
    history.travel(actor, "back", Travel::Undo).unwrap();
    history
        .apply(actor, "4", &place("B", [0., 2., 2.]))
        .unwrap();
    history.apply(actor, "5", &removal().to_string()).unwrap();
    for step in [1, 3] {
        history
            .travel(actor, "again", Travel::RedoStep(step))
            .unwrap();
    }
    // Why: Undoing step 1 first would lay the pipe along local y, so step 3 has to go before it.
    assert_eq!(
        history.travel(actor, "back", Travel::Undo).unwrap_err(),
        "Weight added on AB would go back to its entry in step 2, when AB had other axes. First \
         undo step 3, then undo step 1"
    );
    for step in [3, 1] {
        history
            .travel(actor, "alone", Travel::UndoStep(step))
            .unwrap();
    }
    for _ in 0..3 {
        history.travel(actor, "back", Travel::Undo).unwrap();
    }
    assert_eq!(history.model().stored(), opened);
}
