//! Nested run data and resolved record identities survive as one named step.
use super::super::{
    Arguments, Call, Catalogue, Datum, Editor, Expansion, ExpansionInput, Model, Range, Selection,
    Values,
};
use super::{fixture, installed_with, AUTHORS};
use crate::editor::{History, Travel};
use open_pipe_stress_canonical_json::model::Quantity;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};

#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
struct Reading {
    at: String,
    height: Quantity,
}

#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
struct Readings {
    range: Vec<String>,
    readings: Vec<Reading>,
}

fn readings(list: &Catalogue, _: &Model, input: ExpansionInput<'_>) -> Result<Expansion, String> {
    let Readings { range, readings } = input.decode()?;
    if range.len() != readings.len() || range.first().map(String::as_str) != Some(input.target) {
        return Err("Bad readings".into());
    }
    let mut calls = Vec::new();
    let mut selection = Vec::new();
    for (id, reading) in range.into_iter().zip(readings) {
        if id != reading.at {
            return Err("Reading out of order".into());
        }
        selection.push(Selection::Record { record: id.clone() });
        calls.push(Call {
            id: format!("{}-{}", input.id, id),
            operation: list.operation("set_field")?.name.clone(),
            arguments: Arguments::Modify {
                target: id,
                record: Some("node".into()),
                remove: None,
                values: Values::from([("z".into(), Datum::Quantity(reading.height))]),
            },
        });
    }
    Ok(Expansion {
        retain: &["readings"],
        calls,
        selection,
    })
}

#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
struct Tags {
    range: Range,
    tags: Vec<String>,
}

fn mark(list: &Catalogue, model: &Model, input: ExpansionInput<'_>) -> Result<Expansion, String> {
    let Tags { range, tags } = input.decode()?;
    let ids = match range {
        Range::Records(ids) => ids,
        Range::ByAttribute { kept } => model
            .records()
            .records
            .iter()
            .filter(|r| {
                r.kept
                    .iter()
                    .any(|k| k.key == kept.name && k.bytes == kept.text.as_bytes())
            })
            .map(|r| r.id.clone())
            .collect(),
    };
    let mut calls = Vec::new();
    let mut selection = Vec::new();
    for id in ids {
        let op = match model.get(&id).map(|r| r.kind.as_str()) {
            Some("line") => list.operation("rename_line")?,
            Some("support") => list.operation("rename_support")?,
            _ => return Err("Invalid trial recipient".into()),
        };
        selection.push(Selection::Record { record: id.clone() });
        calls.push(Call {
            id: format!("{}-{}", input.id, id),
            operation: op.name.clone(),
            arguments: Arguments::Enter {
                target: id,
                values: Values::from([("tags".into(), Datum::List(tags.clone()))]),
            },
        });
    }
    Ok(Expansion {
        retain: &["tags"],
        calls,
        selection,
    })
}

fn list() -> Catalogue {
    let heights = json!({"name":"sample_heights","description":"Apply the given surveyed heights in order.",
    "effect":{"action":"expand","fields":["range","readings"]},
    "example":{"target":"node","run":{"range":["node","end"],"readings":[
        {"at":"node","height":{"value":1.25,"unit":"in"}},
        {"at":"end","height":{"value":32,"unit":"mm"}}
    ]}}});
    let tags = json!({"name":"sample_mark","description":"Mark records bearing the exact survey note.",
        "effect":{"action":"expand","fields":["range","tags"]},
        "example":{"target":"line","run":{"range":["support","line"],"tags":["east"]}}});
    installed_with(&[
        ("sample_heights", heights.to_string(), readings),
        ("sample_mark", tags.to_string(), mark),
    ])
    .unwrap()
}

fn model() -> Model {
    let mut doc: Value = serde_json::from_str(fixture::document().stored()).unwrap();
    for row in doc["records"].as_array_mut().unwrap() {
        if !matches!(row["id"].as_str(), Some("line" | "support")) {
            continue;
        }
        if let Some(kept) = row["kept"].as_array_mut() {
            for entry in kept {
                entry["bytes"] = json!(b"07 ");
                entry["key"] = json!("TAG");
            }
        }
    }
    Model::open(&doc.to_string()).unwrap()
}

fn wire(name: &str, args: Value) -> Value {
    json!({"id":"read","operation":name,"arguments":args})
}

