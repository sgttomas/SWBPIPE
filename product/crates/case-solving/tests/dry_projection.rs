//! The editable record projection must reach the same public solve as its
//! declared counterpart without supplying any missing engineering value.
#![cfg(not(swbpipe_replay))]

#[path = "../../model-records/tests/support/cantilever.rs"]
mod cantilever;

use cantilever::{get, list, loaded, q, text};
use open_pipe_stress_canonical_json::model::{Draft, Model};
use open_pipe_stress_product_physics::{
    solve_straight_model, LinearStaticPreviewRequest, PreviewSolverMode,
};

fn check(data: Draft, mode: PreviewSolverMode, shear: &str) -> Vec<u8> {
    let model = Model::from_records(data).unwrap();
    let reopened = Model::open(model.stored()).unwrap();
    let request = reopened.straight_static_input().unwrap();
    let checks = LinearStaticPreviewRequest::solve_input_checks_value(request)
        .unwrap()
        .findings();
    assert!(
        !checks.iter().any(|d| d.severity == "blocking"),
        "{checks:?}"
    );
    let result = solve_straight_model(&reopened, mode).unwrap();
    assert_eq!(
        result.status.mechanics, "MECHANICS_SOLVED",
        "{:?}",
        result.diagnostics
    );
    assert_eq!(result.formulation_basis.profile_id, "exact_pressure_v3");
    let case = &result.contract_evidence.as_ref().unwrap()["exact_cases"][0];
    assert_eq!(case["pipe_materials"][0]["nu"], 0.25);
    assert_eq!(case["pipe_sections"][0]["beam_theory"]["model"], shear);
    assert!(case["pipe_sections"][0]["corrosion_allowance_m"].is_null());
    assert!(result.diagnostics.iter().any(|d| {
        d.code == "REDUCED_SECTION_ALLOWANCE_MISSING"
            && d.affected_refs.iter().any(|id| id == "pipe")
    }));
    assert!(result
        .results
        .iter()
        .any(|r| r.id == "result:disp:tip:uy" && r.value > 0.));
    assert_eq!(model.stored(), reopened.stored());
    serde_json::to_vec(&result).unwrap()
}

#[test]
fn entered_moduli_and_shear_choice_survive_the_projection_and_solve() {
    for mode in [
        PreviewSolverMode::SparseInteractive,
        PreviewSolverMode::DenseScrutiny,
    ] {
        for shear in ["euler_bernoulli", "timoshenko_annulus_energy_v1"] {
            let mut dry = loaded(1000.);
            dry.project.fields.remove("pressure_treatment");
            text(&mut dry.project, "shear_model", shear);
            get(&mut dry, "case").fields.remove("pressure_regions");
            get(&mut dry, "section")
                .fields
                .remove("corrosion_allowance");
            let material = get(&mut dry, "material");
            material.fields.remove("constitutive_basis");
            material.fields.remove("poisson_ratio");
            q(material, "shear_modulus", 80., "GPa");
            let expected = check(dry.clone(), mode, shear);
            q(get(&mut dry, "material"), "poisson_ratio", 0.25, "1");
            assert!(expected == check(dry.clone(), mode, shear));
            let mut by_ratio = dry.clone();
            get(&mut by_ratio, "material")
                .fields
                .remove("shear_modulus");
            assert!(expected == check(by_ratio, mode, shear));
            list(get(&mut dry, "case"), "pressure_regions", &[]);
            assert!(expected == check(dry.clone(), mode, shear));
            text(&mut dry.project, "pressure_treatment", "exact_pressure_v3");
            assert!(expected == check(dry, mode, shear));
        }
    }
}

#[test]
fn a_positive_mill_tolerance_changes_stiffness_without_inventing_an_allowance() {
    let mut dry = loaded(1000.);
    dry.project.fields.remove("pressure_treatment");
    get(&mut dry, "case").fields.remove("pressure_regions");
    get(&mut dry, "section")
        .fields
        .remove("corrosion_allowance");
    let mut milled = dry.clone();
    q(get(&mut milled, "section"), "mill_tolerance", 0.5, "mm");
    let dry = Model::from_records(dry).unwrap();
    let milled = Model::from_records(milled).unwrap();
    for mode in [
        PreviewSolverMode::SparseInteractive,
        PreviewSolverMode::DenseScrutiny,
    ] {
        let solve = |m: &Model| {
            let input = m.straight_static_input().unwrap();
            let checks = LinearStaticPreviewRequest::solve_input_checks_value(input)
                .unwrap()
                .findings();
            assert!(
                !checks.iter().any(|d| d.severity == "blocking"),
                "{checks:?}"
            );
            let answer = solve_straight_model(m, mode).unwrap();
            assert_eq!(answer.status.mechanics, "MECHANICS_SOLVED");
            let tip = answer
                .results
                .iter()
                .find(|r| r.id == "result:disp:tip:uy")
                .unwrap()
                .value;
            let evidence = answer.contract_evidence.unwrap();
            let section = &evidence["exact_cases"][0]["pipe_sections"][0];
            assert_eq!(section["nominal_section"]["wall_m"], 0.01);
            assert!(section["corrosion_allowance_m"].is_null());
            assert!(section["reduced_section"].is_null());
            (tip, section.clone())
        };
        let (base_tip, base) = solve(&dry);
        let (milled_tip, section) = solve(&milled);
        assert!(base.get("mill_section").is_none());
        assert_eq!(section["stiffness_basis"], "mill_section");
        assert_eq!(section["mill_tolerance_m"], 0.0005);
        assert_eq!(section["mill_section"]["wall_m"], 0.0095);
        assert!(milled_tip > base_tip && base_tip > 0.);
    }
}
