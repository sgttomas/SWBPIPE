//! Pin the displayed rows and their result before opening the native chooser.
use super::{Context, Dialog, Implementation, Registration, Request, Save};

inventory::submit! {
    Registration {
        module: module_path!(),
        implementation: Implementation::ChooseSave(Dialog {
            title: "Save results as CSV",
            file: "results.csv",
            filter: "CSV",
            extension: "csv",
            unavailable: "Save results from the native window",
        }, prepare),
        integers: &[],
    }
}

fn prepare(context: Context<'_>, request: &Request) -> Result<Save, String> {
    let tables = context.state.tables();
    let plan = tables.preview.selected(&request.arguments)?;
    let (job, revision) = plan.solve();
    let result = (context.result)(job, revision)?;
    let kinds = context.catalogue.kinds.clone();
    let admission = tables.admission.clone();
    Ok(Box::new(move |choose| {
        plan.save(&result, kinds, &admission, choose)
    }))
}
