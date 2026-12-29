//! A test-only survey edit uses the installed commands and one named history step.
use super::{fixture, installed_with, AUTHORS};

use crate::editor::{
    Arguments, Call, Catalogue, Editor, Expansion, ExpansionInput, History, RequestScope,
    Selection, Travel, Values,
};
use open_pipe_stress_canonical_json::model::{Author, Datum, Model, Origin};

use serde_json::{json, Value};
use std::cell::Cell;

thread_local! { static RESOLUTIONS: Cell<usize> = const { Cell::new(0) }; }

fn survey(list: &Catalogue, model: &Model, input: ExpansionInput<'_>) -> Result<Expansion, String> {
    let values: Values = input.decode()?;
    let ExpansionInput { id, target, .. } = input;
    RESOLUTIONS.with(|count| count.set(count.get() + 1));
    let (Some(z @ Datum::Quantity(_)), Some(Datum::Text(note)), Some(tags @ Datum::List(_))) =
        (values.get("z"), values.get("note"), values.get("tags"))
    else {
        return Err("Missing survey input".into());
    };
    let mut calls = vec![
        Call {
            id: format!("{id}-height"),
            operation: list.operation("set_field")?.name.clone(),
            arguments: Arguments::Modify {
                target: target.into(),
                record: Some("node".into()),
                values: Values::from([("z".into(), z.clone())]),
                remove: None,
            },
        },
        Call {
            id: format!("{id}-note"),
            operation: list.operation("set_source_note")?.name.clone(),
            arguments: Arguments::Note {
                target: target.into(),
                field: "z".into(),
                note: note.clone(),
            },
        },
    ];
    let mut selection = vec![Selection::Record {
        record: target.into(),
    }];
    for node in model.records().records.iter().filter(|r| r.kind == "node") {
        let Some(value) = node.entered("name") else {
            continue;
        };
        selection.push(Selection::Match {
            record: node.id.clone(),
            field: "name".into(),
            value: value.clone(),
        });
        calls.push(Call {
            id: format!("{id}-mark-{}", node.id),
            operation: list.operation("rename_node")?.name.clone(),
            arguments: Arguments::Enter {
                target: node.id.clone(),
                values: Values::from([("tags".into(), tags.clone())]),
            },
        });
    }
    Ok(Expansion {
        retain: &["z", "note", "tags"],
        calls,
        selection,
    })
}

fn installed() -> Catalogue {
    let declaration = json!({"name":"trial_survey","description":"Record one reading and mark the named nodes",
        "effect":{"action":"expand","fields":["z","note","tags"]},
        "example":{"target":"origin","run":{"z":{"value":-0.0,"unit":"in"},"note":"Reading 3","tags":["east","field"]}}});
    installed_with(&[("trial_survey", declaration.to_string(), survey)]).unwrap()
}

fn intent(list: &Catalogue) -> Value {
    let op = list.operation("trial_survey").unwrap();
    json!({"id":"survey","operation":op.name,"arguments":op.example})
}

fn rename(target: &str) -> Value {
    json!({"id":"name","operation":"rename_node","arguments":{"target":target,"values":{"name":"Extra"}}})
}

