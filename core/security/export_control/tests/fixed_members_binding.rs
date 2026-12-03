//! A decision is applied only under the request it was made for (pull request 633, round three,
//! reviewer F's findings 1 and 2, whose reproductions B1, B1b, B2, B3, C1 and C2 are written in
//! here; scratch `report-native-members/returning-helpers/round3-f/`): `merge_members` refuses a
//! member control decided for another route, context, intent, lossless setting, record mode or
//! rule revision than its skeleton's, by the field that differs, and `HeldDocumentControl::admits`
//! lets bytes out only under the request they were decided for. Also held: a skeleton keeping
//! every record is refused with or without members; two controls deciding one entry are refused;
//! a member overlapping another counted member is refused; a member control whose first entry the
//! skeleton holds is refused; the user-release route and the structural route take no fast path.
//!
//! Run: `cargo test --manifest-path core/security/export_control/Cargo.toml --test fixed_members_binding`.
//! Invented data only.

mod common;

use common::*;
use open_pipe_stress_export_control::{
    control_fixed_member, control_held_document, control_route, control_user_released_report_package_request, merge_members, Content, ExportContext,
    MemberError, Records, RuleError, RENDERED_REPORT_ROUTE_ID,
};
use serde_json::{json, Value};

fn skeleton() -> Value {
    json!({"privacy_classification": "public_metadata", "redistribution_status": "public_permissive", "title": "invented-public-title", "rows": []})
}

fn entries() -> Vec<Value> {
    vec![json!({"stress_value": "private-12345"}), json!({"material_grade": "private-grade"})]
}

const ROWS: [&str; 1] = ["$.rows"];

fn mismatch(result: Result<open_pipe_stress_export_control::ControlledExport, MemberError>) -> &'static str {
    match result {
        Err(MemberError::RequestMismatch { field, .. }) => field,
        other => panic!("not a request mismatch: {:?}", other.map(|merged| merged.admits_content_unchanged())),
    }
}

#[test]
fn b1_a_local_private_decision_is_not_merged_into_a_public_skeleton() {
    // B1 (DREP-IPC-003, lossless) and B1b (DREP-JSON-002, not lossless): the member decided in the
    // local-private context with intent; the skeleton in the public report context.
    for (route, lossless) in [("DREP-IPC-003", true), ("DREP-JSON-002", false)] {
        let member = control_fixed_member(&skeleton(), &["rows"], &entries(), 0, &request(route, ExportContext::LocalPrivate, true, lossless), Records::Counted(&ROWS)).unwrap();
        assert!(member.summary.blocking_count == 0 && !member.controlled_copy_differs, "{route}: local private with intent admits the entries");
        let public = control_route(Content::Value(&skeleton()), &request(route, ExportContext::PublicReport, false, lossless), Records::Counted(&ROWS), false).unwrap();
        assert_eq!(mismatch(merge_members(public, vec![member])), "export_context", "{route}");
        // The walker over the whole input, in the public context, does not admit it unchanged.
        let whole = json!({"privacy_classification": "public_metadata", "redistribution_status": "public_permissive", "title": "invented-public-title", "rows": entries()});
        let walked = control_route(Content::Value(&whole), &request(route, ExportContext::PublicReport, false, lossless), Records::All, true).unwrap();
        assert!(!walked.admits_content_unchanged(), "{route}");
    }
}

#[test]
fn each_field_of_the_request_and_the_records_is_bound() {
    let base = request("DREP-IPC-003", ExportContext::LocalPrivate, true, true);
    let member = |request: &open_pipe_stress_export_control::RouteRequest<'_>, records: Records<'_>| {
        control_fixed_member(&skeleton(), &["rows"], &entries(), 0, request, records).unwrap()
    };
    let bare = |records: Records<'_>| control_route(Content::Value(&skeleton()), &base, records, false).unwrap();
    // The same request merges.
    assert!(merge_members(bare(Records::Counted(&ROWS)), vec![member(&base, Records::Counted(&ROWS))]).is_ok());
    // Route, intent, lossless.
    assert_eq!(mismatch(merge_members(bare(Records::Counted(&ROWS)), vec![member(&request("DREP-PACKAGE-SAVE-009", ExportContext::LocalPrivate, true, true), Records::Counted(&ROWS))])), "route_id");
    assert_eq!(mismatch(merge_members(bare(Records::Counted(&ROWS)), vec![member(&request("DREP-IPC-003", ExportContext::LocalPrivate, false, true), Records::Counted(&ROWS))])), "explicit_local_private_intent");
    assert_eq!(mismatch(merge_members(bare(Records::Counted(&ROWS)), vec![member(&request("DREP-IPC-003", ExportContext::LocalPrivate, true, false), Records::Counted(&ROWS))])), "require_lossless_materialization");
    // Record mode: another counted list, another bound, counted against bounded.
    let two = ["$.rows", "$.other"];
    assert_eq!(mismatch(merge_members(bare(Records::Counted(&two)), vec![member(&base, Records::Counted(&ROWS))])), "record_mode");
    assert_eq!(mismatch(merge_members(bare(Records::Blocking(3)), vec![member(&base, Records::Blocking(4))])), "record_mode");
    assert_eq!(mismatch(merge_members(bare(Records::Blocking(3)), vec![member(&base, Records::Counted(&ROWS))])), "record_mode");
    // Rule revision: a control stating another revision.
    let mut stale = member(&base, Records::Counted(&ROWS));
    stale.decided_for.rule_revision = "swbpipe-export-control/route-rule/0";
    assert_eq!(mismatch(merge_members(bare(Records::Counted(&ROWS)), vec![stale])), "rule_revision");
}

