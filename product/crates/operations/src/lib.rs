//! Native operations act on a validated document held by the editor.

use open_pipe_stress_canonical_json::model::Quantity as EnteredQuantity;
use open_pipe_stress_units::{convert_for_dimension, unit_by_symbol, Dimension};
use sha2::{Digest, Sha256};

mod atomic_batch;
mod bend_authoring;
mod boundary_association;
mod condition_set_authoring;
mod display_units;
pub mod editor;
mod geometry_operations;
mod library_apply;
mod load_state_authoring;
mod model_data_authoring;
pub mod model_document_version;
mod model_settings_authoring;
mod pipe_reconnect;
mod pressure_authoring;
mod project_units_authoring;
mod rich_authoring;
mod section_bindings;
mod b7b_transport_tests;

pub use display_units::convert_display_quantities;
pub use library_apply::derived_shear_modulus_pa;
pub use model_document_version::{evaluate_model_document_version, ModelDocumentVersion};

/// The rigid family (valve, flange, reducer, rigid, specialty), as the product
/// physics eligibility predicate reads it.
fn is_rigid_family_kind(kind: &str) -> bool {
    matches!(kind, "valve" | "flange" | "reducer" | "rigid" | "specialty")
}

// Why: Operation names follow the ASCII identifier rule in the model schema.
fn is_valid_schema_id(value: &str) -> bool {
    let mut chars = value.chars();
    let Some(first) = chars.next() else {
        return false;
    };
    if !first.is_ascii_alphabetic() {
        return false;
    }
    chars.all(|ch| ch.is_ascii_alphanumeric() || "_.:-".contains(ch))
}

fn quantity_value_in_unit(
    quantity: &EnteredQuantity,
    target_unit: &str,
    dimension: Dimension,
) -> Option<f64> {
    let from = unit_by_symbol(&quantity.unit, dimension).ok()?;
    let to = unit_by_symbol(target_unit, dimension).ok()?;
    convert_for_dimension(quantity.value, dimension, from, to).ok()
}

fn unit_symbol_matches_dimension(symbol: &str, dimension: Dimension) -> bool {
    unit_by_symbol(symbol, dimension).is_ok()
}

/// The same human-readable number text used for the original display comparisons.
pub fn display_number_text(value: f64) -> String {
    // Why: The original display renders both signs of zero as 0.
    if value == 0. {
        "0".into()
    } else {
        value.to_string()
    }
}

/// Use the shared canonical form for original solver records and plan hashes.
pub use open_pipe_stress_canonical_json::canonical_json;

/// Return the lowercase SHA-256 digest of the supplied text.
pub fn sha256_hex(payload: &str) -> String {
    let digest = Sha256::digest(payload.as_bytes());
    digest.iter().map(|byte| format!("{byte:02x}")).collect()
}
