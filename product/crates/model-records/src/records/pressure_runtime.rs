//! Pressure treatment, regions and terminals as supplied.
use super::Quantity;
use serde::Deserialize;
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PressureContractInput {
    pub version: Option<String>,
    pub mode: Option<String>,
    pub shear_model: Option<String>,
}
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PressureRegionInput {
    pub id: Option<String>,
    pub member_pipe_ids: Option<Vec<String>>,
    /// Optional current-format connector edges of the region chain.
    #[serde(default, deserialize_with = "super::deserialize_present_value")]
    pub member_connector_ids: Option<Vec<String>>,
    pub pressure_basis: Option<String>,
    pub pressure: Option<Quantity>,
    pub terminals: Option<Vec<PressureTerminalInput>>,
    pub provenance: Option<String>,
}
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PressureTerminalInput {
    pub node_ref: Option<String>,
    pub closure_transfer: Option<String>,
    pub provenance: Option<String>,
}
