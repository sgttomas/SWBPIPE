//! A personal confirmation belongs to the particular entry the person saw.
#[path = "../../model-records/tests/support/cantilever.rs"]
pub mod beam;
#[path = "support/requests.rs"]
pub mod requests;

use open_pipe_stress_canonical_json::model::{Attribution, Author::*, Model};
use open_pipe_stress_operation_applier::editor::{
    Catalogue, Editor, History, RequestScope, Travel, Travel::*,
};
use serde_json::{json, Value};

fn history(list: &Catalogue) -> History<'_, ()> {
    let model = Model::from_records(beam::geometry(beam::properties())).unwrap();
    History::new(Editor::new(list, model, ()).unwrap())
}

fn cut(target: &str, name: &str, fraction: f64) -> String {
    json!({"id":"split","operation":"split_pipe_run","arguments":{"target":target,
        "split":{"fraction":fraction,"new_node":format!("{name}-mid"),"new_pipe":format!("{name}-tail")}}}).to_string()
}

fn confirm(target: &str, field: &str) -> String {
    json!({"id":"checked","operation":"confirm_value","arguments":{"target":target,"field":field}})
        .to_string()
}

fn name(target: &str, label: &str) -> String {
    json!({"id":"label","operation":"rename_node","arguments":{"target":target,"values":{"name":label}}}).to_string()
}

fn source<'a>(h: &'a History<()>, id: &str, field: &str) -> &'a Attribution {
    &h.model().get(id).unwrap().fields[field]
        .entered
        .as_ref()
        .unwrap()
        .source
}

fn state(h: &History<()>) -> (String, Value) {
    (
        h.model().stored().to_owned(),
        json!(h.steps().collect::<Vec<_>>()),
    )
}

fn undo(h: &mut History<()>, count: usize) {
    for _ in 0..count {
        h.travel(Person, "undo", Undo).unwrap();
    }
}

fn redo(h: &mut History<()>, steps: &[u64]) {
    for &step in steps {
        h.travel(Person, "redo", RedoStep(step)).unwrap();
    }
}

fn refused(h: &mut History<()>, action: Travel, step: u64, field: &str) {
    let before = state(h);
    let why = h.travel(Assistant, "retry", action).unwrap_err();
    assert!(
        why.contains(&format!("Step {step}")) && why.contains(field),
        "{why}"
    );
    assert_eq!(state(h), before);
}

#[test]
fn a_new_cut_with_the_same_names_does_not_share_a_confirmation() {
    let list = requests::catalogue();
    for fraction in [0.25, 0.5] {
        for (id, field) in [("x-tail", "from_node"), ("pipe", "to_node")] {
            let mut h = history(&list);
            h.apply(Assistant, "first", &cut("pipe", "x", 0.5)).unwrap();
            let first = h.model().stored().to_owned();
            h.travel(Person, "undo", Undo).unwrap();
            let split = h
                .apply(Assistant, "second", &cut("pipe", "x", fraction))
                .unwrap();
            let check = h.apply(Person, "inspect", &confirm(id, field)).unwrap();
            let confirmed = state(&h);
            let signed = source(&h, id, field);
            assert_eq!(signed.author, Assistant);
            assert!(!signed.pending);
            let by = signed.confirmation.as_ref().unwrap();
            assert_eq!((by.by, by.change.as_str()), (Person, "checked"));

            undo(&mut h, 2);
            h.travel(Person, "first", RedoStep(1)).unwrap();
            assert_eq!(h.model().stored(), first);
            refused(&mut h, RedoStep(3), 3, &format!("{id}.{field}"));
            assert!(source(&h, id, field).pending);
            h.travel(Person, "back", Undo).unwrap();
            assert_eq!(
                h.travel(Person, "second", RedoStep(2)).unwrap().changes,
                split
            );
            assert_eq!(
                h.travel(Assistant, "check", RedoStep(3)).unwrap().changes,
                check
            );
            assert_eq!(state(&h), confirmed);
        }
    }
}

