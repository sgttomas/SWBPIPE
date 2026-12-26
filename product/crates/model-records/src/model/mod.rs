//! A model owns stable record identities. Missing values, offers and entered
//! values are distinct. Only a validated model can be passed to a consumer.
use crate::binary64::engineering::Canonical;
use crate::document_validator::{self, DocumentDiagnostic};
pub use crate::records::model_fields::ClosedQuantity as Quantity;
use serde::{Deserialize, Deserializer, Serialize};
use std::collections::BTreeMap;
use std::sync::OnceLock;

pub mod definition;
pub mod projection;
mod solve;
mod split;
use definition::{Basis, MODEL};
pub use split::same_after_conversion;

use serde_json::Value;

fn value(data: impl Serialize) -> Value {
    serde_json::to_value(data).unwrap()
}
fn map<const N: usize>(fields: [(&str, Value); N]) -> Value {
    Value::Object(
        fields
            .into_iter()
            .map(|(name, data)| (name.to_owned(), data))
            .collect(),
    )
}

/// The source of a value survives confirmation and a change of label.
#[derive(schemars::JsonSchema, Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case", deny_unknown_fields)]
pub enum Origin {
    Entered {},
    EnteredByAssistant {},
    Carried {
        #[schemars(schema_with = "projection::source_text")]
        record: String,
        #[schemars(schema_with = "projection::source_text")]
        field: String,
    },
    Imported {
        #[schemars(schema_with = "projection::source_file")]
        file: String,
        #[schemars(schema_with = "projection::source_text")]
        record: String,
    },
    Proposed {
        #[schemars(schema_with = "projection::source_text")]
        proposal: String,
    },
    Library {
        #[schemars(schema_with = "projection::source_file")]
        file: String,
        #[schemars(schema_with = "projection::source_text")]
        version: String,
        #[schemars(schema_with = "projection::source_digest")]
        content_sha256: String,
        #[schemars(schema_with = "projection::source_text")]
        record: String,
    },
}

#[derive(schemars::JsonSchema, Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Author {
    Person,
    Assistant,
}

#[derive(schemars::JsonSchema, Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Confirmation {
    pub by: Author,
    #[schemars(schema_with = "projection::source_text")]
    pub change: String,
}

fn present<'de, D: Deserializer<'de>, T: Deserialize<'de>>(
    input: D,
) -> Result<Option<T>, D::Error> {
    T::deserialize(input).map(Some)
}

/// A record and each entered value carry their own source, author and decision.
#[derive(schemars::JsonSchema, Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Attribution {
    pub origin: Origin,
    pub author: Author,
    pub pending: bool,
    #[serde(
        default,
        deserialize_with = "present",
        skip_serializing_if = "Option::is_none"
    )]
    #[schemars(with = "Confirmation")]
    pub confirmation: Option<Confirmation>,
    #[serde(
        default,
        deserialize_with = "present",
        skip_serializing_if = "Option::is_none"
    )]
    #[schemars(schema_with = "projection::source_text")]
    pub note: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(untagged)]
pub enum Datum {
    Text(String),
    Flag(bool),
    List(Vec<String>),
    Quantity(Quantity),
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Entry {
    pub value: Datum,
    pub source: Attribution,
}

/// A default can remain visible after a different value has been entered.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Field {
    #[serde(
        default,
        deserialize_with = "present",
        skip_serializing_if = "Option::is_none"
    )]
    pub entered: Option<Entry>,
    #[serde(
        default,
        deserialize_with = "present",
        skip_serializing_if = "Option::is_none"
    )]
    pub offered: Option<Datum>,
}

#[derive(schemars::JsonSchema, Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AttributeKind {
    Numbered,
    FreeText,
}

/// Opaque original bytes, including spacing and line endings, with their file association.
#[derive(schemars::JsonSchema, Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct KeptAttribute {
    #[schemars(schema_with = "projection::source_id")]
    pub id: String,
    pub kind: AttributeKind,
    #[schemars(schema_with = "projection::source_file")]
    pub file: String,
    #[schemars(schema_with = "projection::source_text")]
    pub source_record: String,
    #[schemars(schema_with = "projection::source_text")]
    pub key: String,
    pub bytes: Vec<u8>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Record {
    pub id: String,
    pub kind: String,
    pub source: Attribution,
    pub fields: BTreeMap<String, Field>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub kept: Vec<KeptAttribute>,
}

impl Record {
    /// A reader asking for a value never receives an offer.
    pub fn entered(&self, field: &str) -> Option<&Datum> {
        self.fields
            .get(field)?
            .entered
            .as_ref()
            .map(|entry| &entry.value)
    }

    pub fn text(&self, field: &str) -> Option<&str> {
        match self.entered(field) {
            Some(Datum::Text(text)) => Some(text),
            _ => None,
        }
    }

    pub fn list(&self, field: &str) -> Option<&[String]> {
        match self.entered(field) {
            Some(Datum::List(items)) => Some(items),
            _ => None,
        }
    }

    pub fn quantity(&self, field: &str) -> Option<&Quantity> {
        match self.entered(field) {
            Some(Datum::Quantity(quantity)) => Some(quantity),
            _ => None,
        }
    }

