#[path = "support/editor.rs"]
mod fixture;
#[path = "support/isolated.rs"]
mod isolated;
use fixture::document;
#[path = "support/opened_records.rs"]
mod opened_records;
use open_pipe_stress_canonical_json::binary64::engineering::Canonical;
use open_pipe_stress_canonical_json::model::{Author, Datum, Entry, Model, Origin};
use open_pipe_stress_operation_applier::editor::{Action, Catalogue, Change, Document, Editor};
use serde_json::{json, Value};
use std::cell::Cell;
use std::collections::BTreeMap;
use std::fs;
use std::path::PathBuf;
use std::rc::Rc;
use std::sync::atomic::{AtomicUsize, Ordering};

struct Resources(PathBuf);

impl Resources {
    fn new() -> Self {
        let files = Self::empty();
        for (name, raw) in isolated::expansions() {
            fs::write(files.0.join(name), raw).unwrap();
        }
        files
    }

    fn empty() -> Self {
        static N: AtomicUsize = AtomicUsize::new(0);
        let number = N.fetch_add(1, Ordering::Relaxed);
        let directory = std::env::temp_dir().join(format!(
            "swbpipe-test-operations-{}-{number}",
            std::process::id()
        ));
        fs::create_dir(&directory).unwrap();
        Self(directory)
    }

    fn write(&self, name: &str, definition: &Value) {
        fs::write(self.0.join(name), definition.to_string()).unwrap();
    }

    fn open(&self) -> Result<Catalogue, String> {
        Catalogue::discover(&self.0)
    }
}

impl Drop for Resources {
    fn drop(&mut self) {
        fs::remove_dir_all(&self.0).unwrap();
    }
}

fn fixture_names(list: &Catalogue) -> Vec<&str> {
    let (linked, ordinary): (Vec<_>, Vec<_>) = list
        .operations()
        .partition(|op| matches!(op.effect, Action::Expand { .. }));
    let mut expected: Vec<_> = isolated::expansions().map(|(file, _)| file).collect();
    expected.sort();
    assert_eq!(
        linked
            .iter()
            .map(|op| PathBuf::from(format!("{}.json", op.name)))
            .collect::<Vec<_>>(),
        expected
    );
    ordinary.into_iter().map(|op| op.name.as_str()).collect()
}

fn placement() -> Value {
    serde_json::from_str(include_str!("fixtures/contributions/placement.json")).unwrap()
}

fn limit() -> Value {
    serde_json::from_str(include_str!("fixtures/contributions/limit.json")).unwrap()
}

fn example(definition: &Value) -> Value {
    json!({"id":definition["name"],"operation":definition["name"],"arguments":definition["example"]})
}

#[derive(Clone, Default)]
struct Limit {
    entry: Option<Entry>,
    checks: Rc<Cell<u32>>,
}

impl Document for Limit {
    fn write(
        &mut self,
        operation: &str,
        target: &str,
        entries: &BTreeMap<String, Entry>,
    ) -> Result<(), String> {
        let field = match (operation, target) {
            ("set_limit", "item") => "limit",
            (_, "limit-1") if entries.contains_key("limit") => "limit",
            (_, "rule_pack") if entries.contains_key("text") => "text",
            _ => return Err("Unknown test target".into()),
        };
        self.entry = Some(entries[field].clone());
        Ok(())
    }

    fn validate(&self) -> Result<(), String> {
        self.checks.set(self.checks.get() + 1);
        if let Some(entry) = &self.entry {
            let positive = matches!(&entry.value,Datum::Quantity(q)if q.value>0. && q.unit=="MPa");
            if !positive && !matches!(entry.value, Datum::Text(_)) {
                return Err("Expected a positive limit in MPa".into());
            }
        }
        Ok(())
    }
}

