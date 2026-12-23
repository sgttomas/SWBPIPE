//! Exercise admission and the public value entry separately.
#![cfg(not(swbpipe_replay))]

use open_pipe_stress_product_physics::{
    run_linear_static_preview_value_with_mode, LinearStaticPreviewRequest, MechanicsEnvelope,
    PreviewSolverMode,
};
use serde_json::{json, Value};
use std::collections::BTreeMap;

fn cantilever() -> Value {
    json!({"model":{
        "schema_version":"0.9.0","document_kind":"openpipestress.product_preview.model",
        "project":{"id":"project:dry-cantilever","units":{"length":"m","force":"N","angle":"rad","pressure":"Pa","stress":"Pa","temperature":"degC"}},
        "analysis_status":{"mechanics":"not_run","rule_check":"not_run","professional_acceptance":"not_requested"},
        "nodes":[
            {"id":"node:fixed","position":{"x":0.0,"y":0.0,"z":0.0},"provenance":"invented"},
            {"id":"node:tip","position":{"x":2.0,"y":0.0,"z":0.0},"provenance":"invented"}
        ],
        "pipe_segments":[{"id":"pipe:span","from":"node:fixed","to":"node:tip","material":"material:span",
            "section":{"outside_diameter":{"value":0.12,"unit":"m"},"wall_thickness":{"value":0.01,"unit":"m"}},
            "y_reference":{"x":0.0,"y":0.0,"z":1.0},"provenance":"invented"}],
        "materials":[{"id":"material:span","elastic_modulus":{"value":200.0,"unit":"GPa"},
            "shear_modulus":{"value":80.0,"unit":"GPa"},"provenance":"invented"}],
        "supports":[{"id":"support:anchor","node":"node:fixed","family":"anchor",
            "restraints":["UX","UY","UZ","RX","RY","RZ"],"provenance":"invented"}],
        "load_cases":[{"id":"case:bending","primitive_loads":[{"id":"load:line","category":"weight",
            "target":{"type":"element","pipe":"pipe:span"},"direction":"global_z",
            "magnitude":{"value":-250.0,"unit":"N/m"},"dimension":"force_per_length","provenance":"invented"}],
            "provenance":"invented"}]
    },"materials":[]})
}

fn solve(request: &Value, mode: PreviewSolverMode) -> MechanicsEnvelope {
    let checks = LinearStaticPreviewRequest::solve_input_checks_value(request.clone())
        .unwrap()
        .findings();
    assert!(
        !checks.iter().any(|d| d.severity == "blocking"),
        "{checks:?}"
    );
    let result = run_linear_static_preview_value_with_mode(request.clone(), mode).unwrap();
    assert_eq!(
        result.status.mechanics, "MECHANICS_SOLVED",
        "{:?}",
        result.diagnostics
    );
    assert!(result
        .producer
        .semantic_contract_id
        .ends_with("/pressure-3"));
    assert!(!result.results.is_empty());
    result
}

fn with_allowance(value: f64) -> Value {
    let mut request = cantilever();
    request["model"]["pipe_segments"][0]["section"]["corrosion_allowance"] =
        json!({"value":value, "unit":"m"});
    request
}

