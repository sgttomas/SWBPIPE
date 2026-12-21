//! Read one case and kind from the held table with both sets of display units.
use super::{Answer, Context, Implementation, Registration, Request};
use serde_json::Value;
use swbpipe_results::reader::Basis;

inventory::submit! {
    Registration { module: module_path!(), implementation: Implementation::Read(read), integers: &[] }
}

fn read(context: Context<'_>, request: &Request) -> Answer {
    let args = &request.arguments;
    let job = args["solve"].as_str().ok_or("Name a solve")?;
    let revision = args["revision"]
        .as_u64()
        .ok_or("Name the solved revision")?;
    let basis: Basis = serde_json::from_value(args["basis"].clone()).map_err(|e| e.to_string())?;
    if basis.ref_id.trim().is_empty() || basis.ref_type.trim().is_empty() {
        return Err("Name the case or combination".into());
    }
    let kind = args["kind"].as_str().ok_or("Name a result kind")?;
    let current = revision == context.revision;
    (context.source)(job, revision, &mut |source, result| {
        result.with_reader(context.catalogue.kinds.clone(), |table| {
            let data = table.view_array(&basis, kind)?;
            let names = crate::names::Names::rows(source, data.entries.iter().map(|e| &e.source.row));
            let mut array = crate::wire::value(data);
            array["current"] = Value::Bool(current);
            array["names"] = crate::wire::value(names);
            Ok(array)
        })
    })
}
