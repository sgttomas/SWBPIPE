//! Resolve only accepted display symbols for the selected quantity.
use open_pipe_stress_units::{catalog_definitions, ReviewStatus, UnitDefinition};

/// The seven keys a project carries. Each key's catalog
/// dimension has the key's name.
pub(crate) const KEYS: [&str; 7] = ["length", "force", "moment", "pressure", "stress", "temperature", "angle"];

/// Whether a catalog entry of dimension `entry_dimension` serves `key`, as the
/// desktop's `unitEntryMatchesDimension` matches it: the same dimension, or for
/// `stress` a pressure entry (the catalog lists Pa and psi as pressure).
pub(crate) fn serves_key(key: &str, entry_dimension: &str) -> bool {
    entry_dimension == key || (key == "stress" && entry_dimension == "pressure")
}

fn accepted(entry: &UnitDefinition, symbol: &str) -> bool {
    entry.review_status == ReviewStatus::Accepted && entry.symbol == symbol
}

pub(crate) fn symbols(symbol: &str) -> Vec<UnitDefinition> {
    catalog_definitions().filter(|entry| accepted(entry, symbol)).collect()
}

#[cfg(test)]
mod catalog_tests {
    use super::*;

    #[test]
    fn only_the_exact_accepted_display_symbol_is_available() {
        let mut entry = symbols("mm").pop().unwrap();
        assert!(accepted(&entry, "mm"));
        assert!(!accepted(&entry, "m"));
        for state in [
            ReviewStatus::Pending,
            ReviewStatus::Rejected,
            ReviewStatus::Quarantined,
            ReviewStatus::Tbd,
        ] {
            entry.review_status = state;
            assert!(!accepted(&entry, "mm"));
        }
    }
}
