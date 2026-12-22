//! Case identity shared by ordinary and held solves.
use crate::held_status::HeldRequest;
use std::sync::atomic::{AtomicU64, Ordering};
/// A crate-private token, minted once per invocation context (a document solve or a sizing
/// request). It is never published, so it moves no output byte.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct InvocationToken(u64);

impl InvocationToken {
    pub(crate) fn mint() -> Self {
        static NEXT: AtomicU64 = AtomicU64::new(1);
        Self(NEXT.fetch_add(1, Ordering::Relaxed))
    }
}

/// Whose support state a case solve forms (§7.4).
pub(crate) enum CaseRole<'r, 's> {
    /// The case's own loop. With the invocation's token, the case lends its state when it is
    /// a `minuend_final` combination's minuend; without one (callers outside a document solve),
    /// it never does.
    Own(Option<InvocationToken>),
    /// The case's loads solved with each nonlinear support held at the request's source.
    Held(&'r mut HeldRequest<'s>),
}

impl CaseRole<'_, '_> {
    pub(crate) fn held(&self) -> bool {
        matches!(self, Self::Held(_))
    }
}
