//! A counted member's decisions, taken once per distinct entry shape and counted per entry, and
//! the control of a whole input from its skeleton's control and its members'.
//!
//! A report input's row-scale members (`result_rows`, `calculation_report.result_export_refs`,
//! the result entries of `report_sections.diagnostics`) are lists of entries of a few fixed
//! shapes. What is cached per shape, and what each depends on:
//!
//! - the decisions (the tally, the concrete records with their paths within the entry, the
//!   counted inclusions and warnings): the entry's member names and nesting (each list's length
//!   included), the exact values of the members the rule reads by value (labels, flags, claims,
//!   intent members, field classes, provenance), and, for every other scalar, only its kind and
//!   whether it is null or `TBD`;
//! - the reserved-name paths: the member names;
//! - whether the entry's controlled copy differs from it: the decisions, the intent and unsafe
//!   member names, `privacy_classification` (read by value), and whether a scalar is the
//!   redaction marker `[REDACTED]` (a redaction that writes the marker over the marker changes
//!   nothing).
//!
//! The [`signature`] writes all of these: every member name, the nesting and lengths, the exact
//! value under every member read by value, and for any other scalar its kind and whether it is
//! null, `TBD` or the marker. Nothing else of an entry (its row ids, labels, numbers and
//! checksums) is read. So two entries with one signature get the same cached answers, at paths
//! that differ only in the entry's index; the index never takes part in a decision (no path token
//! or `tbd` can be made of brackets and digits). `tests/fixed_members_differential.rs` holds the
//! fast path equal to the walker on generated members, so that this account is checked, not
//! trusted.
//!
//! # Bound to the request
//!
//! Every control here states what it was decided for ([`DecidedFor`]): the route, the export
//! context, the local-private intent, whether the route is lossless, which records were asked for
//! ([`RecordMode`]) and the rule's revision. [`merge_members`] merges only controls decided for
//! the same: a member control decided under any other route, context, intent, lossless setting,
//! record mode or rule revision than the skeleton's is refused by the name of the first field that
//! differs ([`MemberError::RequestMismatch`]), so a decision made for one request is never
//! applied under another (pull request 633, round three, reviewer F's findings 1 and 2). The
//! user-release route and context, and the one route with a structural projection
//! (`DOTH-FORMAT-003`, whose decisions read the skeleton's root), take no fast path.
//!
//! [`control_fixed_member`] decides each new signature by running this crate's own walker on that
//! one entry, in place (at the member's path, with the state an element of a list under plain
//! records has: no public basis, no floor, no omission, not inside a route item), and then counts.
//! [`merge_members`] adds the members to the control of the input without them (the skeleton),
//! which gives the control of the whole input: `tests/fixed_members.rs` holds that equal to the
//! walker over the whole input (itself held equal to the TypeScript's `controlRouteExport` on
//! every committed render input by `tests/parity.rs`).

use std::collections::{BTreeMap, HashMap};

use open_pipe_stress_export_decision::{ExportContext, ReasonCode, RouteRequest, RuleError};
use serde_json::Value;

use crate::classify::{has_explicit_metadata, has_scalar_value, is_route_item, ReadSet, View};
use crate::engine::{sorted_reserved, Engine, Mode, Node, W};
use crate::member_path::{MemberPath, Segment};
use crate::record::{CollectMode, Collector, DecisionRecord, MemberCount, Records, Summary, Tally};
use crate::rule::RULE_REVISION;
use crate::vocab::{finding_class, reserved_name, route_intent_key, Action, ROUTE_KEY_PREFIX};
use crate::{assert_generic_route, ControlledExport};

/// The one route whose decisions read the skeleton's root (`structuralProjectionFor`).
const STRUCTURAL_ROUTE_ID: &str = "DOTH-FORMAT-003";

/// The members whose exact values the rule reads.
const READ_KEYS: [&str; 26] = [
    "field_class",
    "privacy_classification",
    "classification",
    "privacy_class",
    "redistribution_status",
    "review_status",
    "professional_claim",
    "provenance",
    "export_policy",
    "contains_payload",
    "payload_present",
    "secret_material_present",
    "concrete_path_present",
    "cloud_or_network_reference",
    "direct_sql_access",
    "storage_bypass",
    "storage_bypass_requested",
    "direct_storage_bypass",
    "application_service_bypass",
    "local_private_intent",
    "explicit_local_private_intent",
    "user_intent",
    "symbolic_path_class",
    "path_class",
    "storage_locality",
    "document_kind",
];

