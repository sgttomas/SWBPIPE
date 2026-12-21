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
