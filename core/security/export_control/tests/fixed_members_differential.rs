//! The fast path is checked, not trusted: on generated members (fixed seeds, so every run is the
//! same), the skeleton's control merged with the member's fast-path control equals the walker's
//! control of the whole document in every output, on every route family, context, intent and
//! records mode that merges (`Records::Counted` naming the member, or `Records::Blocking(n)`; a
//! skeleton keeping every record is refused, as it must be). The members mix strings equal to the redaction marker, `TBD`, `redacted`, empty
//! and private-looking strings, numbers, booleans, null, labels, statements, intent members,
//! unsafe detail members, reserved names, and nested objects and lists, in every order, and
//! repeat each entry shape with different content (the class of fault in which a cached answer
//! depends on something the shape does not distinguish). The second round's twelve reproductions
//! are written in by hand as well.
//!
//! Run: `cargo test --manifest-path core/security/export_control/Cargo.toml --test fixed_members_differential`.
//! Invented data only.

mod common;

use common::*;
use open_pipe_stress_export_control::vocab::utf16_cmp;
use open_pipe_stress_export_control::{control_fixed_member, control_route, merge_members, Content, ControlledExport, ExportContext, MemberError, Records};
use serde_json::{json, Map, Value};

/// xorshift64*, seeded: a reproducible stream.
struct Draw(u64);

impl Draw {
    fn next(&mut self) -> u64 {
        self.0 ^= self.0 >> 12;
        self.0 ^= self.0 << 25;
        self.0 ^= self.0 >> 27;
        self.0.wrapping_mul(0x2545_F491_4F6C_DD1D)
    }

    fn below(&mut self, n: usize) -> usize {
        (self.next() % n as u64) as usize
    }

    fn pick<'a, T>(&mut self, items: &'a [T]) -> &'a T {
        &items[self.below(items.len())]
    }
}