#[test]
fn equal_direct_entries_stay_distinct_through_notes_and_ineffective_confirmations() {
    let list = requests::catalogue();
    let mut h = history(&list);
    let edit = name("tip", "Outlet");
    let sign = confirm("tip", "name");
    let note = json!({"id":"note","operation":"set_source_note","arguments":{
        "target":"tip","field":"name","note":"Survey"}})
    .to_string();
    h.apply(Assistant, "first", &edit).unwrap();
    h.travel(Person, "undo", Undo).unwrap();
    h.apply(Assistant, "second", &edit).unwrap();
    h.apply(Person, "note", &note).unwrap();
    h.apply(Assistant, "try", &sign).unwrap();
    assert!(source(&h, "tip", "name").pending);
    h.apply(Person, "accept", &sign).unwrap();
    let confirmed = state(&h);
    undo(&mut h, 4);
    redo(&mut h, &[1, 3, 4]);
    refused(&mut h, RedoStep(5), 5, "tip.name");
    undo(&mut h, 3);
    redo(&mut h, &[2, 3, 4, 5]);
    assert_eq!(state(&h), confirmed);
}

#[test]
fn the_same_entry_survives_a_node_move_an_unchanged_write_and_an_unrelated_edit() {
    let list = requests::catalogue();
    let mut h = history(&list);
    h.apply(Assistant, "cut", &cut("pipe", "x", 0.5)).unwrap();
    let move_node = json!({"id":"move","operation":"set_field","arguments":{"target":"x-mid",
        "record":"node","values":{"x":{"value":800,"unit":"mm"}}}});
    h.apply(Person, "move", &move_node.to_string()).unwrap();
    let sign = confirm("x-tail", "from_node");
    h.apply(Person, "inspect", &sign).unwrap();
    let checked = state(&h);
    undo(&mut h, 2);
    h.travel(Assistant, "check", RedoStep(3)).unwrap();
    assert!(!source(&h, "x-tail", "from_node").pending);
    h.travel(Person, "restore move", RedoStep(2)).unwrap();
    assert_eq!(state(&h), checked);

    let edit = name("tip", "Outlet");
    h.apply(Assistant, "label", &edit).unwrap();
    h.apply(Person, "same", &edit).unwrap();
    assert!(source(&h, "tip", "name").pending);
    h.apply(Person, "review", &confirm("tip", "name")).unwrap();
    h.apply(Person, "unrelated", &name("root", "Start"))
        .unwrap();
    let all = h.model().stored().to_owned();
    let repeat = json!({"id":"again","operation":"confirm_value","arguments":{"target":"tip","field":"name"}});
    h.apply(Person, "repeat", &repeat.to_string()).unwrap();
    assert_eq!(h.model().stored(), all);
    undo(&mut h, 1);
    h.travel(Person, "back", UndoStep(5)).unwrap();
    assert_eq!(h.model().stored(), all);
    h.travel(Assistant, "remove check", UndoStep(6)).unwrap();
    h.travel(Assistant, "restore check", RedoStep(6)).unwrap();
    assert_eq!(h.model().stored(), all);
}

#[test]
fn replacing_a_record_in_one_request_cannot_inherit_a_confirmation_after_restoration() {
    let list = requests::catalogue();
    let mut h = history(&list);
    let scope = |sequence| RequestScope {
        session: "room".into(),
        sequence,
    };
    let add = requests::create(
        "create_node",
        "extra",
        0,
        json!({"x":{"value":3,"unit":"m"},"y":{"value":0,"unit":"m"},"z":{"value":0,"unit":"m"}}),
    )
    .to_string();
    let delete = requests::call("delete_node", "extra").to_string();
    h.apply_assistant(scope(1), "same request", &add).unwrap();
    h.apply_assistant(scope(2), "same request", &delete)
        .unwrap();
    h.apply(Person, "keep", &name("root", "Start")).unwrap();
    h.apply_assistant(scope(2), "same request", &add).unwrap();
    h.apply(Person, "inspect", &confirm("extra", "x")).unwrap();
    let all = state(&h);
    refused(&mut h, UndoRequest(2), 5, "extra.x");
    h.travel(Person, "release", Undo).unwrap();
    let replacement = h.travel(Person, "withdraw", UndoRequest(4)).unwrap();
    assert_eq!(replacement.steps, [2, 4]);
    let mut checkpoint = h.clone();
    refused(&mut checkpoint, RedoStep(5), 5, "extra.x");
    let restored = checkpoint.travel(Person, "restore", Redo).unwrap();
    assert_eq!(restored.changes, replacement.changes);
    checkpoint.travel(Assistant, "confirm", Redo).unwrap();
    assert_eq!(state(&checkpoint), all);
    assert!(source(&h, "extra", "x").pending);
}

