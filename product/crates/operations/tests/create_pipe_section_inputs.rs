//! Keep the stated size and layers, including an unanswered density. Never manufacture a default.
#[path = "support/native.rs"]
pub mod native;
use native::*;
#[test]
fn a_connected_member_keeps_its_shared_size_and_incomplete_insulation_input() {
    trial(|t| {
        let section = t.example("create_section");
        let mut span = t.example("connect_pipe_run");
        let values = &mut span["arguments"]["values"];
        values["section"] = json!("size");
        values["insulation_thickness"] = q(15., "mm");
        for invalid in [q(-1., "mm"), q(1., "kg"), json!(null)] {
            let mut bad = span.clone();
            bad["arguments"]["values"]["insulation_thickness"] = invalid;
            t.reject(json!([section, bad]));
        }
        t.apply(json!([section, span]));
        assert_eq!(t.row("span").text("section"), Some("size"));
        t.quantity("size", "wall_thickness", 0.01, "m");
        t.quantity("span", "insulation_thickness", 15., "mm");
        assert!(t.row("span").entered("insulation_density").is_none());
        t.apply(fields(
            "pipe",
            "span",
            json!({"insulation_density":q(98.,"kg/m^3")}),
        ));
        t.quantity("span", "insulation_density", 98., "kg/m^3");
        t.reject(fields(
            "section",
            "size",
            json!({"mill_tolerance":q(10.,"mm")}),
        ));
    });
}
