//! Direct changes to documents held by the native editor. Each check runs
//! the same private sequence as an apply. Only a complete apply publishes.
mod catalogue;
use catalogue::{Edit, FieldEdit};

pub use catalogue::{Action, Arguments, Catalogue, Definition, Values};
use open_pipe_stress_canonical_json::binary64::engineering::Canonical;
use open_pipe_stress_canonical_json::model::{
    Attribution, Author, Confirmation, Datum, Draft, Entry, Field, Model, Origin, Record,
};
use serde::{de::DeserializeOwned, Deserialize, Serialize};
use std::collections::{BTreeMap, HashSet};

fn parse<T: DeserializeOwned + Serialize>(text: &str) -> Result<T, String> {
    let original = Canonical::parse(text)?;
    let parsed: T = serde_json::from_str(original.text()).map_err(|error| error.to_string())?;
    // Why: A positional array can deserialize as a struct even when the caller must name its fields.
    let encoded = serde_json::to_string(&parsed).unwrap();
    if Canonical::parse(&encoded).unwrap() != original {
        return Err("Write named fields as JSON objects".into());
    }
    Ok(parsed)
}

#[derive(Deserialize, Serialize)]
#[serde(untagged)]
enum Batch {
    Single(Call),
    Many(Vec<Call>),
}

#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
struct Call {
    id: String,
    operation: String,
    arguments: Arguments,
}

/// Every entry carries its actual origin. A note or confirmation can
/// have a different author from the value it refers to.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Change {
    pub id: String,
    pub operation: String,
    pub request: String,
    pub author: Author,
    pub target: String,
    pub entries: BTreeMap<String, Entry>,
}

/// A provider works on a private copy of its own open document. The
/// provider must keep clones independent and do no I/O during an edit.
pub trait Document: Clone {
    fn write(
        &mut self,
        operation: &str,
        target: &str,
        entries: &BTreeMap<String, Entry>,
    ) -> Result<(), String>;
    fn validate(&self) -> Result<(), String>;
}

impl Document for () {
    fn write(&mut self, _: &str, _: &str, _: &BTreeMap<String, Entry>) -> Result<(), String> {
        Err("No second document is open".into())
    }

    fn validate(&self) -> Result<(), String> {
        Ok(())
    }
}

/// A session can supply () when only the engineering model is open.
#[derive(Clone)]
pub struct Editor<'a, D> {
    operations: &'a Catalogue,
    model: Model,
    other: D,
}

impl<'a, D: Document> Editor<'a, D> {
    pub fn new(operations: &'a Catalogue, model: Model, other: D) -> Result<Self, String> {
        other.validate()?;
        Ok(Self {
            operations,
            model,
            other,
        })
    }

    pub fn model(&self) -> &Model {
        &self.model
    }

    pub fn other(&self) -> &D {
        &self.other
    }

    /// Preview one change or a batch without publishing either document.
    pub fn check(&self, author: Author, request: &str, text: &str) -> Result<Vec<Change>, String> {
        self.prepare(author, request, text)
            .map(|(_, changes)| changes)
    }

    /// The native caller supplies the author and request separately from the operation arguments.
    pub fn apply(
        &mut self,
        author: Author,
        request: &str,
        text: &str,
    ) -> Result<Vec<Change>, String> {
        let (next, changes) = self.prepare(author, request, text)?;
        *self = next;
        Ok(changes)
    }

    fn prepare(
        &self,
        author: Author,
        request: &str,
        text: &str,
    ) -> Result<(Self, Vec<Change>), String> {
        let batch: Batch = parse(text)?;
        let calls = match &batch {
            Batch::Single(call) => std::slice::from_ref(call),
            Batch::Many(calls) => calls.as_slice(),
        };
        if request.trim().is_empty() || calls.is_empty() {
            return Err("Give the request and at least one operation".into());
        }
        let mut ids = HashSet::new();
        for call in calls {
            if call.id.trim().is_empty() || !ids.insert(&call.id) {
                return Err(format!("Blank or repeated change identity {}", call.id));
            }
        }
        let mut changes = Vec::with_capacity(calls.len());
        let next = crate::atomic_batch::staged(self, calls, |editor, _, call| {
            let change = editor.step(author, request, call)?;
            changes.push(change);
            Ok::<_, String>(())
        })?;
        Ok((next, changes))
    }

