//! The member-path syntax: a counted member is read once into segments, by a parser that refuses
//! a path it cannot read unambiguously; the canonical text reads back to the same segments, and
//! distinct paths have distinct texts. A path that cannot be read names no node: nothing is
//! counted for it.
//!
//! Run: `cargo test --manifest-path core/security/export_control/Cargo.toml --test member_paths`.
//! Invented data only.

mod common;

use common::*;
use open_pipe_stress_export_control::{control_route, Content, ExportContext, MemberPath, Records, Segment};
use serde_json::json;
use std::collections::BTreeSet;

fn name(text: &str) -> Segment {
    Segment::Name(text.into())
}

#[test]
fn paths_read_into_segments_and_back() {
    let cases = [
        ("$", vec![]),
        ("$.group.rows", vec![name("group"), name("rows")]),
        (r#"$["group.rows"]"#, vec![name("group.rows")]),
        ("$.group[0].rows", vec![name("group"), Segment::Index(0), name("rows")]),
        (r#"$["group[0].rows"]"#, vec![name("group[0].rows")]),
        (r#"$["a\"b"].x"#, vec![name("a\"b"), name("x")]),
        (r#"$[""].rows"#, vec![name(""), name("rows")]),
        ("$.__route_key__a", vec![name("__route_key__a")]),
        (r#"$["é"][12]"#, vec![name("é"), Segment::Index(12)]),
    ];
    let mut texts = BTreeSet::new();
    for (text, segments) in cases {
        let parsed = MemberPath::parse(text).unwrap_or_else(|error| panic!("{text}: {error}"));
        assert_eq!(parsed.segments(), segments.as_slice(), "{text}");
        let canonical = parsed.canonical();
        assert_eq!(MemberPath::parse(&canonical).unwrap(), parsed, "{text}");
        assert!(texts.insert(canonical), "{text}: two paths with one text");
    }
    // A long form reads as its short form.
    assert_eq!(MemberPath::parse(r#"$["rows"]"#).unwrap(), MemberPath::parse("$.rows").unwrap());
}

#[test]
fn a_path_that_cannot_be_read_unambiguously_is_refused() {
    for text in ["", "rows", "$.", "$..a", "$.a.", "$.a-b", "$.a b", "$[01]", "$[-1]", "$[]", r#"$["a"#, r#"$["a"x]"#, "$[a]", "$.a[0", r#"$["\q"]"#, "$a"] {
        assert!(MemberPath::parse(text).is_err(), "{text:?}");
    }
}

#[test]
fn an_unreadable_member_counts_nothing_and_is_reported() {
    let payload = json!({"a-b": [1, 2]});
    let request = request("DREP-IPC-003", ExportContext::LocalPrivate, true, false);
    let members = ["$.a-b"];
    let counted = control_route(Content::Value(&payload), &request, Records::Counted(&members), false).unwrap();
    let all = control_route(Content::Value(&payload), &request, Records::All, false).unwrap();
    assert!(counted.member_counts.is_empty());
    assert_eq!(counted.records, all.records);
    assert_eq!(counted.unparsed_members, ["$.a-b"]);
    let members = [r#"$["a-b"]"#];
    let counted = control_route(Content::Value(&payload), &request, Records::Counted(&members), false).unwrap();
    assert_eq!(counted.member_counts.iter().map(|count| count.count).sum::<u64>(), 2);
    assert_eq!(counted.member_counts[0].member, r#"$["a-b"]"#);
    assert!(counted.unparsed_members.is_empty());
}
