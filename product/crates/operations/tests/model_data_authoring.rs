//! Line membership and rule pack references refer to records by identity across edits and removal.
#[path = "support/native.rs"]
pub mod native;
use native::*;
#[test]
fn editing_a_line_can_release_a_member_without_dropping_its_original_attributes() {
    trial(|t| {
        let raw = t.row("pipe").kept.clone();
        let line = t.row("line").kept.clone();
        t.apply(t.example("update_line"));
        assert_eq!(
            t.row("line").list("elements").unwrap(),
            ["pipe", "spare-pipe"]
        );
        t.apply(t.example("rename_line"));
        assert_eq!(t.row("line").text("name"), Some("Return"));
        assert_eq!(t.row("line").kept, line);
        t.apply(t.example("delete_line"));
        assert!(t.model().get("line").is_none());
        assert!(t.row("pipe").text("line").is_none());
        assert_eq!(t.row("pipe").kept, raw);
        t.apply(t.example("create_line"));
        assert_eq!(
            t.row("outlet-line").list("elements").unwrap(),
            ["spare-pipe"]
        );
    });
}

#[test]
fn each_pack_reference_keeps_the_stated_revision_and_digest() {
    trial(|t| {
        let add = t.example("add_rule_pack_ref");
        let mut malformed = add.clone();
        malformed["arguments"]["values"]["checksum"] = json!("not a digest");
        t.reject(json!([t.example("remove_rule_pack_ref"), malformed]));
        t.apply(json!([add, t.example("remove_rule_pack_ref")]));
        let row = t.row("example");
        assert_eq!(
            row.text("checksum"),
            add["arguments"]["values"]["checksum"].as_str()
        );
        assert_eq!(row.text("version"), Some("1"));
        assert!(t.model().get("earlier-pack").is_none());
    });
}
