//! The store validates and saves the native snapshot at the path the person chose.
use super::{Dialog, DocumentFile, Implementation, Receipt, Registration, Snapshot};
use std::path::Path;

inventory::submit! {
    Registration {
        module: module_path!(),
        implementation: Implementation::Document(DocumentFile::Persist(Dialog {
            title: "Save model",
            file: "model.json",
            filter: "Model",
            extension: "json",
            unavailable: "Use the window to choose a model file",
        }, save)),
        integers: &[],
    }
}

fn save(
    path: &Path,
    project: &swbpipe_project_store::Project,
    snapshot: &Snapshot,
) -> Result<Receipt, String> {
    let saved = project
        .save_model(path, &snapshot.model)
        .map_err(|e| e.to_string())?;
    let mut receipt = Receipt::new();
    receipt.insert("file".into(), crate::wire::value(saved.file));
    receipt.insert("durability".into(), crate::wire::value(saved.durability));
    receipt.insert("replaced".into(), saved.replaced.into());
    Ok(receipt)
}
