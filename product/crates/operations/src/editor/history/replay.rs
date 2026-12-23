//! Reapply retained edits in their original order on private documents.
use super::{identical, History};
use crate::editor::{
    sources::Selected,
    transform::{bearing, same_bearing},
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

type Bearing = Option<Vec<[f64; 3]>>;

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
            if before.is_none_or(|old| !identical(old, values(after))) {
                rows.push((after.id.clone(), bearing(model, after)));
            }
        }
    }
    rows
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
        if !identical(&result.entries, &original.entries)
            || result.records.len() != original.records.len()
            || !result
                .records
                .iter()
                .zip(&original.records)
                .all(|(new, old)| equivalent(old, new, &original.target))
        {
            return Err(format!(
                "The edit to {} depends on the selected work",
                original.target
            ));
        }
        // Why: The same local components on a pipe that points elsewhere are a different weight.
        for ((id, original), (_, now)) in self.stated.iter().zip(stated(editor.model(), &result)) {
            if !same_bearing(original, &now) {
                return Err(format!(
                    "Weight {id} would turn because its entry depends on the selected work"
                ));
            }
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
        for (i, step) in self.steps.iter().enumerate() {
            let chosen = selected.binary_search(&i).is_ok();
            let live = if chosen { redo } else { step.applied };
            if !live {
                continue;
            }
            let tx = &step.transaction;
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
                input
                    .apply(&mut result, change)
                    .map_err(|e| format!("Step {} cannot be preserved: {e}", super::number(i)))?;
            }
        }
        Ok(result)
    }
}

#[cfg(test)]
mod tests;
