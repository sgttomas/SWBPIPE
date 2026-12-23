//! The chord lies along X, the arc bows toward Y.
//! A transverse tip force in Y bends in the arc plane, one in Z bends out of it.
#![cfg(not(swbpipe_replay))]

use open_pipe_stress_product_physics::{
    run_linear_static_preview_value_with_mode, LinearStaticPreviewRequest, MechanicsEnvelope,
    PreviewSolverMode,
};
use serde_json::{json, Value};

fn request(direction: &str) -> Value {
    json!({"materials": [], "model": {
      "schema_version":"0.9.0", "document_kind":"openpipestress.product_preview.model",
      "project":{"id":"invented-bend","units":{"length":"m"}},
      "analysis_status":{"mechanics":"MODEL_INCOMPLETE","rule_check":"RULE_INPUTS_INCOMPLETE","professional_acceptance":"HUMAN_REVIEW_REQUIRED"},
      "pressure_contract":{"version":"3.0.0","mode":"exact_pressure_v3","shear_model":"euler_bernoulli"},
      "materials":[{"id":"steel","constitutive_basis":"homogeneous_isotropic_E_nu_v1",
        "elastic_modulus":{"value":2e11,"unit":"Pa"},"poisson_ratio":{"value":0.3,"unit":"1"},"provenance":"invented"}],
      "nodes":[{"id":"a","position":{"x":0,"y":0,"z":0},"provenance":"invented"},
               {"id":"b","position":{"x":1,"y":0,"z":0},"provenance":"invented"}],
      "supports":[{"id":"fixed","node":"a","family":"anchor","restraints":["UX","UY","UZ","RX","RY","RZ"],"provenance":"invented"}],
      "pipe_segments":[{"id":"span","from":"a","to":"b","material":"steel","y_reference":{"x":0,"y":1,"z":0},
        "section":{"outside_diameter":{"value":0.2,"unit":"m"},"wall_thickness":{"value":0.01,"unit":"m"},
                   "corrosion_allowance":{"value":0.0,"unit":"m"}},"provenance":"invented"}],
      "components":[{"id":"elbow","kind":"bend","node":"a","geometry":{"bend_geometry_source_reference":"invented","bend_pipe_ref":"span","bend_radius":{"value":1.0,"unit":"m"}},
        "mechanics_interface":{"solver_consumption":"curved_bend_macro_element"},
        "modifiers":{"flexibility_factor_user_value":{"value":2.0,"unit":"1"},
          "sif_in_plane_user_value":{"value":1.5,"unit":"1"},"sif_out_of_plane_user_value":{"value":1.75,"unit":"1"},
          "source_reference":"invented"},"provenance":"invented"}],
      "load_cases":[{"id":"case","pressure_regions":[],"primitive_loads":[{"id":"tip","category":"concentrated_force",
          "target":{"type":"node","node":"b"},"direction":direction,"magnitude":{"value":100.0,"unit":"N"},
          "dimension":"force","provenance":"invented"}],"provenance":"invented"}]
    }})
}

fn modifiers(input: &mut Value) -> &mut serde_json::Map<String, Value> {
    input["model"]["components"][0]["modifiers"]
        .as_object_mut()
        .unwrap()
}

fn factor(value: f64) -> Value {
    json!({"unit":"1","value":value})
}

fn paired(direction: &str, inside: f64, outside: f64) -> Value {
    let mut input = request(direction);
    let values = modifiers(&mut input);
    values.remove("flexibility_factor_user_value");
    values.insert("flexibility_in_plane".into(), factor(inside));
    values.insert("flexibility_out_of_plane".into(), factor(outside));
    input
}

fn solve(input: Value, mode: PreviewSolverMode) -> MechanicsEnvelope {
    let checks = LinearStaticPreviewRequest::solve_input_checks_value(input.clone()).unwrap();
    for diagnostic in checks.findings() {
        assert_ne!(diagnostic.severity, "blocking", "{diagnostic:?}");
    }
    let response = run_linear_static_preview_value_with_mode(input, mode).unwrap();
    assert_eq!(
        response.status.mechanics, "MECHANICS_SOLVED",
        "{:?}",
        response.diagnostics
    );
    response
}

fn displacement(out: &MechanicsEnvelope, kind: &str) -> f64 {
    out.results
        .iter()
        .find(|row| row.entity_ref == "b" && row.kind == kind)
        .unwrap()
        .value
}

