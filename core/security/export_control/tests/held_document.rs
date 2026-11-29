//! The one-leaf rule for a held HTML or print document (Agent 0's decision 2 on report by
//! handle): for every invented document of the vectors and every setting, the held-document rule
//! gives the TypeScript's control of the same text as a JSON string on `DREP-HTML-SAVE-005`, and
//! this crate's own walker over the text as a JSON string gives the same; the control is bound to
//! the SHA-256 of exactly the bytes given, and the context and intent are the caller's.
//!
//! Run: `cargo test --manifest-path core/security/export_control/Cargo.toml --test held_document`.
//! Invented data only.

mod common;

use common::*;
use open_pipe_stress_export_control::{control_held_document, ExportContext, HeldDocumentError, RuleError, RENDERED_REPORT_ROUTE_ID};
use serde_json::{json, Value};
use sha2::{Digest, Sha256};

#[test]
fn the_held_document_rule_is_the_typescripts_and_the_walkers() {
    let vectors = parse(PARITY_VECTORS);
    let documents = vectors["held_documents"].as_array().unwrap();
    assert!(documents.len() >= 6);
    for document in documents {
        let text = document["text"].as_str().unwrap();
        let settings = settings(&vectors);
        for ((context, intent), vector) in zip_exact(&settings, list(&document["route"], text), text) {
            let where_ = format!("{text:?} {context} {intent}");
            let held = control_held_document(text.as_bytes(), &request(RENDERED_REPORT_ROUTE_ID, *context, *intent, true)).unwrap();
            let as_value = Value::String(text.to_owned());
            let walked = control_all(&as_value, RENDERED_REPORT_ROUTE_ID, *context, *intent, true);
            assert_eq!(held.controlled.summary, walked.summary, "{where_}");
            assert_eq!(held.controlled.records, walked.records, "{where_}");
            assert_eq!(held.controlled.blocked, walked.blocked, "{where_}");
            assert_eq!(held.controlled.materialization_withheld, walked.materialization_withheld, "{where_}");
            assert_eq!(held.controlled.local_first, walked.local_first, "{where_}");
            assert_eq!(held.controlled.controlled_copy_differs, walked.controlled_copy_differs, "{where_}");
            assert_eq!(json!(sorted_lines(&held.controlled.records)), vector["decisions"], "{where_}");
            assert_eq!(summary_value(&held.controlled), vector["summary"], "{where_}");
            assert_eq!(json!(held.controlled.blocked), vector["blocked"], "{where_}");
            assert_eq!(json!(held.controlled.materialization_withheld), vector["materialization_withheld"], "{where_}");
            assert_eq!(serde_json::to_value(&held.controlled.local_first).unwrap(), vector["local_first"], "{where_}");
            // The TypeScript's route lets the document out when its controlled payload is the
            // document; the held rule admits exactly the bytes it was bound to.
            let open = vector["payload"] == "input" && vector["blocked"] == false;
            assert_eq!(held.admits(RENDERED_REPORT_ROUTE_ID, text.as_bytes()), open, "{where_}");
            assert_eq!(held.text_sha256.as_bytes()[..], Sha256::digest(text.as_bytes())[..], "{where_}");
        }
    }
}

#[test]
fn the_control_binds_to_the_exact_bytes() {
    let text = b"<html><body>Invented report</body></html>";
    let held = control_held_document(text, &request(RENDERED_REPORT_ROUTE_ID, ExportContext::LocalPrivate, true, true)).unwrap();
    assert!(held.admits(RENDERED_REPORT_ROUTE_ID, text));
    assert!(!held.admits(RENDERED_REPORT_ROUTE_ID, b"<html><body>Invented report.</body></html>"));
    assert!(!held.admits(RENDERED_REPORT_ROUTE_ID, b""));
}

#[test]
fn a_decision_for_one_route_admits_nothing_on_another() {
    let text = b"<html><body>Invented report</body></html>";
    let held = control_held_document(text, &request(RENDERED_REPORT_ROUTE_ID, ExportContext::LocalPrivate, true, true)).unwrap();
    assert!(held.admits(RENDERED_REPORT_ROUTE_ID, text));
    for other in ["DREP-JSON-002", "DREP-PACKAGE-SAVE-009", "DOTH-CSV-011", ""] {
        assert!(!held.admits(other, text), "{other}");
    }
}

#[test]
fn the_context_and_intent_are_the_callers_and_never_the_documents() {
    // A document that states an intent in its text is decided as any other text.
    let text = br#"{"local_private_intent": true, "explicit_local_private_intent": "explicit"}"#;
    let without = control_held_document(text, &request(RENDERED_REPORT_ROUTE_ID, ExportContext::LocalPrivate, false, true)).unwrap();
    assert!(without.controlled.blocked);
    assert!(!without.admits(RENDERED_REPORT_ROUTE_ID, text));
    let public = control_held_document(text, &request(RENDERED_REPORT_ROUTE_ID, ExportContext::PublicReport, false, true)).unwrap();
    assert!(public.controlled.blocked);
    let with = control_held_document(text, &request(RENDERED_REPORT_ROUTE_ID, ExportContext::LocalPrivate, true, true)).unwrap();
    assert!(with.admits(RENDERED_REPORT_ROUTE_ID, text));
}

#[test]
fn a_document_that_is_not_text_and_the_user_release_context_are_refused() {
    assert_eq!(control_held_document(&[0xff, 0xfe], &request(RENDERED_REPORT_ROUTE_ID, ExportContext::LocalPrivate, true, true)), Err(HeldDocumentError::NotText));
    assert!(matches!(
        control_held_document(b"x", &request(RENDERED_REPORT_ROUTE_ID, ExportContext::UserReleasedReport, false, true)),
        Err(HeldDocumentError::Rule(RuleError::UserReleaseRouteRequired { .. }))
    ));
}
