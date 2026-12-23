//! Reapply retained edits in their original order on private documents.
use super::{identical, History};
use crate::editor::{
    sources::Selected,
    transform::{bearing, coupled, Bearing},
    Arguments, Call, Change, Document, Editor, Model, Origin, Record, RecordChange,
};
use std::collections::{BTreeMap, BTreeSet};

pub(super) struct Input {
    call: Call,
    selected: Option<Selected>,
    imported: Option<Origin>,
    predecessors: Vec<String>,
    stated: Vec<(String, Bearing)>,
}

// Why: A weight entered on a pipe is tied to where that pipe pointed at the time.
fn stated(model: &Model, change: &Change) -> Vec<(String, Bearing)> {
    let values = |row: &Record| {
        let entered = row
            .fields
            .keys()
            .map(|key| (key.clone(), row.entered(key).cloned()));
        entered.collect::<BTreeMap<_, _>>()
    };
    let mut rows = Vec::new();
    for record in &change.records {
        if let Some(after) = record.after.as_ref().map(|s| &s.record) {
            let before = record.before.as_ref().map(|s| values(&s.record));
            let entered = before.is_none_or(|old| !identical(old, values(after)));
            if entered && !change.corrected.contains(&after.id) {
                if let Some(axes) = bearing(model, after) {
                    rows.push((after.id.clone(), axes));
                }
            }
        }
    }
    rows
}

struct Turned {
    weight: String,
    step: u64,
}

#[derive(Default)]
struct Weights<'c> {
    turned: Vec<Turned>,
    corrected: BTreeSet<&'c str>,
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
        let Weights { turned, corrected } = weights;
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
        let mut other_axes = false;
        for (id, entered) in &self.stated {
            let model = editor.model();
            let now = model.get(id).and_then(|row| bearing(model, row));
            let now = now.unwrap_or_default();
            if !entered.agrees(&now) {
                turned.push(Turned {
                    weight: id.clone(),
                    step,
                });
            }
            other_axes |= *id == original.target && !entered.same_axes(&now);
        }
        let moved = |id: &str| turned.iter().any(|t| t.weight == id);
        let follows = |change: &Change, r: &RecordChange| {
            let row = r.after.as_ref().or(r.before.as_ref()).map(|s| &s.record);
            row.is_some_and(|row| {
                // Why: A weight that is waiting to be removed cannot vouch for the sign of a couple.
                moved(&row.id)
                    || (change.corrected.contains(&row.id) && (turned.is_empty() || !coupled(row)))
            })
        };
        let compared = |change: &Change| {
            let rows = change
                .records
                .iter()
                .filter(|r| !follows(original, r) && !follows(&result, r));
            rows.cloned().collect::<Vec<_>>()
        };
        let (new, old) = (compared(&result), compared(original));
        if (!moved(&original.target) && !identical(&result.entries, &original.entries))
            || new.len() != old.len()
            || !new.iter().zip(&old).all(|(new, old)| {
                let row = old.before.as_ref().map(|s| s.record.id.as_str());
                // Why: An undone turn also changes the values that a later edit replaced or removed.
                let replaced = row.is_some_and(|id| corrected.contains(id))
                    && identical(
                        old.after.as_ref().map(|s| &s.record),
                        new.after.as_ref().map(|s| &s.record),
                    );
                replaced || equivalent(old, new, &original.target)
            })
        {
            if other_axes {
                turned.push(Turned {
                    weight: original.target.clone(),
                    step,
                });
            }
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
