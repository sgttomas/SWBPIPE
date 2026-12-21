//! Open the selected file without changing the active document.
use crate::{
    FileError, FileIdentity,
    model_document_shape::{self, FileModel},
};
use std::{fs, path::Path};
use swbpipe_model_records::model::Model;

#[derive(Debug)]
pub struct Opened {
    pub file: FileIdentity,
    pub model: Model,
}

/// Read the original bytes before interpreting any number or version field.
pub fn open(path: &Path) -> Result<Opened, FileError> {
    let (file, model) = open_input(path)?;
    Ok(Opened { file, model })
}

pub(crate) fn open_input<M: FileModel>(path: &Path) -> Result<(FileIdentity, M), FileError> {
    let bytes = fs::read(path).map_err(FileError::Read)?;
    let model = model_document_shape::read::<M>(&bytes)?;
    let file = FileIdentity::describe(path, &model, &bytes);
    Ok((file, model))
}
