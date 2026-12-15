#[path = "support/editor.rs"]
mod fixture;
use fixture::document;
use open_pipe_stress_canonical_json::model::{Author, Datum, Model, Origin};
use open_pipe_stress_operation_applier::editor::{Catalogue, Editor};
use serde_json::{json, Value};
use std::path::Path;

const BOTH: [Author; 2] = [Author::Person, Author::Assistant];

fn catalogue() -> Catalogue {
    Catalogue::discover(
        Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("declarations")
            .as_path(),
    )
    .unwrap()
}

fn call(operation: &str, arguments: Value) -> Value {
    json!({"id":operation,"operation":operation,"arguments":arguments})
}

fn apply(editor: &mut Editor<()>, who: Author, input: Value) -> Value {
    let before = editor.model().stored().to_owned();
    let text = input.to_string();
    let checked = editor.check(who, "request.one", &text).unwrap();
    assert_eq!(editor.model().stored(), before);
    let changes = editor.apply(who, "request.one", &text).unwrap();
    assert_eq!(changes, checked);
    assert_eq!(changes.len(), input.as_array().map_or(1, Vec::len));
    for (i, change) in changes.iter().enumerate() {
        let step = if input.is_array() { &input[i] } else { &input };
        assert_eq!(change.author, who);
        assert_eq!(change.request, "request.one");
        assert_eq!(step["id"], change.id);
        assert_eq!(step["operation"], change.operation);
        assert_eq!(step["arguments"]["target"], change.target);
        let row = editor.model().get(&change.target).unwrap();
        for (key, value) in &change.entries {
            assert_eq!(row.fields[key].entered.as_ref().unwrap(), value);
        }
    }
    let reopened = Model::open(editor.model().stored()).unwrap();
    assert_eq!(reopened.records(), editor.model().records());
    assert_eq!(reopened.state_id(), editor.model().state_id());
    let output = serde_json::to_value(changes).unwrap();
    for item in output.as_array().unwrap() {
        let keys: Vec<_> = item
            .as_object()
            .unwrap()
            .keys()
            .map(String::as_str)
            .collect();
        assert_eq!(
            keys,
            ["author", "entries", "id", "operation", "request", "target"]
        );
    }
    output
}

#[test]
fn both_actors_reach_each_example_with_the_requested_values() {
    let catalogue = catalogue();
    let names: Vec<_> = catalogue.operations().map(|d| d.name.as_str()).collect();
    assert_eq!(
        names,
        [
            "confirm_value",
            "remove_source_note",
            "rename_line",
            "rename_node",
            "rename_support",
            "set_source_note"
        ]
    );
    for definition in catalogue.operations() {
        let example = serde_json::to_value(&definition.example).unwrap();
        for who in BOTH {
            let original = document();
            let mut editor = Editor::new(&catalogue, original.clone(), ()).unwrap();
            let receipt = apply(&mut editor, who, call(&definition.name, example.clone()));
            let model = editor.model();
            let target = example["target"].as_str().unwrap();
            let record = model.get(target).unwrap();
            for row in &original.records().records {
                let now = model.get(&row.id).unwrap();
                assert_eq!(now.id, row.id);
                assert_eq!(now.source, row.source);
                assert_eq!(now.kept, row.kept);
                if row.id != target {
                    assert_eq!(now, row);
                }
            }
            assert_eq!(model.get("support").unwrap().text("node"), Some("node"));
            assert_eq!(model.get("pipe").unwrap().text("from_node"), Some("node"));
            assert_eq!(model.get("pipe").unwrap().text("line"), Some("line"));
            let x = &model.get("node").unwrap().fields["x"]
                .entered
                .as_ref()
                .unwrap()
                .source;
            assert_eq!(x.author, Author::Assistant);
            assert_eq!(x.origin, Origin::EnteredByAssistant {});
            assert_eq!(
                x.pending,
                !(who == Author::Person && definition.name == "confirm_value")
            );
            match definition.name.as_str() {
                "set_source_note" => {
                    assert_eq!(x.note.as_deref(), Some("Measured in the test layout"))
                }
                "remove_source_note" => assert!(x.note.is_none()),
                "confirm_value" => {
                    if who == Author::Person {
                        let confirm = x.confirmation.as_ref().unwrap();
                        assert_eq!(confirm.by, Author::Person);
                        assert_eq!(confirm.change, "confirm_value");
                    } else {
                        assert_eq!(model.stored(), original.stored());
                    }
                }
                _ => {
                    assert_eq!(x.note.as_deref(), Some("First survey"));
                    assert_eq!(receipt[0]["entries"].as_object().unwrap().len(), 3);
                    for (key, value) in example["values"].as_object().unwrap() {
                        let entry = record.fields[key].entered.as_ref().unwrap();
                        assert_eq!(serde_json::to_value(&entry.value).unwrap(), *value);
                        assert_eq!(entry.source.author, who);
                        assert_eq!(entry.source.pending, who == Author::Assistant);
                        assert_eq!(
                            entry.source.origin,
                            match who {
                                Author::Person => Origin::Entered {},
                                Author::Assistant => Origin::EnteredByAssistant {},
                            }
                        );
                    }
                }
            }
        }
    }
}

