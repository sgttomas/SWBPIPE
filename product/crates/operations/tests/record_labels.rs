//! Ordinary labels on existing records use the same identities as their references.
#[path = "support/editor.rs"]
mod fixture;
#[path = "support/requests.rs"]
mod requests;

use open_pipe_stress_canonical_json::model::{Author, Model};
use open_pipe_stress_operation_applier::editor::{Action, Editor, History, Travel};
use requests::*;
use serde_json::{json, Value};

fn edit(kind: &str, id: &str, values: Value) -> Value {
    json!({"id":"label","operation":"edit_record_labels",
        "arguments":{"target":id,"record":kind,"values":values}})
}

#[test]
fn a_named_point_load_can_be_renamed_without_changing_its_case_or_force() {
    let list = catalogue();
    for actor in AUTHORS {
        let mut editor = Editor::new(&list, fixture::document(), ()).unwrap();
        let mut add = create(
            "create_primitive_load",
            "pull",
            0,
            json!({
                "node":"end","axes":"model","name":"Initial","force_y":{"value":1,"unit":"kN"}
            }),
        );
        add["arguments"]["case"] = json!("case");
        apply(&mut editor, actor, &add);
        let before = editor.model().clone();
        assert_eq!(before.get("pull").unwrap().text("name"), Some("Initial"));
        let rename = edit("point_load", "pull", json!({"name":"Outlet"}));
        apply(&mut editor, actor, &rename);
        let row = editor.model().get("pull").unwrap();
        assert_eq!(row.text("name"), Some("Outlet"));
        assert_eq!(
            row.fields["force_y"],
            before.get("pull").unwrap().fields["force_y"]
        );
        assert_eq!(editor.model().get("case"), before.get("case"));
    }
}

const COMPONENTS: [&str; 4] = ["cap", "instrument", "olet", "unclassified"];
const LOADS: [&str; 8] = [
    "point_load",
    "occasional_load",
    "distributed_load",
    "imposed_motion",
    "temperature_load",
    "weight_load",
    "wind_load",
    "seismic_load",
];

fn targets() -> impl Iterator<Item = (&'static str, &'static [&'static str])> {
    const COMPONENT_FIELDS: &[&str] = &["name", "number", "tags", "notes"];
    const LOAD_FIELDS: &[&str] = &["name", "tags", "notes"];
    COMPONENTS
        .into_iter()
        .map(|kind| (kind, COMPONENT_FIELDS))
        .chain(LOADS.into_iter().map(|kind| (kind, LOAD_FIELDS)))
        .chain(["case", "combination", "envelope"].map(|kind| (kind, &["number"][..])))
        .chain([("project", &["name"][..])])
}

fn target<'a>(data: &'a mut Value, kind: &str) -> &'a mut Value {
    if kind == "project" {
        &mut data["project"]
    } else {
        data["records"]
            .as_array_mut()
            .unwrap()
            .iter_mut()
            .find(|row| row["kind"] == kind)
            .unwrap()
    }
}

// Why: Distinct notes on pending values expose accidental confirmation or source changes.
fn labeled(kind: &str, fields: &[&str]) -> (Model, String) {
    let model = fixture::document();
    let mut data = json!(model.records());
    data["project"]["id"] = json!("job-7");
    let person = &model.records().project.source;
    let rows = data["records"].as_array_mut().unwrap();
    if kind != "project" && !rows.iter().any(|row| row["kind"] == kind) {
        let mut row = json!({"id":"part-7","kind":kind,"source":person,"fields":{}});
        if COMPONENTS.contains(&kind) {
            row["kept"] = json!(model.get("pipe").unwrap().kept);
            row["kept"][0]["id"] = json!("raw-part");
            row["fields"]["from_node"] = json!({"entered":{"source":person,"value":"end"}});
        }
        if kind == "envelope" {
            row["fields"]["operands"] =
                json!({"entered":{"source":person,"value":["case","total"]}});
        }
        rows.push(row);
    }
    let row = target(&mut data, kind);
    for &key in fields {
        let value = if key == "tags" {
            json!(["previous"])
        } else {
            json!("previous")
        };
        row["fields"][key] = json!({"entered":{"value":value,"source":{
            "author":"assistant","origin":{"kind":"entered_by_assistant"},
            "pending":true,"note":format!("Survey of {key}")}}});
    }
    let id = row["id"].as_str().unwrap().to_owned();
    (Model::open(&data.to_string()).unwrap(), id)
}

#[test]
fn only_the_missing_label_fields_are_offered() {
    let list = catalogue();
    let op = list.operation("edit_record_labels").unwrap();
    let Action::Modify {
        records,
        default_record,
    } = &op.effect
    else {
        panic!("Expected a field edit")
    };
    assert!(default_record.is_none());
    assert_eq!(records.len(), targets().count());
    for (kind, fields) in targets() {
        assert_eq!(records[kind].len(), fields.len());
        assert!(records[kind]
            .iter()
            .all(|key| fields.contains(&key.as_str())));
    }
}

