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
//! and the statements' are interleaved, and members are visited in the content's order, which for
//! a decoded value is serde_json's sorted order and for a source is canonical order). Nothing
//! held grows with the content beyond the current path and what the caller keeps of the records.

use open_pipe_stress_export_decision::{ExportContext, Member, Peek, ReasonCode, SourceList, SourceObject, MAX_SOURCE_NESTING};
use serde_json::{Map, Value};
use std::collections::BTreeMap;

use crate::classify::*;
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
    pub members: &'r [&'r str],
    pub tally: Tally,
    pub collector: Collector,
    pub reserved: Vec<String>,
    pub intent_removed: bool,
}

impl<'r> Engine<'r> {
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn new(mode: Mode, route_id: &'r str, context: ExportContext, local_intent: bool, release_intent: bool, materialize: bool, root: &str, members: &'r [&'r str], collector: Collector) -> Self {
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
            members,
            tally: Tally::default(),
            collector,
            reserved: Vec::new(),
            intent_removed: false,
        }
    }

    pub(crate) fn member_at(&self, raw: &str) -> Option<usize> {
        self.members.iter().position(|member| *member == raw)
    }

    fn stop(&self) -> Stop {
        Stop { path: self.path.clone() }
    }

    #[allow(clippy::too_many_arguments)]
    pub(crate) fn record(&mut self, field_class: &str, privacy: &str, redistribution: &str, review: &str, action: Action, reason: ReasonCode, metadata_present: bool, member: Option<usize>) {
        self.tally.add(action, reason, 1);
        self.collector.take(
            &RecIn { path: &self.path, field_class, privacy, redistribution, review, context: self.context, action, reason, metadata_present },
            member,
        );
    }

    /// The root's walk state.
    pub(crate) fn root_walk(&self) -> W {
        W { basis: false, floor: None, omit: false, member: self.member_at(&self.raw) }
    }

