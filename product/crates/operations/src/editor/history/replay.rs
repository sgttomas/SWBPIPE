//! Reapply retained edits in their original order on private documents.
use super::{identical, History};
use crate::editor::{
    sources::Selected,
    transform::{bearing, coupled, Bearing},
    Arguments, Call, Change, Datum, Document, Editor, Model, Origin, Record, RecordChange,
};
use std::collections::{BTreeMap, BTreeSet};

pub(super) struct Input {
    call: Call,
    selected: Option<Selected>,
    imported: Option<Origin>,
    predecessors: Vec<String>,
    stated: Vec<(String, Bearing)>,
}

fn values(row: &Record) -> BTreeMap<&String, Option<&Datum>> {
    let keys = row.fields.keys();
    keys.map(|key| (key, row.entered(key))).collect()
}

fn after(change: &RecordChange) -> Option<&Record> {
    change.after.as_ref().map(|s| &s.record)
}

fn before(change: &RecordChange) -> Option<&Record> {
    change.before.as_ref().map(|s| &s.record)
}

// Why: A weight entered on a pipe is tied to where that pipe pointed at the time.
fn stated(model: &Model, change: &Change) -> Vec<(String, Bearing)> {
    let entered = change.records.iter().filter_map(|record| {
        let row = after(record).filter(|row| !change.corrected.contains(&row.id))?;
        let old = before(record).map(values);
        old.is_none_or(|old| !identical(old, values(row)))
            .then_some(row)
    });
    entered
        .filter_map(|row| Some((row.id.clone(), bearing(model, row)?)))
        .collect()
}

struct Turned {
    weight: String,
    step: u64,
}

impl Turned {
    fn remains(&self, model: &Model) -> Option<String> {
        let row = model
            .get(&self.weight)
            .filter(|row| crate::load_state_authoring::explicit_weight(row))?;
        Some(format!(
            "Weight {id} on {pipe} was entered in step {step}, when {pipe} had other axes. Undo step \
             {step}, delete the weight or put the pipe back first",
            id = self.weight,
            pipe = row.text("element").unwrap_or("its pipe"),
            step = self.step,
        ))
    }
}

#[derive(Default)]
struct Weights<'c> {
    turned: Vec<Turned>,
    corrected: BTreeSet<&'c str>,
    undone: BTreeSet<&'c str>,
}

impl Weights<'_> {
    fn turned(&self, id: &str) -> bool {
        self.turned.iter().any(|t| t.weight == id)
    }

    // Why: Only a turn made the difference here. An undone entry of the same weight is a real conflict.
    fn derived(&self, id: &str) -> bool {
        self.corrected.contains(id) && !self.undone.contains(id)
    }

    fn follows(&self, change: &Change, record: &RecordChange) -> bool {
        after(record).or(before(record)).is_some_and(|row| {
            // Why: A weight that is waiting to be removed cannot vouch for the sign of a couple.
            let sure = self.turned.is_empty() || !coupled(row);
            self.turned(&row.id) || (sure && change.corrected.contains(&row.id))
        })
    }

    fn same_edit(&self, original: &Change, replayed: &Change) -> bool {
        let target = original.target.as_str();
        let entries = if self.derived(target) {
            original.entries.keys().eq(replayed.entries.keys())
        } else {
            self.turned(target) || identical(&original.entries, &replayed.entries)
        };
        let [old, new] = [original, replayed].map(|change| {
            let rows = change.records.iter();
            rows.filter(|r| !self.follows(original, r) && !self.follows(replayed, r))
                .collect::<Vec<_>>()
        });
        entries
            && old.len() == new.len()
            && old.into_iter().zip(new).all(|(old, new)| {
                equivalent(old, new, target)
                    || before(old).is_some_and(|row| self.derived(&row.id))
                        && identical(after(old).map(values), after(new).map(values))
            })
    }
}

fn insertion(args: &mut Arguments) -> Option<&mut usize> {
    match args {
        Arguments::Create { position, .. } | Arguments::DetachSection { position, .. } => {
            Some(position)
        }
        _ => None,
    }
}

impl Input {
    pub(super) fn new(
        after: &Model,
        change: &Change,
        call: &Call,
        selected: Option<Selected>,
        imported: Option<Origin>,
    ) -> Self {
        let mut call = call.clone();
        // Why: An earlier inserted row may be absent when an independent later edit is replayed.
        let predecessors = match insertion(&mut call.arguments) {
            Some(position) => after.records().records[..*position]
                .iter()
                .map(|record| record.id.clone())
                .collect(),
            None => Vec::new(),
        };
        Self {
            call,
            selected,
            imported,
            predecessors,
            stated: stated(after, change),
        }
    }

