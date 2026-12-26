//! Prepare a page for either caller. Only a personal selection can become a file.
use super::{Answer, Context, Implementation, Registration, Request, State};
use crate::Layer;
use std::sync::Arc;

#[path = "../native_result_download.rs"]
mod native_result_download;
#[path = "../native_csv_stream.rs"]
mod stream;
pub(super) use {native_result_download::SaveAdmission, stream::save_new};

#[derive(Default)]
pub(crate) struct Tables {
    pub(crate) preview: stream::Preview,
    pub(crate) admission: Arc<native_result_download::SaveAdmission>,
}

impl State {
    pub(crate) fn tables(&mut self) -> &mut Tables {
        self.get()
    }
}

inventory::submit! {
    Registration {
        module: module_path!(),
        implementation: Implementation::Read(prepare),
        integers: &[&["query", "offset"], &["query", "limit"], &["query", "locate"]],
    }
}

fn prepare(context: Context<'_>, request: &Request) -> Answer {
    let args = &request.arguments;
    let job = args["solve"].as_str().ok_or("Name a solve")?;
    let revision = args["revision"]
        .as_u64()
        .ok_or("Name the solved revision")?;
    (context.source)(job, revision, &mut |source, result| {
        result.with_reader(context.catalogue.kinds.clone(), |table| {
            context.state.tables().preview.prepare(
                table,
                source,
                revision == context.revision,
                context.layer == Layer::Window,
                args,
            )
        })
    })
}
