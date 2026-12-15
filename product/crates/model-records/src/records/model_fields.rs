//! Closed quantities, vectors, connectors and material records.
use super::{Quantity, Vec3, VectorQuantity};
use serde::{de, Deserialize};
use serde_json::Value;
use std::collections::BTreeMap;
/// A primitive-load magnitude: exactly `value` and `unit`.
#[derive(Debug, Clone, PartialEq, Deserialize, serde::Serialize)]
#[serde(deny_unknown_fields)]
pub struct ClosedQuantity {
    pub value: f64,
    pub unit: String,
}
/// An optional closed quantity: absence and a present null stay `None`.
pub fn closed_optional_quantity<'de, D: de::Deserializer<'de>>(
    deserializer: D,
) -> Result<Option<Quantity>, D::Error> {
    Ok(Option::<ClosedQuantity>::deserialize(deserializer)?.map(|ClosedQuantity { value, unit }| Quantity { value, unit }))
}
pub fn closed_quantity<'de, D: de::Deserializer<'de>>(
    deserializer: D,
) -> Result<Quantity, D::Error> {
    let ClosedQuantity { value, unit } = ClosedQuantity::deserialize(deserializer)?;
    Ok(Quantity { value, unit })
}
/// An optional closed quantity that, when present, must be an object (as
/// `deserialize_present_object` reads a pipe section's corrosion allowance).
pub fn closed_present_quantity<'de, D: de::Deserializer<'de>>(
    deserializer: D,
) -> Result<Option<Quantity>, D::Error> {
    Ok(crate::records::deserialize_present_object::<D, ClosedQuantity>(deserializer)?
        .map(|ClosedQuantity { value, unit }| Quantity { value, unit }))
}
/// A section's property quantities, each closed.
pub fn closed_quantity_map<'de, D: de::Deserializer<'de>>(
    deserializer: D,
) -> Result<BTreeMap<String, Quantity>, D::Error> {
    Ok(BTreeMap::<String, ClosedQuantity>::deserialize(deserializer)?
        .into_iter()
        .map(|(name, ClosedQuantity { value, unit })| (name, Quantity { value, unit }))
        .collect())
}
/// A position or direction in the global frame: exactly `x`, `y` and `z`.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ClosedVec3 {
    x: f64,
    y: f64,
    z: f64,
}
pub fn closed_vec3<'de, D: de::Deserializer<'de>>(deserializer: D) -> Result<Vec3, D::Error> {
    let ClosedVec3 { x, y, z } = ClosedVec3::deserialize(deserializer)?;
    Ok(Vec3 { x, y, z })
}
/// An optional closed vector: absence and a present null stay `None`.
pub fn closed_optional_vec3<'de, D: de::Deserializer<'de>>(
    deserializer: D,
) -> Result<Option<Vec3>, D::Error> {
    Ok(Option::<ClosedVec3>::deserialize(deserializer)?.map(|ClosedVec3 { x, y, z }| Vec3 { x, y, z }))
}
/// A vector quantity: exactly `x`, `y`, `z` and `unit`.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ClosedVectorQuantity {
    x: f64,
    y: f64,
    z: f64,
    unit: String,
}
pub fn closed_optional_vector_quantity<'de, D: de::Deserializer<'de>>(
    deserializer: D,
) -> Result<Option<VectorQuantity>, D::Error> {
    Ok(Option::<ClosedVectorQuantity>::deserialize(deserializer)?
        .map(|ClosedVectorQuantity { x, y, z, unit }| VectorQuantity { x, y, z, unit }))
}
/// The members of objective connector 1.0.0 (`ObjectiveConnector` in
/// `tests/fixtures/preview-model.schema.json`). The connector is read by key, so its own
/// members are checked here; its member records are the connector decoder's.
pub const OBJECTIVE_CONNECTOR_FIELDS: &[&str] = &[
    "version",
    "motion_basis",
    "end_i",
    "end_j",
    "connector_axes_global",
    "installed_reference_temperature",
    "temperature_applicability",
    "reference_state",
    "q_ref",
    "stiffness",
    "topology",
    "calibration",
    "hardware",
    "pressure_model",
    "provenance",
];
/// A component's objective connector, kept as authored, with no undeclared
/// member. A value that is not an object is left to the connector decoder.
pub fn closed_connector<'de, D: de::Deserializer<'de>>(
    deserializer: D,
) -> Result<Option<Value>, D::Error> {
    let connector = Option::<Value>::deserialize(deserializer)?;
    if let Some(Value::Object(members)) = &connector {
        if let Some(key) = members.keys().find(|key| !OBJECTIVE_CONNECTOR_FIELDS.contains(&key.as_str())) {
            return Err(de::Error::unknown_field(key, OBJECTIVE_CONNECTOR_FIELDS));
        }
    }
    Ok(connector)
}
/// A material record's keys: `MaterialInput`'s, the material-owned
/// `expansion_laws` and model document 0.7.0's annotations (`lib.rs`
/// `MATERIAL_ANNOTATIONS`), bound to the schema and to `MaterialInput` by the
/// key test. The record is read in its flattened form, so this list is stated.
pub const MATERIAL_FIELDS: &[&str] = &[
    "constitutive_basis",
    "poisson_ratio",
    "id",
    "elastic_modulus",
    "shear_modulus",
    "thermal_expansion_coefficient",
    "temperature_points",
    "provenance",
    "expansion_laws",
    "label",
    "tags",
    "notes",
    "provenance_record",
];
