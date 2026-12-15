//! Record pressure treatment, shear theory and constitutive data independently.
#[path = "support/native.rs"]
pub mod native;
use native::*;
#[test]
fn the_requested_beam_theory_survives_a_valid_material_and_case_batch() {
    trial(|t| {
        let theory = enter(
            "set_model_setting",
            "project",
            json!({"shear_model":"euler_bernoulli"}),
        );
        let mut material = t.example("create_material");
        material["arguments"]["values"]["poisson_ratio"] = q(-0.2, "1");
        let mut case = t.example("create_load_case");
        case["arguments"]["values"]["pressure_elongation"] = json!(true);
        let mut invalid = material.clone();
        invalid["arguments"]["values"]["poisson_ratio"] = q(0.5, "1");
        t.reject(json!([theory, case, invalid]));
        assert!(t.row("project").entered("shear_model").is_none());
        t.apply(json!([theory, material, case]));
        assert_eq!(
            t.row("project").text("shear_model"),
            Some("euler_bernoulli")
        );
        assert_eq!(
            t.row("project").text("pressure_treatment"),
            Some("exact_pressure_v3")
        );
        assert_eq!(
            t.row("operating").list("pressure_regions").unwrap(),
            &[] as &[String]
        );
        assert_eq!(
            t.row("operating").entered("pressure_elongation"),
            Some(&Datum::Flag(true))
        );
        t.quantity("steel", "poisson_ratio", -0.2, "1");
    });
}
