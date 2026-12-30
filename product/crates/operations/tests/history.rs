//! Apply every installed example, including a contribution to another open document.
#[path = "support/editor.rs"]
mod fixture;
use fixture::document;
#[path = "support/example_model.rs"]
mod example_model;
#[path = "support/opened_records.rs"]
mod opened_records;
#[path = "../../model-records/tests/support/cantilever.rs"]
pub mod beam;
#[path = "history/load_splits.rs"]
mod load_splits;
#[path = "history/open.rs"]
mod open;
#[path = "history/pressure.rs"]
mod pressure;
#[path = "history/split.rs"]
mod split;

use open_pipe_stress_canonical_json::model::{Author, Datum, Entry, Model, Origin};
use open_pipe_stress_operation_applier::editor::{
    Action, Catalogue, Document, Editor, History, RequestScope, Travel,
};
use serde_json::{json, Value};
use std::{collections::BTreeMap, fs, path::PathBuf};

const PERSON: Author = Author::Person;
const TOOL: Author = Author::Assistant;

#[derive(Clone, Debug, Default, PartialEq)]
struct Pack(BTreeMap<String, Entry>);

impl Document for Pack {
    fn write(
        &mut self,
        _: &str,
        target: &str,
        entries: &BTreeMap<String, Entry>,
    ) -> Result<(), String> {
        let entry = entries.values().next().ok_or("Expected one value")?;
        self.0.insert(target.to_owned(), entry.clone());
        Ok(())
    }
    fn validate(&self) -> Result<(), String> {
        if self
            .0
            .values()
            .all(|entry| match &entry.value {
                Datum::Quantity(q) => q.value > 0. && q.unit == "MPa",
                value => matches!(value, Datum::Text(_)),
            })
        {
            Ok(())
        } else {
            Err("Expected a positive stress".into())
        }
    }
}

fn catalogue() -> Catalogue {
    catalogue_with(&[])
}

fn catalogue_with(extra: &[Value]) -> Catalogue {
    let folder = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("declarations");
    let mut files: Vec<_> = fs::read_dir(folder)
        .unwrap()
        .map(Result::unwrap)
        .filter(|f| f.file_name() != ".DS_Store")
        .map(|f| (f.path(), fs::read_to_string(f.path()).unwrap()))
        .collect();
    files.push((
        "limit.json".into(),
        include_str!("fixtures/contributions/limit.json").into(),
    ));
    for entry in extra {
        files.push((
            format!("{}.json", entry["name"].as_str().unwrap()).into(),
            entry.to_string(),
        ));
    }
    Catalogue::from_resources(files).unwrap()
}

fn start(list: &Catalogue) -> Editor<'_, Pack> {
    let mut sources = opened_records::sources();
    sources.layout(&["bound-pipe", "next-row"]).unwrap();
    Editor::new(list, example_model::example_document(), Pack::default())
        .unwrap()
        .with_sources(sources)
}

fn state(h: &History<Pack>) -> (String, Pack, Value) {
    (
        h.model().stored().to_owned(),
        h.other().clone(),
        json!(h.steps().collect::<Vec<_>>()),
    )
}
fn history(list: &Catalogue) -> History<'_, Pack> {
    History::new(start(list))
}

fn limit(target: &str, n: f64) -> Value {
    json!({"id":target,"operation":"set_limit","arguments":{"target":target,"values":{"limit":{"value":n,"unit":"MPa"}}}})
}
fn force(n: f64) -> Value {
    json!({"id":"force","operation":"update_load","arguments":{"target":"load","values":{"force_y":{"value":n,"unit":"N"}}}})
}
fn label(target: &str, name: &str) -> Value {
    json!({"id":"label","operation":"rename_node","arguments":{"target":target,"values":{"name":name}}})
}
fn make(target: &str, position: usize) -> Value {
    json!({"id":target,"operation":"create_node","arguments":{"target":target,"position":position,"values":{"x":{"value":3,"unit":"m"},"y":{"value":0,"unit":"m"},"z":{"value":0,"unit":"m"}}}})
}

#[test]
fn all_declared_examples_undo_and_redo_in_full_for_both_writers_and_both_callers() {
    let list = catalogue();
    let mut ran = 0;
    for op in list.operations() {
        let name = &op.name;
        let text = json!({"id":"edit","operation":name,"arguments":op.example}).to_string();
        for writer in [PERSON, TOOL] {
            let mut h = history(&list);
            let before = state(&h);
            let preview = h
                .check(writer, "first", &text)
                .unwrap_or_else(|e| panic!("{name}: {e}"));
            assert_eq!(before, state(&h), "{name}");
            let changes = h
                .apply(writer, "first", &text)
                .unwrap_or_else(|e| panic!("{name}: {e}"));
            assert_eq!(preview, changes, "{name}");
            let after = state(&h);
            assert_eq!(h.steps().count(), 1);
            let affected = h.affected(Travel::Undo).unwrap();
            let second_document = matches!(op.effect, Action::Other { .. });
            assert_eq!(affected.model, !second_document, "{name}");
            assert_eq!(affected.pack, second_document, "{name}");
            for caller in [PERSON, TOOL] {
                let undo = h
                    .travel(caller, "take back", Travel::Undo)
                    .unwrap_or_else(|e| panic!("{name}: {e}"));
                assert!(!undo.redo);
                assert_eq!(undo.author, caller);
                assert_eq!(undo.documents, affected);
                assert_eq!(h.affected(Travel::Redo).unwrap(), affected);
                assert_eq!(undo.steps, [1]);
                assert_eq!(undo.changes, changes, "{name}");
                assert_eq!(h.model().stored(), before.0, "{name}");
                assert_eq!(h.other(), &before.1, "{name}");
                assert!(!h.steps().next().unwrap().applied);
                let redo = h
                    .travel(caller, "again", Travel::Redo)
                    .unwrap_or_else(|e| panic!("{name}: {e}"));
                assert!(redo.redo);
                assert_eq!(redo.documents, affected);
                assert_eq!(redo.changes, changes, "{name}");
                assert_eq!(redo.changes[0].author, writer);
                assert_eq!(redo.changes[0].request, "first");
                assert_eq!(state(&h), after, "{name}");
                assert_eq!(
                    Model::open(h.model().stored()).unwrap().records(),
                    h.model().records()
                );
                ran += 1;
            }
        }
    }
    assert_eq!(ran, 4 * list.operations().count());
}

