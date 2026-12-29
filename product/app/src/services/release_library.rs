//! Release only the chosen instance. Other opens of the same bytes remain independent.
use super::{
    Answer, Context, Implementation, Registration, Request, open_library_for_use::Libraries,
};
use serde_json::json;

inventory::submit! {
    Registration {
        module: module_path!(),
        implementation: Implementation::Release(release),
        integers: &[],
    }
}

fn release(context: Context<'_>, call: &Request) -> Answer {
    crate::session::check_revision("model", call.expected.model, context.revision)?;
    let instance = call.arguments["instance"]
        .as_str()
        .ok_or("Name the open library")?;
    context
        .state
        .get::<Libraries>()
        .remove(instance)
        .ok_or("That library is not open in this project")?;
    Ok(json!({"released":true}))
}
