//! Closing a window and quitting use the same native record of acknowledged work.
use serde::Serialize;
use std::collections::{BTreeMap, BTreeSet};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum CloseKind {
    Window,
    Quit,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum CloseDecision {
    Proceed,
    Ask {
        request_id: u64,
        attempt: u64,
        kind: CloseKind,
    },
}

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Work {
    Model,
    Pack,
    History,
    Import(String),
    Export(String),
    Solve(String),
}

// Why: Every question about losing the open work must describe the same loss in the same words.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct Loss {
    model: bool,
    pack: bool,
    history: bool,
    imports: usize,
    exports: usize,
    solves: usize,
    running: usize,
}

impl Loss {
    pub(crate) fn of(unsaved: &BTreeMap<Work, u64>, running: usize) -> Self {
        let mut loss = Self { running, ..Self::default() };
        for work in unsaved.keys() {
            match work {
                Work::Model => loss.model = true,
                Work::Pack => loss.pack = true,
                Work::History => loss.history = true,
                Work::Import(_) => loss.imports += 1,
                Work::Export(_) => loss.exports += 1,
                Work::Solve(_) => loss.solves += 1,
            }
        }
        loss
    }

    pub(crate) fn any(self) -> bool {
        self != Self::default()
    }

    pub(crate) fn sentence(self, act: &str) -> Option<String> {
        let names: Vec<_> = [
            (self.model, "unsaved model changes"),
            (self.pack, "unsaved rule pack changes"),
            (self.history, "unsaved project history changes"),
            (self.imports == 1, "an unsaved import"),
            (self.imports > 1, "unsaved imports"),
            (self.exports == 1, "an unsaved export record"),
            (self.exports > 1, "unsaved export records"),
            (self.solves == 1, "a recorded solve that is not saved"),
            (self.solves > 1, "recorded solves that are not saved"),
            (self.running == 1, "a solve that is still running"),
            (self.running > 1, "solves that are still running"),
        ]
        .into_iter()
        .filter_map(|(lost, name)| lost.then_some(name))
        .collect();
        let (last, rest) = names.split_last()?;
        let named = if rest.is_empty() {
            (*last).to_owned()
        } else {
            format!("{} and {last}", rest.join(", "))
        };
        Some(format!("{act} will discard {named}."))
    }
}

#[derive(Debug)]
struct Pending {
    request_id: u64,
    attempt: u64,
    kind: CloseKind,
    running: BTreeSet<String>,
}

#[derive(Debug, Default)]
pub(crate) struct CloseGuard {
    next_request_id: u64,
    sequence: u64,
    pub(crate) closing: bool,
    pending: Option<Pending>,
    unsaved: BTreeMap<Work, u64>,
}

impl CloseGuard {
    pub(crate) fn reopened(&self) -> Self {
        Self {
            next_request_id: self.next_request_id,
            sequence: self.sequence,
            unsaved: self.unsaved.clone(),
            ..Self::default()
        }
    }

    pub fn changed(&mut self, work: Work) -> u64 {
        self.sequence += 1;
        self.pending = None;
        self.unsaved.insert(work, self.sequence);
        self.sequence
    }

    pub fn outstanding(&self) -> BTreeMap<Work, u64> {
        self.unsaved.clone()
    }

    pub fn saved(&mut self, work: &Work, version: u64) -> bool {
        if self.unsaved.get(work) != Some(&version) {
            return false;
        }
        self.unsaved.remove(work);
        self.pending = None;
        true
    }

    pub fn request(&mut self, kind: CloseKind, running: BTreeSet<String>) -> CloseDecision {
        if self.closing || (self.unsaved.is_empty() && running.is_empty()) {
            self.closing = true;
            return CloseDecision::Proceed;
        }
        if let Some(pending) = self.pending.as_mut() {
            pending.attempt += 1;
            pending.running = running;
            if kind == CloseKind::Quit {
                pending.kind = CloseKind::Quit;
            }
            return CloseDecision::Ask {
                request_id: pending.request_id,
                attempt: pending.attempt,
                kind: pending.kind,
            };
        }
        self.next_request_id += 1;
        let request_id = self.next_request_id;
        self.pending = Some(Pending {
            request_id,
            attempt: 1,
            kind,
            running,
        });
        CloseDecision::Ask {
            request_id,
            attempt: 1,
            kind,
        }
    }

