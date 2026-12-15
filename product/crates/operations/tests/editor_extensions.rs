#[path = "support/editor.rs"]
mod fixture;
use fixture::document;
use open_pipe_stress_canonical_json::binary64::engineering::Canonical;
use open_pipe_stress_canonical_json::model::{Author, Datum, Entry, Model};
use open_pipe_stress_operation_applier::editor::{Catalogue, Document, Editor};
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

fn placement() -> Value {
    json!({
        "name":"place",
        "description":"Set the selected test support",
        "effect":{"action":"enter","record":"support","fields":["family","hanger_type","constant_load","travel"]},
        "example":{"target":"support","values":{
            "family":"constant_effort_support","hanger_type":"constant_effort_support",
            "constant_load":{"value":1.2,"unit":"kN"},"travel":{"value":85,"unit":"mm"}
        }}
    })
}

fn limit() -> Value {
    json!({
        "name":"set_limit","description":"Edit a limit in the other open document",
        "effect":{"action":"other","fields":["limit"]},
        "example":{"target":"item","values":{"limit":{"value":37,"unit":"MPa"}}}
    })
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
        if operation != "set_limit" || target != "item" {
            return Err("Unknown test target".into());
        }
        self.entry = Some(entries["limit"].clone());
        Ok(())
    }

    fn validate(&self) -> Result<(), String> {
        self.checks.set(self.checks.get() + 1);
        if let Some(entry) = &self.entry {
            if !matches!(&entry.value,Datum::Quantity(q)if q.value>0. && q.unit=="MPa") {
                return Err("Expected a positive limit in MPa".into());
            }
        }
        Ok(())
    }
}

#[test]
fn omitted_or_repeated_declarations_and_undeclared_writes_are_not_available() {
    let files = Resources::new();
    assert!(Catalogue::discover(&files.0.join("missing")).is_err());
    assert!(files
        .open()
        .unwrap_err()
        .contains("No operation declarations"));
    files.write("first.json", &placement());
    files.write("duplicate.json", &placement());
    assert!(files.open().unwrap_err().contains("Duplicate operation"));
    fs::remove_file(files.0.join("duplicate.json")).unwrap();
    assert_eq!(files.open().unwrap().operations().count(), 1);
    let mut missing = placement();
    missing.as_object_mut().unwrap().remove("example");
    files.write("first.json", &missing);
    assert!(files.open().is_err());
    for (pointer, replacement) in [
        ("/name", json!("4invalid")),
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
        let names: Vec<_> = available.operations().map(|op| op.name.as_str()).collect();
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
