//! Keep a turn of a pipe or component and an edit of what lies on it in the order they were made.
use super::{replay::Fault, Change, Document, History};
use crate::editor::transform::Reliance;
use open_pipe_stress_canonical_json::model::Author;
use std::collections::{BTreeSet, VecDeque};

type Move = (usize, bool);

pub(super) struct Ties {
    turned: BTreeSet<String>,
    weighed: Vec<Reliance>,
    // Why: An entry on a pipe also relies on each earlier turn that was undone at the time.
    applied: Option<Vec<bool>>,
}

impl Ties {
    pub(super) fn new(changes: &[Change], applied: Vec<bool>) -> Self {
        // Why: Pack dependencies use stable step numbers and never depend on a model turn or weight.
        if changes.iter().all(|c| c.records.is_empty()) {
            return Self::independent();
        }
        let turned = changes.iter().flat_map(|c| c.turned.iter().cloned());
        let weighed = changes.iter().flat_map(|c| c.relied.iter().cloned());
        Self {
            turned: turned.collect(),
            weighed: weighed.collect(),
            applied: Some(applied),
        }
    }

    pub(super) fn independent() -> Self {
        Self { turned: BTreeSet::new(), weighed: Vec::new(), applied: None }
    }

    pub(super) fn applied(&self, earlier: usize) -> bool {
        self.applied.as_ref().is_some_and(|mask| mask[earlier])
    }

