//! DEL-12-02 AC-008, AC-011 and REQ-017: the native route rule against the TypeScript control's
//! own answers (`fixtures/redaction_export_controls/native_parity_vectors.json`, written by
//! `apps/desktop/src/features/redaction-controls/nativeExportControlVectors.test.ts`):
//!
//! - the route catalogue, member for member, and route admission for every route, context,
//!   local-private intent and user-release intent;
//! - whole-request parity on every committed report witness the writer's inventory takes (it
//!   enumerates every file under its search roots, `fixtures/reports` and
//!   `validation/witness/inputs`, and fails on a file it neither takes nor excludes with a
//!   reason): each render input on `DREP-IPC-003` and each package request on
//!   `DREP-PACKAGE-SAVE-009`, in the five contexts with and without the wrapper's local-private
//!   intent, each package request through the user-release projector of route 010 with its
//!   model, with and without the wrapper's release intent, and each report document on
//!   `DREP-UI-001/DREP-JSON-002`. Each is compared in its summary, its blocked and withheld
//!   outcome, its admission evidence, the count of each action and reason, the SHA-256 of its
//!   whole decision list, and its payload: absent (blocked), JSON null, the input or other, and
//!   the SHA-256 of the payload as JavaScript reads it;
//! - special payloads (the redaction marker as a value, at the root and nested; an admitted
//!   null; a removed intent member; keys whose UTF-16 and byte orders differ; a format route's
//!   structural projection), lossless and not: the same outcome, and the controlled copy's
//!   equality with the payload exactly as the TypeScript's.
//!
//! Run: `cargo test --manifest-path core/security/export_control/Cargo.toml --test parity`.
//! Invented data only.

mod common;
#[path = "common/witnesses.rs"]
mod witnesses;

use common::*;
use open_pipe_stress_export_control::{
    control_user_released_report_package_request, enforce_local_first_route, Content, Records, GOVERNED_LOCAL_FIRST_ROUTE_IDS,
    LOCAL_PRIVATE_ONLY_ROUTE_IDS,
};
use serde_json::{json, Value};
use std::collections::BTreeSet;

#[test]
fn the_catalogue_is_the_typescripts_member_for_member() {
    let vectors = parse(PARITY_VECTORS);
    let mut governed: Vec<&str> = GOVERNED_LOCAL_FIRST_ROUTE_IDS.to_vec();
    governed.sort();
    let mut local: Vec<&str> = LOCAL_PRIVATE_ONLY_ROUTE_IDS.to_vec();
    local.sort();
    assert_eq!(vectors["catalogue"]["governed"], json!(governed));
    assert_eq!(vectors["catalogue"]["local_private_only"], json!(local));
}

#[test]
fn route_admission_is_the_typescripts_for_every_route_context_and_intent() {
    let vectors = parse(PARITY_VECTORS);
    let cases = list(&vectors["admission"], "admission");
    assert_eq!(cases.len(), (16 + 2) * (6 + 2) * 2 * 3);
    for case in cases {
        let release = case["release"].as_bool();
        assert!(release.is_some() || case["release"].is_null(), "{case}");
        let evidence = enforce_local_first_route(case["route_id"].as_str().unwrap(), case["export_context"].as_str().unwrap(), case["local"].as_bool().unwrap(), release);
        assert_eq!(serde_json::to_value(&evidence).unwrap(), case["evidence"], "{case}");
    }
}

fn check_settings(name: &str, input: &Value, route_id: &str, lossless: bool, vectors: &Value, expected: &Value, failures: &mut Vec<String>) {
    let settings = settings(vectors);
    for ((context, intent), vector) in zip_exact(&settings, list(expected, name), name) {
        let controlled = control_all(input, route_id, *context, *intent, lossless);
        for difference in outcome_differences(&controlled, input, vector) {
            failures.push(format!("{name} {route_id} {context} {intent}: {difference}"));
        }
    }
}

#[test]
fn every_committed_render_input_is_controlled_as_the_typescript_controls_it() {
    let vectors = parse(PARITY_VECTORS);
    let inputs = list(&vectors["render_inputs"], "render inputs");
    assert_eq!(inputs.len(), 27);
    let mut failures = Vec::new();
    for entry in inputs {
        let file = entry["file"].as_str().unwrap();
        let fixture = witnesses::witness(file);
        let input = at(&fixture, list(&entry["pointer"], "pointer"));
        check_settings(file, input, entry["route_id"].as_str().unwrap(), true, &vectors, &entry["settings"], &mut failures);
    }
    assert!(failures.is_empty(), "{} differences: {failures:#?}", failures.len());
}

#[test]
fn every_committed_package_request_is_controlled_as_the_typescript_controls_it() {
    let vectors = parse(PARITY_VECTORS);
    let requests = list(&vectors["package_requests"], "package requests");
    assert_eq!(requests.len(), 10);
    let mut failures = Vec::new();
    for entry in requests {
        let file = entry["file"].as_str().unwrap();
        let fixture = witnesses::witness(file);
        let request = at(&fixture, list(&entry["pointer"], "pointer"));
        let model_fixture = witnesses::witness(entry["model"]["file"].as_str().expect("the request's model"));
        let model = at(&model_fixture, list(&entry["model"]["pointer"], "model pointer"));
        check_settings(file, request, entry["route_id"].as_str().unwrap(), true, &vectors, &entry["settings"], &mut failures);
        for (intent, vector) in zip_exact(&[false, true], list(&entry["user_release"], "user release"), file) {
            let controlled = control_user_released_report_package_request(Content::Value(request), Content::Value(model), *intent, Records::All, true).unwrap();
            for difference in outcome_differences(&controlled, request, vector) {
                failures.push(format!("{file} user release {intent}: {difference}"));
            }
        }
    }
    assert!(failures.is_empty(), "{} differences: {failures:#?}", failures.len());
}

