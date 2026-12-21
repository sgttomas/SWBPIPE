//! Resolve conditions against the requested open revision.
use super::{Answer, Context, Implementation, Registration, Request};

inventory::submit! {
    Registration { module: module_path!(), implementation: Implementation::Read(preview), integers: &[] }
}

fn preview(context: Context<'_>, request: &Request) -> Answer {
    crate::session::check_revision("model", request.expected.model, context.revision)?;
    crate::engineering::held(context.model, context.revision)
}