    /// What this record's pressure is measured from. `None` means the field is not a pressure.
    pub fn pressure_basis(&self, field: &str) -> Option<PressureBasis> {
        let name = MODEL.records.get(&self.kind)?.fields.get(field)?;
        Some(match MODEL.types[name].basis? {
            Basis::Gauge => PressureBasis::Gauge,
            Basis::NotApplicable => PressureBasis::NotApplicable,
            Basis::StatedInRecord => match self.text("pressure_basis") {
                Some("gauge") => PressureBasis::Gauge,
                Some("absolute") => PressureBasis::Absolute,
                _ => PressureBasis::NotStated,
            },
        })
    }
}

/// The answer to `Record::pressure_basis`. It does not depend on an entered pressure.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PressureBasis {
    Gauge,
    Absolute,
    /// The record has to say and has not been answered.
    NotStated,
    /// A net pressure on a surface is neither gauge nor absolute.
    NotApplicable,
}

/// Untrusted input from opening, an operation or direct construction.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Draft {
    pub schema_version: String,
    pub project: Record,
    pub records: Vec<Record>,
}

#[derive(Debug, Clone)]
pub struct Model {
    data: Draft,
    index: BTreeMap<String, usize>,
    saved: OnceLock<Canonical>,
}

fn canonical(text: &str) -> Result<Canonical, Vec<DocumentDiagnostic>> {
    Canonical::declared(text, |path| match path {
        [records, _, kept, _, bytes, _]
            if records == "records" && kept == "kept" && bytes == "bytes" =>
        {
            Some(0..=255)
        }
        _ => None,
    })
    .map_err(document_validator::malformed)
}

// Why: Serde also decodes structs from positional arrays. Only empty attribute lists may disappear on save.
fn matches_saved(input: &Canonical, saved: &Canonical) -> bool {
    if input == saved {
        return true;
    }
    let mut raw: Value = serde_json::from_str(input.text()).unwrap();
    let omit_empty = |row: &mut Value| {
        if let Some(fields) = row.as_object_mut() {
            if fields.get("kept") == Some(&Value::Array(Vec::new())) {
                fields.remove("kept");
            }
        }
    };
    if let Some(project) = raw.get_mut("project") {
        omit_empty(project);
    }
    if let Some(records) = raw.get_mut("records").and_then(Value::as_array_mut) {
        for record in records {
            omit_empty(record);
        }
    }
    raw == serde_json::from_str::<Value>(saved.text()).unwrap()
}

impl Model {
    /// Accept the original text so integer fields are checked before rounding.
    pub fn open(input: &str) -> Result<Self, Vec<DocumentDiagnostic>> {
        let received = canonical(input)?;
        let data = serde_json::from_str::<Draft>(received.text()).map_err(|error| {
            document_validator::invalid_document(received.text(), error.to_string())
        })?;
        let model = Self::from_records(data)?;
        if !matches_saved(&received, model.saved()) {
            return Err(document_validator::invalid_document(
                received.text(),
                "Write named fields as JSON objects".into(),
            ));
        }
        Ok(model)
    }

    /// Validate a complete proposed state. Read its stored text before it replaces the present state.
    pub fn changed(&self, data: Draft) -> Result<Self, Vec<DocumentDiagnostic>> {
        let next = Self::unwritten(data)?;
        document_validator::preserved(self, &next)?;
        Ok(next)
    }

    /// An operation supplying text must keep number tokens intact until validation.
    pub fn changed_text(&self, input: &str) -> Result<Self, Vec<DocumentDiagnostic>> {
        let next = Self::open(input)?;
        document_validator::preserved(self, &next)?;
        Ok(next)
    }

    pub fn from_records(data: Draft) -> Result<Self, Vec<DocumentDiagnostic>> {
        let model = Self::unwritten(data)?;
        model.saved();
        Ok(model)
    }

    // Why: Writing the text takes most of an edit, and nothing reads it between the steps of one act.
    fn unwritten(data: Draft) -> Result<Self, Vec<DocumentDiagnostic>> {
        document_validator::validate_records(&data)?;
        let index = data
            .records
            .iter()
            .enumerate()
            .map(|(i, item)| (item.id.clone(), i))
            .collect();
        Ok(Self {
            data,
            index,
            saved: OnceLock::new(),
        })
    }

    fn saved(&self) -> &Canonical {
        // Why: Only finite quantities and typed original bytes can reach serialization.
        self.saved
            .get_or_init(|| canonical(&serde_json::to_string(&self.data).unwrap()).unwrap())
    }

    pub fn records(&self) -> &Draft {
        &self.data
    }

    pub fn get(&self, id: &str) -> Option<&Record> {
        if self.data.project.id == id {
            return Some(&self.data.project);
        }
        self.index.get(id).map(|i| &self.data.records[*i])
    }

    /// Whether the stored text exists yet. Reading it makes it.
    pub fn is_written(&self) -> bool {
        self.saved.get().is_some()
    }

    pub fn stored(&self) -> &str {
        self.saved().text()
    }

    pub fn state_id(&self) -> String {
        self.saved().sha256()
    }
}
