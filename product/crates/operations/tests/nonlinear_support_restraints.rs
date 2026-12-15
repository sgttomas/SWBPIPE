//! A directed one-way support can omit named restraints only with a complete nonzero direction.
#[path = "support/native.rs"]
pub mod native;
use native::*;
#[test]
fn create_a_directed_rest_and_a_gap_without_a_duplicate_rigid_restraint() {
    for family in ["rest", "gap"] {
        trial(|t| {
            let mut body = json!({"node":"end","family":family,"restraints":[],"sense":"negative",
                "direction_x":q(0.,"1"),"direction_y":q(3.,"1"),"direction_z":q(4.,"1")});
            if family == "gap" {
                body["gap"] = q(1.5, "mm");
            }
            let mut missing = body.clone();
            missing.as_object_mut().unwrap().remove("direction_z");
            t.reject(create("create_support", "contact", missing));
            let mut zero = body.clone();
            zero["direction_y"] = q(0., "1");
            zero["direction_z"] = q(0., "1");
            t.reject(create("create_support", "contact", zero));
            t.apply(create("create_support", "contact", body));
            assert!(t.row("contact").list("restraints").unwrap().is_empty());
            assert_eq!(t.row("contact").text("sense"), Some("negative"));
            t.quantity("contact", "direction_y", 3., "1");
            if family == "gap" {
                t.quantity("contact", "gap", 1.5, "mm");
            }
        });
    }
}