    pub(super) fn turns(&self, rests: &BTreeSet<String>) -> bool {
        !self.turned.is_disjoint(rests)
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
        let mut newest: Option<(usize, usize, &Reliance)> = None;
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
                    // Why: Later steps come before earlier ones here, and the latest goes back first.
                    if newest.is_none_or(|(_, known, _)| other > i && other > known) {
                        newest = cause;
                    }
                    let state = other < i && self.at_entry(i, other);
                    self.plan(other, state, &mut live, &mut moves);
                }
            }
        }
        let Some((cause, newest)) = cause.zip(newest) else {
            return Ok(());
        };
        let (pair, way) = match self.directions(moves, selected, redo) {
            Ok(way) => (cause, way),
            Err(fallback) => (newest, fallback),
        };
        let (step, other, Reliance { weight, pipe, .. }) = pair;
        Err(format!(
            "Step {} and step {} depend on each other through weight {weight} on {pipe}. {way}",
            self.steps[step].transaction.number,
            self.steps[other].transaction.number,
        ))
    }

    // Why: An offset entered for another direction can be kept only if the right steps move first.
    pub(super) fn resolve(&self, fault: Fault, selected: &[usize], redo: bool) -> String {
        let chosen = fault.turns.iter().find(|turn| selected.contains(turn));
        let Some(&turn) = chosen.or(fault.turns.last()) else {
            return fault.reason;
        };
        let mut moves = Vec::new();
        self.clear(&fault, selected, &mut self.applied(), &mut moves);
        let way = self.directions(moves, selected, redo);
        let way = way.unwrap_or_else(|sure| sure);
        let named = |step: usize| {
            let actor = match self.steps[step].transaction.actor().0 {
                Author::Person => "person",
                Author::Assistant => "assistant",
            };
            format!("step {} by the {actor}", self.steps[step].transaction.number)
        };
        format!(
            "{}. It was entered in {} and depends on the turn in {}. {way}",
            fault.reason,
            named(fault.step),
            named(turn),
        )
    }

    fn directions(
        &self,
        moves: Vec<Move>,
        selected: &[usize],
        redo: bool,
    ) -> Result<String, String> {
        let Some(moves) = self.way(moves, selected, redo, &mut 0) else {
            return Err(self.sure(selected, redo));
        };
        let moves = moves.iter().map(|&(i, state)| {
            let way = if state { "redo" } else { "undo" };
            format!("{way} step {}", self.steps[i].transaction.number)
        });
        let moves = moves.collect::<Vec<_>>().join(", then ");
        Ok(format!("First {moves}"))
    }

    // Why: Steps that once applied together do so again when each returns in its order.
    fn sure(&self, selected: &[usize], redo: bool) -> String {
        let latest = selected.iter().max().filter(|_| redo);
        let Some(&latest) = latest else {
            return "Undo from the newest step back instead".into();
        };
        let request = self.redo.iter().rev();
        let request = request
            .filter(|group| group.steps.len() > 1)
            .find(|group| group.steps == selected);
        let wanted = match request {
            Some(group) => group.before.clone(),
            None => (0..=latest)
                .filter(|&i| i == latest || self.at_entry(latest, i))
                .collect(),
        };
        let applied = |i: usize| self.steps[i].applied;
        let missing = wanted.iter().copied().find(|&i| !applied(i));
        let back = (0..self.steps.len())
            .find(|&i| applied(i) && (!wanted.contains(&i) || missing.is_some_and(|m| i > m)));
        let again = wanted
            .into_iter()
            .filter(|&i| !applied(i) || back.is_some_and(|b| i >= b));
        let again = format!("redo {} in order", spans(again.map(|i| self.steps[i].transaction.number)));
        let back = back.map_or(String::new(), |b| {
            format!(
                "undo each step from the newest back to step {}, then ",
                self.steps[b].transaction.number
            )
        });
        format!("To be sure, {back}{again}")
    }

    // Why: A step in the way goes back. A step being moved needs each turn as it was at its entry.
    fn clear(&self, fault: &Fault, moving: &[usize], live: &mut [bool], moves: &mut Vec<Move>) {
        if !moving.contains(&fault.step) {
            return self.plan(fault.step, false, live, moves);
        }
        let [back, forward]: [Vec<_>; 2] = [false, true].map(|state| {
            let turns = fault.turns.iter().copied();
            turns
                .filter(|&turn| self.at_entry(fault.step, turn) == state)
                .collect()
        });
        for turn in back.into_iter().rev() {
            self.plan(turn, false, live, moves);
        }
        for turn in forward {
            self.plan(turn, true, live, moves);
        }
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

    // Why: Steps can also rely on each other's values. What a move would break goes back before it.
    fn way(
        &self,
        moves: Vec<Move>,
        selected: &[usize],
        redo: bool,
        replayed: &mut usize,
    ) -> Option<Vec<Move>> {
        let mut live = self.applied();
        // Why: A refusal must not take much longer than the undo itself, which replays every step once.
        let count = |live: &[bool]| live.iter().filter(|l| **l).count();
        let limit = (2 * (count(&live) + selected.len() + 1)).max(30);
        let mut attempt = |trial: &[bool]| {
            let cost = count(trial);
            if *replayed + cost > limit {
                return None;
            }
            *replayed += cost;
            Some(self.replay(trial, None).map(|_| ()))
        };
        let mut ahead: VecDeque<_> = moves.into_iter().map(|step| vec![step]).collect();
        ahead.push_back(selected.iter().map(|&i| (i, redo)).collect());
        let mut taken = Vec::new();
        while let Some(next) = ahead.pop_front() {
            let mut trial = live.clone();
            for &(i, state) in &next {
                trial[i] = state;
            }
            if trial == live {
                continue;
            }
            match attempt(&trial)? {
                Ok(()) => {
                    live = trial;
                    taken.extend(next);
                }
                Err(fault) => {
                    let moving: Vec<_> = next.iter().map(|&(i, _)| i).collect();
                    let mut first = Vec::new();
                    self.clear(&fault, &moving, &mut live.clone(), &mut first);
                    if !first.is_empty() {
                        ahead.push_front(next);
                        for step in first.into_iter().rev() {
                            ahead.push_front(vec![step]);
                        }
                        continue;
                    }
                    return None;
                }
            }
        }
        taken.truncate(taken.len() - selected.len());
        Some(taken)
    }
}

fn spans(steps: impl Iterator<Item = u64>) -> String {
    let mut runs: Vec<[u64; 2]> = Vec::new();
    for i in steps {
        match runs.last_mut() {
            Some(run) if run[1] + 1 == i => run[1] = i,
            _ => runs.push([i, i]),
        }
    }
    let named = runs.iter().flat_map(|&[a, b]| match b - a {
        0 => vec![a.to_string()],
        1 => vec![a.to_string(), b.to_string()],
        _ => vec![format!("{} to {}", a, b)],
    });
    let named: Vec<_> = named.collect();
    let noun = if matches!(runs.as_slice(), [[a, b]] if a == b) { "step" } else { "steps" };
    match named.split_last() {
        Some((last, rest)) if !rest.is_empty() => format!("{noun} {} and {last}", rest.join(", ")),
        _ => format!("{noun} {}", named.concat()),
    }
}

#[cfg(test)]
mod tests;