#[test]
fn selective_undo_retains_independent_model_and_pack_changes_and_a_cloned_checkpoint() {
    let list = catalogue();
    let mut h = history(&list);
    let mut expected = start(&list);
    let a = label("origin", "Start");
    let b = label("end", "Exit");
    for call in [&a, &b] {
        expected.apply(PERSON, "shared", &call.to_string()).unwrap();
    }
    expected
        .apply(TOOL, "later", &limit("other", 124.).to_string())
        .unwrap();
    h.apply(PERSON, "shared", &a.to_string()).unwrap();
    h.apply(TOOL, "shared", &force(625.).to_string()).unwrap();
    h.apply(PERSON, "shared", &b.to_string()).unwrap();
    h.apply(TOOL, "shared", &limit("rule", 80.).to_string())
        .unwrap();
    h.apply(TOOL, "later", &limit("other", 124.).to_string())
        .unwrap();
    let original = state(&h);
    let mut checkpoint = h.clone();
    let group = checkpoint
        .travel(PERSON, "discard", Travel::UndoRequest(2))
        .unwrap();
    assert!(group.documents.model && group.documents.pack);
    assert_eq!(group.steps, [2, 4]);
    assert_eq!(checkpoint.model().stored(), expected.model().stored());
    assert_eq!(checkpoint.other(), expected.other());
    assert_eq!(state(&h), original);
    let redo = checkpoint.travel(TOOL, "restore", Travel::Redo).unwrap();
    assert_eq!(redo.steps, [2, 4]);
    assert_eq!(redo.changes, group.changes);
    assert_eq!(state(&checkpoint), original);
    let one = h.travel(TOOL, "one", Travel::UndoStep(4)).unwrap();
    assert!(!one.documents.model && one.documents.pack);
    assert!(
        h.model().get("load").unwrap().fields["force_y"]
            .entered
            .as_ref()
            .unwrap()
            .source
            .pending
    );
    let rest = h.travel(PERSON, "all", Travel::UndoRequest(4)).unwrap();
    assert!(rest.documents.model && !rest.documents.pack);
    assert_eq!(rest.steps, [2]);
    assert_eq!(h.model().stored(), expected.model().stored());
    h.travel(PERSON, "rebuild", Travel::RedoStep(4)).unwrap();
    h.travel(PERSON, "rebuild", Travel::Redo).unwrap();
    assert_eq!(state(&h), original);
}

#[test]
fn dependent_edits_block_both_documents_until_resolved() {
    let list = catalogue();
    for dependent in [force(800.), limit("first", 96.)] {
        let mut h = history(&list);
        let mut independent = start(&list);
        h.apply(TOOL, "R", &force(700.).to_string()).unwrap();
        h.apply(PERSON, "P", &dependent.to_string()).unwrap();
        h.apply(TOOL, "R", &limit("first", 80.).to_string())
            .unwrap();
        h.apply(PERSON, "P", &label("origin", "Stay").to_string())
            .unwrap();
        independent
            .apply(PERSON, "P", &label("origin", "Stay").to_string())
            .unwrap();
        let prior = state(&h);
        let refused = h.travel(PERSON, "withdraw", Travel::UndoRequest(1));
        if dependent["arguments"]["target"] == "load" {
            assert!(refused.unwrap_err().contains("Step 2"));
            assert_eq!(state(&h), prior);
            h.travel(PERSON, "resolve", Travel::UndoStep(2)).unwrap();
            h.travel(TOOL, "withdraw", Travel::UndoRequest(1)).unwrap();
            assert_eq!(h.model().stored(), independent.model().stored());
            assert_eq!(h.other(), independent.other());
        } else {
            refused.unwrap();
            assert_eq!(h.model().stored(), independent.model().stored());
            assert_eq!(h.other().0["first"].source.author, PERSON);
        }
    }
}

#[test]
fn history_reuses_an_identity_only_within_one_assistant_request() {
    let list = catalogue();
    let mut h = history(&list);
    for (session, sequence, field) in [("a", 1, "one"), ("a", 2, "two"), ("b", 2, "three")] {
        h.apply_assistant(
            RequestScope {
                session: session.into(),
                sequence,
            },
            "R",
            &make(field, 0).to_string(),
        )
        .unwrap();
    }
    let undo = h.travel(PERSON, "test", Travel::UndoRequest(2)).unwrap();
    assert_eq!(undo.steps, [2]);
    assert!(h.model().get("one").is_some());
    assert!(h.model().get("two").is_none());
    assert!(h.model().get("three").is_some());
}

#[test]
fn an_import_keeps_the_actual_origin_after_redo() {
    let list = catalogue();
    let mut h = history(&list);
    let before = state(&h);
    let call = make("imported", 3).to_string();
    assert!(h.import_record(TOOL, "R", "fixture", "row", &call).is_err());
    assert_eq!(state(&h), before);
    let change = h
        .import_record(PERSON, "R", "fixture", "row", &call)
        .unwrap();
    let after = state(&h);
    assert!(
        matches!(&change.entries["x"].source.origin,Origin::Imported{file,record} if file=="fixture"&&record=="row")
    );
    h.travel(TOOL, "remove", Travel::Undo).unwrap();
    assert_eq!(h.model().stored(), before.0);
    h.travel(PERSON, "restore", Travel::Redo).unwrap();
    assert_eq!(state(&h), after);
}

