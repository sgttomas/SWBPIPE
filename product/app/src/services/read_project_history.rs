//! Both callers see the same saved states and unsaved solves of the open project.
use super::{Answer, Implementation, ProjectRead, Registration, Request};

inventory::submit! {
    Registration { module: module_path!(), implementation: Implementation::ReadProject(read), integers: &[] }
}

fn read(context: ProjectRead<'_>, _: &Request) -> Answer {
    let states = context
        .project
        .map(|project| project.history(context.memory))
        .transpose()
        .map_err(|e| e.to_string())?
        .unwrap_or_default();
    Ok(serde_json::json!({"revision": context.revision, "states": states}))
}
