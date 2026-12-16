//! Check input dimensions at entry and verify the changed force against a cantilever in both solvers.
#[path = "support/native.rs"]
pub mod native;
use native::*;
#[path = "../../model-records/tests/support/cantilever.rs"]
pub mod beam;
use open_pipe_stress_product_physics::{solve_straight_model, PreviewSolverMode};

#[test]
fn a_quantity_requires_its_own_value_and_unit_on_the_same_request() {
    trial(|t| {
        for (record, id, key, unit) in [
            ("material", "material", "elastic_modulus", "GPa"),
            ("section", "section", "wall_thickness", "mm"),
            ("node", "end", "x", "m"),
        ] {
            for invalid in [
                json!(2.),
                json!({"value":2.}),
                json!({"unit":unit}),
                q(2., "kN"),
            ] {
                t.reject(fields(record, id, json!({(key):invalid})));
            }
            t.apply(fields(record, id, json!({(key):q(2.,unit)})));
            t.quantity(id, key, 2., unit);
        }
    });
}

#[test]
fn entered_kilonewtons_reach_the_static_solution_once() {
    starting_with(Model::from_records(beam::loaded(1000.)).unwrap(), |t| {
        t.reject(enter(
            "update_load",
            "tip-action",
            json!({"force_y":q(1.25,"m")}),
        ));
        t.apply(enter(
            "update_load",
            "tip-action",
            json!({"force_y":q(1.25,"kN")}),
        ));
        t.quantity("tip-action", "force_y", 1.25, "kN");
        let i = std::f64::consts::PI * (0.2_f64.powi(4) - 0.18_f64.powi(4)) / 64.;
        let displacement = 1_250. * 2_f64.powi(3) / (3. * 200e9 * i) * 1000.;
        for mode in [
            PreviewSolverMode::SparseInteractive,
            PreviewSolverMode::DenseScrutiny,
        ] {
            let solved =
                serde_json::to_value(solve_straight_model(t.model(), mode).unwrap()).unwrap();
            assert_eq!(solved["status"]["mechanics"], "MECHANICS_SOLVED");
            for (id, value, unit) in [
                ("result:disp:tip:uy", displacement, "mm"),
                ("result:support-action:4:case:6:anchor:Fy", -1250., "N"),
                ("result:support-action:4:case:6:anchor:Mz", -2500., "N*m"),
            ] {
                let actual = solved["results"]
                    .as_array()
                    .unwrap()
                    .iter()
                    .find(|r| r["id"] == id)
                    .unwrap();
                assert_eq!(actual["unit"], unit);
                let v = actual["value"].as_f64().unwrap();
                assert!(
                    (v - value).abs() <= 1e-12 * value.abs(),
                    "{id} {v} != {value}"
                );
            }
        }
    });
}
