//! A content source and the same content decoded are controlled alike, record for record and in
//! the same order, in every records mode; a source that answers for a name it does not list is
//! refused; and the bounded summary holds a bounded number of reserved-name paths.
//!
//! - Every special payload, corpus item and statement case of the corpus, and a document whose
//!   two blocking members' names order differently by UTF-16 code units (U+10000) and by bytes
//!   (U+E000), is controlled as a decoded value and through a source that walks it in UTF-16
//!   order (`common/source.rs`), on the generic route in every setting and on route 010, under
//!   `Records::All`, `Records::Counted` and `Records::Blocking(0..=3)`. A root that is not an
//!   object has no source form (`Content::Object` is an object) and is compared in `parity`.
//! - The format route reads its structural projection from the validated root members: a source
//!   that lists no member but answers a structural peek, and one that lists a member its peek
//!   denies, are refused.
//! - `Records::Blocking(n)` keeps at most `n` reserved-name paths (the first `n` in JavaScript's
//!   string order) and the exact count, over a streamed list of 101 rows.
//!
//! Run: `cargo test --manifest-path core/security/export_control/Cargo.toml --test source_walk`.
//! Invented data only.

mod common;
#[path = "common/source.rs"]
mod source;

use common::*;
use open_pipe_stress_export_control::{
    control_route, control_user_released_report_package_request, Content, ControlledExport, ExportContext, Records, RuleError,
};
use open_pipe_stress_export_decision::{Member, Peek, SourceObject, WalkStopped};
use serde_json::{json, Map, Value};
use source::ObjectSource;
use std::borrow::Cow;

