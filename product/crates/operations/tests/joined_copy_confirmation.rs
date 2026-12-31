//! A joined copy uses the existing node without taking ownership of its pending entries.
#[path = "../../model-records/tests/support/cantilever.rs"]
mod beam;
#[path = "support/requests.rs"]
mod requests;
use open_pipe_stress_canonical_json::model::{Author, Author::*, Model, Origin};
use open_pipe_stress_operation_applier::editor::{Catalogue, Editor, History, Travel::*};
use serde_json::{json, Value};
use std::sync::LazyLock;

static OPERATIONS: LazyLock<Catalogue> = LazyLock::new(requests::catalogue);

type Trial = History<'static, ()>;

fn state(h: &Trial) -> (String, Value) {
    (
        h.model().stored().to_owned(),
        json!(h.steps().collect::<Vec<_>>()),
    )
}

fn pending(h: &Trial, id: &str, field: &str) -> bool {
    h.model().get(id).unwrap().fields[field]
        .entered
        .as_ref()
        .unwrap()
        .source
        .pending
}

fn joined(copier: Author, target: &str, checked: &str, field: &str) -> Trial {
    let mut data = beam::geometry(beam::properties());
    if target == "tip" && field == "y" {
        let root = beam::get(&mut data, "root");
        beam::q(root, "y", 1., "in");
        let source = &mut root
            .fields
            .get_mut("y")
            .unwrap()
            .entered
            .as_mut()
            .unwrap()
            .source;
        source.author = Assistant;
        source.origin = Origin::EnteredByAssistant {};
        source.pending = true;
    }
    let model = Model::from_records(data).unwrap();
    let mut h = History::new(Editor::new(&OPERATIONS, model, ()).unwrap());
    let edit = if field == "name" {
        json!({"id":"label","operation":"rename_support","arguments":{"target":"anchor","values":{"name":"Base"}}})
    } else {
        json!({"id":"position","operation":"set_field","arguments":{"target":target,"record":"node",
            "values":{"y":{"value":1,"unit":"in"}}}})
    };
    let edit = edit.to_string();
    h.apply(Assistant, "A", &edit).unwrap();
    let first = h.model().clone();
    h.travel(Person, "undo A", UndoStep(1)).unwrap();
    h.apply(Assistant, "B", &edit).unwrap();
    let before = h.model().clone();
    assert_eq!(first.stored(), before.stored());
    let x = if target == "tip" { 2 } else { 0 };
    let copy = json!({"id":"joined","operation":"transform_pipe_run","arguments":{
        "target":"pipe", "run":{
            "mode":"copy","pipes":["pipe"],
            "identities":{"pipe":"pipe-copy","root":target,"tip":"next"},
            "join":{"source":"root","target":target},
            "transform":{"kind":"translate","translation":{"x":x,"y":0,"z":0,"unit":"m"}}
        }
    }})
    .to_string();
    let preview = h.check(copier, "copy", &copy).unwrap();
    assert_eq!(h.apply(copier, "copy", &copy).unwrap(), preview);
    assert_eq!(h.model().get(target), before.get(target));
    let pipe = h.model().get("pipe-copy").unwrap();
    assert_eq!(pipe.text("from_node"), Some(target));
    assert_eq!(pipe.text("to_node"), Some("next"));
    assert_eq!(
        h.model().get("pipe-copy:anchor").unwrap().text("node"),
        Some(target)
    );
    assert!(pending(&h, checked, field));
    let confirm = json!({"id":"review","operation":"confirm_value","arguments":{"target":checked,"field":field}});
    h.apply(Person, "check", &confirm.to_string()).unwrap();
    assert!(!pending(&h, checked, field));
    h
}

fn require_original_entry(mut h: Trial, id: &str, field: &str) {
    let confirmed = state(&h);
    for step in [4, 3, 2] {
        h.travel(Person, "undo", UndoStep(step)).unwrap();
    }
    for step in [1, 3] {
        h.travel(Person, "restore", RedoStep(step)).unwrap();
    }
    let mut resumed = h.clone();
    let unchanged = state(&resumed);
    let reason = resumed
        .travel(Person, "wrong entry", RedoStep(4))
        .unwrap_err();
    assert!(
        reason.contains("Step 4") && reason.contains(&format!("{id}.{field}")),
        "{reason}"
    );
    assert_eq!(state(&resumed), unchanged);
    assert!(pending(&resumed, id, field));
    for step in [3, 1] {
        resumed.travel(Person, "undo", UndoStep(step)).unwrap();
    }
    for step in [2, 3, 4] {
        resumed.travel(Person, "restore", RedoStep(step)).unwrap();
    }
    assert_eq!(state(&resumed), confirmed);
}

#[test]
fn a_join_cannot_transfer_confirmation_to_an_equal_pending_entry() {
    for copier in requests::AUTHORS {
        for target in ["tip", "root"] {
            require_original_entry(joined(copier, target, target, "y"), target, "y");
        }
    }
}

#[test]
fn the_copy_and_the_confirmation_of_its_existing_target_are_independent() {
    for target in ["tip", "root"] {
        for copier in requests::AUTHORS {
            let h = joined(copier, target, target, "y");
            let confirmed = state(&h);
            let mut resumed = h.clone();
            resumed.travel(Person, "remove copy", UndoStep(3)).unwrap();
            assert!(resumed.model().get("pipe-copy").is_none());
            assert_eq!(resumed.model().get(target), h.model().get(target));
            assert!(resumed.steps().last().unwrap().applied);
            resumed.travel(Person, "restore copy", RedoStep(3)).unwrap();
            assert_eq!(state(&resumed), confirmed);
            assert_eq!(
                resumed.travel(Person, "unconfirm", Undo).unwrap().steps,
                [4]
            );
            assert!(pending(&resumed, target, "y"));
            assert_eq!(
                resumed.travel(Person, "reconfirm", Redo).unwrap().steps,
                [4]
            );
            assert_eq!(state(&resumed), confirmed);
        }
    }
}

#[test]
fn the_new_node_and_automatically_allocated_support_still_inherit_their_entries() {
    for (id, field) in [("next", "y"), ("pipe-copy:anchor", "name")] {
        for copier in requests::AUTHORS {
            require_original_entry(joined(copier, "tip", id, field), id, field);
        }
    }
}
