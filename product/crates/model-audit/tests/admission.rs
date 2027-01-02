//! One supported model exercises both the input check and an ordinary solve.
mod support;
use support::*;
use swbpipe_case_solving::{LinearStaticPreviewRequest, PreviewSolverMode, solve_straight_model};
use swbpipe_model_audit::{Warning, repeated_component_weights};
use swbpipe_model_records::model::{Datum, Model, Record};

fn body(kind: &str, id: &str, from: &str, to: &str, length: f64) -> Record {
    let mut item = component(kind, id, 640., "N");
    for (field, name) in [
        ("from_node", from),
        ("to_node", to),
        ("section", "run"),
        ("material", "metal"),
        ("geometry_source", "Invented length"),
        ("modifier_source", "Invented multiplier"),
        ("stiffness_behaviour_reference", "Invented body"),
    ] {
        text(&mut item, field, name);
    }
    for (field, amount, unit) in [
        ("rigid_body_length", length, "m"),
        ("stiffness_scale", 8., "1"),
        ("centre_of_gravity_x", length / 2., "m"),
        ("centre_of_gravity_y", 0., "m"),
        ("centre_of_gravity_z", 0., "m"),
        ("end_a_size", 120., "mm"),
        ("end_b_size", 120., "mm"),
        ("local_y_x", 0., "1"),
        ("local_y_y", 1., "1"),
        ("local_y_z", 0., "1"),
    ] {
        quantity(&mut item, field, amount, unit);
    }
    set(&mut item, "use_pipe_section", Datum::Flag(true));
    item
}

fn invented() -> Model {
    let mut metal = row("material", "metal");
    text(
        &mut metal,
        "constitutive_basis",
        "homogeneous_isotropic_E_nu_v1",
    );
    quantity(&mut metal, "elastic_modulus", 180., "GPa");
    quantity(&mut metal, "poisson_ratio", 0.28, "1");
    let mut section = row("section", "run");
    quantity(&mut section, "outside_diameter", 120., "mm");
    quantity(&mut section, "wall_thickness", 6., "mm");
    quantity(&mut section, "corrosion_allowance", 0., "mm");
    let mut anchor = row("support", "fixed");
    text(&mut anchor, "node", "start");
    text(&mut anchor, "family", "anchor");
    list(
        &mut anchor,
        "restraints",
        &["UX", "UY", "UZ", "RX", "RY", "RZ"],
    );
    let mut load = row("point_load", "push");
    text(&mut load, "node", "tip");
    text(&mut load, "axes", "model");
    quantity(&mut load, "force_y", -125., "N");
    let mut case = row("case", "lateral");
    text(&mut case, "category", "Invented lateral load");
    list(&mut case, "loads", &["push"]);
    list(&mut case, "pressure_regions", &[]);
    let mut data = model(vec![]).records().clone();
    text(&mut data.project, "up", "+Z");
    text(&mut data.project, "pressure_treatment", "exact_pressure_v3");
    text(&mut data.project, "shear_model", "euler_bernoulli");
    text(
        &mut data.project,
        "invented_values_statement",
        "All inputs are invented for this check.",
    );
    for (id, x) in [("start", 0.), ("mid", 0.6), ("tip", 0.8)] {
        let mut node = row("node", id);
        for (axis, value) in [("x", x), ("y", 0.), ("z", 0.)] {
            quantity(&mut node, axis, value, "m");
        }
        data.records.push(node);
    }
    data.records.extend([
        metal,
        section,
        body("valve", "V1", "start", "mid", 0.6),
        body("flange", "F1", "mid", "tip", 0.2),
        anchor,
        case,
        load,
    ]);
    Model::from_records(data).unwrap()
}

#[test]
fn the_same_two_component_weights_warn_and_still_solve() {
    let model = invented();
    let check = || {
        LinearStaticPreviewRequest::solve_input_checks_value(model.straight_static_input().unwrap())
            .unwrap()
            .findings()
            .into_iter()
            .map(|f| (f.code, f.severity, f.affected_refs))
            .collect::<Vec<_>>()
    };
    let before = check();
    assert!(
        before.iter().all(|(_, severity, _)| severity != "blocking"),
        "{before:?}"
    );
    let state = model.stored().to_owned();
    let warnings = repeated_component_weights(&model);
    assert_eq!(check(), before);
    for mode in [
        PreviewSolverMode::SparseInteractive,
        PreviewSolverMode::DenseScrutiny,
    ] {
        let result = solve_straight_model(&model, mode).unwrap();
        assert_eq!(
            result.status.mechanics, "MECHANICS_SOLVED",
            "{:?}",
            result.diagnostics
        );
        assert!(!result.results.is_empty());
    }
    assert_eq!(model.stored(), state);
    assert_eq!(
        warnings,
        [Warning::RepeatedComponentWeight {
            components: vec!["F1", "V1"]
        }]
    );
}
