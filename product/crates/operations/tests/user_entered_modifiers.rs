//! A direct modifier requested by either writer must change the stated field with the actual source.
#[path = "support/native.rs"]
pub mod native;
use native::*;
#[test]
fn both_writers_can_set_and_revise_a_valves_stiffness_and_its_source() {
    trial(|t| {
        let mut place = create(
            "insert_component_symbol",
            "valve",
            json!({"from_node":"origin","to_node":"end",
            "geometry_source":"Invented body","stiffness_behaviour_reference":"Rigid",
            "rigid_body_length":q(2.,"m"),"end_a_size":q(0.2,"m"),"end_b_size":q(0.1,"m"),
            "component_weight":q(45.,"kg"),"centre_of_gravity_x":q(1.,"m"),
            "centre_of_gravity_y":q(-15.,"mm"),"centre_of_gravity_z":q(2.,"in"),
            "stiffness_scale":q(2.,"1"),"modifier_source":"Initial scale"}),
        );
        place["arguments"]["record"] = json!("valve");
        t.apply(place);
        t.reject(fields(
            "valve",
            "valve",
            json!({"stiffness_scale":q(-2.,"1")}),
        ));
        let change = fields(
            "valve",
            "valve",
            json!({"stiffness_scale":q(2.25,"1"),"modifier_source":"Measured scale"}),
        );
        let receipt = t.apply(change);
        t.quantity("valve", "stiffness_scale", 2.25, "1");
        assert_eq!(
            t.row("valve").text("modifier_source"),
            Some("Measured scale")
        );
        for field in ["modifier_source", "stiffness_scale"] {
            let by = &receipt[0].entries[field].source;
            assert_eq!(by.author, t.actor);
            assert_eq!(by.pending, t.actor == Author::Assistant);
            assert_eq!(
                by.origin,
                match t.actor {
                    Author::Person => Origin::Entered {},
                    Author::Assistant => Origin::EnteredByAssistant {},
                }
            );
        }
    });
}
