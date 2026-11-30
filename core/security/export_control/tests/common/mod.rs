//! Shared by the tests: the settings, the reading of the TypeScript's vectors and the digest of a
//! decision list. Invented data only.
#![allow(dead_code)]

use open_pipe_stress_export_control::vocab::utf16_cmp;
use open_pipe_stress_export_control::{Content, ControlledExport, DecisionRecord, ExportContext, Records, RouteRequest, Tally};
use serde_json::{json, Value};
use sha2::{Digest, Sha256};

pub const PARITY_VECTORS: &str = include_str!("../../../../../fixtures/redaction_export_controls/native_parity_vectors.json");
pub const CORPUS: &str = include_str!("../../../../../fixtures/redaction_export_controls/cases.json");

pub fn parse(text: &str) -> Value {
    serde_json::from_str(text).expect("committed JSON")
}

pub fn context(name: &str) -> ExportContext {
    ExportContext::from_name(name).unwrap_or_else(|| panic!("context {name}"))
}

/// A vectors file's `[context, intent]` settings.
pub fn settings(vectors: &Value) -> Vec<(ExportContext, bool)> {
    vectors["settings"]
        .as_array()
        .expect("settings")
        .iter()
        .map(|setting| (context(setting[0].as_str().unwrap()), setting[1].as_bool().unwrap()))
        .collect()
}

pub fn request(route_id: &str, context: ExportContext, intent: bool, lossless: bool) -> RouteRequest<'_> {
    RouteRequest { route_id, export_context: context, explicit_local_private_intent: intent, require_lossless_materialization: lossless }
}

/// A decision list's digest: its lines sorted by JavaScript's string order, joined by newlines.
pub fn digest(records: &[DecisionRecord]) -> String {
    let mut lines: Vec<String> = records.iter().map(DecisionRecord::digest_line).collect();
    lines.sort_by(|a, b| utf16_cmp(a, b));
    format!("{:x}", Sha256::digest(lines.join("\n").as_bytes()))
}

pub fn sorted_lines(records: &[DecisionRecord]) -> Vec<String> {
    let mut lines: Vec<String> = records.iter().map(DecisionRecord::digest_line).collect();
    lines.sort_by(|a, b| utf16_cmp(a, b));
    lines
}

/// The count of each action and reason, as the vectors write it.
pub fn tally_rows(tally: &Tally) -> Value {
    let mut rows: Vec<Value> = tally.entries().into_iter().map(|(action, reason, count)| json!([action.as_str(), reason.as_str(), count])).collect();
    rows.sort_by_key(|row| row.to_string());
    Value::Array(rows)
}

pub fn vector_tally(rows: &Value) -> Value {
    let mut rows = rows.as_array().expect("tally").clone();
    rows.sort_by_key(|row| row.to_string());
    Value::Array(rows)
}

pub fn summary_value(controlled: &ControlledExport) -> Value {
    serde_json::to_value(controlled.summary).unwrap()
}

/// `absent` (no payload), `null` (the payload is JSON null), `input` (the controlled copy equals
/// the input) or `other`, as the vectors write it. Every comparison builds the payload of a
/// decoded value, so no payload means a blocked export, as the TypeScript's `null` payload does
/// when it blocks; an admitted JSON null is a payload.
pub fn payload_kind(controlled: &ControlledExport, input: &Value) -> &'static str {
    match &controlled.payload {
        None => "absent",
        Some(Value::Null) => "null",
        Some(payload) if payload == input => "input",
        Some(_) => "other",
    }
}

/// The pairs of two lists that must be equally long; a length difference fails rather than
/// leaving entries unpaired.
pub fn zip_exact<'a, A, B>(left: &'a [A], right: &'a [B], what: &str) -> impl Iterator<Item = (&'a A, &'a B)> {
    assert_eq!(left.len(), right.len(), "{what}: the lists differ in length");
    left.iter().zip(right.iter())
}

