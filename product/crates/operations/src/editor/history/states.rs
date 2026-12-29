//! Hold the state after each applied step, so that an undo starts close to where it is needed.
use super::Document;
use crate::editor::{Editor, Model, Record};
use open_pipe_stress_canonical_json::model::{Datum, Draft, Field};
use std::cell::OnceCell;
use std::collections::{BTreeMap, HashMap, HashSet};
use std::sync::Arc;

// Why: One thirty-second of the 8 GiB that PRD/REQ-033 allows for the whole product.
const CEILING: usize = 256 << 20;
// Why: A second document does not say how large it is, so limit how many copies stay.
pub(super) const COPIES: usize = 32;

// Why: A step changes few records, so a state shares every other one with the state before it.
pub(super) struct State<D> {
    schema: String,
    project: Arc<Row>,
    records: Vec<Arc<Row>>,
    other: Arc<D>,
}

struct Row {
    record: Record,
    weight: usize,
}

impl Row {
    fn new(record: &Record) -> Arc<Self> {
        Arc::new(Self {
            record: record.clone(),
            weight: weight(record),
        })
    }
}

struct Kept<D> {
    state: Arc<State<D>>,
    charge: usize,
}

impl<D> Clone for Kept<D> {
    fn clone(&self) -> Self {
        Self {
            state: Arc::clone(&self.state),
            charge: self.charge,
        }
    }
}

#[derive(Clone)]
pub(super) struct States<D> {
    opening: Arc<State<D>>,
    after: BTreeMap<usize, Kept<D>>,
    ceiling: usize,
}

impl<D: Document> States<D> {
    pub(super) fn new(editor: &Editor<'_, D>) -> Self {
        let data = editor.model.records();
        let opening = State {
            schema: data.schema_version.clone(),
            project: Row::new(&data.project),
            records: data.records.iter().map(Row::new).collect(),
            other: Arc::new(editor.other.clone()),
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
        let (step, kept) = self.after.range(..step).next_back()?;
        Some((*step, &kept.state))
    }

    pub(super) fn add(&mut self, step: usize, editor: &Editor<'_, D>, copied: bool) {
        // Why: With nothing kept, the state before this step is unknown, and only the opening is left to share with.
        let copied = copied || self.after.is_empty();
        let last = self.before(step).map_or(&*self.opening, |(_, state)| state);
        let state = last.next(&editor.model, &editor.other, copied);
        let charge = state.charge(last);
        let state = Arc::new(state);
        self.after.insert(step, Kept { state, charge });
        if self.copies() > COPIES {
            while self.copies() > COPIES {
                self.after.pop_first();
            }
            self.recount();
        }
        // Why: A state too large on its own would drop every other one first and then itself.
        let alone = |kept: &Kept<D>| kept.state.charge(&self.opening);
        let last = self.after.values().next_back();
        if self.charge() > self.ceiling && last.is_some_and(|kept| alone(kept) > self.ceiling) {
            self.after.clear();
        }
        while self.charge() > self.ceiling {
            self.after.pop_first();
            self.recount();
        }
    }

    // Why: The oldest state still holds the records it shared with the ones that went.
    fn recount(&mut self) {
        if let Some(mut first) = self.after.first_entry() {
            let charge = first.get().state.charge(&self.opening);
            first.get_mut().charge = charge;
        }
    }

    fn charge(&self) -> usize {
        self.after.values().map(|kept| kept.charge).sum()
    }

    // Why: States share a copy only with their neighbours, so each change of copy is one more in memory.
    fn copies(&self) -> usize {
        let others = self.after.values().map(|kept| &kept.state.other);
        let before = std::iter::once(&self.opening.other).chain(others.clone());
        before
            .zip(others)
            .filter(|(a, b)| !Arc::ptr_eq(a, b))
            .count()
    }
}

impl<D: Document> State<D> {
    pub(super) fn other(&self) -> &D {
        &self.other
    }

    fn next(&self, model: &Model, other: &D, copied: bool) -> Self {
        let data = model.records();
        let share = |old: Option<&Arc<Row>>, row: &Record| match old {
            Some(old) if same(&old.record, row) => Arc::clone(old),
            _ => Row::new(row),
        };
        let places = OnceCell::new();
        let place = |id: &str| {
            let rows = self.records.iter().enumerate();
            let all = || {
                rows.map(|(i, r)| (r.record.id.as_str(), i))
                    .collect::<HashMap<_, _>>()
            };
            places.get_or_init(all).get(id).map(|&i| &self.records[i])
        };
        let records = data.records.iter().enumerate().map(|(i, row)| {
            // Why: An added or deleted record moves the ones after it.
            let old = self.records.get(i).filter(|old| old.record.id == row.id);
            share(old.or_else(|| place(&row.id)), row)
        });
        Self {
            schema: data.schema_version.clone(),
            project: share(Some(&self.project), &data.project),
            records: records.collect(),
            // Why: Only a step that wrote the second document can have changed it.
            other: if copied {
                Arc::new(other.clone())
            } else {
                Arc::clone(&self.other)
            },
        }
    }

    // Why: Sharing goes from one state to the next, so what the state before does not hold is held only from here on.
    fn charge(&self, before: &Self) -> usize {
        let held = |state: &Self| {
            let rows = state.records.iter().chain([&state.project]);
            rows.map(Arc::as_ptr).collect::<HashSet<_>>()
        };
        let held = held(before);
        let rows = self.records.iter().chain([&self.project]);
        let fresh = rows.filter(|row| !held.contains(&Arc::as_ptr(row)));
        size_of::<Self>()
            + size_of_val(self.records.as_slice())
            + fresh.map(|row| row.weight).sum::<usize>()
    }

    // Why: The index and stored text both derive from these records in this order.
    fn matches(&self, data: &Draft) -> bool {
        let Draft {
            schema_version,
            project,
            records,
        } = data;
        self.schema == *schema_version
            && self.records.len() == records.len()
            && same(&self.project.record, project)
            && self
                .records
                .iter()
                .zip(records)
                .all(|(held, row)| same(&held.record, row))
    }

    fn model(&self, current: &Arc<Model>) -> Arc<Model> {
        if self.matches(current.records()) {
            return Arc::clone(current);
        }
        let data = Draft {
            schema_version: self.schema.clone(),
            project: self.project.record.clone(),
            records: self.records.iter().map(|r| r.record.clone()).collect(),
        };
        // Why: These records passed the same validation when this state was made.
        Arc::new(Model::from_records(data).unwrap())
    }

    pub(super) fn restore<'a>(&self, editor: &Editor<'a, D>) -> Editor<'a, D> {
        Editor {
            operations: editor.operations,
            model: self.model(&editor.model),
            other: (*self.other).clone(),
            sources: Arc::clone(&editor.sources),
        }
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

// Why: The fields sit in tree nodes of up to eleven, often half full. The written form holds every text at least once.
fn weight(row: &Record) -> usize {
    let nodes = row.fields.len() / 5 + 1;
    let field = |field: &Field| {
        let entered = field.entered.as_ref().map(|entry| &entry.value);
        items(entered) + items(field.offered.as_ref())
    };
    size_of::<Record>()
        + nodes * 12 * size_of::<(String, Field)>()
        + row.fields.values().map(field).sum::<usize>()
        + size_of_val(row.kept.as_slice())
        + serde_json::to_vec(row).unwrap().len()
}

fn items(data: Option<&Datum>) -> usize {
    match data {
        Some(Datum::List(items)) => size_of_val(items.as_slice()),
        _ => 0,
    }
}

#[cfg(test)]
mod tests;
