//! Reapply retained edits in their original order on private documents.
use super::{identical, number, History};
use crate::editor::{
    sources::Selected,
    transform::{bearing, coupled, Bearing},
    Arguments, Call, Change, Datum, Document, Editor, Model, Origin, Record, RecordChange,
};
use std::collections::{BTreeMap, BTreeSet, VecDeque};

// Why: Few turns are ever undone out of order around one weight. This only bounds the search.
const MOVES_TRIED: usize = 256;

pub(super) struct Input {
    call: Call,
    selected: Option<Selected>,
    imported: Option<Origin>,
    predecessors: Vec<String>,
    stated: Vec<(String, Option<Bearing>)>,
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
fn stated(model: &Model, change: &Change) -> Vec<(String, Option<Bearing>)> {
    let entered = change.records.iter().filter_map(|record| {
        let row = after(record).filter(|row| !change.corrected.contains(&row.id))?;
        let old = before(record).map(values);
        old.is_none_or(|old| !identical(old, values(row)))
            .then_some(row)
    });
    entered
        .map(|row| (row.id.clone(), bearing(model, row)))
        .collect()
}

struct Turned {
    weight: String,
    pipe: String,
    step: u64,
}

impl Turned {
    fn remains(&self, model: &Model) -> bool {
        let row = model.get(&self.weight);
        row.is_some_and(crate::load_state_authoring::explicit_weight)
    }
}

pub(super) struct Replayed<'a, D> {
    pub editor: Editor<'a, D>,
    // Why: True when undoing in order from here would meet a weight that has turned.
    pub blocked: bool,
}

struct Stopped {
    turned: Vec<Turned>,
    reason: String,
}

