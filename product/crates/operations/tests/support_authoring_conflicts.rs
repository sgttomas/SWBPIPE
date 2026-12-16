//! A friction support needs one explicit source for its normal reaction.
#[path = "support/native.rs"]
pub mod native;
use native::*;
#[test]
fn a_live_normal_source_cannot_be_deleted_or_replaced_with_an_incompatible_restraint() {
    trial(|t| {
        let anchor = t.example("create_support");
        let mut friction = create(
            "create_support",
            "slide",
            json!({"family":"friction","node":"origin","restraints":["UX"],
            "friction_coefficient":q(0.26,"1"),"normal_support":"anchor"}),
        );
        t.reject(friction.clone());
        friction["arguments"]["values"]["reference_load"] = q(1., "kN");
        t.reject(json!([anchor, friction]));
        friction["arguments"]["values"]
            .as_object_mut()
            .unwrap()
            .remove("reference_load");
        t.apply(json!([anchor, friction]));
        let mut update = t.example("update_support");
        update["arguments"]["target"] = json!("anchor");
        update["arguments"]["values"] =
            json!({"family":"rest","sense":"positive","restraints":["RZ"]});
        t.reject(update);
        t.reject(call("delete_support", "anchor"));
        assert_eq!(t.row("slide").text("normal_support"), Some("anchor"));
        assert_eq!(t.row("anchor").text("family"), Some("anchor"));
    });
}
