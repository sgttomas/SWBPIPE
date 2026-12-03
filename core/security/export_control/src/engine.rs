//! The traversal: the generic route exporter (TypeScript `projectRouteValue`, `walk`,
//! `walkValueRecord` and `decideStatements`, run by `controlRouteExport`) and the user-release
//! screen (`screenUserReleaseValue`), over a decoded value or a content source.
//!
//! # One pass where the TypeScript makes three
//!
//! The TypeScript strips the payload's intent members, projects the copy into labelled leaves,
//! walks the projection, and then reads every object of the content as received for blocking
//! statements, skipping a place the walk blocked and a provenance label an item's classification
//! took. Here one pre-order pass does all of it at each node: the projector's reading of the node
//! (on the node less its intent members, as the TypeScript reads its stripped copy), the walk's
//! decision, then the statement reading of the node as received. The two things the statement
//! reading takes from the walk are both decided before it needs them: whether the walk blocked
//! this node (decided at this node) and which provenance labels the enclosing item read (decided
//! at its parent). So the decisions are the TypeScript's; only their order differs (the walk's
//! and the statements' are interleaved). Members are visited in one order however the content is
//! read: ascending UTF-16 code units of the name, the order a content source walks them in, so
//! a decoded value and a source give the same records in the same order. Nothing held grows with
//! the content beyond the current path, what the caller keeps of the records and, outside
//! `Records::Blocking`, the reserved-name paths.

use open_pipe_stress_export_decision::{ExportContext, Member, Peek, ReasonCode, SourceList, SourceObject, MAX_SOURCE_NESTING};
use serde_json::{Map, Value};
use std::collections::BTreeMap;

use crate::classify::*;
use crate::member_path::{MemberPath, Segment, Step as SegStep, Tracker};
use crate::record::{Collector, RecIn, Tally};
use crate::vocab::*;

/// A node of content.
#[derive(Clone, Copy)]
pub(crate) enum Node<'n> {
    Value(&'n Value),
    Object(&'n dyn SourceObject),
    List(&'n dyn SourceList),
}

impl<'n> From<Member<'n>> for Node<'n> {
    fn from(member: Member<'n>) -> Self {
        match member {
            Member::Value(value) => Node::Value(value),
            Member::Object(object) => Node::Object(object),
            Member::List(list) => Node::List(list),
        }
    }
}

/// Where a content source broke its promises or its walk did not reach its end.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Stop {
    pub path: String,
}

/// The controlled copy of a node, where one is built.
#[derive(Debug, Clone, PartialEq)]
pub(crate) enum Out {
    /// Not built: the content is a source, or the walk does not reach this node.
    Skip,
    /// `OMITTED_SENTINEL`.
    Omit,
    Val(Value),
}

/// An enclosing value record's decision that every decision beneath is raised to.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Floor {
    pub action: Action,
    pub reason: ReasonCode,
}

/// The walk's state at a node it reaches.
#[derive(Clone, Copy, Debug)]
pub(crate) struct W {
    /// The projector's public basis for a scalar here.
    pub basis: bool,
    pub floor: Option<Floor>,
    pub omit: bool,
    /// The counted member this node lies in.
    pub member: Option<usize>,
}

/// The structural projection of a format route (`structuralProjectionFor`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Structural {
    Pcf,
    CaepipeMbf,
}

#[derive(Clone, Copy)]
enum Role {
    /// The walk does not reach this node.
    None,
    /// Kept whole and decided as one item; the walk stops here.
    RouteItem,
    /// A value record whose item decision blocks; the walk stops here.
    BlockedValueRecord,
    /// A record whose members are projected as labelled leaves under its own basis.
    Projected { basis: bool, w: W },
    /// A value record decided as projected, its value, text and (when it redacts) privacy and
    /// unsafe path members raised to its item decision.
    ValueRecord { basis: bool, w: W, item: Floor, redacts: bool },
}

pub(crate) enum Mode {
    Route { structural: Option<Structural> },
    Release,
}

/// The user-release label a leaf takes from its enclosing objects (`UserReleaseLabel`), owned so
/// that it outlives the object it was read from.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum OLab {
    Absent,
    Null,
    Str(String),
    Other,
}

impl OLab {
    fn of(label: Lab<'_>) -> Self {
        match label {
            Lab::Absent => OLab::Absent,
            Lab::Null => OLab::Null,
            Lab::Str(text) => OLab::Str(text.to_owned()),
            Lab::Other => OLab::Other,
        }
    }

    fn lab(&self) -> Lab<'_> {
        match self {
            OLab::Absent => Lab::Absent,
            OLab::Null => Lab::Null,
            OLab::Str(text) => Lab::Str(text),
            OLab::Other => Lab::Other,
        }
    }

    fn is(&self, text: &str) -> bool {
        matches!(self, OLab::Str(own) if own == text)
    }
}

#[derive(Clone, Debug)]
pub(crate) struct ReleaseLabel {
    privacy: OLab,
    redistribution: OLab,
    review: OLab,
}

impl ReleaseLabel {
    /// `USER_RELEASE_DEFAULT_LABEL`.
    pub(crate) fn default_label() -> Self {
        ReleaseLabel {
            privacy: OLab::Str("private_project_data".into()),
            redistribution: OLab::Str("private_only".into()),
            review: OLab::Absent,
        }
    }
}

pub(crate) struct Engine<'r> {
    pub mode: Mode,
    pub route_id: &'r str,
    pub context: ExportContext,
    pub local_intent: bool,
    pub release_intent: bool,
    pub materialize: bool,
    /// The decision path, as the TypeScript writes it (the projector's key prefix included).
    pub path: String,
    /// The path without the prefix: the projector's path, and the reserved-name reading's.
    pub raw: String,
    pub depth: usize,
    /// The counted members, and the ones the current node follows, by segments.
    pub tracker: Tracker,
    pub tally: Tally,
    pub collector: Collector,
    /// Reserved-name paths, sorted as JavaScript sorts strings; at most `reserved_bound` of them
    /// when one is set (the count stays exact).
    pub reserved: Vec<(String, Vec<Segment>)>,
    pub reserved_count: u64,
    pub reserved_bound: Option<usize>,
    /// Whether the next object visited is the root of a format route, whose structural
    /// projection is read from its validated members.
    pub structural_at_root: bool,
    /// On route 010, the counted member the current node lies in: entered where a node's path is
    /// a member's, and inherited by every node beneath it.
    pub release_in: Option<usize>,
}

