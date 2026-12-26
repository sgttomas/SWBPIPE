//! Both callers see the same saved states and unsaved solves of the open project.
use super::{Answer, Context, Implementation, Registration, Request};
use crate::session::check_revision;

inventory::submit! {
    Registration { module: module_path!(), implementation: Implementation::Read(read), integers: &[] }
}

fn read(context: Context<'_>, request: &Request) -> Answer {
    check_revision("model", request.expected.model, context.revision)?;
    let states = context
        .project
        .map(|project| project.history(context.memory))
        .transpose()
        .map_err(|e| e.to_string())?
        .unwrap_or_default();
    Ok(serde_json::json!({"revision": context.revision, "states": states}))
}
