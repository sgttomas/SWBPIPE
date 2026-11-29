//! The decision for one item (TypeScript `classify`, `actionFor`, `boundaryActionFor`,
//! `contextActionFor`, `userReleasedAction`) and the reading of an object's members that it rests
//! on, over a decoded object or over what a content source peeks.

use std::collections::BTreeMap;

use open_pipe_stress_export_decision::{ExportContext, ReasonCode};
use serde_json::{Map, Value};

use crate::vocab::*;

/// A member as an object view answers for it: a value it holds, or an object or a list a source
/// gives only by walk.
#[derive(Clone, Copy, Debug)]
pub(crate) enum M<'a> {
    Val(&'a Value),
    Obj,
    List,
}

impl<'a> M<'a> {
    pub(crate) fn is_scalar(self) -> bool {
        matches!(self, M::Val(value) if !value.is_object() && !value.is_array())
    }

    /// `isPlainObject`'s object, where the view holds it as a value.
    pub(crate) fn object(self) -> Option<&'a Map<String, Value>> {
        match self {
            M::Val(Value::Object(map)) => Some(map),
            _ => None,
        }
    }

    pub(crate) fn is_plain_object(self) -> bool {
        matches!(self, M::Obj | M::Val(Value::Object(_)))
    }
}

/// A member a source peeked, held for the length of the object's visit.
#[derive(Debug, Clone)]
pub(crate) enum Pk {
    Val(Value),
    Obj,
    List,
}

/// An object as the rule reads it: its members by name and its member names. `strip` hides the
/// route's payload intent members (`stripRouteIntent`), so the route projector's tests read the
/// object as the TypeScript reads its stripped copy.
#[derive(Clone, Copy)]
pub(crate) enum View<'a> {
    Map { map: &'a Map<String, Value>, strip: bool },
    Peeks { peeks: &'a BTreeMap<String, Pk>, strip: bool },
}

impl<'a> View<'a> {
    pub(crate) fn map(map: &'a Map<String, Value>) -> Self {
        View::Map { map, strip: false }
    }

    pub(crate) fn stripped(self) -> Self {
        match self {
            View::Map { map, .. } => View::Map { map, strip: true },
            View::Peeks { peeks, .. } => View::Peeks { peeks, strip: true },
        }
    }

    fn strip(&self) -> bool {
        match self {
            View::Map { strip, .. } | View::Peeks { strip, .. } => *strip,
        }
    }

    pub(crate) fn get(&self, key: &str) -> Option<M<'a>> {
        if self.strip() && route_intent_key(key) {
            return None;
        }
        match *self {
            View::Map { map, .. } => map.get(key).map(M::Val),
            View::Peeks { peeks, .. } => peeks.get(key).map(|peek| match peek {
                Pk::Val(value) => M::Val(value),
                Pk::Obj => M::Obj,
                Pk::List => M::List,
            }),
        }
    }

    pub(crate) fn has(&self, key: &str) -> bool {
        self.get(key).is_some()
    }

    pub(crate) fn any_key(&self, mut test: impl FnMut(&str) -> bool) -> bool {
        let strip = self.strip();
        let mut keep = |key: &str| !(strip && route_intent_key(key)) && test(key);
        match *self {
            View::Map { map, .. } => map.keys().any(|key| keep(key)),
            View::Peeks { peeks, .. } => peeks.keys().any(|key| keep(key)),
        }
    }

    /// The view's `provenance` member where it is a plain object held as a value.
    pub(crate) fn provenance(&self) -> Option<&'a Map<String, Value>> {
        self.get("provenance").and_then(M::object)
    }
}

/// A label as the rule compares it: absent, null, a string, or any other value (which matches no
/// class and is not unknown).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Lab<'a> {
    Absent,
    Null,
    Str(&'a str),
    Other,
}

impl<'a> Lab<'a> {
    pub(crate) fn of(member: Option<M<'a>>) -> Self {
        match member {
            None => Lab::Absent,
            Some(M::Val(Value::Null)) => Lab::Null,
            Some(M::Val(Value::String(text))) => Lab::Str(text),
            Some(_) => Lab::Other,
        }
    }

    pub(crate) fn of_value(value: Option<&'a Value>) -> Self {
        Lab::of(value.map(M::Val))
    }

