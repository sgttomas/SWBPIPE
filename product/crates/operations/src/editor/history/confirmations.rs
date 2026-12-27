//! A personal confirmation follows the step that supplied the pending entry.
use super::{number, replay::Fault, Change, Document, History};
use crate::editor::{same_stored_value, Author, RecordChange};
use std::collections::BTreeMap;

type Field<'a> = (&'a str, &'a str);

// Why: An assistant's attempt or a repeated confirmation leaves the existing entry alone.
fn confirmed(change: &Change) -> Option<Field<'_>> {
    if change.author != Author::Person {
        return None;
    }
    let before = &change.records.first()?.before.as_ref()?.record;
    change.entries.iter().find_map(|(key, entry)| {
        let prior = before.fields.get(key)?.entered.as_ref()?;
        (prior.source.pending && entry.source.confirmation.is_some())
            .then_some((before.id.as_str(), key.as_str()))
    })
}

impl<D: Document> History<'_, D> {
    // Why: The last entry in either history must be present in both, even when replay starts at a checkpoint.
    pub(super) fn check_confirmations(&self, live: &[bool], first: usize) -> Result<(), Fault> {
        let mut looking = BTreeMap::new();
        for (i, step) in self.steps.iter().enumerate().rev() {
            if i < first && looking.is_empty() {
                break;
            }
            for change in step.transaction.changes.iter().rev() {
                if !looking.is_empty() {
                    for row in &change.records {
                        self.check_entries(row, i, live[i], &mut looking)?;
                    }
                }
                if i >= first && live[i] {
                    if let Some(key) = confirmed(change) {
                        looking.insert(key, i);
                    }
                }
            }
        }
        Ok(())
    }

    fn check_entries<'a>(
        &self,
        row: &'a RecordChange,
        step: usize,
        live: bool,
        looking: &mut BTreeMap<Field<'a>, usize>,
    ) -> Result<(), Fault> {
        let Some(after) = &row.after else {
            return Ok(());
        };
        let id = after.record.id.as_str();
        for (field, value) in &after.record.fields {
            let key = (id, field.as_str());
            let Some(&check) = looking.get(&key) else {
                continue;
            };
            let Some(entry) = value.entered.as_ref().filter(|e| e.source.pending) else {
                continue;
            };
            // Why: A source note or a same-value assignment keeps the entry it found.
            let old = row.before.as_ref().and_then(|s| s.record.entered(field));
            if old.is_some_and(|v| same_stored_value(v, &entry.value)) {
                continue;
            }
            let then = step == check || self.steps[check].transaction.ties.applied(step);
            if then != live {
                let reason = format!(
                    "Step {} cannot confirm {id}.{field} because step {} changes which entry is present",
                    number(check), number(step)
                );
                return Err(Fault {
                    step: check,
                    reason,
                    turns: Vec::new(),
                });
            }
            if then {
                looking.remove(&key);
            }
        }
        Ok(())
    }
}
