//! A personal confirmation follows the step that supplied the pending entry.
use super::{replay::Fault, Change, Document, History};
use crate::editor::{
    authoring::Transfers, same_stored_value, Author, Datum, Model, Record, RecordChange,
};
use std::collections::BTreeMap;

type Field<'a> = (&'a str, &'a str);

// Why: A cut can replace a boundary without changing even one byte of the original record.
#[derive(Default, PartialEq)]
pub(in crate::editor) struct Entries(BTreeMap<(String, String), Source>);

#[derive(PartialEq)]
enum Source {
    Replacement,
    Inherited(String),
}

impl Entries {
    pub(in crate::editor) fn new(before: &Model, after: &Model, transfers: Transfers) -> Self {
        let mut entries = BTreeMap::new();
        for (id, key) in transfers.replaced {
            if pending(after.get(&id).unwrap(), key).is_some() {
                entries.insert((id, key.into()), Source::Replacement);
            }
        }
        // Why: A rounded cut can change a weight's local components on either piece without replacing the input.
        if !transfers.preserved.is_empty() {
            let originals: BTreeMap<_, _> = transfers
                .copies
                .iter()
                .map(|(from, to)| (to, from))
                .collect();
            for (id, key) in transfers.preserved {
                let from = originals.get(&id).copied().unwrap_or(&id).clone();
                entries.entry((id, key)).or_insert(Source::Inherited(from));
            }
        }
        for (from, to) in transfers.copies {
            let original = before.get(&from).unwrap();
            let copy = after.get(&to).unwrap();
            for key in original.fields.keys() {
                let Some((old, next)) = pending(original, key).zip(pending(copy, key)) else {
                    continue;
                };
                if same_stored_value(old, next) {
                    // Why: An explicit replacement on the copy takes precedence over the source value.
                    entries
                        .entry((to.clone(), key.clone()))
                        .or_insert_with(|| Source::Inherited(from.clone()));
                }
            }
        }
        Self(entries)
    }
}

fn pending<'a>(row: &'a Record, key: &str) -> Option<&'a Datum> {
    let entry = row.fields.get(key)?.entered.as_ref()?;
    entry.source.pending.then_some(&entry.value)
}

#[derive(Clone, Copy)]
struct Check<'a> {
    step: usize,
    field: Field<'a>,
}

// Why: Several independently confirmed copies may lead back to one source entry.
type Looking<'a> = BTreeMap<Field<'a>, Vec<Check<'a>>>;

// Why: An assistant's attempt or a repeated confirmation leaves the existing entry alone.
fn confirmed(change: &Change) -> Option<Field<'_>> {
    if change.author != Author::Person {
        return None;
    }
    let before = &change.records.first()?.before.as_ref()?.record;
    change.entries.iter().find_map(|(key, entry)| {
        (entry.source.confirmation.is_some() && pending(before, key).is_some())
            .then_some((before.id.as_str(), key.as_str()))
    })
}

fn written<'a>(row: &'a RecordChange, looking: &Looking<'a>) -> Vec<Field<'a>> {
    let Some(after) = &row.after else {
        return Vec::new();
    };
    let id = after.record.id.as_str();
    looking
        .range((id, "")..)
        .take_while(|(key, _)| key.0 == id)
        .filter_map(|(&key, _)| {
            let field = key.1;
            let new = pending(&after.record, field)?;
            // Why: A source note or a same-value assignment keeps the entry it found.
            let old = row.before.as_ref().and_then(|s| s.record.entered(field));
            old.is_none_or(|v| !same_stored_value(v, new))
                .then_some(key)
        })
        .collect()
}

impl<D: Document> History<'_, D> {
    // Why: The last entry in either history must be present in both, even when replay starts at a checkpoint.
    pub(super) fn check_confirmations(&self, live: &[bool], first: usize) -> Result<(), Fault> {
        let mut looking = Looking::new();
        for (i, step) in self.steps.iter().enumerate().rev() {
            if i < first && looking.is_empty() {
                break;
            }
            let tx = &step.transaction;
            for (change, input) in tx.changes.iter().zip(&tx.inputs).rev() {
                if !looking.is_empty() {
                    self.check_entries(change, &input.captured.entries, i, live[i], &mut looking)?;
                }
                if i >= first && live[i] {
                    if let Some(field) = confirmed(change) {
                        looking
                            .entry(field)
                            .or_default()
                            .push(Check { step: i, field });
                    }
                }
            }
        }
        Ok(())
    }

    fn check_entries<'a>(
        &self,
        change: &'a Change,
        entries: &'a Entries,
        step: usize,
        live: bool,
        looking: &mut Looking<'a>,
    ) -> Result<(), Fault> {
        let mut inherited = Vec::new();
        for ((id, key), source) in &entries.0 {
            let checks = self.take_checks((id, key), step, live, looking)?;
            if let (Source::Inherited(from), Some(checks)) = (source, checks) {
                inherited.push(((from.as_str(), key.as_str()), checks));
            }
        }
        for row in &change.records {
            for field in written(row, looking) {
                self.take_checks(field, step, live, looking)?;
            }
        }
        // Why: A copy reads its source before the same operation changes that source.
        for (field, checks) in inherited {
            looking.entry(field).or_default().extend(checks);
        }
        Ok(())
    }

    fn take_checks<'a>(
        &self,
        field: Field<'a>,
        step: usize,
        live: bool,
        looking: &mut Looking<'a>,
    ) -> Result<Option<Vec<Check<'a>>>, Fault> {
        let Some(checks) = looking.get(&field) else {
            return Ok(None);
        };
        for check in checks {
            let then = step == check.step || self.steps[check.step].transaction.ties.applied(step);
            if then != live {
                let (id, field) = check.field;
                let reason = format!(
                    "Step {} cannot confirm {id}.{field} because step {} changes which entry is present",
                    self.steps[check.step].transaction.number, self.steps[step].transaction.number
                );
                return Err(Fault {
                    step: check.step,
                    reason,
                    turns: Vec::new(),
                });
            }
        }
        Ok(if live { looking.remove(&field) } else { None })
    }
}