#[test]
fn b2_the_structural_route_takes_no_fast_path() {
    let pcf = json!({"document_kind": "openpipestress.technical_preview.conservative_pcf_export_package", "deliverable_id": "DEL-17-07", "scope_items": [], "export_profile": {}, "conversion_witnesses": []});
    let at_pcf = request("DOTH-FORMAT-003", ExportContext::PublicReport, false, true);
    assert_eq!(
        control_fixed_member(&pcf, &["scope_items"], &[json!("pipe-run-1")], 0, &at_pcf, Records::Counted(&["$.scope_items"])),
        Err(MemberError::RouteNotFixed { route_id: "DOTH-FORMAT-003".into() })
    );
    // Nor is a member decided on another route merged into a skeleton on it.
    let member = control_fixed_member(&pcf, &["scope_items"], &[json!("pipe-run-1")], 0, &request("DREP-IPC-003", ExportContext::PublicReport, false, true), Records::Counted(&["$.scope_items"])).unwrap();
    let structural = control_route(Content::Value(&pcf), &at_pcf, Records::Counted(&["$.scope_items"]), false).unwrap();
    assert_eq!(merge_members(structural, vec![member]), Err(MemberError::RouteNotFixed { route_id: "DOTH-FORMAT-003".into() }));
}

#[test]
fn b3_nothing_merges_into_the_user_release_route() {
    let member = control_fixed_member(&skeleton(), &["rows"], &entries(), 0, &request("DREP-IPC-003", ExportContext::LocalPrivate, true, true), Records::Blocking(5)).unwrap();
    let release = control_user_released_report_package_request(Content::Value(&skeleton()), Content::Value(&json!({})), true, Records::Blocking(5), false).unwrap();
    assert!(matches!(merge_members(release, vec![member]), Err(MemberError::Rule(RuleError::UserReleaseRouteRequired { .. }))));
    // Nor is a member decided in the user-released context.
    assert!(matches!(
        control_fixed_member(&skeleton(), &["rows"], &entries(), 0, &request("DREP-IPC-003", ExportContext::UserReleasedReport, false, true), Records::Blocking(5)),
        Err(MemberError::Rule(RuleError::UserReleaseRouteRequired { .. }))
    ));
}

#[test]
fn a_skeleton_keeping_every_record_is_refused_with_or_without_members() {
    let base = request("DREP-IPC-003", ExportContext::LocalPrivate, true, true);
    let all = || control_route(Content::Value(&skeleton()), &base, Records::All, false).unwrap();
    assert_eq!(merge_members(all(), Vec::new()), Err(MemberError::RecordsNotCounted));
    let member = control_fixed_member(&skeleton(), &["rows"], &entries(), 0, &base, Records::Counted(&ROWS)).unwrap();
    assert_eq!(merge_members(all(), vec![member]), Err(MemberError::RecordsNotCounted));
    assert_eq!(control_fixed_member(&skeleton(), &["rows"], &entries(), 0, &base, Records::All), Err(MemberError::RecordsNotCounted));
}

#[test]
fn an_entry_is_decided_once() {
    let base = request("DREP-IPC-003", ExportContext::LocalPrivate, true, true);
    let bare = || control_route(Content::Value(&skeleton()), &base, Records::Counted(&ROWS), false).unwrap();
    let member = control_fixed_member(&skeleton(), &["rows"], &entries(), 0, &base, Records::Counted(&ROWS)).unwrap();
    assert_eq!(merge_members(bare(), vec![member.clone(), member.clone()]), Err(MemberError::EntriesDecidedTwice { member: "$.rows".into() }));
    // Chunks that do not overlap merge.
    let first = control_fixed_member(&skeleton(), &["rows"], &entries()[..1], 0, &base, Records::Counted(&ROWS)).unwrap();
    let second = control_fixed_member(&skeleton(), &["rows"], &entries()[1..], 1, &base, Records::Counted(&ROWS)).unwrap();
    let chunked = merge_members(bare(), vec![first, second]).unwrap();
    let whole = merge_members(bare(), vec![member]).unwrap();
    assert_eq!((chunked.tally, chunked.member_counts), (whole.tally, whole.member_counts));
    // A member control starting inside the skeleton's own entries is refused.
    let half = json!({"rows": [entries()[0].clone()]});
    assert_eq!(
        control_fixed_member(&half, &["rows"], &entries(), 0, &base, Records::Counted(&ROWS)),
        Err(MemberError::EntriesInSkeleton { member: "$.rows".into(), first_index: 0, held: 1 })
    );
}

