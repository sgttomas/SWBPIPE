//! The route rule as a `ContentRule`: its summary is the control's, its withheld reason is the
//! first that applies, and it refuses the user-released context and the user-release route.
//!
//! Run: `cargo test --manifest-path core/security/export_control/Cargo.toml --test rule`.
//! Invented data only.

mod common;

use common::*;
use open_pipe_stress_export_control::{control_route, Content, ExportContext, Records, RouteRule, RuleError};
use open_pipe_stress_export_decision::{ContentRule, Sha256Digest, WithheldReason};
use serde_json::json;

#[test]
fn the_summary_is_the_controls() {
    let payload = json!({
        "record": {"value": "Invented", "privacy_classification": "private_project_data", "redistribution_status": "private_only"},
        "note": {"text": "Invented", "professional_claim": true},
        "nested": {"local_private_intent": true, "deeper": {"secret_material_present": true}}
    });
    for (context, intent) in [(ExportContext::LocalPrivate, true), (ExportContext::LocalPrivate, false), (ExportContext::PublicReport, false)] {
        let request = request("DREP-PACKAGE-SAVE-009", context, intent, true);
        let decided = RouteRule.decide_summary(Content::Value(&payload), &request, 1).unwrap();
        let controlled = control_route(Content::Value(&payload), &request, Records::All, false).unwrap();
        assert_eq!(decided.decision_total, controlled.summary.decision_count);
        assert_eq!(decided.blocking_finding_total, controlled.summary.blocking_count);
        assert_eq!(decided.blocking_findings.len(), 1);
        assert_eq!(decided.withheld_reason, Some(WithheldReason::DecisionBlocked));
        let findings: u64 = decided.finding_counts.iter().map(|count| count.count).sum();
        assert_eq!(findings, controlled.summary.finding_count);
        assert!(!decided.bound_to(Sha256Digest::from_bytes([0; 32])).may_expose());
    }
}

#[test]
fn the_withheld_reasons_come_in_order() {
    let request = request("DREP-PACKAGE-SAVE-009", ExportContext::LocalPrivate, true, true);
    let clean = json!({"record": {"value": "Invented", "privacy_classification": "public", "redistribution_status": "public_permissive"}});
    assert_eq!(RouteRule.decide_summary(Content::Value(&clean), &request, 4).unwrap().withheld_reason, None);
    let stripped = json!({"record": {"value": "Invented", "privacy_classification": "public", "redistribution_status": "public_permissive"}, "user_intent": true});
    assert_eq!(RouteRule.decide_summary(Content::Value(&stripped), &request, 4).unwrap().withheld_reason, Some(WithheldReason::ControlledCopyDiffers));
    let public = request_for_public();
    let redacted = json!({"note": "Invented"});
    assert_eq!(RouteRule.decide_summary(Content::Value(&redacted), &public, 4).unwrap().withheld_reason, Some(WithheldReason::LosslessMaterializationWithheld));
}

#[test]
fn a_redaction_that_leaves_the_copy_unchanged_withholds_nothing() {
    // The redaction marker as the content: the copy equals the content as decoded, so a route
    // that is not lossless exposes it, as the TypeScript does, in every setting.
    for payload in [json!("[REDACTED]"), json!({"note": "[REDACTED]"}), json!(["[REDACTED]"])] {
        for (context, intent) in [
            (ExportContext::PublicReport, false),
            (ExportContext::PublicExample, false),
            (ExportContext::SharedModel, false),
            (ExportContext::DownstreamTool, false),
            (ExportContext::LocalPrivate, true),
            (ExportContext::LocalPrivate, false),
        ] {
            let request = request("DREP-IPC-003", context, intent, false);
            let decided = RouteRule.decide_summary(Content::Value(&payload), &request, 4).unwrap();
            assert_eq!(decided.withheld_reason, None, "{payload} {context} {intent}");
            let controlled = control_route(Content::Value(&payload), &request, Records::All, true).unwrap();
            assert!(!controlled.controlled_copy_differs, "{payload} {context} {intent}");
        }
    }
}

fn request_for_public() ->open_pipe_stress_export_control::RouteRequest<'static> {
    request("DREP-IPC-003", ExportContext::PublicReport, false, true)
}

#[test]
fn the_user_release_context_and_route_are_refused() {
    let payload = json!({});
    for (route, context) in [("DREP-PACKAGE-SAVE-009", ExportContext::UserReleasedReport), ("DREP-PACKAGE-USER-RELEASE-010", ExportContext::LocalPrivate)] {
        let refused = RouteRule.decide_summary(Content::Value(&payload), &request(route, context, false, true), 1);
        assert!(matches!(refused, Err(RuleError::UserReleaseRouteRequired { .. })));
    }
}
