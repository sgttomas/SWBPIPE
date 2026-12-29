//! Round-trip solver-facing MOD-02 records in the numerical comparison.
//! Only editable records can be opened or saved by the window.
use crate::{
    FileError, FileIdentity, Saved, model_document_file::open_input,
    model_document_save::save_input, model_document_shape::FileModel,
};
use serde::{Deserialize, de::IgnoredAny};
use serde_json::Value;
use std::{io, path::Path};
use swbpipe_model_records::{
    binary64::engineering::Canonical,
    records::{ClosedMaterialRecord, PreviewModel},
};

struct Translation {
    request: Value,
    canonical: Canonical,
    version: String,
}

fn invalid(reason: impl ToString) -> FileError {
    FileError::Read(io::Error::new(
        io::ErrorKind::InvalidData,
        reason.to_string(),
    ))
}

impl FileModel for Translation {
    fn parse(text: &str) -> Result<Self, FileError> {
        let request: Value = serde_json::from_str(text).map_err(invalid)?;
        let canonical = Canonical::parse(text).map_err(invalid)?;
        let object = request
            .as_object()
            .ok_or_else(|| invalid("Expected a model request"))?;
        if object
            .keys()
            .any(|name| !["model", "materials"].contains(&name.as_str()))
        {
            return Err(invalid("Only model inputs belong in the file"));
        }
        // Why: Re-serialising the typed model would lose the distinction between absent and default fields.
        let model = PreviewModel::deserialize(&request["model"]).map_err(invalid)?;
        if let Some(materials) = object.get("materials") {
            Vec::<ClosedMaterialRecord<IgnoredAny>>::deserialize(materials).map_err(invalid)?;
        }
        Ok(Self {
            request,
            canonical,
            version: model.schema_version,
        })
    }

    fn stored(&self) -> &str {
        self.canonical.text()
    }

    fn state_id(&self) -> String {
        self.canonical.sha256()
    }

    fn schema_version(&self) -> &str {
        &self.version
    }
}

/// Save a solver translation in the comparison's disposable directory.
pub fn save(path: &Path, input: &Value) -> Result<Saved, FileError> {
    let model = Translation::parse(&input.to_string())?;
    save_input(path, &model)
}

/// Read the model and materials back from the file with the same validation used before writing.
pub fn open(path: &Path) -> Result<(FileIdentity, Value), FileError> {
    open_input::<Translation>(path).map(|(file, model)| (file, model.request))
}

/// Record one bound sparse solve in a disposable project. Only the comparison
/// can supply a translated state. The returned table reads the reopened file.
pub fn reopen_solve(
    path: &Path,
    input: &Value,
    table: &swbpipe_results::reader::Held,
    cases: Vec<crate::CaseOutcome>,
    memory: &dyn crate::Memory,
) -> Result<(crate::SolveTable, String), crate::ProjectError> {
    use crate::{Durability, Project, ProjectError, Solver, solves::Input};
    let model = Translation::parse(&input.to_string()).map_err(ProjectError::File)?;
    if path.try_exists().map_err(ProjectError::Read)? {
        return Err(ProjectError::Refused(
            "Use a new file for the comparison.".into(),
        ));
    }
    let identity = table.identity();
    let project = Project::new()?;
    let mode = "sparse_interactive";
    let build = env!("CARGO_PKG_VERSION");
    project.record_input(
        Input {
            state: &identity.state,
            model: &model,
            table,
            mode,
            solver: Solver::Person,
            build,
            cases: cases.clone(),
        },
        memory,
        || Ok(()),
    )?;
    let saved = project.save_input(path, &model, memory)?;
    drop(project);
    let (opened, restored, file, missing) = Project::open_database::<Translation>(path, memory)?;
    if saved.replaced
        || saved.durability != Durability::Synced
        || !missing.is_empty()
        || file.state != identity.state
        || file.schema_version != model.schema_version()
        || file.bytes != saved.file.bytes
        || restored.stored() != model.stored()
    {
        return Err(ProjectError::Damaged(
            "The comparison did not reopen the saved state.".into(),
        ));
    }
    let history = opened.history(memory)?;
    let [state] = history.as_slice() else {
        return Err(ProjectError::Damaged(
            "Expected one comparison state.".into(),
        ));
    };
    let [solve] = state.solves.as_slice() else {
        return Err(ProjectError::Damaged(
            "Expected one recorded comparison solve.".into(),
        ));
    };
    let stored = opened.table(&identity.solve)?;
    if !state.saved
        || state.saves.len() != 1
        || state.state != identity.state
        || !solve.saved
        || solve.solve != identity.solve
        || solve.state != identity.state
        || solve.revision != identity.revision
        || solve.mode != mode
        || solve.build != build
        || solve.solver != Solver::Person
        || solve.cases != cases
        || solve.rows != table.len() as u64
        || stored.len() != table.len()
        || stored.recorded_identity(memory)? != *identity
    {
        return Err(ProjectError::Damaged(
            "The comparison solve changed on reopening.".into(),
        ));
    }
    Ok((stored, opened.context(&identity.solve, memory)?))
}
