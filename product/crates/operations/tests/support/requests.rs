//! Exercise the public wire boundary. Compare preview, receipt and reopened state.
use open_pipe_stress_canonical_json::model::{Author, Model};
use open_pipe_stress_operation_applier::editor::{Catalogue, Change, Editor};
use serde_json::{json, Value};
use std::path::Path;

pub const AUTHORS: [Author; 2] = [Author::Person, Author::Assistant];

pub fn catalogue() -> Catalogue {
    Catalogue::discover(&Path::new(env!("CARGO_MANIFEST_DIR")).join("declarations")).unwrap()
}

pub fn call(name: &str, target: &str) -> Value {
    json!({"id":target,"operation":name,"arguments":{"target":target}})
}

pub fn create(name: &str, target: &str, position: usize, values: Value) -> Value {
    let mut input = call(name, target);
    input["arguments"]["position"] = json!(position);
    input["arguments"]["values"] = values;
    input
}

pub fn apply(editor: &mut Editor<()>, author: Author, calls: &Value) -> Vec<Change> {
    let changes = apply_wire(editor, author, &calls.to_string());
    assert_eq!(changes.len(), calls.as_array().map_or(1, Vec::len));
    changes
}

pub fn apply_wire(editor: &mut Editor<()>, author: Author, wire: &str) -> Vec<Change> {
    let before = editor.model().stored().to_owned();
    let expected = editor.check(author, "one", wire).unwrap();
    assert_eq!(editor.model().stored(), before);
    let receipt = editor.apply(author, "one", wire).unwrap();
    assert_eq!(
        serde_json::to_vec(&receipt).unwrap(),
        serde_json::to_vec(&expected).unwrap()
    );
    for change in &receipt {
        assert_eq!(change.author, author);
        assert_eq!(change.request, "one");
        assert!(!change.records.is_empty());
    }
    let reopened = Model::open(editor.model().stored()).unwrap();
    assert_eq!(reopened.stored(), editor.model().stored());
    assert_eq!(reopened.state_id(), editor.model().state_id());
    receipt
}

pub fn reject(editor: &mut Editor<()>, author: Author, calls: &Value) -> String {
    let wire = calls.to_string();
    let before = editor.model().stored().to_owned();
    let reason = editor.check(author, "bad", &wire).expect_err(&wire);
    assert_eq!(editor.apply(author, "bad", &wire).unwrap_err(), reason);
    assert_eq!(editor.model().stored(), before);
    reason
}
