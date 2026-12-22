//! Case identity shared by ordinary and held solves.
#[cfg(any(test, swbpipe_replay))]
use crate::held_status::HeldRequest;
use std::sync::atomic::{AtomicU64, Ordering};
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct InvocationToken(u64);

impl InvocationToken {
    pub(crate) fn mint() -> Self {
        static NEXT: AtomicU64 = AtomicU64::new(1);
        Self(NEXT.fetch_add(1, Ordering::Relaxed))
    }
}

#[cfg(any(test, swbpipe_replay))]
pub(crate) enum CaseRole<'r, 's> {
    Own(Option<InvocationToken>),
    Held(&'r mut HeldRequest<'s>),
}

#[cfg(any(test, swbpipe_replay))]
impl CaseRole<'_, '_> {
    pub(crate) fn held(&self) -> bool {
        matches!(self, Self::Held(_))
    }
}

// Why: A production case cannot borrow a replay operand.
#[cfg(not(any(test, swbpipe_replay)))]
pub(crate) type CaseRole<'r, 's> = Ordinary;

#[cfg(not(any(test, swbpipe_replay)))]
pub(crate) enum Ordinary {
    Own(Option<InvocationToken>),
}

#[cfg(not(any(test, swbpipe_replay)))]
impl Ordinary {
    pub(crate) fn held(&self) -> bool {
        false
    }
}
