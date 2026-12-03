//! The counted members of a report input placed natively (result rows, row references, result
//! diagnostics): for every committed render input the parity vectors inventory
//! (`fixtures/redaction_export_controls/native_parity_vectors.json`, `render_inputs`) and every
//! setting,
//!
//! - the skeleton's control merged with the members' fast-path controls (`control_fixed_member`,
//!   each distinct entry shape decided once by this crate's walker and counted per entry;
//!   `merge_members`) is the walker's control of the whole input with the same members counted,
//!   record for record and count for count, under `Records::Counted` and `Records::Blocking(n)`;
//! - the members' tallies are the walker's tally of the whole input less its tally of the
//!   skeleton, decision for decision;
//! - and the walker over the whole input is the TypeScript's `controlRouteExport` on the same
//!   input, which `tests/parity.rs` holds on these same inputs (`every_committed_render_input`),
//!   so the merged control is the TypeScript's too.
//!
//! Each member's entries have the leaf counts the plan states (9 per result row, 18 per row
//! reference, 17 per result diagnostic), confirmed on the two standing witnesses.
//!
//! Run: `cargo test --manifest-path core/security/export_control/Cargo.toml --test fixed_members`.
//! Invented data only.

mod common;
#[path = "common/witnesses.rs"]
mod witnesses;

use common::*;
use open_pipe_stress_export_control::vocab::utf16_cmp;
use open_pipe_stress_export_control::{control_fixed_member, control_route, merge_members, Action, Content, DecisionRecord, ExportContext, Records, Tally};
use serde_json::{json, Value};
use std::collections::BTreeMap;

const ROUTE: &str = "DREP-IPC-003";
const MEMBERS: [&str; 3] = ["$.result_rows", "$.calculation_report.result_export_refs", "$.report_sections.diagnostics"];
const SEGMENTS: [&[&str]; 3] = [&["result_rows"], &["calculation_report", "result_export_refs"], &["report_sections", "diagnostics"]];

fn member_list<'a>(input: &'a Value, path: &[&str]) -> &'a Vec<Value> {
    path.iter()
        .fold(input, |node, key| node.get(*key).unwrap_or_else(|| panic!("no member {key} on the way to {path:?}")))
        .as_array()
        .expect("a member list")
}

/// `input` with the first `kept(n)` entries of each member kept, `n` its length.
fn skeleton_of(input: &Value, kept: impl Fn(usize) -> usize) -> (Value, Vec<usize>) {
    let mut skeleton = input.clone();
    let mut splits = Vec::new();
    for path in SEGMENTS {
        let (last, parents) = path.split_last().unwrap();
        let parent = parents.iter().fold(&mut skeleton, |node, key| &mut node[*key]);
        let entries = parent[*last].as_array().unwrap().clone();
        let split = kept(entries.len());
        parent[*last] = Value::Array(entries[..split].to_vec());
        splits.push(split);
    }
    (skeleton, splits)
}

fn sorted_records(mut records: Vec<DecisionRecord>) -> Vec<DecisionRecord> {
    records.sort_by(|a, b| utf16_cmp(&a.digest_line(), &b.digest_line()));
    records
}

fn sorted_counts(controlled: &open_pipe_stress_export_control::ControlledExport) -> Vec<String> {
    let mut counts: Vec<String> = controlled.member_counts.iter().map(|count| serde_json::to_string(count).unwrap()).collect();
    counts.sort();
    counts
}

fn difference(full: &Tally, skeleton: &Tally) -> BTreeMap<String, u64> {
    full.entries()
        .into_iter()
        .filter_map(|(action, reason, count)| {
            let delta = count - skeleton.count(action, reason);
            (delta > 0).then(|| (format!("{}/{}", action.as_str(), reason.as_str()), delta))
        })
        .collect()
}