#[test]
fn refused_changes_and_invalid_history_requests_do_not_consume_a_step_or_a_redo() {
    let list = catalogue();
    let mut h = history(&list);
    let empty = state(&h);
    for action in [
        Travel::Undo,
        Travel::Redo,
        Travel::UndoStep(0),
        Travel::RedoStep(u64::MAX),
        Travel::UndoRequest(1),
    ] {
        let why = h.affected(action).unwrap_err();
        assert_eq!(h.travel(TOOL, "try", action).unwrap_err(), why);
        assert_eq!(state(&h), empty);
    }
    let text = force(400.).to_string();
    for (session, sequence) in [("  ", 2), ("room", 0)] {
        let scope = RequestScope {
            session: session.into(),
            sequence,
        };
        assert_eq!(
            h.apply_assistant(scope, "request", &text).unwrap_err(),
            "Identify the assistant session and request sequence"
        );
        assert_eq!(state(&h), empty);
    }
    h.apply(PERSON, "initial", &text).unwrap();
    let applied = state(&h);
    assert_eq!(
        h.travel(TOOL, " ", Travel::Undo).unwrap_err(),
        "Identify the history request"
    );
    assert_eq!(
        h.travel(PERSON, "try", Travel::UndoRequest(1)).unwrap_err(),
        "Select a step of an assistant request"
    );
    assert_eq!(
        h.travel(PERSON, "try", Travel::RedoStep(1)).unwrap_err(),
        "Step 1 is already in that state"
    );
    assert_eq!(state(&h), applied);
    h.travel(PERSON, "undo", Travel::Undo).unwrap();
    let saved = state(&h);
    assert_eq!(
        h.travel(TOOL, "retry", Travel::UndoStep(1)).unwrap_err(),
        "Step 1 is already in that state"
    );
    let broken = json!([force(34.), limit("invalid", -1.)]).to_string();
    assert_eq!(
        h.check(TOOL, "no", &broken).unwrap_err(),
        "Expected a positive stress"
    );
    assert_eq!(
        h.apply(TOOL, "no", &broken).unwrap_err(),
        "Expected a positive stress"
    );
    let out_of_range = make("past", usize::MAX).to_string();
    assert!(h
        .import_record(PERSON, "no", "fixture", "row", &out_of_range)
        .unwrap_err()
        .contains("past the end"));
    assert_eq!(state(&h), saved);
    h.travel(TOOL, "retry", Travel::Redo).unwrap();
    assert_eq!(state(&h), applied);
    assert!(h.affected(Travel::Redo).is_err());
}

#[test]
fn one_step_restores_joined_pipes_and_all_deleted_source_attributes() {
    let list = catalogue();
    let transform = list.operation("transform_pipe_run").unwrap();
    let batch = json!([
        {"id":"turn","operation":transform.name,"arguments":transform.example},
        {"id":"fitting","operation":"delete_component","arguments":{"target":"fitting","record":"bend"}},
        {"id":"line","operation":"delete_line","arguments":{"target":"line"}},
        {"id":"restraint","operation":"delete_support","arguments":{"target":"support"}},
        limit("rule",122.)
    ]).to_string();
    let junction = |model: &Model| {
        assert_eq!(model.get("leg-in").unwrap().text("to_node"), Some("turn"));
        assert_eq!(
            model.get("leg-out").unwrap().text("from_node"),
            Some("turn")
        );
        model.get("turn").unwrap().clone()
    };
    for author in [PERSON, TOOL] {
        let mut h = history(&list);
        let before = state(&h);
        let first = junction(h.model());
        for target in ["line", "fitting", "support"] {
            let attr = &h.model().get(target).unwrap().kept[0];
            assert_eq!(attr.file, "trial.pcf");
            assert_eq!(attr.source_record, "part 7");
            assert_eq!(attr.bytes, [32, 0, 255, 9, 13, 10]);
        }
        let changes = h.apply(author, "together", &batch).unwrap();
        assert_eq!(changes.len(), 5);
        let after = state(&h);
        let second = junction(h.model());
        assert_ne!(first, second);
        assert_eq!(h.steps().count(), 1);
        for target in ["line", "fitting", "original-factors", "support"] {
            assert!(h.model().get(target).is_none());
        }
        for actor in [TOOL, PERSON] {
            let undo = h.travel(actor, "all", Travel::Undo).unwrap();
            assert!(undo.documents.model && undo.documents.pack);
            assert_eq!(undo.changes, changes);
            assert_eq!(h.model().stored(), before.0);
            assert_eq!(h.other(), &before.1);
            assert_eq!(junction(h.model()), first);
            assert!(h.affected(Travel::Undo).is_err());
            assert_eq!(
                h.travel(actor, "again", Travel::Redo).unwrap().changes,
                changes
            );
            assert_eq!(state(&h), after);
            assert_eq!(junction(h.model()), second);
        }
    }
}

#[test]
fn an_individual_undo_and_request_undo_leave_every_earlier_request_in_place() {
    let list = catalogue();
    let mut h = history(&list);
    h.apply(PERSON, "start", &label("origin", "Base").to_string())
        .unwrap();
    for change in [force(821.), label("end", "Distal")] {
        h.apply(TOOL, "first", &change.to_string()).unwrap();
    }
    let keep = h.model().stored().to_owned();
    let x = json!({"id":"x","operation":"set_source_note","arguments":{"target":"node","field":"x","note":"North survey"}});
    let y = json!({"id":"y","operation":"set_source_note","arguments":{"target":"node","field":"y","note":"West survey"}});
    h.apply(TOOL, "second", &x.to_string()).unwrap();
    let with_x = h.model().stored().to_owned();
    h.apply(TOOL, "second", &y.to_string()).unwrap();
    let offered = list.operation("use_offered_value").unwrap();
    let proposal = json!({"id":"proposal","operation":offered.name,"arguments":offered.example});
    h.apply(TOOL, "second", &proposal.to_string()).unwrap();
    let both = state(&h);
    let single = h.travel(PERSON, "one", Travel::UndoStep(5)).unwrap();
    assert_eq!(single.steps, [5]);
    assert_eq!(single.changes[0].id, "y");
    let node = h.model().get("node").unwrap();
    let source = |name: &str| &node.fields[name].entered.as_ref().unwrap().source;
    assert_eq!(source("x").note.as_deref(), Some("North survey"));
    assert_eq!(source("y").note, None);
    assert!(source("x").pending && source("y").pending && source("number").pending);
    let rest = h.travel(TOOL, "rest", Travel::UndoRequest(5)).unwrap();
    assert_eq!(rest.steps, [4, 6]);
    assert_eq!(h.model().stored(), keep);
    assert_eq!(
        h.travel(TOOL, "none", Travel::UndoRequest(6)).unwrap_err(),
        "No matching history step"
    );
    h.travel(TOOL, "only x", Travel::RedoStep(4)).unwrap();
    assert_eq!(h.model().stored(), with_x);
    assert_eq!(h.travel(TOOL, "next", Travel::Redo).unwrap().steps, [6]);
    assert_eq!(h.travel(TOOL, "y", Travel::Redo).unwrap().steps, [5]);
    assert_eq!(state(&h), both);
    assert!(h.affected(Travel::Redo).is_err());
}