/// What a visit gives back: the node's controlled copy where one is built, whether the copy
/// omits the node, and whether the copy equals the node as a decoded JSON value. The last two
/// are always known, so the copy's equality with the content is exact whether or not the copy is
/// built.
pub(crate) struct Step {
    pub out: Out,
    pub omitted: bool,
    pub same: bool,
}

impl Step {
    fn kept(out: Out, same: bool) -> Self {
        Step { out, omitted: false, same }
    }

    /// The copy equals the node and is kept.
    pub(crate) fn unchanged(&self) -> bool {
        !self.omitted && self.same
    }
}

/// The member names the rule reads by name. A source that does not list one of them must not
/// answer a peek for it.
const READ_BY_NAME: [&str; 10] = [
    "value",
    "text",
    "classification",
    "privacy_class",
    "__proto__",
    "scope_items",
    "export_profile",
    "conversion_witnesses",
    "document_kind",
    "deliverable_id",
];

fn all_read_by_name() -> impl Iterator<Item = &'static str> {
    READ_BY_NAME
        .iter()
        .chain(REDACTION_METADATA_KEYS.iter())
        .chain(STORAGE_PRIVACY_METADATA_KEYS.iter())
        .chain(PAYLOAD_DETAIL_KEYS.iter())
        .chain(SECRET_MATERIAL_KEYS.iter())
        .chain(CONCRETE_PATH_DETAIL_KEYS.iter())
        .chain(CLOUD_NETWORK_DETAIL_KEYS.iter())
        .chain(DIRECT_SQL_DETAIL_KEYS.iter())
        .copied()
}

/// The members of a decoded object in the order a source walks them: ascending UTF-16 code
/// units of the name. Both walks visit members in this one order, so a bounded record list is
/// the same whichever way the content is read.
pub(crate) fn ordered(map: &Map<String, Value>) -> Vec<(&String, &Value)> {
    let mut members: Vec<(&String, &Value)> = map.iter().collect();
    members.sort_by(|a, b| utf16_cmp(a.0, b.0));
    members
}

impl<'r> Engine<'r> {
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn new(mode: Mode, route_id: &'r str, context: ExportContext, local_intent: bool, release_intent: bool, materialize: bool, root: &str, members: Vec<MemberPath>, collector: Collector) -> Self {
        Engine {
            mode,
            route_id,
            context,
            local_intent,
            release_intent,
            materialize,
            path: root.to_owned(),
            raw: root.to_owned(),
            depth: 0,
            tracker: Tracker::new(members),
            tally: Tally::default(),
            collector,
            reserved: Vec::new(),
            reserved_count: 0,
            reserved_bound: None,
            structural_at_root: false,
            release_in: None,
        }
    }

    /// The counted member the current node is, by its segments.
    pub(crate) fn member_here(&self) -> Option<usize> {
        self.tracker.here()
    }

    fn stop(&self) -> Stop {
        Stop { path: self.path.clone() }
    }

    #[allow(clippy::too_many_arguments)]
    pub(crate) fn record(&mut self, field_class: &str, privacy: &str, redistribution: &str, review: &str, action: Action, reason: ReasonCode, metadata_present: bool, member: Option<usize>) {
        self.tally.add(action, reason, 1);
        self.collector.take(
            &RecIn { path: &self.path, location: self.tracker.location(), field_class, privacy, redistribution, review, context: self.context, action, reason, metadata_present },
            member,
        );
    }

    /// [`Self::record`] at `location`, which is not the walk's current one (the reserved-name
    /// refusal, recorded after the walk).
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn record_at(&mut self, location: &[Segment], field_class: &str, privacy: &str, redistribution: &str, review: &str, action: Action, reason: ReasonCode, metadata_present: bool) {
        self.tally.add(action, reason, 1);
        self.collector.take(&RecIn { path: &self.path, location, field_class, privacy, redistribution, review, context: self.context, action, reason, metadata_present }, None);
    }

    /// The root's walk state.
    pub(crate) fn root_walk(&self) -> W {
        W { basis: false, floor: None, omit: false, member: self.member_here() }
    }

    fn note_reserved(&mut self, path: String, location: Vec<Segment>) {
        self.reserved_count += 1;
        let at = self.reserved.partition_point(|kept| reserved_order(kept, &(path.clone(), location.clone())).is_le());
        let path = (path, location);
        match self.reserved_bound {
            Some(bound) if at >= bound => {}
            _ => {
                self.reserved.insert(at, path);
                if let Some(bound) = self.reserved_bound {
                    self.reserved.truncate(bound);
                }
            }
        }
    }