#[test]
fn missing_allowance_withholds_only_reduced_results_and_names_the_pipe() {
    for mode in [
        PreviewSolverMode::SparseInteractive,
        PreviewSolverMode::DenseScrutiny,
    ] {
        let entered = solve(&with_allowance(0.001), mode);
        let thicker_loss = solve(&with_allowance(0.002), mode);
        let maximum = |out: &MechanicsEnvelope| {
            out.summary
                .max_open_formula_stress_reduced_section
                .as_ref()
                .unwrap()
                .as_ref()
                .unwrap()
                .value
        };
        assert!(maximum(&thicker_loss) > maximum(&entered));

        let omitted = solve(&cantilever(), mode);
        assert!(omitted
            .summary
            .max_open_formula_stress_reduced_section
            .as_ref()
            .is_none_or(Option::is_none));
        let mut kept: BTreeMap<_, _> = omitted.results.iter().map(|r| (&r.id, r)).collect();
        assert_eq!(kept.len(), omitted.results.len());
        let mut withheld = 0;
        for row in &entered.results {
            if row.id.ends_with(":reduced-section") || row.id.ends_with(":reduced_section") {
                assert!(
                    omitted.diagnostics.iter().any(|d| {
                        d.code == "REDUCED_SECTION_ALLOWANCE_MISSING"
                            && d.affected_refs.contains(&row.entity_ref)
                            && d.affected_refs
                                .iter()
                                .any(|field| field == "corrosion_allowance")
                    }),
                    "unexplained omission {}",
                    row.id
                );
                withheld += 1;
            } else {
                let same = kept
                    .remove(&row.id)
                    .unwrap_or_else(|| panic!("missing {}", row.id));
                assert_eq!(
                    serde_json::to_vec(row).unwrap(),
                    serde_json::to_vec(same).unwrap(),
                    "{}",
                    row.id
                );
            }
        }
        assert!(
            withheld > 0 && kept.is_empty(),
            "unexpected rows {:?}",
            kept.keys()
        );
    }
}

#[test]
fn dry_line_uses_the_ratio_given_by_its_moduli_on_the_exact_route() {
    for mode in [
        PreviewSolverMode::SparseInteractive,
        PreviewSolverMode::DenseScrutiny,
    ] {
        for (mut request, e, nu) in [
            (cantilever(), 200.0, 0.25),
            (with_allowance(0.001), 180.0, 0.125),
        ] {
            request["model"]["materials"][0]["elastic_modulus"]["value"] = json!(e);
            let resolved = solve(&request, mode);
            let expected = serde_json::to_vec(&resolved).unwrap();
            let mut explicit = request.clone();
            explicit["model"]["materials"][0]["poisson_ratio"] = json!({"value":nu,"unit":"1"});
            assert!(expected == serde_json::to_vec(&solve(&explicit, mode)).unwrap());
            explicit["model"]["pressure_contract"] = json!({"version":"3.0.0","mode":"exact_pressure_v3","shear_model":"euler_bernoulli"});
            explicit["model"]["load_cases"][0]["pressure_regions"] = json!([]);
            assert!(expected == serde_json::to_vec(&solve(&explicit, mode)).unwrap());
            assert_eq!(
                resolved.contract_evidence.unwrap()["exact_cases"][0]["pipe_materials"][0]["nu"],
                nu
            );
        }
    }
}

#[test]
fn elastic_modulus_alone_cannot_supply_the_ratio() {
    let mut request = cantilever();
    request["model"]["materials"][0]
        .as_object_mut()
        .unwrap()
        .remove("shear_modulus");
    let checks = LinearStaticPreviewRequest::solve_input_checks_value(request.clone())
        .unwrap()
        .findings();
    let result =
        run_linear_static_preview_value_with_mode(request, PreviewSolverMode::SparseInteractive)
            .unwrap();
    for findings in [&checks, &result.diagnostics] {
        assert!(
            findings.iter().any(|d| d.severity == "blocking"
                && d.code == "EXACT_PRESSURE_POISSON_RATIO_REQUIRED"
                && d.affected_refs == ["material:span"]),
            "{findings:?}"
        );
    }
    assert!(result.results.is_empty());
}

#[test]
fn punctuation_collisions_preserve_case_identity_and_headlines() {
    let mut request = cantilever();
    let original = request["model"]["load_cases"][0].clone();
    let mut cases = Vec::new();
    for (i, name) in ["default", "case:s", "case-s", "other:load"]
        .into_iter()
        .enumerate()
    {
        let mut case = original.clone();
        case["id"] = json!(name);
        case["primitive_loads"][0]["id"] = json!(format!("applied-{i}"));
        case["primitive_loads"][0]["magnitude"]["value"] = json!([1., 5., 3., 2.][i]);
        cases.push(case);
    }
    request["model"]["load_cases"] = json!(cases);
    for mode in [
        PreviewSolverMode::SparseInteractive,
        PreviewSolverMode::DenseScrutiny,
    ] {
        let out = solve(&request, mode);
        let by_id: BTreeMap<_, _> = out.results.iter().map(|r| (&r.id, r)).collect();
        assert_eq!(by_id.len(), out.results.len());
        let max = out.summary.max_displacement.unwrap();
        assert_eq!(
            by_id[&max.result_ref].basis_ref.as_ref().unwrap().ref_id,
            "case:s"
        );
        for (case, prefix) in [
            ("case:s", "result:identified-loadcase:6:case:s:"),
            ("case-s", "result:identified-loadcase:6:case-s:"),
            ("other:load", "result:loadcase:other-load:"),
        ] {
            assert!(out
                .results
                .iter()
                .any(|row| row.id.starts_with(prefix)
                    && row.basis_ref.as_ref().unwrap().ref_id == case));
        }
    }
}

