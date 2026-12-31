//! Read a snapshot of a person's library. Only a new open consults the file again.

use open_pipe_stress_operation_applier::sha256_hex;
use serde::Deserialize;
use serde::de::{MapAccess, Visitor};
use serde_json::value::RawValue;
use std::collections::{BTreeMap, BTreeSet};
use std::fmt;
use std::path::Path;
use swbpipe_model_records::binary64::engineering::Canonical;
use swbpipe_model_records::document_validator::is_file_name;
use swbpipe_model_records::model::Origin;

mod fields;

/// Which library family a record declares.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LibraryKind {
    Material,
    Section,
    Component,
    Hanger,
}

impl LibraryKind {
    pub fn from_token(token: &str) -> Option<Self> {
        match token {
            "material" => Some(Self::Material),
            "section" => Some(Self::Section),
            "component" => Some(Self::Component),
            "hanger" => Some(Self::Hanger),
            _ => None,
        }
    }

    pub fn token(self) -> &'static str {
        match self {
            Self::Material => "material",
            Self::Section => "section",
            Self::Component => "component",
            Self::Hanger => "hanger",
        }
    }
}

#[derive(Debug, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SourcedQuantity {
    pub value: f64,
    pub unit: String,
    pub source: String,
    /// The supplied axis of a hanger spring rate, independent of placement.
    pub dof: Option<String>,
}

#[derive(Debug)]
pub struct Record {
    pub kind: LibraryKind,
    pub family: Option<String>,
    pub values: BTreeMap<String, SourcedQuantity>,
}

#[derive(Debug, PartialEq)]
pub struct Unreadable {
    pub name: String,
    pub reason: String,
}

#[derive(Debug)]
pub struct Library {
    file: String,
    version: String,
    content_sha256: String,
    records: BTreeMap<String, Record>,
    unreadable: Vec<Unreadable>,
}

impl Library {
    /// Open the person's chosen path, retaining only its final name.
    pub fn open(path: &Path) -> Result<Self, Unreadable> {
        let name = path.file_name().unwrap_or_default();
        let file = name.to_str().ok_or_else(|| Unreadable {
            name: name.to_string_lossy().into_owned(),
            reason: "The file name is not UTF-8".into(),
        })?;
        let bytes = std::fs::read(path).map_err(|error| Unreadable {
            name: file.into(),
            reason: error.to_string(),
        })?;
        Self::read(file, &bytes)
    }

    /// Read the exact bytes supplied by the native host, without looking up a path.
    pub fn read(file: &str, bytes: &[u8]) -> Result<Self, Unreadable> {
        if file.contains('\0') {
            return Err(Unreadable {
                name: String::new(),
                reason: "The library file name cannot contain NUL".into(),
            });
        }
        if !is_file_name(file) {
            return Err(Unreadable {
                name: String::new(),
                reason: "Supply the library file name without a folder".into(),
            });
        }
        let failure = |reason: String| Unreadable {
            name: file.into(),
            reason,
        };
        let text = std::str::from_utf8(bytes).map_err(|error| failure(error.to_string()))?;
        if !text.trim_start().starts_with('{') {
            return Err(failure("Expected a library object".into()));
        }
        let input: Input =
            serde_json::from_str(text).map_err(|error| failure(error.to_string()))?;
        if input.version.contains('\0') {
            return Err(failure("The library version cannot contain NUL".into()));
        }
        if input.version.trim().is_empty() || input.records.is_empty() {
            return Err(failure("Supply a version and named records".into()));
        }
        let mut records = BTreeMap::new();
        let mut unreadable = Vec::new();
        for (index, (name, raw)) in input.records.into_iter().enumerate() {
            let result = if name.contains('\0') {
                Err("A library record name cannot contain NUL".into())
            } else if name.trim().is_empty() || name.trim() != name {
                Err("Supply a nonblank record name without surrounding space".into())
            } else {
                Canonical::parse(raw.get()).and_then(|row| fields::record(row.text()))
            };
            match result {
                Ok(row) => {
                    records.insert(name, row);
                }
                Err(reason) => unreadable.push(Unreadable {
                    name: if name.trim().is_empty() {
                        format!("Record {}", index + 1)
                    } else {
                        name
                    },
                    reason,
                }),
            }
        }
        Ok(Self {
            file: file.into(),
            version: input.version,
            content_sha256: sha256_hex(text),
            records,
            unreadable,
        })
    }

    pub fn records(&self) -> &BTreeMap<String, Record> {
        &self.records
    }

    /// The identity belongs to the file even when every record is unreadable.
    pub fn file(&self) -> &str {
        &self.file
    }

    pub fn version(&self) -> &str {
        &self.version
    }

    pub fn content_sha256(&self) -> &str {
        &self.content_sha256
    }

    pub fn unreadable(&self) -> &[Unreadable] {
        &self.unreadable
    }

    /// A missing or rejected record cannot be cited as a source.
    pub fn origin(&self, name: &str) -> Option<Origin> {
        self.records.get(name)?;
        Some(Origin::Library {
            file: self.file.clone(),
            version: self.version.clone(),
            content_sha256: self.content_sha256.clone(),
            record: name.into(),
        })
    }
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Input<'a> {
    version: String,
    #[serde(borrow, deserialize_with = "named_records")]
    records: Vec<(String, &'a RawValue)>,
}

// Why: Keep the original number tokens and detect repeated names before a map could overwrite them.
fn named_records<'de, D: serde::Deserializer<'de>>(
    deserializer: D,
) -> Result<Vec<(String, &'de RawValue)>, D::Error> {
    struct Named;
    impl<'de> Visitor<'de> for Named {
        type Value = Vec<(String, &'de RawValue)>;

        fn expecting(&self, f: &mut fmt::Formatter) -> fmt::Result {
            f.write_str("an object keyed by record name")
        }

        fn visit_map<A: MapAccess<'de>>(self, mut map: A) -> Result<Self::Value, A::Error> {
            let mut seen = BTreeSet::new();
            let mut rows = Vec::new();
            while let Some((name, raw)) = map.next_entry::<String, &RawValue>()? {
                if !seen.insert(name.clone()) {
                    return Err(serde::de::Error::custom(format!("Repeated record {name}")));
                }
                rows.push((name, raw));
            }
            Ok(rows)
        }
    }
    deserializer.deserialize_map(Named)
}
