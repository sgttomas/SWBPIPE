use open_pipe_stress_headless_runner::{run_preview_model_value_with_mode, RunnerRequest};
use open_pipe_stress_product_physics::PreviewSolverMode;
use open_pipe_stress_result_export::derivative::{digest, validate_document};
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use std::io::{self, BufRead};

fn main() {
    let mode = PreviewSolverMode::from_wire(&std::env::args().nth(1).expect("solver mode"))
        .expect("unknown solver mode");
    for raw in io::stdin().lock().lines() {
        let (key, meta, request): (String, RunnerRequest, Value) =
            serde_json::from_str(&raw.unwrap()).unwrap();
        let output = match run_preview_model_value_with_mode(meta, request, mode) {
            Err(error) => json!([key, "input refusal", error, null, null]),
            Ok(reply) => {
                let source = serde_json::to_value(&reply.mechanics_envelope).unwrap();
                let hash = Sha256::digest(serde_json::to_vec(&source).unwrap());
                let document = reply.result_envelope_document.map(|doc| {
                    validate_document(&doc, &source).expect("document and solved source differ");
                    assert_eq!(
                        doc["result_envelope"]["model_ref"]["ref_id"],
                        source["model_ref"]
                    );
                    let mut other = source.clone();
                    other["model_ref"] = json!("another-model");
                    assert!(validate_document(&doc, &other).is_err());
                    digest(&doc).unwrap()
                });
                json!([
                    key,
                    source["status"]["mechanics"],
                    reply.canonical_export_unavailability,
                    format!("{hash:x}"),
                    document
                ])
            }
        };
        println!("{} {output}", mode.as_str());
    }
}