    pub(crate) fn visit(&mut self, node: Node<'_>, whole: bool, read: ReadSet, walk: Option<W>) -> Result<Step, Stop> {
        let root = std::mem::take(&mut self.structural_at_root);
        match node {
            Node::Value(Value::Object(map)) => self.visit_object(Obj::Map(map), whole, read, walk, root),
            Node::Value(Value::Array(items)) => {
                let mut out = Vec::new();
                let mut same = true;
                for (index, item) in items.iter().enumerate() {
                    let child = self.element(index, Node::Value(item), whole, walk)?;
                    same &= child.unchanged();
                    if let Out::Val(value) = child.out {
                        out.push(value);
                    }
                }
                Ok(self.wrap(walk, Step::kept(Out::Val(Value::Array(out)), same), false))
            }
            Node::Value(scalar) => Ok(match walk {
                Some(w) => {
                    let step = self.leaf(scalar, w);
                    self.wrap(walk, step, scalar.as_str() == Some(REDACTED_VALUE))
                }
                None => Step::kept(Out::Skip, true),
            }),
            Node::Object(source) => {
                self.enter()?;
                let step = self.visit_object(Obj::Source(source), whole, read, walk, root);
                self.depth -= 1;
                step
            }
            Node::List(source) => {
                self.enter()?;
                let mut index = 0usize;
                let mut same = true;
                let mut failure: Option<Stop> = None;
                let walked = source.walk(&mut |entry| match self.element(index, entry.into(), whole, walk) {
                    Ok(child) => {
                        same &= child.unchanged();
                        index += 1;
                        Ok(())
                    }
                    Err(stop) => {
                        failure = Some(stop);
                        Err(open_pipe_stress_export_decision::WalkStopped)
                    }
                });
                self.depth -= 1;
                if let Some(stop) = failure {
                    return Err(stop);
                }
                walked.map_err(|_| self.stop())?;
                Ok(self.wrap(walk, Step::kept(Out::Skip, same), false))
            }
        }
    }

    fn enter(&mut self) -> Result<(), Stop> {
        self.depth += 1;
        if self.depth > MAX_SOURCE_NESTING {
            self.depth -= 1;
            return Err(self.stop());
        }
        Ok(())
    }

    /// One list element: its path, and the walk's state there (no public basis in a list).
    fn element(&mut self, index: usize, node: Node<'_>, whole: bool, walk: Option<W>) -> Result<Step, Stop> {
        let (path, raw) = (self.path.len(), self.raw.len());
        let segment = format!("[{index}]");
        self.path.push_str(&segment);
        self.raw.push_str(&segment);
        self.tracker.enter(SegStep::Index(index));
        let child = walk.map(|w| W { basis: false, member: w.member.or_else(|| self.member_here()), ..w });
        let step = self.visit(node, whole, ReadSet::default(), child);
        self.tracker.leave();
        self.path.truncate(path);
        self.raw.truncate(raw);
        step
    }

    /// `walk`'s wrapper: beneath a redacting floor the whole node is replaced once its decisions
    /// are taken, unless it is omitted. `is_marker` says whether the node is the redaction marker
    /// itself, so that the copy still equals it.
    fn wrap(&self, walk: Option<W>, step: Step, is_marker: bool) -> Step {
        match walk {
            Some(W { floor: Some(floor), .. }) if floor.action.rank() >= Action::RedactValue.rank() && !step.omitted => {
                let out = if self.materialize { Out::Val(Value::String(REDACTED_VALUE.into())) } else { Out::Skip };
                Step::kept(out, is_marker)
            }
            _ => step,
        }
    }

    /// The labels the projector gives a scalar at the current projector path, and the decision
    /// taken on them, raised to the floor (`projectRouteValue`'s leaf, then `walkNode`).
    pub(crate) fn leaf_decision(&mut self, unknown_value: bool, w: W) -> Action {
        let structural = match self.mode {
            Mode::Route { structural } => structural,
            Mode::Release => None,
        };
        let labels = leaf_labels(&self.raw, unknown_value, w.basis, structural);
        let (action, reason, _) =
            action_for(&Inputs::labels(Lab::Str(labels.privacy), Lab::Str(labels.redistribution), Lab::Str(labels.review), self.context, self.local_intent, false));
        let (action, reason) = raised(action, reason, w.floor, w.omit);
        let field_class = field_class_of(&self.raw).to_owned();
        self.record(&field_class, labels.privacy, labels.redistribution, labels.review, action, reason, true, w.member);
        action
    }

    /// Whether a leaf's controlled copy is omitted, and equals the leaf where kept.
    pub(crate) fn leaf_copy(action: Action, is_marker: bool) -> (bool, bool) {
        match action {
            Action::Include | Action::WarningOnly => (false, true),
            Action::OmitField => (true, false),
            Action::RedactField => (false, false),
            Action::RedactValue | Action::BlockExport => (false, is_marker),
        }
    }

    fn leaf(&mut self, value: &Value, w: W) -> Step {
        let unknown_value = value.is_null() || value.as_str() == Some("TBD");
        let action = self.leaf_decision(unknown_value, w);
        let (omitted, same) = Self::leaf_copy(action, value.as_str() == Some(REDACTED_VALUE));
        let out = if !self.materialize {
            Out::Skip
        } else {
            match action {
                Action::Include | Action::WarningOnly => Out::Val(value.clone()),
                Action::OmitField => Out::Omit,
                Action::RedactField => {
                    let labels = leaf_labels(&self.raw, unknown_value, w.basis, None);
                    let mut field = Map::new();
                    field.insert("field_class".into(), Value::String(field_class_of(&self.raw).into()));
                    field.insert("field_id".into(), Value::String(format!("{}:{}", self.route_id, self.raw)));
                    field.insert("privacy_classification".into(), Value::String(labels.privacy.into()));
                    Out::Val(Value::Object(field))
                }
                Action::RedactValue | Action::BlockExport => Out::Val(Value::String(REDACTED_VALUE.into())),
            }
        };
        Step { out, omitted, same }
    }

    /// Every listed member peeked, each once; a listed name a peek denies, a name listed twice,
    /// a provenance given only by walk, and an answer for a name the rule reads that the list
    /// does not hold are refused.
    fn peek_all(&self, source: &dyn SourceObject) -> Result<(BTreeMap<String, Pk>, Vec<String>), Stop> {
        let names = source.member_names();
        let mut peeks = BTreeMap::new();
        for name in &names {
            let peeked = match source.peek(name).ok_or_else(|| self.member_stop(name))? {
                Peek::Value(value) => Pk::Val(value.into_owned()),
                Peek::Object => Pk::Obj,
                Peek::List => Pk::List,
            };
            if peeks.insert(name.clone(), peeked).is_some() {
                return Err(self.member_stop(name));
            }
        }
        if matches!(peeks.get("provenance"), Some(Pk::Obj | Pk::List)) {
            return Err(self.member_stop("provenance"));
        }
        for name in all_read_by_name() {
            if !peeks.contains_key(name) && source.peek(name).is_some() {
                return Err(self.member_stop(name));
            }
        }
        let mut order = names;
        order.sort_by(|a, b| utf16_cmp(a, b));
        Ok((peeks, order))
    }

