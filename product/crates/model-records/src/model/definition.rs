//! One catalogue of the editable fields, shared by validation and both projections.
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::sync::LazyLock;

pub type Fields = BTreeMap<String, String>;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Form {
    Flag,
    Text,
    /// The name of a file, without its folder.
    FileName,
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

/// What a pressure field is measured from. The definition states it for every such field.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Basis {
    /// Every value of the field is a gauge pressure.
    Gauge,
    /// The record's own `pressure_basis` says whether the value is gauge or absolute.
    StatedInRecord,
    /// A net pressure on a surface, such as wind, is neither gauge nor absolute.
    NotApplicable,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Domain {
    pub form: Form,
    #[serde(default)]
    pub of: Vec<String>,
    pub offer: Option<Offer>,
    pub basis: Option<Basis>,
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

impl Definition {
    fn read(text: &str) -> Self {
        let mut schema: Self = serde_json::from_str(text).unwrap();
        for kind in schema.records.values_mut() {
            for name in &kind.groups {
                for (field, domain) in &schema.groups[name] {
                    assert!(kind.fields.insert(field.clone(), domain.clone()).is_none());
                }
            }
        }
        let faults = schema.basis_faults();
        assert!(faults.is_empty(), "{}", faults.join("\n"));
        schema
    }

    // Why: A pressure field added without a basis would leave each reader to assume one.
    fn basis_faults(&self) -> Vec<String> {
        let mut faults = Vec::new();
        for (kind, record) in &self.records {
            for (field, name) in &record.fields {
                let domain = &self.types[name];
                let pressure = domain.form == Form::Quantity
                    && (field.contains("pressure") || domain.of.iter().any(|d| d == "pressure"));
                let fault = match domain.basis {
                    None if pressure => "does not say what it is measured from",
                    Some(_) if !pressure => "states a pressure basis but holds no pressure",
                    Some(Basis::StatedInRecord)
                        if record.fields.get("pressure_basis").map(String::as_str)
                            != Some("pressure_basis") =>
                    {
                        "leaves its basis to a record without pressure_basis"
                    }
                    _ => continue,
                };
                faults.push(format!("{kind}.{field} {fault}"));
            }
        }
        faults
    }
}

/// The catalogue is a compiled input. Expand each shared set only once.
pub static MODEL: LazyLock<Definition> =
    LazyLock::new(|| Definition::read(include_str!("../../schemas/records.json")));

#[cfg(test)]
mod tests {
    use super::Definition;
    use serde_json::{json, Value};
    use std::panic::catch_unwind;

    fn refusal(change: impl FnOnce(&mut Value)) -> String {
        let mut text = serde_json::from_str(include_str!("../../schemas/records.json")).unwrap();
        change(&mut text);
        let text = text.to_string();
        let refused = catch_unwind(|| Definition::read(&text)).unwrap_err();
        refused.downcast_ref::<String>().unwrap().clone()
    }

    #[test]
    fn a_pressure_field_that_says_nothing_of_its_basis_is_refused() {
        let silent = refusal(|d| {
            d["types"]["bare"] = json!({"form":"quantity","of":["pressure"]});
            d["records"]["valve"]["fields"]["rating"] = json!("bare");
        });
        assert_eq!(silent, "valve.rating does not say what it is measured from");
        let mixed = refusal(|d| {
            d["types"]["bare"] = json!({"form":"quantity","of":["force","pressure"]});
            d["records"]["valve"]["fields"]["rating"] = json!("bare");
        });
        assert_eq!(mixed, silent);
        // Why: The units of stress also measure a pressure, so the name of a field counts too.
        let named = refusal(|d| {
            d["records"]["valve"]["fields"]["design_pressure"] = json!("stress");
        });
        assert_eq!(
            named,
            "valve.design_pressure does not say what it is measured from"
        );
        let shared = refusal(|d| {
            d["types"]["gauge_pressure"]
                .as_object_mut()
                .unwrap()
                .remove("basis");
        });
        assert_eq!(
            shared.lines().collect::<Vec<_>>(),
            [
                "operating_values.pressure does not say what it is measured from",
                "pressure_load.pressure does not say what it is measured from",
                "test_values.pressure does not say what it is measured from",
            ]
        );
    }

    #[test]
    fn a_basis_must_belong_to_a_pressure_and_a_stated_one_needs_its_record() {
        let misplaced = refusal(|d| d["types"]["density"]["basis"] = json!("gauge"));
        assert!(misplaced.contains("density states a pressure basis but holds no pressure"));
        let unstated = refusal(|d| {
            d["records"]["wind_level"]["fields"]["pressure"] = json!("stated_pressure");
        });
        assert_eq!(
            unstated,
            "wind_level.pressure leaves its basis to a record without pressure_basis"
        );
    }
}