#[test]
fn the_fast_path_merged_with_its_skeleton_is_the_walker_on_every_committed_render_input() {
    let vectors = parse(PARITY_VECTORS);
    let inputs = list(&vectors["render_inputs"], "render inputs");
    assert_eq!(inputs.len(), 27);
    let settings = settings(&vectors);
    let mut compared = 0;
    for entry in inputs {
        let file = entry["file"].as_str().unwrap();
        let fixture = witnesses::witness(file);
        let input = at(&fixture, entry["pointer"].as_array().unwrap());
        // The whole member placed natively, and a member split between the two sides.
        for kept in [(|_| 0) as fn(usize) -> usize, |n| n / 2] {
            let (skeleton, splits) = skeleton_of(input, kept);
            for (context, intent) in &settings {
                let request = request(ROUTE, *context, *intent, true);
                for records in [Records::Counted(&MEMBERS), Records::Blocking(0), Records::Blocking(2), Records::Blocking(50)] {
                    let where_ = format!("{file} {context} {intent} {records:?} kept {splits:?}");
                    let controls: Vec<_> = SEGMENTS
                        .iter()
                        .zip(&splits)
                        .map(|(path, split)| {
                            control_fixed_member(&skeleton, path, &member_list(input, path)[*split..], *split, &request, records)
                                .unwrap_or_else(|error| panic!("{where_}: {error}"))
                        })
                        .collect();
                    let whole = control_route(Content::Value(input), &request, records, false).unwrap();
                    let bare = control_route(Content::Value(&skeleton), &request, records, false).unwrap();
                    // The members' decisions are the whole input's less the skeleton's.
                    let mut fast: BTreeMap<String, u64> = BTreeMap::new();
                    for control in &controls {
                        for (action, reason, count) in control.tally.entries() {
                            *fast.entry(format!("{}/{}", action.as_str(), reason.as_str())).or_insert(0) += count;
                        }
                    }
                    if whole.reserved_name_count == 0 {
                        assert_eq!(fast, difference(&whole.tally, &bare.tally), "{where_}: the fast path against the walker's difference");
                    }
                    let merged = merge_members(bare, controls).unwrap_or_else(|error| panic!("{where_}: {error}"));
                    assert_eq!(merged.summary, whole.summary, "{where_}");
                    assert_eq!(merged.tally, whole.tally, "{where_}");
                    assert_eq!(
                        (merged.blocked, merged.materialization_withheld, merged.decisions_block),
                        (whole.blocked, whole.materialization_withheld, whole.decisions_block),
                        "{where_}"
                    );
                    assert_eq!(merged.controlled_copy_differs, whole.controlled_copy_differs, "{where_}");
                    assert_eq!(merged.admits_content_unchanged(), whole.admits_content_unchanged(), "{where_}");
                    assert_eq!(sorted_records(merged.records.clone()), sorted_records(whole.records.clone()), "{where_}");
                    assert_eq!(sorted_counts(&merged), sorted_counts(&whole), "{where_}");
                    assert_eq!(merged.decided_for, whole.decided_for, "{where_}");
                    if let Records::Counted(_) = records {
                        // Counting changes no count: the members' inclusions and warnings are
                        // counted, never recorded, and every other decision keeps its record.
                        assert!(whole.records.iter().all(|record| !(MEMBERS.iter().any(|member| record.path.replace("__route_key__", "").starts_with(member))
                            && matches!(record.action, Action::Include | Action::WarningOnly))));
                    }
                    compared += 1;
                }
            }
        }
    }
    assert_eq!(compared, 27 * 2 * 6 * 4);
}

#[test]
fn each_member_entry_has_the_leaf_count_the_plan_states() {
    for file in [
        "fixtures/reports/invented/report_standing_witnesses/pressure_3_gap_unresolved.render.json",
        "fixtures/reports/invented/report_standing_witnesses/pressure_3_coupled_friction_sensitive.render.json",
    ] {
        let fixture = witnesses::witness(file);
        let input = &fixture["input"];
        let (skeleton, _) = skeleton_of(input, |_| 0);
        let request = request(ROUTE, ExportContext::LocalPrivate, true, true);
        for (segments, leaves) in SEGMENTS.iter().zip([9, 18, 17]) {
            let list = member_list(input, segments);
            let control = control_fixed_member(&skeleton, segments, list, 0, &request, Records::Counted(&MEMBERS)).unwrap();
            assert!(control.decisions_per_shape.iter().all(|count| *count == leaves), "{file} {segments:?}: {:?}", control.decisions_per_shape);
            assert_eq!(control.summary.decision_count, leaves * list.len() as u64, "{file} {segments:?}");
            println!("{file} {segments:?}: {} entries, {} shapes, {leaves} decisions each", list.len(), control.shapes);
        }
    }
}

#[test]
fn a_member_with_a_reserved_name_fails_closed_by_itself() {
    let skeleton = json!({"result_rows": []});
    let entries = vec![json!({"row_id": "invented", "value_text": "1"}), json!({"row_id": "invented", "__route_key__x": 1})];
    let request = request(ROUTE, ExportContext::LocalPrivate, true, true);
    let control = control_fixed_member(&skeleton, &["result_rows"], &entries, 0, &request, Records::Counted(&["$.result_rows"])).unwrap();
    assert_eq!(control.reserved_name_paths, ["$.result_rows[1].__route_key__x"]);
    assert_eq!(control.summary.decision_count, 1);
    assert_eq!(control.summary.blocking_count, 1);
    assert!(control.member_counts.is_empty());
    assert_eq!(
        control.records.iter().map(|record| (record.path.as_str(), record.reason_code.as_str())).collect::<Vec<_>>(),
        [("$.result_rows[1].__route_key__x", "EXPORT_INPUT_RESERVED_NAME")]
    );
    // The whole input's walker agrees, and so does the merge.
    let whole = control_route(Content::Value(&json!({"result_rows": entries})), &request, Records::Counted(&["$.result_rows"]), false).unwrap();
    assert_eq!(whole.records, control.records);
    let bare = control_route(Content::Value(&skeleton), &request, Records::Counted(&["$.result_rows"]), false).unwrap();
    let merged = merge_members(bare, vec![control]).unwrap();
    assert_eq!((merged.records, merged.tally, merged.reserved_name_paths), (whole.records, whole.tally, whole.reserved_name_paths));
}
