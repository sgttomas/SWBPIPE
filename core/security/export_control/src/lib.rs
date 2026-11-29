//! The DEL-12-02 export control's route rule, in Rust: the same rule as the desktop's TypeScript
//! control (`apps/desktop/src/features/redaction-controls/redactionExportControls.ts`), decided
//! here for content the native side holds and the web view never sees.
//!
//! It decides nothing differently from the TypeScript. It is held equal to it, and to the
//! scope's rules, by the shared invented corpus and the input-reading sweeps
//! (`fixtures/redaction_export_controls/`) and by whole-request parity on every committed report
//! witness (`fixtures/redaction_export_controls/native_parity_vectors.json`, written by the
//! TypeScript control itself). The tests say which command runs each.
//!
//! # What it offers
//!
//! - [`control_route`]: the generic route exporter (`controlRouteExport`) in the five contexts
//!   other than `user_released_report`, over a decoded value or a content source
//!   ([`Content`]). It decides every enclosing object before its descendants, applies a value
//!   record's decision to the subtree beneath it, reads every object for blocking statements,
//!   strips the payload's intent members and reads none of them, and blocks a reserved internal
//!   name anywhere. It returns the summary the TypeScript summary carries, whether the route is
//!   blocked and whether materialization is withheld, route admission's evidence, the decision
//!   records the caller asks for ([`Records`]) and, for a decoded value, the controlled payload.
//! - [`control_user_released_report_package_request`]: the user-release projector of route
//!   `DREP-PACKAGE-USER-RELEASE-010` (`controlUserReleasedReportPackageRequest`), with its
//!   stricter screening of every enclosing object.
//! - [`classify_export_item`]: one item's decision (`classifyExportItem`).
//! - [`enforce_local_first_route`]: route admission on route metadata alone, and the catalogue.
//! - [`control_fixed_member`] and [`merge_members`]: a counted member's decisions taken once per
//!   distinct entry shape and counted per entry, for the row-scale members of a report input
//!   (result rows, row references, result diagnostics) placed natively. The shape's decisions are
//!   this crate's own walker's, run on one entry of that shape.
//! - [`control_held_document`]: the one-leaf rule for a held HTML or print document, bound to the
//!   SHA-256 of the exact bytes given, under the context and intent the caller's wrapper owns.
//! - [`RouteRule`]: the rule behind `open_pipe_stress_export_decision::ContentRule`.
//!
//! # What a caller relies on
//!
//! - Intent comes only from the caller. A payload member named `local_private_intent`,
//!   `explicit_local_private_intent` or `user_intent`, at any depth, grants nothing; it is
//!   removed from the controlled copy, and an object inside it is still read for blocking
//!   statements.
//! - A block is never reduced to a count: in every [`Records`] mode but `Blocking(n)` every
//!   blocking decision, and every redaction or omission, keeps its concrete path record. Counting
//!   applies only to the inclusions and warnings inside a member the caller names.
//! - A decision record names a path and never a value.
//! - The content is borrowed and never changed.
//! - A decoded value must have been read with a duplicated member name refused (serde_json keeps
//!   the last); every other JSON value is plain data, so the TypeScript's plain-data gate has
//!   nothing to refuse here. A content source that breaks a promise of `SourceObject` or
//!   `SourceList` is refused ([`RuleError::ContentSourceInconsistent`]); nothing is decided.
//! - Records come in the order the content is visited, not the TypeScript's; the decisions, as a
//!   set, are the TypeScript's.

mod admission;
mod classify;
mod engine;
mod held;
mod members;
mod record;
mod rule;
pub mod vocab;

use std::collections::BTreeMap;

