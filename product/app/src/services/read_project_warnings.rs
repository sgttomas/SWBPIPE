//! Read only the warning codes of one recorded solve that belong to no case or combination.
use super::{Answer, Implementation, ProjectRead, Registration, Request};
use swbpipe_project_store::Need;

inventory::submit! {
    Registration {
        module: module_path!(),
        implementation: Implementation::ReadProject(read),
        integers: &[],
    }
}

#[derive(serde::Serialize)]
struct Warnings<'a> {
    identity: &'a swbpipe_results::reader::Identity,
    project_revision: u64,
    current: bool,
    warnings_of_no_case: &'a std::collections::BTreeSet<String>,
}

fn read(context: ProjectRead<'_>, request: &Request) -> Answer {
    let (project, table, identity) = context.recorded(&request.arguments)?;
    table
        .read(
            context.catalogue.kinds.clone(),
            identity.revision,
            Need::Warnings,
            context.memory,
            |held| {
                let codes = project
                    .with_model(&identity.state, context.memory, |model| {
                        context.unassigned_warnings(model, held)
                    })
                    .map_err(|error| error.to_string())??;
                if codes.iter().any(|code| code.trim().is_empty()) {
                    return Err("A recorded warning has no code.".into());
                }
                crate::reply::project(
                    context.reply,
                    &Warnings {
                        identity: &identity,
                        project_revision: context.revision,
                        current: false,
                        warnings_of_no_case: &codes,
                    },
                )
            },
        )
        .map_err(|error| error.to_string())
}
