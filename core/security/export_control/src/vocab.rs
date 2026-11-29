//! The contract's vocabulary as the rule reads it: the actions, the member-name sets, the label
//! sets, the flag strings and the texts of a finding. Each set is the TypeScript control's
//! (`apps/desktop/src/features/redaction-controls/redactionExportControls.ts`), named after it.

use std::fmt;

use open_pipe_stress_export_decision::{FindingClass, ReasonCode};
use serde::{Serialize, Serializer};

/// What a redacted value is replaced by (`REDACTED_VALUE`).
pub const REDACTED_VALUE: &str = "[REDACTED]";

/// The route projector's member-name prefix (`ROUTE_KEY_PREFIX`). A decision's path carries it on
/// every member of a record the projector does not keep whole, exactly as the TypeScript writes it.
pub const ROUTE_KEY_PREFIX: &str = "__route_key__";

/// An action. In strictness `include` < `warning_only` < `redact_value` = `redact_field` <
/// `omit_field` < `block_export` (`ACTION_RANK`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Action {
    Include,
    WarningOnly,
    RedactValue,
    RedactField,
    OmitField,
    BlockExport,
}

impl Action {
    pub const ALL: [Action; 6] = [
        Action::Include,
        Action::WarningOnly,
        Action::RedactValue,
        Action::RedactField,
        Action::OmitField,
        Action::BlockExport,
    ];

    pub fn as_str(self) -> &'static str {
        match self {
            Action::Include => "include",
            Action::WarningOnly => "warning_only",
            Action::RedactValue => "redact_value",
            Action::RedactField => "redact_field",
            Action::OmitField => "omit_field",
            Action::BlockExport => "block_export",
        }
    }

    pub fn from_name(name: &str) -> Option<Action> {
        Action::ALL.iter().copied().find(|action| action.as_str() == name)
    }

    /// `ACTION_RANK`.
    pub(crate) fn rank(self) -> u8 {
        match self {
            Action::Include => 0,
            Action::WarningOnly => 1,
            Action::RedactValue | Action::RedactField => 2,
            Action::OmitField => 3,
            Action::BlockExport => 4,
        }
    }

    /// Whether the action changes or withholds what is exported: a redaction, an omission or a
    /// block. A lossless route is withheld whole when any decision is destructive.
    pub fn is_destructive(self) -> bool {
        matches!(self, Action::RedactValue | Action::RedactField | Action::OmitField | Action::BlockExport)
    }

    pub(crate) fn index(self) -> usize {
        self as usize
    }
}

impl fmt::Display for Action {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(self.as_str())
    }
}

impl Serialize for Action {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.serialize_str(self.as_str())
    }
}

/// A finding's severity: `BLOCKING` for a block, `WARNING` for every other decision that is not
/// an inclusion.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Severity {
    Warning,
    Blocking,
}

impl Severity {
    pub fn as_str(self) -> &'static str {
        match self {
            Severity::Warning => "WARNING",
            Severity::Blocking => "BLOCKING",
        }
    }
}

impl Serialize for Severity {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.serialize_str(self.as_str())
    }
}

/// `FINDING_CLASS_BY_REASON`. The two inclusion reasons have no finding; they are given
/// `SAFE_METADATA`, which no finding carries.
pub fn finding_class(reason: ReasonCode) -> FindingClass {
    use FindingClass as C;
    use ReasonCode as R;
    match reason {
        R::SafePublicMetadata | R::SafeInventedPublicExample => C::SafeMetadata,
        R::PrivateDataRedacted
        | R::PrivateLocalAllowedWithWarning
        | R::LocalPrivateIntentRequired
        | R::SecretMaterialBlocked
        | R::UserReleasedProjectData
        | R::UserReleaseIntentRequired => C::PrivateDataWarning,
        R::UnknownProvenanceWarning
        | R::RedistributionStatusUnknown
        | R::MissingMetadataRedacted
        | R::UserReleaseValueUnbound => C::ProvenanceWarning,
        R::ProtectedContentBlocked => C::IpBoundaryWarning,
        R::ProfessionalBoundaryBlocked => C::ProfessionalBoundaryWarning,
        R::PayloadMetadataOnlyRequired
        | R::CloudOrNetworkReferenceBlocked
        | R::DirectSqlAccessBlocked
        | R::StorageBypassBlocked
        | R::ConcretePathRedacted
        | R::ExportInputNotPlainData
        | R::ExportInputReservedName => C::StorageBoundaryWarning,
    }
}

