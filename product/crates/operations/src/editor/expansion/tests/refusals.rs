//! A named model edit must obey the same checks as its individual calls.
use super::{fixture, installed_with, AUTHORS};

use crate::editor::{
    Arguments, Call, Catalogue, Document, Editor, Expansion, ExpansionInput, History, Travel,
    Values,
};
use open_pipe_stress_canonical_json::model::{Datum, Entry, Model};

use serde_json::{json, Value};
use std::collections::BTreeMap;

fn declaration(name: &str) -> Value {
    json!({"name":name, "description":"Exercise a resolved model edit",
        "effect":{"action":"expand","fields":["name"]},
        "example":{"target":"origin","run":{"name":"specimen"}}})
}

fn intent(name: &str) -> Value {
    json!({"id":"outer","operation":"trial_edit","arguments":{
        "target":"origin","run":{"name":name}}})
}

fn resolve(list: &Catalogue, _: &Model, input: ExpansionInput<'_>) -> Result<Expansion, String> {
    let values: Values = input.decode()?;
    let target = input.target;
    let Some(Datum::Text(name)) = values.get("name") else {
        return Err("Expected a name".into());
    };
    let rename = list.operation("rename_node")?;
    let first = Call {
        id: "first".into(),
        operation: rename.name.clone(),
        arguments: Arguments::Enter {
            target: target.into(),
            values: values.clone(),
        },
    };
    let mut second = Call {
        id: "second".into(),
        operation: rename.name.clone(),
        arguments: Arguments::Enter {
            target: "end".into(),
            values: values.clone(),
        },
    };
    match name.as_str() {
        "create" => {
            let create = list.operation("create_node")?;
            let call = Call {
                id: "create".into(),
                operation: create.name.clone(),
                arguments: create.example.clone(),
            };
            return Ok(Expansion {
                retain: &["name"],
                calls: vec![call],
                selection: vec![],
            });
        }
        "empty" => {
            return Ok(Expansion {
                retain: &["name"],
                calls: vec![],
                selection: vec![],
            })
        }
        "blank" => second.id = " ".into(),
        "duplicate" => second.id = first.id.clone(),
        "unknown" => second.operation = "absent_edit".into(),
        "kept" => {
            second.operation = list.operation("set_field")?.name.clone();
            second.arguments = Arguments::Modify {
                target: "pipe".into(),
                record: Some("pipe".into()),
                remove: None,
                values: Values::from([("kept".into(), Datum::Text("changed".into()))]),
            };
        }
        "recursive" | "nested" => {
            let action = if name == "recursive" {
                "trial_edit"
            } else {
                "inner_edit"
            };
            second.operation = action.into();
            second.arguments = list.operation(action)?.example.clone();
        }
        "pack" => {
            let write = list.operation("set_rule_limit")?;
            second.operation = write.name.clone();
            second.arguments = write.example.clone();
        }
        _ => {}
    }
    Ok(Expansion {
        retain: &["name"],
        calls: vec![first, second],
        selection: vec![],
    })
}

#[test]
fn the_catalogue_requires_one_binding_and_a_valid_declaration() {
    let trial = declaration("trial_edit");
    let text = trial.to_string();
    let binding = super::Binding {
        module: "fixture::trial_edit",
        declaration: &text,
        resolve,
    };
    let input = || [("trial_edit.json".into(), text.clone())];
    assert!(Catalogue::from_resources(input()).is_err());
    assert!(Catalogue::from_modules(input(), [binding, binding]).is_err());
    assert!(Catalogue::from_modules([("wrong.json".into(), text.clone())], [binding]).is_err());
    let mut stale = trial.clone();
    stale["description"] = json!("Revised");
    assert!(
        Catalogue::from_modules([("trial_edit.json".into(), stale.to_string())], [binding])
            .is_err()
    );
    let builtin = installed_with(&[]).unwrap();
    let ordinary = builtin.operation("rename_node").unwrap();
    let raw = json!(ordinary).to_string();
    let extra = super::Binding {
        module: &ordinary.name,
        declaration: &raw,
        resolve,
    };
    assert!(Catalogue::from_modules(
        [(format!("{}.json", ordinary.name).into(), raw.clone())],
        [extra]
    )
    .is_err());
    let mut duplicate = trial.clone();
    duplicate["name"] = json!(ordinary.name);
    assert!(installed_with(&[(&ordinary.name, duplicate.to_string(), resolve)]).is_err());
    for (path, bad) in [
        ("/effect/fields", json!([])),
        ("/effect/fields", json!(["name", "name"])),
        ("/example/run", json!({"extra":"x"})),
        ("/example/run", json!({})),
    ] {
        let mut malformed = trial.clone();
        *malformed.pointer_mut(path).unwrap() = bad;
        assert!(installed_with(&[("trial_edit", malformed.to_string(), resolve)]).is_err());
    }
    let list = installed_with(&[("trial_edit", text, resolve)]).unwrap();
    assert_eq!(list.operations().count(), builtin.operations().count() + 1);
}

