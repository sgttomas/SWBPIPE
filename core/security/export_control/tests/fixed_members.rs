//! The counted members of a report input placed natively (result rows, row references, result
//! diagnostics): for every committed render input and every setting,
//!
//! - the fast path (`control_fixed_member`, each distinct entry shape decided once by this
//!   crate's walker and counted per entry) gives exactly the TypeScript's
//!   `controlRouteExport(full) − controlRouteExport(skeleton)`
//!   (`fixtures/redaction_export_controls/native_member_count_vectors.json`);
//! - the walker over the whole input less the walker over the skeleton gives the same, decision
//!   for decision (the digest of the decisions the whole input has and the skeleton does not);
//! - the skeleton's control merged with the members' (`merge_members`) is the walker's control of
//!   the whole input with the same members counted, record for record and count for count;
//! - and each member's entries have the leaf counts the plan states (9 per result row, 18 per row
//!   reference, 17 per result diagnostic), confirmed on the two standing witnesses.
//!
//! Run: `cargo test --manifest-path core/security/export_control/Cargo.toml --test fixed_members`.
//! Invented data only.

mod common;
#[path = "common/witnesses.rs"]
mod witnesses;

use common::*;
use open_pipe_stress_export_control::vocab::utf16_cmp;
use open_pipe_stress_export_control::{
    control_fixed_member, control_route, control_user_released_report_package_request, merge_members, Action, Content, DecisionRecord, ExportContext,
    Records, Tally,
};
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use std::collections::BTreeMap;

const ROUTE: &str = "DREP-IPC-003";
const MEMBERS: [&str; 3] = ["$.result_rows", "$.calculation_report.result_export_refs", "$.report_sections.diagnostics"];

fn segments(member: &Value) -> Vec<String> {
    member.as_array().unwrap().iter().map(|segment| segment.as_str().unwrap().to_owned()).collect()
}

fn member_list<'a>(input: &'a Value, path: &[String]) -> &'a Vec<Value> {
    path.iter()
        .fold(input, |node, key| node.get(key.as_str()).unwrap_or_else(|| panic!("no member {key} on the way to {path:?}")))
        .as_array()
        .expect("a member list")
}

fn skeleton_of(input: &Value, members: &[Vec<String>]) -> Value {
    let mut skeleton = input.clone();
    for path in members {
        let (last, parents) = path.split_last().unwrap();
        let parent = parents.iter().fold(&mut skeleton, |node, key| &mut node[key.as_str()]);
        parent[last.as_str()] = json!([]);
    }
    skeleton
}

fn digest_of(lines: &[String]) -> String {
    let mut lines = lines.to_vec();
    lines.sort_by(|a, b| utf16_cmp(a, b));
    format!("{:x}", Sha256::digest(lines.join("\n").as_bytes()))
}

/// The decision lines of `full` that `skeleton` does not have, as a multiset difference.
fn added(full: &[DecisionRecord], skeleton: &[DecisionRecord]) -> Vec<String> {
    let mut remaining: BTreeMap<String, usize> = BTreeMap::new();
    for record in skeleton {
        *remaining.entry(record.digest_line()).or_insert(0) += 1;
    }
    let mut added = Vec::new();
    for record in full {
        let line = record.digest_line();
        match remaining.get_mut(&line) {
            Some(left) if *left > 0 => *left -= 1,
            _ => added.push(line),
        }
    }
    assert!(remaining.values().all(|left| *left == 0), "the skeleton decides nothing the input does not");
    added
}

fn difference(full: &Tally, skeleton: &Tally) -> Value {
    let mut rows = Vec::new();
    for (action, reason, count) in full.entries() {
        let delta = count - skeleton.count(action, reason);
        if delta > 0 {
            rows.push(json!([action.as_str(), reason.as_str(), delta]));
        }
    }
    rows.sort_by_key(Value::to_string);
    Value::Array(rows)
}

fn vector_difference(full: &Value, skeleton: &Value) -> Value {
    let base: BTreeMap<String, u64> = skeleton.as_array().unwrap().iter().map(|row| (format!("{}/{}", row[0], row[1]), row[2].as_u64().unwrap())).collect();
    let mut rows = Vec::new();
    for row in full.as_array().unwrap() {
        let delta = row[2].as_u64().unwrap() - base.get(&format!("{}/{}", row[0], row[1])).copied().unwrap_or(0);
        if delta > 0 {
            rows.push(json!([row[0], row[1], delta]));
        }
    }
    rows.sort_by_key(Value::to_string);
    Value::Array(rows)
}

fn sorted_records(mut records: Vec<DecisionRecord>) -> Vec<DecisionRecord> {
    records.sort_by(|a, b| utf16_cmp(&a.digest_line(), &b.digest_line()));
    records
}

