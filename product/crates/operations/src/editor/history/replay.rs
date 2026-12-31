//! Reapply retained edits in their original order on private documents.
use super::{identical, states::States, History};
use crate::editor::{
    creation::separation,
    transform::{same_centre, ArmFrame},
    Arguments, Call, Change, Document, Editor, Model, Origin, Record, RecordChange,
};
use open_pipe_stress_canonical_json::model::{Attribution, Datum, Quantity};
use std::collections::{BTreeMap, BTreeSet};

pub(super) struct Input {
    pub(super) call: Call,
    pub(super) captured: super::Capture,
    imported: Option<Origin>,
    predecessors: Vec<String>,
    placed: Option<Placed>,
}

// Why: An entered offset says where it lies on the component only together with the chord at that time.
struct Placed {
    frame: ArmFrame,
    rests: BTreeSet<String>,
}

impl Placed {
    fn new(after: &Model, call: &Call) -> Option<Self> {
        // Why: A transform turns the offset itself, so nobody entered it.
        if let Arguments::Transform { .. } = call.arguments {
            return None;
        }
        let member = after.get(call.arguments.target())?;
        let frame = ArmFrame::capture(after, member)?;
        let ends =
            |row: &Record| ["from_node", "to_node"].map(|key| row.text(key).map(String::from));
        let own = ends(member);
        let span = member.text("replaces_span").and_then(|id| after.get(id));
        let ends = match span {
            Some(span) if own.contains(&None) => ends(span),
            _ => own,
        };
        let rests = ends.into_iter().flatten().chain([member.id.clone()]);
        Some(Self {
            frame,
            rests: rests.collect(),
        })
    }
}

// Why: A refusal names the turns that an entered offset conflicts with, not only the step that stopped.
pub(super) struct Fault {
    pub step: usize,
    pub reason: String,
    pub turns: Vec<usize>,
}

enum Refusal {
    Reason(String),
    Offset,
}

impl From<String> for Refusal {
    fn from(reason: String) -> Self {
        Self::Reason(reason)
    }
}

pub(super) const OFFSET: &str = "centre_of_gravity_";