    fn visit_object(&mut self, object: Obj<'_>, whole: bool, read: ReadSet, walk: Option<W>, root: bool) -> Result<Step, Stop> {
        let held = match object {
            Obj::Map(_) => None,
            Obj::Source(source) => Some(self.peek_all(source)?),
        };
        let view = match (object, &held) {
            (Obj::Map(map), _) => View::map(map),
            (Obj::Source(_), Some((peeks, _))) => View::Peeks { peeks, strip: false },
            (Obj::Source(_), None) => unreachable!(),
        };
        if root {
            // The format route's structural projection, read from the root's validated members.
            self.mode = Mode::Route { structural: structural_projection(Some(view), self.route_id) };
        }
        let stripped = view.stripped();

        // The walk: the projector's reading of the stripped node, and its decision.
        let mut role = Role::None;
        let mut item_out = Out::Skip;
        let mut item_action = Action::Include;
        let mut walk_blocked = false;
        let mut provenance_read = ReadSet::default();
        if let Some(w) = walk {
            let basis = bounded_public_basis(&stripped);
            role = Role::Projected { basis, w };
            if has_scalar_value(&stripped) && (is_route_item(&stripped) || has_explicit_metadata(&stripped)) {
                let classified = classify(&facts(&stripped), self.context, self.local_intent, false);
                let route_item = is_route_item(&stripped);
                if classified.action == Action::BlockExport {
                    provenance_read = classified.read;
                }
                if route_item || classified.action == Action::BlockExport {
                    // A route item's decision is raised to the floor; a blocked value record's
                    // item decision is the record's, unraised.
                    let (action, reason) = if route_item {
                        raised(classified.action, classified.reason, w.floor, w.omit)
                    } else {
                        (classified.action, classified.reason)
                    };
                    walk_blocked = action == Action::BlockExport;
                    item_action = action;
                    self.record(classified.field_class, classified.privacy, classified.redistribution, classified.review, action, reason, classified.metadata_present, w.member);
                    if self.materialize {
                        if let Obj::Map(map) = object {
                            item_out = apply_action(map, action);
                        }
                    }
                    role = if route_item { Role::RouteItem } else { Role::BlockedValueRecord };
                } else {
                    role = Role::ValueRecord {
                        basis,
                        w,
                        item: Floor { action: classified.action, reason: classified.reason },
                        redacts: classified.action.rank() >= Action::RedactValue.rank(),
                    };
                }
            }
        }

        // The statement reading of the node as received.
        if let Some(reason) = statement_reason(&view, read) {
            if !walk_blocked {
                let field_class = match Lab::of(view.get("field_class")) {
                    Lab::Absent | Lab::Null => "unknown",
                    other => other.string_or_unknown(),
                };
                let privacy = Lab::of(view.get("privacy_classification")).string_or_unknown();
                let redistribution = Lab::of(view.get("redistribution_status")).string_or_unknown();
                let review = Lab::of(view.get("review_status")).review().or_unknown().string_or_unknown();
                let (field_class, privacy, redistribution, review) = (field_class.to_owned(), privacy.to_owned(), redistribution.to_owned(), review.to_owned());
                self.record(&field_class, &privacy, &redistribution, &review, Action::BlockExport, reason, true, None);
            }
        }
        let members_whole = whole || is_route_item(&view);

        // The members.
        let mut copy = Copy {
            out: if self.materialize && matches!(role, Role::Projected { .. } | Role::ValueRecord { .. }) { Some(Map::new()) } else { None },
            ..Copy::default()
        };
        let frame = Frame { members_whole, role, provenance_read };
        match object {
            Obj::Map(map) => {
                for (name, child) in ordered(map) {
                    self.member(name, Node::Value(child), &frame, &mut copy)?;
                }
            }
            Obj::Source(source) => {
                let (peeks, order) = held.as_ref().expect("peeked");
                let mut next = 0usize;
                let mut failure: Option<Stop> = None;
                let walked = source.walk(&mut |name, member| {
                    let paired = order.get(next).is_some_and(|expected| expected == name)
                        && match (peeks.get(name), member) {
                            (Some(Pk::Val(peeked)), Member::Value(walked)) => peeked == walked,
                            (Some(Pk::Obj), Member::Object(_)) | (Some(Pk::List), Member::List(_)) => true,
                            _ => false,
                        };
                    next += 1;
                    let result = if paired { self.member(name, member.into(), &frame, &mut copy) } else { Err(self.member_stop(name)) };
                    result.map_err(|stop| {
                        failure = Some(stop);
                        open_pipe_stress_export_decision::WalkStopped
                    })
                });
                if let Some(stop) = failure {
                    return Err(stop);
                }
                if walked.is_err() || next != order.len() {
                    return Err(self.stop());
                }
            }
        }

        let step = match role {
            Role::None => Step::kept(Out::Skip, !copy.intent_here && copy.all_same),
            Role::RouteItem | Role::BlockedValueRecord => {
                let (omitted, same) = copy.item_copy(item_action);
                Step { out: item_out, omitted, same }
            }
            Role::Projected { .. } | Role::ValueRecord { .. } => {
                Step::kept(copy.out.take().map_or(Out::Skip, |map| Out::Val(Value::Object(map))), !copy.intent_here && copy.walked_same)
            }
        };
        Ok(self.wrap(walk, step, false))
    }

