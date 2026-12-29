//! Hold a weight fixed where rounding, units or a nearly parallel local y make the pipe's axes hard to read.
#[path = "support/isolated.rs"]
mod isolated;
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
    let cut = |fraction: f64| {
        json!({"id":"cut","operation":"split_pipe_run","arguments":{"target":"AB",
            "split":{"fraction":fraction,"new_node":"J","new_pipe":"T"}}})
    };
    let (far, step) = (1e12, 8. * 2_f64.powi(-13));
    let ends = [[0., far, 0.], [0.5, far + step, step]];
    let data = model(ends, [1., 0., 0.], vec![line("W", "AB", [0., 0., -23.])]);
    stays(data, &cut(0.01), ["W", "T:W"]);

    let split = cut(0.4);
    let mut open = model(
        [[0., 1e15, 0.], [0.2, 1e15 + 0.25, 0.]],
        [0., 0., 1.],
        vec![line("W", "AB", [-10., 0., 0.])],
    );
    get(&mut open, "AB")
        .fields
        .retain(|key, _| !key.starts_with("local_y"));
    let list = catalogue();
    let mut editor = Editor::new(&list, Model::from_records(open).unwrap(), ()).unwrap();
    let reason = reject(&mut editor, Author::Person, &split);
    assert!(reason.contains("W on AB"), "{reason}");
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
    let list = Catalogue::from_resources(isolated::expansions().chain([("clear.json".into(), clear.to_string())])).unwrap();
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
            assert!(reason.contains("weight added on AB"), "{reason}");
            assert_eq!(history.model().stored(), held);
        }
    }
}

// Why: The two ends differ by the last digit in millimetres, and by another amount in metres.
fn distant(y: Point, loads: Vec<Record>) -> Draft {
    let mut data = model([[0., 0., 1e7], [2., 0., 1e7]], y, loads);
    let far = 10_000_000_000_f64;
    for (node, z) in [("A", far), ("B", far.next_up())] {
        q(get(&mut data, node), "z", z, "mm");
    }
    data
}

#[test]
fn a_transform_turns_a_weight_into_the_axes_the_solver_reads() {
    let weight = || vec![line("W", "AB", [0., 0., -23.])];
    let y = [1., 2e-6, 0.];
    stays(
        distant(y, weight()),
        &step(shift([0., 0., -1e7]), false),
        ["W"; 2],
    );
    let mut data = distant(y, weight());
    let mut beside = get(&mut data, "AB").clone();
    beside.id = "BC".into();
    beam::text(&mut beside, "from_node", "B");
    beam::text(&mut beside, "to_node", "C");
    for (key, value) in KEYS.into_iter().zip([0., 1., 0.]) {
        q(&mut beside, &format!("local_y_{key}"), value, "1");
    }
    q(get(&mut data, "C"), "z", 1e7, "m");
    data.records.push(beside);
    let mut turn = step(shift([0., 1., 0.]), false);
    turn["arguments"]["target"] = json!("BC");
    turn["arguments"]["run"]["pipes"] = json!(["BC"]);
    stays(data, &turn, ["W"; 2]);
}

#[test]
fn a_tilted_couple_is_refused_by_the_gravity_the_solver_reads() {
    let couple = [1., 2e-6, 0.];
    let mut data = distant([1., 2e-6, 0.], vec![line("W", "AB", [0., 0., -23.])]);
    let mut other = pair(
        [[0.; 3], [2., 0., 0.], [4., 0., 0.]],
        [Some([0., 1., 0.]), None],
        vec![station("couple", "AB", [0.; 3], couple)],
    );
    beam::text(get(&mut other, "couple"), "axes", "model");
    for (old, new) in [("A", "D"), ("B", "E"), ("AB", "DE"), ("couple", "couple")] {
        let mut row = get(&mut other, old).clone();
        row.id = new.into();
        if old == "AB" {
            beam::text(&mut row, "from_node", "D");
            beam::text(&mut row, "to_node", "E");
        }
        if old == "couple" {
            beam::text(&mut row, "element", "DE");
        }
        data.records.push(row);
    }
    beam::list(get(&mut data, "case"), "loads", &["W", "couple"]);
    let before = Model::from_records(data).unwrap();
    // Why: About this axis the couple tilts only if gravity is read as the solver reads it.
    let rise = (10_000_000_000_f64.next_up() - 10_000_000_000_f64) * 0.001;
    let axis = [-rise * couple[1], rise * couple[0], 2. * couple[1]];
    let size = axis.iter().fold(0_f64, |m, v| m.hypot(*v));
    let mut turn = step(rotate([0.; 3], axis.map(|v| v / size), 90.), false);
    turn["arguments"]["target"] = json!("DE");
    turn["arguments"]["run"]["pipes"] = json!(["DE"]);
    let list = catalogue();
    for actor in AUTHORS {
        let mut editor = Editor::new(&list, before.clone(), ()).unwrap();
        let reason = reject(&mut editor, actor, &turn);
        assert!(reason.contains("couple on DE because"), "{reason}");
    }
}

