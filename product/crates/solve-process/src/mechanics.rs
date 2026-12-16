fn solve_preview_mechanics(model_payload: Value) -> Result<Value, String> {
    solve_preview_mechanics_value_with_mode(model_payload, PreviewSolverMode::default())
}

/// The producer's exact serialized bytes for the desktop's solve request
/// (`{"model": <model>, "materials": []}`): what the solve commands and jobs hand
/// the desktop, which reads its result and registers it from these bytes (b7-plan
/// R1, "Exact bytes to the desktop"), never a re-encoded value.
fn solve_preview_mechanics_with_mode(
    model_payload: Value,
    solver_mode: PreviewSolverMode,
) -> Result<String, String> {
    // The model moves into the request (no deep copy); `ingress` prices this wrapper.
    let request = ingress::native_request(model_payload);
    serde_json::to_string(&open_pipe_stress_product_physics::run_linear_static_preview_value_with_mode(request, solver_mode)?)
        .map_err(|error| error.to_string())
}

/// The same solve read as a value, for the native self-tests that inspect it.
fn solve_preview_mechanics_value_with_mode(
    model_payload: Value,
    solver_mode: PreviewSolverMode,
) -> Result<Value, String> {
    serde_json::from_str(&solve_preview_mechanics_with_mode(model_payload, solver_mode)?)
        .map_err(|error| error.to_string())