    fn member_stop(&self, name: &str) -> Stop {
        Stop { path: format!("{}.{}", self.path, name) }
    }

    fn member(&mut self, name: &str, child: Node<'_>, frame: &Frame, copy: &mut Copy) -> Result<(), Stop> {
        let intent = route_intent_key(name);
        if reserved_name(name) {
            let path = format!("{}.{}", self.raw, name);
            let mut location = self.tracker.location().to_vec();
            location.push(Segment::Name(name.to_owned()));
            self.note_reserved(path, location);
        }
        let marker = |text: &str| matches!(child, Node::Value(Value::String(value)) if value == text);
        let (path, raw) = (self.path.len(), self.raw.len());
        self.path.push('.');
        if !frame.members_whole {
            self.path.push_str(ROUTE_KEY_PREFIX);
        }
        self.path.push_str(name);
        self.raw.push('.');
        self.raw.push_str(name);
        self.tracker.enter(SegStep::Name(name));
        let read = if name == "provenance" { frame.provenance_read } else { ReadSet::default() };
        let (walk, kept) = match frame.role {
            Role::Projected { basis, w } if !intent => {
                (Some(W { basis, member: w.member.or_else(|| self.member_here()), ..w }), true)
            }
            Role::ValueRecord { basis, w, item, redacts } if !intent => {
                let own_omit = redacts && unsafe_detail_key(name);
                let raise = own_omit || name == "value" || name == "text" || (redacts && name == "privacy_classification");
                let floor = stricter_floor(w.floor, raise.then_some(item));
                let omit = own_omit || w.omit;
                (Some(W { basis, floor, omit, member: w.member.or_else(|| self.member_here()) }), !omit)
            }
            _ => (None, false),
        };
        let result = self.visit(child, frame.members_whole, read, walk);
        self.tracker.leave();
        self.path.truncate(path);
        self.raw.truncate(raw);
        let step = result?;
        copy.note(name, intent, kept, &step, marker(REDACTED_VALUE), marker("redacted"));
        if let (Out::Val(value), Some(map), true) = (step.out, copy.out.as_mut(), kept) {
            map.insert(name.to_owned(), value);
        }
        Ok(())
    }

    /// The user-release screen of one node (`screenUserReleaseValue`).
    pub(crate) fn screen(&mut self, node: Node<'_>, label: &ReleaseLabel) -> Result<(), Stop> {
        match node {
            Node::Value(Value::Array(items)) => {
                for (index, item) in items.iter().enumerate() {
                    self.screen_element(index, Node::Value(item), label)?;
                }
                Ok(())
            }
            Node::List(source) => {
                self.enter()?;
                let mut index = 0usize;
                let mut failure: Option<Stop> = None;
                let walked = source.walk(&mut |entry| match self.screen_element(index, entry.into(), label) {
                    Ok(()) => {
                        index += 1;
                        Ok(())
                    }
                    Err(stop) => {
                        failure = Some(stop);
                        Err(open_pipe_stress_export_decision::WalkStopped)
                    }
                });
                self.depth -= 1;
                if let Some(stop) = failure {
                    return Err(stop);
                }
                walked.map_err(|_| self.stop())
            }
            Node::Value(Value::Object(map)) => self.screen_object(Obj::Map(map), label),
            Node::Object(source) => {
                self.enter()?;
                let screened = self.screen_object(Obj::Source(source), label);
                self.depth -= 1;
                screened
            }
            Node::Value(_) => {
                let member = self.release_member();
                self.screen_leaf(label, member);
                Ok(())
            }
        }
    }

    fn screen_element(&mut self, index: usize, node: Node<'_>, label: &ReleaseLabel) -> Result<(), Stop> {
        let (path, raw) = (self.path.len(), self.raw.len());
        let segment = format!("[{index}]");
        self.path.push_str(&segment);
        self.raw.push_str(&segment);
        self.tracker.enter(SegStep::Index(index));
        let result = self.screen_in(node, label);
        self.tracker.leave();
        self.path.truncate(path);
        self.raw.truncate(raw);
        result
    }

    /// The counted member the current node lies in, by the path of nodes: the one entered at
    /// this node or an enclosing one, never a member whose name merely prefixes this node's.
    fn release_member(&self) -> Option<usize> {
        self.release_in.or_else(|| self.member_here())
    }

    /// Screens a root, `$.request` or `$.model`, which is the member of that name of `$`.
    pub(crate) fn screen_root(&mut self, name: &str, node: Node<'_>, label: &ReleaseLabel) -> Result<(), Stop> {
        self.release_in = None;
        self.tracker.reset();
        self.tracker.enter(SegStep::Name(name));
        let result = self.screen_in(node, label);
        self.tracker.leave();
        result
    }

    /// Screens `node` at the current path with the member it lies in entered.
    fn screen_in(&mut self, node: Node<'_>, label: &ReleaseLabel) -> Result<(), Stop> {
        let saved = self.release_in;
        self.release_in = self.release_member();
        let result = self.screen(node, label);
        self.release_in = saved;
        result
    }

    /// A synthetic item's decision in the user-released context (`decide({field_id, field_class,
    /// ...})`): a field class from the path, and the labels given.
    fn release_decide(&self, privacy: Option<Lab<'_>>, redistribution: Option<Lab<'_>>, review: Option<Lab<'_>>) -> (Action, ReasonCode, String, String, String, String) {
        let field_class = field_class_of(&self.path);
        let facts = Facts {
            metadata_present: true,
            field_class: Lab::Str(field_class),
            privacy: privacy.unwrap_or(Lab::Absent),
            redistribution: redistribution.unwrap_or(Lab::Absent),
            review: review.unwrap_or(Lab::Absent).review().or_unknown(),
            provenance: None,
            item_intent: None,
            claim: false,
            payload: false,
            secret: false,
            cloud: false,
            sql: false,
            bypass: false,
            concrete_path: false,
            proto: false,
        };
        let decided = classify(&facts, ExportContext::UserReleasedReport, false, self.release_intent);
        (
            decided.action,
            decided.reason,
            decided.field_class.to_owned(),
            decided.privacy.to_owned(),
            decided.redistribution.to_owned(),
            decided.review.to_owned(),
        )
    }

