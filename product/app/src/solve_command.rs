//! A solve always carries the session's own projection and revision.
use crate::solve_jobs::{SolveJobRegistry, SolveJobStartReceipt, SolveJobStatusReport};
use serde_json::Value;
use swbpipe_case_solving::PreviewSolverMode;

pub(crate) fn start_preview_mechanics_job(
    registry: &SolveJobRegistry,
    revision: u64,
    source_state: String,
    request: &Value,
    mode: &str,
) -> Result<SolveJobStartReceipt, String> {
    let mode = PreviewSolverMode::from_wire(mode).ok_or_else(|| {
        format!(
            "Unknown solver mode. Use {} or {}.",
            PreviewSolverMode::SparseInteractive.as_str(),
            PreviewSolverMode::DenseScrutiny.as_str()
        )
    })?;
    let raw = serde_json::to_vec(request).unwrap();
    registry
        .start(&raw, revision, source_state, mode)
        .map_err(|e| e.message())
}

pub(crate) fn poll_preview_mechanics_job(
    state: &SolveJobRegistry,
    job_id: &str,
) -> Result<SolveJobStatusReport, String> {
    state.status(job_id).map_err(|e| e.message())
}
