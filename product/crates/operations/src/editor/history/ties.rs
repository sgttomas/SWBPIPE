//! Keep a turn of a pipe and an edit of a weight on it in the order they were made.
use super::{number, Change, Document, History};
use crate::editor::transform::tied;
use std::collections::{BTreeMap, BTreeSet};

pub(super) struct Ties {
    turned: BTreeSet<String>,
    weighed: BTreeMap<String, String>,
    // Why: An entry on a pipe also relies on each earlier turn that was undone at the time.
    applied: Vec<bool>,
}

impl Ties {
    pub(super) fn new(changes: &[Change], applied: Vec<bool>) -> Self {
        let mut turned = BTreeSet::new();
        let mut weighed = BTreeMap::new();
        for change in changes {
            turned.extend(change.turned.iter().cloned());
            for record in &change.records {
                if record.before.as_ref().map(|s| &s.record)
                    == record.after.as_ref().map(|s| &s.record)
                {
                    continue;
                }
                for row in [&record.before, &record.after].into_iter().flatten() {
                    let row = &row.record;
                    if let Some(pipe) = tied(row).filter(|_| !change.corrected.contains(&row.id)) {
                        weighed.insert(pipe.to_owned(), row.id.clone());
                    }
                }
            }
        }
        Self {
            turned,
            weighed,
            applied,
        }
    }

    fn shared<'t>(&'t self, other: &'t Self) -> Option<(&'t String, &'t String)> {
        let on = |weighed: &'t BTreeMap<_, _>, turned: &BTreeSet<_>| {
            weighed.iter().find(|(pipe, _)| turned.contains(*pipe))
        };
        on(&self.weighed, &other.turned).or_else(|| on(&other.weighed, &self.turned))
    }
}

impl<D: Document> History<'_, D> {
    fn tie(&self, a: usize, b: usize) -> Option<(&String, &String)> {
        let [a, b] = [a, b].map(|i| &self.steps[i].transaction.ties);
        a.shared(b)
    }

    // Why: A step applied beside a tied one stays true only while that one stays as it was.
    fn at_entry(&self, step: usize, earlier: usize) -> bool {
        self.steps[step].transaction.ties.applied[earlier]
    }

    /// Refuse a move that would leave a turn and an edit of a weight on that pipe out of order.
    pub(super) fn keep_order(&self, selected: &[usize], redo: bool) -> Result<(), String> {
        let mut moves = Vec::new();
        let mut live = self.applied();
        let mut cause = None;
        for &i in selected {
            // Why: Steps after this one go back latest first. Steps before it return in their order.
            for other in (i + 1..live.len()).rev().chain((0..i).filter(|_| redo)) {
                let moves_with_it = selected.contains(&other);
                let stays_true = if other > i {
                    !live[other]
                } else {
                    live[other] == self.at_entry(i, other)
                };
                if moves_with_it || stays_true {
                    continue;
                }
                if let Some(tie) = self.tie(i, other) {
                    cause = Some((i, other, tie));
                    let state = other < i && self.at_entry(i, other);
                    self.plan(other, state, &mut live, &mut moves);
                }
            }
        }
        let Some((step, other, (pipe, weight))) = cause else {
            return Ok(());
        };
        Err(format!(
            "Step {} and step {} depend on each other through weight {weight} on {pipe}. {}",
            number(step),
            number(other),
            self.describe(&moves)
        ))
    }

    fn plan(&self, step: usize, state: bool, live: &mut [bool], moves: &mut Vec<(usize, bool)>) {
        for later in (step + 1..live.len()).rev() {
            if live[later] && self.tie(step, later).is_some() {
                self.plan(later, false, live, moves);
            }
        }
        for earlier in (0..step).filter(|_| state) {
            let entry = self.at_entry(step, earlier);
            if live[earlier] != entry && self.tie(step, earlier).is_some() {
                self.plan(earlier, entry, live, moves);
            }
        }
        if live[step] != state {
            live[step] = state;
            moves.push((step, state));
        }
    }

    fn describe(&self, moves: &[(usize, bool)]) -> String {
        let mut live = self.applied();
        let accepted = moves.iter().all(|&(i, state)| {
            live[i] = state;
            self.replay(&live).is_ok()
        });
        // Why: Steps can also rely on each other's values. Undo in order never meets a conflict.
        if !accepted {
            return "Undo from the newest step back instead".into();
        }
        let moves = moves.iter().map(|&(i, state)| {
            let way = if state { "redo" } else { "undo" };
            format!("{way} step {}", number(i))
        });
        format!("First {}", moves.collect::<Vec<_>>().join(", then "))
    }
}
