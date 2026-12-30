//! The saved O-1 line has one rest. Its reaction depends on the choice in each case.
pub mod support;
use support::*;
use swbpipe_case_solving::{PreviewSolverMode, solve_straight_model};

fn study() -> Model {
    let original = Model::open(include_str!("fixtures/pressurised-bend.json")).unwrap();
    let mut doc = json!(original.records());
    let records = doc["records"].as_array_mut().unwrap();
    let find = |id: &str| records.iter().find(|row| row["id"] == id).unwrap().clone();
    let mut excluded = find("case:main");
    let mut heavy = excluded.clone();
    let mut load = find("load:S:FZ");
    excluded["id"] = json!("exclude");
    excluded["fields"]["pressure_elongation"]["entered"]["value"] = json!(false);
    heavy["id"] = json!("O1-CONTACT");
    heavy["fields"]["loads"]["entered"]["value"] = json!(["heavy"]);
    load["id"] = json!("heavy");
    load["fields"]["force_z"]["entered"]["value"] = q(-400., "N");
    records.extend([excluded, heavy, load]);
    let authored = Model::open(&doc.to_string()).unwrap();
    Model::open(authored.stored()).unwrap()
}

#[test]
fn pressure_lifts_the_lightly_loaded_pipe_only_when_the_case_includes_lengthening() {
    let model = study();
    let package: Value = serde_json::from_str(include_str!(
        "../../reference/validation/references/rt_a3_nonlinear/references.json"
    ))
    .unwrap();
    for mode in [
        PreviewSolverMode::SparseInteractive,
        PreviewSolverMode::DenseScrutiny,
    ] {
        let reply = solve_straight_model(&model, mode).unwrap();
        assert_eq!(reply.status.mechanics, "MECHANICS_SOLVED");
        for (id, reference_id) in [
            ("case:main", "O1-LIFT"),
            ("O1-CONTACT", "O1-CONTACT"),
            ("exclude", "exclude"),
        ] {
            let find = |kind: &str, unit: &str| {
                let mut rows = reply.results.iter().filter(|r| {
                    r.entity_ref == "support:REST"
                        && r.kind == kind
                        && r.basis_ref
                            .as_ref()
                            .is_some_and(|b| b.ref_type == "load_case" && b.ref_id == id)
                });
                let item = rows.next().unwrap();
                assert!(rows.next().is_none());
                assert_eq!(item.unit, unit);
                item.value
            };
            // Why: Without lengthening the vertical force at the rest goes entirely into the rest.
            let (state, force, lift) = if id == "exclude" {
                (1., 100., 0.)
            } else {
                let reference = package["cases"]
                    .as_array()
                    .unwrap()
                    .iter()
                    .find(|c| c["id"] == reference_id)
                    .unwrap();
                let support = &reference["nonlinear_supports"]["support:REST"];
                let state = match support["state"].as_str().unwrap() {
                    "inactive" => 0.,
                    "active" => 1.,
                    other => panic!("unexpected O-1 state {other}"),
                };
                assert_eq!(support["reaction"]["unit"], "N");
                assert_eq!(support["separation"]["unit"], "m");
                (
                    state,
                    support["reaction"]["value"].as_f64().unwrap(),
                    support["separation"]["value"].as_f64().unwrap(),
                )
            };
            assert_eq!(
                find("nonlinear_support_active_set_state_code", "state_code"),
                state,
                "{id}"
            );
            assert!(
                (find("nonlinear_support_final_reaction", "N") - force).abs() <= 1e-4,
                "{id}"
            );
            assert!(
                (find("nonlinear_support_final_displacement", "mm") * 1e-3 - lift).abs() <= 1e-12,
                "{id}"
            );
        }
    }
}
