//! Only the engineering document is editable. Older version diagnostics remain available for readers.
#[path = "support/native.rs"]
pub mod native;
use native::*;
use open_pipe_stress_operation_applier::evaluate_model_document_version;
const RETIRED_MODEL: &str =
    include_str!("../../../../fixtures/handoff/retired_0_7_0_witness.swbhandoff/model/model.json");

fn model(version: &str) -> Value {
    let mut model: Value = serde_json::from_str(RETIRED_MODEL).unwrap();
    model["schema_version"] = json!(version);
    model["components"] = json!([{"id": "component:r", "kind": "reducer", "node": "node:a", "geometry": {}, "provenance": "invented review"}]);
    model
}

#[test]
fn version_enquiry_never_migrates_or_admits_an_old_document_for_editing() {
    for version in [
        "0.1.0", "0.6.0", "0.7.0", "0.8.0", "0.9.0", "1.0.0", "9.0.0", "bad",
    ] {
        let data = model(version);
        let bytes = data.to_string();
        let status = evaluate_model_document_version(&data);
        assert_eq!(status.is_current(), version == "0.9.0");
        if ["0.1.0", "0.6.0", "0.7.0", "0.8.0"].contains(&version) {
            assert_eq!(status.refusal_code(), Some("MODEL_SCHEMA_VERSION_RETIRED"));
            assert!(status.detail.contains(version));
        }
        assert_eq!(data.to_string(), bytes);
        assert!(Model::open(&bytes).is_err());
    }
}

#[test]
fn a_version_claim_in_the_request_cannot_change_the_open_documents_version() {
    trial(|t| {
        let mut edit = t.example("rename_node");
        edit["schema_version"] = json!("0.9.0");
        t.reject(edit.clone());
        t.reject(json!([t.example("rename_support"), edit]));
        t.apply(t.example("rename_support"));
        assert_eq!(t.model().records().schema_version, "1.0.0");
    });
}
