//! The decisions digest (`ControlledExport::decisions_sha256`) that the render by handle compares
//! between the web view's control of the skeleton and this crate's (Agent 0's ruling 4 on PR 695):
//! the committed vectors `fixtures/redaction_export_controls/skeleton_decision_vectors.json` hold
//! the digest, and the sorted decision lines it is made from, for invented payloads and for
//! committed report inputs, on route `DREP-IPC-003` (lossless) in the two contexts a render takes.
//! The TypeScript side (piece 1, `controlReportRendererInput` on the skeleton) reproduces them
//! from the same definition. The vectors are written by this test when
//! `OPENPIPESTRESS_WRITE_SKELETON_DECISION_VECTORS=1`; otherwise a stale file fails.
//!
//! Run: `cargo test --manifest-path core/security/export_control/Cargo.toml --test decisions_digest`.
//! Invented data only.

mod common;
#[path = "common/witnesses.rs"]
mod witnesses;

use common::*;
use open_pipe_stress_export_control::{control_route, Content, ExportContext, Records, RULE_REVISION};
use serde_json::{json, Value};
use sha2::{Digest, Sha256};

const VECTORS: &str = "fixtures/redaction_export_controls/skeleton_decision_vectors.json";
const ROUTE: &str = "DREP-IPC-003";
const SETTINGS: [(ExportContext, bool); 2] = [(ExportContext::LocalPrivate, true), (ExportContext::PublicReport, false)];

/// The report inputs taken whole from committed files: (file, JSON pointer).
const INPUTS: [(&str, &str); 3] = [
    ("fixtures/reports/invented/report_standing_witnesses/pressure_3_gap_unresolved.render.json", "/input"),
    ("fixtures/reports/invented/pf_timoshenko_not_eligible/sensitive_torsion.app_render_request.json", "/input"),
    ("fixtures/reports/invented/calculation_report_fixture.json", ""),
];

fn invented() -> Vec<(&'static str, Value)> {
    let public = json!({"value": 1, "privacy_classification": "public_metadata", "redistribution_status": "public_permissive"});
    let local = json!({"value": 2, "privacy_classification": "private_project_data", "redistribution_status": "private_only"});
    vec![
        // Astra's pair (round one of PR 695): the same totals, the classifications swapped
        // between two paths. Their digests must differ.
        ("swapped_classification_first", json!({"first": public, "second": local})),
        ("swapped_classification_second", json!({"first": local, "second": public})),
        ("empty_object", json!({})),
        ("report_fragment", json!({
            "report_title": "Invented report",
            "report_context": {"export_context": "local_private", "result_coordinate_systems": ["global"]},
            "report_sections": {"diagnostics": [{"code": "INVENTED_CODE", "message": "invented message", "severity": "info"}]}
        })),
        ("blocking_statement", json!({"review_status": "quarantined", "label": "invented"})),
        ("redacted_value", json!({"value": "invented-sample", "privacy_classification": "private_project_data", "redistribution_status": "private_only"})),
        // Keys whose UTF-16 order differs from code point order, and keys JSON escapes.
        ("ordering_and_escapes", json!({"\u{e000}": "a", "\u{1F600}": "b", "a\nb": "c", "a b": "d", "q\"uote": "e", "tab\tkey": "f"})),
        ("intent_member", json!({"local_private_intent": true, "explicit_local_private_intent": "explicit", "value": "x"})),
        ("lists_and_nulls", json!({"rows": [{"row_id": "r1", "value_text": "1"}, null, [1, "TBD"], "TBD"], "note": null})),
    ]
}

fn sorted_lines(records: &[open_pipe_stress_export_control::DecisionRecord]) -> Vec<String> {
    let mut lines: Vec<String> = records.iter().map(|record| record.digest_line()).collect();
    lines.sort_by(|a, b| open_pipe_stress_export_control::vocab::utf16_cmp(a, b));
    lines
}