#[test]
fn a_later_cut_does_not_replace_its_parents_start() {
    let list = requests::catalogue();
    let mut data = beam::geometry(beam::properties());
    let mut outlet = beam::get(&mut data, "tip").clone();
    outlet.id = "outlet".into();
    beam::q(&mut outlet, "x", 4000., "mm");
    let mut next = beam::get(&mut data, "pipe").clone();
    next.id = "next".into();
    beam::text(&mut next, "from_node", "tip");
    beam::text(&mut next, "to_node", "outlet");
    data.records.extend([outlet, next]);
    let model = Model::from_records(data).unwrap();
    let mut h = History::new(Editor::new(&list, model, ()).unwrap());
    let parent = cut("pipe", "x", 0.5);
    h.apply(Assistant, "first", &parent).unwrap();
    undo(&mut h, 1);
    h.apply(Assistant, "second", &parent).unwrap();
    h.apply(Person, "keep", &cut("next", "z", 0.5)).unwrap();
    h.apply(Assistant, "child", &cut("x-tail", "y", 0.5))
        .unwrap();
    h.apply(Person, "parent start", &confirm("x-tail", "from_node"))
        .unwrap();
    h.apply(Person, "child start", &confirm("y-tail", "from_node"))
        .unwrap();
    let all = state(&h);
    undo(&mut h, 3);
    h.travel(Person, "release", UndoStep(2)).unwrap();
    redo(&mut h, &[1, 4]);
    refused(&mut h, RedoStep(5), 5, "x-tail.from_node");
    redo(&mut h, &[6]);
    assert!(source(&h, "x-tail", "from_node").pending);
    assert!(!source(&h, "y-tail", "from_node").pending);
    assert_eq!(
        h.model().get("next").unwrap().text("to_node"),
        Some("z-mid")
    );
    undo(&mut h, 2);
    h.travel(Person, "release", UndoStep(1)).unwrap();
    redo(&mut h, &[2, 4, 5, 6]);
    assert_eq!(state(&h), all);
}

#[test]
fn an_opening_entry_is_distinct_from_an_equal_value_reentered_in_a_batch() {
    let list = requests::catalogue();
    let mut start = history(&list);
    start
        .apply(Assistant, "opening", &name("tip", "Outlet"))
        .unwrap();
    let model = Model::open(start.model().stored()).unwrap();
    let mut h = History::new(Editor::new(&list, model, ()).unwrap());
    let batch = json!([
        {"id":"change","operation":"rename_node","arguments":{"target":"tip","values":{"name":"End"}}},
        {"id":"restore","operation":"rename_node","arguments":{"target":"tip","values":{"name":"Outlet"}}}
    ]);
    h.apply(Assistant, "rewrite", &batch.to_string()).unwrap();
    assert_eq!(h.model().stored(), start.model().stored());
    h.travel(Person, "undo", Undo).unwrap();
    h.apply(Person, "check", &confirm("tip", "name")).unwrap();
    refused(&mut h, RedoStep(1), 2, "tip.name");
    let all = state(&h);
    h.travel(Person, "back", Undo).unwrap();
    h.travel(Person, "restore", Redo).unwrap();
    assert_eq!(state(&h), all);
}
