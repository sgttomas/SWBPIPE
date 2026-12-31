//! Resolve only accepted display symbols for the selected quantity.
use open_pipe_stress_canonical_json::model::definition::MODEL;
use open_pipe_stress_units::{catalog_definitions, ReviewStatus, UnitDefinition};
use serde_json::{json, Value};
use std::collections::BTreeSet;

/// The seven keys a project carries. Each key's catalog
/// dimension has the key's name.
pub(crate) const KEYS: [&str; 7] = [
    "length",
    "force",
    "moment",
    "pressure",
    "stress",
    "temperature",
    "angle",
];

/// Whether a catalog entry of dimension `entry_dimension` serves `key`, as the
/// desktop's `unitEntryMatchesDimension` matches it: the same dimension, or for
/// `stress` a pressure entry (the catalog lists Pa and psi as pressure).
pub(crate) fn serves_key(key: &str, entry_dimension: &str) -> bool {
    entry_dimension == key || (key == "stress" && entry_dimension == "pressure")
}

fn accepted_status(entry: &UnitDefinition) -> bool {
    entry.review_status == ReviewStatus::Accepted
}

fn accepted(entry: &UnitDefinition, symbol: &str) -> bool {
    accepted_status(entry) && entry.symbol == symbol
}

pub(crate) fn symbols(symbol: &str) -> Vec<UnitDefinition> {
    catalog_definitions()
        .filter(|entry| accepted(entry, symbol))
        .collect()
}

pub(crate) fn display_fields() -> Value {
    display_fields_from(catalog_definitions)
}

fn display_fields_from<I: Iterator<Item = UnitDefinition>>(catalog: impl Fn() -> I) -> Value {
    let mut fields = json!({});
    for key in KEYS {
        let name = format!("display_{key}");
        let domain = &MODEL.types[&MODEL.records["project"].fields[&name]];
        // Why: A model can store legacy aliases that are not catalog display symbols.
        let choices: BTreeSet<_> = catalog()
            .filter(accepted_status)
            .filter(|entry| serves_key(key, entry.dimension.as_str()))
            .map(|entry| entry.symbol)
            .filter(|symbol| domain.accepts_unit(symbol))
            .collect();
        fields[&name] = json!({"enum": choices});
    }
    json!({"project": fields})
}

#[cfg(test)]
mod catalog_tests {
    use super::*;

    #[test]
    fn only_the_exact_accepted_display_symbol_is_available() {
        let mut entry = symbols("mm").pop().unwrap();
        let listed = |item| {
            display_fields_from(|| std::iter::once(item))["project"]["display_length"]["enum"]
                .clone()
        };
        assert!(accepted(&entry, "mm"));
        assert_eq!(listed(entry), json!(["mm"]));
        assert!(!accepted(&entry, "m"));
        for state in [
            ReviewStatus::Pending,
            ReviewStatus::Rejected,
            ReviewStatus::Quarantined,
            ReviewStatus::Tbd,
        ] {
            entry.review_status = state;
            assert!(!accepted(&entry, "mm"));
            assert_eq!(listed(entry), json!([]));
        }
    }
}