#[test]
fn the_fast_path_is_the_typescripts_difference_and_the_walkers() {
    let vectors = parse(MEMBER_VECTORS);
    let members: Vec<Vec<String>> = vectors["members"].as_array().unwrap().iter().map(segments).collect();
    assert_eq!(members.len(), 3);
    let inputs = vectors["inputs"].as_array().unwrap();
    assert_eq!(inputs.len(), 26);
    let mut compared = 0;
    for entry in inputs {
        let file = entry["file"].as_str().unwrap();
        let fixture = witnesses::witness(file);
        let input = at(&fixture, entry["pointer"].as_array().unwrap());
        let skeleton = skeleton_of(input, &members);
        let entries: Vec<usize> = members.iter().map(|path| member_list(input, path).len()).collect();
        assert_eq!(json!(entries), entry["entries"], "{file}");
        let settings = settings(&vectors);
        for ((context, intent), vector) in zip_exact(&settings, list(&entry["settings"], file), file) {
            let where_ = format!("{file} {context} {intent}");
            let request = request(ROUTE, *context, *intent, true);

            // The fast path.
            let controls: Vec<_> = members
                .iter()
                .map(|path| {
                    let path_refs: Vec<&str> = path.iter().map(String::as_str).collect();
                    control_fixed_member(&skeleton, &path_refs, member_list(input, path), 0, &request).unwrap_or_else(|error| panic!("{where_}: {error}"))
                })
                .collect();
            let mut fast_tally_rows: BTreeMap<String, u64> = BTreeMap::new();
            for control in &controls {
                for (action, reason, count) in control.tally.entries() {
                    *fast_tally_rows.entry(format!("[\"{}\",\"{}\"]", action.as_str(), reason.as_str())).or_insert(0) += count;
                }
            }
            let fast_rows = {
                let mut rows: Vec<Value> = fast_tally_rows
                    .iter()
                    .map(|(key, count)| {
                        let pair: Vec<String> = serde_json::from_str(key).unwrap();
                        json!([pair[0], pair[1], count])
                    })
                    .collect();
                rows.sort_by_key(Value::to_string);
                Value::Array(rows)
            };
            let typescript = vector_difference(&vector["full"]["tally"], &vector["skeleton"]["tally"]);
            assert_eq!(fast_rows, typescript, "{where_}: the fast path against the TypeScript's difference");

            // The walker over the whole input and the skeleton.
            let full = control_all(input, ROUTE, *context, *intent, true);
            let bare = control_all(&skeleton, ROUTE, *context, *intent, true);
            assert_eq!(summary_value(&full), vector["full"]["summary"], "{where_}");
            assert_eq!(summary_value(&bare), vector["skeleton"]["summary"], "{where_}");
            assert_eq!(json!(full.blocked), vector["full"]["blocked"], "{where_}");
            assert_eq!(json!(bare.blocked), vector["skeleton"]["blocked"], "{where_}");
            assert_eq!(payload_digest(&full), vector["full"]["payload_sha256"], "{where_}");
            assert_eq!(payload_digest(&bare), vector["skeleton"]["payload_sha256"], "{where_}");
            assert_eq!(difference(&full.tally, &bare.tally), typescript, "{where_}: the walker's difference");
            let added = added(&full.records, &bare.records);
            assert_eq!(json!(digest_of(&added)), vector["member_decisions_sha256"], "{where_}: the member decisions");

            // The skeleton's control merged with the members' is the walker's control of the
            // whole input with the same members counted.
            let counted = control_route(Content::Value(input), &request, Records::Counted(&MEMBERS), false).unwrap();
            let bare_counted = control_route(Content::Value(&skeleton), &request, Records::Counted(&MEMBERS), false).unwrap();
            let merged = merge_members(bare_counted, controls).unwrap();
            assert_eq!(merged.summary, counted.summary, "{where_}");
            assert_eq!(merged.tally, counted.tally, "{where_}");
            assert_eq!((merged.blocked, merged.materialization_withheld, merged.decisions_block), (counted.blocked, counted.materialization_withheld, counted.decisions_block), "{where_}");
            assert_eq!(merged.controlled_copy_differs, counted.controlled_copy_differs, "{where_}");
            assert_eq!(sorted_records(merged.records.clone()), sorted_records(counted.records.clone()), "{where_}");
            let mut merged_counts = merged.member_counts.clone();
            let mut counted_counts = counted.member_counts.clone();
            merged_counts.sort_by_key(|count| serde_json::to_string(count).unwrap());
            counted_counts.sort_by_key(|count| serde_json::to_string(count).unwrap());
            assert_eq!(merged_counts, counted_counts, "{where_}");
            // Counting changes no count: the members' inclusions and warnings are counted, never
            // recorded, and every other decision keeps its record.
            assert!(counted.records.iter().all(|record| !(MEMBERS.iter().any(|member| record.path.replace("__route_key__", "").starts_with(member))
                && matches!(record.action, Action::Include | Action::WarningOnly))));
            compared += 1;
        }
    }
    assert_eq!(compared, 26 * 6);
}

