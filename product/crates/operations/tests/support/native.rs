//! Drive the transferred contracts through the public editor, including preview and reopening.
#[path = "editor.rs"]
mod records;
use records::document;
#[path = "example_model.rs"]
mod example_model;
#[path = "snapshots.rs"]
mod snapshots;

pub use open_pipe_stress_canonical_json::model::{Author, Datum, Model, Origin, Record};
pub use open_pipe_stress_operation_applier::editor::{Catalogue, Change, Editor};
pub use serde_json::{json, Value};
use std::path::Path;

pub fn catalogue() -> Catalogue {
    Catalogue::discover(&Path::new(env!("CARGO_MANIFEST_DIR")).join("declarations")).unwrap()
}

pub fn trial(test: impl FnMut(&mut Trial<'_>)) {
    starting_with(example_model::example_document(), test);
}

pub fn starting_with(initial: Model, mut test: impl FnMut(&mut Trial<'_>)) {
    let operations = catalogue();
    for actor in [Author::Person, Author::Assistant] {
        let mut trial = Trial {
            editor: Editor::new(&operations, initial.clone(), ()).unwrap(),
            actor,
            operations: &operations,
        };
        test(&mut trial);
    }
}

pub struct Trial<'a> {
    pub editor: Editor<'a, ()>,
    pub actor: Author,
    pub operations: &'a Catalogue,
}

pub fn q(value: f64, unit: &str) -> Value {
    json!({"value":value,"unit":unit})
}

pub fn call(name: &str, target: &str) -> Value {
    json!({"id":format!("{name}-{target}"),"operation":name,"arguments":{"target":target}})
}
pub fn fields(kind: &str, id: &str, values: Value) -> Value {
    json!({"id":format!("edit-{id}"),"operation":"set_field",
        "arguments":{"target":id,"record":kind,"values":values}})
}

pub fn enter(name: &str, target: &str, values: Value) -> Value {
    let mut step = call(name, target);
    step["arguments"]["values"] = values;
    step
}

pub fn create(name: &str, target: &str, values: Value) -> Value {
    let mut step = enter(name, target, values);
    step["arguments"]["position"] = json!(0);
    step
}

impl Trial<'_> {
    pub fn quantity(&self, id: &str, key: &str, value: f64, unit: &str) {
        let q = self
            .row(id)
            .quantity(key)
            .unwrap_or_else(|| panic!("Missing {id}.{key}"));
        assert_eq!(q.value.to_bits(), value.to_bits(), "{id}.{key}");
        assert_eq!(q.unit, unit, "{id}.{key}");
    }

    pub fn example(&self, name: &str) -> Value {
        let op = self.operations.operation(name).unwrap();
        json!({"id":name,"operation":name,"arguments":op.example})
    }
    pub fn model(&self) -> &Model {
        self.editor.model()
    }
    pub fn row(&self, id: &str) -> &Record {
        self.model().get(id).unwrap()
    }
    pub fn apply(&mut self, input: Value) -> Vec<Change> {
        let wire = input.to_string();
        let old = self.model().stored().to_owned();
        let preview = self
            .editor
            .check(self.actor, "contract", &wire)
            .unwrap_or_else(|reason| panic!("{wire} {reason}"));
        assert_eq!(old, self.model().stored());
        let result = self.editor.apply(self.actor, "contract", &wire).unwrap();
        assert_eq!(
            serde_json::to_vec(&preview).unwrap(),
            serde_json::to_vec(&result).unwrap()
        );
        assert_eq!(result.len(), input.as_array().map_or(1, Vec::len));
        for step in &result {
            assert_eq!(step.author, self.actor);
            assert_eq!(step.request, "contract");
            assert!(!step.records.is_empty());
        }
        let next = Model::open(self.model().stored()).unwrap();
        assert_eq!(next.stored(), self.model().stored());
        assert_eq!(next.state_id(), self.model().state_id());
        let mut recovered = next;
        for change in result.iter().rev() {
            recovered = snapshots::restore(&recovered, change);
        }
        assert_eq!(recovered.stored(), old);
        result
    }
    pub fn reject(&mut self, input: Value) -> String {
        let wire = input.to_string();
        let old = self.model().stored().to_owned();
        let error = self
            .editor
            .check(self.actor, "contract", &wire)
            .expect_err(&wire);
        assert_eq!(old, self.model().stored());
        assert_eq!(
            self.editor
                .apply(self.actor, "contract", &wire)
                .unwrap_err(),
            error
        );
        assert_eq!(old, self.model().stored());
        error
    }
}
