//! Native operations act on a validated document held by the editor.
//! The remaining browser exports are read-only.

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
#[cfg(test)]
mod b7b_transport_tests;
mod browser_validation_tests;

pub use display_units::convert_display_quantities;
pub use library_apply::derived_shear_modulus_pa;
pub use model_document_version::{evaluate_model_document_version, ModelDocumentVersion};
#[cfg(any(test, feature = "wasm"))]
use open_pipe_stress_canonical_json::document_validator;

/// The rigid family (valve, flange, reducer, rigid, specialty), as the product
/// physics eligibility predicate reads it.
fn is_rigid_family_kind(kind: &str) -> bool {
    matches!(kind, "valve" | "flange" | "reducer" | "rigid" | "specialty")
}

/// Schema `Id` pattern from `schemas/model.schema.yaml`
/// (`^[A-Za-z][A-Za-z0-9_.:-]*$`), implemented directly so the shape check
/// stays dependency-free.
fn is_valid_schema_id(value: &str) -> bool {
    let mut chars = value.chars();
    let Some(first) = chars.next() else {
        return false;
    };
    if !first.is_ascii_alphabetic() {
        return false;
    }
    chars.all(|ch| ch.is_ascii_alphanumeric() || matches!(ch, '_' | '.' | ':' | '-'))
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
    display_number(value)
}

fn display_number(value: f64) -> String {
    if value.fract() == 0.0 && value.abs() < 1e15 {
        format!("{}", value as i64)
    } else {
        format!("{value}")
    }
}

/// The engine's canonical JSON form — RFC 8785 (JCS) since completion-plan
/// H5: object keys sorted by UTF-16 code units, ECMAScript `Number::toString`
/// number rendering, `JSON.stringify` string escaping. Identical values now
/// produce identical canonical bytes in every lane (JS `JSON.stringify`
/// transport, raw-file serde parse, engine-internal serde value). Public
/// because it is the single canonicalization for every frontend hash seam
/// (completion-plan H1 / verification F-5a): the `wasm_api` exports wrap it
/// and the desktop `hashService` consumes those exports — no TypeScript
/// canonicalization exists. Implemented by the shared
/// `open_pipe_stress_canonical_json` crate, which the headless runner
/// checksums also use.
pub use open_pipe_stress_canonical_json::canonical_json;

/// Lowercase-hex SHA-256. Public for the same H1 / F-5a hash seam as
/// [`canonical_json`].
pub fn sha256_hex(payload: &str) -> String {
    let digest = Sha256::digest(payload.as_bytes());
    digest.iter().map(|byte| format!("{byte:02x}")).collect()
}

/// JSON-string boundary for the wasm32 browser-engine build (`--features
/// wasm`; DEC-020 / ADR-0001). The exports accept and return JSON strings so
/// the JavaScript shim stays a thin transport. Malformed input JSON returns a
/// structured error envelope (`document_kind`
/// `openpipestress.desktop.wasm_engine_input_error`) instead of trapping —
/// the shim surfaces it as an explicit diagnostic, never a silent fallback.
///
/// RT-A4 §10.4: every export runs inside `recorded_tables::entry_scope`. The wasm32 target
/// aborts on panic, so a recorded read that traps skips its guard and leaves its table
/// selection set in this instance; each export clears it before it reads anything.
/// (`wasm_exports_run_as_outermost_entries` checks that none is missed.)
#[cfg(any(test, feature = "wasm"))]
mod wasm_api {

    use open_pipe_stress_product_physics::result_export::recorded_tables::entry_scope;
    use serde_json::{json, Value};
    use wasm_bindgen::prelude::wasm_bindgen;
    use wasm_bindgen::JsError;

    const INPUT_ERROR_DOCUMENT_KIND: &str = "openpipestress.desktop.wasm_engine_input_error";

    fn document_report(diagnostics: Vec<super::document_validator::DocumentDiagnostic>) -> String {
        use super::document_validator::{has_blocking, DocumentDiagnostic, VALIDATION_DOCUMENT_KIND};

        #[derive(serde::Serialize)]
        struct Report {
            document_kind: &'static str,
            blocking: bool,
            diagnostics: Vec<DocumentDiagnostic>,
        }

        serde_json::to_value(Report {
            document_kind: VALIDATION_DOCUMENT_KIND,
            blocking: has_blocking(&diagnostics),
            diagnostics,
        }).unwrap().to_string()
    }

    fn unsupported_document() -> String {
        document_report(Vec::from([super::document_validator::DocumentDiagnostic {
            code: super::model_document_version::MODEL_SCHEMA_VERSION_UNSUPPORTED,
            severity: super::document_validator::SEVERITY_BLOCKING,
            path: "schema_version".into(),
            message: "The historical browser check accepts only 0.9.0 editor documents.".into(),
            affected_refs: Vec::new(),
        }]))
    }