#[test]
fn dependent_pack_edits_prevent_undo_and_redo_without_blocking_independent_changes() {
    let list = catalogue();
    let mut h = history(&list);
    h.apply(
        TOOL,
        "mixed",
        &json!([limit("hot", 77.), force(70.)]).to_string(),
    )
    .unwrap();
    h.apply(PERSON, "other", &limit("cold", 52.).to_string())
        .unwrap();
    let before = state(&h);
    h.apply(PERSON, "dependent", &limit("hot", 86.).to_string())
        .unwrap();
    let conflict = state(&h);
    assert_eq!(
        h.travel(PERSON, "group", Travel::UndoRequest(1))
            .unwrap_err(),
        "Step 3 depends on hot.limit"
    );
    assert_eq!(state(&h), conflict);
    h.travel(TOOL, "release", Travel::UndoStep(3)).unwrap();
    h.travel(TOOL, "group", Travel::UndoRequest(1)).unwrap();
    assert_eq!(h.other().0.len(), 1);
    assert_eq!(h.other().0["cold"], before.1 .0["cold"]);
    h.apply(PERSON, "later", &limit("hot", 90.).to_string())
        .unwrap();
    let collision = state(&h);
    assert_eq!(
        h.travel(TOOL, "again", Travel::Redo).unwrap_err(),
        "Step 4 depends on hot.limit"
    );
    assert_eq!(state(&h), collision);
    h.travel(PERSON, "move", Travel::Undo).unwrap();
    h.travel(PERSON, "again", Travel::RedoStep(1)).unwrap();
    assert_eq!(h.model().stored(), before.0);
    assert_eq!(h.other(), &before.1);
}

#[test]
fn independent_load_memberships_and_record_order_survive_selective_undo() {
    let list = catalogue();
    let mut h = history(&list);
    let mut expected = start(&list);
    let create = list.operation("create_primitive_load").unwrap();
    let add = |id: &str, pos: usize| {
        let mut text = json!({"id":id,"operation":create.name,"arguments":create.example});
        text["arguments"]["target"] = json!(id);
        text["arguments"]["position"] = json!(pos);
        text.to_string()
    };
    h.apply(TOOL, "A", &add("first", 3)).unwrap();
    h.apply(PERSON, "B", &add("second", 4)).unwrap();
    let both = state(&h);
    assert_eq!(
        h.model().get("case").unwrap().list("loads").unwrap(),
        ["load", "first", "second"]
    );
    h.travel(PERSON, "A", Travel::UndoRequest(1)).unwrap();
    expected.apply(PERSON, "B", &add("second", 3)).unwrap();
    assert_eq!(h.model().stored(), expected.model().stored());
    h.travel(TOOL, "again", Travel::Redo).unwrap();
    assert_eq!(state(&h), both);
    let remove = json!({"id":"old","operation":"delete_primitive_load","arguments":{"target":"load","case":"case"}}).to_string();
    h.apply(PERSON, "D", &remove).unwrap();
    expected.apply(PERSON, "D", &remove).unwrap();
    let removed = state(&h);
    h.travel(TOOL, "one", Travel::UndoStep(1)).unwrap();
    assert_eq!(h.model().stored(), expected.model().stored());
    h.travel(TOOL, "undo delete", Travel::UndoStep(3)).unwrap();
    h.travel(PERSON, "restore first", Travel::RedoStep(1))
        .unwrap();
    h.travel(PERSON, "delete again", Travel::Redo).unwrap();
    assert_eq!(state(&h), removed);
}

#[test]
fn unrelated_loads_can_be_undone_when_a_case_did_not_initially_have_a_list() {
    let list = catalogue();
    let mut h = history(&list);
    let mut expected = start(&list);
    assert!(h.model().get("run-case").unwrap().list("loads").is_none());
    let create = list.operation("create_primitive_load").unwrap();
    let add = |id: &str| {
        let mut text = json!({"id":id,"operation":create.name,"arguments":create.example});
        text["arguments"]["target"] = json!(id);
        text["arguments"]["case"] = json!("run-case");
        text.to_string()
    };
    h.apply(TOOL, "A", &add("first")).unwrap();
    h.apply(PERSON, "B", &add("second")).unwrap();
    let both = state(&h);
    expected.apply(PERSON, "B", &add("second")).unwrap();
    h.travel(PERSON, "first only", Travel::UndoRequest(1))
        .unwrap();
    assert_eq!(h.model().stored(), expected.model().stored());
    h.travel(PERSON, "again", Travel::Redo).unwrap();
    assert_eq!(state(&h), both);
}