    fn is(self, text: &str) -> bool {
        self == Lab::Str(text)
    }

    pub(crate) fn in_set(self, set: &[&str]) -> bool {
        matches!(self, Lab::Str(text) if set.contains(&text))
    }

    fn absent_or_null(self) -> bool {
        matches!(self, Lab::Absent | Lab::Null)
    }

    /// In `UNKNOWN_PRIVACY_CLASSES` / `UNKNOWN_REDIS_STATUSES`: `unknown`, `TBD`, null or absent.
    fn unknown(self) -> bool {
        matches!(self, Lab::Absent | Lab::Null | Lab::Str("unknown") | Lab::Str("TBD"))
    }

    /// `stringOrUnknown`.
    pub(crate) fn string_or_unknown(self) -> &'a str {
        match self {
            Lab::Str(text) if !text.is_empty() => text,
            _ => "unknown",
        }
    }

    /// `reviewLabel`: a review status that is not a string (nor null) reads as `unknown`.
    pub(crate) fn review(self) -> Self {
        match self {
            Lab::Other => Lab::Str("unknown"),
            other => other,
        }
    }

    /// `?? "unknown"`.
    pub(crate) fn or_unknown(self) -> Self {
        if self.absent_or_null() {
            Lab::Str("unknown")
        } else {
            self
        }
    }
}

/// A blocking flag (`blockingFlag`): set by `true`, a non-zero number or a recognized string;
/// null, absent, false, an object or a list are not set.
pub(crate) fn blocking_flag(member: Option<M<'_>>) -> bool {
    match member {
        Some(M::Val(Value::Bool(set))) => *set,
        Some(M::Val(Value::String(text))) => recognized_flag(text, &BLOCKING_FLAG_TRIM),
        Some(M::Val(Value::Number(number))) => number.as_f64().map_or(true, |n| n != 0.0),
        _ => false,
    }
}

/// An intent flag (`intentFlag`): set only by `true` or a recognized string.
pub(crate) fn intent_flag(value: &Value) -> bool {
    match value {
        Value::Bool(set) => *set,
        Value::String(text) => recognized_flag(text, &INTENT_FLAG_TRIM),
        _ => false,
    }
}

/// `professionalClaim`: blocks unless absent, null or `false`.
pub(crate) fn professional_claim(member: Option<M<'_>>) -> bool {
    !matches!(member, None | Some(M::Val(Value::Null)) | Some(M::Val(Value::Bool(false))))
}

/// `hasExplicitMetadata`.
pub(crate) fn has_explicit_metadata(view: &View<'_>) -> bool {
    view.any_key(|key| REDACTION_METADATA_KEYS.contains(&key))
        || STORAGE_PRIVACY_METADATA_KEYS
            .iter()
            .any(|key| view.get(key).is_some_and(|member| matches!(member, M::Val(value) if !value.is_object() && !value.is_array())))
}

/// `carriesProtoMember`: an own `__proto__` member on the object or its provenance object.
pub(crate) fn carries_proto_member(view: &View<'_>) -> bool {
    view.has("__proto__") || view.provenance().is_some_and(|provenance| provenance.contains_key("__proto__"))
}

/// `hasScalarValue`.
pub(crate) fn has_scalar_value(view: &View<'_>) -> bool {
    view.get("value").is_some_and(M::is_scalar)
}

/// `hasContractLabel`.
pub(crate) fn has_contract_label(view: &View<'_>) -> bool {
    const LABELS: [&str; 3] = ["privacy_classification", "redistribution_status", "review_status"];
    let scalar = |member: Option<M<'_>>| member.is_some_and(M::is_scalar);
    LABELS.iter().any(|key| scalar(view.get(key)))
        || view
            .provenance()
            .is_some_and(|provenance| LABELS.iter().any(|key| scalar(provenance.get(*key).map(M::Val))))
}

/// `isRouteItem`: a record the projector keeps whole for the walk to decide as one item.
pub(crate) fn is_route_item(view: &View<'_>) -> bool {
    has_scalar_value(view) && has_contract_label(view)
}

