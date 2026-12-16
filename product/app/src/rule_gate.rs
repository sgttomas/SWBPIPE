fn qualify_rule_mechanics(model: &Value, envelope: &Value) -> Result<(), String> {
    qualify_rule_mechanics_with_context(model, envelope, None)
}
fn qualify_rule_mechanics_with_context(model: &Value, envelope: &Value, invocation: Option<&Value>) -> Result<(), String> {
    if let Some(context) = invocation {
        if context.pointer("/request/model") != Some(model) { return Err("RULE_NUMERICAL_INVOCATION_MODEL_MISMATCH".into()); }
    }
    if envelope.pointer("/status/mechanics").and_then(Value::as_str) != Some("MECHANICS_SOLVED") {
        return Err("RULE_MECHANICS_NOT_SOLVED: solve the current model before binding solver results".into());
    }
    let project = model.pointer("/project/id").and_then(Value::as_str)
        .filter(|id| !id.trim().is_empty())
        .ok_or("RULE_NUMERICAL_CASE_COVERAGE_UNAVAILABLE: current model project.id is required")?;
    if envelope["model_ref"].as_str() != Some(project) {
        return Err("RULE_NUMERICAL_PROJECT_MISMATCH: recompute for the supplied model".into());
    }
    let cases = model["load_cases"].as_array().filter(|cases| !cases.is_empty())
        .ok_or("RULE_NUMERICAL_CASE_COVERAGE_UNAVAILABLE: supply nonempty current model.load_cases")?;
    let mut ids = std::collections::HashSet::new();
    let mut refs = Vec::with_capacity(cases.len());
    for case in cases {
        let id = case["id"].as_str().filter(|id| !id.trim().is_empty())
            .ok_or("RULE_NUMERICAL_CASE_COVERAGE_UNAVAILABLE: every load case needs an explicit id")?;
        if !ids.insert(id) {
            return Err("RULE_NUMERICAL_CASE_COVERAGE_UNAVAILABLE: duplicate load case id".into());
        }
        refs.push(json!({"ref_type":"load_case", "ref_id":id}));
    }
    // T0R: only a fresh identity is rule-eligible (precision-1 and
    // source-blocks-1 are refused by name, B1 and B4/D1 (b)).
    // A2 item 10: validate first, so a tampered source is unsupported.
    let standing = open_pipe_stress_result_export::semantic_contract::numerical_use_standing_with_context(envelope, &refs, invocation);
    let contract = envelope.pointer("/producer/semantic_contract_id").and_then(Value::as_str).unwrap_or_default();
    if standing != "unsupported" {
        if let Some(reason) = open_pipe_stress_result_export::semantic_contract::standing_reason(envelope) {
            return Err(format!("RULE_NUMERICAL_NEEDS_RECOMPUTE: {reason}"));
        }
    }
    // A retired 0.1.0 source carries no producer id; its reader refuses it, so it is unsupported below.
    if !contract.is_empty() && !open_pipe_stress_result_export::semantic_contract::is_fresh_identity(contract) {
        return Err("RULE_NUMERICAL_SOURCE_UNSUPPORTED: recompute with a supported producer and semantic contract".into());
    }
    match standing {
        "numerically_eligible" => Ok(()),
        "unsupported" => Err("RULE_NUMERICAL_SOURCE_UNSUPPORTED: recompute with a supported producer and semantic contract".into()),
        _ => Err("RULE_NUMERICAL_NEEDS_RECOMPUTE: complete passing or source-qualified numerical evidence is required for every current load case".into()),
    }
}