#[test]
fn the_receipt_and_step_distinguish_original_inputs_from_each_applied_value() {
    let list = installed();
    let input = intent(&list);
    let wire = json!([input]).to_string();
    let opening = fixture::document();
    for actor in AUTHORS {
        let mut h = History::new(Editor::new(&list, opening.clone(), ()).unwrap());
        let preview = h.check(actor, "survey request", &wire).unwrap();
        assert_eq!(h.model().stored(), opening.stored());
        assert_eq!(h.steps().count(), 0);
        let changes = h.apply(actor, "survey request", &wire).unwrap();
        assert_eq!(
            serde_json::to_vec(&changes).unwrap(),
            serde_json::to_vec(&preview).unwrap()
        );
        let [change] = changes.as_slice() else {
            panic!("expected one receipt")
        };
        assert_eq!(change.operation, "trial_survey");
        assert_eq!(change.target, "origin");
        assert_eq!(change.id, "survey");
        let edit = change.expansion.as_ref().unwrap();
        assert_eq!(json!(edit.values), input["arguments"]["run"]);
        assert_eq!(
            json!(edit.selection),
            json!([
                {"kind":"record","record":"origin"},
                {"kind":"match","record":"end","field":"name","value":"Outlet"}
            ])
        );
        let [height, note, mark] = edit.operations.as_slice() else {
            panic!("three calls")
        };
        assert_eq!(change.records.len(), 2);
        assert_eq!(change.records[0].before, height.change.records[0].before);
        assert_eq!(change.records[0].after, note.change.records[0].after);
        assert_eq!(change.records[1], mark.change.records[0]);
        let expected_origin = if actor == Author::Person {
            Origin::Entered {}
        } else {
            Origin::EnteredByAssistant {}
        };
        let mut batch = Vec::new();
        for (part, id, operation, target, key) in [
            (
                height,
                "survey-height",
                list.operation("set_field").unwrap(),
                "origin",
                "z",
            ),
            (
                note,
                "survey-note",
                list.operation("set_source_note").unwrap(),
                "origin",
                "z",
            ),
            (
                mark,
                "survey-mark-end",
                list.operation("rename_node").unwrap(),
                "end",
                "tags",
            ),
        ] {
            let actual = &part.change;
            assert_eq!(actual.id, id);
            assert_eq!(actual.operation, operation.name);
            assert_eq!(actual.target, target);
            assert_eq!(actual.author, actor);
            assert_eq!(actual.request, "survey request");
            let entry = &actual.entries[key];
            assert_eq!(entry.source.author, actor);
            assert_eq!(entry.source.origin, expected_origin);
            assert_eq!(entry.source.pending, actor == Author::Assistant);
            batch.push(json!({"id":id,"operation":operation.name,"arguments":part.arguments}));
        }
        let mut direct = Editor::new(&list, opening.clone(), ()).unwrap();
        let leaves = direct
            .apply(actor, "survey request", &json!(batch).to_string())
            .unwrap();
        assert_eq!(
            leaves,
            edit.operations
                .iter()
                .map(|part| part.change.clone())
                .collect::<Vec<_>>()
        );
        assert_eq!(h.model().stored(), direct.model().stored());
        let z = h.model().get("origin").unwrap().quantity("z").unwrap();
        assert_eq!(z.value.to_bits(), (-0.0_f64).to_bits());
        assert_eq!(z.unit, "in");
        assert_eq!(
            note.change.entries["z"].source.note.as_deref(),
            Some("Reading 3")
        );
        let applied = h.model().stored().to_owned();
        let step = h.steps().next().unwrap();
        assert_eq!(step.step, 1);
        assert!(step.applied && step.documents.model && !step.documents.pack);
        assert_eq!(step.author, actor);
        assert_eq!(step.request, "survey request");
        assert_eq!(
            json!(step.changes),
            json!([{"id":"survey","operation":"trial_survey",
            "target":"origin","values":input["arguments"]["run"]}])
        );
        assert_eq!(step.changes[0].values, Some(&edit.values));
        let mut saved = h.clone();
        for (action, expected) in [(Travel::Undo, opening.stored()), (Travel::Redo, &applied)] {
            let undo = saved.travel(Author::Person, "history", action).unwrap();
            assert_eq!(undo.steps, [1]);
            assert_eq!(undo.changes, changes);
            assert_eq!(saved.model().stored(), expected);
            assert_eq!(Model::open(expected).unwrap().stored(), expected);
            assert_eq!(h.model().stored(), applied);
        }
    }
}