/// `FINDING_MESSAGE_BY_REASON`, else `FINDING_MESSAGE_BY_ACTION`.
pub fn finding_message(action: Action, reason: ReasonCode) -> &'static str {
    match reason {
        ReasonCode::UserReleasedProjectData => {
            return "Export retained the user's own project data in this report under the user's release of their project data, with a warning."
        }
        ReasonCode::UserReleaseIntentRequired => {
            return "Export is blocked: this report carries the user's project data and no user release of that data was selected for it."
        }
        ReasonCode::UserReleaseValueUnbound => {
            return "Export is blocked: a user-released report includes only values whose privacy and redistribution metadata it recognizes."
        }
        ReasonCode::ExportInputNotPlainData => {
            return "Export is blocked: its input is not plain JSON data, so no part of it is read or exported."
        }
        ReasonCode::ExportInputReservedName => {
            return "Export is blocked: its input carries a member named like the route exporter's internal names, so it is not interpreted."
        }
        _ => {}
    }
    match action {
        Action::Include => "",
        Action::WarningOnly => "Export retained the value only in a local/private context with an explicit warning.",
        Action::RedactValue => "Export value was replaced because metadata does not support public/shared release.",
        Action::RedactField => "Export field was redacted because metadata does not support release.",
        Action::OmitField => "Export field was omitted because metadata does not support release.",
        Action::BlockExport => "Export is blocked until the metadata or boundary issue is resolved.",
    }
}

/// `FINDING_REMEDIATION`.
pub const FINDING_REMEDIATION: &str =
    "Record explicit privacy, provenance, redistribution, review, and user-intent metadata before export.";

pub(crate) const SAFE_PRIVACY_CLASSES: [&str; 3] = ["public", "public_metadata", "invented_public_example"];
pub(crate) const NON_PROJECT_PRIVATE_CLASSES: [&str; 7] = [
    "private_material_data",
    "private_component_data",
    "private_rule_pack_data",
    "owner_standard_data",
    "company_design_basis_data",
    "path_data",
    "secret_like_data",
];
pub(crate) const PRIVATE_PRIVACY_CLASSES: [&str; 8] = [
    "private_project_data",
    "private_material_data",
    "private_component_data",
    "private_rule_pack_data",
    "owner_standard_data",
    "company_design_basis_data",
    "path_data",
    "secret_like_data",
];
pub(crate) const PUBLIC_REDIS_STATUSES: [&str; 2] = ["public_permissive", "invented_non_engineering_example"];
pub(crate) const PRIVATE_REDIS_STATUSES: [&str; 1] = ["private_only"];

pub(crate) const REDACTION_METADATA_KEYS: [&str; 7] = [
    "field_class",
    "privacy_classification",
    "redistribution_status",
    "review_status",
    "provenance",
    "export_policy",
    "professional_claim",
];
pub(crate) const STORAGE_PRIVACY_METADATA_KEYS: [&str; 16] = [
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
];
pub(crate) const PAYLOAD_DETAIL_KEYS: [&str; 12] = [
    "payload",
    "content",
    "contents",
    "raw_value",
    "project_payload",
    "rule_payload",
    "material_values",
    "component_values",
    "report_payload",
    "diagnostic_payload",
    "cache_payload",
    "sqlite_payload",
];
pub(crate) const SECRET_MATERIAL_KEYS: [&str; 10] = [
    "secret",
    "secret_value",
    "credential",
    "credential_value",
    "token",
    "password",
    "api_key",
    "access_key",
    "authorization_header",
    "private_key",
];
pub(crate) const CONCRETE_PATH_DETAIL_KEYS: [&str; 9] = [
    "path",
    "file_path",
    "absolute_path",
    "local_path",
    "repository_path",
    "db_path",
    "sqlite_path",
    "concrete_path",
    "uri",
];
pub(crate) const CLOUD_NETWORK_DETAIL_KEYS: [&str; 6] = [
    "cloud_url",
    "remote_url",
    "network_location",
    "cloud_bucket",
    "cloud_sync_target",
    "hosted_database",
];
pub(crate) const DIRECT_SQL_DETAIL_KEYS: [&str; 7] =
    ["sql", "query", "table", "table_name", "sqlite_handle", "raw_sqlite_handle", "connection_string"];
pub(crate) const STORAGE_BYPASS_KEYS: [&str; 4] =
    ["storage_bypass", "storage_bypass_requested", "direct_storage_bypass", "application_service_bypass"];

/// `UNSAFE_DETAIL_KEYS`.
pub(crate) fn unsafe_detail_key(key: &str) -> bool {
    PAYLOAD_DETAIL_KEYS.contains(&key)
        || SECRET_MATERIAL_KEYS.contains(&key)
        || CONCRETE_PATH_DETAIL_KEYS.contains(&key)
        || CLOUD_NETWORK_DETAIL_KEYS.contains(&key)
        || DIRECT_SQL_DETAIL_KEYS.contains(&key)
}

/// `ROUTE_INTENT_KEYS` (and the item classifier's intent members).
pub(crate) const ROUTE_INTENT_KEYS: [&str; 3] = ["local_private_intent", "explicit_local_private_intent", "user_intent"];

pub(crate) fn route_intent_key(key: &str) -> bool {
    ROUTE_INTENT_KEYS.contains(&key)
}