#[derive(Default)]
struct Weights<'c> {
    turned: Vec<Turned>,
    held: Option<Turned>,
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
        for (id, entered) in &self.stated {
            // Why: Only the latest entry counts. An earlier one has been replaced as a whole.
            weights.turned.retain(|t| t.weight != *id);
            let Some(entered) = entered else {
                continue;
            };
            let model = editor.model();
            let row = model.get(id);
            let now = row.and_then(|row| bearing(model, row)).unwrap_or_default();
            let turned = || Turned {
                weight: id.clone(),
                pipe: (row.and_then(|row| row.text("element")).unwrap_or_default()).into(),
                step,
            };
            if !entered.agrees(&now) {
                weights.turned.push(turned());
            }
            if *id == original.target && !entered.same_axes(&now) {
                weights.held = Some(turned());
            }
        }
        if !weights.same_edit(original, &result) {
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
    fn after(&self, selected: &[usize], redo: bool) -> Vec<bool> {
        let mut live = self.applied();
        for &i in selected {
            live[i] = redo;
        }
        live
    }

    pub(super) fn rebuild(
        &self,
        selected: &[usize],
        redo: bool,
    ) -> Result<Replayed<'a, D>, String> {
        self.replay(&self.after(selected, redo)).map_err(|stopped| {
            let Some(Turned { weight, pipe, step }) = stopped.turned.last() else {
                return stopped.reason;
            };
            // Why: Taking back a later edit of the weight restores what this entry said at the time.
            let edits = |change: &Change| {
                let mut rows = change.records.iter().filter_map(|r| after(r).or(before(r)));
                rows.any(|row| row.id == *weight) && !change.corrected.contains(weight)
            };
            let restores = !redo
                && selected.iter().any(|&i| {
                    let changes = &self.steps[i].transaction.changes;
                    number(i) > *step && changes.iter().any(edits)
                });
            if !restores && stopped.turned.iter().any(|t| t.remains(self.model())) {
                return format!(
                    "Weight {weight} on {pipe} was entered in step {step}, when {pipe} had other \
                     axes. Undo step {step} or delete the weight first"
                );
            }
            let way = match self.way(self.applied(), selected, redo) {
                None => "Undo from the newest step back instead".to_owned(),
                Some(moves) => {
                    let moves = moves.into_iter().map(|(i, redo)| {
                        let way = if redo { "redo" } else { "undo" };
                        format!("{way} step {}", number(i))
                    });
                    format!("First {}", moves.collect::<Vec<_>>().join(", then "))
                }
            };
            format!(
                "Weight {weight} on {pipe} would go back to its entry in step {step}, when {pipe} \
                 had other axes. {way}"
            )
        })
    }

    // Why: Each move is tried from where the one before it leaves the history, so the message can be followed.
    fn way(&self, live: Vec<bool>, selected: &[usize], redo: bool) -> Option<Vec<(usize, bool)>> {
        let last = *selected.last()?;
        let then = &self.steps[last].transaction.applied;
        let mut seen = BTreeSet::from([live.clone()]);
        let mut open = VecDeque::from([(live, Vec::new())]);
        while let Some((live, moves)) = open.pop_front() {
            for i in (0..last).filter(|i| live[*i] != then[*i] && !selected.contains(i)) {
                let mut next = live.clone();
                next[i] = then[i];
                if seen.len() > MOVES_TRIED
                    || !seen.insert(next.clone())
                    || self.replay(&next).is_err()
                {
                    continue;
                }
                let mut moves = moves.clone();
                moves.push((i, then[i]));
                let mut end = next.clone();
                for &i in selected {
                    end[i] = redo;
                }
                if self.replay(&end).is_ok() {
                    return Some(moves);
                }
                open.push_back((next, moves));
            }
        }
        None
    }

    // Why: A person who undoes in order and follows each message must always arrive at the opening.
    pub(super) fn reaches_opening(&self, selected: &[usize], redo: bool) -> bool {
        let mut live = self.after(selected, redo);
        while let Some(last) = live.iter().rposition(|applied| *applied) {
            let mut next = live.clone();
            next[last] = false;
            match self.replay(&next) {
                Ok(replayed) if !replayed.blocked => return true,
                Ok(_) => {}
                Err(_) => {
                    let Some(moves) = self.way(live, &[last], false) else {
                        return false;
                    };
                    for (i, applied) in moves {
                        next[i] = applied;
                    }
                }
            }
            live = next;
        }
        true
    }

    fn replay(&self, live: &[bool]) -> Result<Replayed<'a, D>, Stopped> {
        let mut result = (*self.opening).clone();
        let mut writers = BTreeMap::new();
        let mut weights = Weights::default();
        let mut blocked = false;
        for (i, step) in self.steps.iter().enumerate() {
            let tx = &step.transaction;
            let corrected = tx.changes.iter().flat_map(|c| &c.corrected);
            weights.corrected.extend(corrected.map(String::as_str));
            if !live[i] {
                let targets = tx.changes.iter().map(|c| c.target.as_str());
                weights.undone.extend(targets);
                continue;
            }
            for (key, dependency) in &tx.dependencies {
                if writers.insert(key, i) != dependency.previous {
                    return Err(Stopped {
                        turned: Vec::new(),
                        reason: format!("Step {} depends on {}", number(i), dependency.input),
                    });
                }
            }
            for (input, change) in tx.inputs.iter().zip(&tx.changes) {
                let step = number(i);
                weights.held = None;
                if let Err(reason) = input.apply(&mut result, change, step, &mut weights) {
                    return Err(Stopped {
                        turned: weights.held.into_iter().collect(),
                        reason: format!("Step {step} cannot be preserved: {reason}"),
                    });
                }
            }
            blocked |= weights.turned.iter().any(|t| t.remains(result.model()));
        }
        weights.turned.retain(|t| t.remains(result.model()));
        if !weights.turned.is_empty() {
            return Err(Stopped {
                turned: weights.turned,
                reason: String::new(),
            });
        }
        Ok(Replayed {
            editor: result,
            blocked,
        })
    }
}

#[cfg(test)]
mod tests;
