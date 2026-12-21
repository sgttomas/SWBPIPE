//! Keep the existing native representation while the worker delegates publication to the app.
use swbpipe_case_solving::MechanicsEnvelope;

pub(crate) fn encode(output: MechanicsEnvelope, limit: usize) -> Result<Vec<u8>, String> {
    let bytes = serde_json::to_vec(&output).map_err(|error| error.to_string())?;
    if bytes.len() > limit {
        return Err("Result exceeds the solve grant".into());
    }
    Ok(bytes)
}
