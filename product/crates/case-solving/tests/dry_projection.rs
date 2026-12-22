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
fn only_an_earlier_unmarked_section_uses_the_mill_wall_for_stiffness() {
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
        let (nominal_tip, current) = solve(&milled);
        assert_eq!(nominal_tip.to_bits(), base_tip.to_bits());
        assert_eq!(current["stiffness_basis"], "nominal_section");
        assert!(current.get("mill_section").is_none());
        let mut input = milled.straight_static_input().unwrap();
        let pipe = &mut input["model"]["pipe_segments"][0]["section"];
        assert_eq!(pipe["mechanical_wall"], "nominal");
        assert!(pipe.get("corrosion_allowance").is_none());
        pipe.as_object_mut().unwrap().remove("mechanical_wall");
        let earlier = open_pipe_stress_product_physics::run_linear_static_preview_value_with_mode(
            input, mode,
        )
        .unwrap();
        let milled_tip = earlier
            .results
            .iter()
            .find(|r| r.id == "result:disp:tip:uy")
            .unwrap()
            .value;
        let section =
            &earlier.contract_evidence.as_ref().unwrap()["exact_cases"][0]["pipe_sections"][0];
        assert!(base.get("mill_section").is_none());
        assert_eq!(section["stiffness_basis"], "mill_section");
        assert_eq!(section["mill_tolerance_m"], 0.0005);
        assert_eq!(section["mill_section"]["wall_m"], 0.0095);
        assert!(milled_tip > base_tip && base_tip > 0.);
    }
}

#[test]
fn entering_an_allowance_cannot_change_native_stiffness_or_retained_readings() {
    for shear in ["euler_bernoulli", "timoshenko_annulus_energy_v1"] {
        let mut data = loaded(1000.);
        data.project.fields.remove("pressure_treatment");
        text(&mut data.project, "shear_model", shear);
        get(&mut data, "case").fields.remove("pressure_regions");
        let section = get(&mut data, "section");
        section.fields.remove("corrosion_allowance");
        q(section, "mill_tolerance", 0.5, "mm");
        let dry = Model::from_records(data.clone()).unwrap();
        for mode in [
            PreviewSolverMode::SparseInteractive,
            PreviewSolverMode::DenseScrutiny,
        ] {
            let reference = solve_straight_model(&dry, mode).unwrap();
            assert_eq!(reference.status.mechanics, "MECHANICS_SOLVED");
            assert!(reference
                .diagnostics
                .iter()
                .any(|d| d.code == "REDUCED_SECTION_ALLOWANCE_MISSING"));
            assert!(!reference
                .results
                .iter()
                .any(|r| r.id.contains("reduced") || r.id.contains("mill-section")));
            for ca in [0., 0.25, 0.6] {
                let mut entered = data.clone();
                q(
                    get(&mut entered, "section"),
                    "corrosion_allowance",
                    ca,
                    "mm",
                );
                let answer =
                    solve_straight_model(&Model::from_records(entered).unwrap(), mode).unwrap();
                assert_eq!(answer.status.mechanics, "MECHANICS_SOLVED");
                assert!(answer.results.len() > reference.results.len());
                for original in &reference.results {
                    let actual = answer.results.iter().find(|r| r.id == original.id).unwrap();
                    assert_eq!(
                        serde_json::to_value(actual).unwrap(),
                        serde_json::to_value(original).unwrap(),
                        "{}",
                        original.id
                    );
                    assert_eq!(actual.value.to_bits(), original.value.to_bits());
                }
            }
        }
    }
}