pub fn list<'a>(value: &'a Value, what: &str) -> &'a Vec<Value> {
    value.as_array().unwrap_or_else(|| panic!("{what} is not a list: {value}"))
}

/// A decoded value as JavaScript reads the same JSON text: every number the nearest double, and
/// a negative zero zero (which `JSON.stringify` writes as `0`).
pub fn as_javascript_reads(value: &Value) -> Value {
    match value {
        Value::Number(number) => {
            let double = number.as_f64().expect("a JSON number has a double");
            let double = if double == 0.0 { 0.0 } else { double };
            Value::Number(serde_json::Number::from_f64(double).expect("finite"))
        }
        Value::Array(items) => Value::Array(items.iter().map(as_javascript_reads).collect()),
        Value::Object(map) => Value::Object(map.iter().map(|(key, item)| (key.clone(), as_javascript_reads(item))).collect()),
        other => other.clone(),
    }
}

/// The SHA-256 of the controlled payload's RFC 8785 canonical JSON, over the payload as
/// JavaScript reads it, or null for a null or absent payload, as the vectors write it.
pub fn payload_digest(controlled: &ControlledExport) -> Value {
    match &controlled.payload {
        None | Some(Value::Null) => Value::Null,
        Some(payload) => json!(format!("{:x}", Sha256::digest(open_pipe_stress_canonical_json::canonical_json(&as_javascript_reads(payload)).as_bytes()))),
    }
}

/// Whether the TypeScript lets the content out exactly as given, from a vector: not blocked, and
/// its controlled payload is the input (a JSON null input admitted as null included).
pub fn typescript_admits_unchanged(vector: &Value, input: &Value) -> bool {
    vector["blocked"] == json!(false) && (vector["payload"] == json!("input") || (vector["payload"] == json!("null") && input.is_null()))
}

/// Compares a whole controlled export (made with `Records::All` and a payload) with a vector
/// written by `outcome` in the vitest; returns the differences.
pub fn outcome_differences(controlled: &ControlledExport, input: &Value, vector: &Value) -> Vec<String> {
    let mut found = Vec::new();
    let mut check = |name: &str, ours: Value, theirs: &Value| {
        if &ours != theirs {
            found.push(format!("{name}: ours {ours}, theirs {theirs}"));
        }
    };
    check("summary", summary_value(controlled), &vector["summary"]);
    check("blocked", json!(controlled.blocked), &vector["blocked"]);
    check("materialization_withheld", json!(controlled.materialization_withheld), &vector["materialization_withheld"]);
    check("local_first", serde_json::to_value(&controlled.local_first).unwrap(), &vector["local_first"]);
    check("tally", tally_rows(&controlled.tally), &vector_tally(&vector["tally"]));
    check("decisions_sha256", json!(digest(&controlled.records)), &vector["decisions_sha256"]);
    check("payload", json!(payload_kind(controlled, input)), &vector["payload"]);
    check("payload_sha256", payload_digest(controlled), &vector["payload_sha256"]);
    check("admits_content_unchanged", json!(controlled.admits_content_unchanged()), &json!(typescript_admits_unchanged(vector, input)));
    found
}

/// The whole control of a decoded value, every record kept and the payload built.
pub fn control_all(input: &Value, route_id: &str, context: ExportContext, intent: bool, lossless: bool) -> ControlledExport {
    open_pipe_stress_export_control::control_route(Content::Value(input), &request(route_id, context, intent, lossless), Records::All, true)
        .expect("a decoded value is decided")
}

/// The value at `segments` (member names and list indices); a missing step fails.
pub fn at<'a>(value: &'a Value, segments: &[Value]) -> &'a Value {
    segments.iter().fold(value, |node, key| match key {
        Value::String(name) => node.get(name.as_str()).unwrap_or_else(|| panic!("no member {name} on the way to {segments:?}")),
        Value::Number(index) => {
            let index = index.as_u64().expect("an index") as usize;
            node.get(index).unwrap_or_else(|| panic!("no entry {index} on the way to {segments:?}"))
        }
        other => panic!("{other} is not a step"),
    })
}
