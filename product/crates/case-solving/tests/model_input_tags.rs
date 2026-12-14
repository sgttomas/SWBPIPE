use open_pipe_stress_product_physics::{
    document_members::DifferenceBasisSetting,
    model_settings::{ModelSettings, ShearModelSetting},
    PreviewCombination,
};
use serde_json::json;

#[test]
fn shear_model_spelling_selects_only_its_own_theory() {
    use ShearModelSetting::{EulerBernoulli, TimoshenkoAnnulusEnergyV1, Unknown};

    let absent: ModelSettings = serde_json::from_value(json!({})).unwrap();
    assert_eq!(absent.shear_model, None);
    for (input, expected) in [
        (json!("euler_bernoulli"), EulerBernoulli),
        (
            json!("timoshenko_annulus_energy_v1"),
            TimoshenkoAnnulusEnergyV1,
        ),
        (json!("timoshenko_annulus_energy_v2"), Unknown),
        (json!(null), Unknown),
    ] {
        assert_eq!(ShearModelSetting::of(&input), expected);
        let settings: ModelSettings =
            serde_json::from_value(json!({"shear_model": input})).unwrap();
        assert_eq!(settings.shear_model, Some(expected));
    }
}

#[test]
fn difference_basis_keeps_absence_and_unknown_input_distinct() {
    let mut source = json!({
        "id": "difference",
        "basis": "result_state_subtraction",
        "minuend_id": "operating",
        "subtrahend_id": "sustained"
    });
    let plain: PreviewCombination = serde_json::from_value(source.clone()).unwrap();
    assert_eq!(plain.difference_basis, None);
    for (input, expected) in [
        (
            json!("operating_minus_sustained"),
            DifferenceBasisSetting::OperatingMinusSustained,
        ),
        (
            json!("sustained_minus_operating"),
            DifferenceBasisSetting::Unknown,
        ),
        (json!(null), DifferenceBasisSetting::Unknown),
    ] {
        source["difference_basis"] = input;
        let combination: PreviewCombination = serde_json::from_value(source.clone()).unwrap();
        assert_eq!(combination.difference_basis, Some(expected));
    }
}