#[test]
fn missing_and_unsupported_sections_cannot_reach_formation() {
    use open_pipe_stress_product_physics::run_linear_static_preview_with_mode;
    for invalid in ["absent", "zero wall", "unsupported unit", "exhausted wall"] {
        let mut body = cantilever();
        let pipe = &mut body["model"]["pipe_segments"][0];
        match invalid {
            "absent" => {
                pipe.as_object_mut().unwrap().remove("section");
            }
            "zero wall" => pipe["section"]["wall_thickness"]["value"] = json!(0.),
            "unsupported unit" => pipe["section"]["outside_diameter"]["unit"] = json!("Pa"),
            _ => pipe["section"]["mill_tolerance"] = json!({"value":0.01,"unit":"m"}),
        }
        let admitted = LinearStaticPreviewRequest::solve_input_checks_value(body.clone());
        let typed = serde_json::from_value::<LinearStaticPreviewRequest>(body.clone());
        if let Ok(checks) = admitted {
            assert!(checks.findings().iter().any(|d| d.severity == "blocking"));
        } else {
            assert!(typed.is_err());
        }
        for mode in [
            PreviewSolverMode::SparseInteractive,
            PreviewSolverMode::DenseScrutiny,
        ] {
            let check = |out: MechanicsEnvelope| {
                assert_eq!(out.status.mechanics, "MODEL_INCOMPLETE");
                assert!(out.results.is_empty());
                assert!(out.diagnostics.iter().any(|d| d.severity == "blocking"));
            };
            match run_linear_static_preview_value_with_mode(body.clone(), mode) {
                Ok(out) => check(out),
                Err(reason) => assert!(typed.is_err() && reason.contains("section"), "{reason}"),
            }
            if let Ok(input) = serde_json::from_value(body.clone()) {
                check(run_linear_static_preview_with_mode(input, mode));
            }
        }
    }
}

#[test]
fn formulation_uses_the_selected_material_list() {
    for mode in [
        PreviewSolverMode::SparseInteractive,
        PreviewSolverMode::DenseScrutiny,
    ] {
        let implicit = with_allowance(0.0);
        let mut explicit = implicit.clone();
        let fields = explicit["model"]["materials"][0].as_object_mut().unwrap();
        fields.remove("shear_modulus");
        fields.insert("poisson_ratio".into(), json!({"value":0.25, "unit":"1"}));
        fields.insert(
            "constitutive_basis".into(),
            json!("homogeneous_isotropic_E_nu_v1"),
        );

        for (selected, unused, derived) in
            [(&implicit, &explicit, true), (&explicit, &implicit, false)]
        {
            let reference = solve(selected, mode);
            for model_materials in [json!([]), unused["model"]["materials"].clone()] {
                let mut request = selected.clone();
                request["materials"] = selected["model"]["materials"].clone();
                request["model"]["materials"] = model_materials;
                let actual = solve(&request, mode);
                assert_eq!(
                    actual.formulation_basis.limitations[0].contains("nu = E/(2G) - 1"),
                    derived
                );
                assert_eq!(actual.formulation_basis, reference.formulation_basis);
                assert!(
                    serde_json::to_vec(&actual.results).unwrap()
                        == serde_json::to_vec(&reference.results).unwrap()
                );
            }
        }
    }
}