/// Which records a control was asked for, as [`Records`] gave it: under `Counted`, the counted
/// members that could be read, canonical, sorted and each once.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RecordMode {
    All,
    Counted(Vec<String>),
    Blocking(usize),
}

impl RecordMode {
    pub(crate) fn of(records: Records<'_>, counted: &[MemberPath]) -> RecordMode {
        match records {
            Records::All => RecordMode::All,
            Records::Counted(_) => {
                let mut members: Vec<String> = counted.iter().map(MemberPath::canonical).collect();
                members.sort();
                members.dedup();
                RecordMode::Counted(members)
            }
            Records::Blocking(bound) => RecordMode::Blocking(bound),
        }
    }
}

/// What a control was decided for: the request, the records asked for and the rule's revision.
/// A decision is applied only under the same ([`merge_members`]). It does not carry the
/// wrapper's user-release intent: that intent is stated only on route
/// `DREP-PACKAGE-USER-RELEASE-010` (`ControlledExport::explicit_user_release_intent`), and no
/// control of that route merges or admits anything here (`merge_members` refuses the route and
/// its context; `HeldDocumentControl` is never made on it).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DecidedFor {
    pub route_id: String,
    pub export_context: ExportContext,
    pub explicit_local_private_intent: bool,
    pub require_lossless_materialization: bool,
    pub record_mode: RecordMode,
    pub rule_revision: &'static str,
}

impl DecidedFor {
    pub(crate) fn new(request: &RouteRequest<'_>, record_mode: RecordMode) -> DecidedFor {
        DecidedFor {
            route_id: request.route_id.to_owned(),
            export_context: request.export_context,
            explicit_local_private_intent: request.explicit_local_private_intent,
            require_lossless_materialization: request.require_lossless_materialization,
            record_mode,
            rule_revision: RULE_REVISION,
        }
    }

    /// The first field in which `other` was decided for something else, by its name.
    pub fn first_difference(&self, other: &DecidedFor) -> Option<&'static str> {
        if self.rule_revision != other.rule_revision {
            Some("rule_revision")
        } else if self.route_id != other.route_id {
            Some("route_id")
        } else if self.export_context != other.export_context {
            Some("export_context")
        } else if self.explicit_local_private_intent != other.explicit_local_private_intent {
            Some("explicit_local_private_intent")
        } else if self.require_lossless_materialization != other.require_lossless_materialization {
            Some("require_lossless_materialization")
        } else if self.record_mode != other.record_mode {
            Some("record_mode")
        } else {
            None
        }
    }
}

/// An entry's shape: its structure with every member name, the exact value of every member the
/// rule reads by value, and of every other scalar only its kind and whether it is null, `TBD` or
/// the redaction marker.
pub fn signature(value: &Value) -> String {
    let mut out = String::new();
    write_signature(value, &mut out);
    out
}

fn write_signature(value: &Value, out: &mut String) {
    match value {
        Value::Null => out.push('n'),
        Value::Bool(_) => out.push('b'),
        Value::Number(_) => out.push('#'),
        Value::String(text) => out.push(match text.as_str() {
            "TBD" => 'T',
            crate::vocab::REDACTED_VALUE => 'R',
            _ => 's',
        }),
        Value::Array(items) => {
            out.push('[');
            for item in items {
                write_signature(item, out);
                out.push(',');
            }
            out.push(']');
        }
        Value::Object(map) => {
            out.push('{');
            for (key, item) in map {
                out.push_str(&serde_json::to_string(key).expect("a string serialises"));
                out.push(':');
                if READ_KEYS.contains(&key.as_str()) {
                    out.push_str(&serde_json::to_string(item).expect("a value serialises"));
                } else {
                    write_signature(item, out);
                }
                out.push(',');
            }
            out.push('}');
        }
    }
}

/// One entry shape's decisions, relative to the entry.
struct Shape {
    tally: Tally,
    /// Each concrete decision (not an inclusion or a warning), its path less the entry's own.
    concrete: Vec<(String, DecisionRecord)>,
    /// The inclusions and warnings, by action and reason.
    counted: BTreeMap<(Action, usize), u64>,
    /// The reserved names, their paths and locations less the entry's own.
    reserved: Vec<(String, Vec<Segment>)>,
    /// Whether the entry's controlled copy is omitted or differs from it.
    copy_differs: bool,
}

