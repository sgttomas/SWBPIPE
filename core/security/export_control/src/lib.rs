//! The DEL-12-02 export control's route rule, in Rust: the same rule as the desktop's TypeScript
//! control (`apps/desktop/src/features/redaction-controls/redactionExportControls.ts`), decided
//! here for content the native side holds and the web view never sees.
//!
//! It decides nothing differently from the TypeScript. It is held equal to it, and to the
//! scope's rules, by the shared invented corpus and the input-reading sweeps
//! (`fixtures/redaction_export_controls/`) and by whole-request parity on every render input,
//! package request and report document the vector writer's inventory takes from its search roots
//! (`fixtures/redaction_export_controls/native_parity_vectors.json`, written by the TypeScript
//! control itself). The tests say which command runs each.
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
//!   (result rows, row references, result diagnostics) placed natively, and the control of the
//!   whole input from its skeleton's and its members'. Each control states what it was decided
//!   for ([`DecidedFor`]); a merge refuses any member decided for another request, record mode or
//!   rule revision than the skeleton's, by the field that differs.
//! - [`control_held_document`]: the one-leaf rule for a held HTML or print document, bound to the
//!   SHA-256 of the exact bytes given, under the context and intent the caller's wrapper owns;
//!   [`HeldDocumentControl::admits`] lets out only those bytes, only under that same request.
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
//!   nothing to refuse here. A content source is refused ([`RuleError::ContentSourceInconsistent`],
//!   nothing decided) when it breaks a promise the rule can see: names listed twice, a walk that
//!   hands over other names than those listed or out of order, a member walked in another
//!   pairing or with another value than its peek gave, a listed name it asks for unanswered or
//!   an unlisted name it asks for answered, `provenance` not held as a value, nesting beyond the bound, or a
//!   walk that stops. What the interface does not let the rule see is the producer's to keep:
//!   that a list hands over every entry it holds (a list silently shorter than what its producer
//!   staged looks complete), and that what a source shows is what it staged.
//! - Records come in the order the content is visited, not the TypeScript's; the decisions, as a
//!   set, are the TypeScript's.
//! - Counted members ([`Records::Counted`]) name nodes. On route 010 they are written from
//!   `$.request` or `$.model`, so `$` names no node the projector screens and
//!   `Records::Counted(&["$"])` there counts nothing (every decision keeps its record). Where two
//!   counted members overlap (a member and its ancestor both named), what lies in both is counted
//!   under the ancestor, whatever the order they are named in.

mod admission;
mod classify;
mod engine;
mod held;
mod member_path;
mod members;
mod record;
mod rule;
pub mod vocab;

pub use admission::{
    enforce_local_first_route, LocalFirstEvidence, GOVERNED_LOCAL_FIRST_ROUTE_IDS, LOCAL_PRIVATE_ONLY_ROUTE_IDS, RENDERED_REPORT_ROUTE_ID,
    USER_RELEASE_ROUTE_ID,
};
pub use held::{control_held_document, HeldDocumentControl, HeldDocumentError};
pub use member_path::{location_json, location_order, MemberPath, MemberPathError, Segment};
pub use members::{control_fixed_member, merge_members, signature, DecidedFor, MemberControl, MemberError, RecordMode};
pub use open_pipe_stress_export_decision::{Content, ExportContext, FindingClass, ReasonCode, RouteRequest, RuleError};
pub use record::{DecisionRecord, Finding, MemberCount, Records, Summary, Tally};
pub use rule::{RouteRule, RULE_REVISION};
pub use vocab::{Action, Severity};