#[test]
fn carrying_a_changed_or_missing_value_requires_resolving_its_dependent_edit_first() {
    let list = catalogue();
    for present in [true, false] {
        let mut data = json!(example_model::example_document().records());
        if !present {
            let pipe = data["records"]
                .as_array_mut()
                .unwrap()
                .iter_mut()
                .find(|r| r["id"] == "bound-pipe")
                .unwrap();
            pipe["fields"].as_object_mut().unwrap().remove("section");
        }
        let model = Model::open(&data.to_string()).unwrap();
        let mut sources = opened_records::sources();
        sources.layout(&["bound-pipe", "next-row"]).unwrap();
        let mut h = History::new(
            Editor::new(&list, model, Pack::default())
                .unwrap()
                .with_sources(sources),
        );
        let original = h.model().stored().to_owned();
        let establish = json!({"id":"section","operation":"assign_section","arguments":{"target":"bound-pipe","section":"section"}});
        h.apply(TOOL, "setup", &establish.to_string()).unwrap();
        let read = json!({"id":"read","operation":"carry_from_above","arguments":{"target":"next-row","field":"section"}});
        h.apply(PERSON, "carry", &read.to_string()).unwrap();
        let both = state(&h);
        let why = h.travel(TOOL, "undo", Travel::UndoStep(1)).unwrap_err();
        assert!(why.contains("Step 2"), "{why}");
        let detail = if present {
            "source for next-row has changed"
        } else {
            "No entered value in bound-pipe.section"
        };
        assert!(why.contains(detail), "{why}");
        assert_eq!(state(&h), both);
        h.travel(PERSON, "resolve", Travel::Undo).unwrap();
        h.travel(TOOL, "undo", Travel::UndoRequest(1)).unwrap();
        assert_eq!(h.model().stored(), original);
        h.travel(TOOL, "setup", Travel::Redo).unwrap();
        h.travel(PERSON, "carry", Travel::Redo).unwrap();
        assert_eq!(state(&h), both);
    }
}

#[test]
fn replay_cannot_retarget_a_support_to_an_absent_node_or_orphan_a_confirmation() {
    let list = catalogue();
    let support = list.operation("create_support").unwrap();
    let mut attach = json!({"id":"fix","operation":support.name,"arguments":support.example});
    attach["arguments"]["values"]["node"] = json!("extra");
    let confirm = json!({"id":"confirmed","operation":"confirm_value","arguments":{"target":"load","field":"force_y"}});
    for (change, dependent) in [(make("extra", 3), attach), (force(198.), confirm)] {
        let mut h = history(&list);
        h.apply(TOOL, "mine", &change.to_string()).unwrap();
        h.apply(PERSON, "dependent", &dependent.to_string())
            .unwrap();
        let with_dependent = state(&h);
        assert!(h
            .travel(PERSON, "withdraw", Travel::UndoRequest(1))
            .unwrap_err()
            .contains("Step 2"));
        assert_eq!(state(&h), with_dependent);
        h.travel(PERSON, "withdraw", Travel::UndoStep(2)).unwrap();
        h.travel(PERSON, "withdraw", Travel::UndoStep(1)).unwrap();
        assert_eq!(h.model().stored(), start(&list).model().stored());
        h.travel(TOOL, "repeat", Travel::Redo).unwrap();
        h.travel(TOOL, "again", Travel::Redo).unwrap();
        assert_eq!(state(&h), with_dependent);
    }
}

#[test]
fn later_independent_fields_keep_their_own_source_and_pending_state() {
    let list = catalogue();
    let mut h = history(&list);
    let mut independent = start(&list);
    let later = json!({"id":"number","operation":"set_field","arguments":{"target":"origin","record":"node","values":{"number":"89"}}});
    let confirmed = json!({"id":"checked","operation":"confirm_value","arguments":{"target":"origin","field":"number"}});
    h.apply(TOOL, "replace", &label("origin", "Near").to_string())
        .unwrap();
    for (who, request, edit) in [(TOOL, "other", later), (PERSON, "confirm", confirmed)] {
        independent.apply(who, request, &edit.to_string()).unwrap();
        h.apply(who, request, &edit.to_string()).unwrap();
    }
    let before = state(&h);
    h.travel(PERSON, "back", Travel::UndoRequest(1)).unwrap();
    assert_eq!(h.model().stored(), independent.model().stored());
    let entry = h.model().get("origin").unwrap().fields["number"]
        .entered
        .as_ref()
        .unwrap();
    assert_eq!(entry.source.author, TOOL);
    assert_eq!(
        entry.source.confirmation.as_ref().unwrap().change,
        "checked"
    );
    assert!(!entry.source.pending);
    h.travel(TOOL, "again", Travel::Redo).unwrap();
    assert_eq!(state(&h), before);
}

#[test]
fn an_edit_that_consumes_negative_zero_cannot_be_replayed_over_positive_zero() {
    let list = catalogue();
    let mut h = history(&list);
    h.apply(TOOL, "base", &make("point", 0).to_string())
        .unwrap();
    let write = |n: f64| {
        json!({"id":"set","operation":"set_field","arguments":{
        "target":"point","record":"node","values":{"y":{"value":n,"unit":"m"}}}})
        .to_string()
    };
    let bits = |h: &History<'_, Pack>| {
        h.model()
            .get("point")
            .unwrap()
            .quantity("y")
            .unwrap()
            .value
            .to_bits()
    };
    assert_eq!(bits(&h), 0.0f64.to_bits());
    h.apply(TOOL, "signed", &write(-0.)).unwrap();
    assert_eq!(bits(&h), (-0.0f64).to_bits());
    h.apply(PERSON, "later", &write(0.25)).unwrap();
    let prior = state(&h);
    let failure = h
        .travel(PERSON, "back", Travel::UndoRequest(2))
        .unwrap_err();
    assert!(failure.contains("Step 3"), "{failure}");
    assert_eq!(state(&h), prior);
    h.travel(PERSON, "resolve", Travel::Undo).unwrap();
    assert_eq!(bits(&h), (-0.0f64).to_bits());
    h.travel(TOOL, "back", Travel::Undo).unwrap();
    assert_eq!(bits(&h), 0.0f64.to_bits());
    h.travel(PERSON, "restore", Travel::Redo).unwrap();
    assert_eq!(bits(&h), (-0.0f64).to_bits());
    h.travel(PERSON, "again", Travel::Redo).unwrap();
    assert_eq!(state(&h), prior);
}

