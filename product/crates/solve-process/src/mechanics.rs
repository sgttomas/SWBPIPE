//! Keep the original serialization for the capped child's milestone comparison in both modes.
use serde_json::Value;
use swbpipe_case_solving::PreviewSolverMode;

pub(crate) fn solve_preview_mechanics_with_mode(
    request: Value,
    solver_mode: PreviewSolverMode,
) -> Result<String, String> {
    let result =
        swbpipe_case_solving::run_linear_static_preview_value_with_mode(request, solver_mode)?;
    encode(&result)
}

pub(crate) fn encode(output: &impl serde::Serialize) -> Result<String, String> {
    serde_json::to_string(output).map_err(|error| error.to_string())
}

#[test]
fn a_reply_with_invalid_object_keys_cannot_be_published() {
    let malformed = std::collections::BTreeMap::from([((1, 2), 3)]);
    assert!(
        encode(&malformed)
            .unwrap_err()
            .contains("key must be a string")
    );
    assert_eq!(encode(&Value::from("ok")).unwrap(), r#""ok""#);
}