#[test]
fn independent_notes_and_matching_label_edits_do_not_confirm_an_entry() {
    let definitions = catalogue();
    let mut editor = Editor::new(&definitions, document(), ()).unwrap();
    let note = |field: &str, text: &str| {
        call(
            "set_source_note",
            json!({"target":"node","field":field,"note":text}),
        )
    };
    let mut second = note("y", "second reading");
    second["id"] = json!("note-y");
    apply(
        &mut editor,
        Author::Person,
        json!([note("x", "first reading"), second]),
    );
    for (f, text) in [("x", "first reading"), ("y", "second reading")] {
        let entry = editor.model().get("node").unwrap().fields[f]
            .entered
            .as_ref()
            .unwrap();
        assert_eq!(entry.source.note.as_deref(), Some(text));
        assert!(entry.source.pending);
        assert_eq!(entry.source.author, Author::Assistant);
    }
    let label = |name: &str| {
        call(
            "rename_node",
            json!({"target":"node","values":{"name":name}}),
        )
    };
    for (author, name, pending) in [
        (Author::Assistant, "First", true),
        (Author::Assistant, "Second", true),
        (Author::Person, "Second", true),
        (Author::Person, "Changed", false),
    ] {
        apply(&mut editor, author, label(name));
        let node = editor.model().get("node").unwrap();
        assert_eq!(node.text("name"), Some(name));
        let written = node.fields["name"].entered.as_ref().unwrap();
        assert_eq!(written.source.pending, pending);
        assert_eq!(
            written.source.author,
            if pending {
                Author::Assistant
            } else {
                Author::Person
            }
        );
        assert_eq!(
            node.fields["number"].offered,
            Some(Datum::Text("23".into()))
        );
        assert!(node.fields["number"].entered.is_none());
    }
    let action = call("confirm_value", json!({"target":"node","field":"name"}));
    apply(&mut editor, Author::Person, action);
    assert!(editor.model().get("node").unwrap().fields["name"]
        .entered
        .as_ref()
        .unwrap()
        .source
        .confirmation
        .is_none());
}

#[test]
fn every_refusal_keeps_the_open_document() {
    let definitions = catalogue();
    let good = call(
        "rename_line",
        json!({"target":"line","values":{"name":"should roll back"}}),
    );
    let mut no_id = good.clone();
    no_id["id"] = json!(" ");
    let mut forged = good.clone();
    forged["author"] = json!("person");
    let mut approval = good.clone();
    approval["requires_user_acceptance"] = json!(true);
    let mut replaced = good.clone();
    replaced["model"] = json!({});
    let bad = call(
        "rename_node",
        json!({"target":"node","values":{"name":" "}}),
    );
    let mut rescue = call(
        "rename_node",
        json!({"target":"node","values":{"name":"later repair"}}),
    );
    rescue["id"] = json!("later");
    for who in BOTH {
        let mut editor = Editor::new(&definitions, document(), ()).unwrap();
        let snapshot = editor.model().stored().to_owned();
        let samples = [
            no_id.clone(),
            forged.clone(),
            approval.clone(),
            replaced.clone(),
            json!([]),
            json!([good, good]),
            json!([good, bad]),
            json!([bad, rescue]),
            call(
                "rename_support",
                json!({"target":"line","values":{"name":"different kind"}}),
            ),
            call(
                "rename_support",
                json!({"target":"missing","values":{"name":"No match"}}),
            ),
            call("rename_support", json!({"target":"support","values":{}})),
            call(
                "rename_support",
                json!({"target":"support","values":{"kept":["new"]}}),
            ),
            call(
                "set_source_note",
                json!({"target":"node","field":"number","note":"no entered value"}),
            ),
            call(
                "set_source_note",
                json!({"target":"node","field":"x","note":"  "}),
            ),
            call("remove_source_note", json!({"target":" ","field":"x"})),
            call("confirm_value", json!({"target":"line","field":"kept"})),
            call("rename_node", json!({"target":"node","field":"x"})),
        ];
        for v in samples {
            let s = v.to_string();
            let error = editor.check(who, "refuse", &s).unwrap_err();
            assert_eq!(editor.apply(who, "refuse", &s).unwrap_err(), error);
            assert_eq!(editor.model().stored(), snapshot);
        }
        for d in definitions.operations() {
            let mut attempt = call(&d.name, serde_json::to_value(&d.example).unwrap());
            attempt["arguments"]["kept"] = json!([]);
            attempt["id"] = json!("attempt");
            assert!(editor.apply(who, "refuse", &attempt.to_string()).is_err());
            assert!(editor
                .apply(who, "refuse", &json!([good, attempt]).to_string())
                .is_err());
            assert_eq!(editor.model().stored(), snapshot);
        }
        assert!(editor.apply(who, " ", &good.to_string()).is_err());
        for text in ["{", r#"{"id":"twice","id":"other"}"#, "null"] {
            assert!(editor.apply(who, "refuse", text).is_err());
        }
        assert_eq!(editor.model().stored(), snapshot);
    }
}