#[test]
fn a_carried_temperature_needs_the_original_source_even_when_another_record_is_equal() {
    let list = catalogue();
    let assignment = |id: &str, element: &str, n: f64| {
        json!({
        "id":id,"operation":"assign_condition_set","arguments":{"target":id,"position":0,
         "values":{"element":element,"condition":"hot","temperature":{"value":n,"unit":"degC"}}}})
    };
    let mut editor = start(&list);
    editor
        .apply(
            PERSON,
            "prior",
            &json!([
                assignment("old", "bound-pipe", 180.),
                assignment("receiving", "next-row", 110.)
            ])
            .to_string(),
        )
        .unwrap();
    let mut h = History::new(editor);
    let before = state(&h);
    let remove =
        json!({"id":"delete","operation":"assign_condition_set","arguments":{"target":"old"}});
    let replace = json!([
        remove,
        assignment("replacement", "bound-pipe", 180.),
        limit("rule", 80.)
    ]);
    h.apply(TOOL, "replace", &replace.to_string()).unwrap();
    let carry = json!({"id":"read","operation":"carry_from_above","arguments":{"target":"receiving","field":"temperature"}});
    h.apply(PERSON, "use", &carry.to_string()).unwrap();
    let both = state(&h);
    let source = &h.model().get("receiving").unwrap().fields["temperature"]
        .entered
        .as_ref()
        .unwrap()
        .source;
    assert_eq!(
        source.origin,
        Origin::Carried {
            record: "replacement".into(),
            field: "temperature".into()
        }
    );
    for action in [Travel::UndoRequest(1), Travel::UndoStep(1)] {
        let failure = h.travel(PERSON, "back", action).unwrap_err();
        assert!(
            failure.contains("Step 2") && failure.contains("source"),
            "{failure}"
        );
        assert_eq!(state(&h), both);
    }
    h.travel(TOOL, "resolve", Travel::UndoStep(2)).unwrap();
    h.travel(TOOL, "back", Travel::UndoRequest(1)).unwrap();
    assert_eq!(h.model().stored(), before.0);
    assert_eq!(h.other(), &before.1);
    assert!(h.travel(TOOL, "restore", Travel::RedoStep(2)).is_err());
    h.travel(TOOL, "restore", Travel::Redo).unwrap();
    h.travel(TOOL, "restore", Travel::Redo).unwrap();
    assert_eq!(state(&h), both);
}

#[test]
fn redo_cannot_skip_the_preceding_edit_to_a_pack_value() {
    let list = catalogue();
    let mut h = history(&list);
    for (author, request, n) in [
        (PERSON, "initial", 100.),
        (TOOL, "change", 80.),
        (PERSON, "last", 90.),
    ] {
        h.apply(author, request, &limit("rule", n).to_string())
            .unwrap();
    }
    let final_state = state(&h);
    h.travel(TOOL, "back", Travel::UndoStep(3)).unwrap();
    h.travel(PERSON, "back", Travel::UndoStep(2)).unwrap();
    let earlier = state(&h);
    let failed = h.travel(TOOL, "skip", Travel::RedoStep(3)).unwrap_err();
    assert!(failed.contains("Step 3"), "{failed}");
    assert_eq!(state(&h), earlier);
    h.travel(PERSON, "restore", Travel::Redo).unwrap();
    h.travel(TOOL, "restore", Travel::Redo).unwrap();
    assert_eq!(state(&h), final_state);
}

#[derive(Clone, Default, PartialEq, Debug)]
struct Confirming(BTreeMap<String, Entry>);
impl Document for Confirming {
    fn write(
        &mut self,
        _: &str,
        target: &str,
        fields: &BTreeMap<String, Entry>,
    ) -> Result<(), String> {
        if let Some(value) = fields.get("limit") {
            self.0.insert(target.to_string(), value.clone());
        } else if let Some(confirm) = fields.get("confirm") {
            assert_eq!(confirm.source.author, PERSON);
            let current = self.0.get_mut(target).ok_or("Missing limit")?;
            current.source.pending = false;
            current.source.confirmation =
                Some(open_pipe_stress_canonical_json::model::Confirmation {
                    by: PERSON,
                    change: "confirm".into(),
                });
        } else {
            return Err("unknown change".into());
        }
        Ok(())
    }
    fn validate(&self) -> Result<(), String> {
        Ok(())
    }
}
#[test]
fn confirmation_cannot_migrate_to_a_different_limit_when_undoing_a_request() {
    let args = json!({"target":"rule","values":{"confirm":true}});
    let confirm = json!({"id":"confirm","operation":"confirm_limit","arguments":args});
    let list = catalogue_with(&[
        json!({"name":"confirm_limit","description":"Confirm the chosen limit",
        "effect":{"action":"other","fields":["confirm"]},"example":args}),
    ]);
    let mut h = History::new(
        Editor::new(
            &list,
            example_model::example_document(),
            Confirming::default(),
        )
        .unwrap(),
    );
    h.apply(TOOL, "initial", &limit("rule", 100.).to_string())
        .unwrap();
    let base = h.other().clone();
    let mixed = json!([limit("rule", 80.), force(900.)]);
    h.apply(TOOL, "change", &mixed.to_string()).unwrap();
    h.apply(PERSON, "confirm", &confirm.to_string()).unwrap();
    let state = |h: &History<Confirming>| {
        (
            h.model().stored().to_owned(),
            h.other().clone(),
            json!(h.steps().collect::<Vec<_>>()),
        )
    };
    let both = state(&h);
    assert!(!h.other().0["rule"].source.pending);
    assert!(h.other().0["rule"].source.confirmation.is_some());
    let failed = h
        .travel(PERSON, "back", Travel::UndoRequest(2))
        .unwrap_err();
    assert!(failed.contains("Step 3"), "{failed}");
    assert_eq!(state(&h), both);
    h.travel(PERSON, "resolve", Travel::Undo).unwrap();
    h.travel(TOOL, "back", Travel::UndoRequest(2)).unwrap();
    assert_eq!(h.other(), &base);
    assert!(h.other().0["rule"].source.pending);
    assert!(h.other().0["rule"].source.confirmation.is_none());
    assert!(h.travel(PERSON, "skip", Travel::RedoStep(3)).is_err());
    h.travel(TOOL, "restore", Travel::Redo).unwrap();
    h.travel(PERSON, "restore", Travel::Redo).unwrap();
    assert_eq!(state(&h), both);
}

