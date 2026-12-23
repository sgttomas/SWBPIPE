//! A real solve from model records, before any window or operation is needed.
#[path = "../../model-records/tests/support/cantilever.rs"]
mod cantilever;

use cantilever::*;
use open_pipe_stress_canonical_json::model::{Datum, Draft, Model};
use open_pipe_stress_product_physics::{solve_straight_model, PreviewSolverMode};
use serde_json::{json, Value};

fn solve(model: &Model, mode: PreviewSolverMode) -> Value {
    let reply = solve_straight_model(model, mode).unwrap();
    let env = serde_json::to_value(reply).unwrap();
    assert_eq!(
        env["status"]["mechanics"], "MECHANICS_SOLVED",
        "{:?}",
        env["diagnostics"]
    );
    assert_eq!(env["model_ref"], "cantilever");
    env
}

fn reading(result: &Value, id: &str, entity: &str, unit: &str) -> f64 {
    let rows = result["results"].as_array().unwrap();
    let matches: Vec<_> = rows.iter().filter(|r| r["id"] == id).collect();
    assert_eq!(matches.len(), 1, "{id}");
    let entry = matches[0];
    assert_eq!(entry["entity_ref"], entity);
    assert_eq!(
        entry["basis_ref"],
        json!({"ref_type":"load_case","ref_id":"case"})
    );
    assert_eq!(entry["unit"], unit);
    assert_eq!(entry["metadata"]["coordinate_system"], "global");
    if entity == "anchor" {
        assert!(entry["metadata"]["sign_convention"]
            .as_str()
            .unwrap()
            .starts_with("support-on-pipe"));
    }
    entry["value"].as_f64().unwrap()
}

fn signed_components(result: &Value) -> [f64; 6] {
    let reaction = |suffix: &str, unit: &str| {
        reading(
            result,
            &format!("result:support-action:4:case:6:anchor:{suffix}"),
            "anchor",
            unit,
        )
    };
    [
        reading(result, "result:disp:tip:uy", "tip", "mm"),
        reading(result, "result:disp:tip:uz", "tip", "mm"),
        reaction("Fy", "N"),
        reaction("Fz", "N"),
        reaction("My", "N*m"),
        reaction("Mz", "N*m"),
    ]
}

#[test]
fn an_unformable_envelope_operand_cannot_withhold_a_valid_case() {
    let mut data = loaded(1000.);
    let mode = PreviewSolverMode::SparseInteractive;
    let original = Model::from_records(data.clone()).unwrap();
    let expected = solve(&original, mode);
    let mut envelope = row("envelope", "range");
    list(&mut envelope, "operands", &["case"]);
    let mut term = row("term", "factor");
    text(&mut term, "combination", "sum");
    text(&mut term, "operand", "range");
    q(&mut term, "factor", 1.25, "1");
    data.records
        .extend([envelope, row("combination", "sum"), term]);
    for method in ["algebraic", "absolute", "srss"] {
        text(get(&mut data, "sum"), "method", method);
        let model = original.changed(data.clone()).unwrap();
        assert_ne!(original.state_id(), model.state_id());
        assert_eq!(solve(&model, mode), expected);
    }
}

#[test]
fn both_modes_bind_the_case_and_reverse_only_the_affected_components() {
    let data = loaded(1000.);
    let model = Model::from_records(data.clone()).unwrap();
    let reopened = Model::open(model.stored()).unwrap();
    let edited = model.changed(loaded(-1000.)).unwrap();
    assert_ne!(model.state_id(), edited.state_id());
    let mut with_spectrum = data;
    with_spectrum.records.push(row("spectrum", "S"));
    let mut point = row("spectrum_point", "P1");
    text(&mut point, "spectrum", "S");
    q(&mut point, "frequency", 20.0, "Hz");
    q(&mut point, "g_multiple", 2.0, "1");
    with_spectrum.records.push(point);
    let annotated = model.changed(with_spectrum).unwrap();
    for mode in [
        PreviewSolverMode::SparseInteractive,
        PreviewSolverMode::DenseScrutiny,
    ] {
        let answer = solve(&model, mode);
        assert_eq!(answer, solve(&reopened, mode));
        assert_eq!(answer, solve(&annotated, mode));
        let [y, z, fy, fz, my, mz] = signed_components(&answer);
        assert!(y > 0.0 && z < 0.0 && fy < 0.0 && fz > 0.0 && my < 0.0 && mz < 0.0);
        assert_eq!(
            signed_components(&solve(&edited, mode)),
            [-y, z, -fy, fz, my, -mz]
        );
    }
}

