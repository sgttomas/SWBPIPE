//! An absent answer, a null answer and a selected pressure treatment remain distinct.
#[path = "support/native.rs"]
pub mod native;
use native::*;
#[test]
fn an_unanswered_case_cannot_acquire_an_inferred_pressure_treatment() {
    trial(|t| {
        let mut clear = call("clear_model_setting", "project");
        clear["arguments"]["field"] = json!("pressure_treatment");
        t.apply(json!([t.example("clear_load_case_test_condition"), clear]));
        let mut set = enter(
            "set_model_setting",
            "project",
            json!({"pressure_treatment":null}),
        );
        for invalid in [
            Value::Null,
            json!(""),
            json!("exact_pressure_v2"),
            json!({"unit":"Pa","value":0}),
        ] {
            set["arguments"]["values"]["pressure_treatment"] = invalid;
            t.reject(set.clone());
        }
        let active = enter(
            "set_model_setting",
            "case",
            json!({"pressure_elongation":true}),
        );
        t.reject(active.clone());
        assert!(t.row("project").entered("pressure_treatment").is_none());
        set["arguments"]["values"]["pressure_treatment"] = json!("exact_pressure_v3");
        t.apply(json!([set, active]));
        assert_eq!(
            t.row("case").entered("pressure_elongation"),
            Some(&Datum::Flag(true))
        );
        assert!(t.row("base-case").entered("pressure_elongation").is_none());
    });
}
