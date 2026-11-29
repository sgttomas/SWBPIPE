//! DEL-12-02 AC-008, AC-011 and REQ-017: the native route rule against the TypeScript control's
//! own answers (`fixtures/redaction_export_controls/native_parity_vectors.json`, written by
//! `apps/desktop/src/features/redaction-controls/nativeExportControlVectors.test.ts`):
//!
//! - the route catalogue, member for member, and route admission for every route, context,
//!   local-private intent and user-release intent;
//! - whole-request parity on every committed report witness: each render input on
//!   `DREP-IPC-003` and each package request on `DREP-PACKAGE-SAVE-009`, in the five contexts
//!   with and without the wrapper's local-private intent, and each package request through the
//!   user-release projector of route 010 with and without the wrapper's release intent. Each is
//!   compared in its summary, its blocked and withheld outcome, its admission evidence, the count
//!   of each action and reason, the SHA-256 of its whole decision list and whether its controlled
//!   copy is the input.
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
    let cases = vectors["admission"].as_array().unwrap();
    assert_eq!(cases.len(), (16 + 2) * (6 + 2) * 2 * 3);
    for case in cases {
        let release = case["release"].as_bool();
        let evidence = enforce_local_first_route(case["route_id"].as_str().unwrap(), case["export_context"].as_str().unwrap(), case["local"].as_bool().unwrap(), release);
        assert_eq!(serde_json::to_value(&evidence).unwrap(), case["evidence"], "{case}");
    }
}

fn check_settings(name: &str, input: &Value, route_id: &str, vectors: &Value, expected: &Value, failures: &mut Vec<String>) {
    for ((context, intent), vector) in settings(vectors).iter().zip(expected.as_array().unwrap()) {
        let controlled = control_all(input, route_id, *context, *intent, true);
        for difference in outcome_differences(&controlled, input, vector) {
            failures.push(format!("{name} {route_id} {context} {intent}: {difference}"));
        }
    }
}

#[test]
fn every_committed_render_input_is_controlled_as_the_typescript_controls_it() {
    let vectors = parse(PARITY_VECTORS);
    let inputs = vectors["render_inputs"].as_array().unwrap();
    assert_eq!(inputs.len(), 19);
    let mut failures = Vec::new();
    for entry in inputs {
        let file = entry["file"].as_str().unwrap();
        let fixture = witnesses::witness(file);
        let input = at(&fixture, entry["pointer"].as_array().unwrap());
        check_settings(file, input, entry["route_id"].as_str().unwrap(), &vectors, &entry["settings"], &mut failures);
    }
    assert!(failures.is_empty(), "{} differences: {failures:#?}", failures.len());
}

#[test]
fn every_committed_package_request_is_controlled_as_the_typescript_controls_it() {
    let vectors = parse(PARITY_VECTORS);
    let requests = vectors["package_requests"].as_array().unwrap();
    assert_eq!(requests.len(), 8);
    let mut failures = Vec::new();
    for entry in requests {
        let file = entry["file"].as_str().unwrap();
        let fixture = witnesses::witness(file);
        let request = &fixture["request"];
        check_settings(file, request, entry["route_id"].as_str().unwrap(), &vectors, &entry["settings"], &mut failures);
        for (intent, vector) in [false, true].iter().zip(entry["user_release"].as_array().unwrap()) {
            let controlled =
                control_user_released_report_package_request(Content::Value(request), Content::Value(&fixture["model"]), *intent, Records::All, true).unwrap();
            for difference in outcome_differences(&controlled, request, vector) {
                failures.push(format!("{file} user release {intent}: {difference}"));
            }
        }
    }
    assert!(failures.is_empty(), "{} differences: {failures:#?}", failures.len());
}

#[test]
fn every_witness_the_vectors_name_is_compiled_in() {
    let vectors = parse(PARITY_VECTORS);
    let mut named: Vec<&str> = vectors["render_inputs"]
        .as_array()
        .unwrap()
        .iter()
        .chain(vectors["package_requests"].as_array().unwrap())
        .map(|entry| entry["file"].as_str().unwrap())
        .collect();
    named.sort();
    named.dedup();
    assert_eq!(named.len(), witnesses::count());
}