#[test]
fn a_member_counted_with_an_overlapping_member_is_refused() {
    let base = request("DREP-IPC-003", ExportContext::LocalPrivate, true, true);
    let nested = json!({"outer": {"rows": []}});
    for counted in [&["$.outer", "$.outer.rows"][..], &["$.outer.rows", "$.outer"][..], &["$.outer"][..]] {
        assert_eq!(
            control_fixed_member(&nested, &["outer", "rows"], &entries(), 0, &base, Records::Counted(counted)),
            Err(MemberError::NotCounted { member: "$.outer.rows".into() }),
            "{counted:?}"
        );
    }
}

#[test]
fn c1_c2_held_bytes_leave_only_under_the_request_they_were_decided_for() {
    let html = b"<!doctype html><html><body><p>Private report</p></body></html>";
    let local = request(RENDERED_REPORT_ROUTE_ID, ExportContext::LocalPrivate, true, true);
    let held = control_held_document(html, &local).unwrap();
    assert!(held.admits(&local, html));
    // C1: the same route in the public context, or without the intent.
    for other in [request(RENDERED_REPORT_ROUTE_ID, ExportContext::PublicReport, false, true), request(RENDERED_REPORT_ROUTE_ID, ExportContext::LocalPrivate, false, true)] {
        assert!(!held.admits(&other, html), "{other:?}");
        assert!(control_held_document(html, &other).unwrap().controlled.blocked, "{other:?}: the TypeScript blocks it");
    }
    // C2: a decision on the route taken as not lossless admits nothing where the route is lossless.
    let marker = b"[REDACTED]";
    let loose = request(RENDERED_REPORT_ROUTE_ID, ExportContext::PublicReport, false, false);
    let strict = request(RENDERED_REPORT_ROUTE_ID, ExportContext::PublicReport, false, true);
    let decided = control_held_document(marker, &loose).unwrap();
    assert!(decided.admits(&loose, marker));
    assert!(!decided.admits(&strict, marker));
    assert!(control_held_document(marker, &strict).unwrap().controlled.blocked);
}

#[test]
fn held_bytes_leave_only_as_the_bytes_decided_and_only_on_their_route() {
    let text = b"<html><body>Invented report</body></html>";
    let local = request(RENDERED_REPORT_ROUTE_ID, ExportContext::LocalPrivate, true, true);
    let held = control_held_document(text, &local).unwrap();
    assert!(held.admits(&local, text));
    assert!(!held.admits(&local, b"<html><body>Invented report.</body></html>"));
    assert!(!held.admits(&local, b""));
    for other in ["DREP-JSON-002", "DREP-PACKAGE-SAVE-009", "DOTH-CSV-011", ""] {
        assert!(!held.admits(&request(other, ExportContext::LocalPrivate, true, true), text), "{other}");
    }
}

#[test]
fn an_empty_chunk_decides_no_entry_and_merges() {
    // Astra's case (round one of PR 695): a two-entry chunk and an empty chunk at index one.
    let skeleton = json!({"rows": []});
    let base = request("DREP-IPC-003", ExportContext::LocalPrivate, true, true);
    let chunk = |rows: &[Value], index| control_fixed_member(&skeleton, &["rows"], rows, index, &base, Records::Counted(&ROWS)).unwrap();
    let bare = || control_route(Content::Value(&skeleton), &base, Records::Counted(&ROWS), false).unwrap();
    let together = merge_members(bare(), vec![chunk(&[json!(1), json!(2)], 0), chunk(&[], 1)]).expect("an empty chunk overlaps nothing");
    let alone = merge_members(bare(), vec![chunk(&[json!(1), json!(2)], 0)]).unwrap();
    assert_eq!((together.tally, together.member_counts), (alone.tally, alone.member_counts));
}

#[test]
fn indices_that_would_overflow_are_refused() {
    let skeleton = json!({"rows": []});
    let base = request("DREP-IPC-003", ExportContext::LocalPrivate, true, true);
    assert!(matches!(
        control_fixed_member(&skeleton, &["rows"], &[json!(1), json!(2)], usize::MAX, &base, Records::Counted(&ROWS)),
        Err(MemberError::PositionNotPlain { .. })
    ));
    // A member control stating a range past the end of the integers is refused at the merge.
    let mut member = control_fixed_member(&skeleton, &["rows"], &[json!(1)], 0, &base, Records::Counted(&ROWS)).unwrap();
    member.first_index = usize::MAX;
    member.entries = u64::MAX;
    let bare = control_route(Content::Value(&skeleton), &base, Records::Counted(&ROWS), false).unwrap();
    assert!(matches!(merge_members(bare, vec![member]), Err(MemberError::EntriesDecidedTwice { .. })));
}
