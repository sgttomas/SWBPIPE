//! Model records own the supported version, accepted shape and exact integer fields.
use crate::AtomicSaveError;
use std::{fmt, io, str};
use swbpipe_model_records::{document_validator::DocumentDiagnostic, model::Model};

#[derive(Debug)]
pub enum FileError {
    Read(io::Error),
    Encoding(str::Utf8Error),
    Invalid(Vec<DocumentDiagnostic>),
    Write(AtomicSaveError),
}

impl fmt::Display for FileError {
    fn fmt(&self, out: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Read(reason) => write!(out, "Could not read the model file. {reason}"),
            Self::Encoding(reason) => write!(out, "The model file needs UTF-8 text. {reason}"),
            Self::Invalid(findings) => {
                for issue in findings {
                    writeln!(out, "{} {} {}", issue.code, issue.path, issue.message)?;
                }
                Ok(())
            }
            Self::Write(reason) => reason.fmt(out),
        }
    }
}
impl std::error::Error for FileError {}

// Why: Editable records and the solver's comparison inputs use the same file operations.
pub(crate) trait FileModel: Sized {
    fn parse(text: &str) -> Result<Self, FileError>;
    fn stored(&self) -> &str;
    fn state_id(&self) -> String;
    fn schema_version(&self) -> &str;
}

impl FileModel for Model {
    fn parse(text: &str) -> Result<Self, FileError> {
        Model::open(text).map_err(FileError::Invalid)
    }
    fn stored(&self) -> &str {
        Model::stored(self)
    }
    fn state_id(&self) -> String {
        Model::state_id(self)
    }
    fn schema_version(&self) -> &str {
        &self.records().schema_version
    }
}

pub(crate) fn read<M: FileModel>(bytes: &[u8]) -> Result<M, FileError> {
    let text = str::from_utf8(bytes).map_err(FileError::Encoding)?;
    M::parse(text)
}