pub use admission::{
    enforce_local_first_route, LocalFirstEvidence, GOVERNED_LOCAL_FIRST_ROUTE_IDS, LOCAL_PRIVATE_ONLY_ROUTE_IDS, RENDERED_REPORT_ROUTE_ID,
    USER_RELEASE_ROUTE_ID,
};
pub use held::{control_held_document, HeldDocumentControl, HeldDocumentError};
pub use members::{control_fixed_member, merge_members, MemberControl, MemberError};
pub use open_pipe_stress_export_decision::{Content, ExportContext, FindingClass, ReasonCode, RouteRequest, RuleError};
pub use record::{DecisionRecord, Finding, MemberCount, Records, Summary, Tally};
pub use rule::{RouteRule, RULE_REVISION};
pub use vocab::{Action, Severity};

use classify::{classify, facts, Pk, ReadSet, View};
use engine::{sorted_reserved, structural_projection, Engine, Mode, Node, Out, ReleaseLabel, Structural};
use record::{CollectMode, Collector};
use serde_json::{Map, Value};

/// What a control returns before any route exposes anything.
#[derive(Debug, Clone, PartialEq)]
pub struct ControlledExport {
    pub route_id: String,
    pub export_context: ExportContext,
    pub explicit_local_private_intent: bool,
    /// Stated only on the user-release route.
    pub explicit_user_release_intent: Option<bool>,
    pub require_lossless_materialization: bool,
    /// The counts the TypeScript summary carries.
    pub summary: Summary,
    /// Every decision, counted by action and reason.
    pub tally: Tally,
    /// Whether a decision blocks.
    pub decisions_block: bool,
    /// The TypeScript's `materialization_withheld`: a lossless route with a decision that
    /// redacts, omits or blocks.
    pub materialization_withheld: bool,
    /// The TypeScript's `blocked`: a decision blocks, materialization is withheld, or route
    /// admission blocks.
    pub blocked: bool,
    pub local_first: LocalFirstEvidence,
    /// The records [`Records`] asked for.
    pub records: Vec<DecisionRecord>,
    /// For [`Records::Counted`], what was decided for how many values in each counted member.
    pub member_counts: Vec<MemberCount>,
    /// Whether the controlled copy may differ from the content: a decision redacts, omits or
    /// blocks, or an intent member was removed. False means the controlled copy is the content.
    pub controlled_copy_differs: bool,
    /// Where the content carries a reserved internal name (sorted); the export is then blocked
    /// with one decision per such member and no other decision.
    pub reserved_name_paths: Vec<String>,
    /// The controlled payload, built only for a decoded value when asked, and only when the
    /// export is not blocked (`Some(Value::Null)` when the whole payload is omitted).
    pub payload: Option<Value>,
}

impl ControlledExport {
    /// Whether the route may expose the content exactly as given: not blocked, no blocking
    /// finding, and the controlled copy is the content.
    pub fn admits_content_unchanged(&self) -> bool {
        !self.blocked && self.summary.blocking_count == 0 && !self.controlled_copy_differs
    }

    /// The findings of the kept records.
    pub fn findings(&self) -> Vec<Finding> {
        self.records.iter().filter_map(DecisionRecord::finding).collect()
    }

    /// The kept records that block.
    pub fn blocking_records(&self) -> impl Iterator<Item = &DecisionRecord> {
        self.records.iter().filter(|record| record.action == Action::BlockExport)
    }

    fn settle(&mut self) {
        self.summary = self.tally.summary();
        self.decisions_block = self.summary.blocking_count > 0;
        if self.reserved_name_paths.is_empty() {
            self.materialization_withheld = self.require_lossless_materialization && self.tally.destructive();
        } else {
            // The reserved-name refusal returns before any projection, withholding nothing.
            self.materialization_withheld = false;
            self.controlled_copy_differs = true;
        }
        self.blocked = self.decisions_block || self.materialization_withheld || self.local_first.blocked;
        if self.blocked {
            self.payload = None;
        }
    }
}

fn collect_mode(records: Records<'_>) -> (CollectMode, &[&str]) {
    match records {
        Records::All => (CollectMode::All, &[]),
        Records::Counted(members) => (CollectMode::Counted, members),
        Records::Blocking(bound) => (CollectMode::Blocking(bound), &[]),
    }
}