    pub(crate) fn visit(&mut self, node: Node<'_>, whole: bool, read: ReadSet, walk: Option<W>) -> Result<Out, Stop> {
        match node {
            Node::Value(Value::Object(map)) => self.visit_object(Obj::Map(map), whole, read, walk),
            Node::Value(Value::Array(items)) => {
                let mut out = Vec::new();
                for (index, item) in items.iter().enumerate() {
                    if let Some(child) = self.element(index, Node::Value(item), whole, walk)? {
                        out.push(child);
                    }
                }
                Ok(self.wrap(walk, Out::Val(Value::Array(out))))
            }
            Node::Value(scalar) => Ok(match walk {
                Some(w) => {
                    let out = self.leaf(scalar, w);
                    self.wrap(walk, out)
                }
                None => Out::Skip,
            }),
            Node::Object(source) => {
                self.enter()?;
                let out = self.visit_object(Obj::Source(source), whole, read, walk);
                self.depth -= 1;
                out
            }
            Node::List(source) => {
                self.enter()?;
                let mut index = 0usize;
                let mut failure: Option<Stop> = None;
                let walked = source.walk(&mut |entry| match self.element(index, entry.into(), whole, walk) {
                    Ok(_) => {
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
                Ok(Out::Skip)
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
    fn element(&mut self, index: usize, node: Node<'_>, whole: bool, walk: Option<W>) -> Result<Option<Value>, Stop> {
        let (path, raw) = (self.path.len(), self.raw.len());
        let segment = format!("[{index}]");
        self.path.push_str(&segment);
        self.raw.push_str(&segment);
        let child = walk.map(|w| W { basis: false, member: w.member.or_else(|| self.member_at(&self.raw)), ..w });
        let out = self.visit(node, whole, ReadSet::default(), child);
        self.path.truncate(path);
        self.raw.truncate(raw);
        Ok(match out? {
            Out::Val(value) => Some(value),
            _ => None,
        })
    }

    /// `walk`'s wrapper: beneath a redacting floor the whole node is replaced once its decisions
    /// are taken.
    fn wrap(&self, walk: Option<W>, out: Out) -> Out {
        match (walk, &out) {
            (Some(W { floor: Some(floor), .. }), Out::Val(_)) if floor.action.rank() >= Action::RedactValue.rank() => {
                Out::Val(Value::String(REDACTED_VALUE.into()))
            }
            _ => out,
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

    fn leaf(&mut self, value: &Value, w: W) -> Out {
        let unknown_value = value.is_null() || value.as_str() == Some("TBD");
        let action = self.leaf_decision(unknown_value, w);
        if !self.materialize {
            return Out::Skip;
        }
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
    }

    fn peek_all(&self, source: &dyn SourceObject) -> Result<(BTreeMap<String, Pk>, Vec<String>), Stop> {
        let names = source.member_names();
        let mut peeks = BTreeMap::new();
        for name in &names {
            let peeked = match source.peek(name).ok_or_else(|| self.stop())? {
                Peek::Value(value) => Pk::Val(value.into_owned()),
                Peek::Object => Pk::Obj,
                Peek::List => Pk::List,
            };
            if peeks.insert(name.clone(), peeked).is_some() {
                return Err(self.stop());
            }
        }
        if matches!(peeks.get("provenance"), Some(Pk::Obj | Pk::List)) {
            return Err(self.stop());
        }
        let mut order = names;
        order.sort_by(|a, b| utf16_cmp(a, b));
        Ok((peeks, order))
    }

    fn visit_object(&mut self, object: Obj<'_>, whole: bool, read: ReadSet, walk: Option<W>) -> Result<Out, Stop> {
        let held = match object {
            Obj::Map(_) => None,
            Obj::Source(source) => Some(self.peek_all(source)?),
        };
        let view = match (object, &held) {
            (Obj::Map(map), _) => View::map(map),
            (Obj::Source(_), Some((peeks, _))) => View::Peeks { peeks, strip: false },
            (Obj::Source(_), None) => unreachable!(),
        };
        let stripped = view.stripped();

        // The walk: the projector's reading of the stripped node, and its decision.
        let mut role = Role::None;
        let mut item_out = Out::Skip;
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
        let mut out = if self.materialize && matches!(role, Role::Projected { .. } | Role::ValueRecord { .. }) {
            Some(Map::new())
        } else {
            None
        };
        let frame = Frame { members_whole, role, provenance_read };
        match object {
            Obj::Map(map) => {
                for (name, child) in map {
                    self.member(name, Node::Value(child), &frame, &mut out)?;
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
                    let result = if paired { self.member(name, member.into(), &frame, &mut out) } else { Err(self.member_stop(name)) };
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

        let out = match role {
            Role::None => Out::Skip,
            Role::RouteItem | Role::BlockedValueRecord => item_out,
            Role::Projected { .. } | Role::ValueRecord { .. } => out.map_or(Out::Skip, |map| Out::Val(Value::Object(map))),
        };
        Ok(self.wrap(walk, out))
    }

    fn member_stop(&self, name: &str) -> Stop {
        Stop { path: format!("{}.{}", self.path, name) }
    }

    fn member(&mut self, name: &str, child: Node<'_>, frame: &Frame, out: &mut Option<Map<String, Value>>) -> Result<(), Stop> {
        let intent = route_intent_key(name);
        if intent {
            self.intent_removed = true;
        }
        if reserved_name(name) {
            self.reserved.push(format!("{}.{}", self.raw, name));
        }
        let (path, raw) = (self.path.len(), self.raw.len());
        self.path.push('.');
        if !frame.members_whole {
            self.path.push_str(ROUTE_KEY_PREFIX);
        }
        self.path.push_str(name);
        self.raw.push('.');
        self.raw.push_str(name);
        let read = if name == "provenance" { frame.provenance_read } else { ReadSet::default() };
        let (walk, kept) = match frame.role {
            Role::Projected { basis, w } if !intent => {
                (Some(W { basis, member: w.member.or_else(|| self.member_at(&self.raw)), ..w }), true)
            }
            Role::ValueRecord { basis, w, item, redacts } if !intent => {
                let own_omit = redacts && unsafe_detail_key(name);
                let raise = own_omit || name == "value" || name == "text" || (redacts && name == "privacy_classification");
                let floor = stricter_floor(w.floor, raise.then_some(item));
                let omit = own_omit || w.omit;
                (Some(W { basis, floor, omit, member: w.member.or_else(|| self.member_at(&self.raw)) }), !omit)
            }
            _ => (None, false),
        };
        let result = self.visit(child, frame.members_whole, read, walk);
        self.path.truncate(path);
        self.raw.truncate(raw);
        if let (Out::Val(value), Some(map), true) = (result?, out.as_mut(), kept) {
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
        let result = self.screen(node, label);
        self.path.truncate(path);
        self.raw.truncate(raw);
        result
    }

    fn release_member(&self) -> Option<usize> {
        let raw = self.raw.as_str();
        self.members.iter().position(|member| {
            raw == *member || (raw.starts_with(member) && matches!(raw.as_bytes().get(member.len()), Some(b'.' | b'[')))
        })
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
                for (name, child) in map {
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
        let result = self.screen(child, label);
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

/// Every reserved-name path, sorted as JavaScript sorts strings.
pub(crate) fn sorted_reserved(mut paths: Vec<String>) -> Vec<String> {
    paths.sort_by(|a, b| utf16_cmp(a, b));
    paths
}