fn entry(name: &str, payload: Option<&Value>, source: Option<(&str, &str)>, content: &Value) -> Value {
    let settings: Vec<Value> = SETTINGS
        .iter()
        .map(|(context, intent)| {
            let controlled = control_route(Content::Value(content), &request(ROUTE, *context, *intent, true), Records::All, false).unwrap();
            let digest = controlled.decisions_sha256().expect("every record kept");
            let lines = sorted_lines(&controlled.records);
            // The definition, independently: the revision, then a line feed and each sorted line.
            let mut text = RULE_REVISION.to_string();
            for line in &lines {
                text.push('\n');
                text.push_str(line);
            }
            assert_eq!(digest, format!("{:x}", Sha256::digest(text.as_bytes())), "{name} {context}");
            json!({
                "export_context": context.as_str(),
                "explicit_local_private_intent": intent,
                "decisions_sha256": digest,
                // Invented payloads carry their lines, to show what is digested; the committed
                // report inputs carry only the count.
                "decision_lines": if payload.is_some() { json!(lines) } else { Value::Null },
                "decision_count": lines.len()
            })
        })
        .collect();
    let mut entry = json!({"name": name, "settings": settings});
    match (payload, source) {
        (Some(payload), _) => entry["payload"] = payload.clone(),
        (None, Some((file, pointer))) => {
            entry["file"] = json!(file);
            entry["pointer"] = json!(pointer);
        }
        _ => unreachable!(),
    }
    entry
}

fn vectors() -> Value {
    let mut entries: Vec<Value> = invented().iter().map(|(name, payload)| entry(name, Some(payload), None, payload)).collect();
    for (file, pointer) in INPUTS {
        let fixture = witnesses::witness(file);
        let input = if pointer.is_empty() { &fixture } else { fixture.pointer(pointer).unwrap() };
        entries.push(entry(file, None, Some((file, pointer)), input));
    }
    json!({
        "description": "DEL-12-02, report by handle (PR 695, Agent 0's ruling 4): the decisions digest the render by handle compares between the web view's control of the skeleton and the native control. Written by core/security/export_control/tests/decisions_digest.rs (OPENPIPESTRESS_WRITE_SKELETON_DECISION_VECTORS=1); stale fails. Route DREP-IPC-003, lossless; settings [export_context, wrapper local-private intent]. Definition: each decision's line is the JSON text, without whitespace, of [path, field_class, privacy_classification, redistribution_status, review_status, export_context, action, reason_code, source_metadata_present] (the line the parity vectors' decisions_sha256 uses); the lines are sorted by UTF-16 code units; the digested text is the rule revision followed, for each sorted line, by a line feed and the line, with no trailing line feed; decisions_sha256 is the SHA-256 of its UTF-8 bytes in lowercase hexadecimal. An entry has an inline payload, or a file and a JSON pointer naming a committed report input taken whole. Every value is invented.",
        "rule_revision": RULE_REVISION,
        "route_id": ROUTE,
        "require_lossless_materialization": true,
        "entries": entries
    })
}

fn project(path: &str) -> std::path::PathBuf {
    std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../..").join(path)
}

#[test]
fn the_skeleton_decision_vectors_are_current() {
    let written = vectors();
    let text = format!("{}\n", serde_json::to_string_pretty(&written).unwrap());
    if std::env::var("OPENPIPESTRESS_WRITE_SKELETON_DECISION_VECTORS").as_deref() == Ok("1") {
        std::fs::write(project(VECTORS), &text).unwrap();
    }
    let committed = std::fs::read_to_string(project(VECTORS)).expect("the committed vectors");
    assert_eq!(committed, text, "{VECTORS} is stale: rerun with OPENPIPESTRESS_WRITE_SKELETON_DECISION_VECTORS=1");
}

#[test]
fn the_swapped_pair_has_the_same_totals_and_different_digests() {
    let cases = invented();
    let (first, second) = (&cases[0].1, &cases[1].1);
    for (context, intent) in SETTINGS {
        let decide = |value: &Value| control_route(Content::Value(value), &request(ROUTE, context, intent, true), Records::All, false).unwrap();
        let (one, two) = (decide(first), decide(second));
        assert_eq!((one.summary, one.blocked), (two.summary, two.blocked), "{context}: the totals alone cannot tell them apart");
        assert_ne!(one.decisions_sha256(), two.decisions_sha256(), "{context}");
    }
}

#[test]
fn the_digest_is_given_only_when_every_record_is_kept() {
    let value = json!({"a": 1});
    let request = request(ROUTE, ExportContext::LocalPrivate, true, true);
    assert!(control_route(Content::Value(&value), &request, Records::All, false).unwrap().decisions_sha256().is_some());
    assert!(control_route(Content::Value(&value), &request, Records::Blocking(5), false).unwrap().decisions_sha256().is_none());
    assert!(control_route(Content::Value(&value), &request, Records::Counted(&["$.a"]), false).unwrap().decisions_sha256().is_none());
}