#[test]
fn every_committed_report_document_is_controlled_as_the_typescript_controls_it() {
    let vectors = parse(PARITY_VECTORS);
    let documents = list(&vectors["report_json"], "report documents");
    assert_eq!(documents.len(), 1);
    let mut failures = Vec::new();
    for entry in documents {
        let file = entry["file"].as_str().unwrap();
        let fixture = witnesses::witness(file);
        let input = at(&fixture, list(&entry["pointer"], "pointer"));
        check_settings(file, input, entry["route_id"].as_str().unwrap(), false, &vectors, &entry["settings"], &mut failures);
    }
    assert!(failures.is_empty(), "{} differences: {failures:#?}", failures.len());
}

#[test]
fn special_payloads_are_controlled_and_copied_as_the_typescript_does() {
    let vectors = parse(PARITY_VECTORS);
    let payloads = list(&vectors["special_payloads"], "special payloads");
    assert!(payloads.len() >= 12);
    let settings = settings(&vectors);
    let expanded: Vec<(open_pipe_stress_export_control::ExportContext, bool, bool)> =
        settings.iter().flat_map(|(context, intent)| [false, true].map(|lossless| (*context, *intent, lossless))).collect();
    let mut failures = Vec::new();
    let mut admitted_null = false;
    let mut marker_unchanged = 0;
    for entry in payloads {
        let payload = &entry["payload"];
        let route_id = entry["route_id"].as_str().unwrap();
        for ((context, intent, lossless), vector) in zip_exact(&expanded, list(&entry["settings"], "settings"), route_id) {
            assert_eq!(vector["lossless"], json!(lossless));
            let where_ = format!("{payload} {route_id} {context} {intent} lossless {lossless}");
            let controlled = control_all(payload, route_id, *context, *intent, *lossless);
            for difference in outcome_differences(&controlled, payload, vector) {
                failures.push(format!("{where_}: {difference}"));
            }
            if json!(sorted_lines(&controlled.records)) != vector["decisions"] {
                failures.push(format!("{where_}: decisions"));
            }
            // Where the TypeScript returns a copy, the Rust says it differs exactly when the
            // TypeScript's differs.
            match vector["copy_equals"].as_bool() {
                Some(equal) => {
                    if controlled.controlled_copy_differs == equal {
                        failures.push(format!("{where_}: controlled_copy_differs {}", controlled.controlled_copy_differs));
                    }
                    admitted_null |= payload.is_null() && equal;
                    if equal && controlled.summary.redacted_count > 0 {
                        marker_unchanged += 1;
                    }
                }
                None => assert!(vector["blocked"] == json!(true), "{where_}: a copy is withheld only when blocked"),
            }
        }
    }
    assert!(failures.is_empty(), "{} differences: {failures:#?}", failures.len());
    assert!(admitted_null, "an admitted null is among the vectors");
    assert!(marker_unchanged > 0, "a redaction that leaves the copy unchanged is among the vectors");
}

#[test]
fn payloads_given_as_json_text_are_read_and_digested_as_the_typescript_reads_them() {
    // The TypeScript reads every number as a double; the digest is over that reading, whatever
    // the Rust holds of the text (an integer beyond 2^53 exactly, a negative zero).
    let vectors = parse(PARITY_VECTORS);
    let payloads = list(&vectors["special_payload_texts"], "special payload texts");
    assert!(payloads.len() >= 3);
    let settings = settings(&vectors);
    let expanded: Vec<(open_pipe_stress_export_control::ExportContext, bool, bool)> =
        settings.iter().flat_map(|(context, intent)| [false, true].map(|lossless| (*context, *intent, lossless))).collect();
    let mut failures = Vec::new();
    for entry in payloads {
        let text = entry["payload_text"].as_str().unwrap();
        let payload: Value = serde_json::from_str(text).unwrap();
        let route_id = entry["route_id"].as_str().unwrap();
        for ((context, intent, lossless), vector) in zip_exact(&expanded, list(&entry["settings"], text), text) {
            let controlled = control_all(&payload, route_id, *context, *intent, *lossless);
            for difference in outcome_differences(&controlled, &payload, vector) {
                failures.push(format!("{text} {context} {intent} {lossless}: {difference}"));
            }
            if json!(sorted_lines(&controlled.records)) != vector["decisions"] {
                failures.push(format!("{text} {context} {intent} {lossless}: decisions"));
            }
        }
    }
    assert!(failures.is_empty(), "{} differences: {failures:#?}", failures.len());
}

#[test]
fn every_witness_the_vectors_name_is_compiled_in_and_no_other() {
    let vectors = parse(PARITY_VECTORS);
    let mut named: BTreeSet<String> = BTreeSet::new();
    for section in ["render_inputs", "package_requests", "report_json"] {
        for entry in list(&vectors[section], section) {
            named.insert(entry["file"].as_str().unwrap().to_owned());
            if let Some(model) = entry.get("model") {
                named.insert(model["file"].as_str().expect("a model file").to_owned());
            }
        }
    }
    let compiled: BTreeSet<String> = witnesses::paths().into_iter().map(str::to_owned).collect();
    assert_eq!(named, compiled);
}
