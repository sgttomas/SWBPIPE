//! Set aside the warning about condition values that no load case applied.
use serde_json::{json, Value};

pub const CODE: &str = "OPERATING_CONDITION_VALUES_NOT_USED";

/// The warnings, and the reply without them.
pub fn set_aside(mut envelope: Value) -> (Vec<Value>, Value) {
    let (named, other): (Vec<Value>, Vec<Value>) =
        envelope["diagnostics"].as_array().unwrap().iter().cloned().partition(|d| d["code"] == CODE);
    envelope["diagnostics"] = json!(other);
    (named, envelope)
}
