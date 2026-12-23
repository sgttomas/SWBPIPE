//! Project the model that produced the selected result, even after later edits.
use super::{Answer, Context, Implementation, Registration, Request};
use serde_json::Value;

inventory::submit! {
    Registration { module: module_path!(), implementation: Implementation::Read(read), integers: &[] }
}

fn read(context: Context<'_>, request: &Request) -> Answer {
    let job = request.arguments["solve"].as_str().ok_or("Name a solve")?;
    let revision = request.arguments["revision"]
        .as_u64()
        .ok_or("Name the solved revision")?;
    let mut view = (context.source)(job, revision, &mut |source, held| {
        let mut view = crate::views::model_view(source, held.revision);
        view["quantities"] = held.with_reader(context.catalogue.kinds.clone(), |reader| {
            Ok(crate::wire::value(reader.quantities()?))
        })?;
        Ok(view)
    })?;
    view["current"] = Value::Bool(revision == context.revision);
    view["solve"] = Value::String(job.into());
    Ok(view)
}