    fn step(&mut self, author: Author, request: &str, call: &Call) -> Result<Change, String> {
        let definition = self.operations.operation(&call.operation)?;
        let target = call.arguments.target();
        let entries = match definition.resolve(&call.arguments)? {
            Edit::Other(values) => {
                let entries = entered(values, author);
                self.other.write(&call.operation, target, &entries)?;
                self.other.validate()?;
                entries
            }
            Edit::Model(edit) => {
                let mut candidate = self.model.records().clone();
                let row = record(&mut candidate, target)
                    .ok_or_else(|| format!("Unknown record {target}"))?;
                let changes = match edit {
                    FieldEdit::Enter(kind, values) => {
                        if row.kind != kind {
                            return Err(format!("{} is not a {kind}", row.id));
                        }
                        write_fields(row, values, author)
                    }
                    FieldEdit::Note(field, note) => {
                        let entry = value(row, field)?;
                        entry.source.note = note.map(String::from);
                        BTreeMap::from([(field.into(), entry.clone())])
                    }
                    FieldEdit::Confirm(field) => {
                        let entry = value(row, field)?;
                        if entry.source.pending && author == Author::Person {
                            entry.source.pending = false;
                            entry.source.confirmation = Some(Confirmation {
                                by: author,
                                change: call.id.clone(),
                            });
                        }
                        BTreeMap::from([(field.into(), entry.clone())])
                    }
                };
                self.model = self
                    .model
                    .changed(candidate)
                    .map_err(|issues| issues[0].message.clone())?;
                changes
            }
        };
        Ok(Change {
            id: call.id.clone(),
            operation: call.operation.clone(),
            author,
            request: request.into(),
            target: target.into(),
            entries,
        })
    }
}

fn record<'a>(data: &'a mut Draft, target: &str) -> Option<&'a mut Record> {
    std::iter::once(&mut data.project)
        .chain(&mut data.records)
        .find(|row| row.id == target)
}

fn entered(values: &Values, author: Author) -> BTreeMap<String, Entry> {
    let origin = match author {
        Author::Person => Origin::Entered {},
        Author::Assistant => Origin::EnteredByAssistant {},
    };
    let source = Attribution {
        author,
        origin,
        pending: author == Author::Assistant,
        confirmation: None,
        note: None,
    };
    values
        .iter()
        .map(|(field, value)| {
            (
                field.clone(),
                Entry {
                    value: value.clone(),
                    source: source.clone(),
                },
            )
        })
        .collect()
}

fn value<'a>(row: &'a mut Record, field: &str) -> Result<&'a mut Entry, String> {
    row.fields
        .get_mut(field)
        .and_then(|f| f.entered.as_mut())
        .ok_or_else(|| format!("No entered value at {}.{field}", row.id))
}

fn same_stored_value(left: &Datum, right: &Datum) -> bool {
    match (left, right) {
        (Datum::Quantity(a), Datum::Quantity(b)) => {
            a.value.to_bits() == b.value.to_bits() && a.unit == b.unit
        }
        _ => left == right,
    }
}

fn write_fields(row: &mut Record, values: &Values, author: Author) -> BTreeMap<String, Entry> {
    let mut changes = entered(values, author);
    for (key, next) in &mut changes {
        let slot = row.fields.entry(key.clone()).or_insert(Field {
            entered: None,
            offered: None,
        });
        if let Some(prior) = &slot.entered {
            if same_stored_value(&prior.value, &next.value) {
                *next = prior.clone();
            }
        }
        slot.entered = Some(next.clone());
    }
    changes
}
