#![cfg(test)]

use super::wasm_api::validate_model_document_json;
use open_pipe_stress_canonical_json::{document_validator, model::Model};
use serde_json::{json, Value};

fn read(text: &str) -> Value {
    serde_json::from_str(&validate_model_document_json(text)).unwrap()
}

#[test]
fn historical_reports_keep_the_original_slot_diagnostics() {
    let raw = include_str!("../../../reference/fixtures/reference_system/reference_system.json");
    let mut model: Value = serde_json::from_str(raw).unwrap();
    assert_eq!(model["schema_version"], "0.9.0");
    assert_eq!(
        read(raw),
        json!({
            "document_kind": "openpipestress.desktop.model_document_validation",
            "blocking": false, "diagnostics": []
        })
    );
    model["nodes"][0]["id"] = json!(" node:untrimmed ");
    let report = read(&model.to_string());
    let findings = document_validator::validate_historical_slots(&model);
    assert!(findings
        .iter()
        .any(|d| d.code == "MODEL-ID-SURROUNDING-WHITESPACE"));
    assert_eq!(report["diagnostics"], json!(findings));
    assert_eq!(report["blocking"], true);
}

fn engineering() -> String {
    let source = json!({"author":"person","pending":false,"origin":{"kind":"entered"}});
    json!({
        "schema_version":"1.0.0",
        "project":{"kind":"project","id":"p","source":source,"fields":{}},
        "records":[{"id":"line","kind":"line","source":source,"fields":{},"kept":[{
            "id":"token","kind":"numbered","file":"sample.pcf","source_record":"1",
            "key":"ATTRIBUTE1","bytes":[255]
        }]}]
    })
    .to_string()
}

#[test]
fn the_browser_check_is_only_for_the_earlier_format() {
    let current = engineering();
    assert!(Model::open(&current).is_ok());
    for sample in [
        current.as_str(),
        "{}",
        "[]",
        "null",
        "false",
        r#"{"schema_version":5}"#,
        r#"["0.9.0"]"#,
        r#"{"schema_version":"0.9.0","records":[]}"#,
    ] {
        let report = read(sample);
        assert_eq!(report["blocking"], true, "{sample}");
        assert_eq!(
            report["document_kind"],
            "openpipestress.desktop.model_document_validation"
        );
        let issue = &report["diagnostics"][0];
        assert_eq!(issue["severity"], "blocking");
        assert_eq!(issue["code"], "MODEL_SCHEMA_VERSION_UNSUPPORTED");
        assert_eq!(issue["path"], "schema_version");
        assert!(issue["message"].as_str().unwrap().contains("0.9.0"));
    }
}

#[test]
fn rounding_an_integer_or_collapsing_a_duplicate_cannot_make_a_record_pass() {
    let current = engineering();
    for bad in [
        current.replace("[255]", "[255.0000000000000000001]"),
        current.replacen('{', r#"{"schema_version":"9.9.9","#, 1),
    ] {
        assert!(Model::open(&bad).is_err());
        let rounded = serde_json::from_str::<Value>(&bad).unwrap();
        assert!(Model::open(&rounded.to_string()).is_ok());
        assert_eq!(read(&bad)["blocking"], true);
    }
    let disguised = r#"{"schema_version":"1.0.0","schema_version":"0.9.0"}"#;
    assert_eq!(read(disguised)["blocking"], true);
}

#[test]
fn invalid_json_keeps_the_browser_input_error_envelope() {
    for text in [
        "{",
        r#"{"schema_version":"0.9.0","value":1e999}"#,
        r#"{"schema_version":5,"#,
        r#"{"schema_version":"1.0.0","schema_version":"0.9.0","#,
        r#"{"schema_version":{},"more":?}"#,
    ] {
        let report = read(text);
        assert_eq!(
            report["document_kind"],
            "openpipestress.desktop.wasm_engine_input_error"
        );
        assert_eq!(report["error"]["code"], "WASM-ENGINE-INPUT-JSON-INVALID");
        assert_eq!(report["error"]["severity"], "blocking");
        assert_eq!(report["error"]["input"], "model");
    }
}