#[test]
fn a_provider_can_separate_independent_fields_on_one_target_and_bind_a_confirmation() {
    #[derive(Clone, Default, Debug, PartialEq)]
    struct Pair {
        rules: Confirming,
        caption: Option<Entry>,
    }
    impl Document for Pair {
        fn history_key(_: &str, target: &str, field: &str) -> (String, String) {
            let group = if field == "confirm" { "limit" } else { field };
            (target.into(), group.into())
        }
        fn write(
            &mut self,
            op: &str,
            target: &str,
            fields: &BTreeMap<String, Entry>,
        ) -> Result<(), String> {
            if let Some(entry) = fields.get("caption") {
                self.caption = Some(entry.clone());
                Ok(())
            } else {
                self.rules.write(op, target, fields)
            }
        }
        fn validate(&self) -> Result<(), String> {
            self.rules.validate()
        }
    }
    let caption = json!({"target":"rule","values":{"caption":"First value"}});
    let confirm = json!({"target":"rule","values":{"confirm":true}});
    let list = catalogue_with(&[
        json!({"name":"confirm_limit","description":"Confirm a limit","effect":{"action":"other","fields":["confirm"]},"example":confirm}),
        json!({"name":"change_caption","description":"Change a caption","effect":{"action":"other","fields":["caption"]},"example":caption}),
    ]);
    let mut h = History::new(
        Editor::new(&list, example_model::example_document(), Pair::default()).unwrap(),
    );
    h.apply(TOOL, "before", &limit("rule", 100.).to_string())
        .unwrap();
    let mut first = limit("rule", 91.);
    first["id"] = json!("first");
    h.apply(
        TOOL,
        "change",
        &json!([first, limit("rule", 80.)]).to_string(),
    )
    .unwrap();
    let caption = json!({"id":"describe","operation":"change_caption","arguments":caption});
    h.apply(PERSON, "separate", &caption.to_string()).unwrap();
    let confirm = json!({"id":"confirm","operation":"confirm_limit","arguments":confirm});
    h.apply(PERSON, "confirmed", &confirm.to_string()).unwrap();
    let after = h.other().clone();
    h.travel(PERSON, "only caption", Travel::UndoStep(3))
        .unwrap();
    assert_eq!(h.other().caption, None);
    assert_eq!(h.other().rules, after.rules);
    h.travel(TOOL, "restore", Travel::RedoStep(3)).unwrap();
    assert_eq!(h.other(), &after);
    assert_eq!(
        h.travel(TOOL, "back", Travel::UndoRequest(2)).unwrap_err(),
        "Step 4 depends on rule.confirm"
    );
    assert_eq!(h.other(), &after);
    h.travel(PERSON, "resolve", Travel::Undo).unwrap();
    h.travel(PERSON, "back", Travel::UndoRequest(2)).unwrap();
    assert_eq!(h.other().caption, after.caption);
    assert!(h.other().rules.0["rule"].source.pending);
    h.travel(PERSON, "restore", Travel::Redo).unwrap();
    h.travel(PERSON, "restore", Travel::Redo).unwrap();
    assert_eq!(h.other(), &after);
}

#[test]
fn an_accepted_offer_keeps_its_proposal_when_an_independent_request_is_undone() {
    let list = catalogue();
    let mut h = history(&list);
    h.apply(TOOL, "first", &label("end", "East").to_string())
        .unwrap();
    let at = h.model().state_id();
    let offer = list.operation("use_offered_value").unwrap();
    let text = json!({"id":"offer","operation":offer.name,"arguments":offer.example}).to_string();
    let original = h.apply(TOOL, "later", &text).unwrap();
    let after = state(&h);
    h.travel(PERSON, "one", Travel::UndoRequest(1)).unwrap();
    let entry = h.model().get("node").unwrap().fields["number"]
        .entered
        .as_ref()
        .unwrap();
    assert_eq!(
        entry.source.origin,
        Origin::Proposed {
            proposal: format!("{at}:node.number")
        }
    );
    assert_eq!(entry, &original[0].entries["number"]);
    assert!(entry.source.pending);
    h.travel(PERSON, "back", Travel::Redo).unwrap();
    assert_eq!(state(&h), after);
}