#[test]
fn redo_replays_the_recorded_calls_even_when_the_original_selection_would_change() {
    let list = installed();
    for actor in AUTHORS {
        let mut h = History::new(Editor::new(&list, fixture::document(), ()).unwrap());
        let hide = json!({"id":"hide","operation":"set_field","arguments":{
            "record":"node","target":"end","values":{},"remove":["name"]}});
        h.apply(actor, "before", &hide.to_string()).unwrap();
        let wire = intent(&list).to_string();
        let initial = h.apply(actor, "survey", &wire).unwrap();
        assert_eq!(initial[0].expansion.as_ref().unwrap().operations.len(), 2);
        let count = RESOLUTIONS.with(Cell::get);
        h.travel(actor, "back", Travel::UndoStep(2)).unwrap();
        h.travel(actor, "restore name", Travel::UndoStep(1))
            .unwrap();
        let new_node = list.operation("create_node").unwrap();
        let mut add = json!({"id":"create","operation":new_node.name,"arguments":new_node.example});
        add["arguments"]["values"]["name"] = json!("New node");
        h.apply(actor, "add", &add.to_string()).unwrap();
        let before = h.model().clone();
        assert_eq!(before.get("end").unwrap().text("name"), Some("Outlet"));
        let mut reopened = h.clone();
        let moved = reopened
            .travel(actor, "restore", Travel::RedoStep(2))
            .unwrap();
        assert_eq!(moved.changes, initial);
        assert_eq!(RESOLUTIONS.with(Cell::get), count);
        for id in ["end", "outlet"] {
            assert_eq!(reopened.model().get(id), before.get(id));
        }
        assert_eq!(
            reopened
                .model()
                .get("origin")
                .unwrap()
                .quantity("z")
                .unwrap()
                .unit,
            "in"
        );
        let fresh = h.check(actor, "control", &wire).unwrap();
        assert_eq!(fresh[0].expansion.as_ref().unwrap().operations.len(), 4);
        reopened
            .travel(actor, "again", Travel::UndoStep(2))
            .unwrap();
        assert_eq!(reopened.model().stored(), before.stored());
    }
}

#[test]
fn the_batch_resolves_in_order_and_groups_only_the_intended_assistant_request() {
    let list = installed();
    let mut h = History::new(Editor::new(&list, fixture::document(), ()).unwrap());
    let prior = rename("unused-node");
    h.apply(Author::Person, "before", &prior.to_string())
        .unwrap();
    let prior_step = json!(h.steps().next().unwrap());
    assert_eq!(
        prior_step["changes"],
        json!([{"id":"name","operation":prior["operation"],"target":"unused-node"}])
    );
    let before = h.model().clone();
    let scope = |sequence| RequestScope {
        session: "editor".into(),
        sequence,
    };
    let mixed = json!([rename("node"),intent(&list),
        {"id":"proposal","operation":"use_offered_value","arguments":{"target":"node","field":"number"}}]);
    let preview = h.check(Author::Assistant, "A", &mixed.to_string()).unwrap();
    let receipt = h
        .apply_assistant(scope(1), "A", &mixed.to_string())
        .unwrap();
    assert_eq!(receipt, preview);
    assert_eq!(receipt.len(), 3);
    assert!(receipt[0].expansion.is_none() && receipt[2].expansion.is_none());
    let survey = receipt[1].expansion.as_ref().unwrap();
    assert_eq!(
        survey
            .operations
            .iter()
            .map(|op| op.change.target.as_str())
            .collect::<Vec<_>>(),
        ["origin", "origin", "node", "end", "unused-node"]
    );
    let step = h.steps().last().unwrap();
    assert_eq!(step.scope, Some(&scope(1)));
    assert_eq!(step.changes.len(), 3);
    assert_eq!(step.changes[1].operation, "trial_survey");
    let separate = rename("bend-start");
    h.apply_assistant(scope(2), "A", &separate.to_string())
        .unwrap();
    let final_model = h.model().clone();
    let removal = h
        .travel(Author::Person, "back", Travel::UndoRequest(2))
        .unwrap();
    assert_eq!(removal.steps, [2]);
    assert_eq!(removal.changes, receipt);
    assert_eq!(json!(h.steps().next().unwrap()), prior_step);
    let mut control = Editor::new(&list, before, ()).unwrap();
    control
        .apply(Author::Assistant, "A", &separate.to_string())
        .unwrap();
    assert_eq!(h.model().stored(), control.model().stored());
    h.travel(Author::Person, "forward", Travel::Redo).unwrap();
    assert_eq!(h.model().stored(), final_model.stored());
}

