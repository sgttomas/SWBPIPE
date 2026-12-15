//! Exercise the public model API without the window or an operation engine.
#[path = "../../crates/model-records/tests/support/cantilever.rs"]
mod cantilever;
use cantilever::{geometry, get, loaded, properties, q};
use open_pipe_stress_canonical_json::model::{Draft, Model};
use open_pipe_stress_product_physics::{solve_straight_model, PreviewSolverMode};
use serde_json::json;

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

fn main() {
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