const SCALARS: [&str; 12] = [r#""[REDACTED]""#, r#""TBD""#, r#""""#, r#""private-secret-value""#, r#""redacted""#, "0", "1", "-1.5", "true", "false", "null", r#""tbd""#];
const LABELS: [&str; 10] = [
    r#""public""#,
    r#""public_metadata""#,
    r#""private_project_data""#,
    r#""unknown""#,
    r#""protected_suspected""#,
    r#""public_permissive""#,
    r#""private_only""#,
    r#""quarantined""#,
    r#""accepted""#,
    r#""redacted""#,
];
const KEYS: [&str; 16] = [
    "note",
    "value",
    "text",
    "row_id",
    "label",
    "privacy_classification",
    "redistribution_status",
    "review_status",
    "field_class",
    "professional_claim",
    "contains_payload",
    "local_private_intent",
    "file_path",
    "provenance",
    "items",
    "displacement",
];

fn scalar(draw: &mut Draw) -> Value {
    serde_json::from_str(draw.pick(&SCALARS)).unwrap()
}

fn member_value(draw: &mut Draw, key: &str, depth: usize) -> Value {
    match key {
        "privacy_classification" | "redistribution_status" | "review_status" => serde_json::from_str(draw.pick(&LABELS)).unwrap(),
        "provenance" if depth < 2 => {
            let mut provenance = Map::new();
            for key in ["privacy_classification", "redistribution_status", "review_status"] {
                if draw.below(2) == 0 {
                    provenance.insert(key.into(), serde_json::from_str(draw.pick(&LABELS)).unwrap());
                }
            }
            Value::Object(provenance)
        }
        "items" if depth < 2 => Value::Array((0..draw.below(3)).map(|_| entry(draw, depth + 1)).collect()),
        _ => scalar(draw),
    }
}

/// One entry: a scalar, or an object of a few members (a reserved name now and then).
fn entry(draw: &mut Draw, depth: usize) -> Value {
    if draw.below(6) == 0 {
        return scalar(draw);
    }
    let mut object = Map::new();
    for _ in 0..1 + draw.below(4) {
        let key = *draw.pick(&KEYS);
        object.insert(key.into(), member_value(draw, key, depth));
    }
    if draw.below(40) == 0 {
        object.insert("__route_key__x".into(), json!(1));
    }
    Value::Object(object)
}

/// The same shape with other content: every scalar not under a member read by value redrawn.
fn reshaped(draw: &mut Draw, value: &Value, key: Option<&str>) -> Value {
    match value {
        Value::Object(map) => Value::Object(map.iter().map(|(k, v)| (k.clone(), reshaped(draw, v, Some(k)))).collect()),
        Value::Array(items) => Value::Array(items.iter().map(|item| reshaped(draw, item, key)).collect()),
        _ if matches!(key, Some("privacy_classification" | "redistribution_status" | "review_status" | "field_class" | "professional_claim" | "contains_payload" | "local_private_intent")) => value.clone(),
        _ => scalar(draw),
    }
}

fn members(seed: u64, count: usize) -> Vec<Vec<Value>> {
    let mut draw = Draw(seed);
    (0..count)
        .map(|_| {
            let templates: Vec<Value> = (0..1 + draw.below(3)).map(|_| entry(&mut draw, 0)).collect();
            (0..1 + draw.below(6))
                .map(|_| {
                    let template = draw.pick(&templates).clone();
                    if draw.below(3) == 0 { template } else { reshaped(&mut draw, &template, None) }
                })
                .collect()
        })
        .collect()
}

const ROUTES: [(&str, bool); 3] = [("DREP-JSON-002", false), ("DREP-IPC-003", true), ("DREP-PACKAGE-SAVE-009", true)];
const SETTINGS: [(ExportContext, bool); 6] = [
    (ExportContext::PublicReport, false),
    (ExportContext::PublicExample, false),
    (ExportContext::SharedModel, false),
    (ExportContext::DownstreamTool, false),
    (ExportContext::LocalPrivate, false),
    (ExportContext::LocalPrivate, true),
];

fn sorted_lines(controlled: &ControlledExport) -> Vec<String> {
    let mut lines: Vec<String> = controlled.records.iter().map(|record| record.digest_line()).collect();
    lines.sort_by(|a, b| utf16_cmp(a, b));
    lines
}

/// Compares the fast path merged with its skeleton against the walker over the whole document.
fn compare(name: &str, entries: &[Value], failures: &mut Vec<String>) -> usize {
    let mut compared = 0;
    // The member at the root and beneath a record; the skeleton holding some entries itself.
    for (segments, member) in [(vec!["rows"], "$.rows"), (vec!["outer", "rows"], "$.outer.rows")] {
        let split = entries.len() / 2;
        let build = |list: &[Value]| {
            let mut root = json!({"title": "invented", "meta": {"note": "invented"}});
            let mut rows = json!({ "rows": list });
            if segments.len() == 2 {
                rows = json!({ "outer": rows });
            }
            root.as_object_mut().unwrap().extend(rows.as_object().unwrap().clone());
            root
        };
        let whole = build(entries);
        let skeleton = build(&entries[..split]);
        for (route_id, lossless) in ROUTES {
            for (context, intent) in SETTINGS {
                let request = request(route_id, context, intent, lossless);
                let counted = [member];
                let modes: [Records<'_>; 6] =
                    [Records::All, Records::Counted(&counted), Records::Blocking(0), Records::Blocking(1), Records::Blocking(2), Records::Blocking(3)];
                for records in modes {
                    let where_ = format!("{name} {member} {route_id} {context} {intent} {records:?}");
                    let walked = control_route(Content::Value(&whole), &request, records, true).unwrap();
                    let fast = control_fixed_member(&skeleton, &segments, &entries[split..], split, &request, records);
                    let merged = match (records, fast) {
                        // A control that keeps every record cannot take a member's counts: the
                        // member's control is refused, and so is a merge into such a skeleton.
                        (Records::All, Err(MemberError::RecordsNotCounted)) => {
                            let skeleton_all = control_route(Content::Value(&skeleton), &request, records, false).unwrap();
                            if merge_members(skeleton_all, Vec::new()) != Err(MemberError::RecordsNotCounted) {
                                failures.push(format!("{where_}: a merge into a skeleton keeping every record was not refused"));
                            }
                            compared += 1;
                            continue;
                        }
                        (_, Ok(fast)) => merge_members(control_route(Content::Value(&skeleton), &request, records, false).unwrap(), vec![fast]),
                        (_, Err(error)) => {
                            failures.push(format!("{where_}: {error}"));
                            continue;
                        }
                    };
                    let merged = match merged {
                        Ok(merged) => merged,
                        Err(error) => {
                            failures.push(format!("{where_}: {error}"));
                            continue;
                        }
                    };
                    let mut differences = Vec::new();
                    if merged.summary != walked.summary || merged.tally != walked.tally {
                        differences.push("counts");
                    }
                    if sorted_lines(&merged) != sorted_lines(&walked) {
                        differences.push("records");
                    }
                    let mut merged_counts = merged.member_counts.clone();
                    let mut walked_counts = walked.member_counts.clone();
                    merged_counts.sort_by_key(|count| serde_json::to_string(count).unwrap());
                    walked_counts.sort_by_key(|count| serde_json::to_string(count).unwrap());
                    if merged_counts != walked_counts {
                        differences.push("member counts");
                    }
                    if (merged.blocked, merged.decisions_block, merged.materialization_withheld) != (walked.blocked, walked.decisions_block, walked.materialization_withheld) {
                        differences.push("blocked or withheld");
                    }
                    if merged.controlled_copy_differs != walked.controlled_copy_differs {
                        differences.push("controlled_copy_differs");
                    }
                    if merged.admits_content_unchanged() != walked.admits_content_unchanged() {
                        differences.push("admits_content_unchanged");
                    }
                    if merged.reserved_name_paths != walked.reserved_name_paths {
                        differences.push("reserved names");
                    }
                    // The merged control builds no payload (the native side holds the content);
                    // the content may leave unchanged exactly when the walker's copy is the
                    // content, which the walker's payload digest shows.
                    if merged.admits_content_unchanged() && walked.payload.as_ref() != Some(&whole) {
                        differences.push("an unchanged admission where the walker's copy differs");
                    }
                    if !differences.is_empty() {
                        failures.push(format!("{where_}: {differences:?}"));
                    }
                    compared += 1;
                }
            }
        }
    }
    compared
}

#[test]
fn the_second_rounds_reproductions_are_caught() {
    let route_item = |value: &str| json!({"value": value, "privacy_classification": "private_project_data", "redistribution_status": "private_only"});
    let cases = [
        ("notes", vec![json!({"note": "[REDACTED]"}), json!({"note": "private-secret-value"})]),
        ("scalars", vec![json!("[REDACTED]"), json!("private-secret-value")]),
        ("route items", vec![route_item("[REDACTED]"), route_item("private-secret-value")]),
    ];
    let mut failures = Vec::new();
    for (name, entries) in &cases {
        // Each entry alone, then the marker before the private value, as reported.
        let skeleton = json!({"rows": []});
        for context in [ExportContext::PublicReport, ExportContext::PublicExample, ExportContext::SharedModel, ExportContext::DownstreamTool] {
            let request = request("DREP-JSON-002", context, false, false);
            let fast = control_fixed_member(&skeleton, &["rows"], entries, 0, &request, Records::Counted(&["$.rows"])).unwrap();
            let merged = merge_members(control_route(Content::Value(&skeleton), &request, Records::Counted(&["$.rows"]), false).unwrap(), vec![fast]).unwrap();
            let whole = json!({ "rows": entries });
            let walked = control_route(Content::Value(&whole), &request, Records::All, true).unwrap();
            assert!(walked.controlled_copy_differs, "{name} {context}: the walker redacts the private value");
            if merged.controlled_copy_differs != walked.controlled_copy_differs || merged.admits_content_unchanged() {
                failures.push(format!("{name} {context}"));
            }
        }
        compare(name, entries, &mut failures);
    }
    assert!(failures.is_empty(), "{failures:#?}");
}

#[test]
fn the_fast_path_merged_with_its_skeleton_is_the_walker_on_generated_members() {
    let mut failures = Vec::new();
    let mut compared = 0;
    let mut members_tried = 0;
    for seed in [0x5EED_0001_u64, 0x5EED_0002, 0x5EED_0003, 0x5EED_0004] {
        for (index, entries) in members(seed, 60).iter().enumerate() {
            compared += compare(&format!("seed {seed:#x} member {index}"), entries, &mut failures);
            members_tried += 1;
        }
    }
    assert!(failures.is_empty(), "{} differences, first {:#?}", failures.len(), &failures[..failures.len().min(8)]);
    assert_eq!(members_tried, 240);
    assert_eq!(compared, 240 * 2 * 3 * 6 * 6);
}