    #[wasm_bindgen]
    pub fn validate_model_document_json(model_json: &str) -> String {
        entry_scope(|| {
            use super::document_validator::validate_historical_slots;
            use open_pipe_stress_product_physics::MODEL_SCHEMA_VERSION;
            use serde::Deserialize;

            // Why: Read only the version before any value parser can collapse keys or round an engineering input.
            #[derive(Deserialize)]
            struct Header {
                schema_version: String,
            }

            let header = match serde_json::from_str::<Header>(model_json) {
                Ok(header) => header,
                Err(error) if error.is_data() => {
                    // Why: A bad header can stop deserialization before a later syntax error.
                    return match serde_json::from_str::<serde::de::IgnoredAny>(model_json) {
                        Ok(_) => unsupported_document(),
                        Err(error) => input_error("model", error.to_string()),
                    };
                }
                Err(error) => return input_error("model", error.to_string()),
            };
            if header.schema_version != MODEL_SCHEMA_VERSION {
                return unsupported_document();
            }
            let model = match parse_input("model", model_json) {
                Ok(model) => model,
                Err(error) => return error,
            };
            if !model.is_object() || model.get("records").is_some() {
                return unsupported_document();
            }
            document_report(validate_historical_slots(&model))
        })
    }

    /// Model document 0.9.0, S2 (DEL-02-01 Design `model-document-0.9.0.md` §4.2,
    /// §10): the read-only preview of a document's operating-condition
    /// resolution, `operating_conditions::preview_operating_conditions` (the
    /// solve's own parse, document checks, refusals and resolution plan), as
    /// JSON text; the input-error envelope when the text is not JSON. Nothing is
    /// written to the model.
    #[wasm_bindgen]
    pub fn preview_operating_conditions_json(model_json: &str) -> String {
        entry_scope(|| {
            match parse_input("model", model_json) {
                Ok(model) => open_pipe_stress_product_physics::operating_conditions::preview_operating_conditions(&model).to_string(),
                Err(error) => error,
            }
        })
    }

    /// Display-only numeric conversion through the one accepted unit catalog.
    #[wasm_bindgen]
    pub fn convert_display_quantities_json(input_json: &str) -> String {
        entry_scope(|| {
            match parse_input("display_quantities", input_json) {
                Ok(input) => super::convert_display_quantities(&input).to_string(),
                Err(error) => error,
            }
        })
    }

    fn input_error(input_label: &str, detail: String) -> String {
        json!({
            "document_kind": INPUT_ERROR_DOCUMENT_KIND,
            "error": {
                "code": "WASM-ENGINE-INPUT-JSON-INVALID",
                "severity": "blocking",
                "input": input_label,
                "message": format!("{input_label} is not valid JSON: {detail}"),
            }
        })
        .to_string()
    }

    fn parse_input(input_label: &str, payload: &str) -> Result<Value, String> {
        serde_json::from_str(payload).map_err(|error| input_error(input_label, error.to_string()))
    }

    fn parse_value(value_json: &str) -> Result<Value, JsError> {
        serde_json::from_str(value_json).map_err(|error| {
            JsError::new(&format!(
                "WASM-ENGINE-INPUT-JSON-INVALID: value is not valid JSON: {error}"
            ))
        })
    }

    /// W-17 §2.3a: the shear modulus a library insert derives from E and ν,
    /// as `{"value": <G in Pa>, "unit": "Pa"}`, or `{"error": …}`.
    #[wasm_bindgen]
    pub fn derived_shear_modulus_json(elastic_modulus: f64, unit: &str, poisson_ratio: f64) -> String {
        entry_scope(|| {
            match super::derived_shear_modulus_pa(elastic_modulus, unit, poisson_ratio) {
                Ok(value) => json!({"value": value, "unit": "Pa"}).to_string(),
                Err(error) => json!({"error": error}).to_string(),
            }
        })
    }

    /// Canonicalize a JSON document with the engine's canonical form —
    /// RFC 8785 (JCS) since completion-plan H5 — the same function the
    /// engine uses for model hashes. H1 / F-5a hash seam: the desktop
    /// frontend has no canonicalization of its own.
    #[wasm_bindgen]
    pub fn canonical_json_string(value_json: &str) -> Result<String, JsError> {
        entry_scope(|| {
            Ok(super::canonical_json(&parse_value(value_json)?))
        })
    }

    /// The engine's own number display (`display_number`), the text every delete
    /// before value and diff row uses. The desktop calls it instead of mirroring it:
    /// JavaScript and Rust break ties between equally short digit strings differently.
    #[wasm_bindgen]
    pub fn display_number_text(value: f64) -> String {
        entry_scope(|| {
            super::display_number_text(value)
        })
    }

    /// Lowercase-hex SHA-256 of the canonical form of a JSON document.
    /// H1 / F-5a hash seam companion to [`canonical_json_string`].
    #[wasm_bindgen]
    pub fn canonical_sha256_hex(value_json: &str) -> Result<String, JsError> {
        entry_scope(|| {
            Ok(super::sha256_hex(&super::canonical_json(&parse_value(
                value_json,
            )?)))
        })
    }

    /// Checked I-JSON/JCS profile used only by versioned 0.2 result records.
    #[wasm_bindgen]
    pub fn canonical_json_checked_v1(value_json: &str) -> Result<String, JsError> {
        entry_scope(|| {
            open_pipe_stress_canonical_json::canonical_json_checked_v1_text(value_json)
                .map_err(|error| JsError::new(&error))
        })
    }

    /// SHA-256 companion for the checked 0.2 result-record profile.
    #[wasm_bindgen]
    pub fn canonical_sha256_hex_checked_v1(value_json: &str) -> Result<String, JsError> {
        entry_scope(|| {
            let canonical = open_pipe_stress_canonical_json::canonical_json_checked_v1_text(value_json)
                .map_err(|error| JsError::new(&error))?;
            Ok(super::sha256_hex(&canonical))
        })
    }

}
