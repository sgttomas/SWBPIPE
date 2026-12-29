//! Return a bounded reading of a live instance, never a cursor into a detached reply.
use super::{
    Answer, Context, Implementation, Registration, Request, open_library_for_use::Libraries,
};
use crate::memory_pool::Lease;
use serde_json::{Value, json};
use std::ops::Bound::{Excluded, Unbounded};

inventory::submit! {
    Registration {
        module: module_path!(),
        implementation: Implementation::ReadGranted(read),
        integers: &[&["query","offset"], &["query","ordinal"]],
    }
}

// Why: The text is already JSON. Quoting it again at most doubles each byte.
const PAGE: usize = 8192;
const INVALID: &str = "Specify a library instance and a valid page";
const CLOSED: &str = "That library is not open in this project";

fn read(context: Context<'_>, call: &Request, grant: &mut Lease) -> Answer {
    crate::session::check_revision("model", call.expected.model, context.revision)?;
    let query = call.arguments["query"].as_object().ok_or(INVALID)?;
    let libraries = context.state.get::<Libraries>();
    // Why: Cover this page, the five small envelope fields and the growing response buffer.
    let budget = grant.bytes().checked_add(16 * PAGE as u64).ok_or(INVALID)?;
    grant
        .grow_to(budget)
        .map_err(|_| "Memory unavailable for a library page")?;
    if query.is_empty() || (query.len() == 1 && query.contains_key("after")) {
        let after = match query.get("after") {
            None => Unbounded,
            Some(value) => {
                let id = value.as_str().ok_or(INVALID)?;
                if !libraries.contains_key(id) {
                    return Err(CLOSED.into());
                }
                Excluded(id)
            }
        };
        let mut entries = libraries.range::<str, _>((after, Unbounded));
        let Some((instance, held)) = entries.next() else {
            return Ok(Value::Null);
        };
        let next = entries.next().map(|_| instance);
        return Ok(
            json!({"instance":instance, "content_sha256":held.library.content_sha256(),
            "records":held.library.records().len(),"unreadable":held.library.unreadable().len(),"next":next}),
        );
    }
    let instance = query
        .get("instance")
        .and_then(Value::as_str)
        .ok_or(INVALID)?;
    let held = libraries.get(instance).ok_or(CLOSED)?;
    let number = |v: &Value| {
        v.as_u64()
            .and_then(|n| usize::try_from(n).ok())
            .ok_or(INVALID)
    };
    let offset = number(query.get("offset").ok_or(INVALID)?)?;
    let text = match (query.len(), query.get("record"), query.get("ordinal")) {
        (2, None, None) => held.text.as_str(),
        (3, Some(id), None) => held.named(id.as_str().ok_or(INVALID)?).ok_or(INVALID)?,
        (3, None, Some(i)) => held.ordinal(number(i)?).ok_or(INVALID)?,
        _ => return Err(INVALID.into()),
    };
    if offset >= text.len() {
        return Err(INVALID.into());
    }
    let boundary = offset.next_multiple_of(PAGE);
    if text.floor_char_boundary(boundary) != offset {
        return Err(INVALID.into());
    }
    let end = text.floor_char_boundary(boundary + PAGE);
    let next = (end < text.len()).then_some(end);
    Ok(json!({"instance":instance,"offset":offset,"text":&text[offset..end],"next":next}))
}
