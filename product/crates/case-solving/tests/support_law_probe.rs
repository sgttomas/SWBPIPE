//! The reviewer entry of the nonlinear support law gate, compiled only with
//! `--features support-law-probe` (no dev-dependency enables it):
//!
//! ```text
//! cargo test --locked --manifest-path product/Cargo.toml -p open_pipe_stress_product_physics --features support-law-probe --test support_law_probe
//! ```
//!
//! `support_law_probe::with_alteration(alter, || solve)` runs a document solve with
//! `alter(case_id, held_solve, rows, reactions)` applied, in every case, to the
//! rows the gate judges (each nonlinear support's state, displacement, relative
//! displacement, final reaction and normal rows, the nodal displacements, and every
//! support action component, the pressure-free route's support vectors included,
//! and the model's values, moved grounds, free-row report and held states, entered
//! as rows of kind `support_law_input_*`) and to the reaction vector its node
//! totals come from (global DOF = 6 × node
//! index + DOF, UX..RZ = 0..5). It returns the solve's output and each gate call
//! (`GateCall`: the case, whether it is a held-status solve, the laws its findings
//! name and the facts they name, each support's free-row bound, `None` where its
//! DOF is not a free row, and where each fact was read, `sources`);
//! `support_law_probe::recorded(solve)` does the same unaltered. The published rows
//! are the product's own; a case the gate refuses publishes nothing.
//!
//! A support's force is published in more than one row: its final reaction row,
//! its action component at its DOF (on the pressure-free route, the component of
//! its support vector), and the node total the reaction vector carries. An
//! alteration that is to show a law of the support's own force alters every one
//! of them (`set_force` below); one row altered alone is refused first because
//! the rows disagree (`ForceRowsDisagree`). A reviewer writes
//! their own cases in a file like this one, outside the product's sources: a
//! cancelling free row is a long inclined member under a tiny load with an open
//! gap at its tip, judged on both sides of its row's bound.
#![cfg(feature = "support-law-probe")]
use open_pipe_stress_product_physics::{run_linear_static_preview_value_with_mode, support_law_probe, PreviewSolverMode, ResultMetadata};
use serde_json::{json, Value};
use support_law_probe::{ResultItem, Source};

#[path = "common/support_law_faults.rs"]
mod faults;
#[path = "common/original_support_inputs.rs"]
mod original_support_inputs;

/// Publishes `value` as the support's force in every row that states it: its final
/// reaction row and each of its action components named `component`.
fn set_force(rows: &mut [ResultItem], support: &str, component: &str, value: f64) {
    for row in rows.iter_mut().filter(|r| r.entity_ref == support) {
        let own = row.kind == "nonlinear_support_final_reaction"
            || (row.kind == "support_reaction_component_v2" && row.metadata.as_ref().is_some_and(|m| m.component == component));
        if own {
            row.value = value;
        }
    }
}

fn q(value: f64, unit: &str) -> Value {
    json!({"value": value, "unit": unit})
}

/// A 1 m pressure-free cantilever with a one-way rest at its tip, lifted by 5 kN.
fn document() -> Value {
    document_with((1.0, 0.0, 0.0), json!({"behavior": "one_way", "dof": "UY", "initial_state": "active", "active_when": "positive_reaction"}), ("global_y", 5000.0))
}

fn document_with(tip: (f64, f64, f64), nonlinear: Value, load: (&str, f64)) -> Value {
    let p = "support_law_probe_example_invented";
    json!({"model": {"schema_version": "0.9.0", "document_kind": "openpipestress.product_preview.model",
        "project": {"id": "project:probe", "units": {"length": "m", "force": "N", "angle": "rad", "pressure": "Pa", "stress": "Pa", "temperature": "degC"}},
        "analysis_status": {"mechanics": "ready_for_preview_diagnostics", "rule_check": "not_performed_user_rule_inputs_missing", "professional_acceptance": "not_provided"},
        "nodes": [{"id": "node:0", "position": {"x": 0.0, "y": 0.0, "z": 0.0}, "provenance": p}, {"id": "node:1", "position": {"x": tip.0, "y": tip.1, "z": tip.2}, "provenance": p}],
        "pipe_segments": [{"id": "pipe:0-1", "from": "node:0", "to": "node:1", "section": {"outside_diameter": q(0.12, "m"), "wall_thickness": q(0.01, "m")}, "material": "material:m", "y_reference": {"x": 0.0, "y": 1.0, "z": 0.0}, "provenance": p}],
        "materials": [{"id": "material:m", "elastic_modulus": q(200e9, "Pa"), "shear_modulus": q(80e9, "Pa"), "provenance": p}],
        "supports": [{"id": "support:root", "node": "node:0", "family": "anchor", "restraints": ["UX", "UY", "UZ", "RX", "RY", "RZ"], "provenance": p},
            {"id": "support:rest", "node": "node:1", "family": "nonlinear", "restraints": [], "provenance": p, "nonlinear": nonlinear}],
        "components": [],
        "load_cases": [{"id": "case:c", "primitive_loads": [{"id": "load:0", "category": "concentrated_force", "target": {"type": "node", "node": "node:1"}, "direction": load.0, "magnitude": q(load.1, "N"), "dimension": "force", "provenance": p}], "provenance": p}],
        "combinations": []}, "materials": []})
}

