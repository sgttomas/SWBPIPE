//! The native session prepares the selected pipe weights against the same model it can solve.
use serde_json::Value;
use swbpipe_model_records::{canonical_json, model::Model};

pub(crate) fn generate_self_weight_operation_plan(
    model: &Model,
    mut request: Value,
) -> Result<Value, String> {
    let original = model.weight_plan_model()?;
    let pipes = request["pipe_refs"]
        .as_array()
        .ok_or("Name the pipes in the plan")?;
    for name in pipes {
        let id = name.as_str().ok_or("Each pipe needs its identity")?;
        if !model.get(id).is_some_and(|r| r.kind == "pipe") {
            return Err(format!("Unknown pipe {id}"));
        }
    }
    let hash = open_pipe_stress_operation_applier::sha256_hex(&canonical_json(&original));
    request["source_model_hash"] = Value::String(format!("sha256:{hash}"));
    let result = swbpipe_weight_plan::generate_plan(&original, &request);
    let reply =
        ["plan", "diagnostics", "status"].map(|name| (name.to_string(), result[name].clone()));
    Ok(Value::Object(reply.into_iter().collect()))
}