#[test]
fn factors_act_only_on_their_own_plane_and_equal_factors_preserve_the_entire_publication() {
    for mode in [
        PreviewSolverMode::SparseInteractive,
        PreviewSolverMode::DenseScrutiny,
    ] {
        for (direction, kind) in [
            ("global_y", "global_nodal_displacement_y"),
            ("global_z", "global_nodal_displacement_z"),
        ] {
            let common = solve(request(direction), mode);
            let equal = solve(paired(direction, 2., 2.), mode);
            assert_eq!(
                serde_json::to_vec(&equal).unwrap(),
                serde_json::to_vec(&common).unwrap()
            );
            let inside = solve(paired(direction, 3., 2.), mode);
            let outside = solve(paired(direction, 2., 3.), mode);
            let (active, inactive) = if direction == "global_y" {
                (&inside, &outside)
            } else {
                (&outside, &inside)
            };
            let original = displacement(&common, kind);
            assert!(original > 0.0);
            assert!(displacement(active, kind) > original);
            assert_eq!(displacement(inactive, kind).to_bits(), original.to_bits());
            let mut changed = request(direction);
            modifiers(&mut changed).insert("flexibility_factor_user_value".into(), factor(3.));
            assert_eq!(
                displacement(&solve(changed, mode), kind),
                displacement(active, kind)
            );
            assert_eq!(inside.summary.curved_bend_macro_element_count, 1);
            let reviews = inside
                .results
                .iter()
                .filter(|row| row.kind == "curved_bend_macro_element_review")
                .map(|row| (row.metadata.as_ref().unwrap().component.as_str(), row.value))
                .collect::<Vec<_>>();
            assert_eq!(
                reviews,
                [
                    ("flexibility_in_plane", 3.),
                    ("flexibility_out_of_plane", 2.)
                ]
            );
        }
    }
}

#[test]
fn directional_sifs_act_on_stresses_and_the_source_is_published() {
    for (direction, field) in [
        ("global_y", "sif_in_plane_user_value"),
        ("global_z", "sif_out_of_plane_user_value"),
    ] {
        let sample = |value, source| {
            let mut input = paired(direction, 2., 3.);
            let values = modifiers(&mut input);
            values.insert(field.into(), factor(value));
            values.insert("source_reference".into(), json!(source));
            let response = solve(input, PreviewSolverMode::SparseInteractive);
            let rows = response
                .results
                .iter()
                .filter(|r| r.kind == "curved_bend_macro_element_review")
                .collect::<Vec<_>>();
            assert_eq!(rows.len(), 2);
            for row in rows {
                assert!(row
                    .metadata
                    .as_ref()
                    .unwrap()
                    .basis
                    .contains(&format!("source={source};")));
            }
            response
                .results
                .iter()
                .filter(|row| row.kind == "curved_bend_directional_intensified_bending_stress_v1")
                .map(|row| row.value)
                .reduce(f64::max)
                .unwrap()
        };
        let lower = sample(1.5, "invented-orange");
        assert!(lower > 0.);
        assert!(sample(2.5, "invented-blue") > lower);
    }
}

fn blocked(input: Value, field: &str) {
    let checks = LinearStaticPreviewRequest::solve_input_checks_value(input.clone()).unwrap();
    let out =
        run_linear_static_preview_value_with_mode(input, PreviewSolverMode::SparseInteractive)
            .unwrap();
    for diagnostics in [&checks.findings(), &out.diagnostics] {
        assert!(
            diagnostics.iter().any(|d| d.severity == "blocking"
                && d.affected_refs.contains(&format!("modifiers.{field}"))),
            "{field}: {diagnostics:?}"
        );
    }
    assert!(out.results.is_empty());
}

#[test]
fn one_complete_unambiguous_pair_is_required_and_nested_quantities_are_closed() {
    for field in ["flexibility_in_plane", "flexibility_out_of_plane"] {
        let mut partial = paired("global_y", 2., 3.);
        modifiers(&mut partial).remove(field);
        blocked(partial, field);
        for invalid in [factor(0.), factor(-1.), json!({"value":2.,"unit":"m"})] {
            let mut input = paired("global_y", 2., 3.);
            modifiers(&mut input).insert(field.into(), invalid);
            blocked(input, field);
        }
        let mut typo = paired("global_y", 2., 3.);
        modifiers(&mut typo).get_mut(field).unwrap()["units"] = json!("1");
        let error =
            run_linear_static_preview_value_with_mode(typo, PreviewSolverMode::SparseInteractive)
                .unwrap_err();
        assert!(error.contains(field) && error.contains("units"), "{error}");
    }
    let mut both = paired("global_y", 2., 3.);
    modifiers(&mut both).insert("flexibility_factor_user_value".into(), factor(2.));
    blocked(both, "flexibility_factor_user_value");
    for kind in ["other", "bend"] {
        let mut chord = paired("global_y", 2., 3.);
        chord["model"]["components"][0]["kind"] = json!(kind);
        chord["model"]["components"][0]["mechanics_interface"]["solver_consumption"] =
            json!("mechanics_geometry_only");
        blocked(chord, "flexibility_in_plane");
    }
}