fn node_of(content: Content<'_>) -> Node<'_> {
    match content {
        Content::Value(value) => Node::Value(value),
        Content::Object(object) => Node::Object(object),
    }
}

fn inconsistent(stop: engine::Stop) -> RuleError {
    RuleError::ContentSourceInconsistent { path: stop.path }
}

/// The generic route exporter's refusal of the user-released context and the user-release route
/// (`assertGenericRouteExport`).
fn assert_generic_route(request: &RouteRequest<'_>) -> Result<(), RuleError> {
    if request.export_context == ExportContext::UserReleasedReport || request.route_id == USER_RELEASE_ROUTE_ID {
        return Err(RuleError::UserReleaseRouteRequired { route_id: request.route_id.to_owned(), export_context: request.export_context });
    }
    Ok(())
}

fn root_structural(content: Content<'_>, route_id: &str) -> Option<Structural> {
    if route_id != "DOTH-FORMAT-003" {
        return None;
    }
    match content {
        Content::Value(Value::Object(map)) => structural_projection(Some(View::map(map)), route_id),
        Content::Value(_) => None,
        Content::Object(source) => {
            let peeks: BTreeMap<String, Pk> = ["scope_items", "export_profile", "conversion_witnesses", "document_kind", "deliverable_id"]
                .iter()
                .filter_map(|name| {
                    source.peek(name).map(|peek| {
                        let held = match peek {
                            open_pipe_stress_export_decision::Peek::Value(value) => Pk::Val(value.into_owned()),
                            open_pipe_stress_export_decision::Peek::Object => Pk::Obj,
                            open_pipe_stress_export_decision::Peek::List => Pk::List,
                        };
                        ((*name).to_owned(), held)
                    })
                })
                .collect();
            structural_projection(Some(View::Peeks { peeks: &peeks, strip: false }), route_id)
        }
    }
}

/// The reserved-name refusal: the walk's decisions discarded, one block per reserved member.
fn refuse_reserved(engine: &mut Engine<'_>) -> Vec<String> {
    let reserved = sorted_reserved(std::mem::take(&mut engine.reserved));
    if reserved.is_empty() {
        return reserved;
    }
    engine.tally = Tally::default();
    engine.collector.reset();
    for path in &reserved {
        engine.path.clone_from(path);
        engine.record("export_input", "unknown", "unknown", "unknown", Action::BlockExport, ReasonCode::ExportInputReservedName, false, None);
    }
    reserved
}

/// The generic route exporter (`controlRouteExport`) on `content`, in the request's context with
/// the caller's local-private intent. Refuses the `user_released_report` context and the
/// user-release route. `materialize` builds the controlled payload of a decoded value.
pub fn control_route(content: Content<'_>, request: &RouteRequest<'_>, records: Records<'_>, materialize: bool) -> Result<ControlledExport, RuleError> {
    assert_generic_route(request)?;
    let local_first = enforce_local_first_route(request.route_id, request.export_context.as_str(), request.explicit_local_private_intent, None);
    let (mode, members) = collect_mode(records);
    let materialize = materialize && matches!(content, Content::Value(_));
    let structural = root_structural(content, request.route_id);
    let mut engine = Engine::new(
        Mode::Route { structural },
        request.route_id,
        request.export_context,
        request.explicit_local_private_intent,
        false,
        materialize,
        "$",
        members,
        Collector::new(mode),
    );
    let walk = engine.root_walk();
    let out = engine.visit(node_of(content), false, ReadSet::default(), Some(walk)).map_err(inconsistent)?;
    let reserved = refuse_reserved(&mut engine);
    let payload = match out {
        Out::Val(value) if materialize => Some(value),
        Out::Omit if materialize => Some(Value::Null),
        _ => None,
    };
    let mut controlled = ControlledExport {
        route_id: request.route_id.to_owned(),
        export_context: request.export_context,
        explicit_local_private_intent: request.explicit_local_private_intent,
        explicit_user_release_intent: None,
        require_lossless_materialization: request.require_lossless_materialization,
        summary: Summary::default(),
        member_counts: engine.collector.member_counts(members),
        controlled_copy_differs: engine.tally.destructive() || engine.intent_removed,
        tally: engine.tally,
        decisions_block: false,
        materialization_withheld: false,
        blocked: false,
        local_first,
        records: std::mem::take(&mut engine.collector.records),
        reserved_name_paths: reserved,
        payload,
    };
    controlled.settle();
    Ok(controlled)
}

/// The user-release projector for route `DREP-PACKAGE-USER-RELEASE-010`
/// (`controlUserReleasedReportPackageRequest`), lossless: the request and the model screened
/// alike, every enclosing object decided first, every leaf labelled by its nearest enclosing
/// statement, else the user's own project data. Only `explicit_user_release_intent`, the
/// wrapper's, admits project data. Counted member paths are written from `$.request` or
/// `$.model`. `materialize` returns a decoded request as the payload when admitted.
pub fn control_user_released_report_package_request(
    request: Content<'_>,
    model: Content<'_>,
    explicit_user_release_intent: bool,
    records: Records<'_>,
    materialize: bool,
) -> Result<ControlledExport, RuleError> {
    let local_first = enforce_local_first_route(USER_RELEASE_ROUTE_ID, "user_released_report", false, Some(explicit_user_release_intent));
    let (mode, members) = collect_mode(records);
    let mut engine = Engine::new(
        Mode::Release,
        USER_RELEASE_ROUTE_ID,
        ExportContext::UserReleasedReport,
        false,
        explicit_user_release_intent,
        false,
        "$.request",
        members,
        Collector::new(mode),
    );
    let label = ReleaseLabel::default_label();
    engine.screen(node_of(request), &label).map_err(inconsistent)?;
    engine.path = "$.model".into();
    engine.raw = "$.model".into();
    engine.screen(node_of(model), &label).map_err(inconsistent)?;
    let payload = match request {
        Content::Value(value) if materialize => Some(value.clone()),
        _ => None,
    };
    let mut controlled = ControlledExport {
        route_id: USER_RELEASE_ROUTE_ID.to_owned(),
        export_context: ExportContext::UserReleasedReport,
        explicit_local_private_intent: false,
        explicit_user_release_intent: Some(explicit_user_release_intent),
        require_lossless_materialization: true,
        summary: Summary::default(),
        member_counts: engine.collector.member_counts(members),
        controlled_copy_differs: engine.tally.destructive(),
        tally: engine.tally,
        decisions_block: false,
        materialization_withheld: false,
        blocked: false,
        local_first,
        records: std::mem::take(&mut engine.collector.records),
        reserved_name_paths: Vec::new(),
        payload,
    };
    controlled.settle();
    Ok(controlled)
}

/// One item's decision (`classifyExportItem`), at path `$`. User-release intent is refused in
/// any context but `user_released_report`.
pub fn classify_export_item(
    item: &Map<String, Value>,
    export_context: ExportContext,
    explicit_local_private_intent: bool,
    explicit_user_release_intent: bool,
) -> Result<DecisionRecord, RuleError> {
    if explicit_user_release_intent && export_context != ExportContext::UserReleasedReport {
        return Err(RuleError::UserReleaseIntentOutsideContext { export_context });
    }
    let view = View::map(item);
    let decided = classify(&facts(&view), export_context, explicit_local_private_intent, explicit_user_release_intent);
    Ok(DecisionRecord {
        path: "$".into(),
        field_class: decided.field_class.into(),
        privacy_classification: decided.privacy.into(),
        redistribution_status: decided.redistribution.into(),
        review_status: decided.review.into(),
        export_context,
        action: decided.action,
        reason_code: decided.reason,
        source_metadata_present: decided.metadata_present,
    })
}
