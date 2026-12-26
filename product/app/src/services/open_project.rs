//! Replace the open model and its history together after a successful native choice.
use super::{DocumentFile, Implementation, Opened, Receipt, Registration, Snapshot, SourceDialog};
use std::path::Path;
use swbpipe_project_store::{Memory, Project};

inventory::submit! {
    Registration {
        module: module_path!(),
        implementation: Implementation::Document(DocumentFile::Replace(SourceDialog {
            title: "Open project",
            filter: "Project",
            extension: "swbpipe",
            warning: "Open another project?",
            message: "Opening another project will discard unsaved model changes and recorded solves.",
            unavailable: "Use the window to choose a project file",
        }, load)),
        integers: &[],
    }
}

fn load(path: &Path, memory: &dyn Memory) -> Result<Opened, String> {
    let opened = Project::open(path, memory).map_err(|e| e.to_string())?;
    let mut receipt = Receipt::new();
    receipt.insert("file".into(), crate::wire::value(opened.file));
    receipt.insert("missing".into(), crate::wire::value(opened.missing));
    Ok(Opened {
        project: opened.project,
        snapshot: Snapshot {
            model: opened.model,
        },
        receipt,
    })
}