const MODES: [Records<'static>; 6] =
    [Records::All, Records::Counted(&["$"]), Records::Blocking(0), Records::Blocking(1), Records::Blocking(2), Records::Blocking(3)];

fn same(where_: &str, decoded: &ControlledExport, streamed: &ControlledExport) -> Vec<String> {
    let mut found = Vec::new();
    if decoded.records != streamed.records {
        found.push(format!("{where_}: records {:?} against {:?}", decoded.records.iter().map(|r| &r.path).collect::<Vec<_>>(), streamed.records.iter().map(|r| &r.path).collect::<Vec<_>>()));
    }
    if decoded.tally != streamed.tally || decoded.summary != streamed.summary {
        found.push(format!("{where_}: counts"));
    }
    if decoded.member_counts != streamed.member_counts {
        found.push(format!("{where_}: member counts"));
    }
    if (decoded.blocked, decoded.decisions_block, decoded.materialization_withheld, decoded.controlled_copy_differs)
        != (streamed.blocked, streamed.decisions_block, streamed.materialization_withheld, streamed.controlled_copy_differs)
    {
        found.push(format!("{where_}: outcome"));
    }
    if (&decoded.reserved_name_paths, decoded.reserved_name_count) != (&streamed.reserved_name_paths, streamed.reserved_name_count) {
        found.push(format!("{where_}: reserved names"));
    }
    found
}

fn with_statement(value: &Value, members: &Value) -> Value {
    match value {
        Value::Array(items) => Value::Array(items.iter().map(|item| with_statement(item, members)).collect()),
        Value::Object(map) => {
            let mut output = Map::new();
            for (key, item) in map {
                if key == "@statement" {
                    output.extend(members.as_object().unwrap().clone());
                } else {
                    output.insert(key.clone(), with_statement(item, members));
                }
            }
            Value::Object(output)
        }
        scalar => scalar.clone(),
    }
}

/// Every object payload: the special payloads, the corpus items, the statement cases, and the
/// order-separating document.
fn payloads() -> Vec<(String, String, Value)> {
    let vectors = parse(PARITY_VECTORS);
    let corpus = parse(CORPUS);
    let mut payloads = vec![(
        "order".to_owned(),
        "DREP-JSON-002".to_owned(),
        json!({"\u{E000}": {"professional_claim": true}, "\u{10000}": {"professional_claim": true}, "\u{FFFF}": {"note": "x", "contains_payload": true}}),
    )];
    for entry in list(&vectors["special_payloads"], "special payloads") {
        payloads.push(("special".into(), entry["route_id"].as_str().unwrap().into(), entry["payload"].clone()));
    }
    for case in list(&corpus["cases"], "cases") {
        payloads.push((case["case_id"].as_str().unwrap().into(), "DREP-JSON-002".into(), json!({"item": case["item"]})));
    }
    let spec = &corpus["statement_cases"];
    for position in list(&spec["positions"], "positions") {
        for statement in list(&spec["statements"], "statements").iter().chain(list(&spec["non_statements"], "non statements")) {
            payloads.push((position["name"].as_str().unwrap().into(), "DREP-JSON-002".into(), with_statement(&position["payload"], &statement["members"])));
        }
    }
    for section in ["named_cases", "raw_cases"] {
        for case in list(&spec[section], section) {
            payloads.push((case["case_id"].as_str().unwrap().into(), "DREP-JSON-002".into(), case["payload"].clone()));
        }
    }
    payloads
}

#[test]
fn a_decoded_value_and_its_source_give_the_same_records_in_the_same_order() {
    let vectors = parse(PARITY_VECTORS);
    let settings = settings(&vectors);
    let mut failures = Vec::new();
    let mut compared = 0usize;
    let model = json!({});
    for (name, route_id, payload) in payloads() {
        let Some(map) = payload.as_object() else {
            continue; // No source form: compared as a decoded value in `parity`.
        };
        let source = ObjectSource(map);
        for records in MODES {
            for (context, intent) in &settings {
                let request = request(&route_id, *context, *intent, false);
                let decoded = control_route(Content::Value(&payload), &request, records, false).unwrap();
                let streamed = control_route(Content::Object(&source), &request, records, false).unwrap();
                failures.extend(same(&format!("{name} {route_id} {context} {intent} {records:?}"), &decoded, &streamed));
                compared += 1;
            }
            for intent in [false, true] {
                let decoded = control_user_released_report_package_request(Content::Value(&payload), Content::Value(&model), intent, records, false).unwrap();
                let streamed = control_user_released_report_package_request(Content::Object(&source), Content::Value(&model), intent, records, false).unwrap();
                failures.extend(same(&format!("{name} route 010 {intent} {records:?}"), &decoded, &streamed));
                compared += 1;
            }
        }
    }
    assert!(failures.is_empty(), "{} differences, first {:#?}", failures.len(), &failures[..failures.len().min(5)]);
    assert!(compared > 10_000, "{compared}");
}

#[test]
fn the_bounded_records_are_the_first_in_the_one_order() {
    // U+E000 sorts before U+10000 by bytes and after it by UTF-16 code units; the walk keeps the
    // UTF-16 order for both readings.
    let payload = json!({"\u{E000}": {"professional_claim": true}, "\u{10000}": {"professional_claim": true}});
    let source = ObjectSource(payload.as_object().unwrap());
    let request = request("DREP-JSON-002", ExportContext::LocalPrivate, true, false);
    for bound in 0..=3 {
        let decoded = control_route(Content::Value(&payload), &request, Records::Blocking(bound), false).unwrap();
        let streamed = control_route(Content::Object(&source), &request, Records::Blocking(bound), false).unwrap();
        assert_eq!(decoded.records, streamed.records, "bound {bound}");
        assert_eq!(decoded.summary.blocking_count, 2);
        if bound == 1 {
            assert_eq!(decoded.records[0].path, "$.__route_key__\u{10000}");
        }
    }
}

#[test]
fn bounded_reserved_records_are_the_first_reserved_paths_in_path_order() {
    // A line feed sorts before a space as a path and after it as a decision line (JSON escapes
    // it as a backslash): the bound keeps the first reserved paths by path, listed by line.
    let payload = json!({"\n": {"_route_value_record": 0}, " ": {"_route_value_record": 0}});
    let source = ObjectSource(payload.as_object().unwrap());
    let request = request("DREP-JSON-002", ExportContext::PublicReport, false, false);
    let all = control_route(Content::Value(&payload), &request, Records::All, false).unwrap();
    assert_eq!(all.reserved_name_count, 2);
    let by_path = all.reserved_name_paths.clone();
    // The two orders differ on these paths, so the test tells them apart.
    assert!(serde_json::to_string(&by_path[0]).unwrap() > serde_json::to_string(&by_path[1]).unwrap(), "{by_path:?}");
    for bound in 0..=3usize {
        let decoded = control_route(Content::Value(&payload), &request, Records::Blocking(bound), false).unwrap();
        let streamed = control_route(Content::Object(&source), &request, Records::Blocking(bound), false).unwrap();
        assert_eq!(decoded.records, streamed.records, "bound {bound}");
        assert_eq!(decoded.reserved_name_paths, streamed.reserved_name_paths, "bound {bound}");
        let kept: Vec<&str> = decoded.records.iter().map(|record| record.path.as_str()).collect();
        let mut first: Vec<&str> = by_path.iter().take(bound).map(String::as_str).collect();
        first.sort_by_key(|path| serde_json::to_string(path).unwrap());
        assert_eq!(kept, first, "bound {bound}: the first reserved paths by path, listed by decision line");
        assert_eq!(decoded.summary.blocking_count, 2, "bound {bound}");
    }
}

/// A source that lists no member and walks none, but answers a peek for a structural member.
struct Inert;

impl SourceObject for Inert {
    fn member_names(&self) -> Vec<String> {
        Vec::new()
    }
    fn peek(&self, name: &str) -> Option<Peek<'_>> {
        (name == "deliverable_id").then(|| Peek::Value(Cow::Owned(json!("invented"))))
    }
    fn walk(&self, _visit: &mut dyn FnMut(&str, Member<'_>) -> Result<(), WalkStopped>) -> Result<(), WalkStopped> {
        Ok(())
    }
}

/// A source that lists `deliverable_id` but whose peek denies it.
struct Denied;

impl SourceObject for Denied {
    fn member_names(&self) -> Vec<String> {
        vec!["deliverable_id".into()]
    }
    fn peek(&self, _name: &str) -> Option<Peek<'_>> {
        None
    }
    fn walk(&self, visit: &mut dyn FnMut(&str, Member<'_>) -> Result<(), WalkStopped>) -> Result<(), WalkStopped> {
        visit("deliverable_id", Member::Value(&json!("invented")))
    }
}

/// The second review's source: it lists and walks only `scope_items`, but answers peeks for the
/// four other structural members of a PCF export package, which it does not list.
struct UnlistedStructural;

impl SourceObject for UnlistedStructural {
    fn member_names(&self) -> Vec<String> {
        vec!["scope_items".into()]
    }
    fn peek(&self, name: &str) -> Option<Peek<'_>> {
        match name {
            "scope_items" => Some(Peek::Value(Cow::Owned(json!(["pipe-run-1"])))),
            "export_profile" => Some(Peek::Object),
            "conversion_witnesses" => Some(Peek::List),
            "document_kind" => Some(Peek::Value(Cow::Owned(json!("openpipestress.technical_preview.conservative_pcf_export_package")))),
            "deliverable_id" => Some(Peek::Value(Cow::Owned(json!("DEL-17-07")))),
            _ => None,
        }
    }
    fn walk(&self, visit: &mut dyn FnMut(&str, Member<'_>) -> Result<(), WalkStopped>) -> Result<(), WalkStopped> {
        visit("scope_items", Member::Value(&json!(["pipe-run-1"])))
    }
}

#[test]
fn unlisted_structural_answers_never_open_the_public_allowlist() {
    // The walked document is {"scope_items": ["pipe-run-1"]}: as a value it is redacted and the
    // lossless route withheld; the source that answers for unlisted members is refused.
    let request = request("DOTH-FORMAT-003", ExportContext::PublicReport, false, true);
    let refused = control_route(Content::Object(&UnlistedStructural), &request, Records::All, false);
    assert!(matches!(refused, Err(RuleError::ContentSourceInconsistent { .. })), "{refused:?}");
    let walked = json!({"scope_items": ["pipe-run-1"]});
    let decoded = control_route(Content::Value(&walked), &request, Records::All, false).unwrap();
    assert!(decoded.blocked && decoded.materialization_withheld);
    assert_eq!(
        decoded.records.iter().map(|record| (record.path.as_str(), record.action.as_str(), record.reason_code.as_str())).collect::<Vec<_>>(),
        [("$.__route_key__scope_items[0]", "redact_value", "REDISTRIBUTION_STATUS_UNKNOWN")]
    );
}

#[test]
fn the_format_route_reads_only_validated_members() {
    for context in [ExportContext::LocalPrivate, ExportContext::PublicReport] {
        let request = request("DOTH-FORMAT-003", context, true, false);
        for (name, source) in [("inert", &Inert as &dyn SourceObject), ("denied", &Denied)] {
            let refused = control_route(Content::Object(source), &request, Records::All, false);
            assert!(matches!(refused, Err(RuleError::ContentSourceInconsistent { .. })), "{name} {context}: {refused:?}");
        }
    }
    // A conforming source of a format document is controlled as the document is.
    let vectors = parse(PARITY_VECTORS);
    let document = list(&vectors["special_payloads"], "special payloads")
        .iter()
        .find(|entry| entry["route_id"] == "DOTH-FORMAT-003")
        .expect("a format document among the special payloads")["payload"]
        .clone();
    let source = ObjectSource(document.as_object().unwrap());
    let request = request("DOTH-FORMAT-003", ExportContext::PublicReport, false, false);
    let decoded = control_route(Content::Value(&document), &request, Records::All, false).unwrap();
    let streamed = control_route(Content::Object(&source), &request, Records::All, false).unwrap();
    assert_eq!(decoded.records, streamed.records);
    assert!(decoded.records.iter().any(|record| record.reason_code.as_str() == "SAFE_PUBLIC_METADATA"), "the structural projection applied");
}

#[test]
fn the_bounded_summary_keeps_a_bounded_number_of_reserved_paths() {
    let rows: Vec<Value> = (0..101).map(|_| json!({"_route_value_record": true})).collect();
    let payload = json!({ "rows": rows });
    let source = ObjectSource(payload.as_object().unwrap());
    let request = request("DREP-PACKAGE-SAVE-009", ExportContext::LocalPrivate, true, true);
    let all = control_route(Content::Object(&source), &request, Records::All, false).unwrap();
    assert_eq!((all.reserved_name_count, all.reserved_name_paths.len(), all.summary.blocking_count), (101, 101, 101));
    for bound in [0usize, 2] {
        for content in [Content::Object(&source), Content::Value(&payload)] {
            let bounded = control_route(content, &request, Records::Blocking(bound), false).unwrap();
            assert_eq!(bounded.reserved_name_count, 101, "bound {bound}");
            assert_eq!(bounded.reserved_name_paths, all.reserved_name_paths[..bound].to_vec(), "bound {bound}");
            assert_eq!(bounded.records.len(), bound, "bound {bound}");
            assert_eq!(bounded.summary.blocking_count, 101, "bound {bound}");
            assert!(bounded.blocked && bounded.decisions_block);
        }
    }
    assert_eq!(&all.reserved_name_paths[..3], &["$.rows[0]._route_value_record", "$.rows[100]._route_value_record", "$.rows[10]._route_value_record"]);
}
