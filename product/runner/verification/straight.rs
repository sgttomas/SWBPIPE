//! Exercise the public model API without the window or an operation engine.
#[path = "../../crates/model-records/tests/support/cantilever.rs"]
mod cantilever;
use cantilever::{geometry, get, loaded, properties, q};
use open_pipe_stress_canonical_json::document_validator::{
    validate_model_document, validation_report,
};
use open_pipe_stress_canonical_json::model::{Draft, Model};
use open_pipe_stress_product_physics::{solve_straight_model, PreviewSolverMode};
use serde_json::{json, Value};
use std::io;

fn entered(system: &str, fy: f64) -> Draft {
    let mut data = loaded(fy);
    if system == "SI" {
        q(get(&mut data, "tip"), "x", 2.0, "m");
        for id in ["root", "tip"] {
            q(get(&mut data, id), "y", 0.0, "m");
        }
        q(get(&mut data, "root"), "x", 0.0, "m");
    }
    if system == "US" {
        let inch = 0.0254;
        let pound_force = 0.45359237 * 9.80665;
        for id in ["root", "tip"] {
            let node = get(&mut data, id);
            q(node, "x", if id == "tip" { 2.0 / inch } else { 0.0 }, "in");
            q(node, "z", 0.0, "in");
        }
        let section = get(&mut data, "section");
        q(section, "outside_diameter", 0.2 / inch, "in");
        q(section, "wall_thickness", 0.01 / inch, "in");
        q(section, "corrosion_allowance", 0.0, "in");
        q(
            get(&mut data, "material"),
            "elastic_modulus",
            200e9 * inch * inch / pound_force,
            "psi",
        );
        q(
            get(&mut data, "tip-action"),
            "force_y",
            fy / pound_force,
            "lbf",
        );
        q(
            get(&mut data, "tip-action"),
            "force_z",
            -400.0 / pound_force,
            "lbf",
        );
    }
    data
}

fn original_hanger() {
    let (earlier, raw): (Value, Value) = serde_json::from_reader(io::stdin()).unwrap();
    assert!(earlier["supports"].as_array().unwrap().contains(&raw));
    let refused = Model::open(&earlier.to_string()).unwrap_err();
    assert_eq!(refused[0].code, "MODEL-SHAPE");
    assert_eq!(refused, validate_model_document(&earlier));
    assert_eq!(validation_report(&earlier)["blocking"], true);
    let id = raw["id"].as_str().unwrap();
    let family = raw["family"].as_str().unwrap();
    let token = raw["hanger"]["hanger_type"].as_str().unwrap();
    assert_eq!(id, "support:K18");
    assert_eq!(token, "\u{feff}");
    let mut state = cantilever::suspended(family);
    let row = get(&mut state, "hanger");
    row.id = id.into();
    cantilever::text(row, "hanger_type", token);
    cantilever::list(row, "restraints", &[raw["restraints"][0].as_str().unwrap()]);
    let model = Model::from_records(loaded(1000.)).unwrap();
    let text = serde_json::to_string(&state).unwrap();
    for trial in [
        Model::from_records(state.clone()),
        Model::open(&text),
        model.changed(state),
        model.changed_text(&text),
    ] {
        let issues = trial.unwrap_err();
        assert_eq!(issues.len(), 1);
        assert_eq!(issues[0].path, format!("support[{id}].hanger_type"));
        assert_eq!(issues[0].affected_refs, [id]);
        assert!(issues[0].is_blocking());
    }
}

fn main() {
    original_hanger();
    for family in [
        "spring_hanger",
        "variable_spring_hanger",
        "constant_effort_support",
    ] {
        let mut data = cantilever::suspended(family);
        let pending = Model::from_records(data.clone()).unwrap();
        data.records.push(cantilever::behaviour(
            "setting",
            "case",
            "hanger",
            "as_designed",
        ));
        let chosen = pending.changed(data).unwrap();
        for mode in [
            PreviewSolverMode::SparseInteractive,
            PreviewSolverMode::DenseScrutiny,
        ] {
            assert_eq!(
                solve_straight_model(&pending, mode).unwrap_err(),
                "case[case].support[hanger].behaviour is missing"
            );
            let available = solve_straight_model(&chosen, mode).unwrap();
            assert_eq!(
                serde_json::to_value(available).unwrap()["status"]["mechanics"],
                "MECHANICS_SOLVED"
            );
        }
    }
    let start = Model::from_records(properties()).unwrap();
    let placed = start.changed(geometry(start.records().clone())).unwrap();
    assert_ne!(start.state_id(), placed.state_id());
    for system in ["SI", "mixed", "US"] {
        let first = placed.changed(entered(system, 1000.0)).unwrap();
        let reverse = first.changed(entered(system, -1000.0)).unwrap();
        assert_ne!(first.state_id(), reverse.state_id());
        for (sign, original) in [(1, &first), (-1, &reverse)] {
            let current = Model::open(original.stored()).unwrap();
            assert_eq!(current.records(), original.records());
            assert_eq!(current.stored(), original.stored());
            let input = current.straight_static_input().unwrap();
            for mode in [
                PreviewSolverMode::SparseInteractive,
                PreviewSolverMode::DenseScrutiny,
            ] {
                let seen = solve_straight_model(&current, mode).unwrap();
                println!(
                    "{}",
                    json!({"system":system,"sign":sign,"mode":mode.as_str(),
                    "text":current.stored(),"identity":current.state_id(),"request":input,"answer":seen})
                );
            }
        }
    }
}
