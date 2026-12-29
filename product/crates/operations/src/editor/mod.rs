//! Direct changes to documents held by the native editor. Each check runs
//! the same private sequence as an apply. Only a complete apply publishes.
mod authoring;
mod catalogue;
mod choices;
mod component;
mod creation;
mod expansion;
mod fields;
mod history;
mod inputs;
mod joint;
#[path = "../joint_pressure_authoring.rs"]
mod joint_pressure;
mod load;
mod routing;
mod sources;
mod split;
mod transform;
pub use routing::{Connection, Corner, CornerMode, PipeEnd};
pub use split::Split;
pub use transform::{Run, RunMode};
mod support;
use catalogue::{Edit, ModelEdit};
pub use expansion::{Expanded, Expander, Expansion, ExpansionInput, Resolved, Selection};
pub use history::{
    Documents, EditInfo, History, Movement, OpenCost, OpenDocument, RequestScope, StepInfo, Travel,
};
pub(crate) use sources::RecordProvider;
pub use sources::Sources;

pub use catalogue::{Action, Arguments, Catalogue, Definition, RecordKinds, RunFields, Values};
use open_pipe_stress_canonical_json::binary64::engineering::Canonical;
use open_pipe_stress_canonical_json::model::{
    Attribution, Author, Datum, Draft, Entry, Field, Model, Origin, Record,
};
use serde::{de::DeserializeOwned, Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet, HashSet};
use std::sync::Arc;

fn input(text: &str) -> Result<Canonical, String> {
    Canonical::declared(text, |path| match path {
        [args, key] if (args == "arguments" || args == "example") && key == "position" => {
            Some(0..=usize::MAX as i128)
        }
        [_, args, key] if args == "arguments" && key == "position" => Some(0..=usize::MAX as i128),
        _ => None,
    })
}

pub(crate) fn parse<T: DeserializeOwned + Serialize>(text: &str) -> Result<T, String> {
    let original = input(text)?;
    let parsed: T = serde_json::from_str(original.text()).map_err(|error| error.to_string())?;
    // Why: A positional array can deserialize as a struct even when the caller must name its fields.
    let encoded = serde_json::to_string(&parsed).unwrap();
    if input(&encoded).unwrap() != original {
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

#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Call {
    pub id: String,
    pub operation: String,
    pub arguments: Arguments,
}

fn check_ids(ids: &mut HashSet<String>, calls: &[Call]) -> Result<(), String> {
    for call in calls {
        if call.id.trim().is_empty() || !ids.insert(call.id.clone()) {
            return Err(format!("Blank or repeated change identity {}", call.id));
        }
    }
    Ok(())
}

/// A position is zero-based in the record list. The project is outside that list.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Snapshot {
    pub position: Option<usize>,
    pub record: Record,
}

/// Both sides of each affected record, including any original file attributes.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct RecordChange {
    pub before: Option<Snapshot>,
    pub after: Option<Snapshot>,
}

fn snapshot(model: &Model, target: &str) -> Option<Snapshot> {
    let row = model.get(target)?;
    let position = model
        .records()
        .records
        .iter()
        .position(|item| item.id == target);
    Some(Snapshot {
        position,
        record: row.clone(),
    })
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
    pub records: Vec<RecordChange>,
    pub affected_loads: Vec<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub expansion: Option<Box<Expanded>>,
    // Why: Replay derives a correction again, so it needs to know which records were not entered.
    #[serde(skip)]
    pub(crate) corrected: Vec<String>,
    #[serde(skip)]
    pub(crate) turned: BTreeSet<String>,
    #[serde(skip)]
    pub(in crate::editor) relied: Vec<transform::Reliance>,
}

/// A provider works on a private copy of its own open document. The
/// provider must keep clones independent and do no I/O during an edit.
pub trait Document: Clone {
    /// Identify the stored value that an input changes. By default the target
    /// is one value. Providers with independent fields can distinguish them,
    /// mapping edits, notes and confirmations of a value to the same key.
    fn history_key(_operation: &str, target: &str, _field: &str) -> (String, String) {
        (target.to_owned(), String::new())
    }

    /// A parent whose replacement starts this value's history afresh.
    /// Reading this key does not write it. A slot and a confirmation of
    /// the replacement both depend on the document that was installed.
    fn history_parent(_operation: &str, _target: &str, _field: &str) -> Option<(String, String)> {
        None
    }

    /// Check a proposed change against the previous document, including in
    /// a preview or a batch. Replay checks the document itself and the
    /// dependencies of the recorded change, not whether it is new.
    fn validate_change(&self, _before: &Self, _change: &Change) -> Result<(), String> {
        Ok(())
    }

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
    other: Arc<D>,
    sources: Arc<Sources>,
}