#[test]
fn omitted_or_repeated_declarations_and_undeclared_writes_are_not_available() {
    let files = Resources::empty();
    assert!(Catalogue::discover(&files.0.join("missing")).is_err());
    assert!(files
        .open()
        .unwrap_err()
        .contains("No operation declarations"));
    let files = Resources::new();
    files.write("first.json", &placement());
    files.write("duplicate.json", &placement());
    assert!(files.open().unwrap_err().contains("Duplicate operation"));
    fs::remove_file(files.0.join("duplicate.json")).unwrap();
    assert_eq!(fixture_names(&files.open().unwrap()).len(), 1);
    let mut missing = placement();
    missing.as_object_mut().unwrap().remove("example");
    files.write("first.json", &missing);
    assert!(files.open().is_err());
    for (pointer, replacement) in [
        ("/name", json!("")),
        ("/name", json!("4invalid")),
        ("/name", json!("name/segment")),
        ("/name", json!("nameé")),
        ("/name", json!(" good")),
        ("/description", json!(" ")),
        ("/effect/record", json!("unknown")),
        ("/effect/fields", json!(["family", "family"])),
        ("/effect/fields", json!(["kept"])),
        ("/example/values", json!({})),
        ("/example/values", json!({"origin":"claimed"})),
        ("/effect/action", json!("write_file")),
        ("/example/target", json!(" ")),
    ] {
        let mut spec = placement();
        *spec.pointer_mut(pointer).unwrap() = replacement;
        files.write("first.json", &spec);
        assert!(files.open().is_err(), "{pointer}");
    }
    for fields in [json!([""]), json!(["limit", "limit"]), json!([])] {
        let mut spec = limit();
        spec["effect"]["fields"] = fields;
        files.write("first.json", &spec);
        assert!(files.open().is_err());
    }
    fs::write(files.0.join("first.json"), [255]).unwrap();
    assert!(files.open().is_err());
    fs::write(files.0.join("first.json"), r#"{"name":"one","name":"two"}"#).unwrap();
    assert!(files.open().unwrap_err().contains("DUPLICATE-KEY"));
    fs::remove_file(files.0.join("first.json")).unwrap();
    files.write("wrong.txt", &placement());
    assert!(files
        .open()
        .unwrap_err()
        .contains("Unexpected operation resource"));
    fs::remove_file(files.0.join("wrong.txt")).unwrap();
    fs::create_dir(files.0.join("folder.json")).unwrap();
    assert!(files
        .open()
        .unwrap_err()
        .contains("Unexpected operation resource"));
}

#[test]
fn independent_additions_are_listed_applied_and_removed_by_file() {
    let files = Resources::new();
    files.write("b.json", &placement());
    let set = example(&limit());
    let place = example(&placement());
    let no_other = Resources::new();
    no_other.write("only.json", &limit());
    let other = no_other.open().unwrap();
    let mut editor = Editor::new(&other, document(), ()).unwrap();
    assert_eq!(
        editor
            .apply(Author::Person, "trial", &set.to_string())
            .unwrap_err(),
        "No second document is open"
    );
    for stage in 0..=4 {
        match stage {
            1 => files.write("a.json", &limit()),
            2 => fs::remove_file(files.0.join("b.json")).unwrap(),
            3 => files.write("b.json", &placement()),
            4 => fs::remove_file(files.0.join("a.json")).unwrap(),
            _ => {}
        }
        let available = files.open().unwrap();
        let names = fixture_names(&available);
        let want = match stage {
            0 | 4 => vec!["place"],
            2 => vec!["set_limit"],
            _ => vec!["place", "set_limit"],
        };
        assert_eq!(names, want);
        for author in [Author::Assistant, Author::Person] {
            let mut editor = Editor::new(&available, document(), Limit::default()).unwrap();
            let input = editor.model().stored().to_owned();
            let mut calls = Vec::new();
            for (name, call) in [("place", &place), ("set_limit", &set)] {
                if names.contains(&name) {
                    let declaration = available.operation(name).unwrap();
                    assert_eq!(
                        Canonical::parse(&serde_json::to_string(&declaration.example).unwrap())
                            .unwrap(),
                        Canonical::parse(&call["arguments"].to_string()).unwrap()
                    );
                    calls.push(call.clone());
                } else {
                    assert_eq!(
                        editor.apply(author, "gone", &call.to_string()).unwrap_err(),
                        format!("Unknown operation {name}")
                    );
                    assert_eq!(editor.model().stored(), input);
                    assert!(editor.other().entry.is_none());
                }
            }
            let wire = serde_json::to_string(&calls).unwrap();
            let preview = editor.check(author, "one", &wire).unwrap();
            assert_eq!(editor.model().stored(), input);
            assert!(editor.other().entry.is_none());
            let applied = editor.apply(author, "one", &wire).unwrap();
            assert_eq!(applied, preview);
            assert_eq!(applied.len(), calls.len());
            let support = editor.model().get("support").unwrap();
            assert_eq!(support.kept, document().get("support").unwrap().kept);
            if names.contains(&"place") {
                assert_eq!(support.text("hanger_type"), Some("constant_effort_support"));
                assert_eq!(support.text("family"), Some("constant_effort_support"));
                for (name, value, unit) in [("constant_load", 1.2, "kN"), ("travel", 85., "mm")] {
                    let q = support.quantity(name).unwrap();
                    assert_eq!((q.value, q.unit.as_str()), (value, unit));
                    assert_eq!(
                        support.fields[name]
                            .entered
                            .as_ref()
                            .unwrap()
                            .source
                            .pending,
                        author == Author::Assistant
                    );
                }
            } else {
                assert_eq!(editor.model().stored(), input)
            }
            assert_eq!(
                Model::open(editor.model().stored()).unwrap().records(),
                editor.model().records()
            );
            if names.contains(&"set_limit") {
                let value = editor.other().entry.as_ref().unwrap();
                assert_eq!(value.source.author, author);
                assert_eq!(value.source.pending, author == Author::Assistant);
                assert!(
                    matches!(&value.value,Datum::Quantity(q) if q.value == 37. && q.unit == "MPa")
                );
                assert_eq!(editor.other().checks.get(), 3);
            } else {
                assert!(editor.other().entry.is_none());
                assert_eq!(editor.other().checks.get(), 1)
            }
        }
    }
}

#[test]
fn a_bad_intermediate_edit_cannot_be_repaired_later_in_a_batch() {
    let files = Resources::new();
    files.write("place.json", &placement());
    files.write("limit.json", &limit());
    let operations = files.open().unwrap();
    let call = example(&placement());
    let set = example(&limit());
    let mut bad_model = call.clone();
    bad_model["id"] = json!("bad-member");
    bad_model["arguments"]["values"]["travel"]["unit"] = json!("Pa");
    let mut bad_limit = set.clone();
    bad_limit["id"] = json!("bad-limit");
    bad_limit["arguments"]["values"]["limit"]["value"] = json!(-1);
    let mut foreign = set.clone();
    foreign["arguments"]["target"] = json!("new");
    let mut forged = call.clone();
    forged["arguments"]["values"]["kept"] = json!(["x"]);
    for author in [Author::Person, Author::Assistant] {
        let mut editor = Editor::new(&operations, document(), Limit::default()).unwrap();
        let before = editor.model().stored().to_owned();
        for (script, checks) in [
            (bad_model.clone(), 0),
            (bad_limit.clone(), 1),
            (foreign.clone(), 0),
            (forged.clone(), 0),
            (json!([set, bad_model]), 1),
            (json!([call, bad_limit]), 1),
            (json!([set, forged]), 1),
            (json!([bad_limit, set]), 1),
            (json!([bad_model, call]), 0),
            (json!([call, foreign]), 0),
        ] {
            let seen = editor.other().checks.get();
            let text = script.to_string();
            let reason = editor.check(author, "group", &text).unwrap_err();
            assert_eq!(editor.apply(author, "group", &text).unwrap_err(), reason);
            assert_eq!(editor.model().stored(), before);
            assert!(editor.other().entry.is_none());
            assert_eq!(editor.other().checks.get() - seen, 2 * checks);
        }
    }
}

#[test]
fn an_invalid_second_document_is_refused_before_editing() {
    let files = Resources::new();
    files.write("limit.json", &limit());
    let list = files.open().unwrap();
    let model = document();
    let invalid = Limit {
        entry: model.get("node").unwrap().fields["x"].entered.clone(),
        ..Limit::default()
    };
    assert_eq!(
        Editor::new(&list, model, invalid).err().unwrap(),
        "Expected a positive limit in MPa"
    );
    let mut bad = limit();
    bad["example"]["values"] = json!({"other":{"value":1,"unit":"m"}});
    files.write("limit.json", &bad);
    assert!(files.open().unwrap_err().contains("Arguments do not match"));
}

#[path = "support/example_model.rs"]
mod example_model;
use example_model::example_document;

fn comparable(mut data: Value) -> Value {
    fn visit(node: &mut Value) {
        match node {
            Value::Array(list) => list.iter_mut().for_each(visit),
            Value::Object(fields) => {
                for key in [
                    "approval",
                    "acceptance",
                    "requires_user_acceptance",
                    "accepted",
                    "acceptance_record",
                ] {
                    assert!(!fields.contains_key(key), "Unexpected {key} in {fields:?}");
                }
                if let Some(Value::Object(source)) = fields.get_mut("source") {
                    source.remove("author");
                    source.remove("pending");
                    source.remove("confirmation");
                    if source["origin"]["kind"] == "entered_by_assistant" {
                        source["origin"]["kind"] = json!("entered");
                    }
                }
                fields.values_mut().for_each(visit);
            }
            _ => {}
        }
    }
    visit(&mut data);
    data
}

#[test]
fn shipped_operations_and_examples_match_the_package() {
    let (directory, expected) = match std::env::var("SWBPIPE_EXPECTED_OPERATIONS") {
        Ok(data) => {
            let dir = std::env::current_exe()
                .unwrap()
                .parent()
                .unwrap()
                .join("declarations");
            let expected: BTreeMap<String, Value> = serde_json::from_str(&data).unwrap();
            (dir, expected)
        }
        Err(_) => {
            let dir = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("declarations");
            let expected = fs::read_dir(&dir)
                .unwrap()
                .map(Result::unwrap)
                .filter(|item| item.file_name() != ".DS_Store")
                .map(|item| {
                    let spec: Value =
                        serde_json::from_slice(&fs::read(item.path()).unwrap()).unwrap();
                    (spec["name"].as_str().unwrap().to_string(), spec)
                })
                .collect();
            (dir, expected)
        }
    };
    let list = Catalogue::discover(&directory).unwrap();
    let names: Vec<_> = list.operations().map(|op| &op.name).collect();
    assert_eq!(names, expected.keys().collect::<Vec<_>>());
    let embedded = Catalogue::from_resources(
        fs::read_dir(&directory)
            .unwrap()
            .map(Result::unwrap)
            .filter(|item| item.file_name() != ".DS_Store")
            .map(|item| {
                (
                    item.file_name().into(),
                    fs::read_to_string(item.path()).unwrap(),
                )
            }),
    )
    .unwrap();
    assert_eq!(
        json!(embedded.operations().collect::<Vec<_>>()),
        json!(list.operations().collect::<Vec<_>>())
    );
    let mut results = BTreeMap::new();
    for actor in [Author::Person, Author::Assistant] {
        for op in list.operations() {
            assert!(std::ptr::eq(list.operation(&op.name).unwrap(), op));
            let expected = Canonical::parse(&expected[&op.name].to_string()).unwrap();
            let offered = Canonical::parse(&serde_json::to_string(op).unwrap()).unwrap();
            assert_eq!(offered, expected);
            let original = example_document();
            let mut sources = opened_records::sources();
            sources.layout(&["bound-pipe", "next-row"]).unwrap();
            let mut editor = Editor::new(&list, original.clone(), Limit::default())
                .unwrap()
                .with_sources(sources);
            let arguments = serde_json::to_value(&op.example).unwrap();
            let input = json!({"id":"single","operation":op.name,"arguments":arguments});
            let call = input.to_string();
            comparable(input.clone());
            let mut direct = editor.clone();
            let mut as_batch = editor.clone();
            let checked = editor.check(actor, "single", &call).unwrap();
            assert_eq!(editor.model().stored(), original.stored());
            assert!(editor.other().entry.is_none());
            let change = editor.apply(actor, "single", &call).unwrap();
            assert_eq!(
                serde_json::to_vec(&checked).unwrap(),
                serde_json::to_vec(&change).unwrap()
            );
            let batch = as_batch
                .apply(actor, "single", &json!([input]).to_string())
                .unwrap();
            assert_eq!(
                serde_json::to_vec(&change).unwrap(),
                serde_json::to_vec(&batch).unwrap()
            );
            assert_eq!(editor.model().stored(), as_batch.model().stored());
            assert_eq!(editor.other().entry, as_batch.other().entry);
            let reopened = Model::open(editor.model().stored()).unwrap();
            assert_eq!(reopened.stored(), editor.model().stored());
            assert_eq!(reopened.state_id(), editor.model().state_id());
            let effect =
                comparable(json!({"model":reopened.records(),"other":editor.other().entry}));
            if actor == Author::Person {
                assert!(results.insert(op.name.clone(), effect).is_none());
            } else {
                assert_eq!(
                    results.remove(&op.name).unwrap(),
                    effect,
                    "actor effects for {}",
                    op.name
                );
            }
            comparable(json!(change));
            assert_eq!(change.len(), 1);
            assert_eq!(change[0].operation, op.name);
            assert_eq!(change[0].author, actor);
            assert_eq!(change[0].request, "single");
            let receipt = &change[0];
            assert_eq!(receipt.target, arguments["target"]);
            if let Some(entered) = arguments["values"].as_object() {
                for (key, asked) in entered {
                    assert_eq!(
                        &json!(receipt.entries[key].value),
                        asked,
                        "{} {key}",
                        op.name
                    );
                }
            }
            for pair in &receipt.records {
                if let Some(prior) = &pair.before {
                    assert_eq!(Some(&prior.record), original.get(&prior.record.id));
                }
                if let Some(next) = &pair.after {
                    assert_eq!(Some(&next.record), reopened.get(&next.record.id));
                }
                if let (Some(prior), Some(next)) = (&pair.before, &pair.after) {
                    assert_eq!(prior.record.id, next.record.id);
                    assert_eq!(prior.record.kept, next.record.kept);
                }
            }
            if let Action::Expand { .. } = op.effect {
                let edit = receipt.expansion.as_ref().unwrap();
                assert!(!edit.operations.is_empty());
                assert!(receipt.entries.is_empty());
                assert!(!receipt.records.is_empty());
                let mut ids = Vec::new();
                for part in &edit.operations {
                    let child = &part.change;
                    let call = json!({"id":child.id,"operation":child.operation,"arguments":part.arguments});
                    let changes = direct.apply(actor, "single", &call.to_string()).unwrap();
                    assert_eq!(changes.as_slice(), std::slice::from_ref(child));
                    for (key, entry) in &child.entries {
                        assert_eq!(
                            direct.model().get(&child.target).unwrap().fields[key]
                                .entered
                                .as_ref(),
                            Some(entry)
                        );
                    }
                    for row in &child.records {
                        let id = &row
                            .before
                            .as_ref()
                            .or(row.after.as_ref())
                            .unwrap()
                            .record
                            .id;
                        if !ids.contains(&id)
                            && (original.get(id).is_some() || reopened.get(id).is_some())
                        {
                            ids.push(id);
                        }
                    }
                }
                let reported: Vec<_> = receipt
                    .records
                    .iter()
                    .map(|row| {
                        &row.before
                            .as_ref()
                            .or(row.after.as_ref())
                            .unwrap()
                            .record
                            .id
                    })
                    .collect();
                assert_eq!(reported, ids);
                assert_eq!(direct.model().stored(), reopened.stored());
            } else if let Action::Delete { .. } = op.effect {
                assert!(receipt.entries.is_empty());
                assert!(editor.model().get(&receipt.target).is_none());
                let removed = &receipt.records[0];
                assert!(removed.after.is_none());
                assert_eq!(
                    &removed.before.as_ref().unwrap().record,
                    original.get(&receipt.target).unwrap()
                );
            } else if matches!(
                op.effect,
                Action::ClearSetting {} | Action::ClearFields { .. }
            ) {
                let args = serde_json::to_value(&op.example).unwrap();
                assert!(receipt.entries.is_empty());
                let changed = &receipt.records[0];
                let prior = &changed.before.as_ref().unwrap().record;
                let keys = match (&op.effect, args["field"].as_str()) {
                    (_, Some(key)) => vec![key],
                    (Action::ClearFields { fields, .. }, None) => fields
                        .iter()
                        .map(String::as_str)
                        .filter(|key| prior.entered(key).is_some())
                        .collect(),
                    _ => panic!("A single setting example must name its field"),
                };
                assert!(!keys.is_empty());
                for field in keys {
                    assert!(prior.entered(field).is_some());
                    assert!(changed
                        .after
                        .as_ref()
                        .unwrap()
                        .record
                        .entered(field)
                        .is_none());
                    assert!(editor
                        .model()
                        .get(&receipt.target)
                        .unwrap()
                        .entered(field)
                        .is_none());
                }
            } else {
                assert!(!receipt.entries.is_empty());
            }
            for (key, entry) in &change[0].entries {
                if matches!(op.effect, Action::Other { .. }) {
                    assert_eq!(editor.other().entry.as_ref(), Some(entry));
                } else {
                    let row = editor.model().get(&change[0].target).unwrap();
                    assert_eq!(row.fields[key].entered.as_ref(), Some(entry));
                }
            }
        }
        let mut together = Vec::new();
        let mut editor = Editor::new(&list, document(), Limit::default()).unwrap();
        for spec in [placement(), limit()] {
            let kind = spec["name"].as_str().unwrap();
            if expected.contains_key(kind) {
                together.push(example(&spec));
            } else {
                let error = editor
                    .apply(actor, "removed", &example(&spec).to_string())
                    .unwrap_err();
                assert_eq!(error, format!("Unknown operation {kind}"));
                assert_eq!(editor.model().stored(), document().stored());
                assert!(editor.other().entry.is_none());
            }
        }
        if !together.is_empty() {
            let changes = editor
                .apply(actor, "combined", &Value::Array(together).to_string())
                .unwrap();
            assert!(changes
                .iter()
                .all(|change| change.request == "combined" && change.author == actor));
        }
        let row = editor.model().get("support").unwrap();
        assert_eq!(row.kept, document().get("support").unwrap().kept);
        assert_eq!(
            row.text("family"),
            expected
                .contains_key("place")
                .then_some("constant_effort_support")
        );
        assert_eq!(
            row.quantity("travel").map(|q| (q.value, q.unit.as_str())),
            expected.contains_key("place").then_some((85., "mm"))
        );
        assert_eq!(
            editor.other().entry.is_some(),
            expected.contains_key("set_limit")
        );
    }
    assert!(results.is_empty());
}

#[test]
fn finder_metadata_does_not_hide_operations_or_invalid_definitions() {
    let files = Resources::new();
    fs::write(files.0.join(".DS_Store"), [0, 255, 0]).unwrap();
    files.write("placement.json", &placement());
    let list = files.open().unwrap();
    assert_eq!(fixture_names(&list).len(), 1);
    let mut editor = Editor::new(&list, document(), ()).unwrap();
    editor
        .apply(Author::Person, "place", &example(&placement()).to_string())
        .unwrap();
    assert_eq!(
        editor.model().get("support").unwrap().text("hanger_type"),
        Some("constant_effort_support")
    );
    files.write(".broken.json", &json!({}));
    assert!(files.open().is_err());
}

#[test]
fn changing_a_zero_sign_changes_the_stored_value_and_its_author() {
    let files = Resources::new();
    files.write(
        "position.json",
        &json!({
            "name":"position","description":"Set elevation",
            "effect":{"action":"enter","record":"node","fields":["z"]},
            "example":{"target":"node","values":{"z":{"value":0,"unit":"m"}}}
        }),
    );
    let list = files.open().unwrap();
    let mut editor = Editor::new(&list, document(), ()).unwrap();
    for (actor, number, unit, owner) in [
        (Author::Assistant, -0.0_f64, "m", Author::Assistant),
        (Author::Person, -0.0, "m", Author::Assistant),
        (Author::Person, 0.0, "m", Author::Person),
        (Author::Assistant, -0.0, "m", Author::Assistant),
        (Author::Person, -0.0, "mm", Author::Person),
        (Author::Assistant, 0.0, "mm", Author::Assistant),
        (Author::Person, -0.0, "mm", Author::Person),
    ] {
        let text = json!({"id":"z","operation":"position",
            "arguments":{"target":"node","values":{"z":{"value":number,"unit":unit}}}})
        .to_string();
        let old = editor.model().clone();
        let preview = editor.check(actor, "move", &text).unwrap();
        assert_eq!(editor.model().stored(), old.stored());
        let changes = editor.apply(actor, "move", &text).unwrap();
        let reopened = Model::open(editor.model().stored()).unwrap();
        assert_eq!(old.state_id() != reopened.state_id(), actor == owner);
        assert_eq!(old.stored() != reopened.stored(), actor == owner);
        let node = reopened.get("node").unwrap();
        for entry in [
            node.fields["z"].entered.as_ref().unwrap(),
            &preview[0].entries["z"],
            &changes[0].entries["z"],
        ] {
            let Datum::Quantity(q) = &entry.value else {
                panic!("expected a coordinate")
            };
            assert_eq!(q.value.to_bits(), number.to_bits());
            assert_eq!(q.unit, unit);
            assert_eq!(entry.source.author, owner);
            assert_eq!(entry.source.pending, owner == Author::Assistant);
            assert_eq!(
                entry.source.origin,
                match owner {
                    Author::Person => Origin::Entered {},
                    Author::Assistant => Origin::EnteredByAssistant {},
                }
            );
        }
    }
}

#[test]
fn notes_and_confirmations_require_a_named_field_at_discovery() {
    let files = Resources::new();
    for action in ["note", "remove_note", "confirm"] {
        let mut spec = json!({"name":"example", "description":"Field action",
            "effect":{"action":action}, "example":{"target":"node","field":"x"}});
        if action == "note" {
            spec["example"]["note"] = json!("Valid source");
        }
        files.write("field.json", &spec);
        let valid = files.open().unwrap();
        for field in ["", " \t\n"] {
            spec["example"]["field"] = json!(field);
            files.write("field.json", &spec);
            assert!(files.open().is_err(), "{action} accepted {field:?}");
            let mut editor = Editor::new(&valid, document(), ()).unwrap();
            assert!(editor
                .apply(Author::Person, "test", &example(&spec).to_string())
                .unwrap_err()
                .contains("Arguments do not match"));
            assert_eq!(editor.model().stored(), document().stored());
        }
    }
}

#[test]
fn discovery_checks_example_values_against_the_declared_fields() {
    let files = Resources::new();
    let mut spec = json!({"name":"label","description":"Edit node label",
        "effect":{"action":"enter","record":"node","fields":["name","tags","x"]},
        "example":{"target":"node","values":{"name":"end","tags":["side"]}}});
    files.write("label.json", &spec);
    files.open().unwrap();
    for values in [
        json!({"name":true}),
        json!({"tags":"side"}),
        json!({"x":"3"}),
        json!({"x":{"value":1,"unit":"Pa"}}),
        json!({"name":" "}),
    ] {
        spec["example"]["values"] = values;
        files.write("label.json", &spec);
        assert!(files.open().is_err(), "accepted {}", spec["example"]);
    }
}

#[test]
fn a_batch_contains_objects_and_so_do_its_quantities() {
    let files = Resources::new();
    let p = placement();
    files.write(
        "place.json",
        &json!([p["name"], p["description"], p["effect"], p["example"]]),
    );
    assert!(files.open().is_err());
    let mut tuple = p.clone();
    tuple["example"]["values"]["travel"] = json!([85, "mm"]);
    files.write("place.json", &tuple);
    assert!(files.open().is_err());
    files.write("place.json", &p);
    let list = files.open().unwrap();
    let positional = json!(["id", "place", p["example"]]);
    let mut first = example(&p);
    first["id"] = json!("first");
    for author in [Author::Person, Author::Assistant] {
        let mut editor = Editor::new(&list, document(), ()).unwrap();
        for malformed in [positional.clone(), example(&tuple)] {
            for bad in [
                malformed.clone(),
                json!([malformed]),
                json!([first, malformed]),
            ] {
                let wire = bad.to_string();
                let error = editor.check(author, "one", &wire).unwrap_err();
                assert_eq!(editor.apply(author, "one", &wire).unwrap_err(), error);
                assert_eq!(editor.model().stored(), document().stored());
            }
        }
        editor
            .apply(author, "valid", &json!([first]).to_string())
            .unwrap();
        assert_eq!(
            editor
                .model()
                .get("support")
                .unwrap()
                .quantity("travel")
                .unwrap()
                .value,
            85.
        );
    }
}

#[test]
fn discovery_refuses_an_incompatible_create_or_delete_example() {
    let folder = Resources::new();
    let mut spec = json!({"name":"add","description":"Insert a test node",
        "effect":{"action":"create","record":"node"},
        "example":{"target":"B","position":0,"values":{"x":{"value":1,"unit":"m"},
            "y":{"value":2,"unit":"m"},"z":{"value":3,"unit":"m"}}}});
    for kind in ["project", "not-present"] {
        for action in ["create", "delete"] {
            spec["effect"] = json!({"action":action,"record":kind});
            folder.write("example.json", &spec);
            let error = folder.open().unwrap_err();
            assert!(error.contains(if kind == "project" {
                "open project"
            } else {
                "Unknown record kind"
            }));
        }
    }
    spec["effect"] = json!({"action":"create","record":"node"});
    for values in [json!({"x":{"value":2,"unit":"Pa"}}), json!({"kept":true})] {
        let mut malformed = spec.clone();
        malformed["example"]["values"] = values;
        folder.write("example.json", &malformed);
        assert!(folder.open().unwrap_err().contains("Invalid example"));
    }
    let raw = spec
        .to_string()
        .replace("\"position\":0", "\"position\":0.00000000000000000001");
    fs::write(folder.0.join("example.json"), raw).unwrap();
    assert!(folder.open().unwrap_err().contains("EXACT-INTEGER-TOKEN"));
    folder.write("example.json", &spec);
    let list = folder.open().unwrap();
    for author in [Author::Person, Author::Assistant] {
        let mut editor = Editor::new(&list, document(), ()).unwrap();
        let receipt = editor
            .apply(author, "example", &example(&spec).to_string())
            .unwrap();
        assert_eq!(editor.model().records().records[0].id, "B");
        assert_eq!(
            receipt[0].records[0].after.as_ref().unwrap().position,
            Some(0)
        );
    }
}

#[test]
fn only_a_load_can_declare_case_membership_and_the_case_must_be_named() {
    let files = Resources::new();
    for (record, case) in [("node", "case"), ("point_load", " "), ("point_load", "")] {
        for action in ["create", "delete"] {
            let mut example = json!({"target":"item","case":case});
            if action == "create" {
                example["position"] = json!(0);
                example["values"] = json!({"name":"example"});
            }
            let spec = json!({
                "name":"trial","description":"Test a case association",
                "effect":{"action":action,"record":record},"example":example
            });
            files.write("case.json", &spec);
            assert!(files.open().unwrap_err().contains("Arguments do not match"));
        }
    }
}

#[test]
fn a_contributed_entry_cannot_overwrite_a_weight_source_or_its_decision() {
    let files = Resources::new();
    for name in [
        "bare_basis",
        "conversion_basis",
        "conversion_gravity",
        "imported_weight",
        "section_weight",
    ] {
        let spec = json!({"name":"write","description":"Try a reserved field",
          "effect":{"action":"enter","record":"pipe","fields":["name",name]},
          "example":{"target":"pipe","values":{"name":"Test"}}});
        files.write("edit.json", &spec);
        assert!(files.open().is_err(), "published {name}");
    }
}

#[test]
fn declarations_need_unpadded_identities_and_a_create_example_with_entered_fields() {
    let files = Resources::new();
    let mut place = placement();
    place["example"]["target"] = json!(" support");
    files.write("one.json", &place);
    assert!(files.open().is_err());
    let mut spec = json!({"name":"attach","description":"Apply a force",
        "effect":{"action":"create","record":"point_load"},
        "example":{"target":"load","position":0,"case":"case ","values":{"node":"end"}}});
    files.write("one.json", &spec);
    assert!(files.open().is_err());
    spec["example"]["case"] = json!("case");
    spec["example"]["values"] = json!({});
    files.write("one.json", &spec);
    assert!(files.open().is_err());
    files.write("one.json", &limit());
    let list = files.open().unwrap();
    let mut editor = Editor::new(&list, document(), Limit::default()).unwrap();
    let mut request = example(&limit());
    request["arguments"]["target"] = json!(" item ");
    assert!(editor
        .apply(Author::Person, "bad", &request.to_string())
        .unwrap_err()
        .contains("target"));
    assert!(editor.other().entry.is_none());
}

#[test]
fn a_creation_field_list_limits_examples_entered_values_and_carried_columns() {
    let files = Resources::new();
    let spec = json!({"name":"span","description":"Place a pipe from direct inputs",
        "effect":{"action":"create","record":"pipe","fields":["from_node","to_node"]},
        "example":{"target":"trial","position":0,"carried":[],"values":{"from_node":"origin","to_node":"end"}}});
    files.write("create.json", &spec);
    let list = files.open().unwrap();
    for (pointer, bad) in [
        ("/effect/record", json!(["pipe", "bend"])),
        ("/effect/fields", json!([])),
        (
            "/effect/fields",
            json!(["from_node", "to_node", "from_node"]),
        ),
        ("/effect/fields", json!(["from_node", "to_node", "missing"])),
        ("/effect/fields", json!(["from_node"])),
        ("/example/carried", json!(["material"])),
    ] {
        let mut trial = spec.clone();
        *trial.pointer_mut(pointer).unwrap() = bad;
        files.write("create.json", &trial);
        assert!(files.open().is_err(), "{pointer}");
    }
    let mut editor = Editor::new(&list, document(), ()).unwrap();
    for key in ["values", "carried"] {
        let mut call = example(&spec);
        if key == "values" {
            call["arguments"][key]["material"] = json!("material");
        } else {
            call["arguments"][key] = json!(["material"]);
        }
        let reason = editor
            .apply(Author::Person, "direct", &call.to_string())
            .unwrap_err();
        assert_eq!(reason, "Cannot create pipe with material");
    }
}

#[test]
fn all_record_types_in_a_field_declaration_are_checked_even_beside_a_good_example() {
    let files = Resources::new();
    let good = json!({"name":"edit","description":"Test a named field","effect":{"action":"modify",
        "records":{"node":["name"]}},"example":{"record":"node","target":"node","values":{"name":"New"}}});
    files.write("write.json", &good);
    files.open().unwrap();
    for (kind, fields) in [
        ("support", json!([])),
        ("node", json!(["name", "name"])),
        ("pipe", json!(["kept"])),
        ("assumption", json!(["name"])),
        ("section", json!(["undeclared"])),
        ("pipe", json!(["bare_basis"])),
    ] {
        let mut spec = good.clone();
        spec["effect"]["records"][kind] = fields;
        files.write("write.json", &spec);
        assert!(files.open().is_err(), "{kind}");
    }
    for example in [
        json!({"record":"node","target":"node","values":{"name":true}}),
        json!({"record":"node","target":"node","values":{"name":"A"},"remove":["name"]}),
        json!({"record":"node","target":"node","values":{"name":"A"},"remove":["kept"]}),
        json!({"record":"line","target":"line","values":{"name":"B"}}),
    ] {
        let mut spec = good.clone();
        spec["example"] = example;
        files.write("write.json", &spec);
        assert!(files.open().is_err());
    }
}

#[test]
fn a_contributed_case_edit_uses_the_model_validator_and_the_activation_check() {
    let files = Resources::new();
    let spec = json!({"name":"change_case","description":"Test a per-case edit",
        "effect":{"action":"modify","records":{"case":["loads","pressure_elongation"]}},
        "example":{"record":"case","target":"case","values":{"loads":[]}}});
    files.write("case.json", &spec);
    let catalogue = files.open().unwrap();
    for author in [Author::Person, Author::Assistant] {
        let mut editor = Editor::new(&catalogue, document(), ()).unwrap();
        for invalid in [
            json!({"loads":["node"]}),
            json!({"loads":["absent"]}),
            json!({"pressure_elongation":true}),
        ] {
            let mut trial = example(&spec);
            trial["arguments"]["values"] = invalid;
            assert!(editor.apply(author, "bad", &trial.to_string()).is_err());
            assert_eq!(editor.model().stored(), document().stored());
        }
        let receipt = editor
            .apply(author, "one", &example(&spec).to_string())
            .unwrap();
        assert_eq!(receipt[0].entries["loads"].source.author, author);
        assert_eq!(
            editor
                .model()
                .get("case")
                .unwrap()
                .list("loads")
                .unwrap()
                .len(),
            0
        );
        assert!(editor.model().get("load").is_some());
    }
}

#[test]
fn a_detach_example_checks_both_section_identities_before_editing() {
    let files = Resources::new();
    for (old, new) in [
        (" section", "copy"),
        ("section", " copy"),
        ("", "copy"),
        ("section", ""),
    ] {
        let declaration = json!({"name":"test","description":"Try a detach","effect":{"action":"detach_section"},
            "example":{"target":"pipe","section":old,"copy":new,"position":0}});
        files.write("invalid.json", &declaration);
        assert!(files.open().is_err());
    }
}

#[test]
fn a_provider_can_offer_a_closed_choice_of_record_kinds_for_creation_or_deletion() {
    let folder = Resources::new();
    for action in ["create", "delete"] {
        let mut example = json!({"target":"fitting","record":"bend"});
        if action == "create" {
            example["target"] = json!("part");
            example["position"] = json!(0);
            example["values"] = json!({"radius":{"value":1.,"unit":"m"}});
        }
        let spec = json!({"name":"choose_record","description":"Choose a fitting",
            "effect":{"action":action,"record":["bend","tee"]},"example":example});
        folder.write("choice.json", &spec);
        assert!(folder.open().is_ok());
        for kinds in [
            json!([]),
            json!(["bend", "bend"]),
            json!(["bend", "project"]),
            json!(["bend", "unavailable"]),
            json!(["tee", "valve"]),
            json!("bend"),
        ] {
            let mut invalid = spec.clone();
            invalid["effect"]["record"] = kinds;
            folder.write("choice.json", &invalid);
            assert!(folder.open().is_err(), "{invalid}");
        }
        let mut missing = spec.clone();
        missing["example"].as_object_mut().unwrap().remove("record");
        folder.write("choice.json", &missing);
        assert!(folder.open().is_err());
        let mut wrong = spec.clone();
        wrong["example"]["record"] = json!("other");
        folder.write("choice.json", &wrong);
        assert!(folder.open().is_err());
        if action == "create" {
            let mut different = spec.clone();
            different["example"]["record"] = json!("tee");
            folder.write("choice.json", &different);
            assert!(folder
                .open()
                .unwrap_err()
                .contains("Invalid example for tee.radius"));
        }
    }
}

#[test]
fn a_new_record_choice_cannot_place_a_component_without_a_placement_rule() {
    let folder = Resources::new();
    let spec = json!({"name":"extra_component","description":"Try an unsupported component",
        "effect":{"action":"create","record":["cap","bend"]},
        "example":{"target":"new-cap","record":"cap","position":0,
        "values":{"from_node":"origin","to_node":"end"}}});
    folder.write("extension.json", &spec);
    let list = folder.open().unwrap();
    let request = example(&spec).to_string();
    for who in [Author::Person, Author::Assistant] {
        let mut editor = Editor::new(&list, document(), ()).unwrap();
        let before = editor.model().stored().to_owned();
        let message = editor.check(who, "try", &request).unwrap_err();
        assert!(
            message.contains("No component placement for cap"),
            "{message}"
        );
        assert_eq!(editor.apply(who, "try", &request).unwrap_err(), message);
        assert_eq!(editor.model().stored(), before);
    }
}

#[test]
fn a_declaration_can_retain_the_original_call_shape_while_extending_a_record_choice() {
    let folder = Resources::new();
    let declared = json!({"default":"node","alternatives":["material"]});
    let spec = json!({"name":"extra_record","description":"Choose a record","effect":{"action":"create","record":declared},
        "example":{"target":"new","position":0,"values":{"x":{"value":0.,"unit":"m"}}}});
    folder.write("extra.json", &spec);
    assert!(folder.open().is_ok());
    for invalid in [
        json!({"default":"unknown","alternatives":["node"]}),
        json!({"default":"project","alternatives":["node"]}),
        json!({"default":"node","alternatives":["node"]}),
        json!({"default":"node","alternatives":[]}),
        json!({"default":"node","alternatives":["project"]}),
        json!({"default":"node","alternatives":["material"],"extra":false}),
    ] {
        let mut broken = spec.clone();
        broken["effect"]["record"] = invalid;
        folder.write("extra.json", &broken);
        assert!(folder.open().is_err(), "{broken}");
    }
    let mut update = json!({"name":"enter_text","description":"Label a record","effect":{"action":"modify",
        "default_record":"node","records":{"node":["name"],"section":["name"]}},
        "example":{"target":"node","values":{"name":"A"}}});
    folder.write("extra.json", &update);
    assert!(folder.open().is_ok());
    update["effect"]["default_record"] = json!("material");
    folder.write("extra.json", &update);
    assert!(folder
        .open()
        .unwrap_err()
        .contains("Undeclared default record material"));
}

#[test]
fn an_additional_operation_on_an_action_obeys_the_same_load_checks() {
    let folder = Resources::new();
    let spec = json!({"name":"choose_load_axes","description":"Set the axes",
        "effect":{"action":"enter","record":"point_load","fields":["axes"]},
        "example":{"target":"load","values":{"axes":"model"}}});
    folder.write("axes.json", &spec);
    let list = folder.open().unwrap();
    for who in [Author::Person, Author::Assistant] {
        let mut editor = Editor::new(&list, document(), ()).unwrap();
        let mut step = example(&spec);
        editor.apply(who, "apply", &step.to_string()).unwrap();
        step["arguments"]["values"]["axes"] = json!("local");
        let before = editor.model().stored().to_owned();
        let error = editor.check(who, "invalid", &step.to_string()).unwrap_err();
        assert!(error.contains("local action needs a member"), "{error}");
        assert_eq!(
            editor.apply(who, "invalid", &step.to_string()).unwrap_err(),
            error
        );
        assert_eq!(editor.model().stored(), before);
    }
}

#[test]
fn a_declared_default_is_used_with_a_remove_list_in_examples_and_live_calls() {
    let folder = Resources::new();
    let mut contribution = json!({"name":"replace_labels","description":"Replace the node labels",
        "effect":{"action":"modify","default_record":"node","records":{"node":["name","tags"]}},
        "example":{"target":"end","values":{"tags":["outlet"]},"remove":["name"]}});
    folder.write("labels.json", &contribution);
    let catalogue = folder.open().unwrap();
    for author in [Author::Person, Author::Assistant] {
        let mut editor = Editor::new(&catalogue, document(), ()).unwrap();
        let step = example(&contribution).to_string();
        editor.apply(author, "labels", &step).unwrap();
        let outlet = editor.model().get("end").unwrap();
        assert!(outlet.entered("name").is_none());
        assert_eq!(outlet.list("tags").unwrap(), ["outlet"]);
    }
    contribution["example"]["record"] = Value::Null;
    folder.write("null.json", &contribution);
    fs::remove_file(folder.0.join("labels.json")).unwrap();
    assert!(folder.open().is_err());
    contribution["example"]
        .as_object_mut()
        .unwrap()
        .remove("record");
    contribution["effect"]
        .as_object_mut()
        .unwrap()
        .remove("default_record");
    folder.write("null.json", &contribution);
    assert!(folder.open().is_err());
}

#[test]
fn contributed_edits_check_condition_assignments_and_clear_only_declared_inputs() {
    let mut raw: Value = serde_json::from_str(example_document().stored()).unwrap();
    let author = raw["project"]["source"].clone();
    let field = |value: Value| json!({"entered":{"value":value,"source":author}});
    raw["records"].as_array_mut().unwrap().push(json!({
        "kind":"operating_values","id":"row","source":author,
        "fields":{"condition":field(json!("hot")),"element":field(json!("pipe")),"contents_name":field(json!("Water"))}
    }));
    let original = Model::open(&raw.to_string()).unwrap();
    let folder = Resources::new();
    let invalid = json!({"name":"set_trial_density","description":"Enter a density",
        "effect":{"action":"enter","record":"operating_values","fields":["contents_density"]},
        "example":{"target":"row","values":{"contents_density":{"value":900.,"unit":"kg/m^3"}}}});
    let clear = json!({"name":"clear_trial_inputs","description":"Remove declared values",
        "effect":{"action":"clear_fields","record":"operating_values","fields":["contents_name","contents_density"]},
        "example":{"target":"row"}});
    let unlink = json!({"name":"clear_trial_owner","description":"Attempt to sever the condition link",
        "effect":{"action":"clear_fields","record":"operating_values","fields":["condition"]},
        "example":{"target":"row","field":"condition"}});
    for spec in [&invalid, &clear, &unlink] {
        folder.write(&format!("{}.json", spec["name"].as_str().unwrap()), spec);
    }
    let list = folder.open().unwrap();
    for actor in [Author::Person, Author::Assistant] {
        let mut editor = Editor::new(&list, original.clone(), ()).unwrap();
        let mut bad = example(&invalid);
        bad["arguments"]["values"]["contents_density"]["value"] = json!(-1.);
        for refused in [bad, example(&unlink)] {
            let error = editor
                .check(actor, "input", &refused.to_string())
                .unwrap_err();
            assert_eq!(
                editor
                    .apply(actor, "input", &refused.to_string())
                    .unwrap_err(),
                error
            );
            assert_eq!(editor.model().stored(), original.stored());
        }
        editor
            .apply(actor, "input", &example(&invalid).to_string())
            .unwrap();
        let changed = editor
            .apply(actor, "clear", &example(&clear).to_string())
            .unwrap();
        let before = &changed[0].records[0].before.as_ref().unwrap().record;
        let current = editor.model().get("row").unwrap();
        for key in ["contents_name", "contents_density"] {
            assert!(before.entered(key).is_some());
            assert!(current.entered(key).is_none());
        }
        assert_eq!(current.text("condition"), Some("hot"));
        assert_eq!(current.text("element"), Some("pipe"));
    }
}

#[test]
fn the_check_and_apply_calls_take_only_the_writer_request_and_operations_for_both_documents() {
    fn exercise<'a>(mut editor: Editor<'a, Limit>, actor: Author) {
        let check: fn(&Editor<'a, Limit>, Author, &str, &str) -> Result<Vec<Change>, String> =
            Editor::check;
        let apply: fn(&mut Editor<'a, Limit>, Author, &str, &str) -> Result<Vec<Change>, String> =
            Editor::apply;
        let held = editor.model().stored().to_owned();
        let steps = [example(&placement()), example(&limit())];
        for step in &steps {
            for (key, body) in [
                ("model", serde_json::from_str(&held).unwrap()),
                ("document", json!({"id":"unopened"})),
                ("pack", json!({"limit":{"value":1.,"unit":"MPa"}})),
                ("author", json!("person")),
                ("acceptance", json!("user_initiated_apply_in_local_session")),
                ("requires_user_acceptance", json!(false)),
                ("approval", json!(true)),
            ] {
                for in_arguments in [false, true] {
                    let mut bad = step.clone();
                    if in_arguments {
                        bad["arguments"][key] = body.clone()
                    } else {
                        bad[key] = body.clone()
                    }
                    let other = if step["id"] == steps[0]["id"] {
                        &steps[1]
                    } else {
                        &steps[0]
                    };
                    for input in [bad.clone(), json!([other, bad])] {
                        let text = input.to_string();
                        let refusal = check(&editor, actor, "request", &text).unwrap_err();
                        assert_eq!(
                            apply(&mut editor, actor, "request", &text).unwrap_err(),
                            refusal
                        );
                        assert_eq!(editor.model().stored(), held);
                        assert!(editor.other().entry.is_none());
                    }
                }
            }
        }
        let text = json!(steps).to_string();
        let expected = check(&editor, actor, "request", &text).unwrap();
        assert_eq!(editor.model().stored(), held);
        assert!(editor.other().entry.is_none());
        let receipt = apply(&mut editor, actor, "request", &text).unwrap();
        assert_eq!(expected, receipt);
        assert_eq!(receipt.len(), 2);
        assert_eq!(
            editor.model().get("support").unwrap().text("family"),
            Some("constant_effort_support")
        );
        let limit = editor.other().entry.as_ref().unwrap();
        assert_eq!(limit.source.author, actor);
        assert_eq!(limit.source.pending, actor == Author::Assistant);
        assert_eq!(json!(limit.value), json!({"value":37.,"unit":"MPa"}));
        for step in &receipt {
            let record = json!(step);
            let keys = record
                .as_object()
                .unwrap()
                .keys()
                .map(String::as_str)
                .collect::<std::collections::BTreeSet<_>>();
            assert_eq!(
                keys,
                std::collections::BTreeSet::from([
                    "id",
                    "operation",
                    "author",
                    "request",
                    "target",
                    "entries",
                    "records",
                    "affected_loads"
                ])
            );
            comparable(record);
        }
    }
    let files = Resources::new();
    files.write("placement.json", &placement());
    files.write("limit.json", &limit());
    let list = files.open().unwrap();
    for writer in [Author::Person, Author::Assistant] {
        exercise(
            Editor::new(&list, document(), Limit::default()).unwrap(),
            writer,
        );
    }
}