// Why: A missing or read-only pack would conceal a model edit that writes to the other document.
#[derive(Clone, Default, Debug, PartialEq)]
struct Pack(Option<Entry>);

impl Document for Pack {
    fn write(&mut self, _: &str, _: &str, entries: &BTreeMap<String, Entry>) -> Result<(), String> {
        self.0 = Some(entries["limit"].clone());
        Ok(())
    }

    fn validate(&self) -> Result<(), String> {
        Ok(())
    }
}

fn state(history: &History<Pack>) -> (String, Pack, Value) {
    (
        history.model().stored().to_owned(),
        history.other().clone(),
        json!(history.steps().collect::<Vec<_>>()),
    )
}

#[test]
fn a_refused_part_preserves_both_documents_and_the_previous_redo() {
    let list = installed_with(&[
        ("trial_edit", declaration("trial_edit").to_string(), resolve),
        ("inner_edit", declaration("inner_edit").to_string(), resolve),
    ])
    .unwrap();
    let write = list.operation("set_rule_limit").unwrap();
    let pack = json!({"id":"rule","operation":write.name,"arguments":write.example});
    for actor in AUTHORS {
        let editor = Editor::new(&list, fixture::document(), Pack::default()).unwrap();
        let mut h = History::new(editor);
        h.check(actor, "control", &pack.to_string()).unwrap();
        let original = intent("specimen");
        h.apply(actor, "original", &original.to_string()).unwrap();
        let applied = state(&h);
        h.travel(actor, "back", Travel::Undo).unwrap();
        let before = state(&h);
        for name in [
            "kept",
            "blank",
            "duplicate",
            "unknown",
            "empty",
            "pack",
            "recursive",
            "nested",
        ] {
            let wire = intent(name).to_string();
            let reason = h.check(actor, "reject", &wire).unwrap_err();
            if name == "kept" {
                assert!(reason.contains("kept"), "{reason}");
            }
            assert_eq!(
                h.apply(actor, "reject", &wire).unwrap_err(),
                reason,
                "{name}"
            );
            assert_eq!(state(&h), before, "{name}");
        }
        h.travel(actor, "again", Travel::Redo).unwrap();
        assert_eq!(state(&h), applied);
    }
}

#[test]
fn callers_cannot_supply_the_resolution_or_expand_through_import() {
    let list =
        installed_with(&[("trial_edit", declaration("trial_edit").to_string(), resolve)]).unwrap();
    let create = list.operation("create_node").unwrap();
    let node = json!({"id":"new","operation":create.name,"arguments":create.example});
    for actor in AUTHORS {
        let mut editor = Editor::new(&list, fixture::document(), ()).unwrap();
        let input = intent("specimen");
        for (path, supplied) in [
            ("calls", json!([node])),
            ("selection", json!([{"kind":"record","record":"origin"}])),
        ] {
            let mut extra = input.clone();
            extra["arguments"][path] = supplied;
            assert!(editor.apply(actor, "rejected", &extra.to_string()).is_err());
        }
        let mut extra = input.clone();
        extra["arguments"]["run"]["undeclared"] = json!("value");
        assert!(editor.apply(actor, "rejected", &extra.to_string()).is_err());
        let mut input = intent("create");
        input["arguments"]["target"] = node["arguments"]["target"].clone();
        let before = editor.model().stored().to_owned();
        let wire = input.to_string();
        editor.check(actor, "control", &wire).unwrap();
        let error = editor
            .check_import_record(actor, "try", "sample", "row", &wire)
            .unwrap_err();
        assert_eq!(
            editor
                .import_record(actor, "try", "sample", "row", &wire)
                .unwrap_err(),
            error
        );
        assert_eq!(editor.model().stored(), before);
    }
}

#[test]
fn a_stamp_from_before_an_addition_or_removal_cannot_validate_the_new_catalogue() {
    let first = "declarations/alpha.json\tsrc/editor/expansion/alpha.rs\n";
    let second = "declarations/beta.json\tsrc/editor/expansion/beta.rs\n";
    let stamp = format!("{}\n", crate::sha256_hex(&format!("{first}{second}")));
    let check = |names: &[&str]| super::super::check_stamp(names.iter().copied(), &stamp);
    check(&["alpha", "beta"]).unwrap();
    assert!(check(&["alpha"]).is_err());
    assert!(check(&["alpha", "beta", "gamma"]).is_err());
    assert!(check(&["beta", "gamma"]).is_err());
}