impl<'a, D: Document> Editor<'a, D> {
    pub fn new(operations: &'a Catalogue, model: Model, other: D) -> Result<Self, String> {
        other.validate()?;
        // Why: The present state always has its text, whoever made the model.
        model.stored();
        Ok(Self {
            operations,
            model,
            other: Arc::new(other),
            sources: Default::default(),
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
        self.prepare(author, request, text, |_, _, _| {})
            .map(|(_, changes)| changes)
    }

    /// The native caller supplies the author and request separately from the operation arguments.
    pub fn apply(
        &mut self,
        author: Author,
        request: &str,
        text: &str,
    ) -> Result<Vec<Change>, String> {
        let (next, changes) = self.prepare(author, request, text, |_, _, _| {})?;
        *self = next;
        Ok(changes)
    }

    fn prepare(
        &self,
        author: Author,
        request: &str,
        text: &str,
        mut observe: impl FnMut(&Model, &Call, history::Capture),
    ) -> Result<(Self, Vec<Change>), String> {
        let batch: Batch = parse(text)?;
        let calls = match &batch {
            Batch::Single(call) => std::slice::from_ref(call),
            Batch::Many(calls) => calls.as_slice(),
        };
        if request.trim().is_empty() || calls.is_empty() {
            return Err("Give the request and at least one operation".into());
        }
        // Why: A malformed transform can decode as a generic run. Reject it before staging any call.
        for call in calls {
            if matches!(call.arguments, Arguments::Expand { .. })
                && self.operations.registered(&call.operation)?.expand.is_none()
            {
                return Err(format!("Batch contains an invalid run for {}", call.operation));
            }
        }
        let mut ids = HashSet::new();
        check_ids(&mut ids, calls)?;
        let mut changes = Vec::with_capacity(calls.len());
        let next = crate::atomic_batch::staged(self, calls, |editor, _, call| {
            let op = editor.operations.registered(&call.operation)?;
            let definition = &op.definition;
            let change = if let Some(expand) = op.expand {
                let Edit::Expand(run) = definition.resolve(&call.arguments)? else {
                    return Err(format!("Invalid expansion for {}", call.operation));
                };
                let input = ExpansionInput {
                    id: &call.id,
                    target: call.arguments.target(),
                    run,
                };
                let plan = expand(editor.operations, &editor.model, input)?;
                // Why: A confirmation identifies its change even when another part made it.
                check_ids(&mut ids, &plan.calls)?;
                editor.expand(author, request, call, run, plan, &mut observe)?
            } else {
                let before =
                    matches!(definition.effect, Action::Other { .. }).then(|| editor.other.clone());
                let (change, captured) = editor.step(author, request, call, None, None)?;
                if let Some(before) = before {
                    editor.other.validate_change(&before, &change)?;
                }
                observe(&editor.model, call, captured);
                change
            };
            changes.push(change);
            Ok::<_, String>(())
        })?;
        // Why: The text of the new state must exist before that state replaces the present one.
        next.model.stored();
        Ok((next, changes))
    }

    fn step(
        &mut self,
        author: Author,
        request: &str,
        call: &Call,
        imported: Option<Origin>,
        previous: Option<&sources::Selected>,
    ) -> Result<(Change, history::Capture), String> {
        let definition = self.operations.operation(&call.operation)?;
        let target = call.arguments.target();
        let mut change = Change::new(call, author, request);
        let mut captured = history::Capture::default();
        match (definition.resolve(&call.arguments)?, imported) {
            (Edit::Other(values), None) => {
                change.entries = entered(values, author);
                // Why: Checkpoints and replay share a document until an operation writes to it.
                Arc::make_mut(&mut self.other).write(&call.operation, target, &change.entries)?;
                self.other.validate()?;
            }
            (Edit::Selected(selection), None) => {
                let selected = if let Some(saved) = previous {
                    if let sources::Selection::Offer(_) | sources::Selection::Above(_) = selection {
                        let live = self.sources.select(&self.model, target, selection)?;
                        if !history::identical(&live.values, &saved.values) {
                            return Err(format!("The source for {target} has changed"));
                        }
                        if let Origin::Carried { .. } = &saved.origin {
                            if live.origin != saved.origin {
                                return Err(format!("The source record for {target} has changed"));
                            }
                        }
                    }
                    saved.clone()
                } else {
                    self.sources.select(&self.model, target, selection)?
                };
                let edit = ModelEdit::Modify(&selected.kind, &selected.values, &[]);
                captured.entries =
                    self.model_change(&mut change, edit, Some(selected.origin.clone()))?;
                captured.selected = Some(selected);
            }
            (Edit::Model(edit), None) => {
                captured.entries = self.model_change(&mut change, edit, None)?;
            }
            (Edit::Model(edit @ ModelEdit::Create(.., None, None)), origin) => {
                captured.entries = self.model_change(&mut change, edit, origin)?;
            }
            _ => return Err("An import must supply a declared record creation".into()),
        }
        Ok((change, captured))
    }

    fn model_change(
        &mut self,
        change: &mut Change,
        edit: ModelEdit<'_>,
        origin: Option<Origin>,
    ) -> Result<history::Entries, String> {
        let target = change.target.as_str();
        let mut candidate = self.model.records().clone();
        let mut changes = authoring::edit(
            &self.model,
            &mut candidate,
            target,
            edit,
            change.author,
            &change.id,
        )?;
        let from_layout = if let Some(Origin::Carried { .. }) = &origin {
            true
        } else {
            false
        };
        if let Some(origin) = origin {
            if let ModelEdit::Create(_, _, _, Some(case), ..) = edit {
                // Why: Adding an imported action writes the case list as well as the action.
                let case = record(&mut candidate, case).unwrap();
                case.fields
                    .get_mut("loads")
                    .unwrap()
                    .entered
                    .as_mut()
                    .unwrap()
                    .source
                    .origin = origin.clone();
            }
            sources::attribute(
                &self.model,
                &mut candidate,
                target,
                &mut changes.entries,
                origin,
            );
        }
        let next = match edit {
            ModelEdit::Split(plan) => {
                self.model
                    .changed_after_pipe_split(candidate, target, &plan.new_pipe)
            }
            _ => self.model.changed(candidate),
        }
        .map_err(|issues| issues[0].message.clone())?;
        choices::pressure_choice(&self.model, &next)?;
        match edit {
            ModelEdit::Modify(kind, ..) if from_layout && kind != "operating_values" => {
                creation::carried(&next, next.get(target).unwrap())?
            }
            ModelEdit::Modify(_, values, remove) => {
                fields::check(&next, next.get(target).unwrap(), values, remove)?
            }
            ModelEdit::Reconnect(_) => routing::check_pipe(&next, target)?,
            ModelEdit::Corner(corner, _) => corner.verify(&next, target)?,
            ModelEdit::Split(plan) => plan.verify(&next, target)?,
            ModelEdit::Transform(run, motion) => {
                run.verify(&next, &changes.related)?;
                run.beside(&self.model, Some(&next), &motion)?;
                run.joined(&self.model, &next, &motion)?;
            }
            ModelEdit::Section(..) => fields::check_section(&next, next.get(target).unwrap())?,
            ModelEdit::Create(..) => creation::check(&next, next.get(target).unwrap())?,
            ModelEdit::Enter(kind, ..)
            | ModelEdit::Clear(kind, ..)
            | ModelEdit::ClearFields(kind, ..)
                if ["condition", "operating_values", "test_values"].contains(&kind) =>
            {
                creation::check(&next, next.get(target).unwrap())?
            }
            ModelEdit::Enter(..) => load::check(&next, next.get(target).unwrap())?,
            _ => {}
        }
        let next = match edit {
            // Why: These two place their weights with the pipes and nodes they write.
            ModelEdit::Transform(..) | ModelEdit::Split(_) => next,
            _ => transform::settle(&self.model, next, change.author, target, &mut changes)?,
        };
        if !matches!(edit, ModelEdit::Transform(..)) {
            changes.related.extend(changes.corrected.iter().cloned());
        }
        change.corrected = changes.corrected;
        change.turned = transform::turned(&self.model, &next);
        let ids = std::iter::once(target).chain(changes.related.iter().map(String::as_str));
        let ids: Vec<_> = ids.collect();
        let edited = ids
            .iter()
            .filter(|id| !change.corrected.iter().any(|c| c == *id));
        change.relied = transform::relied(&self.model, &next, edited);
        for id in ids {
            change.records.push(RecordChange {
                before: snapshot(&self.model, id),
                after: snapshot(&next, id),
            });
        }
        change.affected_loads = crate::load_state_authoring::affected_by_up(&self.model, &next);
        // Why: A transform turns a bend together with the offsets and couples on it.
        if !matches!(edit, ModelEdit::Transform(..)) {
            let swung = transform::swung(&self.model, &next);
            change.affected_loads.extend(swung);
        }
        let entries = history::Entries::new(&self.model, &next, changes.transfers);
        self.model = next;
        change.entries = changes.entries;
        Ok(entries)
    }
}

fn record<'a>(data: &'a mut Draft, target: &str) -> Option<&'a mut Record> {
    std::iter::once(&mut data.project)
        .chain(&mut data.records)
        .find(|row| row.id == target)
}

fn source(author: Author) -> Attribution {
    let origin = match author {
        Author::Person => Origin::Entered {},
        Author::Assistant => Origin::EnteredByAssistant {},
    };
    Attribution {
        author,
        origin,
        pending: author == Author::Assistant,
        confirmation: None,
        note: None,
    }
}

fn entered(values: &Values, author: Author) -> BTreeMap<String, Entry> {
    let source = source(author);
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
