//! Compare the authoritative unit catalogue with its model-schema vocabulary.
use open_pipe_stress_units::DIMENSIONS;
use std::collections::BTreeSet;

const UNITS_SCHEMA: &str = include_str!("../schemas/units.schema.json");

fn assert_unique(values: &[String], label: &str) {
    let unique = values.iter().collect::<BTreeSet<_>>();
    assert_eq!(
        unique.len(),
        values.len(),
        "{label} contains duplicate values"
    );
}

#[test]
fn schema_dimension_enum_matches_crate_vocabulary() {
    let schema: serde_json::Value =
        serde_json::from_str(UNITS_SCHEMA).expect("units schema is strict JSON");
    let schema_values = schema["$defs"]["DimensionId"]["enum"]
        .as_array()
        .expect("DimensionId enum is present")
        .iter()
        .map(|value| {
            value
                .as_str()
                .expect("DimensionId enum value is a string")
                .to_string()
        })
        .collect::<Vec<_>>();
    let crate_values = DIMENSIONS
        .iter()
        .map(|dimension| dimension.as_str().to_string())
        .collect::<Vec<_>>();

    assert_unique(&schema_values, "schema DimensionId enum");
    assert_unique(&crate_values, "crate Dimension vocabulary");

    let schema_set = schema_values.iter().collect::<BTreeSet<_>>();
    let crate_set = crate_values.iter().collect::<BTreeSet<_>>();
    assert_eq!(schema_set, crate_set);
}
