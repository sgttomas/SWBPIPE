//! A hanger can act along its stiffness axis without fixing that axis rigidly.
#[path = "support/native.rs"]
pub mod native;
use native::*;
#[test]
fn an_empty_rigid_list_still_requires_a_complete_translational_spring() {
    for family in ["spring_hanger", "variable_spring_hanger"] {
        trial(|t| {
            let mut make = create(
                "create_support",
                "hanger",
                json!({"node":"end","family":family,
                "hanger_type":"variable_spring_hanger","restraints":[],"stiffness_axis":"UZ",
                "spring_stiffness":q(14.2,"N/mm"),"installed_load":q(250.,"N"),
                "cold_load":q(220.,"N"),"hot_load":q(190.,"N"),"travel":q(0.25,"m"),
                "source_reference":"Invented spring"}),
            );
            let expected = if family == "variable_spring_hanger" {
                vec![]
            } else {
                assert!(t.reject(make.clone()).contains("requires a restraint"));
                make["arguments"]["values"]["restraints"] = json!(["UZ"]);
                vec!["UZ"]
            };
            for axis in ["RZ", "", "UZ "] {
                let mut bad = make.clone();
                bad["arguments"]["values"]["stiffness_axis"] = json!(axis);
                t.reject(bad);
            }
            let mut bad = make.clone();
            bad["arguments"]["values"]
                .as_object_mut()
                .unwrap()
                .remove("spring_stiffness");
            t.reject(bad);
            t.apply(make);
            assert_eq!(t.row("hanger").list("restraints").unwrap(), expected);
            assert_eq!(t.row("hanger").text("stiffness_axis"), Some("UZ"));
            t.quantity("hanger", "spring_stiffness", 14.2, "N/mm");
            t.quantity("hanger", "cold_load", 220., "N");
        });
    }
}