// Why: A turn carries the offset that it finds. Only what this edit gave the offset can stay behind.
fn given(change: &Change) -> Option<Record> {
    let keys = change.entries.keys();
    let supplied = keys.filter(|key| key.starts_with(OFFSET)).count();
    let on = |row: &&RecordChange| {
        let after = row.after.as_ref();
        after.is_some_and(|s| s.record.id == change.target)
    };
    let row = change.records.iter().find(on).filter(|_| supplied > 0)?;
    let mut given = row.after.as_ref()?.record.clone();
    let Some(before) = row.before.as_ref().map(|s| &s.record) else {
        return Some(given);
    };
    if same_centre(before, &given) {
        return None;
    }
    if supplied < 3 {
        let fields = given.fields.iter_mut();
        for (key, field) in fields.filter(|(key, _)| key.starts_with(OFFSET)) {
            let entry = field.entered.as_mut().map(|entry| &mut entry.value);
            if let Some((Datum::Quantity(new), old)) = entry.zip(before.quantity(key)) {
                if let Ok(value) = separation(old, new, "m") {
                    *new = Quantity {
                        value,
                        unit: "m".into(),
                    };
                }
            }
        }
    }
    Some(given)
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
        captured: super::Capture,
        imported: Option<Origin>,
    ) -> Self {
        let placed = Placed::new(after, call);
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
            captured,
            imported,
            predecessors,
            placed,
        }
    }

    pub(super) fn pack(call: &Call) -> Self {
        Self {
            call: call.clone(),
            captured: Default::default(),
            imported: None,
            predecessors: Vec::new(),
            placed: None,
        }
    }

    fn apply<D: Document>(
        &self,
        editor: &mut Editor<'_, D>,
        original: &Change,
        only_splits: impl Fn(&str, &str) -> bool,
    ) -> Result<(), Refusal> {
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
        let (result, captured) = editor.step(
            original.author,
            &original.request,
            &call,
            self.imported.clone(),
            self.captured.selected.as_ref(),
        )?;
        // Why: The same components point another way on a pipe that lies elsewhere.
        if result.relied != original.relied {
            return Err(format!(
                "The weight in the edit to {} would turn with its pipe",
                original.target
            )
            .into());
        }
        let placed = self.placed.as_ref().zip(given(original));
        if placed.is_some_and(|(at, given)| at.frame.would_turn(&given, editor.model())) {
            return Err(Refusal::Offset);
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
        let expansion = |id: &str, field: &str| {
            matches!(call.arguments, Arguments::Split { .. }) && only_splits(id, field)
        };
        if captured.entries != self.captured.entries
            || !identical(&result.entries, &original.entries)
            || new.len() != old.len()
            || !new
                .into_iter()
                .zip(old)
                .all(|(new, old)| equivalent(old, new, &original.target, expansion))
        {
            return Err(format!(
                "The edit to {} depends on the selected work",
                original.target
            )
            .into());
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

fn writes_list(change: &Change, id: &str, field: &str) -> bool {
    change.records.iter().any(|row| {
        let [before, after] = [&row.before, &row.after].map(|snapshot| {
            let row = snapshot.as_ref().filter(|s| s.record.id == id)?;
            row.record.fields.get(field)
        });
        before != after
    })
}

fn equivalent(
    original: &RecordChange,
    replayed: &RecordChange,
    target: &str,
    expansion: impl Fn(&str, &str) -> bool,
) -> bool {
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
            ("case", "loads" | "resisted_loads" | "pressure_regions")
            | ("line", "elements")
            | ("pressure_region", "members") => {}
            // Why: Only a split inserts each continuation beside its source on the load.
            ("weight_load" | "temperature_load" | "pressure_load" | "seismic_load", "elements")
            | ("wind_load", "elements" | "spans")
                if expansion(&old.id, field) => {}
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
    fn checked_steps<'s>(
        &'s self,
        live: &'s [bool],
    ) -> impl Iterator<Item = Result<(usize, &'s super::Transaction<D>), Fault>> {
        let mut writers = BTreeMap::new();
        self.steps
            .iter()
            .enumerate()
            .filter(move |(i, _)| live[*i])
            .map(move |(i, step)| {
                let tx = &step.transaction;
                for (key, dependency) in &tx.dependencies {
                    let previous = if dependency.written {
                        writers.insert(key, step.transaction.number)
                    } else {
                        writers.get(key).copied()
                    };
                    if previous.filter(|i| Some(*i) >= dependency.since) != dependency.previous {
                        let reason =
                            format!("Step {} depends on {}", self.steps[i].transaction.number, dependency.input);
                        return Err(Fault {
                            step: i,
                            reason,
                            turns: Vec::new(),
                        });
                    }
                }
                Ok((i, tx.as_ref()))
            })
    }

    pub(super) fn restore(
        &mut self,
        live: &[bool],
        selected: &[usize],
        redo: bool,
    ) -> Result<(), String> {
        // Why: A history of opens alone never changed the model or populated its state cache.
        if self.steps.iter().all(|s| s.transaction.opened.is_some()) {
            let mut other = &self.opening.other;
            for item in self.checked_steps(live) {
                let (_, tx) = item.map_err(|fault| fault.reason)?;
                other = &tx.opened.as_ref().unwrap().document;
            }
            self.current.other = other.clone();
        } else {
            let mut states = self.states.clone();
            let restored = self.replay(live, Some(&mut states));
            let (restored, _) = restored.map_err(|fault| self.resolve(fault, selected, redo))?;
            restored.model.stored();
            self.states = states;
            self.current = restored;
        }
        Ok(())
    }

    // Why: The second result counts the steps that ran again, so a test can bound the work without a clock.
    pub(super) fn replay(
        &self,
        live: &[bool],
        mut states: Option<&mut States<D>>,
    ) -> Result<(Editor<'a, D>, usize), Fault> {
        let now = self.applied();
        let first = (0..live.len()).find(|&i| live[i] != now[i]);
        let first = first.unwrap_or(live.len());
        self.check_confirmations(live, first)?;
        if let Some(states) = &mut states {
            states.cut(first);
        }
        let (start, seed) = self.start(first);
        let mut result = match seed {
            Seed::Editor(editor) => editor.clone(),
            Seed::Cached(state) => state.restore(&self.opening),
        };
        let mut replayed = 0;
        for item in self.checked_steps(live) {
            let (i, tx) = item?;
            if i < start {
                continue;
            }
            replayed += 1;
            if let Some(opened) = &tx.opened {
                result.other = opened.document.clone();
                continue;
            }
            let moved = (0..i)
                .filter(|&j| live[j] != tx.ties.applied(j))
                .map(|j| &self.steps[j].transaction);
            let settled = |id: &str| moved.clone().all(|earlier| !earlier.edits(id));
            // Why: A cut can insert the same tail even after a direct edit reordered the list.
            let only_splits = |id: &str, field: &str| {
                moved
                    .clone()
                    .flat_map(|tx| tx.inputs.iter().zip(&tx.changes))
                    .all(|(input, edit)| {
                        matches!(input.call.arguments, Arguments::Split { .. })
                            || !writes_list(edit, id, field)
                    })
            };
            for (input, change) in tx.inputs.iter().zip(&tx.changes) {
                let noted = restated(change, result.model());
                let expected = noted.filter(|_| settled(&change.target));
                let expected = expected.as_ref().unwrap_or(change);
                let done = input.apply(&mut result, expected, only_splits);
                done.map_err(|refusal| {
                    let (reason, turns) = match refusal {
                        Refusal::Reason(reason) => (reason, Vec::new()),
                        Refusal::Offset => {
                            let reason = format!(
                                "The centre of gravity on {} would no longer lie as entered",
                                change.target
                            );
                            (reason, self.turns(i, live, input))
                        }
                    };
                    Fault {
                        step: i,
                        reason: format!("Step {} cannot be preserved: {reason}", self.steps[i].transaction.number),
                        turns,
                    }
                })?;
            }
            if let Some(states) = &mut states {
                states.add(i, &result);
            }
        }
        Ok((result, replayed))
    }

    // Why: Of the earlier steps not as they were at entry, only one that moves the chord can matter.
    fn turns(&self, step: usize, live: &[bool], input: &Input) -> Vec<usize> {
        let ties = &self.steps[step].transaction.ties;
        let moved = (0..step).filter(|&j| live[j] != ties.applied(j));
        let rests = &input.placed.as_ref().unwrap().rests;
        moved
            .filter(|&j| self.steps[j].transaction.ties.turns(rests))
            .collect()
    }

    // Why: Every step before the first change is applied as it was, so its result still holds.
    fn start(&self, first: usize) -> (usize, Seed<'_, 'a, D>) {
        if !self.steps[first..].iter().any(|step| step.applied) {
            return (first, Seed::Editor(&self.current));
        }
        match self.states.before(first) {
            Some((i, state)) => (i + 1, Seed::Cached(state)),
            None => (0, Seed::Editor(&self.opening)),
        }
    }

    /// Inspect the inputs before attempting a move. A dependency may still prevent replay.
    pub fn travel_inputs(
        &self,
        action: super::Travel,
    ) -> Result<super::TravelInputs<'_, 'a, D>, String> {
        let selected = self.select(action)?;
        let (start, seed) = self.start(selected[0]);
        let seed = match seed {
            Seed::Editor(editor) => editor.other(),
            Seed::Cached(state) => state.other(),
        };
        Ok(super::TravelInputs {
            history: self,
            selected,
            start,
            seed,
        })
    }
}

enum Seed<'h, 'a, D> {
    Editor(&'h Editor<'a, D>),
    Cached(&'h super::states::State<D>),
}

#[cfg(test)]
mod tests;