/// The record's own direct public basis (`projectRecordMembers`'s `boundedPublicBasis`).
pub(crate) fn bounded_public_basis(view: &View<'_>) -> bool {
    let privacy = if view.has("privacy_classification") {
        Lab::of(view.get("privacy_classification"))
    } else {
        Lab::of(view.get("classification"))
    };
    !carries_proto_member(view)
        && privacy.in_set(&SAFE_PRIVACY_CLASSES)
        && Lab::of(view.get("redistribution_status")).in_set(&PUBLIC_REDIS_STATUSES)
}

/// The labels of a `provenance` object that an item's classification took as the item's own.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct ReadSet {
    pub privacy: bool,
    pub redistribution: bool,
    pub review: bool,
}

/// What `actionFor` reads.
#[derive(Clone, Copy)]
pub(crate) struct Inputs<'a> {
    pub privacy: Lab<'a>,
    pub redistribution: Lab<'a>,
    pub review: Lab<'a>,
    pub metadata_present: bool,
    pub context: ExportContext,
    pub local_intent: bool,
    pub release_intent: bool,
    pub claim: bool,
    pub payload: bool,
    pub secret: bool,
    pub cloud: bool,
    pub sql: bool,
    pub bypass: bool,
    pub concrete_path: bool,
    pub public_basis_barred: bool,
}

impl<'a> Inputs<'a> {
    /// A labelled leaf's inputs: labels only, metadata present, no flag.
    pub(crate) fn labels(privacy: Lab<'a>, redistribution: Lab<'a>, review: Lab<'a>, context: ExportContext, local_intent: bool, release_intent: bool) -> Self {
        Inputs {
            privacy,
            redistribution,
            review,
            metadata_present: true,
            context,
            local_intent,
            release_intent,
            claim: false,
            payload: false,
            secret: false,
            cloud: false,
            sql: false,
            bypass: false,
            concrete_path: false,
            public_basis_barred: false,
        }
    }
}

/// `boundaryActionFor`: the blocks that come first in every context.
pub(crate) fn boundary_action(inputs: &Inputs<'_>) -> Option<ReasonCode> {
    if inputs.claim {
        Some(ReasonCode::ProfessionalBoundaryBlocked)
    } else if inputs.cloud {
        Some(ReasonCode::CloudOrNetworkReferenceBlocked)
    } else if inputs.sql {
        Some(ReasonCode::DirectSqlAccessBlocked)
    } else if inputs.bypass {
        Some(ReasonCode::StorageBypassBlocked)
    } else if inputs.secret {
        Some(ReasonCode::SecretMaterialBlocked)
    } else if inputs.payload {
        Some(ReasonCode::PayloadMetadataOnlyRequired)
    } else if inputs.privacy.is("protected_suspected") || inputs.redistribution.is("protected_suspected") {
        Some(ReasonCode::ProtectedContentBlocked)
    } else if inputs.review.is("quarantined") || inputs.review.is("rejected") {
        Some(ReasonCode::ProtectedContentBlocked)
    } else {
        None
    }
}

fn unknown_action(context: ExportContext) -> Action {
    if context == ExportContext::LocalPrivate {
        Action::WarningOnly
    } else {
        Action::RedactValue
    }
}

fn safe_public_reason(privacy: Lab<'_>, redistribution: Lab<'_>) -> Option<ReasonCode> {
    if privacy.in_set(&SAFE_PRIVACY_CLASSES) && redistribution.in_set(&PUBLIC_REDIS_STATUSES) {
        Some(if privacy.is("invented_public_example") {
            ReasonCode::SafeInventedPublicExample
        } else {
            ReasonCode::SafePublicMetadata
        })
    } else {
        None
    }
}

