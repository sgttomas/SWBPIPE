//! Hold the state after each applied step, so that an undo starts close to where it is needed.
use super::Document;
use crate::editor::{Editor, Model, Record};
use open_pipe_stress_canonical_json::model::{Datum, Draft, Field};
use std::cell::OnceCell;
use std::collections::{BTreeMap, HashMap};
use std::sync::Arc;

// Why: One thirty-second of the 8 GiB that PRD/REQ-033 allows for the whole product.
const CEILING: usize = 256 << 20;
// Why: A second document does not say how large it is, so limit how many copies stay.
const COPIES: usize = 32;

// Why: A step changes few records, so a state shares every other one with the state before it.
pub(super) struct State<D> {
    schema: String,
    project: Arc<Record>,
    records: Vec<Arc<Record>>,
    other: Arc<D>,
    charge: usize,
    copied: bool,
}

#[derive(Clone)]
pub(super) struct States<D> {
    opening: Arc<State<D>>,
    after: BTreeMap<usize, Arc<State<D>>>,
    ceiling: usize,
}

impl<D: Document> States<D> {
    pub(super) fn new(editor: &Editor<'_, D>) -> Self {
        let data = editor.model.records();
        let opening = State {
            schema: data.schema_version.clone(),
            project: Arc::new(data.project.clone()),
            records: data.records.iter().cloned().map(Arc::new).collect(),
            other: Arc::new(editor.other.clone()),
            charge: 0,
            copied: false,
        };
        Self {
            opening: Arc::new(opening),
            after: BTreeMap::new(),
            ceiling: CEILING,
        }
    }

    // Why: Every state from this step on includes it, and is wrong once the step comes or goes.
    pub(super) fn cut(&mut self, step: usize) {
        self.after.split_off(&step);
    }

    pub(super) fn before(&self, step: usize) -> Option<(usize, &State<D>)> {
        let (step, state) = self.after.range(..step).next_back()?;
        Some((*step, state))
    }

    pub(super) fn add(&mut self, step: usize, editor: &Editor<'_, D>, copied: bool) {
        // Why: With nothing kept, the state before this step is unknown, and only the opening is left to share with.
        let copied = copied || self.after.is_empty();
        let last = self.after.range(..step).next_back();
        let last = last.map_or(&self.opening, |(_, state)| state);
        let state = last.next(&editor.model, &editor.other, copied);
        self.after.insert(step, Arc::new(state));
        while self.charge() > self.ceiling || self.copies() > COPIES {
            self.after.pop_first();
        }
    }

    fn charge(&self) -> usize {
        self.after.values().map(|state| state.charge).sum()
    }

    fn copies(&self) -> usize {
        self.after.values().filter(|state| state.copied).count()
    }
}

impl<D: Document> State<D> {
    fn next(&self, model: &Model, other: &D, copied: bool) -> Self {
        let data = model.records();
        let mut charge = data.records.len() * size_of::<Arc<Record>>();
        let mut share = |old: Option<&Arc<Record>>, row: &Record| match old {
            Some(old) if same(old, row) => Arc::clone(old),
            _ => {
                charge += weight(row);
                Arc::new(row.clone())
            }
        };
        let places = OnceCell::new();
        let place = |id: &str| {
            let rows = self.records.iter().enumerate();
            let all = || {
                rows.map(|(i, r)| (r.id.as_str(), i))
                    .collect::<HashMap<_, _>>()
            };
            places.get_or_init(all).get(id).map(|&i| &self.records[i])
        };
        let records = data.records.iter().enumerate().map(|(i, row)| {
            // Why: An added or deleted record moves the ones after it.
            let old = self.records.get(i).filter(|old| old.id == row.id);
            share(old.or_else(|| place(&row.id)), row)
        });
        let records = records.collect();
        Self {
            schema: data.schema_version.clone(),
            project: share(Some(&self.project), &data.project),
            records,
            // Why: Only a step that wrote the second document can have changed it.
            other: if copied {
                Arc::new(other.clone())
            } else {
                Arc::clone(&self.other)
            },
            charge,
            copied,
        }
    }

    pub(super) fn restore<'a>(&self, editor: &Editor<'a, D>) -> Option<Editor<'a, D>> {
        let data = Draft {
            schema_version: self.schema.clone(),
            project: (*self.project).clone(),
            records: self.records.iter().map(|r| (**r).clone()).collect(),
        };
        Some(Editor {
            operations: editor.operations,
            model: Model::from_records(data).ok()?,
            other: (*self.other).clone(),
            sources: Arc::clone(&editor.sources),
        })
    }
}

// Why: Equality takes the two zeros for one, and an undo must bring back the one that was there.
fn same(old: &Record, new: &Record) -> bool {
    let sign = |data: Option<&Datum>| match data {
        Some(Datum::Quantity(q)) => q.value.is_sign_negative(),
        _ => false,
    };
    let signs = |f: &Field| {
        let entered = f.entered.as_ref().map(|entry| &entry.value);
        (sign(entered), sign(f.offered.as_ref()))
    };
    old == new
        && old
            .fields
            .values()
            .map(signs)
            .eq(new.fields.values().map(signs))
}

// Why: The fields sit in tree nodes of up to eleven, often half full. Text comes on top.
fn weight(row: &Record) -> usize {
    let nodes = row.fields.len() / 5 + 1;
    let field = |(key, field): (&String, &Field)| {
        let entered = field.entered.as_ref().map_or(0, |e| text(&e.value));
        key.len() + entered + field.offered.as_ref().map_or(0, text)
    };
    let kept = row
        .kept
        .iter()
        .map(|k| size_of_val(k) + k.bytes.len() + k.key.len());
    size_of::<Record>()
        + nodes * 12 * size_of::<(String, Field)>()
        + row.fields.iter().map(field).sum::<usize>()
        + kept.sum::<usize>()
}

fn text(data: &Datum) -> usize {
    match data {
        Datum::Text(text) => text.len(),
        Datum::List(items) => items.iter().map(|i| size_of::<String>() + i.len()).sum(),
        Datum::Quantity(q) => q.unit.len(),
        Datum::Flag(_) => 0,
    }
}

#[cfg(test)]
mod tests;
