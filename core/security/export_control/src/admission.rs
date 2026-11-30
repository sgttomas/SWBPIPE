//! The route catalogue and route admission on route metadata alone (TypeScript
//! `enforceLocalFirstRoute`; the same catalogue as `GOVERNED_LOCAL_FIRST_ROUTE_IDS` and
//! `LOCAL_PRIVATE_ONLY_ROUTE_IDS` there and in `core/security/local_first_storage/route_control.py`).

use serde::Serialize;

/// The governed routes.
pub const GOVERNED_LOCAL_FIRST_ROUTE_IDS: [&str; 16] = [
    "DOTH-CAEPIPE-LOCAL-006",
    "DOTH-CSV-011",
    "DOTH-FORMAT-003",
    "DOTH-HANDOFF-002",
    "DOTH-HANDOFF-PACKAGE-008",
    "DOTH-JSON-001",
    "DOTH-MBF-012",
    "DOTH-MODEL-DOC-007",
    "DOTH-PRIVATE-004",
    "DREP-HTML-SAVE-005",
    "DREP-IPC-003",
    "DREP-JSON-002",
    "DREP-LINT-JSON-007",
    "DREP-PACKAGE-SAVE-009",
    "DREP-PACKAGE-USER-RELEASE-010",
    "DREP-UI-001/DREP-JSON-002",
];

/// The routes admitted only in `local_private`.
pub const LOCAL_PRIVATE_ONLY_ROUTE_IDS: [&str; 2] = ["DOTH-CSV-011", "DOTH-MBF-012"];

/// The user-release route, which admits only `user_released_report`.
pub const USER_RELEASE_ROUTE_ID: &str = "DREP-PACKAGE-USER-RELEASE-010";

/// A rendered report's HTML save and print route.
pub const RENDERED_REPORT_ROUTE_ID: &str = "DREP-HTML-SAVE-005";

const CONTEXTS: [&str; 6] = ["public_report", "public_example", "shared_model", "downstream_tool", "local_private", "user_released_report"];

/// Route admission's evidence. `explicit_user_release_intent` is present only where the route,
/// the context or a stated release intent makes it the subject of the decision.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct LocalFirstEvidence {
    pub route_id: String,
    pub export_context: String,
    pub storage_context: String,
    pub action: &'static str,
    pub reason_code: &'static str,
    pub blocked: bool,
    pub metadata_only: bool,
    pub explicit_local_private_intent: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub explicit_user_release_intent: Option<bool>,
}

fn storage_context_for(export_context: &str) -> String {
    if export_context == "user_released_report" {
        "private_report".into()
    } else {
        export_context.into()
    }
}

/// Route admission. `explicit_user_release_intent` is the caller's release intent: `Some(true)`
/// states it (admitted only on the user-release route in its context, refused on any other);
/// `None` and `Some(false)` state none, as the TypeScript treats an absent, null or false flag.
pub fn enforce_local_first_route(
    route_id: &str,
    export_context: &str,
    explicit_local_private_intent: bool,
    explicit_user_release_intent: Option<bool>,
) -> LocalFirstEvidence {
    let valid_context = CONTEXTS.contains(&export_context);
    let release_intent = explicit_user_release_intent == Some(true);
    let release_stated = release_intent;
    let release_route = route_id == USER_RELEASE_ROUTE_ID;
    let release_context = export_context == "user_released_report";
    let release_evidence = (release_route || release_context || release_stated).then_some(release_intent);
    let evidence = |storage_context: String, blocked: bool, reason_code: &'static str, release: Option<bool>, local: bool| LocalFirstEvidence {
        route_id: route_id.into(),
        export_context: export_context.into(),
        storage_context,
        action: if blocked { "block_storage" } else { "include_metadata_only" },
        reason_code,
        blocked,
        metadata_only: true,
        explicit_local_private_intent: local,
        explicit_user_release_intent: release,
    };
    let local = explicit_local_private_intent;
    if !GOVERNED_LOCAL_FIRST_ROUTE_IDS.contains(&route_id) {
        let storage = if valid_context { storage_context_for(export_context) } else { "invalid".into() };
        return evidence(storage, true, "LOCAL_FIRST_ROUTE_UNKNOWN", release_evidence, local);
    }
    if !valid_context {
        return evidence("invalid".into(), true, "LOCAL_FIRST_EXPORT_CONTEXT_INVALID", release_evidence, local);
    }
    if release_route != release_context || (release_stated && !release_context) {
        return evidence(storage_context_for(export_context), true, "USER_RELEASE_ROUTE_REQUIRED", release_evidence, local);
    }
    if release_route {
        let reason = if release_intent { "USER_RELEASE_METADATA_ALLOWED" } else { "USER_RELEASE_INTENT_REQUIRED" };
        return evidence(storage_context_for(export_context), !release_intent, reason, Some(release_intent), local);
    }
    if LOCAL_PRIVATE_ONLY_ROUTE_IDS.contains(&route_id) && export_context != "local_private" {
        return evidence(storage_context_for(export_context), true, "LOCAL_PRIVATE_ROUTE_REQUIRED", None, local);
    }
    if export_context == "local_private" && !local {
        return evidence(export_context.into(), true, "LOCAL_PRIVATE_INTENT_REQUIRED", None, false);
    }
    let reason = if export_context == "local_private" { "PRIVATE_LOCAL_METADATA_ALLOWED" } else { "SAFE_PUBLIC_METADATA" };
    evidence(export_context.into(), false, reason, None, local)
}