    fn screen_leaf(&mut self, label: &ReleaseLabel, member: Option<usize>) {
        let review = match label.review {
            OLab::Absent => None,
            ref stated => Some(stated.lab()),
        };
        let (action, reason, field_class, privacy, redistribution, review) =
            self.release_decide(Some(label.privacy.lab()), Some(label.redistribution.lab()), review);
        self.record(&field_class, &privacy, &redistribution, &review, action, reason, true, member);
    }

    fn screen_object(&mut self, object: Obj<'_>, label: &ReleaseLabel) -> Result<(), Stop> {
        let held = match object {
            Obj::Map(_) => None,
            Obj::Source(source) => Some(self.peek_all(source)?),
        };
        let view = match (object, &held) {
            (Obj::Map(map), _) => View::map(map),
            (Obj::Source(_), Some((peeks, _))) => View::Peeks { peeks, strip: false },
            (Obj::Source(_), None) => unreachable!(),
        };
        let member = self.release_member();
        let screened = classify(&facts(&view), ExportContext::UserReleasedReport, false, self.release_intent);
        if screened.boundary {
            let c = screened.clone();
            self.record(c.field_class, c.privacy, c.redistribution, c.review, c.action, c.reason, c.metadata_present, member);
        } else if carries_proto_member(&view) {
            let (action, reason, fc, p, r, v) = self.release_decide(Some(Lab::Str("unknown")), None, None);
            self.record(&fc, &p, &r, &v, action, reason, true, member);
        } else {
            let (privacy, redistribution) = stated_release_label(&view);
            if privacy != Lab::Absent || redistribution != Lab::Absent {
                let (_, reason, fc, p, r, v) = self.release_decide(
                    (privacy != Lab::Absent).then_some(privacy),
                    (redistribution != Lab::Absent).then_some(redistribution),
                    None,
                );
                if own_release_label_unbound(privacy, redistribution, reason) {
                    self.record(&fc, &p, &r, &v, Action::BlockExport, ReasonCode::UserReleaseValueUnbound, true, member);
                }
            }
        }
        let next = next_release_label(&view, label);
        match object {
            Obj::Map(map) => {
                for (name, child) in ordered(map) {
                    self.screen_member(name, Node::Value(child), &next)?;
                }
                Ok(())
            }
            Obj::Source(source) => {
                let (peeks, order) = held.as_ref().expect("peeked");
                let mut index = 0usize;
                let mut failure: Option<Stop> = None;
                let walked = source.walk(&mut |name, walked_member| {
                    let paired = order.get(index).is_some_and(|expected| expected == name)
                        && match (peeks.get(name), walked_member) {
                            (Some(Pk::Val(peeked)), Member::Value(walked)) => peeked == walked,
                            (Some(Pk::Obj), Member::Object(_)) | (Some(Pk::List), Member::List(_)) => true,
                            _ => false,
                        };
                    index += 1;
                    let result = if paired { self.screen_member(name, walked_member.into(), &next) } else { Err(self.member_stop(name)) };
                    result.map_err(|stop| {
                        failure = Some(stop);
                        open_pipe_stress_export_decision::WalkStopped
                    })
                });
                if let Some(stop) = failure {
                    return Err(stop);
                }
                if walked.is_err() || index != order.len() {
                    return Err(self.stop());
                }
                Ok(())
            }
        }
    }

    fn screen_member(&mut self, name: &str, child: Node<'_>, label: &ReleaseLabel) -> Result<(), Stop> {
        let (path, raw) = (self.path.len(), self.raw.len());
        self.path.push('.');
        self.path.push_str(name);
        self.raw.push('.');
        self.raw.push_str(name);
        self.tracker.enter(SegStep::Name(name));
        let result = self.screen_in(child, label);
        self.tracker.leave();
        self.path.truncate(path);
        self.raw.truncate(raw);
        result
    }
}

struct Frame {
    members_whole: bool,
    role: Role,
    provenance_read: ReadSet,
}

/// The member names a redacted field keeps (`applyAction`'s `redact_field`).
const FIELD_KEYS: [&str; 4] = ["field_id", "record_id", "field_class", "privacy_classification"];

/// What an object's members tell of its controlled copy.
struct Copy {
    out: Option<Map<String, Value>>,
    /// An intent member, which every copy removes.
    intent_here: bool,
    /// An unsafe detail member, which a redaction removes.
    unsafe_here: bool,
    /// Every member's copy equals it (the members as a kept whole item's).
    all_same: bool,
    /// Every member the walk reaches is kept and its copy equals it.
    walked_same: bool,
    /// `value` and `text`, where present, are already the redaction marker.
    value_text_marked: bool,
    /// `privacy_classification` is present and already `redacted`.
    privacy_redacted: bool,
    /// Every member other than `value`, `text` and `privacy_classification` is unchanged.
    others_same: bool,
    /// Every member is one a redacted field keeps, and each is unchanged.
    field_only: bool,
    field_same: bool,
}

impl Default for Copy {
    fn default() -> Self {
        Copy {
            out: None,
            intent_here: false,
            unsafe_here: false,
            all_same: true,
            walked_same: true,
            value_text_marked: true,
            privacy_redacted: false,
            others_same: true,
            field_only: true,
            field_same: true,
        }
    }
}

impl Copy {
    fn note(&mut self, name: &str, intent: bool, kept: bool, step: &Step, is_marker: bool, is_redacted: bool) {
        if intent {
            self.intent_here = true;
            return;
        }
        if unsafe_detail_key(name) {
            self.unsafe_here = true;
        }
        self.all_same &= step.unchanged();
        self.walked_same &= kept && step.unchanged();
        match name {
            "value" | "text" => self.value_text_marked &= is_marker,
            "privacy_classification" => self.privacy_redacted = is_redacted,
            _ => self.others_same &= step.unchanged(),
        }
        if FIELD_KEYS.contains(&name) {
            self.field_same &= step.unchanged();
        } else {
            self.field_only = false;
        }
    }