#[test]
fn a_missing_pressure_choice_is_not_an_empty_region_list() {
    let mut data = loaded(1000.);
    let answered = Model::from_records(data.clone()).unwrap();
    get(&mut data, "case").fields.remove("pressure_regions");
    let unanswered = Model::from_records(data).unwrap();
    let answered = Model::open(answered.stored()).unwrap();
    let unanswered = Model::open(unanswered.stored()).unwrap();
    assert_eq!(answered.records().project, unanswered.records().project);
    assert_ne!(answered.state_id(), unanswered.state_id());
    let explicit = answered.straight_static_input().unwrap();
    let omitted = unanswered.straight_static_input().unwrap();
    assert_eq!(
        explicit["model"]["load_cases"][0]["pressure_regions"],
        json!([])
    );
    assert!(omitted["model"]["load_cases"][0]
        .get("pressure_regions")
        .is_none());
    #[cfg(not(swbpipe_replay))]
    for mode in [
        PreviewSolverMode::SparseInteractive,
        PreviewSolverMode::DenseScrutiny,
    ] {
        assert_eq!(solve(&answered, mode), solve(&unanswered, mode));
    }
}

#[test]
fn opening_an_invalid_hanger_never_reaches_a_solve() {
    let attempt = |input: &Draft| {
        let raw = serde_json::to_string(input).unwrap();
        let model = Model::open(&raw).map_err(|d| format!("{d:?}"))?;
        solve_straight_model(&model, PreviewSolverMode::SparseInteractive)
    };
    for kind in [
        "\u{feff}",
        "invalid",
        "variable_spring_hanger",
        "constant_effort_support",
    ] {
        for family in ["guide", "anchor"] {
            for dofs in [&["UZ"][..], &["UX", "UY", "UZ", "RX", "RY", "RZ"][..]] {
                let mut input = loaded(1000.);
                let support = get(&mut input, "anchor");
                text(support, "family", family);
                list(support, "restraints", dofs);
                text(support, "hanger_type", kind);
                let message = attempt(&input).unwrap_err();
                assert!(message.contains("support[anchor].hanger_type"), "{message}");
            }
        }
    }
}

#[test]
fn valid_hangers_and_an_explicit_guide_reach_their_own_laws() {
    let mut guided = loaded(1000.);
    let mut guide = row("support", "hanger");
    text(&mut guide, "family", "guide");
    text(&mut guide, "node", "tip");
    list(&mut guide, "restraints", &["UZ"]);
    guided.records.push(guide);
    let rigid = Model::from_records(guided).unwrap();
    for mode in [
        PreviewSolverMode::SparseInteractive,
        PreviewSolverMode::DenseScrutiny,
    ] {
        let guided = solve(&rigid, mode);
        let tip = |answer: &Value| reading(answer, "result:disp:tip:uz", "tip", "mm");
        assert_eq!(tip(&guided), 0.0);
        for family in [
            "spring_hanger",
            "variable_spring_hanger",
            "constant_effort_support",
        ] {
            let mut data = suspended(family);
            let unanswered = Model::from_records(data.clone()).unwrap();
            assert_eq!(
                solve_straight_model(&unanswered, mode).unwrap_err(),
                "case[case].support[hanger].behaviour is missing"
            );
            let mut offered = data.clone();
            let mut choice = behaviour("setting", "case", "hanger", "as_designed");
            let field = choice.fields.get_mut("behaviour").unwrap();
            field.entered = None;
            field.offered = Some(Datum::Text("as_designed".into()));
            offered.records.push(choice);
            let pending = unanswered.changed(offered).unwrap();
            assert_eq!(
                solve_straight_model(&pending, mode).unwrap_err(),
                "case[case].support[hanger].behaviour is missing"
            );
            for answer in ["locked", "left_out"] {
                let mut trial = data.clone();
                trial
                    .records
                    .push(behaviour("setting", "case", "hanger", answer));
                let rejected = unanswered.changed(trial).unwrap();
                assert!(solve_straight_model(&rejected, mode)
                    .unwrap_err()
                    .contains(answer));
            }
            data.records
                .push(behaviour("setting", "case", "hanger", "as_designed"));
            let model = unanswered.changed(data).unwrap();
            let model = Model::open(model.stored()).unwrap();
            let response = solve(&model, mode);
            assert_ne!(tip(&response), tip(&guided), "{family}");
        }
    }
}

