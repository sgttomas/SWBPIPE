use solve_jobs::{
    SolveJobCancellationReceipt, SolveJobError, SolveJobRegistry, SolveJobStartReceipt, SolveJobStatusReport,
    SolveResultDisposal, SolveResultsDisposal,
};

/// Starts a preview solve job (the desktop's one solve path). The body is the
/// raw UTF-8 JSON of the model document (`Uint8Array`/`ArrayBuffer`, sent as
/// `application/octet-stream`); header `x-swbpipe-solver-mode` selects
/// `sparse_interactive` or `dense_scrutiny` (absent: the default). The body is
/// prescanned and its ingress lease admitted before it is copied; the model is
/// materialized and solved only in the job's capped worker process. A JSON
/// body is refused: Tauri would already have materialized it unpriced.
#[tauri::command]
async fn start_preview_mechanics_job(
    request: tauri::ipc::Request<'_>,
    state: tauri::State<'_, SolveJobRegistry>,
) -> Result<SolveJobStartReceipt, SolveJobError> {
    let tauri::ipc::InvokeBody::Raw(body) = request.body() else {
        return Err(SolveJobError::InvalidRequest {
            message: "PREVIEW-SOLVE-RAW-BODY-REQUIRED: send the model document as raw UTF-8 JSON bytes.".into(),
        });
    };
    let mode = match request.headers().get(solve_jobs::SOLVER_MODE_HEADER) {
        None => None,
        Some(value) => Some(value.to_str().map_err(|_| SolveJobError::InvalidRequest {
            message: "unsupported preview solver mode header".into(),
        })?),
    };
    // C1: `native` keeps the result in native custody (never taken whole).
    let custody = request
        .headers()
        .get(solve_jobs::RESULT_CUSTODY_HEADER)
        .map(|value| value.to_str().ok())
        .map_or(Some(solve_jobs::ResultCustody::Webview), |value| value.and_then(|v| solve_jobs::ResultCustody::from_wire(Some(v))))
        .ok_or_else(|| SolveJobError::InvalidRequest { message: "unsupported result custody header".into() })?;
    state.start_with_custody(body, mode, custody)
}

#[tauri::command]
fn poll_preview_mechanics_job(
    state: tauri::State<'_, SolveJobRegistry>,
    job_id: String,
) -> Result<SolveJobStatusReport, SolveJobError> {
    state.status(&job_id)
}

#[tauri::command]
fn cancel_preview_mechanics_job(
    state: tauri::State<'_, SolveJobRegistry>,
    job_id: String,
    cancellation_token: String,
) -> Result<SolveJobCancellationReceipt, String> {
    state.cancel(&job_id, &cancellation_token)
}

#[tauri::command]
fn get_memory_pool_status(state: tauri::State<'_, SolveJobRegistry>) -> memory_pool::PoolStatus {
    state.pool_status()
}

#[tauri::command]
fn configure_memory_pool(
    state: tauri::State<'_, SolveJobRegistry>,
    pool_bytes: u64,
    invocation_budget_bytes: u64,
    acknowledge_above_recommended: bool,
) -> Result<memory_pool::PoolStatus, SolveJobError> {
    state.configure_pool(pool_bytes, invocation_budget_bytes, acknowledge_above_recommended)
}
