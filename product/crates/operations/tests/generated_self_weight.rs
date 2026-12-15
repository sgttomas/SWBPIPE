//! Generation reads explicit weight, gravity and component choices. No stale derived weight can survive a new section.
#[path = "support/native.rs"]
pub mod native;
use native::*;
#[test]
fn the_selected_mass_and_the_gravity_on_a_weight_action_remain_independent() {
    trial(|t| {
        let choose = t.example("choose_bare_weight");
        let mut weight = create(
            "create_primitive_load",
            "weight",
            json!({"parts":["pipe","contents"],"elements":["pipe"],"gravity":q(9.8,"m/s^2")}),
        );
        weight["arguments"]["record"] = json!("weight_load");
        weight["arguments"]["case"] = json!("case");
        let mut invalid = weight.clone();
        invalid["arguments"]["values"]["gravity"] = q(0., "m/s^2");
        t.reject(json!([choose, invalid]));
        t.apply(json!([choose, weight]));
        t.quantity("pipe", "conversion_gravity", 9.81, "m/s^2");
        t.quantity("weight", "gravity", 9.8, "m/s^2");
        t.quantity("pipe", "imported_weight", 6., "kg/m");
        assert_eq!(t.row("case").list("loads").unwrap(), ["load", "weight"]);
        t.apply(t.example("assign_section"));
        assert!(t.row("pipe").entered("section_weight").is_none());
        assert_eq!(t.row("pipe").text("bare_basis"), Some("imported"));
        t.quantity("pipe", "conversion_gravity", 9.81, "m/s^2");
    });
}