use classify::{classify, facts, ReadSet, View};
use engine::{Engine, Mode, Node, Out, ReleaseLabel};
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
    /// Whether the controlled copy differs from the content as decoded JSON values: exactly the
    /// comparison of the copy the TypeScript builds with the content, known whether or not the
    /// copy is built here (a redaction that writes the marker over a value that already is the
    /// marker changes nothing; a removed intent member changes the copy). The route-010
    /// projector's copy is its request, unchanged.
    pub controlled_copy_differs: bool,
    /// Where the content carries a reserved internal name, sorted as JavaScript sorts strings;
    /// the export is then blocked with one decision per such member and no other decision. Under
    /// `Records::Blocking(n)` only the first `n` are kept; `reserved_name_count` is exact.
    pub reserved_name_paths: Vec<String>,
    /// The locations of the reserved names in `reserved_name_paths`, in the same order (one path
    /// can name two nodes).
    pub reserved_name_locations: Vec<Vec<Segment>>,
    pub reserved_name_count: u64,
    /// The counted member paths given that cannot be read unambiguously; each names no node.
    pub unparsed_members: Vec<String>,
    /// What this control was decided for: the request, the records asked for and the rule's
    /// revision. A decision applies only under the same ([`merge_members`],
    /// [`HeldDocumentControl::admits`]).
    pub decided_for: DecidedFor,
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

    /// The digest of this control's decisions under its rule's revision, which two sides that
    /// decide the same content compare to find any difference in what was decided at any node
    /// (report by handle: the web view's control of the skeleton against this crate's; Agent 0's
    /// decision 1 and his rulings on PR 695). `None` unless every decision kept its record
    /// (`Records::All`).
    ///
    /// # The definition (`decisions-digest/2`), which the TypeScript side reproduces exactly
    ///
    /// **Location.** A decision is placed by its node's location: the list of segments from the
    /// root to the node, each a member name (the object member's own name, as the content holds
    /// it, with no prefix) or a list index (counted from 0). The display path (`path`, which
    /// writes both kinds into one string) is not part of the digest: two distinct nodes can share
    /// it, for example the first entry of a list `rows` and a member named `rows[0]`.
    ///
    /// **Line.** Each decision is one line: the JSON array, with no whitespace anywhere, of
    /// `[location, field_class, privacy_classification, redistribution_status, review_status,
    /// export_context, action, reason_code, source_metadata_present]`, where `location` is itself
    /// a JSON array whose elements are the segments in order: a name as a JSON string, an index as
    /// a JSON integer. The next seven members are JSON strings and the last is `true` or `false`.
    ///
    /// **Encoding.** A string is written as `JSON.stringify` writes it: in double quotes; `"`
    /// as `\"` and `\` as `\\`; the control characters U+0008, U+0009, U+000A, U+000C and
    /// U+000D as `\b`, `\t`, `\n`, `\f` and `\r`, and every other character below U+0020
    /// as `\u` followed by four lowercase hexadecimal digits; every other character, U+007F,
    /// non-ASCII and `/` included, as itself in UTF-8 (no `\u` escape). An integer is written
    /// in decimal with no sign, no leading zero (0 is `0`), no fraction and no exponent.
    ///
    /// **Order.** Lines are sorted by their locations, compared element by element from the
    /// root: an index sorts before a name; two indices by their numeric values (so 2 before
    /// 10); two names by their UTF-16 code units (JavaScript's default string order); and where
    /// one location is the beginning of the other, the shorter sorts first. Lines at one
    /// location are then sorted by their whole text, by UTF-16 code units.
    ///
    /// **Text and hash.** The text digested is the rule's revision ([`RULE_REVISION`]), then,
    /// for each line in order, one line feed (U+000A) and the line; no trailing line feed. With
    /// no decision it is the revision alone. The digest is the SHA-256 of the text's UTF-8
    /// bytes, written as 64 lowercase hexadecimal digits.
    ///
    /// So two controls that decide one node with another class, label, action or reason, decide
    /// another set of nodes, or were made under another rule revision, have different digests,
    /// even where two nodes share a display path. The cross-language vectors are
    /// `fixtures/redaction_export_controls/skeleton_decision_vectors.json`.
    pub fn decisions_sha256(&self) -> Option<String> {
        if self.decided_for.record_mode != RecordMode::All {
            return None;
        }
        let mut lines: Vec<(&[Segment], String)> = self.records.iter().map(|record| (record.location.as_slice(), record.location_line())).collect();
        lines.sort_by(|a, b| location_order(a.0, b.0).then_with(|| vocab::utf16_cmp(&a.1, &b.1)));
        let mut text = String::from(self.decided_for.rule_revision);
        for (_, line) in lines {
            text.push('\n');
            text.push_str(&line);
        }
        use sha2::Digest as _;
        Some(sha2::Sha256::digest(text.as_bytes()).iter().map(|byte| format!("{byte:02x}")).collect())
    }

    /// The kept records that block.
    pub fn blocking_records(&self) -> impl Iterator<Item = &DecisionRecord> {
        self.records.iter().filter(|record| record.action == Action::BlockExport)
    }

    fn settle(&mut self) {
        self.summary = self.tally.summary();
        self.decisions_block = self.summary.blocking_count > 0;
        if self.reserved_name_count == 0 {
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

/// The collection mode, the counted members parsed once into segments, and the member paths
/// that cannot be read.
fn collect_mode(records: Records<'_>) -> (CollectMode, Vec<MemberPath>, Vec<String>) {
    match records {
        Records::All => (CollectMode::All, Vec::new(), Vec::new()),
        Records::Counted(members) => {
            let mut parsed = Vec::new();
            let mut unparsed = Vec::new();
            for member in members {
                match MemberPath::parse(member) {
                    Ok(path) => parsed.push(path),
                    Err(_) => unparsed.push((*member).to_owned()),
                }
            }
            (CollectMode::Counted, parsed, unparsed)
        }
        Records::Blocking(bound) => (CollectMode::Blocking(bound), Vec::new(), Vec::new()),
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

/// The reserved-name refusal: the walk's decisions discarded, one block per reserved member
/// (the count exact, the records those kept).
fn refuse_reserved(engine: &mut Engine<'_>) -> (Vec<(String, Vec<Segment>)>, u64) {
    let reserved = std::mem::take(&mut engine.reserved);
    let count = engine.reserved_count;
    if count == 0 {
        return (reserved, 0);
    }
    engine.tally = Tally::default();
    engine.collector.reset();
    for (path, location) in &reserved {
        engine.path.clone_from(path);
        engine.record_at(location, "export_input", "unknown", "unknown", "unknown", Action::BlockExport, ReasonCode::ExportInputReservedName, false);
    }
    let unrecorded = count - reserved.len() as u64;
    engine.tally.add(Action::BlockExport, ReasonCode::ExportInputReservedName, unrecorded);
    (reserved, count)
}

/// The generic route exporter (`controlRouteExport`) on `content`, in the request's context with
/// the caller's local-private intent. Refuses the `user_released_report` context and the
/// user-release route. `materialize` builds the controlled payload of a decoded value.
pub fn control_route(content: Content<'_>, request: &RouteRequest<'_>, records: Records<'_>, materialize: bool) -> Result<ControlledExport, RuleError> {
    assert_generic_route(request)?;
    let local_first = enforce_local_first_route(request.route_id, request.export_context.as_str(), request.explicit_local_private_intent, None);
    let (mode, members, unparsed_members) = collect_mode(records);
    let materialize = materialize && matches!(content, Content::Value(_));
    let mut engine = Engine::new(
        Mode::Route { structural: None },
        request.route_id,
        request.export_context,
        request.explicit_local_private_intent,
        false,
        materialize,
        "$",
        members,
        Collector::new(mode),
    );
    if let Records::Blocking(bound) = records {
        engine.reserved_bound = Some(bound);
    }
    engine.structural_at_root = request.route_id == "DOTH-FORMAT-003";
    let walk = engine.root_walk();
    let step = engine.visit(node_of(content), false, ReadSet::default(), Some(walk)).map_err(inconsistent)?;
    let copy_differs = !step.unchanged();
    let payload = match step.out {
        Out::Val(value) if materialize => Some(value),
        Out::Omit if materialize => Some(Value::Null),
        _ => None,
    };
    if let (Some(copy), Content::Value(content)) = (&payload, content) {
        // The streamed equality is the materialized one.
        debug_assert_eq!(copy_differs, copy != content, "controlled copy equality");
    }
    let (reserved, reserved_count) = refuse_reserved(&mut engine);
    let mut controlled = ControlledExport {
        route_id: request.route_id.to_owned(),
        export_context: request.export_context,
        explicit_local_private_intent: request.explicit_local_private_intent,
        explicit_user_release_intent: None,
        require_lossless_materialization: request.require_lossless_materialization,
        summary: Summary::default(),
        member_counts: engine.collector.member_counts(engine.tracker.members()),
        controlled_copy_differs: copy_differs,
        tally: engine.tally,
        decisions_block: false,
        materialization_withheld: false,
        blocked: false,
        local_first,
        records: std::mem::take(&mut engine.collector.records),
        reserved_name_locations: reserved.iter().map(|(_, location)| location.clone()).collect(),
        reserved_name_paths: reserved.into_iter().map(|(path, _)| path).collect(),
        reserved_name_count: reserved_count,
        unparsed_members,
        decided_for: DecidedFor::new(request, RecordMode::of(records, engine.tracker.members())),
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
    let (mode, members, unparsed_members) = collect_mode(records);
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
    engine.screen_root("request", node_of(request), &label).map_err(inconsistent)?;
    engine.path = "$.model".into();
    engine.raw = "$.model".into();
    engine.screen_root("model", node_of(model), &label).map_err(inconsistent)?;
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
        member_counts: engine.collector.member_counts(engine.tracker.members()),
        controlled_copy_differs: false,
        tally: engine.tally,
        decisions_block: false,
        materialization_withheld: false,
        blocked: false,
        local_first,
        records: std::mem::take(&mut engine.collector.records),
        reserved_name_paths: Vec::new(),
        reserved_name_locations: Vec::new(),
        reserved_name_count: 0,
        unparsed_members,
        decided_for: DecidedFor::new(
            &RouteRequest {
                route_id: USER_RELEASE_ROUTE_ID,
                export_context: ExportContext::UserReleasedReport,
                explicit_local_private_intent: false,
                require_lossless_materialization: true,
            },
            RecordMode::of(records, engine.tracker.members()),
        ),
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
        location: Vec::new(),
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
