//! Closing a window and quitting use the same native record of acknowledged work.
use serde::Serialize;
use std::collections::BTreeMap;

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

#[derive(Debug)]
struct Pending {
    request_id: u64,
    attempt: u64,
    kind: CloseKind,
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

    pub fn request(&mut self, kind: CloseKind) -> CloseDecision {
        if self.closing || self.unsaved.is_empty() {
            self.closing = true;
            return CloseDecision::Proceed;
        }
        if let Some(pending) = self.pending.as_mut() {
            pending.attempt += 1;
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
        });
        CloseDecision::Ask {
            request_id,
            attempt: 1,
            kind,
        }
    }

    pub fn resolve(&mut self, request_id: u64, attempt: u64, discard: bool) -> Option<CloseKind> {
        let pending = self.pending.as_ref()?;
        if pending.request_id != request_id || pending.attempt != attempt {
            return None;
        }
        let kind = pending.kind;
        self.pending = None;
        if !discard {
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
            } = guard.request(kind)
            else {
                panic!()
            };
            let second = guard.changed(Work::Model);
            assert!(!guard.saved(&Work::Model, first));
            assert_eq!(guard.resolve(request_id, attempt, true), None);
            assert!(!guard.closing);
            assert!(guard.saved(&Work::Model, second));
            assert_eq!(guard.request(kind), CloseDecision::Proceed);
        }
    }

    #[test]
    fn a_repeated_request_supersedes_its_earlier_attempt_and_quit_takes_precedence() {
        let mut guard = CloseGuard::default();
        guard.changed(Work::Pack);
        assert_eq!(
            guard.request(CloseKind::Window),
            CloseDecision::Ask {
                request_id: 1,
                attempt: 1,
                kind: CloseKind::Window
            }
        );
        assert_eq!(
            guard.request(CloseKind::Quit),
            CloseDecision::Ask {
                request_id: 1,
                attempt: 2,
                kind: CloseKind::Quit
            }
        );
        assert_eq!(
            guard.request(CloseKind::Window),
            CloseDecision::Ask {
                request_id: 1,
                attempt: 3,
                kind: CloseKind::Quit
            }
        );
        assert_eq!(guard.resolve(1, 1, true), None);
        assert_eq!(guard.resolve(1, 3, false), None);
        assert!(!guard.closing);
        assert_eq!(
            guard.request(CloseKind::Window),
            CloseDecision::Ask {
                request_id: 2,
                attempt: 1,
                kind: CloseKind::Window
            }
        );
        assert_eq!(guard.resolve(2, 1, true), Some(CloseKind::Window));
        assert_eq!(guard.resolve(2, 1, true), None);
    }
}

#[cfg(test)]
mod concurrent_close {
    use super::*;

    #[test]
    fn another_request_or_attempt_cannot_answer_a_pending_close() {
        let mut guard = CloseGuard::default();
        assert_eq!(guard.resolve(1, 1, true), None);
        guard.changed(Work::Pack);
        let CloseDecision::Ask {
            request_id,
            attempt,
            ..
        } = guard.request(CloseKind::Window)
        else {
            panic!("dirty pack")
        };
        assert_eq!(guard.resolve(request_id + 1, attempt, true), None);
        assert_eq!(guard.resolve(request_id, attempt + 1, true), None);
        assert!(!guard.closing);
        assert_eq!(
            guard.resolve(request_id, attempt, true),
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
    } = guard.request(CloseKind::Window)
    else {
        panic!("missing prompt")
    };
    assert!(guard.saved(&Work::Model, stamp));
    assert_eq!(guard.resolve(request_id, attempt, true), None);
    assert!(!guard.closing);
    let CloseDecision::Ask {
        request_id: next,
        attempt,
        ..
    } = guard.request(CloseKind::Quit)
    else {
        panic!("missing prompt")
    };
    assert_ne!(next, request_id);
    assert_eq!(guard.resolve(next, attempt, true), Some(CloseKind::Quit));
}