#[test]
fn malformed_inputs_do_not_enter() {
    let list = list();
    let tags = "sample_mark";
    let read = "sample_heights";
    let classic = &list.operation("transform_pipe_run").unwrap().name;
    let args = |name: &str| json!(list.operation(name).unwrap().example);
    let mut trials = vec![
        wire(tags, args(classic)),
        wire(classic, args(tags)),
        wire(classic, args(read)),
        wire(read, args(tags)),
        wire(tags, json!({"target":"line","values":args(tags)["run"]})),
        wire(
            tags,
            json!({"target":"line","run":args(tags)["run"],"values":{}}),
        ),
        wire(
            tags,
            json!({"target":"line","run":args(tags)["run"].to_string()}),
        ),
        wire(tags, json!({"target":"line","run":{},"extra":"value"})),
    ];
    for range in [
        json!({"kept":{"name":"TAG","text":"07 ","other":"forged"}}),
        json!({"kept":["TAG","07 "]}),
        json!([]),
        json!(["line", "line"]),
        json!(["missing"]),
        json!("line"),
        json!({"kept":{"name":"TAG","text":"07"}}),
    ] {
        let mut a = args(tags);
        a["run"]["range"] = range;
        trials.push(wire(tags, a));
    }
    for val in [
        json!(["node",{"value":1.25,"unit":"in"}]),
        json!({"at":"node","height":[1.25,"in"]}),
        json!({"at":"node","height":"1.25 in"}),
        json!({"at":"end","height":{"value":1.25,"unit":"in"}}),
    ] {
        let mut a = args(read);
        a["run"]["readings"][0] = val;
        trials.push(wire(read, a));
    }

    for actor in AUTHORS {
        for trial in &trials {
            let mut h = History::new(Editor::new(&list, model(), ()).unwrap());
            let before = h.model().stored().to_owned();
            let preview = h.check(actor, "invalid", &trial.to_string());
            let outcome = h.apply(actor, "invalid", &trial.to_string());
            assert!(preview.is_err() && outcome.is_err(), "{trial}");
            assert_eq!(preview.unwrap_err(), outcome.unwrap_err());
            assert_eq!(before, h.model().stored());
            assert_eq!(h.steps().count(), 0);
        }
    }
}

#[test]
fn kept_selection_is_replaced_by_the_ordered_ids_before_history_and_redo() {
    let list = list();
    for actor in AUTHORS {
        let opening = model();
        let mut h = History::new(Editor::new(&list, opening.clone(), ()).unwrap());
        let delete = json!({"id":"omit","operation":"delete_line","arguments":{"target":"line"}});
        h.apply(actor, "earlier", &delete.to_string()).unwrap();
        let args = json!({"target":"support","run":{"range":{"kept":{"name":"TAG","text":"07 "}},"tags":["east"]}});
        let raw = wire("sample_mark", args).to_string();
        let preview = h.check(actor, "mark", &raw).unwrap();
        let receipt = h.apply(actor, "mark", &raw).unwrap();
        assert_eq!(receipt, preview);
        let expected = json!({"range":["support"],"tags":["east"]});
        assert_eq!(
            json!(receipt[0].expansion.as_ref().unwrap().values),
            expected
        );
        let step = json!(h.steps().last().unwrap());
        assert_eq!(step["changes"][0]["values"], expected);
        assert!(!step.to_string().contains("TAG"));
        assert!(!step.to_string().contains("kept"));
        let mut checkpoint = h.clone();
        checkpoint
            .travel(actor, "undo mark", Travel::UndoStep(2))
            .unwrap();
        checkpoint
            .travel(actor, "restore line", Travel::UndoStep(1))
            .unwrap();
        assert_eq!(checkpoint.model().stored(), opening.stored());
        let control = checkpoint.check(actor, "fresh", &raw).unwrap();
        assert_eq!(
            json!(control[0].expansion.as_ref().unwrap().values)["range"],
            json!(["line", "support"])
        );
        let restored = checkpoint
            .travel(actor, "replay", Travel::RedoStep(2))
            .unwrap();
        assert_eq!(restored.changes, receipt);
        assert_eq!(checkpoint.model().get("line"), opening.get("line"));
        assert_eq!(
            checkpoint
                .model()
                .get("support")
                .unwrap()
                .list("tags")
                .unwrap(),
            ["east"]
        );
        let post = checkpoint.model().stored();
        assert_eq!(Model::open(post).unwrap().stored(), post);
        let mut staged = History::new(Editor::new(&list, opening.clone(), ()).unwrap());
        let batch = json!([delete, serde_json::from_str::<Value>(&raw).unwrap()]);
        let before = staged.check(actor, "pair", &batch.to_string()).unwrap();
        assert_eq!(
            before,
            staged.apply(actor, "pair", &batch.to_string()).unwrap()
        );
        assert_eq!(
            json!(before[1].expansion.as_ref().unwrap().values),
            expected
        );
        assert_eq!(staged.steps().count(), 1);
        staged.travel(actor, "reset", Travel::Undo).unwrap();
        assert_eq!(staged.model().stored(), opening.stored());
    }
}

