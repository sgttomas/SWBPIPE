//! An imposed motion keeps the support reference and an independent rotational component.
#[path = "support/native.rs"]
pub mod native;
use native::*;
#[test]
fn motion_uses_the_model_axes_and_blocks_removal_of_the_support() {
    trial(|t| {
        let mut motion = create(
            "create_primitive_load",
            "settle",
            json!({"support":"anchor","axes":"model",
            "movement_y":q(2.,"mm"),"rotation_x":q(1.,"deg")}),
        );
        motion["arguments"]["record"] = json!("imposed_motion");
        motion["arguments"]["case"] = json!("case");
        t.reject(motion.clone());
        t.apply(json!([t.example("create_support"), motion]));
        let mut change = enter("update_load", "settle", json!({"movement_y":q(-0.1,"in")}));
        change["arguments"]["record"] = json!("imposed_motion");
        t.apply(change.clone());
        t.quantity("settle", "movement_y", -0.1, "in");
        t.quantity("settle", "rotation_x", 1., "deg");
        change["arguments"]["values"]["axes"] = json!("local");
        t.reject(change);
        t.reject(call("delete_support", "anchor"));
        assert_eq!(t.row("settle").text("support"), Some("anchor"));
    });
}
