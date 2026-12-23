use super::*;
use export::derivative::digest;
use serde_json::json;

#[cfg(swbpipe_replay)]
fn ordinary() -> crate::PreviewRunnerOutput {
    let examples = cases();
    let input = examples["producer_cases"]
        .as_array()
        .unwrap()
        .iter()
        .find(|row| row["case_id"] == "straight-full")
        .unwrap();
    let mut model = unpressurized_binding_model(input["model"].clone());
    let joints = realized_joint_ids(&model);
    model["components"]
        .as_array_mut()
        .unwrap()
        .retain(|component| !joints.contains(&component["id"]));
    let output =
        run_preview_model_value(request(), json!({"model": model, "materials": []})).unwrap();
    assert!(
        output.result_envelope_document.is_some(),
        "{:?}",
        output.canonical_export_unavailability
    );
    output
}

#[cfg(not(swbpipe_replay))]
fn ordinary() -> crate::PreviewRunnerOutput {
    let mut payload: Value = serde_json::from_str(include_str!(
        "../../../../crates/case-solving/tests/fixtures/exact_pressure_connected_request.json"
    )).unwrap();
    let model = payload["model"].as_object_mut().unwrap();
    model.remove("pressure_contract");
    model.remove("model_settings");
    for case in model["load_cases"].as_array_mut().unwrap() {
        case.as_object_mut().unwrap().remove("pressure_regions");
    }
    let output = run_preview_model_value(request(), payload).unwrap();
    assert!(output.result_envelope_document.is_some(), "{:?}", output.canonical_export_unavailability);
    output
}

fn requested_cases(invocation: &Value) -> Vec<Value> {
    invocation["request"]["model"]["load_cases"]
        .as_array()
        .unwrap()
        .iter()
        .map(|row| json!({"ref_type":"load_case","ref_id":row["id"]}))
        .collect()
}

#[test]
fn a_solved_document_cannot_carry_an_inspection_only_diagnostic() {
    let output = ordinary();
    let mut changed = output.mechanics_envelope.unwrap();
    changed.diagnostics[0].code = export::semantic_contract::INSPECTION_ONLY_CODE.into();
    let mut evidence = output.qualified_preview_evidence.unwrap();
    evidence.mechanics_digest = digest(&serde_json::to_value(&changed).unwrap()).unwrap();
    let result = build_result_export_document_with_evidence(
        &request(),
        &output.runner_result,
        &changed,
        &evidence,
    );
    assert!(result.is_err());
}

#[test]
fn a_recomputed_digest_cannot_authorize_an_unknown_version_or_an_unsolved_source() {
    let output = ordinary();
    let original = output.mechanics_envelope.unwrap();
    let mut proof = output.qualified_preview_evidence.unwrap();
    let requested = requested_cases(&proof.actual_invocation);
    for (field, reason) in [
        ("schema", "SOURCE_SCHEMA_VERSION_UNSUPPORTED"),
        ("producer", "SOURCE_PRODUCER_CONTRACT_UNSUPPORTED"),
        #[cfg(swbpipe_replay)]
        ("status", "SOURCE_PREVIEW_PHYSICS_BLOCKED_ENVELOPE"),
        #[cfg(not(swbpipe_replay))]
        ("status", "SOURCE_NOT_SOLVED"),
    ] {
        let mut source = original.clone();
        match field {
            "schema" => source.schema_version = "unknown".into(),
            "producer" => source.producer.component_version = "unknown".into(),
            "status" => source.status.mechanics = "MODEL_INCOMPLETE".into(),
            _ => unreachable!(),
        }
        let raw = serde_json::to_value(&source).unwrap();
        assert_eq!(
            source_contract::validate(&raw, &requested, &proof.actual_invocation).unwrap_err(),
            reason
        );
        proof.mechanics_digest = digest(&raw).unwrap();
        let refusal = build_result_export_document_with_evidence(
            &request(),
            &output.runner_result,
            &source,
            &proof,
        )
        .unwrap_err();
        assert!(refusal.message.contains(reason), "{field}: {refusal:?}");
    }
}

#[test]
fn diagnostic_identity_and_evidence_links_survive_removal_of_the_standing_gate() {
    let output = ordinary();
    for alteration in ["empty", "duplicate", "overlap", "missing", "dangling"] {
        let mut source = output.mechanics_envelope.clone().unwrap();
        let mut proof = output.qualified_preview_evidence.clone().unwrap();
        match alteration {
            "empty" => source.diagnostics[0].id.clear(),
            "duplicate" => source.diagnostics.push(source.diagnostics[0].clone()),
            "overlap" => source.diagnostics[0].id = source.results[0].id.clone(),
            "missing" => source.numerical_quality.cases[0].evidence_refs.clear(),
            "dangling" => source.numerical_quality.cases[0]
                .evidence_refs
                .push("unknown".into()),
            _ => unreachable!(),
        }
        proof.mechanics_digest = digest(&serde_json::to_value(&source).unwrap()).unwrap();
        assert!(
            build_result_export_document_with_evidence(
                &request(),
                &output.runner_result,
                &source,
                &proof,
            )
            .is_err(),
            "{alteration}"
        );
    }
}

#[test]
fn retained_receipts_require_the_original_invocation_and_ordered_cases() {
    for raw in [
        include_str!("../../../../../fixtures/results/retained_precision_exact_successor_sparse_interactive.json"),
        include_str!("../../../../../fixtures/results/retained_precision_combination_successor_sparse_interactive.json"),
    ] {
        let record: Value = serde_json::from_str(raw).unwrap();
        let source = &record["source"];
        let mut invocation = record["invocation"].clone();
        let requested: Vec<_> = invocation["request"]["model"]["load_cases"].as_array().unwrap()
            .iter().map(|c| json!({"ref_type":"load_case","ref_id":c["id"]})).collect();
        source_contract::validate(source, &requested, &invocation).unwrap();
        assert!(source_contract::validate(source, &[], &invocation).is_err());
        let mut other = requested.clone();
        if requested.len() == 1 {
            other[0]["ref_id"] = json!("other");
        } else {
            other.reverse();
        }
        assert!(source_contract::validate(source, &other, &invocation).is_err());
        let mut changed = source.clone();
        changed["retained_precision"]["receipt_sha256"] = json!("ab".repeat(32));
        assert!(source_contract::validate(&changed, &requested, &invocation).is_err());
        invocation["solver_mode"] = json!("dense_scrutiny");
        assert!(source_contract::validate(source, &requested, &invocation).is_err());
    }
}

#[test]
fn ordinary_sources_require_the_requested_cases() {
    let output = ordinary();
    let proof = output.qualified_preview_evidence.unwrap();
    let raw = serde_json::to_value(output.mechanics_envelope.unwrap()).unwrap();
    let invocation = &proof.actual_invocation;
    let requested = requested_cases(invocation);
    source_contract::validate(&raw, &requested, invocation).unwrap();
    let mut wrong = requested.clone();
    wrong[0]["ref_id"] = json!("case:absent");
    let mut repeated = requested.clone();
    repeated.push(repeated[0].clone());
    for rejected in [wrong, repeated, vec![]] {
        assert!(source_contract::validate(&raw, &rejected, invocation).is_err());
    }
}