    #[cfg(test)]
    fn attempt(&self, request_id: u64) -> Option<u64> {
        let pending = self.pending.as_ref()?;
        (pending.request_id == request_id).then_some(pending.attempt)
    }

    pub fn resolve(
        &mut self,
        request_id: u64,
        attempt: u64,
        discard: bool,
        running: &BTreeSet<String>,
    ) -> Option<CloseKind> {
        let pending = self.pending.as_ref()?;
        if pending.request_id != request_id || pending.attempt != attempt {
            return None;
        }
        let kind = pending.kind;
        // Why: The person agreed to lose the solves that were named, not one that started since.
        let named = running.is_subset(&pending.running);
        self.pending = None;
        if !discard || !named {
            return None;
        }
        self.closing = true;
        Some(kind)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_save_or_late_close_decision_cannot_discard_a_subsequent_edit() {
        for kind in [CloseKind::Window, CloseKind::Quit] {
            let mut guard = CloseGuard::default();
            let first = guard.changed(Work::Model);
            let CloseDecision::Ask {
                request_id,
                attempt,
                ..
            } = guard.request(kind, BTreeSet::new())
            else {
                panic!()
            };
            let second = guard.changed(Work::Model);
            assert!(!guard.saved(&Work::Model, first));
            assert_eq!(guard.resolve(request_id, attempt, true, &BTreeSet::new()), None);
            assert!(!guard.closing);
            assert!(guard.saved(&Work::Model, second));
            assert_eq!(guard.request(kind, BTreeSet::new()), CloseDecision::Proceed);
        }
    }

    #[test]
    fn a_repeated_request_supersedes_its_earlier_attempt_and_quit_takes_precedence() {
        let mut guard = CloseGuard::default();
        guard.changed(Work::Pack);
        assert_eq!(
            guard.request(CloseKind::Window, BTreeSet::new()),
            CloseDecision::Ask {
                request_id: 1,
                attempt: 1,
                kind: CloseKind::Window
            }
        );
        assert_eq!(
            guard.request(CloseKind::Quit, BTreeSet::new()),
            CloseDecision::Ask {
                request_id: 1,
                attempt: 2,
                kind: CloseKind::Quit
            }
        );
        assert_eq!(
            guard.request(CloseKind::Window, BTreeSet::new()),
            CloseDecision::Ask {
                request_id: 1,
                attempt: 3,
                kind: CloseKind::Quit
            }
        );
        assert_eq!(guard.resolve(1, 1, true, &BTreeSet::new()), None);
        assert_eq!(guard.resolve(1, 3, false, &BTreeSet::new()), None);
        assert!(!guard.closing);
        assert_eq!(
            guard.request(CloseKind::Window, BTreeSet::new()),
            CloseDecision::Ask {
                request_id: 2,
                attempt: 1,
                kind: CloseKind::Window
            }
        );
        assert_eq!(guard.resolve(2, 1, true, &BTreeSet::new()), Some(CloseKind::Window));
        assert_eq!(guard.resolve(2, 1, true, &BTreeSet::new()), None);
    }
}

#[cfg(test)]
mod concurrent_close {
    use super::*;

