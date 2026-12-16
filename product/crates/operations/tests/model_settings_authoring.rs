//! Change a project setting without rotating the input geometry or altering a case choice.
#[path = "support/native.rs"]
pub mod native;
use native::*;
#[test]
fn signed_up_and_project_tolerances_are_separate_single_answers() {
    trial(|t| {
        let geometry = t.row("end").clone();
        let mut set = t.example("set_model_setting");
        set["arguments"]["values"]["near_node_distance"] = q(5., "mm");
        t.reject(set);
        let up = t.example("set_model_setting");
        t.apply(json!([up, t.example("clear_model_setting")]));
        assert_eq!(t.row("project").text("up"), Some("-Y"));
        assert!(t.row("project").entered("near_node_distance").is_none());
        assert_eq!(t.row("end"), &geometry);
        t.reject(up);
        t.reject(t.example("clear_model_setting"));
        let distance = enter(
            "set_model_setting",
            "project",
            json!({"near_node_distance":q(0.5,"in")}),
        );
        t.apply(distance);
        t.quantity("project", "near_node_distance", 0.5, "in");
    });
}