#[test]
fn a_confirmation_belongs_to_the_selected_entry_even_when_another_step_wrote_equal_bytes() {
    let list = installed();
    let wire = intent(&list).to_string();
    for (target, field) in [("origin", "z"), ("end", "tags")] {
        let mut h = History::new(Editor::new(&list, fixture::document(), ()).unwrap());
        let sign = json!({"id":"checked","operation":"confirm_value","arguments":{"target":target,"field":field}});
        h.apply(Author::Assistant, "first", &wire).unwrap();
        let initial = h.model().stored().to_owned();
        h.travel(Author::Person, "undo", Travel::Undo).unwrap();
        h.apply(Author::Assistant, "second", &wire).unwrap();
        assert_eq!(h.model().stored(), initial);
        h.apply(Author::Person, "check", &sign.to_string()).unwrap();
        let confirmed = h.model().stored().to_owned();
        let entry = h.model().get(target).unwrap().fields[field]
            .entered
            .as_ref()
            .unwrap();
        assert!(!entry.source.pending && entry.source.confirmation.is_some());
        for _ in 0..2 {
            h.travel(Author::Person, "undo", Travel::Undo).unwrap();
        }
        h.travel(Author::Person, "first", Travel::RedoStep(1))
            .unwrap();
        let before = json!(h.steps().collect::<Vec<_>>());
        let failure = h
            .travel(Author::Person, "wrong", Travel::RedoStep(3))
            .unwrap_err();
        assert!(failure.contains(&format!("{target}.{field}")), "{failure}");
        assert_eq!(json!(h.steps().collect::<Vec<_>>()), before);
        assert_eq!(h.model().stored(), initial);
        h.travel(Author::Person, "undo", Travel::Undo).unwrap();
        for step in [2, 3] {
            h.travel(Author::Person, "right", Travel::RedoStep(step))
                .unwrap();
        }
        assert_eq!(h.model().stored(), confirmed);
    }
}

#[test]
fn two_expansions_share_the_batch_identity_checks_and_leave_one_step() {
    let list = installed();
    let first = intent(&list);
    let mut second = first.clone();
    second["id"] = json!("other");
    second["arguments"]["run"]["z"] = json!({"value":15.5,"unit":"mm"});
    let mut h = History::new(Editor::new(&list, fixture::document(), ()).unwrap());
    let before = h.model().stored().to_owned();
    let mut colliding = rename("node");
    colliding["id"] = json!("other-height");
    let bad = json!([first, colliding, second]).to_string();
    let reason = h.check(Author::Person, "invalid", &bad).unwrap_err();
    assert!(reason.contains("other-height"), "{reason}");
    assert_eq!(
        h.apply(Author::Person, "invalid", &bad).unwrap_err(),
        reason
    );
    assert_eq!(h.model().stored(), before);
    assert_eq!(h.steps().count(), 0);
    let valid = json!([first, rename("node"), second]).to_string();
    let applied = h.apply(Author::Person, "pair", &valid).unwrap();
    let lengths = applied
        .iter()
        .map(|change| change.expansion.as_ref().map(|e| e.operations.len()))
        .collect::<Vec<_>>();
    assert_eq!(lengths, [Some(3), None, Some(4)]);
    let final_model = h.model().stored().to_owned();
    let height = h.model().get("origin").unwrap().quantity("z").unwrap();
    assert_eq!(height.value, 15.5);
    assert_eq!(height.unit, "mm");
    assert_eq!(h.steps().count(), 1);
    assert_eq!(
        h.travel(Author::Assistant, "back", Travel::Undo)
            .unwrap()
            .changes,
        applied
    );
    assert_eq!(h.model().stored(), before);
    assert_eq!(
        h.travel(Author::Assistant, "redo", Travel::Redo)
            .unwrap()
            .changes,
        applied
    );
    assert_eq!(h.model().stored(), final_model);
}