#[test]
fn each_label_changes_only_its_own_entry_and_round_trips_through_history() {
    let list = catalogue();
    let values = json!({"number":"007","name":"North rack","tags":["east","02"],"notes":"Review"});
    for (kind, fields) in targets() {
        let (start, id) = labeled(kind, fields);
        for actor in AUTHORS {
            let source = match actor {
                Author::Person => {
                    json!({"author":"person","origin":{"kind":"entered"},"pending":false})
                }
                Author::Assistant => {
                    json!({"author":"assistant","origin":{"kind":"entered_by_assistant"},"pending":true})
                }
            };
            for &key in fields {
                let mut history = History::new(Editor::new(&list, start.clone(), ()).unwrap());
                let wire = edit(kind, &id, json!({(key):values[key]})).to_string();
                let preview = history.check(actor, "rename", &wire).unwrap();
                assert_eq!(history.model().stored(), start.stored());
                assert_eq!(history.steps().count(), 0);
                let changes = history.apply(actor, "rename", &wire).unwrap();
                assert_eq!(changes, preview);
                let [change] = changes.as_slice() else {
                    panic!("Expected one change")
                };
                assert_eq!(change.author, actor);
                assert_eq!(change.request, "rename");
                assert_eq!(change.target, id);
                assert_eq!(change.records.len(), 1);
                let entry = json!({"value":values[key],"source":source});
                assert_eq!(json!(change.entries), json!({(key):entry}));
                let mut expected = json!(start.records());
                target(&mut expected, kind)["fields"][key]["entered"] = entry;
                let after = Model::open(&expected.to_string()).unwrap();
                assert_eq!(history.model().stored(), after.stored(), "{kind}.{key}");
                history.travel(actor, "back", Travel::Undo).unwrap();
                assert_eq!(history.model().stored(), start.stored());
                let redo = history.travel(actor, "again", Travel::Redo).unwrap();
                assert_eq!(redo.changes, changes);
                assert_eq!(history.model().stored(), after.stored());
            }
        }
    }
}

#[test]
fn removal_is_explicit_and_reentering_a_pending_label_keeps_its_source() {
    let list = catalogue();
    let (start, id) = labeled("cap", &["name", "notes", "tags"]);
    for actor in AUTHORS {
        let mut editor = Editor::new(&list, start.clone(), ()).unwrap();
        let mut change = edit("cap", &id, json!({"name":"previous","notes":"West"}));
        change["arguments"]["remove"] = json!(["tags"]);
        apply(&mut editor, actor, &change);
        let row = editor.model().get(&id).unwrap();
        assert_eq!(row.fields["name"], start.get(&id).unwrap().fields["name"]);
        assert_eq!(row.text("notes"), Some("West"));
        assert!(!row.fields.contains_key("tags"));
        assert_eq!(row.kept, start.get(&id).unwrap().kept);
    }
}

#[test]
fn malformed_or_out_of_scope_labels_refuse_the_whole_batch_for_both_actors() {
    let list = catalogue();
    let (start, id) = labeled("instrument", &["name"]);
    for actor in AUTHORS {
        let mut editor = Editor::new(&list, start.clone(), ()).unwrap();
        let mut first = edit("point_load", "load", json!({"name":"Outlet"}));
        first["id"] = json!("first");
        let mut missing = edit("instrument", &id, json!({"name":"West"}));
        missing["arguments"]
            .as_object_mut()
            .unwrap()
            .remove("record");
        let remove = |field| {
            let mut op = edit("instrument", &id, json!({"name":"West"}));
            op["arguments"]["remove"] = json!([field]);
            op
        };
        for bad in [
            missing,
            edit("instrument", "previous", json!({"name":"West"})),
            edit("cap", &id, json!({"name":"West"})),
            edit("instrument", &id, json!({"notes":"West","kept":[]})),
            edit("instrument", &id, json!({"source_type":"Other"})),
            edit(
                "instrument",
                &id,
                json!({"name":"West","source":{"note":"Claim"}}),
            ),
            edit("instrument", &id, json!({"tags":"West"})),
            edit("instrument", &id, json!({"id":"West"})),
            edit(
                "point_load",
                "load",
                json!({"force_y":{"value":3,"unit":"kN"}}),
            ),
            edit("case", "case", json!({"name":"West"})),
            edit("project", "job-7", json!({"up":"+X"})),
            edit("project", "project", json!({"name":"West"})),
            edit("node", "node", json!({"name":"West"})),
            remove("name"),
            remove("kept"),
            remove("from_node"),
        ] {
            reject(&mut editor, actor, &bad);
            reject(&mut editor, actor, &json!([first, bad]));
        }
    }
}
