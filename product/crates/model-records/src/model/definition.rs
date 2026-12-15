//! One catalogue of the editable fields, shared by validation and both projections.
use serde::Deserialize;
use std::collections::BTreeMap;
use std::sync::LazyLock;

pub type Fields = BTreeMap<String, String>;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Form {
    Flag,
    Text,
    Texts,
    Quantity,
    Unit,
    Digest,
    RuleStatus,
    Choice,
    Set,
    Reference,
    References,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Offer {
    NextNumber,
    AuditLength,
    ProposedCategory,
    ProposedFactor,
    AsDesigned,
    OccasionalLoads,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Domain {
    pub form: Form,
    #[serde(default)]
    pub of: Vec<String>,
    pub offer: Option<Offer>,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RecordType {
    groups: Vec<String>,
    pub fields: Fields,
    #[serde(default)]
    pub kept: bool,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Definition {
    pub version: String,
    pub types: BTreeMap<String, Domain>,
    groups: BTreeMap<String, Fields>,
    pub records: BTreeMap<String, RecordType>,
}

/// The catalogue is a compiled input. Expand each shared set only once.
pub static MODEL: LazyLock<Definition> = LazyLock::new(|| {
    let mut schema: Definition =
        serde_json::from_str(include_str!("../../schemas/records.json")).unwrap();
    for kind in schema.records.values_mut() {
        for name in &kind.groups {
            for (field, domain) in &schema.groups[name] {
                assert!(kind.fields.insert(field.clone(), domain.clone()).is_none());
            }
        }
    }
    schema
});
