//! The one-leaf rule for a held HTML or print document.
//!
//! The TypeScript controls a rendered document on its route (`controlRouteExport(html, ...)` in
//! `renderedReportRoutes.ts` and `reportRedactionProjector.ts`) as one JSON string: the route
//! projector labels the root scalar by its path `$` (no private path token, no public basis), so
//! the whole document is one leaf decided by the labels unknown, unknown, pending, or by the
//! unknown-value labels when the text is exactly `TBD`. Nothing else of the text is read. This is
//! that decision for a document the native side holds and the web view does not, bound to the
//! SHA-256 of the exact bytes given; `tests/held_document.rs` holds it equal to this crate's
//! walker over the same text as a JSON string, and to the TypeScript's vectors.

use open_pipe_stress_export_decision::{RouteRequest, RuleError, Sha256Digest};
use sha2::{Digest, Sha256};

use crate::engine::{Engine, Mode};
use crate::record::{CollectMode, Collector, Summary};
use crate::{assert_generic_route, enforce_local_first_route, ControlledExport};

/// A held document's control, bound to the bytes it was given.
#[derive(Debug, Clone, PartialEq)]
pub struct HeldDocumentControl {
    /// The SHA-256 of the exact bytes controlled.
    pub text_sha256: Sha256Digest,
    pub byte_length: u64,
    pub controlled: ControlledExport,
}

impl HeldDocumentControl {
    /// Whether these exact bytes (and no others) may leave under `request`: the decision was made
    /// for that same request (its route, export context, local-private intent and lossless
    /// setting, and this rule's revision), it admits the document unchanged, and `bytes` are the
    /// bytes it was bound to. A decision made for one request admits nothing under another, so a
    /// local-private decision with intent lets nothing out in a public context or without the
    /// intent, and a decision on a route that is not lossless lets nothing out where the route is
    /// (pull request 633, round three, reviewer F's finding 2).
    pub fn admits(&self, request: &RouteRequest<'_>, bytes: &[u8]) -> bool {
        self.controlled.decided_for.first_difference(&crate::DecidedFor::new(request, crate::RecordMode::All)).is_none()
            && self.controlled.admits_content_unchanged()
            && bytes.len() as u64 == self.byte_length
            && Sha256Digest::from_bytes(Sha256::digest(bytes).into()) == self.text_sha256
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum HeldDocumentError {
    /// The bytes are not UTF-8 text, so they are not a document the route controls.
    NotText,
    Rule(RuleError),
}

impl std::fmt::Display for HeldDocumentError {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            HeldDocumentError::NotText => formatter.write_str("HELD_DOCUMENT_NOT_TEXT: the held document is not UTF-8 text"),
            HeldDocumentError::Rule(error) => error.fmt(formatter),
        }
    }
}

impl std::error::Error for HeldDocumentError {}

/// The route's control of a held document's `bytes`, in the context and with the intent of the
/// caller's wrapper (`request`), never any read from the document. The route is normally
/// `DREP-HTML-SAVE-005`, lossless.
pub fn control_held_document(bytes: &[u8], request: &RouteRequest<'_>) -> Result<HeldDocumentControl, HeldDocumentError> {
    assert_generic_route(request).map_err(HeldDocumentError::Rule)?;
    let text = std::str::from_utf8(bytes).map_err(|_| HeldDocumentError::NotText)?;
    let local_first = enforce_local_first_route(request.route_id, request.export_context.as_str(), request.explicit_local_private_intent, None);
    let mut engine = Engine::new(
        Mode::Route { structural: None },
        request.route_id,
        request.export_context,
        request.explicit_local_private_intent,
        false,
        false,
        "$",
        Vec::new(),
        Collector::new(CollectMode::All),
    );
    let walk = engine.root_walk();
    let action = engine.leaf_decision(text == "TBD", walk);
    let (omitted, same) = Engine::leaf_copy(action, text == crate::vocab::REDACTED_VALUE);
    let mut controlled = ControlledExport {
        route_id: request.route_id.to_owned(),
        export_context: request.export_context,
        explicit_local_private_intent: request.explicit_local_private_intent,
        explicit_user_release_intent: None,
        require_lossless_materialization: request.require_lossless_materialization,
        summary: Summary::default(),
        controlled_copy_differs: omitted || !same,
        tally: std::mem::take(&mut engine.tally),
        decisions_block: false,
        materialization_withheld: false,
        blocked: false,
        local_first,
        records: std::mem::take(&mut engine.collector.records),
        member_counts: Vec::new(),
        reserved_name_paths: Vec::new(),
        reserved_name_locations: Vec::new(),
        reserved_name_count: 0,
        unparsed_members: Vec::new(),
        decided_for: crate::DecidedFor::new(request, crate::RecordMode::All),
        payload: None,
    };
    controlled.settle();
    Ok(HeldDocumentControl {
        text_sha256: Sha256Digest::from_bytes(Sha256::digest(bytes).into()),
        byte_length: bytes.len() as u64,
        controlled,
    })
}
