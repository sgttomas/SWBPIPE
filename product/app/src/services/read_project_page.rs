//! Read a historical page without selecting or recreating a live job.
use super::{Answer, Context, Implementation, Registration, Request};
use crate::{names::Names, session::check_revision, wire::value};
use swbpipe_project_store::Need;
use swbpipe_results::reader::{MAX_PAGE_ROWS, Query};

inventory::submit! {
    Registration {
        module: module_path!(),
        implementation: Implementation::Read(read),
        integers: &[&["query", "offset"], &["query", "limit"], &["query", "locate"]],
    }
}

fn read(context: Context<'_>, request: &Request) -> Answer {
    check_revision("model", request.expected.model, context.revision)?;
    let args = &request.arguments;
    let query: Query = serde_json::from_value(args["query"].clone()).map_err(|e| e.to_string())?;
    if !(1..=MAX_PAGE_ROWS).contains(&query.limit) {
        return Err(format!("Request between 1 and {MAX_PAGE_ROWS} rows."));
    }
    let project = context
        .project
        .ok_or("No solve is recorded in this project.")?;
    let solve = args["solve"].as_str().ok_or("Name a solve.")?;
    let table = project.table(solve).map_err(|e| e.to_string())?;
    let identity = table
        .recorded_identity(context.memory)
        .map_err(|e| e.to_string())?;
    if args["revision"] != identity.revision || args["state"] != identity.state {
        return Err("The solve does not belong to this state and revision.".into());
    }
    let need = if args["query"].get("filter").is_some()
        || query.sort.is_some()
        || query.locate.is_some()
    {
        Need::Search(query.limit)
    } else {
        Need::Rows(query.limit)
    };
    table
        .read(
            context.catalogue.kinds.clone(),
            identity.revision,
            need,
            context.memory,
            |held| {
                let page = held.page(&query)?;
                project
                    .with_model(&identity.state, context.memory, |model| {
                        let names = Names::rows(model, page.rows.iter().map(|entry| &entry.row));
                        let mut reply = value(&page);
                        reply["names"] = value(names);
                        reply["current"] = false.into();
                        reply["project_revision"] = context.revision.into();
                        reply
                    })
                    .map_err(|e| e.to_string())
            },
        )
        .map_err(|e| e.to_string())
}
