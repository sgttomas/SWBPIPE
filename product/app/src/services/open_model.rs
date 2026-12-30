//! Read an entire file through the project store before replacing the open document.
use super::{open_project::refusal, DocumentFile, Implementation, Opened, Receipt, Registration, Snapshot, SourceDialog};
use std::path::Path;

inventory::submit! {
    Registration {
        module: module_path!(),
        implementation: Implementation::Document(DocumentFile::Replace(SourceDialog {
            title: "Open model",
            filter: "Model",
            extension: "json",
            warning: "Open another model?",
            act: "Opening another model",
            unavailable: "Use the window to choose a model file",
        }, load)),
        integers: &[],
    }
}

fn load(path: &Path, memory: &dyn swbpipe_project_store::Memory) -> Result<Opened, String> {
    let loaded = swbpipe_project_store::Project::open(path, memory).map_err(refusal)?;
    if loaded.file.sha256.is_none() {
        return Err("Use Open project to open this project file.".into());
    }
    let mut receipt = Receipt::new();
    receipt.insert("file".into(), crate::wire::value(loaded.file));
    Ok(Opened {
        project: loaded.project,
        snapshot: Snapshot {
            model: loaded.model,
        },
        receipt,
    })
}
