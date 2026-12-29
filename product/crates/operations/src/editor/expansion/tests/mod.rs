mod cuts;
mod named_steps;
mod refusals;
mod structured;
mod turns;

use super::{Binding, Catalogue, Expander};
use open_pipe_stress_canonical_json::model::Author;
use std::path::Path;

#[path = "../../../../tests/support/editor.rs"]
mod fixture;

#[path = "../../../../../model-records/tests/support/cantilever.rs"]
mod beam;
#[path = "../../../../tests/support/weights.rs"]
mod weights;

const AUTHORS: [Author; 2] = [Author::Person, Author::Assistant];

fn installed_with(extras: &[(&str, String, Expander)]) -> Result<Catalogue, String> {
    let files = std::fs::read_dir(Path::new(env!("CARGO_MANIFEST_DIR")).join("declarations"))
        .unwrap()
        .map(|file| {
            let path = file.unwrap().path();
            let raw = std::fs::read_to_string(&path).unwrap();
            (path, raw)
        });
    let additions = extras
        .iter()
        .map(|(name, text, _)| (format!("{name}.json").into(), text.clone()));
    let mut modules = Vec::new();
    for binding in inventory::iter::<Binding<'static>> {
        modules.push(*binding);
    }
    for (module, declaration, resolve) in extras {
        modules.push(Binding {
            module,
            declaration,
            resolve: *resolve,
        });
    }
    Catalogue::from_modules(files.chain(additions), modules)
}