#[test]
fn constant_effort_is_applied_in_full_or_the_engineering_entry_refuses_it() {
    let mut draft = suspended("constant_effort_support");
    q(get(&mut draft, "hanger"), "constant_load", 200., "N");
    draft
        .records
        .push(behaviour("setting", "case", "hanger", "as_designed"));
    let valid = Model::from_records(draft.clone()).unwrap();
    for mode in [
        PreviewSolverMode::SparseInteractive,
        PreviewSolverMode::DenseScrutiny,
    ] {
        let solved = solve(&Model::open(valid.stored()).unwrap(), mode);
        let [_, uz, _, fz, _, _] = signed_components(&solved);
        assert!((uz + 0.09872944032064843).abs() < 1e-13);
        assert!((fz - 200.).abs() < 1e-9);
        let applied = reading(
            &solved,
            "result:support-action:4:case:6:hanger:Fz",
            "hanger",
            "N",
        );
        assert!((applied - 200.).abs() < 1e-9);
        for dofs in [&[][..], &["RZ"][..], &["UX", "UZ"][..]] {
            let mut data = draft.clone();
            list(get(&mut data, "hanger"), "restraints", dofs);
            let input = Model::from_records(data).unwrap();
            let open = Model::open(input.stored()).unwrap();
            match solve_straight_model(&open, mode) {
                Err(error) => assert!(error.contains("support[hanger].restraints"), "{error}"),
                Ok(envelope) => {
                    let response = serde_json::to_value(envelope).unwrap();
                    panic!("ambiguous hanger {dofs:?} returned {} with [uy,uz,Fy,Fz,My,Mz] {:?} and {:?}",
                        response["status"]["mechanics"],signed_components(&response),
                        response["diagnostics"].as_array().unwrap().iter().map(|d|&d["code"]).collect::<Vec<_>>());
                }
            }
        }
        let mut absent = draft.clone();
        get(&mut absent, "hanger").fields.remove("constant_load");
        let missing = Model::from_records(absent).unwrap();
        assert_eq!(
            solve_straight_model(&missing, mode).unwrap_err(),
            "support[hanger].constant_load is missing"
        );
        for magnitude in [-1., 0., 1e308] {
            let mut data = draft.clone();
            q(get(&mut data, "hanger"), "constant_load", magnitude, "kN");
            let input = Model::from_records(data).unwrap();
            let error = solve_straight_model(&input, mode).unwrap_err();
            assert!(error.contains("support[hanger].constant_load"), "{error}");
        }
    }
}

#[test]
fn no_inactive_hanger_axis_can_be_reported_as_a_solved_restraint() {
    for family in [
        "constant_effort_support",
        "variable_spring_hanger",
        "spring_hanger",
    ] {
        let mut data = suspended(family);
        list(get(&mut data, "hanger"), "restraints", &["RX", "UZ"]);
        q(get(&mut data, "tip-action"), "moment_x", 1000., "N*m");
        data.records
            .push(behaviour("choice", "case", "hanger", "as_designed"));
        let model = Model::from_records(data).unwrap();
        for mode in [
            PreviewSolverMode::SparseInteractive,
            PreviewSolverMode::DenseScrutiny,
        ] {
            match solve_straight_model(&Model::open(model.stored()).unwrap(), mode) {
                Err(message) => {
                    assert!(message.contains("support[hanger].restraints"), "{message}")
                }
                Ok(result) => {
                    let response = serde_json::to_value(result).unwrap();
                    panic!(
                        "{family} returned {} with RX stated and tip rotation {} rad",
                        response["status"]["mechanics"],
                        reading(&response, "result:disp:tip:rx", "tip", "rad")
                    );
                }
            }
        }
    }
}