    fn apply<D: Document>(
        &self,
        editor: &mut Editor<'_, D>,
        original: &Change,
        step: u64,
        weights: &mut Weights<'_>,
    ) -> Result<(), String> {
        let mut call = self.call.clone();
        if let Some(position) = insertion(&mut call.arguments) {
            let rows = &editor.model().records().records;
            *position = self
                .predecessors
                .iter()
                .rev()
                .find_map(|id| rows.iter().position(|r| r.id == *id))
                .map_or(0, |i| i + 1);
        }
        let (result, _) = editor.step(
            original.author,
            &original.request,
            &call,
            self.imported.clone(),
            self.selected.as_ref(),
        )?;
        let mut held = None;
        for (id, entered) in &self.stated {
            let model = editor.model();
            let now = model.get(id).and_then(|row| bearing(model, row));
            let now = now.unwrap_or_default();
            let turned = || Turned {
                weight: id.clone(),
                step,
            };
            if !entered.agrees(&now) {
                weights.turned.push(turned());
            }
            if *id == original.target && !entered.same_axes(&now) {
                held = Some(turned());
            }
        }
        if !weights.same_edit(original, &result) {
            weights.turned.extend(held);
            return Err(format!(
                "The edit to {} depends on the selected work",
                original.target
            ));
        }
        Ok(())
    }
}

fn equivalent(original: &RecordChange, replayed: &RecordChange, target: &str) -> bool {
    let before = original.before.as_ref().map(|s| &s.record);
    let after = original.after.as_ref().map(|s| &s.record);
    let prior = replayed.before.as_ref().map(|s| &s.record);
    let next = replayed.after.as_ref().map(|s| &s.record);
    let (Some(old), Some(written), Some(start), Some(end)) = (before, after, prior, next) else {
        return identical(before, prior) && identical(after, next);
    };
    let same_record = |a: &Record, b: &Record| {
        a.id == b.id && a.kind == b.kind && a.source == b.source && a.kept == b.kept
    };
    if !same_record(old, start) || !same_record(written, end) {
        return false;
    }
    let names = [old, written, start, end]
        .into_iter()
        .flat_map(|r| r.fields.keys())
        .collect::<BTreeSet<_>>();
    names.into_iter().all(|field| {
        let [a, b, c, d] = [old, written, start, end].map(|r| r.fields.get(field));
        if identical(a, c) && identical(b, d) || identical(a, b) && identical(c, d) {
            return true;
        }
        if old.id == target {
            return false;
        }
        match (old.kind.as_str(), field.as_str()) {
            ("case", "loads") | ("line", "elements") => {}
            _ => return false,
        }
        // Why: Independent edits share a membership list that the first edit may have created.
        let [a, b, c, d] = [old, written, start, end].map(|r| r.list(field).unwrap_or_default());
        let delta = |a: &[String], b: &[String]| {
            a.iter()
                .filter(|v| !b.contains(v))
                .cloned()
                .collect::<Vec<_>>()
        };
        let ordered = |a: &[String], b: &[String]| {
            a.iter()
                .filter(|v| b.contains(v))
                .eq(b.iter().filter(|v| a.contains(v)))
        };
        ordered(a, b) && ordered(c, d) && delta(a, b) == delta(c, d) && delta(b, a) == delta(d, c)
    })
}

impl<'a, D: Document> History<'a, D> {
    pub(super) fn rebuild(&self, selected: &[usize], redo: bool) -> Result<Editor<'a, D>, String> {
        let mut result = (*self.opening).clone();
        let mut writers = BTreeMap::new();
        let mut weights = Weights::default();
        for (i, step) in self.steps.iter().enumerate() {
            let chosen = selected.binary_search(&i).is_ok();
            let tx = &step.transaction;
            let corrected = tx.changes.iter().flat_map(|c| &c.corrected);
            weights.corrected.extend(corrected.map(String::as_str));
            let live = if chosen { redo } else { step.applied };
            if !live {
                let targets = tx.changes.iter().map(|c| c.target.as_str());
                weights.undone.extend(targets);
                continue;
            }
            for (key, dependency) in &tx.dependencies {
                if writers.insert(key, i) != dependency.previous {
                    return Err(format!(
                        "Step {} depends on {}",
                        super::number(i),
                        dependency.input
                    ));
                }
            }
            for (input, change) in tx.inputs.iter().zip(&tx.changes) {
                let step = super::number(i);
                input
                    .apply(&mut result, change, step, &mut weights)
                    .map_err(|e| {
                        let weight = weights.turned.iter().find_map(|t| t.remains(self.model()));
                        weight.unwrap_or_else(|| format!("Step {step} cannot be preserved: {e}"))
                    })?;
            }
        }
        if let Some(reason) = weights
            .turned
            .iter()
            .find_map(|t| t.remains(result.model()))
        {
            return Err(reason);
        }
        Ok(result)
    }
}

#[cfg(test)]
mod tests;
