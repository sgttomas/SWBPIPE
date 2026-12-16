//! A condition, an assignment and selection by a case have independent lifetimes.
#[path = "support/native.rs"]
pub mod native;
use native::*;
#[test]
fn release_the_case_and_the_element_before_removing_the_condition() {
    trial(|t| {
        let make = t.example("create_condition_set");
        let mut bind = t.example("assign_condition_set");
        bind["arguments"]["values"]["condition"] = json!("cold");
        let select = enter(
            "set_load_case_condition_use",
            "case",
            json!({"temperature_condition":"cold","pressure_condition":"hot"}),
        );
        t.apply(json!([make, bind, select]));
        t.quantity("hot-pipe", "pressure", 2., "bar");
        t.quantity("hot-pipe", "temperature", 180., "degC");
        let remove = call("delete_condition_set", "cold");
        t.reject(remove.clone());
        let mut clear = call("clear_load_case_condition_use", "case");
        clear["arguments"]["field"] = json!("temperature_condition");
        t.apply(clear);
        assert_eq!(t.row("case").text("pressure_condition"), Some("hot"));
        t.reject(remove.clone());
        let unbind = call("assign_condition_set", "hot-pipe");
        t.apply(json!([unbind, remove]));
        assert!(t.model().get("hot-pipe").is_none());
        assert!(t.model().get("cold").is_none());
    });
}
#[test]
fn a_conflicting_assignment_rolls_back_the_rename_too() {
    trial(|t| {
        let bind = t.example("assign_condition_set");
        t.apply(bind.clone());
        let mut duplicate = bind;
        duplicate["arguments"]["target"] = json!("duplicate");
        t.reject(json!([t.example("update_condition_set"), duplicate]));
        assert_eq!(t.row("hot").text("name"), Some("Hot run"));
        assert!(t.model().get("duplicate").is_none());
    });
}