/// `isReservedName`: the projector's key prefix, its labelled-leaf marker and its old
/// value-record marker.
pub(crate) fn reserved_name(key: &str) -> bool {
    key.starts_with(ROUTE_KEY_PREFIX) || key == "_route_projected_leaf" || key == "_route_value_record"
}

/// `PRIVATE_ROUTE_TOKENS`.
pub(crate) const PRIVATE_ROUTE_TOKENS: [&str; 24] = [
    "component",
    "content",
    "coordinate",
    "design_basis",
    "displacement",
    "force",
    "free_metadata",
    "geometry",
    "diameter",
    "material",
    "moment",
    "owner",
    "path",
    "pipe_segment",
    "project_name",
    "project_ref",
    "project_id",
    "result_value",
    "rotation",
    "rule_detail",
    "stress",
    "text",
    "thickness",
    "value",
];

/// `PCF_STRUCTURAL_PUBLIC_PATHS`.
pub(crate) const PCF_STRUCTURAL_PUBLIC_PATHS: [&str; 19] = [
    "$.scope_items[]",
    "$.export_profile.profile_id",
    "$.export_profile.profile_version",
    "$.export_profile.target_family",
    "$.export_profile.target_profile_version_basis",
    "$.export_profile.artifact_format",
    "$.export_profile.subset_scope",
    "$.export_profile.unit_policy",
    "$.export_profile.coordinate_policy",
    "$.export_profile.identity_policy",
    "$.export_profile.loss_report_policy",
    "$.export_profile.translator_default_policy",
    "$.export_profile.support_restraint_policy",
    "$.export_profile.source_basis_refs[].object_type",
    "$.export_profile.source_basis_refs[].ref",
    "$.export_profile.boundary_notes[]",
    "$.conversion_witnesses[].witness_id",
    "$.conversion_witnesses[].target_quantity.target_field",
    "$.conversion_witnesses[].conversion_factor_to_target",
];

/// `CAEPIPE_MBF_STRUCTURAL_PUBLIC_PATHS`.
pub(crate) const CAEPIPE_MBF_STRUCTURAL_PUBLIC_PATHS: [&str; 17] = [
    "$.scope_items[]",
    "$.export_profile.profile_id",
    "$.export_profile.profile_version",
    "$.export_profile.target_family",
    "$.export_profile.target_version_basis",
    "$.export_profile.record_subset_basis",
    "$.export_profile.stable_id_policy",
    "$.export_profile.unit_policy",
    "$.export_profile.loss_report_policy",
    "$.export_profile.external_execution_policy",
    "$.export_profile.source_basis_refs[].object_type",
    "$.export_profile.source_basis_refs[].ref",
    "$.export_profile.carried_tbd_refs[]",
    "$.export_profile.boundary_notes[]",
    "$.conversion_witnesses[].witness_id",
    "$.conversion_witnesses[].target_quantity.target_field",
    "$.conversion_witnesses[].conversion_factor_to_target",
];

/// The flag strings the contract recognizes, after trimming and lowercasing.
pub(crate) const RECOGNIZED_FLAG_STRINGS: [&str; 6] =
    ["true", "yes", "explicit", "present", "local_private", "explicit_local_private"];

/// Trimmed from an intent flag: ASCII whitespace only.
pub(crate) const INTENT_FLAG_TRIM: [char; 6] = ['\u{9}', '\u{a}', '\u{b}', '\u{c}', '\u{d}', '\u{20}'];

/// Trimmed from a blocking flag (`BLOCKING_FLAG_TRIM`).
pub(crate) const BLOCKING_FLAG_TRIM: [char; 30] = [
    '\u{0009}', '\u{000a}', '\u{000b}', '\u{000c}', '\u{000d}', '\u{001c}', '\u{001d}', '\u{001e}', '\u{001f}',
    '\u{0020}', '\u{0085}', '\u{00a0}', '\u{1680}', '\u{2000}', '\u{2001}', '\u{2002}', '\u{2003}', '\u{2004}',
    '\u{2005}', '\u{2006}', '\u{2007}', '\u{2008}', '\u{2009}', '\u{200a}', '\u{2028}', '\u{2029}', '\u{202f}',
    '\u{205f}', '\u{3000}', '\u{feff}',
];

/// Whether `text`, trimmed of `trim` at both ends and lowercased, is a recognized flag string.
pub(crate) fn recognized_flag(text: &str, trim: &[char]) -> bool {
    let trimmed = text.trim_matches(|c: char| trim.contains(&c));
    let lowered = trimmed.to_lowercase();
    RECOGNIZED_FLAG_STRINGS.contains(&lowered.as_str())
}

/// The order of JavaScript's default string comparison: by UTF-16 code units.
pub fn utf16_cmp(a: &str, b: &str) -> std::cmp::Ordering {
    a.encode_utf16().cmp(b.encode_utf16())
}
