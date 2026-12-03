//! The decisions digest (`ControlledExport::decisions_sha256`, `decisions-digest/2`) that the
//! render by handle compares between the web view's control of the skeleton and this crate's
//! (Agent 0's rulings on PR 695): the committed vectors
//! `fixtures/redaction_export_controls/skeleton_decision_vectors.json` hold the definition, and the
//! digest with the lines it is made from, for invented payloads and for committed report inputs,
//! on route `DREP-IPC-003` (lossless) in the two contexts a render takes. The TypeScript side
//! (piece 1, `controlReportRendererInput` on the skeleton) reproduces them from the same
//! definition. The vectors are written by this test when
//! `OPENPIPESTRESS_WRITE_SKELETON_DECISION_VECTORS=1`; otherwise a stale file fails.
//!
//! Run: `cargo test --manifest-path core/security/export_control/Cargo.toml --test decisions_digest`.
//! Invented data only.

mod common;
#[path = "common/witnesses.rs"]
mod witnesses;

use common::*;
use open_pipe_stress_export_control::{control_route, location_json, location_order, Content, DecisionRecord, ExportContext, Records, Segment, RULE_REVISION};
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use std::cmp::Ordering;

const VECTORS: &str = "fixtures/redaction_export_controls/skeleton_decision_vectors.json";
const ROUTE: &str = "DREP-IPC-003";
const SETTINGS: [(ExportContext, bool); 2] = [(ExportContext::LocalPrivate, true), (ExportContext::PublicReport, false)];

/// The definition, as the vectors carry it for piece 1 (the same as the doc comment of
/// `ControlledExport::decisions_sha256`).
const DEFINITION: [&str; 6] = [
    r#"decisions-digest/2. Location: a decision is placed by its node's location, the list of segments from the root to the node, each a member name (the object member's own name as the content holds it, with no prefix) or a list index (counted from 0). The display path is not digested: two distinct nodes can share it."#,
    r#"Line: the JSON array, with no whitespace anywhere, of [location, field_class, privacy_classification, redistribution_status, review_status, export_context, action, reason_code, source_metadata_present], where location is a JSON array of the segments in order, a name as a JSON string and an index as a JSON integer; the next seven members are JSON strings and the last is true or false."#,
    r#"Encoding: a string is written as JSON.stringify writes it: in double quotes; the quotation mark as \" and the reverse solidus as \\; U+0008, U+0009, U+000A, U+000C and U+000D as \b, \t, \n, \f and \r; every other character below U+0020 as \u followed by four lowercase hexadecimal digits; every other character (U+007F, non-ASCII and the solidus included) as itself, in UTF-8. An integer is written in decimal with no sign, no leading zero (0 is 0), no fraction and no exponent."#,
    r#"Order: lines are sorted by their locations, compared element by element from the root: an index sorts before a name; two indices by their numeric values (2 before 10); two names by their UTF-16 code units (JavaScript's default string order); where one location is the beginning of the other, the shorter sorts first. Lines at one location are then sorted by their whole text, by UTF-16 code units."#,
    r#"Text: the rule revision, then, for each line in order, one line feed (U+000A) and the line; no trailing line feed; with no decision, the revision alone."#,
    r#"Hash: the SHA-256 of the text's UTF-8 bytes, written as 64 lowercase hexadecimal digits."#,
];

/// The report inputs taken whole from committed files: (file, JSON pointer).
const INPUTS: [(&str, &str); 3] = [
    ("fixtures/reports/invented/report_standing_witnesses/pressure_3_gap_unresolved.render.json", "/input"),
    ("fixtures/reports/invented/pf_timoshenko_not_eligible/sensitive_torsion.app_render_request.json", "/input"),
    ("fixtures/reports/invented/calculation_report_fixture.json", ""),
];

/// Two value records at two locations that share the display path `$.rows[0].note`: the note of
/// the first entry of `rows` and the note of the member named `rows[0]`. `swapped` exchanges
/// their classifications.
fn colliding(swapped: bool) -> Value {
    let public = json!({"value": 1, "privacy_classification": "public_metadata", "redistribution_status": "public_permissive"});
    let local = json!({"value": 2, "privacy_classification": "private_project_data", "redistribution_status": "private_only"});
    let (first, second) = if swapped { (local, public) } else { (public, local) };
    json!({"rows": [{"note": first}], "rows[0]": {"note": second}})
}

/// The parity corpus's counted case 9 (`native_parity_vectors.json`, `counted_cases[9]`), and the
/// same with the objects at its two `rows[0]` locations exchanged.
fn counted_case_9(swapped: bool) -> Value {
    let (first, second) = (json!({"note": "invented", "contains_payload": true}), json!({"note": "x"}));
    let (first, second) = if swapped { (second, first) } else { (first, second) };
    json!({"rows": [first, {"note": "invented"}], "rows[0]": second})
}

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
        // Agent 0's ruling 1 on PR 695 (round two): two locations with one display path, and the
        // same with their objects exchanged; the parity corpus's counted case 9 likewise.
        ("colliding_display_paths", colliding(false)),
        ("colliding_display_paths_swapped", colliding(true)),
        ("counted_case_9", counted_case_9(false)),
        ("counted_case_9_swapped", counted_case_9(true)),
        // A list of twelve entries: index 10 sorts after index 2.
        ("twelve_entries", json!({"rows": (0..12).map(|index| json!({"row_id": format!("r{index}"), "value_text": index.to_string()})).collect::<Vec<_>>()})),
        // Member names that need escaping, and non-ASCII, U+007F, U+2028 and the solidus as themselves.
        ("names_needing_escapes", json!({"quo\"te": "a", "back\\slash": "b", "ctrl\u{1}x": "c", "bell\u{8}": "d", "caf\u{e9}": "e", "sol/idus": "f", "line\u{2028}sep": "g", "del\u{7f}": "h"})),
        // Members named like indices, beside a list whose entry they are not.
        ("index_like_names", json!({"0": "a", "rows": ["b"], "rows[0]": "c", "10": "d", "2": "e"})),
        // The empty name, at the root and nested.
        ("empty_name", json!({"": "a", "x": {"": "b"}})),
    ]
}