#[test]
fn preview_and_history_preserve_the_order_units_and_nested_values() {
    let list = list();
    let op = list.operation("sample_heights").unwrap();
    let args = json!(op.example);
    let raw = wire(&op.name, args.clone()).to_string();
    for actor in AUTHORS {
        let opening = model();
        let mut h = History::new(Editor::new(&list, opening.clone(), ()).unwrap());
        let preview = h.check(actor, "survey", &raw).unwrap();
        assert_eq!(opening.stored(), h.model().stored());
        let receipt = h.apply(actor, "survey", &raw).unwrap();
        assert_eq!(preview, receipt);
        let edit = receipt[0].expansion.as_ref().unwrap();
        assert_eq!(json!(edit.values), args["run"]);
        assert_eq!(
            json!(h.steps().next().unwrap())["changes"][0]["values"],
            args["run"]
        );
        for (idx, id) in ["node", "end"].into_iter().enumerate() {
            assert_eq!(edit.operations[idx].change.target, id);
            assert_eq!(
                h.model().get(id).unwrap().quantity("z").unwrap(),
                &serde_json::from_value::<Quantity>(args["run"]["readings"][idx]["height"].clone())
                    .unwrap()
            );
        }
        let measured = h.model().stored().to_owned();
        h.travel(actor, "back", Travel::Undo).unwrap();
        assert_eq!(opening.stored(), h.model().stored());
        assert_eq!(
            h.travel(actor, "again", Travel::Redo).unwrap().changes,
            receipt
        );
        assert_eq!(measured, h.model().stored());
    }
}

#[test]
fn a_resolver_keeps_only_its_edit_fields_and_an_ordered_known_range() {
    let input =
        serde_json::from_value(json!({"attr_key":"TAG","attr_text":"07 ","tags":["extra"]}))
            .unwrap();
    let doc = model();
    let plan = |ids: &[&str]| Expansion {
        retain: &["tags"],
        selection: ids
            .iter()
            .map(|id| Selection::Record {
                record: (*id).into(),
            })
            .collect(),
        calls: vec![],
    };
    let resolved = plan(&["support", "line"]);
    assert_eq!(
        json!(resolved.history_values(&input, &doc).unwrap()),
        json!({"range":["support","line"],"tags":["extra"]})
    );
    for malformed in [plan(&[]), plan(&["support", "support"]), plan(&["missing"])] {
        assert!(malformed.history_values(&input, &doc).is_err());
    }
    let reversed =
        serde_json::from_value(json!({"range":["line","support"],"tags":["extra"]})).unwrap();
    assert!(resolved.history_values(&reversed, &doc).is_err());
    let unsafe_plan = Expansion {
        retain: &["range", "tags"],
        ..resolved
    };
    assert!(unsafe_plan.history_values(&reversed, &doc).is_err());
}

#[test]
fn a_generic_run_cannot_delay_transform_validation_until_after_an_earlier_edit() {
    let list = list();
    let transform = list.operation("transform_pipe_run").unwrap();
    let mut args = json!(transform.example);
    args["run"]["mode"] = json!("unknown");
    let invalid = wire(&transform.name, args);
    let batch = json!([
        {"id":"first","operation":"rename_node","arguments":{"target":"missing","values":{"name":"New"}}},
        invalid
    ]);
    for actor in AUTHORS {
        let mut h = History::new(Editor::new(&list, model(), ()).unwrap());
        let why = h.check(actor, "invalid", &invalid.to_string()).unwrap_err();
        assert!(
            why.contains("Batch") && why.contains(&transform.name),
            "{why}"
        );
        assert_eq!(
            h.apply(actor, "invalid", &batch.to_string()).unwrap_err(),
            why
        );
        assert_eq!(h.model().stored(), model().stored());
        assert_eq!(h.steps().count(), 0);
    }
}