#[test]
fn the_resolved_proposal_and_case_attachment_retain_their_own_sources() {
    let declaration = json!({"name":"trial_load","description":"Apply the stored number and the given load",
        "effect":{"action":"expand","fields":["node","axes","force_y"]},
        "example":{"target":"pull","run":{"node":"node","axes":"model","force_y":{"value":1.25,"unit":"kN"}}}});
    let list = installed_with(&[("trial_load", declaration.to_string(), |list, _, input| {
        let values: Values = input.decode()?;
        let Some(Datum::Text(node)) = values.get("node") else {
            return Err("Missing node".into());
        };
        Ok(Expansion {
            retain: &["node", "axes", "force_y"],
            selection: vec![Selection::Record {
                record: node.clone(),
            }],
            calls: vec![
                Call {
                    id: "choose".into(),
                    operation: list.operation("use_offered_value")?.name.clone(),
                    arguments: Arguments::Select {
                        target: node.clone(),
                        field: "number".into(),
                    },
                },
                Call {
                    id: "attach".into(),
                    operation: list.operation("create_primitive_load")?.name.clone(),
                    arguments: Arguments::Create {
                        target: input.target.into(),
                        record: None,
                        case: Some("case".into()),
                        position: 0,
                        values: values.clone(),
                        unanswered: None,
                        carried: None,
                    },
                },
            ],
        })
    })])
    .unwrap();
    let op = list.operation("trial_load").unwrap();
    let wire = json!({"id":"enter","operation":op.name,"arguments":op.example}).to_string();
    for actor in AUTHORS {
        let mut h = History::new(Editor::new(&list, fixture::document(), ()).unwrap());
        let prior = rename("unused-node");
        h.apply(actor, "unrelated", &prior.to_string()).unwrap();
        let proposal = format!("{}:node.number", h.model().state_id());
        let receipt = h.apply(actor, "new load", &wire).unwrap();
        let parts = &receipt[0].expansion.as_ref().unwrap().operations;
        let source = &parts[0].change.entries["number"].source;
        assert_eq!(source.origin, Origin::Proposed { proposal });
        assert_eq!(source.author, actor);
        assert_eq!(source.pending, actor == Author::Assistant);
        let force = &parts[1].change.entries["force_y"];
        assert_eq!(force.source.author, actor);
        assert_eq!(force.source.pending, actor == Author::Assistant);
        assert_eq!(json!(force.value), declaration["example"]["run"]["force_y"]);
        h.travel(actor, "remove", Travel::UndoStep(1)).unwrap();
        let applied = h.model().clone();
        assert_eq!(
            applied.get("node").unwrap().fields["number"]
                .entered
                .as_ref()
                .unwrap()
                .source,
            *source
        );
        assert_eq!(
            applied.get("case").unwrap().list("loads").unwrap(),
            ["load", "pull"]
        );
        assert_eq!(applied.get("pull").unwrap().text("node"), Some("node"));
        assert_eq!(
            applied.get("pull").unwrap().fields["force_y"]
                .entered
                .as_ref(),
            Some(force)
        );
        h.travel(actor, "back", Travel::UndoStep(2)).unwrap();
        assert_eq!(h.model().stored(), fixture::document().stored());
        h.travel(actor, "redo", Travel::RedoStep(2)).unwrap();
        assert_eq!(h.model().stored(), applied.stored());
    }
}