#[test]
fn inapplicable_modifiers_are_refused_by_name() {
    for value in [1.5, 2.5] {
        for field in [
            "branch_header_sif_user_value",
            "branch_branch_sif_user_value",
            "stiffness_scaling_user_value",
            "linear_stiffness_user_value",
            "rotational_stiffness_user_value",
            "axial_stiffness_user_value",
            "lateral_stiffness_user_value",
            "angular_stiffness_user_value",
            "torsional_stiffness_user_value",
        ] {
            let mut input = paired("global_y", 2., 3.);
            modifiers(&mut input).insert(field.into(), factor(value));
            blocked(input, field);
        }
        let mut input = request("global_y");
        modifiers(&mut input).insert("sif_user_value".into(), factor(value));
        let out = solve(input.clone(), PreviewSolverMode::SparseInteractive);
        assert!(out
            .diagnostics
            .iter()
            .any(|d| d.code == "COMPONENT_STRESS_INTENSIFICATION_NOT_APPLIED"
                && d.message.contains("modifiers.sif_user_value")));
        let values = modifiers(&mut input);
        values.remove("sif_in_plane_user_value");
        values.remove("sif_out_of_plane_user_value");
        values.insert("flexibility_factor_user_value".into(), factor(value));
        input["model"]["components"][0]["mechanics_interface"]["solver_consumption"] =
            json!("mechanics_geometry_only");
        let chord = solve(input, PreviewSolverMode::SparseInteractive);
        assert!(chord
            .diagnostics
            .iter()
            .any(|d| d.code == "BEND_GEOMETRY_ONLY_SOLVED_AS_CHORD"
                && d.message.contains("modifiers.sif_user_value")
                && d.message
                    .contains("modifiers.flexibility_factor_user_value")));
    }
}

#[test]
fn a_rejected_legacy_modifier_is_named_in_admission_and_solve_and_contributes_no_reading() {
    for (field, code, hint) in [
        (
            "sif_user_value",
            "COMPONENT_STRESS_INTENSIFICATION_NOT_APPLIED",
            "directional",
        ),
        (
            "flexibility_factor_user_value",
            "BEND_CHORD_FLEXIBILITY_NOT_APPLIED",
            "curved",
        ),
    ] {
        let mut clean = request("global_y");
        let name = format!("modifiers.{field}");
        if field == "flexibility_factor_user_value" {
            clean["model"]["components"][0]["mechanics_interface"]["solver_consumption"] =
                json!("mechanics_geometry_only");
            for key in [
                "sif_in_plane_user_value",
                "sif_out_of_plane_user_value",
                field,
            ] {
                modifiers(&mut clean).remove(key);
            }
            modifiers(&mut clean).insert("sif_user_value".into(), factor(1.75));
        }
        for mode in [
            PreviewSolverMode::SparseInteractive,
            PreviewSolverMode::DenseScrutiny,
        ] {
            let control = solve(clean.clone(), mode);
            assert!(!control.diagnostics.iter().any(|d| d.code == code));
            for value in [1.5, 2.5] {
                let mut input = clean.clone();
                modifiers(&mut input).insert(field.into(), factor(value));
                let checks =
                    LinearStaticPreviewRequest::solve_input_checks_value(input.clone()).unwrap();
                let solved = solve(input, mode);
                for diagnostics in [&checks.findings(), &solved.diagnostics] {
                    let mut found = diagnostics.iter().filter(|d| d.code == code);
                    let refusal = found
                        .next()
                        .unwrap_or_else(|| panic!("Missing refusal for {field}"));
                    assert!(found.next().is_none());
                    assert_eq!(refusal.severity, "warning");
                    assert_eq!(refusal.affected_refs, ["elbow", name.as_str()]);
                    assert!(refusal.message.contains(&name) && refusal.message.contains(hint));
                }
                assert_eq!(
                    serde_json::to_vec(&solved.results).unwrap(),
                    serde_json::to_vec(&control.results).unwrap()
                );
            }
        }
    }
}
