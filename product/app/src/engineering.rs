//! Read-only answers from the native engineering providers.
use crate::wire::value;
use open_pipe_stress_operation_applier::{derived_shear_modulus_pa, display_number_text};
use serde::Serialize;
use serde_json::Value;
use swbpipe_case_solving::operating_conditions::preview_operating_conditions;
use swbpipe_model_records::binary64::engineering::Canonical;
use swbpipe_model_records::document_validator::{
    DocumentDiagnostic, VALIDATION_DOCUMENT_KIND, has_blocking, validate_historical_slots,
};
use swbpipe_model_records::model::Model;

#[derive(Serialize)]
struct Identity<'a> {
    canonical: &'a str,
    sha256: String,
}

pub(super) fn canonical(text: &str) -> Result<Value, String> {
    let source = Canonical::parse(text)?;
    Ok(value(Identity {
        canonical: source.text(),
        sha256: source.sha256(),
    }))
}

fn number(input: &Value) -> Result<f64, String> {
    input.as_f64().ok_or_else(|| "Expected a number".into())
}

pub(super) fn display(values: &Value) -> Result<Value, String> {
    let numbers = values.as_array().ok_or("Supply a list of numbers")?;
    if numbers.is_empty() {
        return Err("Supply at least one number".into());
    }
    numbers
        .iter()
        .map(|n| number(n).map(|v| Value::String(display_number_text(v))))
        .collect::<Result<Vec<_>, String>>()
        .map(Value::Array)
}

#[derive(Serialize)]
struct Modulus {
    value: f64,
    unit: &'static str,
}

pub(super) fn shear(modulus: &Value, unit: &str, ratio: &Value) -> Result<Value, String> {
    let pascals = derived_shear_modulus_pa(number(modulus)?, unit, number(ratio)?)?;
    Ok(value(Modulus {
        value: pascals,
        unit: "Pa",
    }))
}

#[derive(Serialize)]
struct Report {
    document_kind: &'static str,
    blocking: bool,
    diagnostics: Vec<DocumentDiagnostic>,
}

#[derive(Serialize)]
struct Check<'a> {
    scope: &'a str,
    report: Report,
}

fn read(text: &str) -> Result<Value, String> {
    serde_json::from_str(text).map_err(|e| e.to_string())
}

pub(super) fn document(text: &str, scope: &str) -> Result<Value, String> {
    let input = read(text)?;
    // Why: Only the original text can distinguish an invalid integer from one it rounds to.
    let diagnostics = match scope {
        "model" => Model::open(text).err().unwrap_or_default(),
        "earlier_fields" => validate_historical_slots(&input),
        _ => return Err("Choose model or earlier_fields".into()),
    };
    Ok(value(Check {
        scope,
        report: Report {
            document_kind: VALIDATION_DOCUMENT_KIND,
            blocking: has_blocking(&diagnostics),
            diagnostics,
        },
    }))
}

pub(super) fn preview(text: &str) -> Result<Value, String> {
    Ok(preview_operating_conditions(&read(text)?))
}

#[derive(Serialize)]
struct Preview {
    revision: u64,
    state: String,
    resolution: Value,
}

pub(super) fn held(model: &Model, revision: u64) -> Result<Value, String> {
    let projection = model.straight_static_input()?;
    Ok(value(Preview {
        revision,
        state: model.state_id(),
        resolution: preview_operating_conditions(&projection["model"]),
    }))
}