/// A counted member's control: the decisions for the entries `first_index ..
/// first_index + entries` of the member, made for [`Self::decided_for`].
#[derive(Debug, Clone, PartialEq)]
pub struct MemberControl {
    /// The member's path, canonical ([`MemberPath::canonical`]).
    pub member: String,
    pub decided_for: DecidedFor,
    /// The index of the first entry decided.
    pub first_index: usize,
    pub entries: u64,
    pub tally: Tally,
    pub summary: Summary,
    /// Every decision in the member that is not an inclusion or a warning, at its own path.
    pub records: Vec<DecisionRecord>,
    /// What was decided for how many values, per action and reason, among the inclusions and
    /// warnings.
    pub member_counts: Vec<MemberCount>,
    pub reserved_name_paths: Vec<String>,
    /// The locations of the reserved names, in the order of `reserved_name_paths`.
    pub reserved_name_locations: Vec<Vec<Segment>>,
    /// Whether the member's controlled copy differs from its entries as decoded JSON values.
    pub controlled_copy_differs: bool,
    /// The number of distinct entry shapes, each decided once by the walker.
    pub shapes: usize,
    /// For each distinct shape, its number of decisions (for a report member, its leaves).
    pub decisions_per_shape: Vec<u64>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum MemberError {
    Rule(RuleError),
    /// The member does not sit where an element's decisions are its own: `at` is the first
    /// enclosing object that is not a plain record of the projector (a route item or a value
    /// record), or a segment that is not an object member, an intent member or a reserved name,
    /// or the skeleton does not hold the member as a list.
    PositionNotPlain { at: String },
    /// The first entry decided is one the skeleton holds itself: the skeleton's own entries are
    /// its own control's.
    EntriesInSkeleton { member: String, first_index: usize, held: usize },
    /// The route takes no fast path: its decisions read the skeleton's root.
    RouteNotFixed { route_id: String },
    /// A member's fast-path control counts its inclusions and warnings, which a control keeping
    /// every record cannot take: the records asked for are `Records::All`.
    RecordsNotCounted,
    /// Under `Records::Counted`, the member is not one of the counted members, or another counted
    /// member lies inside it or encloses it (the walker counts what lies in both under the
    /// ancestor, which a member's own control cannot).
    NotCounted { member: String },
    /// A member control decided for something else than the skeleton's control: `field` names the
    /// first difference ([`DecidedFor::first_difference`]).
    RequestMismatch { member: String, field: &'static str },
    /// Two member controls decide one entry of a member.
    EntriesDecidedTwice { member: String },
}

impl std::fmt::Display for MemberError {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            MemberError::Rule(error) => error.fmt(formatter),
            MemberError::PositionNotPlain { at } => write!(formatter, "EXPORT_MEMBER_POSITION_NOT_PLAIN: the counted member is not under plain records at {at}"),
            MemberError::EntriesInSkeleton { member, first_index, held } => {
                write!(formatter, "EXPORT_MEMBER_ENTRIES_IN_SKELETON: {member} from entry {first_index} overlaps the {held} entries the skeleton holds")
            }
            MemberError::RouteNotFixed { route_id } => write!(formatter, "EXPORT_MEMBER_ROUTE_NOT_FIXED: route {route_id} takes no fast path"),
            MemberError::RecordsNotCounted => formatter.write_str("EXPORT_MEMBER_RECORDS_NOT_COUNTED: a control keeping every record takes no member's counts"),
            MemberError::NotCounted { member } => write!(formatter, "EXPORT_MEMBER_NOT_COUNTED: {member} is not counted on its own by the records asked for"),
            MemberError::RequestMismatch { member, field } => {
                write!(formatter, "EXPORT_MEMBER_REQUEST_MISMATCH: the control of {member} was decided for another {field} than the skeleton's")
            }
            MemberError::EntriesDecidedTwice { member } => write!(formatter, "EXPORT_MEMBER_ENTRIES_DECIDED_TWICE: an entry of {member} is decided by two member controls"),
        }
    }
}

impl std::error::Error for MemberError {}

/// Whether the walk reaches `view`'s members as a plain record's: not a route item and not a
/// value record.
fn plain_record(view: &View<'_>) -> bool {
    let stripped = view.stripped();
    !(has_scalar_value(&stripped) && (is_route_item(&stripped) || has_explicit_metadata(&stripped)))
}

/// Whether `a` is `b` or lies inside it.
fn within(a: &[Segment], b: &[Segment]) -> bool {
    a.len() >= b.len() && a[..b.len()] == *b
}