#[test]
fn a_slot_edit_cannot_follow_its_name_into_a_different_document() {
    #[derive(Clone, Debug, Default, PartialEq)]
    struct Draft {
        name: Option<Entry>,
        slots: BTreeMap<String, Entry>,
    }
    impl Document for Draft {
        fn history_key(operation: &str, target: &str, _: &str) -> (String, String) {
            (operation.into(), target.into())
        }

        fn history_parent(operation: &str, _: &str, _: &str) -> Option<(String, String)> {
            (operation != "replace").then(|| ("replace".into(), "rule_pack".into()))
        }

        fn write(&mut self, operation: &str, target: &str, fields: &BTreeMap<String, Entry>) -> Result<(), String> {
            if operation == "replace" {
                self.name = Some(fields["text"].clone());
                self.slots.clear();
            } else if operation == "confirm_draft" {
                let draft = self.name.as_mut().ok_or("No draft")?;
                draft.source.pending = false;
                draft.source.confirmation = Some(open_pipe_stress_canonical_json::model::Confirmation {
                    by: PERSON, change: "confirm".into(),
                });
            } else {
                self.slots.insert(target.into(), fields["limit"].clone());
            }
            Ok(())
        }

        fn validate(&self) -> Result<(), String> {
            Ok(())
        }
    }
    let replace = |name| json!({"target":"rule_pack","values":{"text":name}});
    let confirm = json!({"target":"rule_pack","values":{"confirm":true}});
    let list = catalogue_with(&[
        json!({"name":"replace","description":"Replace the entire draft",
            "effect":{"action":"other","fields":["text"]},"example":replace("first")}),
        json!({"name":"confirm_draft","description":"Confirm the draft",
            "effect":{"action":"other","fields":["confirm"]},"example":confirm}),
    ]);
    let mut h = History::new(Editor::new(&list, example_model::example_document(), Draft::default()).unwrap());
    let write = |name| json!({"id":"whole","operation":"replace","arguments":replace(name)});
    h.apply(PERSON, "start", &write("first").to_string()).unwrap();
    h.apply(TOOL, "swap", &json!([write("second"), force(900.)]).to_string()).unwrap();
    h.apply(TOOL, "limit", &limit("rule_pack", 80.).to_string()).unwrap();
    h.apply(PERSON, "other", &limit("independent", 25.).to_string()).unwrap();

    // Why: The two slots depend on the replacement, never on one another.
    let untouched = h.other().slots["independent"].clone();
    h.travel(PERSON, "single", Travel::UndoStep(3)).unwrap();
    assert_eq!(h.other().slots, BTreeMap::from([("independent".into(), untouched)]));
    h.travel(PERSON, "single", Travel::RedoStep(3)).unwrap();
    let snapshot = |h: &History<Draft>| (h.model().stored().to_owned(), h.other().clone(), json!(h.steps().collect::<Vec<_>>()));
    let before = snapshot(&h);
    let reason = h.travel(PERSON, "group", Travel::UndoRequest(2)).unwrap_err();
    assert_eq!(reason, "Step 3 depends on rule_pack.limit");
    assert_eq!(snapshot(&h), before);

    h.travel(PERSON, "remove", Travel::UndoStep(3)).unwrap();
    assert_eq!(h.travel(PERSON, "group", Travel::UndoRequest(2)).unwrap_err(),
        "Step 4 depends on independent.limit");
    h.travel(PERSON, "remove", Travel::UndoStep(4)).unwrap();
    h.travel(PERSON, "group", Travel::UndoRequest(2)).unwrap();
    assert_eq!(h.other().name.as_ref().unwrap().value, Datum::Text("first".into()));
    let earlier = snapshot(&h);
    assert!(h.travel(PERSON, "slot", Travel::RedoStep(3)).is_err());
    assert_eq!(snapshot(&h), earlier);
    h.travel(PERSON, "group", Travel::Redo).unwrap();
    h.travel(PERSON, "slot", Travel::RedoStep(3)).unwrap();
    h.travel(PERSON, "slot", Travel::RedoStep(4)).unwrap();
    assert_eq!(snapshot(&h), before);

    // Why: Confirming an assistant replacement does not itself replace the pack.
    let mut h = History::new(Editor::new(&list, example_model::example_document(), Draft::default()).unwrap());
    h.apply(TOOL, "draft", &write("first").to_string()).unwrap();
    let confirm = json!({"id":"confirm","operation":"confirm_draft","arguments":confirm});
    h.apply(PERSON, "confirm", &confirm.to_string()).unwrap();
    h.apply(PERSON, "slot", &limit("x", 40.).to_string()).unwrap();
    let confirmed = snapshot(&h);
    h.travel(PERSON, "undo", Travel::UndoStep(2)).unwrap();
    assert!(h.other().name.as_ref().unwrap().source.pending);
    assert_eq!(h.other().slots, confirmed.1.slots);
    h.travel(PERSON, "redo", Travel::RedoStep(2)).unwrap();
    assert_eq!(snapshot(&h), confirmed);

    // Why: An edit in an old draft must not block an unrelated edit on its replacement.
    let load = h.model().stored().to_owned();
    h.apply(TOOL, "mixed", &json!([force(800.), limit("x", 80.)]).to_string()).unwrap();
    h.apply(PERSON, "new", &write("second").to_string()).unwrap();
    h.apply(PERSON, "limit", &limit("x", 60.).to_string()).unwrap();
    let latest = snapshot(&h);
    h.travel(PERSON, "undo", Travel::UndoRequest(4)).unwrap();
    assert_eq!(h.model().stored(), load);
    assert_eq!(*h.other(), latest.1);
    h.travel(PERSON, "redo", Travel::Redo).unwrap();
    assert_eq!(snapshot(&h), latest);

    // Why: A replacement within a batch separates old slots from new ones in call order.
    for replace_first in [false, true] {
        let mut h = History::new(Editor::new(&list, example_model::example_document(), Draft::default()).unwrap());
        h.apply(PERSON, "start", &write("one").to_string()).unwrap();
        h.apply(TOOL, "slot", &limit("x", 10.).to_string()).unwrap();
        let mut batch = [limit("x", 20.), write("two")];
        if replace_first { batch.reverse(); }
        h.apply(PERSON, "batch", &json!(batch).to_string()).unwrap();
        let before = snapshot(&h);
        let result = h.travel(PERSON, "undo", Travel::UndoStep(2));
        if replace_first {
            result.unwrap();
            assert_eq!(*h.other(), before.1);
            h.travel(PERSON, "redo", Travel::RedoStep(2)).unwrap();
        } else {
            assert_eq!(result.unwrap_err(), "Step 3 depends on x.limit");
        }
        assert_eq!(snapshot(&h), before);
        h.travel(PERSON, "undo", Travel::UndoStep(3)).unwrap();
        h.apply(PERSON, "other", &limit("y", 30.).to_string()).unwrap();
        let prior = snapshot(&h);
        assert_eq!(h.travel(PERSON, "redo", Travel::RedoStep(3)).unwrap_err(), "Step 4 depends on y.limit");
        assert_eq!(snapshot(&h), prior);
    }
}