    #[test]
    fn another_request_or_attempt_cannot_answer_a_pending_close() {
        let mut guard = CloseGuard::default();
        assert_eq!(guard.resolve(1, 1, true, &BTreeSet::new()), None);
        guard.changed(Work::Pack);
        let CloseDecision::Ask {
            request_id,
            attempt,
            ..
        } = guard.request(CloseKind::Window, BTreeSet::new())
        else {
            panic!("dirty pack")
        };
        assert_eq!(guard.resolve(request_id + 1, attempt, true, &BTreeSet::new()), None);
        assert_eq!(guard.resolve(request_id, attempt + 1, true, &BTreeSet::new()), None);
        assert!(!guard.closing);
        assert_eq!(
            guard.resolve(request_id, attempt, true, &BTreeSet::new()),
            Some(CloseKind::Window)
        );
        assert!(guard.closing);
    }
}

#[test]
fn saving_one_document_with_a_question_open_invalidates_the_answer_for_the_others() {
    let mut guard = CloseGuard::default();
    let stamp = guard.changed(Work::Model);
    guard.changed(Work::Pack);
    let CloseDecision::Ask {
        request_id,
        attempt,
        ..
    } = guard.request(CloseKind::Window, BTreeSet::new())
    else {
        panic!("missing prompt")
    };
    assert!(guard.saved(&Work::Model, stamp));
    assert_eq!(guard.resolve(request_id, attempt, true, &BTreeSet::new()), None);
    assert!(!guard.closing);
    let CloseDecision::Ask {
        request_id: next,
        attempt,
        ..
    } = guard.request(CloseKind::Quit, BTreeSet::new())
    else {
        panic!("missing prompt")
    };
    assert_ne!(next, request_id);
    assert_eq!(guard.resolve(next, attempt, true, &BTreeSet::new()), Some(CloseKind::Quit));
}

#[test]
fn a_question_names_exactly_what_would_be_lost() {
    let solve = |n: u64| (Work::Solve(format!("S{n}")), n);
    let model = (Work::Model, 9);
    let pack = (Work::Pack, 8);
    for (work, running, named) in [
        (vec![], 0, None),
        (vec![pack.clone()], 0, Some("unsaved rule pack changes")),
        (vec![(Work::History, 1)], 0, Some("unsaved project history changes")),
        (vec![(Work::Import("I".into()), 1)], 0, Some("an unsaved import")),
        (vec![(Work::Export("E".into()), 1)], 0, Some("an unsaved export record")),
        (
            vec![(Work::History, 1), (Work::Import("A".into()), 2), (Work::Import("B".into()), 3),
                (Work::Export("C".into()), 4), (Work::Export("D".into()), 5), solve(1)],
            1,
            Some("unsaved project history changes, unsaved imports, unsaved export records, a recorded solve that is not saved and a solve that is still running"),
        ),
        (vec![model.clone()], 0, Some("unsaved model changes")),
        (vec![solve(1)], 0, Some("a recorded solve that is not saved")),
        (vec![solve(1), solve(2)], 0, Some("recorded solves that are not saved")),
        (vec![], 1, Some("a solve that is still running")),
        (vec![], 2, Some("solves that are still running")),
        (vec![model.clone()], 1, Some("unsaved model changes and a solve that is still running")),
        (
            vec![model, pack, solve(1)],
            1,
            Some("unsaved model changes, unsaved rule pack changes, a recorded solve that is not saved and a solve that is still running"),
        ),
    ] {
        let loss = Loss::of(&work.into_iter().collect(), running);
        assert_eq!(loss.any(), named.is_some());
        assert_eq!(
            loss.sentence("Opening another project"),
            named.map(|named| format!("Opening another project will discard {named}."))
        );
    }
}

#[test]
fn a_running_solve_holds_a_close_and_consent_covers_only_the_solves_that_were_named() {
    let run = |names: &[&str]| -> BTreeSet<String> { names.iter().map(|n| (*n).into()).collect() };
    for kind in [CloseKind::Window, CloseKind::Quit] {
        let mut guard = CloseGuard::default();
        let mut ask = |guard: &mut CloseGuard, running| match guard.request(kind, run(running)) {
            CloseDecision::Ask { request_id, attempt, .. } => (request_id, attempt),
            CloseDecision::Proceed => panic!("a running solve was not guarded"),
        };
        let (id, attempt) = ask(&mut guard, &["A"]);
        assert_eq!(guard.resolve(id, attempt, false, &run(&["A"])), None);
        let (id, attempt) = ask(&mut guard, &["A"]);
        assert_eq!(guard.attempt(id), Some(attempt));
        assert_eq!(guard.resolve(id, attempt, true, &run(&["A", "B"])), None);
        assert!(!guard.closing && guard.attempt(id).is_none());
        let (id, attempt) = ask(&mut guard, &["A", "B"]);
        assert_eq!(guard.resolve(id, attempt, true, &run(&["B"])), Some(kind));
        let mut idle = CloseGuard::default();
        assert_eq!(idle.request(kind, run(&[])), CloseDecision::Proceed);
    }
}
