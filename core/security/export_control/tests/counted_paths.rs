//! Counted members name nodes, never written paths. For payloads in which two different nodes
//! write one path (member names holding a dot, a bracket or a quote, the projector's key prefix,
//! the empty name, at several depths), the counted member's records are exactly the TypeScript's
//! per-value decisions inside that member: the TypeScript's control of the payload less its
//! control of the payload with the member emptied (`counted_cases` in
//! `native_parity_vectors.json`). Every other decision keeps its concrete record. On the generic
//! route in every setting and on route 010 with and without the release intent, in every records
//! mode. Where a case also names members inside the member (`also`), the member and those inside
//! it are counted together, in either order, and everything inside is counted under the
//! enclosing member and nothing under the members inside it.
//!
//! Run: `cargo test --manifest-path core/security/export_control/Cargo.toml --test counted_paths`.
//! Invented data only.

mod common;

use common::*;
use open_pipe_stress_export_control::{control_route, control_user_released_report_package_request, Action, Content, ControlledExport, Records};
use serde_json::{json, Value};
use std::collections::BTreeMap;

type Counts = BTreeMap<(String, String), u64>;

fn counts_of(rows: &Value) -> Counts {
    list(rows, "tally").iter().map(|row| ((row[0].as_str().unwrap().to_owned(), row[1].as_str().unwrap().to_owned()), row[2].as_u64().unwrap())).collect()
}

fn tally_counts(controlled: &ControlledExport) -> Counts {
    controlled.tally.entries().into_iter().map(|(action, reason, count)| ((action.as_str().to_owned(), reason.as_str().to_owned()), count)).collect()
}

/// The decisions the full control has and the emptied one does not, by action and reason.
fn inside(full: &Counts, emptied: &Counts) -> Counts {
    full.iter()
        .filter_map(|(key, count)| {
            let delta = count - emptied.get(key).copied().unwrap_or(0);
            (delta > 0).then(|| (key.clone(), delta))
        })
        .collect()
}

fn check(where_: &str, input: &Value, vector: &Value, member: &str, also: &[String], control: &dyn Fn(Records<'_>) -> ControlledExport, failures: &mut Vec<String>) {
    let full = counts_of(&vector["full"]["tally"]);
    let expected = inside(&full, &counts_of(&vector["emptied_tally"]));
    let all = control(Records::All);
    for difference in outcome_differences(&all, input, &vector["full"]) {
        failures.push(format!("{where_} All: {difference}"));
    }
    // The member first and the members inside it after, then the other way round.
    let mut first: Vec<&str> = vec![member];
    first.extend(also.iter().map(String::as_str));
    let mut last: Vec<&str> = also.iter().map(String::as_str).collect();
    last.push(member);
    let orders = if also.is_empty() { vec![first] } else { vec![first, last] };
    let want: Counts = expected.iter().filter(|((action, _), _)| action == "include" || action == "warning_only").map(|(key, count)| (key.clone(), *count)).collect();
    let mut counted = None;
    for members in orders {
        let control = control(Records::Counted(&members));
        let mut got: Counts = BTreeMap::new();
        for count in &control.member_counts {
            if count.member != member {
                failures.push(format!("{where_} Counted {members:?}: {} counted under {}, inside {member}", count.count, count.member));
                continue;
            }
            *got.entry((count.action.as_str().to_owned(), count.reason_code.as_str().to_owned())).or_insert(0) += count.count;
        }
        if got != want {
            failures.push(format!("{where_} Counted {members:?}: member counts {got:?}, the TypeScript's decisions inside the member {want:?}"));
        }
        counted.get_or_insert((control, got));
    }
    let (counted, got) = counted.expect("one order at least");
    // Every decision not counted keeps its concrete record.
    let mut concrete: Counts = BTreeMap::new();
    for record in &counted.records {
        *concrete.entry((record.action.as_str().to_owned(), record.reason_code.as_str().to_owned())).or_insert(0) += 1;
    }
    let mut rest = tally_counts(&counted);
    for (key, count) in &got {
        *rest.get_mut(key).expect("a counted decision is in the tally") -= count;
    }
    rest.retain(|_, count| *count > 0);
    if concrete != rest {
        failures.push(format!("{where_} Counted: concrete records {concrete:?}, uncounted decisions {rest:?}"));
    }
    if tally_counts(&counted) != full {
        failures.push(format!("{where_} Counted: the counts are not the TypeScript's"));
    }
    for bound in 0..=3usize {
        let bounded = control(Records::Blocking(bound));
        if tally_counts(&bounded) != full {
            failures.push(format!("{where_} Blocking({bound}): counts"));
        }
        let blocks = full.iter().filter(|((action, _), _)| action == "block_export").map(|(_, count)| *count).sum::<u64>() as usize;
        if bounded.records.len() != bound.min(blocks) || bounded.records.iter().any(|record| record.action != Action::BlockExport) {
            failures.push(format!("{where_} Blocking({bound}): records"));
        }
    }
}

#[test]
fn counted_members_hold_exactly_the_decisions_inside_their_node() {
    let vectors = parse(PARITY_VECTORS);
    let cases = list(&vectors["counted_cases"], "counted cases");
    assert!(cases.len() >= 10);
    let settings = settings(&vectors);
    let model = json!({});
    let mut failures = Vec::new();
    let mut compared = 0;
    let mut overlapping = 0;
    for case in cases {
        let payload = &case["payload"];
        let member = case["member"].as_str().unwrap();
        let also: Vec<String> = case.get("also").map_or_else(Vec::new, |also| list(also, "also").iter().map(|path| path.as_str().unwrap().to_owned()).collect());
        overlapping += usize::from(!also.is_empty());
        for ((context, intent), vector) in zip_exact(&settings, list(&case["route"], member), member) {
            let control = |records: Records<'_>| control_route(Content::Value(payload), &request("DREP-IPC-003", *context, *intent, false), records, true).unwrap();
            check(&format!("{member} {context} {intent}"), payload, vector, member, &also, &control, &mut failures);
            compared += 1;
        }
        // On route 010 the payload is the request: the member is beneath `$.request`.
        let beneath = |path: &str| format!("$.request{}", &path[1..]);
        let release_member = beneath(member);
        let release_also: Vec<String> = also.iter().map(|path| beneath(path)).collect();
        for (intent, vector) in zip_exact(&[false, true], list(&case["user_release"], member), member) {
            let control = |records: Records<'_>| {
                control_user_released_report_package_request(Content::Value(payload), Content::Value(&model), *intent, records, true).unwrap()
            };
            check(&format!("{release_member} route 010 {intent}"), payload, vector, &release_member, &release_also, &control, &mut failures);
            compared += 1;
        }
    }
    assert!(failures.is_empty(), "{} differences: {failures:#?}", failures.len());
    assert_eq!(compared, cases.len() * 8);
    assert!(overlapping >= 2, "overlapping members are among the cases");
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

#[test]
fn the_root_counted_on_route_010_counts_nothing() {
    // Route 010's paths start at `$.request` and `$.model`: `$` names no node it screens.
    let request = json!({"rows": [1, 2], "note": "invented"});
    let model = json!({"rows": [3]});
    for intent in [false, true] {
        let counted = control_user_released_report_package_request(Content::Value(&request), Content::Value(&model), intent, Records::Counted(&["$"]), false).unwrap();
        let all = control_user_released_report_package_request(Content::Value(&request), Content::Value(&model), intent, Records::All, false).unwrap();
        assert!(counted.member_counts.is_empty() && counted.unparsed_members.is_empty(), "{intent}");
        assert_eq!(counted.records, all.records, "{intent}");
    }
}
