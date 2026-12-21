//! Report the version that the records validator accepted, the model identity and the file hash.
use crate::model_document_shape::FileModel;
use serde::Serialize;
use sha2::{Digest, Sha256};
use std::path::Path;

#[derive(Clone, Debug, Eq, PartialEq, Serialize)]
pub struct FileIdentity {
    pub name: String,
    pub bytes: usize,
    pub sha256: String,
    pub state: String,
    pub schema_version: String,
}

impl FileIdentity {
    pub(crate) fn describe(path: &Path, model: &impl FileModel, bytes: &[u8]) -> Self {
        Self {
            name: path
                .file_name()
                .unwrap_or_default()
                .to_string_lossy()
                .into_owned(),
            bytes: bytes.len(),
            sha256: format!("{:x}", Sha256::digest(bytes)),
            state: model.state_id(),
            schema_version: model.schema_version().to_owned(),
        }
    }
}