/// `contextActionFor`.
fn context_action(inputs: &Inputs<'_>) -> (Action, ReasonCode) {
    if inputs.context == ExportContext::UserReleasedReport {
        // `userReleasedAction`.
        if inputs.privacy.in_set(&NON_PROJECT_PRIVATE_CLASSES) {
            return (Action::RedactValue, ReasonCode::PrivateDataRedacted);
        }
        if inputs.privacy.is("private_project_data") {
            return if inputs.release_intent {
                (Action::WarningOnly, ReasonCode::UserReleasedProjectData)
            } else {
                (Action::BlockExport, ReasonCode::UserReleaseIntentRequired)
            };
        }
        if let Some(reason) = safe_public_reason(inputs.privacy, inputs.redistribution) {
            return (Action::Include, reason);
        }
        return (Action::BlockExport, ReasonCode::UserReleaseValueUnbound);
    }
    if !inputs.metadata_present {
        return (unknown_action(inputs.context), ReasonCode::MissingMetadataRedacted);
    }
    if inputs.redistribution.unknown() {
        return (unknown_action(inputs.context), ReasonCode::RedistributionStatusUnknown);
    }
    if inputs.privacy.unknown() {
        return (unknown_action(inputs.context), ReasonCode::UnknownProvenanceWarning);
    }
    if let Some(reason) = safe_public_reason(inputs.privacy, inputs.redistribution) {
        return (Action::Include, reason);
    }
    if inputs.privacy.in_set(&PRIVATE_PRIVACY_CLASSES) || inputs.redistribution.in_set(&PRIVATE_REDIS_STATUSES) {
        if inputs.context == ExportContext::LocalPrivate {
            return if inputs.local_intent {
                (Action::WarningOnly, ReasonCode::PrivateLocalAllowedWithWarning)
            } else {
                (Action::BlockExport, ReasonCode::LocalPrivateIntentRequired)
            };
        }
        return (Action::RedactValue, ReasonCode::PrivateDataRedacted);
    }
    (unknown_action(inputs.context), ReasonCode::UnknownProvenanceWarning)
}

/// `actionFor`: the action, its reason, and whether a marker or a disposition decided it.
pub(crate) fn action_for(inputs: &Inputs<'_>) -> (Action, ReasonCode, bool) {
    if let Some(reason) = boundary_action(inputs) {
        return (Action::BlockExport, reason, true);
    }
    let (action, reason) = context_action(inputs);
    if inputs.concrete_path && action != Action::BlockExport {
        return (Action::RedactValue, ReasonCode::ConcretePathRedacted, true);
    }
    if inputs.public_basis_barred && action == Action::Include {
        return if inputs.context == ExportContext::UserReleasedReport {
            (Action::BlockExport, ReasonCode::UserReleaseValueUnbound, false)
        } else {
            (unknown_action(inputs.context), ReasonCode::UnknownProvenanceWarning, false)
        };
    }
    (action, reason, inputs.concrete_path)
}

/// One item's decision, before it is given a path.
#[derive(Clone, Debug)]
pub(crate) struct Classified<'a> {
    pub action: Action,
    pub reason: ReasonCode,
    pub boundary: bool,
    pub metadata_present: bool,
    pub field_class: &'a str,
    pub privacy: &'a str,
    pub redistribution: &'a str,
    pub review: &'a str,
    pub read: ReadSet,
}

/// What `classify` reads of an item, read from a view.
#[derive(Clone, Copy)]
pub(crate) struct Facts<'a> {
    pub metadata_present: bool,
    pub field_class: Lab<'a>,
    pub privacy: Lab<'a>,
    pub redistribution: Lab<'a>,
    pub review: Lab<'a>,
    pub provenance: Option<&'a Map<String, Value>>,
    pub item_intent: Option<bool>,
    pub claim: bool,
    pub payload: bool,
    pub secret: bool,
    pub cloud: bool,
    pub sql: bool,
    pub bypass: bool,
    pub concrete_path: bool,
    pub proto: bool,
}

/// `itemIntent`. On a stripped view the route removed every intent member, the export policy's
/// included, so it is always absent there.
fn item_intent(view: &View<'_>) -> Option<bool> {
    for key in ROUTE_INTENT_KEYS {
        if let Some(member) = view.get(key) {
            return Some(matches!(member, M::Val(value) if intent_flag(value)));
        }
    }
    if let View::Map { strip: true, .. } | View::Peeks { strip: true, .. } = view {
        return None;
    }
    if let Some(policy) = view.get("export_policy").and_then(M::object) {
        for key in ROUTE_INTENT_KEYS {
            if let Some(value) = policy.get(key) {
                return Some(intent_flag(value));
            }
        }
    }
    None
}

