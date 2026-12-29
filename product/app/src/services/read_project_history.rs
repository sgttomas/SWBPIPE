//! Both callers see the same saved states and unsaved solves of the open project.
use super::{Answer, Implementation, ProjectRead, Registration, Request};

inventory::submit! {
    Registration { module: module_path!(), implementation: Implementation::ReadProject(read), integers: &[] }
}

#[derive(serde::Serialize)]
struct History<'a> {
    revision: u64,
    states: &'a [swbpipe_project_store::StateHead],
}

fn read(context: ProjectRead<'_>, _: &Request) -> Answer {
    let revision = context.revision;
    let mut reply = |states: &[_]| crate::reply::project(context.reply, &History { revision, states });
    match context.project {
        Some(project) => project.with_history(context.memory, reply).map_err(|e| e.to_string())?,
        None => reply(&[]),
    }
}
