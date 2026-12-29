//! Save the complete project only to the place chosen by the person.
use super::{Dialog, DocumentFile, Implementation, Receipt, Registration};
use std::path::Path;
use swbpipe_model_records::model::Model;
use swbpipe_project_store::{Memory, Project};

inventory::submit! {
    Registration {
        module: module_path!(),
        implementation: Implementation::Document(DocumentFile::SaveProject(Dialog {
            title: "Save project",
            file: "project.swbpipe",
            filter: "Project",
            extension: "swbpipe",
            unavailable: "Use the window to choose a project file",
        }, save)),
        integers: &[],
    }
}

fn save(
    path: &Path,
    project: &Project,
    model: &Model,
    memory: &dyn Memory,
) -> Result<Receipt, String> {
    let saved = project
        .save(path, model, memory)
        .map_err(|e| e.to_string())?;
    let mut receipt = Receipt::new();
    receipt.insert("file".into(), crate::wire::value(saved.file));
    receipt.insert("durability".into(), crate::wire::value(saved.durability));
    receipt.insert("replaced".into(), saved.replaced.into());
    Ok(receipt)
}