pub(crate) fn facts<'a>(view: &View<'a>) -> Facts<'a> {
    let any = |set: &[&str]| view.any_key(|key| set.contains(&key));
    Facts {
        metadata_present: has_explicit_metadata(view) || view.any_key(unsafe_detail_key),
        field_class: Lab::of(view.get("field_class")),
        privacy: Lab::of(view.get("privacy_classification")),
        redistribution: Lab::of(view.get("redistribution_status")),
        review: Lab::of(view.get("review_status")).review().or_unknown(),
        provenance: view.provenance(),
        item_intent: item_intent(view),
        claim: professional_claim(view.get("professional_claim")),
        payload: blocking_flag(view.get("contains_payload")) || blocking_flag(view.get("payload_present")) || any(&PAYLOAD_DETAIL_KEYS),
        secret: blocking_flag(view.get("secret_material_present")) || any(&SECRET_MATERIAL_KEYS),
        cloud: blocking_flag(view.get("cloud_or_network_reference")) || any(&CLOUD_NETWORK_DETAIL_KEYS),
        sql: blocking_flag(view.get("direct_sql_access")) || any(&DIRECT_SQL_DETAIL_KEYS),
        bypass: STORAGE_BYPASS_KEYS.iter().any(|key| blocking_flag(view.get(key))),
        concrete_path: blocking_flag(view.get("concrete_path_present")) || any(&CONCRETE_PATH_DETAIL_KEYS),
        proto: carries_proto_member(view),
    }
}

/// `classify`: one item's decision in `context`. Payload-carried intent is not read in the
/// user-released context; only the wrapper's release intent decides there.
pub(crate) fn classify<'a>(facts: &Facts<'a>, context: ExportContext, local_intent: bool, release_intent: bool) -> Classified<'a> {
    let intent = if context == ExportContext::UserReleasedReport {
        false
    } else {
        match facts.item_intent {
            Some(false) => false,
            Some(true) => true,
            None => local_intent,
        }
    };
    let mut privacy = facts.privacy;
    let mut redistribution = facts.redistribution;
    let mut review = facts.review;
    let mut read = ReadSet::default();
    if let Some(provenance) = facts.provenance {
        if privacy.absent_or_null() {
            privacy = Lab::of_value(provenance.get("privacy_classification"));
            read.privacy = true;
        }
        if redistribution.absent_or_null() {
            redistribution = Lab::of_value(provenance.get("redistribution_status"));
            read.redistribution = true;
        }
        if review.is("unknown") {
            review = Lab::of_value(provenance.get("review_status")).review().or_unknown();
            read.review = true;
        }
    }
    let (action, reason, boundary) = action_for(&Inputs {
        privacy,
        redistribution,
        review,
        metadata_present: facts.metadata_present,
        context,
        local_intent: intent,
        release_intent,
        claim: facts.claim,
        payload: facts.payload,
        secret: facts.secret,
        cloud: facts.cloud,
        sql: facts.sql,
        bypass: facts.bypass,
        concrete_path: facts.concrete_path,
        public_basis_barred: facts.proto,
    });
    let field_class = match facts.field_class {
        Lab::Absent | Lab::Null => "unknown",
        other => other.string_or_unknown(),
    };
    Classified {
        action,
        reason,
        boundary,
        metadata_present: facts.metadata_present,
        field_class,
        privacy: privacy.string_or_unknown(),
        redistribution: redistribution.string_or_unknown(),
        review: review.string_or_unknown(),
        read,
    }
}

/// `statementReason`: the first of decision-order steps 1-8 that an object's own members state,
/// read as the classifier reads them; no member name decides. `read` names the provenance labels
/// its item's classification already took as its own.
pub(crate) fn statement_reason(view: &View<'_>, read: ReadSet) -> Option<ReasonCode> {
    let label = |key: &str, skip: bool| if skip { Lab::Absent } else { Lab::of(view.get(key)) };
    boundary_action(&Inputs {
        privacy: label("privacy_classification", read.privacy),
        redistribution: label("redistribution_status", read.redistribution),
        review: label("review_status", read.review).review(),
        metadata_present: true,
        context: ExportContext::PublicReport,
        local_intent: false,
        release_intent: false,
        claim: professional_claim(view.get("professional_claim")),
        payload: blocking_flag(view.get("contains_payload")) || blocking_flag(view.get("payload_present")),
        secret: blocking_flag(view.get("secret_material_present")),
        cloud: blocking_flag(view.get("cloud_or_network_reference")),
        sql: blocking_flag(view.get("direct_sql_access")),
        bypass: STORAGE_BYPASS_KEYS.iter().any(|key| blocking_flag(view.get(key))),
        concrete_path: false,
        public_basis_barred: false,
    })
}
