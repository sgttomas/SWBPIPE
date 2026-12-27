//! P-24 must see each original number token, including integers in nested edits.
use serde_json::{Value, value::RawValue};
use swbpipe_app::{Assistant, WorkingPack};

pub fn invoke(actor: &Assistant<'_, WorkingPack>, name: &str, input: &RawValue) -> Result<Value, String> {
    // Why: The shared native request parser applies Canonical::declared before materializing arguments.
    actor.call(name, input.get())
}
