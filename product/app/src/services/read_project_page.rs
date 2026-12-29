//! Read a historical page without selecting or recreating a live job.
use super::{Answer, Implementation, ProjectRead, Registration, Request};
use crate::{names::Names, wire::value};
use serde_json::Value;
use swbpipe_model_records::model::Model;
use swbpipe_project_store::Need;
use swbpipe_results::reader::{Column, DisplayUnits, MAX_PAGE_ROWS, Query, TablePage};

inventory::submit! {
    Registration {
        module: module_path!(),
        implementation: Implementation::ReadProject(read),
        integers: &[&["query", "offset"], &["query", "limit"], &["query", "locate"]],
    }
}

fn read(context: ProjectRead<'_>, request: &Request) -> Answer {
    let args = &request.arguments;
    let mut options = args["query"].clone();
    let units = options
        .as_object_mut()
        .ok_or("Supply a query object.")?
        .remove("units")
        .map(serde_json::from_value::<DisplayUnits>)
        .transpose()
        .map_err(|e| e.to_string())?;
    let query: Query = serde_json::from_value(options).map_err(|e| e.to_string())?;
    if !(1..=MAX_PAGE_ROWS).contains(&query.limit) {
        return Err(format!("Request between 1 and {MAX_PAGE_ROWS} rows."));
    }
    let (project, table, identity) = context.recorded(args)?;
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
                let mut reply = if let Some(units) = units {
                    let page = held.table(&query, units)?;
                    project.with_model(&identity.state, context.memory, |model| {
                        display(model, &page)
                    })
                } else {
                    let page = held.page(&query)?;
                    project.with_model(&identity.state, context.memory, |model| {
                        let names = Names::rows(model, page.rows.iter().map(|entry| &entry.row));
                        let mut reply = value(&page);
                        reply["names"] = value(names);
                        reply
                    })
                }
                .map_err(|e| e.to_string())?;
                reply["current"] = false.into();
                reply["project_revision"] = context.revision.into();
                Ok(reply)
            },
        )
        .map_err(|e| e.to_string())
}

// Why: Asking the stored reader for each ordinal again would read the same values twice.
fn display(model: &Model, page: &TablePage<'_>) -> Value {
    let mut places = serde_json::Map::new();
    let mut ids = Vec::new();
    for row in &page.rows {
        for ((key, _), text) in page.columns.iter().zip(&row.cells) {
            // Why: IF-04 quotes even a literal initial apostrophe, so undo exactly one prefix.
            let original = text.strip_prefix('\'').unwrap_or(text);
            match key {
                Column::Entity => {
                    ids.push(original);
                    if !places.contains_key(original)
                        && let Some(point) = crate::views::solved_point(model, original)
                    {
                        places.insert(original.to_owned(), point);
                    }
                }
                Column::Case => {
                    if let Some((_, id)) = original.split_once(':') {
                        ids.push(id);
                    }
                }
                _ => {}
            }
        }
    }
    let mut reply = value(page);
    reply["names"] = value(Names::places(model, ids.into_iter()));
    reply["places"] = Value::Object(places);
    reply
}
