//! Keep the job's reason when an expected worker notification does not arrive.
use super::Session;
use open_pipe_stress_operation_applier::editor::Document;
use serde::Serialize;
use serde_json::json;
use std::sync::mpsc::Receiver;
use std::time::Duration;

#[track_caller]
pub fn wait_for_job<T, D: Document + Serialize>(
    session: &Session<'_, D>,
    id: &str,
    receiver: &Receiver<T>,
    limit: Duration,
) -> T {
    match receiver.recv_timeout(limit) {
        Ok(message) => message,
        Err(error) => {
            let request = json!({"id":"inspect","request":"wait","arguments":{"solve":id}});
            let status = session.window("solve_status", &request.to_string());
            panic!("No notification for {id} ({error:?}). Current solve status {status:?}");
        }
    }
}