#[test]
fn each_member_entry_has_the_leaf_count_the_plan_states() {
    for file in [
        "fixtures/reports/invented/report_standing_witnesses/pressure_3_gap_unresolved.render.json",
        "fixtures/reports/invented/report_standing_witnesses/pressure_3_coupled_friction_sensitive.render.json",
    ] {
        let fixture = witnesses::witness(file);
        let input = &fixture["input"];
        let request = request(ROUTE, open_pipe_stress_export_control::ExportContext::LocalPrivate, true, true);
        for (segments, leaves) in [(vec!["result_rows"], 9), (vec!["calculation_report", "result_export_refs"], 18), (vec!["report_sections", "diagnostics"], 17)] {
            let path: Vec<String> = segments.iter().map(|s| s.to_string()).collect();
            let list = member_list(input, &path);
            let control = control_fixed_member(input, &segments, list, 0, &request).unwrap();
            assert!(control.decisions_per_shape.iter().all(|count| *count == leaves), "{file} {segments:?}: {:?}", control.decisions_per_shape);
            assert_eq!(control.summary.decision_count, leaves * list.len() as u64, "{file} {segments:?}");
            println!("{file} {segments:?}: {} entries, {} shapes, {leaves} decisions each", list.len(), control.shapes);
        }
    }
}

#[test]
fn a_member_split_between_the_skeleton_and_the_native_side_counts_once_per_member_action_and_reason() {
    // The skeleton holds the first entries of each member, the native side places the rest: the
    // merged control is the walker's over the whole input, one count record per member, action
    // and reason, summed.
    let fixture = witnesses::witness("fixtures/reports/invented/report_standing_witnesses/pressure_3_gap_unresolved.render.json");
    let input = &fixture["input"];
    for (context, intent) in [(ExportContext::LocalPrivate, true), (ExportContext::PublicReport, false)] {
        let request = request(ROUTE, context, intent, true);
        let mut skeleton = input.clone();
        let mut placed = Vec::new();
        for member in MEMBERS {
            let path: Vec<String> = member.trim_start_matches("$.").split('.').map(str::to_owned).collect();
            let entries = member_list(input, &path).clone();
            let half = entries.len() / 2;
            let (last, parents) = path.split_last().unwrap();
            let parent = parents.iter().fold(&mut skeleton, |node, key| &mut node[key.as_str()]);
            parent[last.as_str()] = Value::Array(entries[..half].to_vec());
            placed.push((path, entries[half..].to_vec(), half));
        }
        let controls = placed
            .iter()
            .map(|(path, entries, half)| {
                let refs: Vec<&str> = path.iter().map(String::as_str).collect();
                control_fixed_member(&skeleton, &refs, entries, *half, &request).unwrap()
            })
            .collect();
        let bare = control_route(Content::Value(&skeleton), &request, Records::Counted(&MEMBERS), false).unwrap();
        let merged = merge_members(bare, controls).unwrap();
        let whole = control_route(Content::Value(input), &request, Records::Counted(&MEMBERS), false).unwrap();
        assert_eq!(merged.member_counts, whole.member_counts, "{context} {intent}");
        assert_eq!(merged.tally, whole.tally, "{context} {intent}");
        assert_eq!(sorted_records(merged.records), sorted_records(whole.records), "{context} {intent}");
    }
}

#[test]
fn a_member_with_a_reserved_name_fails_closed_by_itself() {
    let skeleton = json!({"result_rows": []});
    let entries = vec![json!({"row_id": "invented", "value_text": "1"}), json!({"row_id": "invented", "__route_key__x": 1})];
    let request = request(ROUTE, ExportContext::LocalPrivate, true, true);
    let control = control_fixed_member(&skeleton, &["result_rows"], &entries, 0, &request).unwrap();
    assert_eq!(control.reserved_name_paths, ["$.result_rows[1].__route_key__x"]);
    assert_eq!(control.summary.decision_count, 1);
    assert_eq!(control.summary.blocking_count, 1);
    assert!(control.member_counts.is_empty());
    assert_eq!(
        control.records.iter().map(|record| (record.path.as_str(), record.reason_code.as_str())).collect::<Vec<_>>(),
        [("$.result_rows[1].__route_key__x", "EXPORT_INPUT_RESERVED_NAME")]
    );
    // The whole input's walker agrees.
    let whole = control_route(Content::Value(&json!({"result_rows": entries})), &request, Records::All, false).unwrap();
    assert_eq!(whole.records, control.records);
}

#[test]
fn counted_members_on_route_010_are_matched_by_node_path() {
    // Sibling members whose names hold a dot or a bracket are not inside `$.request.a`.
    let request = json!({"a": {"value": "x"}, "a.b": "y", "a[0]": "z", "ab": "w"});
    let model = json!({});
    let counted = control_user_released_report_package_request(Content::Value(&request), Content::Value(&model), true, Records::Counted(&["$.request.a"]), false).unwrap();
    let all = control_user_released_report_package_request(Content::Value(&request), Content::Value(&model), true, Records::All, false).unwrap();
    let inside = all.records.iter().filter(|record| record.path == "$.request.a" || record.path.starts_with("$.request.a.value")).count() as u64;
    assert_eq!(counted.member_counts.iter().map(|count| count.count).sum::<u64>(), inside);
    let mut outside: Vec<&str> = counted.records.iter().map(|record| record.path.as_str()).collect();
    outside.sort();
    assert_eq!(outside, ["$.request.a.b", "$.request.a[0]", "$.request.ab"]);
}
