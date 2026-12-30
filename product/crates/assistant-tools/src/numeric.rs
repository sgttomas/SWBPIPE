//! P-24 must see each original number token, including integers in nested edits.
use serde_json::value::RawValue;
use swbpipe_app::{Assistant, WorkingPack};

pub fn invoke(
    actor: &Assistant<'_, WorkingPack>,
    name: &str,
    input: &RawValue,
) -> Result<swbpipe_app::Reply, String> {
    // Why: The shared native request parser applies Canonical::declared before materializing arguments.
    actor.call_with_reply(name, input.get())
}
