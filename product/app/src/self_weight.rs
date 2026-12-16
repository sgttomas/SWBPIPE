#[tauri::command]
fn generate_self_weight_operation_plan(
    invoke: tauri::ipc::Request<'_>,
    registry: tauri::State<'_, SolveJobRegistry>,
) -> Result<tauri::ipc::Response, CommandError<NoCommandError>> {
    let (mut args, _lease) =
        command_ingress::admit(&registry, &invoke, "generate_self_weight_operation_plan", ArgsDecoding::Moved)?;
    respond(generate_self_weight_operation_plan_args(&mut args))
}

fn generate_self_weight_operation_plan_args(args: &mut Args) -> Result<Value, CommandError<NoCommandError>> {
    let (model, request) = (args.value("model")?, args.value("request")?);
    Ok(open_pipe_stress_self_weight_wasm::generate_plan(&model, &request))
}