/// The record mode of `records` with `member` counted on its own; refuses otherwise.
fn member_record_mode(records: Records<'_>, member: &MemberPath) -> Result<RecordMode, MemberError> {
    match records {
        Records::All => Err(MemberError::RecordsNotCounted),
        Records::Blocking(bound) => Ok(RecordMode::Blocking(bound)),
        Records::Counted(listed) => {
            let mut parsed = Vec::new();
            for text in listed {
                if let Ok(path) = MemberPath::parse(text) {
                    parsed.push(path);
                }
            }
            let named = parsed.iter().any(|path| path == member);
            let overlapping = parsed.iter().any(|path| path != member && (within(path.segments(), member.segments()) || within(member.segments(), path.segments())));
            if !named || overlapping {
                return Err(MemberError::NotCounted { member: member.canonical() });
            }
            Ok(RecordMode::of(records, &parsed))
        }
    }
}

/// The control of `entries` placed at the member `segments` of `skeleton`, starting at index
/// `first_index`, for the request and the records asked for, which must be those the skeleton's
/// own control is made with ([`merge_members`] refuses any other). Each distinct entry shape is
/// decided once by the walker, in place, and counted per entry. The skeleton must hold the member
/// as a list, under plain records only, and hold no more than its first `first_index` entries.
/// `Records::All`, the user-release route and context, and route `DOTH-FORMAT-003` are refused.
pub fn control_fixed_member(
    skeleton: &Value,
    segments: &[&str],
    entries: &[Value],
    first_index: usize,
    request: &RouteRequest<'_>,
    records: Records<'_>,
) -> Result<MemberControl, MemberError> {
    assert_generic_route(request).map_err(MemberError::Rule)?;
    if request.route_id == STRUCTURAL_ROUTE_ID {
        return Err(MemberError::RouteNotFixed { route_id: request.route_id.to_owned() });
    }
    let member_path = MemberPath::from_segments(segments.iter().map(|name| Segment::Name((*name).to_owned())).collect());
    let canonical = member_path.canonical();
    let record_mode = member_record_mode(records, &member_path)?;
    let mut path = String::from("$");
    let mut raw = String::from("$");
    let mut at = skeleton;
    for segment in segments {
        let map = match at {
            Value::Object(map) if plain_record(&View::map(map)) => map,
            _ => return Err(MemberError::PositionNotPlain { at: raw }),
        };
        if route_intent_key(segment) || reserved_name(segment) {
            return Err(MemberError::PositionNotPlain { at: format!("{raw}.{segment}") });
        }
        path.push('.');
        path.push_str(ROUTE_KEY_PREFIX);
        path.push_str(segment);
        raw.push('.');
        raw.push_str(segment);
        at = map.get(*segment).ok_or_else(|| MemberError::PositionNotPlain { at: raw.clone() })?;
    }
    let held = match at {
        Value::Array(items) => items.len(),
        _ => return Err(MemberError::PositionNotPlain { at: raw }),
    };
    if first_index < held {
        return Err(MemberError::EntriesInSkeleton { member: canonical, first_index, held });
    }

    let mut shapes: HashMap<String, usize> = HashMap::new();
    let mut decided: Vec<Shape> = Vec::new();
    let mut control = MemberControl {
        member: canonical.clone(),
        decided_for: DecidedFor::new(request, record_mode),
        first_index,
        entries: entries.len() as u64,
        tally: Tally::default(),
        summary: Summary::default(),
        records: Vec::new(),
        member_counts: Vec::new(),
        reserved_name_paths: Vec::new(),
        reserved_name_locations: Vec::new(),
        controlled_copy_differs: false,
        shapes: 0,
        decisions_per_shape: Vec::new(),
    };
    let mut counted: BTreeMap<(Action, usize), u64> = BTreeMap::new();
    let entry_path = format!("{path}[0]");
    let entry_raw = format!("{raw}[0]");
    for (offset, entry) in entries.iter().enumerate() {
        let index = first_index.checked_add(offset).ok_or_else(|| MemberError::PositionNotPlain { at: format!("{raw}[{first_index}+{offset}]") })?;
        let key = signature(entry);
        let shape = match shapes.get(&key) {
            Some(shape) => *shape,
            None => {
                let mut engine = Engine::new(
                    Mode::Route { structural: None },
                    request.route_id,
                    request.export_context,
                    request.explicit_local_private_intent,
                    false,
                    false,
                    &entry_path,
                    Vec::new(),
                    Collector::new(CollectMode::All),
                );
                engine.raw.clone_from(&entry_raw);
                let walk = W { basis: false, floor: None, omit: false, member: None };
                let step = engine
                    .visit(Node::Value(entry), false, ReadSet::default(), Some(walk))
                    .map_err(|stop| MemberError::Rule(RuleError::ContentSourceInconsistent { path: stop.path }))?;
                let mut shape = Shape {
                    tally: std::mem::take(&mut engine.tally),
                    concrete: Vec::new(),
                    counted: BTreeMap::new(),
                    reserved: engine.reserved.iter().map(|(path, location)| (path[entry_raw.len()..].to_owned(), location.clone())).collect(),
                    copy_differs: !step.unchanged(),
                };
                for record in std::mem::take(&mut engine.collector.records) {
                    if matches!(record.action, Action::Include | Action::WarningOnly) {
                        let reason = ReasonCode::ALL.iter().position(|known| *known == record.reason_code).expect("listed");
                        *shape.counted.entry((record.action, reason)).or_insert(0) += 1;
                    } else {
                        shape.concrete.push((record.path[entry_path.len()..].to_owned(), record));
                    }
                }
                control.decisions_per_shape.push(shape.tally.summary().decision_count);
                decided.push(shape);
                shapes.insert(key, decided.len() - 1);
                decided.len() - 1
            }
        };
        let shape = &decided[shape];
        control.tally.absorb(&shape.tally);
        control.controlled_copy_differs |= shape.copy_differs;
        for (key, count) in &shape.counted {
            *counted.entry(*key).or_insert(0) += count;
        }
        let at = |inner: &[Segment]| -> Vec<Segment> {
            let mut location = member_path.segments().to_vec();
            location.push(Segment::Index(index));
            location.extend_from_slice(inner);
            location
        };
        for (suffix, record) in &shape.concrete {
            let mut placed = record.clone();
            placed.path = format!("{path}[{index}]{suffix}");
            placed.location = at(&record.location);
            control.records.push(placed);
        }
        for (suffix, location) in &shape.reserved {
            control.reserved_name_paths.push(format!("{raw}[{index}]{suffix}"));
            control.reserved_name_locations.push(at(location));
        }
    }
    control.shapes = decided.len();
    if !control.reserved_name_paths.is_empty() {
        // The member fails closed by itself, as the walker over the whole input does: one block
        // per reserved member and no other decision.
        let reserved = sorted_reserved(
            std::mem::take(&mut control.reserved_name_paths).into_iter().zip(std::mem::take(&mut control.reserved_name_locations)).collect(),
        );
        control.tally = Tally::default();
        control.tally.add(Action::BlockExport, ReasonCode::ExportInputReservedName, reserved.len() as u64);
        control.records = reserved.iter().map(|(path, location)| reserved_record(path, location, request.export_context)).collect();
        control.reserved_name_locations = reserved.iter().map(|(_, location)| location.clone()).collect();
        control.reserved_name_paths = reserved.into_iter().map(|(path, _)| path).collect();
        control.summary = control.tally.summary();
        control.controlled_copy_differs = true;
        return Ok(control);
    }
    control.summary = control.tally.summary();
    control.member_counts = counted
        .into_iter()
        .map(|((action, reason), count)| {
            let reason_code = ReasonCode::ALL[reason];
            MemberCount {
                member: canonical.clone(),
                action,
                reason_code,
                finding_class: (action != Action::Include).then(|| finding_class(reason_code)),
                count,
            }
        })
        .collect();
    Ok(control)
}

