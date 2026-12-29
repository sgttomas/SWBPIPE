//! IF-13. The application chooses files and performs the person's open and save.
//! This module handles only a file's bytes and the working document they represent.

use crate::expression_evaluator::DEEPEST_PART;
use crate::rule_check_runner::{
    LibraryValue, PackEvaluation, RunInput, entries, evaluate_rule_pack, result_groups,
};
use crate::rule_pack_lifecycle::sha256_hex;
use open_pipe_stress_canonical_json::{
    binary64::engineering::Canonical, document_validator::is_file_name, model::Model,
};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::cell::Cell;
use swbpipe_results::reader::{Basis, Held, Kinds};

mod cost;
pub use cost::{DecodeCost, buffer_bytes, decode_cost};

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
/// File callers reserve [`buffer_bytes`] before reading and [`decode_cost`] before decoding.
pub fn decode(file: &str, bytes: &[u8]) -> Result<Pack, Unreadable> {
    if !is_file_name(file)
        || file.contains(':')
        || file.trim() != file
        || file.chars().any(char::is_control)
    {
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
    // Why: Five steps to the expression, two per aggregate and four to a table cell can exceed the JSON default.
    const MAX_PATH: usize = 5 + 2 * DEEPEST_PART + 4;
    let refusal = Cell::new(None);
    Canonical::declared(text, |path| {
        if path.len() > MAX_PATH {
            refusal.set(Some("the document nests too deeply for a rule pack"));
        }
        // Why: With the application's raw_value feature this key would reinterpret a string as another document.
        if path
            .last()
            .is_some_and(|key| key == "$serde_json::private::RawValue")
        {
            refusal.set(Some("unknown member $serde_json::private::RawValue"));
        }
        None
    })
    .map_err(bad)?;
    if let Some(reason) = refusal.get() {
        return Err(bad(reason.into()));
    }

    // Why: The iterative check bounds parsing and drop before any recursive value exists.
    let mut reader = serde_json::Deserializer::from_str(text);
    reader.disable_recursion_limit();
    let File::V1(document) =
        File::deserialize(&mut reader).map_err(|error| bad(error.to_string()))?;
    reader.end().map_err(|error| bad(error.to_string()))?;
    let identity = FileIdentity {
        file: file.to_owned(),
        sha256: sha256_hex(bytes),
    };
    check(Some(file), &document)?;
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
        check(None, document)?;
        Self::new(Origin::Draft { opened_from: None }, document.clone())
    }

    /// Keep the original file through successive edits, even if its bytes change on disk.
    pub fn edited(&self, document: &Value) -> Result<Self, Unreadable> {
        check(None, document)?;
        let opened_from = self.source.original().cloned();
        Self::new(Origin::Draft { opened_from }, document.clone())
    }

    fn new(origin: Origin, document: Value) -> Result<Self, Unreadable> {
        let file = match &origin {
            Origin::Saved(saved) => Some(saved.file.as_str()),
            Origin::Draft { .. } => None,
        };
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

    /// The distinct row groups evaluation asks IF-04 for, including groups with no rows.
    /// Use the solved model and the same kind catalogue for both calls. Evaluation
    /// also reads the solve's warnings, even when this list is empty.
    pub fn result_groups(&self, model: &Model, kinds: &Kinds) -> Result<Vec<(Basis, String)>, String> {
        result_groups(&self.document, model, kinds)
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
