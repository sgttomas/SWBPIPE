use super::*;

fn request() -> serde_json::Value {
    let mut model: serde_json::Value = serde_json::from_str(include_str!("../../../../fixtures/product_preview/numerical_sensitive_torsion_model.json")).unwrap();
    let mut second = model["load_cases"][0].clone();
    second["id"] = "case:signed-companion".into();
    second["primitive_loads"][0]["id"] = "torque:signed-companion".into();
    second["primitive_loads"][0]["magnitude"]["value"] = (-2e-8).into();
    // The existing summary is normal stress, not an equivalent torsional stress.
    // Add an independent axial action so the second case truly governs it.
    second["primitive_loads"].as_array_mut().unwrap().push(serde_json::json!({
        "id":"force:axial-companion","category":"concentrated_force","dimension":"force",
        "direction":"global_x","magnitude":{"value":1000,"unit":"N"},
        "target":{"type":"node","node":"tip"},
        "provenance":"invented_source_recovery_multicase_control_no_external_project_data"
    }));
    model["load_cases"].as_array_mut().unwrap().push(second);
    serde_json::json!({"model":model,"materials":[]})
}

fn run(value: serde_json::Value, mode: PreviewSolverMode, per_case_limit: usize, invocation_limit: usize) -> (MechanicsEnvelope, SourceRecoveryBudget) {
    let (request, capture) = source_receipt::CapturedInvocation::parse(value, mode).unwrap();
    let mut budget = SourceRecoveryBudget { per_case_limit, invocation_limit, charged: 0, failed_charged: 0, publication_charged: 0, rejected: 0, attempts: 0, ..Default::default() };
    let result = run_linear_static_preview_captured(request, mode, Some(&capture), &mut budget);
    (result, budget)
}

#[test]
fn dry_multicase_recovery_charges_the_selected_source_budget() {
    for mode in [PreviewSolverMode::DenseScrutiny, PreviewSolverMode::SparseInteractive] {
        let (result, budget) = run(request(), mode, PHYSICS_SOURCE_WORK_LIMIT, SOURCE_BLOCKS_INVOCATION_WORK_LIMIT);
        assert_eq!(result.status.mechanics, "MECHANICS_SOLVED", "{:?}", result.diagnostics);
        assert_eq!(result.producer.semantic_contract_id, PRESSURE_SOURCE_SEMANTIC_CONTRACT_ID, "{mode:?}");
        assert!(result.source_block_recovery.is_some());
        assert!(budget.attempts > 0 && budget.charged > budget.publication_charged && budget.publication_charged > 0);
        let (limited, budget) = run(request(), mode, PHYSICS_SOURCE_WORK_LIMIT, 0);
        assert!(limited.source_block_recovery.is_none());
        assert_eq!(budget.charged, 0);
        assert_eq!((budget.failed_charged, budget.publication_charged), (0, 0));
        assert_eq!(limited.producer.semantic_contract_id, PRESSURE_SEMANTIC_CONTRACT_ID);
    }
}
