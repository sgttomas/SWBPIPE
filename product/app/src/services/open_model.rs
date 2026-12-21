//! Read an entire file through the project store before replacing the open document.
use super::{DocumentFile, Implementation, Opened, Receipt, Registration, Snapshot, SourceDialog};
use std::path::Path;

inventory::submit! {
    Registration {
        module: module_path!(),
        implementation: Implementation::Document(DocumentFile::Replace(SourceDialog {
            title: "Open model",
            filter: "Model",
            extension: "json",
            warning: "Open another model?",
            message: "Opening another model will discard unsaved model changes.",
            unavailable: "Use the window to choose a model file",
        }, load)),
        integers: &[],
    }
}

fn load(path: &Path) -> Result<Opened, String> {
    let loaded = swbpipe_project_store::open(path).map_err(|e| e.to_string())?;
    let mut receipt = Receipt::new();
    receipt.insert("file".into(), crate::wire::value(loaded.file));
    Ok(Opened {
        snapshot: Snapshot {
            model: loaded.model,
        },
        receipt,
    })
}
