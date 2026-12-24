//! Check incoming links before a delete and record the removed action together with case membership.
#[path = "support/native.rs"]
pub mod native;
use native::*;
#[test]
fn a_load_removal_must_name_the_right_case_and_releases_only_that_link() {
    trial(|t| {
        let mut remove = t.example("delete_primitive_load");
        remove["arguments"]["cases"] = json!(["case", "base-case"]);
        t.reject(remove);
        t.reject(call("delete_load_case", "base-case"));
        t.reject(call("delete_material", "layout-material"));
        t.reject(call("delete_node", "end"));
        let receipt = t.apply(t.example("delete_primitive_load"));
        assert_eq!(receipt[0].records.len(), 2);
        assert!(t.model().get("load").is_none());
        assert_eq!(t.row("case").list("loads").unwrap(), &[] as &[String]);
        assert_eq!(t.row("first-term").text("operand"), Some("base-case"));
        assert_eq!(t.row("leg-in").text("material"), Some("layout-material"));
    });
}
