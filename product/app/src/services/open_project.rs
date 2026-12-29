//! Replace the open model and its history together after a successful native choice.
use super::{DocumentFile, Implementation, Opened, Receipt, Registration, Snapshot, SourceDialog};
use std::path::Path;
use swbpipe_project_store::{FileError, Memory, Project, ProjectError};

inventory::submit! {
    Registration {
        module: module_path!(),
        implementation: Implementation::Document(DocumentFile::Replace(SourceDialog {
            title: "Open project",
            filter: "Project",
            extension: "swbpipe",
            warning: "Open another project?",
            act: "Opening another project",
            unavailable: "Use the window to choose a project file",
        }, load)),
        integers: &[],
    }
}

// Why: A person needs to know what is wrong with the file before any detail that only helps a report.
pub(super) fn refusal(error: ProjectError) -> String {
    match error {
        ProjectError::Damaged(reason) => {
            format!("The project file is damaged and could not be opened. {reason}")
        }
        ProjectError::File(FileError::Invalid(found))
            if found.iter().all(|issue| issue.code == "MODEL-TEXT") =>
        {
            format!(
                "The model file is damaged or incomplete and could not be opened.\n{}",
                FileError::Invalid(found)
            )
        }
        other => other.to_string(),
    }
}

fn load(path: &Path, memory: &dyn Memory) -> Result<Opened, String> {
    let opened = Project::open(path, memory).map_err(refusal)?;
    let mut receipt = Receipt::new();
    receipt.insert("file".into(), crate::wire::value(opened.file));
    receipt.insert("missing".into(), crate::wire::value(opened.missing));
    receipt.insert("solves".into(), opened.solves.into());
    Ok(Opened {
        project: opened.project,
        snapshot: Snapshot {
            model: opened.model,
        },
        receipt,
    })
}
