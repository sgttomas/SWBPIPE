//! A reopened sum or envelope can be labeled before it is ready to form.
#[path = "support/editor.rs"]
mod fixture;
#[path = "support/requests.rs"]
mod requests;

use open_pipe_stress_canonical_json::model::{Author, Model, Origin};
use open_pipe_stress_operation_applier::editor::{Editor, History, Travel};
use requests::*;
use serde_json::{json, Value};

fn draft() -> Model {
    let mut doc = json!(fixture::document().records());
    let source = doc["project"]["source"].clone();
    let rows = doc["records"].as_array_mut().unwrap();
    let sum = rows.iter_mut().find(|row| row["id"] == "total").unwrap();
    sum["fields"].as_object_mut().unwrap().remove("method");
    rows.push(json!({"id":"limits","kind":"envelope","fields":{},"source":source}));
    for row in rows
        .iter_mut()
        .filter(|r| r["id"] == "total" || r["id"] == "limits")
    {
        row["fields"]["number"] = json!({"entered":{"value":"007","source":{
            "author":"assistant","origin":{"kind":"entered_by_assistant"},
            "pending":true,"note":"Schedule"}}});
    }
    let model = Model::open(&doc.to_string()).unwrap();
    Model::open(model.stored()).unwrap()
}

fn edit(record: &str, target: &str, values: Value) -> Value {
    json!({"id":target,"operation":"set_field","arguments":{"record":record,"target":target,"values":values}})
}

const DRAFTS: [(&str, &str, &str); 2] = [
    ("combination", "total", "method"),
    ("envelope", "limits", "operands"),
];

#[test]
fn labels_leave_the_unanswered_input_and_other_entries_alone() {
    let list = catalogue();
    let opened = draft();
    for actor in AUTHORS {
        for (kind, id, missing) in DRAFTS {
            for (field, value) in [
                ("name", json!("Rain")),
                ("tags", json!(["east"])),
                ("notes", json!("Review")),
            ] {
                let mut h = History::new(Editor::new(&list, opened.clone(), ()).unwrap());
                let wire = edit(kind, id, json!({(field):value})).to_string();
                let preview = h.check(actor, "label", &wire).unwrap();
                assert_eq!(h.model().stored(), opened.stored());
                assert_eq!(h.steps().count(), 0);
                let receipt = h.apply(actor, "label", &wire).unwrap();
                assert_eq!(receipt, preview);
                assert_eq!(receipt.len(), 1);
                assert_eq!(receipt[0].request, "label");
                assert_eq!(receipt[0].author, actor);
                let row = h.model().get(id).unwrap();
                assert!(!row.fields.contains_key(missing));
                assert_eq!(
                    row.fields["number"],
                    opened.get(id).unwrap().fields["number"]
                );
                let entry = row.fields[field].entered.as_ref().unwrap();
                assert_eq!(json!(entry.value), value);
                assert_eq!(entry.source.author, actor);
                assert_eq!(entry.source.pending, actor == Author::Assistant);
                assert_eq!(
                    entry.source.origin,
                    match actor {
                        Author::Person => Origin::Entered {},
                        Author::Assistant => Origin::EnteredByAssistant {},
                    }
                );
                assert_eq!(entry.source.note, None);
                let after = h.model().stored().to_owned();
                h.travel(actor, "back", Travel::Undo).unwrap();
                assert_eq!(h.model().stored(), opened.stored());
                h.travel(actor, "again", Travel::Redo).unwrap();
                assert_eq!(h.model().stored(), after);
                let mut editor = Editor::new(&list, Model::open(&after).unwrap(), ()).unwrap();
                let mut remove = edit(kind, id, json!({}));
                remove["arguments"]["remove"] = json!([field]);
                apply(&mut editor, actor, &remove);
                assert_eq!(editor.model().stored(), opened.stored());
            }
        }
    }
}

#[test]
fn creation_and_edits_beyond_labels_still_require_the_engineering_inputs() {
    let list = catalogue();
    for actor in AUTHORS {
        let mut editor = Editor::new(&list, draft(), ()).unwrap();
        let first = edit("combination", "total", json!({"name":"Rain"}));
        for bad in [
            create("create_combination", "new-sum", 0, json!({"name":"Sum"})),
            create("create_envelope", "new-limits", 0, json!({"name":"Limits"})),
            edit("envelope", "limits", json!({"name":"New","operands":[]})),
            edit(
                "envelope",
                "limits",
                json!({"notes":"New","operands":["pipe"]}),
            ),
            edit("envelope", "limits", json!({"operands":["absent"]})),
            edit(
                "envelope",
                "limits",
                json!({"name":"New","category":"Rain"}),
            ),
            edit("envelope", "limits", json!({"tags":"east"})),
            edit(
                "envelope",
                "limits",
                json!({"notes":"New","source":"claim"}),
            ),
        ] {
            reject(&mut editor, actor, &bad);
            reject(&mut editor, actor, &json!([first, bad]));
        }
        reject(
            &mut editor,
            actor,
            &edit(
                "combination",
                "total",
                json!({"name":"New","category":"Rain"}),
            ),
        );
        apply(
            &mut editor,
            actor,
            &json!([
                edit(
                    "combination",
                    "total",
                    json!({"name":"Rain","method":"absolute"})
                ),
                edit(
                    "envelope",
                    "limits",
                    json!({"name":"Limits","operands":["total"]})
                )
            ]),
        );
        for (kind, id, required) in DRAFTS {
            let mut remove = edit(kind, id, json!({"notes":"New"}));
            remove["arguments"]["remove"] = json!([required]);
            reject(&mut editor, actor, &remove);
        }
    }
}