/// The reserved-name refusal's decision at `path`.
fn reserved_record(path: &str, location: &[Segment], export_context: ExportContext) -> DecisionRecord {
    DecisionRecord {
        path: path.to_owned(),
        location: location.to_vec(),
        field_class: "export_input".into(),
        privacy_classification: "unknown".into(),
        redistribution_status: "unknown".into(),
        review_status: "unknown".into(),
        export_context,
        action: Action::BlockExport,
        reason_code: ReasonCode::ExportInputReservedName,
        source_metadata_present: false,
    }
}

/// The control of an input from the control of its skeleton (the same input with the counted
/// members' entries left out, or their last entries, made by [`crate::control_route`]) and the
/// members' controls ([`control_fixed_member`]). Refused, with nothing merged:
///
/// - a skeleton's control on the user-release route or in the user-released context
///   ([`RuleError::UserReleaseRouteRequired`]), or on route `DOTH-FORMAT-003`;
/// - a skeleton's control made with `Records::All`, whatever the members;
/// - a member control decided for anything else than the skeleton's control: another route,
///   context, local-private intent, lossless setting, record mode (`Records::Counted` with
///   another member list, or `Records::Blocking` with another bound) or rule revision, named by
///   the first field that differs;
/// - two member controls that decide one entry of a member.
///
/// That the skeleton is the input with exactly these entries left out is the caller's: each
/// member control checked that the skeleton holds fewer entries than its first. A reserved name in
/// either blocks the whole input with one decision per reserved member and no other decision, as
/// the walker over the whole input does.
pub fn merge_members(skeleton: ControlledExport, members: Vec<MemberControl>) -> Result<ControlledExport, MemberError> {
    if skeleton.export_context == ExportContext::UserReleasedReport || skeleton.route_id == crate::USER_RELEASE_ROUTE_ID {
        return Err(MemberError::Rule(RuleError::UserReleaseRouteRequired { route_id: skeleton.route_id.clone(), export_context: skeleton.export_context }));
    }
    if skeleton.route_id == STRUCTURAL_ROUTE_ID {
        return Err(MemberError::RouteNotFixed { route_id: skeleton.route_id.clone() });
    }
    let bound = match skeleton.decided_for.record_mode {
        RecordMode::All => return Err(MemberError::RecordsNotCounted),
        RecordMode::Counted(_) => None,
        RecordMode::Blocking(bound) => Some(bound),
    };
    let mut ranges: Vec<(&str, u64, u64)> = Vec::new();
    for member in &members {
        if let Some(field) = skeleton.decided_for.first_difference(&member.decided_for) {
            return Err(MemberError::RequestMismatch { member: member.member.clone(), field });
        }
        let start = member.first_index as u64;
        let end = start.checked_add(member.entries).ok_or_else(|| MemberError::EntriesDecidedTwice { member: member.member.clone() })?;
        // An empty chunk decides no entry, so it overlaps nothing.
        if start == end {
            continue;
        }
        if ranges.iter().any(|(name, from, to)| *name == member.member && start < *to && *from < end) {
            return Err(MemberError::EntriesDecidedTwice { member: member.member.clone() });
        }
        ranges.push((&member.member, start, end));
    }
    drop(ranges);
    let mut merged = skeleton;
    let count = merged.reserved_name_count + members.iter().map(|member| member.reserved_name_paths.len() as u64).sum::<u64>();
    if count > 0 {
        // As the walker's reserved-name refusal: the paths in path order, bounded first, and the
        // records kept listed in the order of their decision lines.
        let pairs = |paths: &[String], locations: &[Vec<Segment>]| paths.iter().cloned().zip(locations.iter().cloned()).collect::<Vec<_>>();
        let mut reserved = sorted_reserved(
            pairs(&merged.reserved_name_paths, &merged.reserved_name_locations)
                .into_iter()
                .chain(members.iter().flat_map(|member| pairs(&member.reserved_name_paths, &member.reserved_name_locations)))
                .collect(),
        );
        if let Some(bound) = bound {
            reserved.truncate(bound);
        }
        merged.tally = Tally::default();
        merged.tally.add(Action::BlockExport, ReasonCode::ExportInputReservedName, count);
        merged.records = reserved.iter().map(|(path, location)| reserved_record(path, location, merged.export_context)).collect();
        merged.member_counts.clear();
        merged.reserved_name_locations = reserved.iter().map(|(_, location)| location.clone()).collect();
        merged.reserved_name_paths = reserved.into_iter().map(|(path, _)| path).collect();
        merged.reserved_name_count = count;
    } else {
        for member in members {
            merged.tally.absorb(&member.tally);
            merged.records.extend(member.records);
            for count in member.member_counts.into_iter().filter(|_| bound.is_none()) {
                // One record per member, action and reason: a count the skeleton already holds
                // for the same member (its own entries) is summed, not repeated.
                match merged
                    .member_counts
                    .iter_mut()
                    .find(|held| held.member == count.member && held.action == count.action && held.reason_code == count.reason_code)
                {
                    Some(held) => held.count += count.count,
                    None => merged.member_counts.push(count),
                }
            }
            merged.controlled_copy_differs |= member.controlled_copy_differs;
        }
    }
    if let Some(bound) = bound {
        // The bounded selection of `Records::Blocking(n)`: the first `n` blocking records in the
        // order of their decision lines, as the walker over the whole input keeps them.
        merged.records.retain(|record| record.action == Action::BlockExport);
        merged.records.sort_by(|a, b| crate::vocab::utf16_cmp(&a.digest_line(), &b.digest_line()));
        merged.records.truncate(bound);
    }
    merged.payload = None;
    merged.settle();
    Ok(merged)
}
