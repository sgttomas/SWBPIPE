//! IF-13. The application chooses files and performs the person's open and save.
//! This module handles only a file's bytes and the working document they represent.

use crate::rule_check_runner::{
    LibraryValue, PackEvaluation, RunInput, entries, evaluate_rule_pack,
};
use crate::rule_pack_lifecycle::sha256_hex;
use open_pipe_stress_canonical_json::{
    binary64::engineering::Canonical, document_validator::is_file_name, model::Model,
};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use swbpipe_results::reader::Held;

#[derive(Serialize, Deserialize)]
enum File<T> {
    #[serde(rename = "swbpipe_rule_pack_v1")]
    V1(T),
}

/// The leaf name and SHA-256 of all the original bytes, including whitespace.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct FileIdentity {
    pub file: String,
    pub sha256: String,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub enum Origin {
    Saved(FileIdentity),
    Draft { opened_from: Option<FileIdentity> },
}

/// The working digest identifies the IF-12 document independently of where it came from.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct Source {
    pub name: String,
    pub version: Option<String>,
    pub working_sha256: String,
    pub origin: Origin,
}

impl Source {
    /// The digest to record for a saved file or unsaved draft respectively.
    pub fn content_sha256(&self) -> &str {
        match &self.origin {
            Origin::Saved(file) => &file.sha256,
            Origin::Draft { .. } => &self.working_sha256,
        }
    }

    fn original(&self) -> Option<&FileIdentity> {
        match &self.origin {
            Origin::Saved(file) => Some(file),
            Origin::Draft { opened_from } => opened_from.as_ref(),
        }
    }
}

/// The source applies to the whole evaluation, including rows without an outcome.
#[derive(Debug, PartialEq, Serialize)]
pub struct Run {
    pub source: Source,
    pub evaluation: PackEvaluation,
}

/// An immutable snapshot keeps the evaluation and the source it names together.
#[derive(Debug)]
pub struct Pack {
    document: Value,
    source: Source,
}

/// An unreadable file or the named entries that prevent opening it.
/// No partial document is supplied for evaluation or for overwriting the original.
#[derive(Debug, PartialEq, Eq)]
pub struct Unreadable {
    pub file: Option<String>,
    pub entries: Vec<String>,
}

impl std::fmt::Display for Unreadable {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(
            f,
            "Cannot read {}: {}",
            self.file.as_deref().unwrap_or("rule pack"),
            self.entries.join(", ")
        )
    }
}

impl std::error::Error for Unreadable {}

/// Encode just the working document. A file contains no session, source path or previous identity.
pub fn encode(document: &Value) -> Result<Vec<u8>, Unreadable> {
    check(None, document)?;
    serde_json::to_vec(&File::V1(document)).map_err(|error| Unreadable {
        file: None,
        entries: vec![error.to_string()],
    })
}

/// Read the original text before turning it into values. In particular, duplicate
/// members and numbers that underflow to zero must not disappear during parsing.
pub fn decode(file: &str, bytes: &[u8]) -> Result<Pack, Unreadable> {
    if !is_file_name(file) || file.contains(['\0', ':']) {
        return Err(Unreadable {
            file: None,
            entries: vec!["file name".into()],
        });
    }
    let bad = |reason: String| Unreadable {
        file: Some(file.into()),
        entries: vec![reason],
    };
    let text = std::str::from_utf8(bytes).map_err(|error| bad(error.to_string()))?;
    Canonical::parse(text).map_err(bad)?;
    let File::V1(document) = serde_json::from_str(text).map_err(|error| bad(error.to_string()))?;
    let identity = FileIdentity {
        file: file.to_owned(),
        sha256: sha256_hex(bytes),
    };
    Pack::new(Origin::Saved(identity), document)
}

fn check(file: Option<&str>, document: &Value) -> Result<(), Unreadable> {
    let entries = entries::unreadable(document);
    if entries.is_empty() {
        Ok(())
    } else {
        Err(Unreadable {
            file: file.map(str::to_owned),
            entries,
        })
    }
}

impl Pack {
    /// A working document that has never had a file.
    pub fn draft(document: &Value) -> Result<Self, Unreadable> {
        Self::new(Origin::Draft { opened_from: None }, document.clone())
    }

    /// Keep the original file through successive edits, even if its bytes change on disk.
    pub fn edited(&self, document: &Value) -> Result<Self, Unreadable> {
        let opened_from = self.source.original().cloned();
        Self::new(Origin::Draft { opened_from }, document.clone())
    }

    fn new(origin: Origin, document: Value) -> Result<Self, Unreadable> {
        let file = match &origin {
            Origin::Saved(saved) => Some(saved.file.as_str()),
            Origin::Draft { .. } => None,
        };
        check(file, &document)?;
        let canonical = Canonical::parse(&document.to_string()).map_err(|reason| Unreadable {
            file: file.map(str::to_owned),
            entries: vec![reason],
        })?;
        let metadata = &document["metadata"];
        let source = Source {
            origin,
            name: metadata["name"].as_str().unwrap().to_owned(),
            version: metadata["rule_pack_version"].as_str().map(str::to_owned),
            working_sha256: canonical.sha256(),
        };
        Ok(Self { document, source })
    }

    pub fn document(&self) -> &Value {
        &self.document
    }

    pub fn source(&self) -> &Source {
        &self.source
    }

    pub fn evaluate(
        &self,
        model: &Model,
        results: &Held,
        library_values: &[LibraryValue],
    ) -> Result<Run, String> {
        let evaluation = evaluate_rule_pack(RunInput {
            pack: &self.document,
            model,
            results,
            library_values,
        })?;
        Ok(Run {
            source: self.source.clone(),
            evaluation,
        })
    }
}