#[test]
fn a_bend_far_away_names_its_offsets_only_when_the_solver_swings_the_arc() {
    let mut offset = station("offset", "AB", [0., 0., -100.], [0.; 3]);
    for (key, value) in KEYS.into_iter().zip([0., 0.3, 0.]) {
        q(&mut offset, &format!("eccentricity_{key}"), value, "m");
    }
    let mut data = distant([0., 1., 0.], vec![offset]);
    let bend = get(&mut data, "AB");
    bend.kind = "bend".into();
    beam::text(bend, "geometry_source", "Invented arc");
    beam::text(bend, "modifier_source", "Invented factors");
    q(bend, "radius", 3., "m");
    q(bend, "angle", 2. * (1_f64 / 3.).asin(), "rad");
    q(bend, "flexibility_in_plane", 1.2, "1");
    q(bend, "flexibility_out_of_plane", 1.1, "1");
    let before = Model::from_records(data).unwrap();
    let list = catalogue();
    // Why: The rise of the chord in metres leaves the arc alone. The rise read in millimetres does not.
    let (metres, millimetres) = (
        1e7_f64.next_up() - 1e7,
        (10_000_000_000_f64.next_up() - 10_000_000_000_f64) * 0.001,
    );
    for (rise, named) in [(metres, false), (millimetres, true)] {
        for actor in AUTHORS {
            let mut editor = Editor::new(&list, before.clone(), ()).unwrap();
            let y = vector("local_y_", [2., 1e-6, rise], "1");
            let change = apply(&mut editor, actor, &set("AB", "bend", y)).remove(0);
            assert_eq!(change.affected_loads.len(), usize::from(named));
        }
    }
}

#[test]
fn a_split_without_local_y_follows_a_rounding_of_one_millionth_and_refuses_more() {
    // Why: The ends differ by one last digit. The join rounds onto one end, which turns each part by it.
    let base = 2_f64.powi(33);
    let digit = base.next_up() - base;
    let cut = json!({"id":"cut","operation":"split_pipe_run","arguments":{"target":"AB",
        "split":{"fraction":0.5,"new_node":"J","new_pipe":"T"}}});
    let list = catalogue();
    for (turn, allowed) in [(0.999e-6, true), (1.001e-6, false)] {
        let ends = [[0., 0., base], [digit / turn, 0., base + digit]];
        let mut data = model(ends, [0., 1., 0.], vec![line("W", "AB", [-23., 0., 0.])]);
        let pipe = get(&mut data, "AB");
        pipe.fields.retain(|key, _| !key.starts_with("local_y"));
        let before = Model::from_records(data).unwrap();
        for actor in AUTHORS {
            let mut editor = Editor::new(&list, before.clone(), ()).unwrap();
            if !allowed {
                let reason = reject(&mut editor, actor, &cut);
                assert!(reason.contains("W on AB would turn"), "{reason}");
                continue;
            }
            apply(&mut editor, actor, &cut);
            let along = |m: &Model, id: &str| {
                let pipe = m.get(m.get(id).unwrap().text("element").unwrap()).unwrap();
                let at = |key| read(m.get(pipe.text(key).unwrap()).unwrap(), "");
                let [a, b] = ["from_node", "to_node"].map(at);
                let chord: Point = std::array::from_fn(|i| b[i] - a[i]);
                let size = chord.iter().fold(0_f64, |m, v| m.hypot(*v));
                chord.map(|v| -23. * v / size)
            };
            let entered = along(&before, "W");
            for id in ["W", "T:W"] {
                assert_eq!(read(editor.model().get(id).unwrap(), ""), [-23., 0., 0.]);
                let now = along(editor.model(), id);
                let drift = (0..3).fold(0_f64, |m, i| m.hypot(now[i] - entered[i]));
                assert!(drift > 0. && drift <= 23. * 1e-6, "{drift}");
            }
        }
    }
}
