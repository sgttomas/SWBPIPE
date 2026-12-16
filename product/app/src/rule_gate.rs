//! Eligibility for rule binding depends on the actual invocation, source and cases.
use serde_json::Value;
use swbpipe_results::semantic_contract;

pub fn qualify_rule_mechanics_with_context(
    model: &Value,
    envelope: &Value,
    invocation: Option<&Value>,
) -> Result<(), String> {
    if let Some(context) = invocation {
        if context.pointer("/request/model") != Some(model) {
            return Err("RULE_NUMERICAL_INVOCATION_MODEL_MISMATCH".into());
        }
    }
    if envelope
        .pointer("/status/mechanics")
        .and_then(Value::as_str)
        != Some("MECHANICS_SOLVED")
    {
        return Err(
            "RULE_MECHANICS_NOT_SOLVED: solve the current model before binding solver results"
                .into(),
        );
    }
    let project = model
        .pointer("/project/id")
        .and_then(Value::as_str)
        .filter(|id| !id.trim().is_empty())
        .ok_or("RULE_NUMERICAL_CASE_COVERAGE_UNAVAILABLE: current model project.id is required")?;
    if envelope["model_ref"].as_str() != Some(project) {
        return Err("RULE_NUMERICAL_PROJECT_MISMATCH: recompute for the supplied model".into());
    }
    let cases = model["load_cases"]
        .as_array()
        .filter(|cases| !cases.is_empty())
        .ok_or(
            "RULE_NUMERICAL_CASE_COVERAGE_UNAVAILABLE: supply nonempty current model.load_cases",
        )?;
    let mut ids = std::collections::HashSet::new();
    let mut refs = Vec::with_capacity(cases.len());
    for case in cases {
        let id = case["id"]
            .as_str()
            .filter(|id| !id.trim().is_empty())
            .ok_or(
                "RULE_NUMERICAL_CASE_COVERAGE_UNAVAILABLE: every load case needs an explicit id",
            )?;
        if !ids.insert(id) {
            return Err("RULE_NUMERICAL_CASE_COVERAGE_UNAVAILABLE: duplicate load case id".into());
        }
        refs.push(crate::wire::value(std::collections::BTreeMap::from([
            ("ref_type", "load_case"),
            ("ref_id", id),
        ])));
    }
    let missing = "RULE_NUMERICAL_CASE_COVERAGE_UNAVAILABLE: expected one result per load case";
    let actual = envelope
        .pointer("/numerical_quality/cases")
        .and_then(Value::as_array)
        .ok_or(missing)?;
    if actual.len() != refs.len()
        || !refs.iter().all(|expected| {
            actual
                .iter()
                .any(|case| case.get("basis_ref") == Some(expected))
        })
    {
        return Err(missing.into());
    }
    let unsupported = "RULE_NUMERICAL_SOURCE_UNSUPPORTED: recompute with a supported producer and semantic contract";
    let contract = envelope
        .pointer("/producer/semantic_contract_id")
        .and_then(Value::as_str)
        .unwrap_or_default();
    if !semantic_contract::is_fresh_identity(contract)
        || semantic_contract::for_source_metadata(envelope).is_err()
    {
        return Err(unsupported.into());
    }
    Ok(())
}