#[test]
fn a_released_rest_carrying_one_newton_is_refused() {
    let solve = || serde_json::to_value(run_linear_static_preview_value_with_mode(document(), PreviewSolverMode::SparseInteractive).unwrap()).unwrap();
    let right = solve();
    assert_eq!(right["status"]["mechanics"], "MECHANICS_SOLVED");
    // The rest's force, 1 N, in each of its rows and in the node total (UY of node 1).
    let (altered, calls) = support_law_probe::with_alteration(
        |_case, _held, rows, reactions| {
            set_force(rows, "support:rest", "Fy", 1.0);
            reactions[6 + 1] = 1.0;
        },
        solve,
    );
    assert_eq!(altered["status"]["mechanics"], "MODEL_INCOMPLETE");
    assert!(altered["results"].as_array().unwrap().is_empty());
    assert!(altered["diagnostics"].as_array().unwrap().iter().any(|d| d["code"] == "NONLINEAR_SUPPORT_LAW_UNMET"));
    assert_eq!(calls[0].laws[0], support_law_probe::Law::ReleasedCarriesForce, "{calls:?}");
    assert!(!calls[0].laws.contains(&support_law_probe::Law::ForceRowsDisagree), "{calls:?}");
}

/// The same 1 N in the final reaction row alone: the support's rows disagree, which
/// is refused before any law of its force is judged.
#[test]
fn one_force_row_altered_alone_is_refused_as_disagreeing_rows() {
    let solve = || serde_json::to_value(run_linear_static_preview_value_with_mode(document(), PreviewSolverMode::SparseInteractive).unwrap()).unwrap();
    let (altered, calls) = support_law_probe::with_alteration(
        |_case, _held, rows, _reactions| {
            rows.iter_mut().find(|r| r.kind == "nonlinear_support_final_reaction" && r.entity_ref == "support:rest").unwrap().value = 1.0;
        },
        solve,
    );
    assert_eq!(altered["status"]["mechanics"], "MODEL_INCOMPLETE");
    assert_eq!(calls[0].laws[0], support_law_probe::Law::ForceRowsDisagree, "{calls:?}");
}

/// A cancelling free row: a 1,000 m inclined member, 1e-6 N at its tip, an open
/// 1 mm gap there. Its published force is the free row's residual; at the row's
/// bound it publishes, at twice the bound it is refused.
#[test]
fn a_cancelling_free_row_on_both_sides_of_its_bound() {
    let gap = json!({"behavior": "gap", "dof": "UX", "initial_state": "inactive", "closes_when": "positive_displacement", "gap": q(0.001, "m")});
    let doc = document_with((1000.0, 1000.0 / 3.0, 1000.0 / 7.0), gap, ("global_z", 1e-6));
    let solve = || serde_json::to_value(run_linear_static_preview_value_with_mode(doc.clone(), PreviewSolverMode::DenseScrutiny).unwrap()).unwrap();
    let (right, calls) = support_law_probe::recorded(solve);
    assert_eq!(right["status"]["mechanics"], "MECHANICS_SOLVED");
    let bound = calls[0].bounds[0].1.expect("a free row");
    thread_local!(static AT: std::cell::Cell<f64> = const { std::cell::Cell::new(0.0) });
    for (factor, refused) in [(1.0, false), (2.0, true)] {
        AT.with(|a| a.set(factor * bound));
        let (envelope, calls) = support_law_probe::with_alteration(
            |_case, _held, rows, reactions| {
                let f = AT.with(|a| a.get());
                set_force(rows, "support:rest", "Fx", f);
                reactions[6] = f;
            },
            solve,
        );
        assert_eq!(calls[0].laws.is_empty(), !refused, "{factor} x {bound}: {calls:?}");
        assert_eq!(envelope["status"]["mechanics"] == "MODEL_INCOMPLETE", refused);
    }
}

#[test]
fn every_case_reaches_the_law_and_each_released_boundary_rejects_a_force() {
    let mut doc: Value = serde_json::from_str(include_str!("../../../reference/validation/references/rt_a3_s6/requests/ls1_a1.json")).unwrap();
    doc["model"]["schema_version"] = json!(open_pipe_stress_product_physics::MODEL_SCHEMA_VERSION);
    let tip = doc["model"]["nodes"].as_array().unwrap().iter().position(|n| n["id"] == "node:T").unwrap();
    for mode in [PreviewSolverMode::DenseScrutiny, PreviewSolverMode::SparseInteractive] {
        let solve = || serde_json::to_value(run_linear_static_preview_value_with_mode(doc.clone(), mode).unwrap()).unwrap();
        let (answer, calls) = support_law_probe::recorded(solve);
        assert_eq!(answer["status"]["mechanics"], "MECHANICS_SOLVED");
        assert_eq!(answer["results"].as_array().unwrap().len(), 1666);
        let names = ["load:ACTIVE", "load:LIFTED", "load:BOUNDARY", "load:ROT-ACTIVE", "load:ROT-LIFTED", "load:ROT-BOUNDARY"];
        assert_eq!(calls.iter().map(|c| c.case.as_str()).collect::<Vec<_>>(), names);
        assert!(calls.iter().all(|c| !c.held && c.laws.is_empty() && c.facts.is_empty()));
        for target in ["load:BOUNDARY", "load:ROT-BOUNDARY"] {
            let (bad, observed) = support_law_probe::with_alteration(move |case, held, rows, reactions| {
                if case == target {
                    assert!(!held);
                    set_force(rows, "support:PROP", "Fz", 1.0);
                    reactions[6 * tip + 2] = 1.0;
                }
            }, solve);
            assert_eq!(bad["status"]["mechanics"], "MODEL_INCOMPLETE");
            assert!(bad["results"].as_array().unwrap().is_empty());
            assert!(bad["diagnostics"].as_array().unwrap().iter().any(|d|
                d["code"] == "NONLINEAR_SUPPORT_LAW_UNMET" && d["severity"] == "blocking"));
            let fault = observed.iter().find(|c| c.case == target).unwrap();
            assert!(fault.laws.contains(&support_law_probe::Law::ReleasedCarriesForce));
            assert!(!fault.laws.contains(&support_law_probe::Law::ForceRowsDisagree));
        }
    }
}