    /// Whether a whole item's copy under `action` (`applyAction` on the stripped item) is
    /// omitted, and equals the item where kept.
    fn item_copy(&self, action: Action) -> (bool, bool) {
        match action {
            Action::Include | Action::WarningOnly => (false, !self.intent_here && self.all_same),
            Action::OmitField => (true, false),
            Action::RedactField => (false, !self.intent_here && self.field_only && self.field_same),
            Action::RedactValue | Action::BlockExport => (
                false,
                !self.intent_here && !self.unsafe_here && self.privacy_redacted && self.value_text_marked && self.others_same,
            ),
        }
    }
}

#[derive(Clone, Copy)]
enum Obj<'n> {
    Map(&'n Map<String, Value>),
    Source(&'n dyn SourceObject),
}

/// `raisedDecision`.
fn raised(action: Action, reason: ReasonCode, floor: Option<Floor>, omit: bool) -> (Action, ReasonCode) {
    let mut raised = (action, reason);
    if let Some(floor) = floor {
        if floor.action.rank() > raised.0.rank() {
            raised = (floor.action, floor.reason);
        }
        if omit && raised.0 != Action::BlockExport {
            raised = (Action::OmitField, floor.reason);
        }
    }
    raised
}

/// `stricterFloor`: the stricter of two floors; on a tie, the enclosing one.
fn stricter_floor(inherited: Option<Floor>, own: Option<Floor>) -> Option<Floor> {
    match (inherited, own) {
        (None, own) => own,
        (inherited, None) => inherited,
        (Some(inherited), Some(own)) => Some(if own.action.rank() > inherited.action.rank() { own } else { inherited }),
    }
}

/// A field class from a path: the last dot-separated segment up to its first bracket, else
/// `unknown` (`args.path.split(".").at(-1)?.split("[")[0] || "unknown"`).
pub(crate) fn field_class_of(path: &str) -> &str {
    let last = path.rsplit('.').next().unwrap_or("");
    let class = last.split('[').next().unwrap_or("");
    if class.is_empty() {
        "unknown"
    } else {
        class
    }
}

pub(crate) struct LeafLabels {
    pub privacy: &'static str,
    pub redistribution: &'static str,
    pub review: &'static str,
}

/// The projector's labels for a scalar at projector path `path` (`projectRouteValue`'s leaf).
pub(crate) fn leaf_labels(path: &str, unknown_value: bool, public_basis: bool, structural: Option<Structural>) -> LeafLabels {
    let lowered = path.to_lowercase().replace('-', "_");
    let unknown = unknown_value || lowered.contains("tbd");
    let segments = lowered.replace('[', ".").replace(']', "");
    let leaf_segment = segments.rsplit('.').next().unwrap_or("unknown");
    let checksum_value = leaf_segment == "value" && (lowered.contains("checksum") || lowered.contains("hash"));
    let unit_map_leaf = lowered.contains(".model_units.") || lowered.contains(".target_export_units.");
    let private_value_leaf = !checksum_value
        && !unit_map_leaf
        && PRIVATE_ROUTE_TOKENS
            .iter()
            .any(|token| leaf_segment == *token || (leaf_segment.ends_with(token) && leaf_segment[..leaf_segment.len() - token.len()].ends_with('_')));
    let safe_public_value = !private_value_leaf && exact_structural_public_path(structural, path);
    let private_value = private_value_leaf || (!safe_public_value && PRIVATE_ROUTE_TOKENS.iter().any(|token| lowered.contains(token)));
    let public = public_basis || safe_public_value;
    let (privacy, redistribution) = if unknown {
        ("unknown", "unknown")
    } else if private_value {
        ("private_project_data", "private_only")
    } else if public {
        ("public_metadata", "public_permissive")
    } else {
        ("unknown", "unknown")
    };
    let review = if unknown || (!private_value && !public) { "pending" } else { "accepted" };
    LeafLabels { privacy, redistribution, review }
}

/// `isExactStructuralPublicPath`: the path with each `[digits]` written `[]`, in the projection's
/// allowlist.
fn exact_structural_public_path(structural: Option<Structural>, path: &str) -> bool {
    let Some(structural) = structural else { return false };
    let mut normalized = String::with_capacity(path.len());
    let mut rest = path;
    while let Some(open) = rest.find('[') {
        normalized.push_str(&rest[..open]);
        let after = &rest[open + 1..];
        let digits = after.bytes().take_while(u8::is_ascii_digit).count();
        if digits > 0 && after.as_bytes().get(digits) == Some(&b']') {
            normalized.push_str("[]");
            rest = &after[digits + 1..];
        } else {
            normalized.push('[');
            rest = after;
        }
    }
    normalized.push_str(rest);
    let allowlist: &[&str] = match structural {
        Structural::Pcf => &PCF_STRUCTURAL_PUBLIC_PATHS,
        Structural::CaepipeMbf => &CAEPIPE_MBF_STRUCTURAL_PUBLIC_PATHS,
    };
    allowlist.contains(&normalized.as_str())
}

/// `structuralProjectionFor`, from the root's view.
pub(crate) fn structural_projection(root: Option<View<'_>>, route_id: &str) -> Option<Structural> {
    let root = root?;
    if route_id != "DOTH-FORMAT-003" {
        return None;
    }
    let is_list = |key: &str| matches!(root.get(key), Some(M::List | M::Val(Value::Array(_))));
    if !is_list("scope_items") || !root.get("export_profile").is_some_and(M::is_plain_object) || !is_list("conversion_witnesses") {
        return None;
    }
    let text = |key: &str| Lab::of(root.get(key));
    if text("document_kind") == Lab::Str("openpipestress.technical_preview.conservative_pcf_export_package") && text("deliverable_id") == Lab::Str("DEL-17-07") {
        return Some(Structural::Pcf);
    }
    if text("document_kind") == Lab::Str("openpipestress.technical_preview.caepipe_mbf_export_package") && text("deliverable_id") == Lab::Str("DEL-17-04") {
        return Some(Structural::CaepipeMbf);
    }
    None
}

/// A route item's controlled copy (`applyAction` on the stripped item).
fn apply_action(item: &Map<String, Value>, action: Action) -> Out {
    let stripped = match strip_intent(&Value::Object(item.clone())) {
        Value::Object(map) => map,
        _ => unreachable!(),
    };
    match action {
        Action::Include | Action::WarningOnly => Out::Val(Value::Object(stripped)),
        Action::OmitField => Out::Omit,
        _ => {
            let mut redacted: Map<String, Value> = stripped.into_iter().filter(|(key, _)| !unsafe_detail_key(key)).collect();
            if action == Action::RedactField {
                let field = ["field_id", "record_id", "field_class", "privacy_classification"]
                    .iter()
                    .filter_map(|key| redacted.get(*key).map(|value| ((*key).to_owned(), value.clone())))
                    .collect();
                return Out::Val(Value::Object(field));
            }
            for key in ["value", "text"] {
                if let Some(slot) = redacted.get_mut(key) {
                    *slot = Value::String(REDACTED_VALUE.into());
                }
            }
            redacted.insert("privacy_classification".into(), Value::String("redacted".into()));
            Out::Val(Value::Object(redacted))
        }
    }
}

/// `stripRouteIntent`: every intent member removed, at every depth.
pub(crate) fn strip_intent(value: &Value) -> Value {
    match value {
        Value::Array(items) => Value::Array(items.iter().map(strip_intent).collect()),
        Value::Object(map) => Value::Object(map.iter().filter(|(key, _)| !route_intent_key(key)).map(|(key, item)| (key.clone(), strip_intent(item))).collect()),
        scalar => scalar.clone(),
    }
}

/// `statedMember`: an object's own non-null member, else its provenance's, else its own null.
fn stated_member<'a>(view: &View<'a>, key: &str) -> Lab<'a> {
    let own = Lab::of(view.get(key));
    if !matches!(own, Lab::Absent | Lab::Null) {
        return own;
    }
    if let Some(provenance) = view.provenance() {
        if let Some(value) = provenance.get(key) {
            return Lab::of_value(Some(value));
        }
    }
    own
}

