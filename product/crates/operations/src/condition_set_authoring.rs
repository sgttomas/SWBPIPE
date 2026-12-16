//! Explain why a hydrostatic test requires an explicit pressure treatment.
pub(crate) fn pressure_free_test_message(case_ref: &str) -> String {
    format!("Load case `{case_ref}` would be a hydrostatic test on a document without a pressure contract; the test is solved on the exact pressure route only, so the test condition is not authored.")
}
