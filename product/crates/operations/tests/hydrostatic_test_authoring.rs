//! A hydrostatic choice needs a stated pressure treatment and never supplies missing operating data.
#[path = "support/native.rs"]
pub mod native;
use native::*;
#[test]
fn a_pressure_treatment_cannot_be_dropped_under_a_test_case() {
    trial(|t| {
        let mut clear = call("clear_model_setting", "project");
        clear["arguments"]["field"] = json!("pressure_treatment");
        t.reject(clear.clone());
        t.apply(json!([t.example("clear_load_case_test_condition"), clear]));
        assert!(t.row("project").entered("pressure_treatment").is_none());
        let hydro = t.example("set_load_case_test_condition");
        assert!(t.reject(hydro.clone()).contains("hydrostatic"));
        let exact = enter(
            "set_model_setting",
            "project",
            json!({"pressure_treatment":"exact_pressure_v3"}),
        );
        t.apply(json!([exact, hydro]));
        assert_eq!(
            t.row("case").entered("hydrostatic"),
            Some(&Datum::Flag(true))
        );
        for key in [
            "pressure_regions",
            "pressure_condition",
            "contents_condition",
            "temperature_condition",
        ] {
            assert!(t.row("case").entered(key).is_none(), "{key}");
        }
    });
}