/// `statedUserReleaseLabel`.
fn stated_release_label<'a>(view: &View<'a>) -> (Lab<'a>, Lab<'a>) {
    let privacy = stated_member(view, "privacy_classification");
    let privacy = if privacy == Lab::Absent { Lab::of(view.get("privacy_class")) } else { privacy };
    (privacy, stated_member(view, "redistribution_status"))
}

/// `ownUserReleaseLabelUnbound`.
fn own_release_label_unbound(privacy: Lab<'_>, redistribution: Lab<'_>, decided: ReasonCode) -> bool {
    let privacy_stated = privacy != Lab::Absent;
    let redistribution_stated = redistribution != Lab::Absent;
    let recognized_privacy = privacy.in_set(&SAFE_PRIVACY_CLASSES) || privacy.in_set(&PRIVATE_PRIVACY_CLASSES) || privacy == Lab::Str("protected_suspected");
    let recognized_redistribution = redistribution.in_set(&PUBLIC_REDIS_STATUSES)
        || redistribution.in_set(&PRIVATE_REDIS_STATUSES)
        || matches!(redistribution, Lab::Null | Lab::Str("unknown") | Lab::Str("TBD") | Lab::Str("protected_suspected"));
    if privacy_stated && !recognized_privacy {
        return true;
    }
    if redistribution_stated && !recognized_redistribution {
        return true;
    }
    privacy_stated && redistribution_stated && decided == ReasonCode::UserReleaseValueUnbound
}

/// `nextUserReleaseLabel`.
fn next_release_label(view: &View<'_>, inherited: &ReleaseLabel) -> ReleaseLabel {
    let (privacy, redistribution) = stated_release_label(view);
    let own_review = Lab::of(view.get("review_status"));
    let provenance_review = match view.provenance() {
        Some(provenance) => provenance.get("review_status").map_or(Lab::Absent, |value| Lab::of_value(Some(value))),
        None => Lab::Absent,
    };
    let review = if !matches!(own_review, Lab::Absent | Lab::Null) && own_review != Lab::Str("unknown") {
        own_review
    } else if provenance_review != Lab::Absent {
        provenance_review
    } else {
        own_review
    };
    ReleaseLabel {
        privacy: if inherited.privacy.is("protected_suspected") || privacy == Lab::Absent { inherited.privacy.clone() } else { OLab::of(privacy) },
        redistribution: if inherited.redistribution.is("protected_suspected") || redistribution == Lab::Absent {
            inherited.redistribution.clone()
        } else {
            OLab::of(redistribution)
        },
        review: if inherited.review.is("quarantined") || inherited.review.is("rejected") || review == Lab::Absent {
            inherited.review.clone()
        } else {
            OLab::of(review)
        },
    }
}


/// The order of reserved names: by their paths as JavaScript sorts strings, then, for one path
/// that names two nodes, by their locations (`member_path::location_order`).
pub(crate) fn reserved_order(a: &(String, Vec<Segment>), b: &(String, Vec<Segment>)) -> std::cmp::Ordering {
    utf16_cmp(&a.0, &b.0).then_with(|| crate::member_path::location_order(&a.1, &b.1))
}

/// Every reserved name, in [`reserved_order`].
pub(crate) fn sorted_reserved(mut paths: Vec<(String, Vec<Segment>)>) -> Vec<(String, Vec<Segment>)> {
    paths.sort_by(reserved_order);
    paths
}