/// The lines in the digest's order: by location, then by text.
fn sorted_lines(records: &[DecisionRecord]) -> Vec<String> {
    let mut lines: Vec<(&[Segment], String)> = records.iter().map(|record| (record.location.as_slice(), record.location_line())).collect();
    lines.sort_by(|a, b| location_order(a.0, b.0).then_with(|| open_pipe_stress_export_control::vocab::utf16_cmp(&a.1, &b.1)));
    lines.into_iter().map(|(_, line)| line).collect()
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
                // Invented payloads carry their lines in the digest's order; the committed report
                // inputs carry only the count.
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
        "description": "DEL-12-02, report by handle: the decisions digest the render by handle compares between the web view's control of the skeleton and the native control (decisions-digest/2; PR 695, Agent 0's rulings). Written by core/security/export_control/tests/decisions_digest.rs (OPENPIPESTRESS_WRITE_SKELETON_DECISION_VECTORS=1); stale fails. Route DREP-IPC-003, lossless; settings [export_context, wrapper local-private intent]. The definition is the member definition (also the doc comment of ControlledExport::decisions_sha256). decision_lines are in the digest's order, given for the invented payloads; the committed report inputs give their count only. An entry has an inline payload, or a file and a JSON pointer naming a committed report input taken whole. Every value is invented.",
        "definition": DEFINITION,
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

/// The digest tells apart two nodes that share a display path (Agent 0's ruling 1 on PR 695):
/// on the parity corpus's counted case 9 and on the colliding pair, the display-path lines are
/// the same set when the objects at the two nodes are exchanged, and the digests differ.
#[test]
fn two_nodes_with_one_display_path_are_told_apart() {
    let decide = |value: &Value, context, intent| {
        let controlled = control_route(Content::Value(value), &request(ROUTE, context, intent, true), Records::All, false).unwrap();
        let mut lines: Vec<String> = controlled.records.iter().map(DecisionRecord::digest_line).collect();
        lines.sort();
        (lines, controlled.decisions_sha256().unwrap())
    };
    for (one, two) in [(counted_case_9(false), counted_case_9(true)), (colliding(false), colliding(true))] {
        for (context, intent) in SETTINGS {
            let (lines_one, digest_one) = decide(&one, context, intent);
            let (lines_two, digest_two) = decide(&two, context, intent);
            assert_eq!(lines_one, lines_two, "{context}: the display paths alone cannot tell them apart");
            assert_ne!(digest_one, digest_two, "{context}: the locations do");
        }
    }
    // The committed corpus's case 9 is the payload written here.
    let corpus = parse(PARITY_VECTORS);
    assert_eq!(corpus["counted_cases"][9]["payload"], counted_case_9(false));
}

/// The order is the segment lists', not a text's: index 2 before index 10, an index before a
/// name, the shorter of two where one begins the other, names by UTF-16; the encoding writes an
/// integer bare and a name as `JSON.stringify` writes a string.
#[test]
fn the_order_and_encoding_are_the_definitions() {
    let name = |text: &str| Segment::Name(text.into());
    assert_eq!(location_order(&[Segment::Index(2)], &[Segment::Index(10)]), Ordering::Less);
    assert_eq!(location_order(&[Segment::Index(10)], &[name("0")]), Ordering::Less);
    assert_eq!(location_order(&[name("a")], &[name("a"), Segment::Index(0)]), Ordering::Less);
    assert_eq!(location_order(&[name("\u{e000}")], &[name("\u{1F600}")]), Ordering::Greater, "UTF-16: a surrogate pair sorts before U+E000");
    let location = [name("rows"), Segment::Index(0), name("q\"\\\u{1}\u{8}/\u{e9}\u{7f}"), name(""), Segment::Index(10)];
    assert_eq!(location_json(&location), "[\"rows\",0,\"q\\\"\\\\\\u0001\\b/\u{e9}\u{7f}\",\"\",10]");
}

#[test]
fn the_digest_is_given_only_when_every_record_is_kept() {
    let value = json!({"a": 1});
    let request = request(ROUTE, ExportContext::LocalPrivate, true, true);
    assert!(control_route(Content::Value(&value), &request, Records::All, false).unwrap().decisions_sha256().is_some());
    assert!(control_route(Content::Value(&value), &request, Records::Blocking(5), false).unwrap().decisions_sha256().is_none());
    assert!(control_route(Content::Value(&value), &request, Records::Counted(&["$.a"]), false).unwrap().decisions_sha256().is_none());
}
