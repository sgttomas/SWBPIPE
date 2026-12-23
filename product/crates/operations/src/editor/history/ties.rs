//! Keep a turn of a pipe and an edit of a weight on it in the order they were made.
use super::{number, Change, Document, History};
use crate::editor::transform::Reliance;
use std::collections::{BTreeSet, VecDeque};

type Move = (usize, bool);

pub(super) struct Ties {
    turned: BTreeSet<String>,
    weighed: Vec<Reliance>,
    // Why: An entry on a pipe also relies on each earlier turn that was undone at the time.
    applied: Vec<bool>,
}

impl Ties {
    pub(super) fn new(changes: &[Change], applied: Vec<bool>) -> Self {
        let turned = changes.iter().flat_map(|c| c.turned.iter().cloned());
        let weighed = changes.iter().flat_map(|c| c.relied.iter().cloned());
        Self {
            turned: turned.collect(),
            weighed: weighed.collect(),
            applied,
        }
    }

    pub(super) fn applied(&self, earlier: usize) -> bool {
        self.applied[earlier]
    }

    fn shared<'t>(&'t self, other: &'t Self) -> Option<&'t Reliance> {
        let on = |a: &'t Self, b: &Self| a.weighed.iter().find(|w| w.on(&b.turned));
        on(self, other).or_else(|| on(other, self))
    }
}

impl<D: Document> History<'_, D> {
    fn tie(&self, a: usize, b: usize) -> Option<&Reliance> {
        let [a, b] = [a, b].map(|i| &self.steps[i].transaction.ties);
        a.shared(b)
    }

    // Why: A step applied beside a tied one stays true only while that one stays as it was.
    fn at_entry(&self, step: usize, earlier: usize) -> bool {
        self.steps[step].transaction.ties.applied(earlier)
    }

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
        let Some((step, other, Reliance { weight, pipe, .. })) = cause else {
            return Ok(());
        };
        let way = self.way(moves, selected, redo).map_or_else(
            || "Undo from the newest step back instead".into(),
            |moves| {
                let moves = moves.iter().map(|&(i, state)| {
                    let way = if state { "redo" } else { "undo" };
                    format!("{way} step {}", number(i))
                });
                format!("First {}", moves.collect::<Vec<_>>().join(", then "))
            },
        );
        Err(format!(
            "Step {} and step {} depend on each other through weight {weight} on {pipe}. {way}",
            number(step),
            number(other),
        ))
    }

    fn plan(&self, step: usize, state: bool, live: &mut [bool], moves: &mut Vec<Move>) {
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

    // Why: Steps can also rely on each other's values, in either document. Whatever a move would
    // break goes back before it, so the named steps work as written.
    fn way(&self, moves: Vec<Move>, selected: &[usize], redo: bool) -> Option<Vec<Move>> {
        let mut live = self.applied();
        let mut ahead: VecDeque<_> = moves.into_iter().map(|step| vec![step]).collect();
        ahead.push_back(selected.iter().map(|&i| (i, redo)).collect());
        let mut taken = Vec::new();
        // Why: Each blocked move sends back one more step, so this many tries always suffice.
        for _ in 0..=2 * live.len() + 1 {
            let Some(next) = ahead.pop_front() else {
                taken.truncate(taken.len() - selected.len());
                return Some(taken);
            };
            let mut trial = live.clone();
            for &(i, state) in &next {
                trial[i] = state;
            }
            if trial == live {
                continue;
            }
            match self.replay(&trial) {
                Ok(_) => {
                    live = trial;
                    taken.extend(next);
                }
                Err((step, _)) if next.iter().any(|&(i, _)| i == step) => return None,
                Err((step, _)) => {
                    let mut first = Vec::new();
                    self.plan(step, false, &mut live.clone(), &mut first);
                    ahead.push_front(next);
                    for step in first.into_iter().rev() {
                        ahead.push_front(vec![step]);
                    }
                }
            }
        }
        None
    }
}
