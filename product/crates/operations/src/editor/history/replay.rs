//! Reapply retained edits in their original order on private documents.
use super::{identical, states::States, History};
use crate::editor::{
    sources::Selected, Arguments, Call, Change, Document, Editor, Model, Origin, Record,
    RecordChange,
};
use open_pipe_stress_canonical_json::model::{Attribution, Datum};
use std::collections::{BTreeMap, BTreeSet};

pub(super) struct Input {
    call: Call,
    selected: Option<Selected>,
    imported: Option<Origin>,
    predecessors: Vec<String>,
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
        // Why: The same components point another way on a pipe that lies elsewhere.
        if result.relied != original.relied {
            return Err(format!(
                "The weight in the edit to {} would turn with its pipe",
                original.target
            ));
        }
        // Why: Each turn works its corrections out again, so they can differ without a conflict.
        let [old, new] = [original, &result].map(|change| {
            let entered = change.records.iter().filter(|record| {
                let row = record.after.as_ref().or(record.before.as_ref());
                let id = row.map(|s| &s.record.id);
                !id.is_some_and(|id| {
                    original.corrected.contains(id) || result.corrected.contains(id)
                })
            });
            entered.collect::<Vec<_>>()
        });
        if !identical(&result.entries, &original.entries)
            || new.len() != old.len()
            || !new
                .into_iter()
                .zip(old)
                .all(|(new, old)| equivalent(old, new, &original.target))
        {
            return Err(format!(
                "The edit to {} depends on the selected work",
                original.target
            ));
        }
        Ok(())
    }
}

// Why: When only corrections restated a value, a note on it stays and says the same about the new one.
fn restated(change: &Change, model: &Model) -> Option<Change> {
    let [record] = change.records.as_slice() else {
        return None;
    };
    let (old, new) = record.before.as_ref().zip(record.after.as_ref())?;
    let [field] = change.entries.keys().collect::<Vec<_>>()[..] else {
        return None;
    };
    let entry = |row: &Record| row.fields.get(field)?.entered.clone();
    let note = entry(&new.record)?.source.note;
    let noted = |row: &Record| {
        let mut row = row.clone();
        let entry = row.fields.get_mut(field)?.entered.as_mut()?;
        entry.source.note = note.clone();
        Some(row)
    };
    if identical(&old.record, &new.record) || !identical(&noted(&old.record)?, &new.record) {
        return None;
    }
    let now = model.get(&change.target)?;
    let mut change = change.clone();
    let after = noted(now)?;
    change.entries.insert(field.clone(), entry(&after)?);
    let record = &mut change.records[0];
    record.before.as_mut()?.record = now.clone();
    record.after.as_mut()?.record = after;
    Some(change)
}

type Members<'a> = Option<(&'a Datum, Option<&'a Attribution>)>;

// Why: Independent edits share a membership list that the first edit may have created.
fn same_membership_change([a, b, c, d]: [Members; 4]) -> bool {
    if identical(a, c) && identical(b, d) || identical(a, b) && identical(c, d) {
        return true;
    }
    let writer = |row: Members| row.and_then(|(_, source)| source.cloned());
    let same_writer = writer(b) == writer(d);
    let [a, b, c, d] = [a, b, c, d].map(|row| match row {
        Some((Datum::List(ids), _)) => ids.as_slice(),
        _ => &[],
    });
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
    same_writer
        && ordered(a, b)
        && ordered(c, d)
        && delta(a, b) == delta(c, d)
        && delta(b, a) == delta(d, c)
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
            ("case", "loads" | "resisted_loads") | ("line", "elements") => {}
            _ => return false,
        }
        let states = [a, b, c, d];
        let entered = states.map(|f| {
            let entry = f?.entered.as_ref()?;
            Some((&entry.value, Some(&entry.source)))
        });
        let offered = states.map(|f| Some((f?.offered.as_ref()?, None)));
        same_membership_change(entered) && same_membership_change(offered)
    })
}

impl<'a, D: Document> History<'a, D> {
    // Why: The second result counts the steps that ran again, so a test can bound the work without a clock.
    pub(super) fn replay(
        &self,
        live: &[bool],
        mut states: Option<&mut States<D>>,
    ) -> Result<(Editor<'a, D>, usize), (usize, String)> {
        let now = self.applied();
        let first = (0..live.len()).find(|&i| live[i] != now[i]);
        let first = first.unwrap_or(live.len());
        if let Some(states) = &mut states {
            states.cut(first);
        }
        let (start, mut result) = self.start(first, &now);
        let mut replayed = 0;
        let mut writers = BTreeMap::new();
        for (i, step) in self.steps.iter().enumerate() {
            if !live[i] {
                continue;
            }
            let tx = &step.transaction;
            for (key, dependency) in &tx.dependencies {
                let previous = if dependency.written {
                    writers.insert(key, i)
                } else {
                    writers.get(key).copied()
                };
                if previous.filter(|i| Some(*i) >= dependency.since) != dependency.previous {
                    let reason =
                        format!("Step {} depends on {}", super::number(i), dependency.input);
                    return Err((i, reason));
                }
            }
            if i < start {
                continue;
            }
            replayed += 1;
            let settled = |id: &str| {
                let moved = (0..i).filter(|&j| live[j] != tx.ties.applied(j));
                moved
                    .into_iter()
                    .all(|j| !self.steps[j].transaction.edits(id))
            };
            for (input, change) in tx.inputs.iter().zip(&tx.changes) {
                let noted = restated(change, result.model());
                let expected = noted.filter(|_| settled(&change.target));
                let expected = expected.as_ref().unwrap_or(change);
                input.apply(&mut result, expected).map_err(|e| {
                    let reason = format!("Step {} cannot be preserved: {e}", super::number(i));
                    (i, reason)
                })?;
            }
            if let Some(states) = &mut states {
                states.add(i, &result, self.documents(&[i]).pack);
            }
        }
        Ok((result, replayed))
    }

    // Why: Every step before the first change is applied as it was, so its result still holds.
    fn start(&self, first: usize, now: &[bool]) -> (usize, Editor<'a, D>) {
        if !now[first..].contains(&true) {
            return (first, self.current.clone());
        }
        match self.states.before(first) {
            Some((i, state)) => (i + 1, state.restore(&self.opening)),
            None => (0, (*self.opening).clone()),
        }
    }
}

#[cfg(test)]
mod tests;
