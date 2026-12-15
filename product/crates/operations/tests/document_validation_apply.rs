//! W-13 §5.3 at apply: the one document validator checks every applied
//! result. An operation whose result carries a malformed model-data slot is
//! refused; warnings ride along without blocking; a document carrying every
//! slot survives an unrelated operation and its undo with an equal model
//! hash. Invented data only.
use open_pipe_stress_operation_applier::{
    apply_operation, apply_operation_batch, canonical_json, sha256_hex, OperationOutcome,
};
use serde_json::{json, Value};

fn every_slot() -> Value {
    serde_json::from_str(include_str!(
        "../../../../fixtures/model_document/invented_every_slot_model.json"
    ))
    .unwrap()
}

fn model_hash(model: &Value) -> String {
    format!("sha256:{}", sha256_hex(&canonical_json(model)))
}

fn claim(model: &Value) -> Value {
    json!({"algorithm":"sha256","canonicalization":"rfc8785_jcs","payload_scope":"model_payload","value":model_hash(model)})
}

#[allow(clippy::too_many_arguments)]
fn intent(id: &str, kind: &str, object_type: &str, target: &str, change_kind: &str, path: &str, before: &str, after: &str) -> Value {
    json!({
        "operation_id": format!("operation:{id}"), "operation_kind": kind, "operation_status": "proposed",
        "author_type": "user", "target": {"object_type": object_type, "ref": target},
        "change": {"change_id": format!("change:{id}"), "change_kind": change_kind, "field_label": path,
                   "field_path": path, "before": before, "after": after, "unit": "none",
                   "dimension": "dimensionless", "source_note": "invented test input"},
        "validation": {"schema_validation":"not_run","constraint_validation":"not_run","unit_validation":"not_run",
                       "diff_preview_status":"not_generated","application_status":"not_applied"},
        "audit_boundary": {"mutation_route":"structured_operations_only","direct_model_mutation_allowed":false,
                           "requires_user_acceptance":true,"mutates_accepted_model_state":false},
        "professional_boundary": {"human_review_required":true,"software_makes_compliance_claim":false,
            "software_makes_certification_claim":false,"software_makes_sealing_claim":false,
            "software_makes_approval_claim":false,"software_makes_authentication_claim":false},
        "rationale": "Invented validator test"
    })
}

fn rename_node(before: &str, after: &str) -> Value {
    intent("rename", "modify", "Node", "node:N-2", "set_field", "label", before, after)
}

fn delete_pipe(target: &str, display: &str) -> Value {
    intent("delete-pipe", "delete", "Element", target, "delete_pipe_run", "pipe_segments", display, "not_present")
}

fn codes(outcome: &OperationOutcome) -> Vec<(&str, &str)> {
    outcome.diagnostics.iter().map(|item| (item.code.as_str(), item.severity.as_str())).collect()
}

fn create_line(id: &str, pipes: &[&str]) -> Value {
    let record = json!({"id": id, "label": "Invented line", "pipe_refs": pipes});
    intent("create-line", "create", "Line", id, "create_line", "lines", "not_present", &canonical_json(&record))
}

/// A line naming a pipe another line already groups would leave the document
/// malformed: the operation is refused with the validator's named diagnostic
/// and no document returns. (S2: deleting a lined pipe now removes it from its
/// line in the same operation.)
#[test]
fn an_operation_whose_result_is_malformed_is_refused() {
    let model = every_slot();
    let before = model.clone();
    let outcome = apply_operation(&model, &create_line("line:L-300", &["pipe:P-1"]), None);
    assert_eq!(model, before, "the input is never mutated");
    assert!(outcome.applied_model.is_none());
    assert!(outcome.applied_model_backend_hash.is_none());
    assert_eq!(outcome.validation.application_status, "blocked");
    assert_eq!(outcome.validation.schema_validation, "blocked");
    assert_eq!(outcome.validation.diff_preview_status, "blocked_by_validation");
    let line = outcome.diagnostics.iter().find(|item| item.code == "MODEL-LINE-PIPE-SHARED").expect("named refusal");
    assert_eq!(line.severity, "blocking");
    assert!(line.message.contains("(at lines[2].pipe_refs[0])"), "{}", line.message);
    assert_eq!(line.affected_refs, vec!["line:L-100".to_string(), "line:L-300".to_string(), "pipe:P-1".to_string()]);
    assert_eq!(outcome.acceptance.persistence_status, "not_applicable_no_application");

    // The same operation inside an atomic batch rolls the whole batch back.
    let batch = json!({"batch_id": "batch:validator", "operations": [
        rename_node("Elbow", "Elbow (renamed)"),
        create_line("line:L-300", &["pipe:P-1"]),
    ]});
    let outcome = apply_operation_batch(&model, &batch, Some(&claim(&model)));
    assert!(outcome["applied_model"].is_null());
    assert_eq!(outcome["validation"]["application_status"], json!("blocked"));
    assert_eq!(outcome["simulation_disposition"], json!("rolled_back_no_model_published"));
    assert!(outcome["diagnostics"].as_array().unwrap().iter().any(|item| item["code"] == json!("MODEL-LINE-PIPE-SHARED")));
}

/// An unrelated operation on a document whose line already names a pipe the
/// document lacks is refused too: any applied result is malformed, so the
/// validator's named diagnostic returns and no document does.
#[test]
fn an_unrelated_operation_on_a_malformed_document_is_refused() {
    let mut model = every_slot();
    model["lines"][0]["pipe_refs"] = json!(["pipe:P-absent"]);
    let before = model.clone();
    let outcome = apply_operation(&model, &rename_node("Elbow", "Elbow (renamed)"), None);
    assert_eq!(model, before, "the input is never mutated");
    assert!(outcome.applied_model.is_none());
    assert!(outcome.applied_model_backend_hash.is_none());
    assert_eq!(outcome.validation.application_status, "blocked");
    assert_eq!(outcome.validation.schema_validation, "blocked");
    assert_eq!(outcome.validation.diff_preview_status, "blocked_by_validation");
    let line = outcome.diagnostics.iter().find(|item| item.code == "MODEL-LINE-PIPE-MISSING").expect("named refusal");
    assert_eq!(line.severity, "blocking");
    assert!(line.message.contains("(at lines[0].pipe_refs[0])"), "{}", line.message);
    assert_eq!(line.affected_refs, vec!["line:L-100".to_string(), "pipe:P-absent".to_string()]);
    assert_eq!(outcome.acceptance.persistence_status, "not_applicable_no_application");

    // The same malformed result inside an atomic batch rolls the whole batch back.
    let batch = json!({"batch_id": "batch:validator", "operations": [
        rename_node("Elbow", "Elbow (renamed)"),
    ]});
    let outcome = apply_operation_batch(&model, &batch, Some(&claim(&model)));
    assert!(outcome["applied_model"].is_null());
    assert_eq!(outcome["validation"]["application_status"], json!("blocked"));
    assert_eq!(outcome["simulation_disposition"], json!("rolled_back_no_model_published"));
    assert!(outcome["diagnostics"].as_array().unwrap().iter().any(|item| item["code"] == json!("MODEL-LINE-PIPE-MISSING")));
}

/// W-10 and the validator together: W-10's
/// dependent-reference check does not read the model-data collections, so a
/// lined pipe deletes and leaves its line in the same operation, and the
/// constraint that names it keeps the id and warns. A pipe no line groups
/// deletes normally, and the constraint that names the other pipe is untouched.
#[test]
fn pipe_deletion_with_model_data_references() {
    let model = every_slot();
    let outcome = apply_operation(&model, &delete_pipe("pipe:P-1", "Run; node:N-1->node:N-2; material=material:steel"), None);
    assert_eq!(outcome.validation.application_status, "applied_to_session_model", "{:?}", codes(&outcome));
    assert_eq!(codes(&outcome), vec![("MODEL-ASSUMPTION-SUBJECT-MISSING", "warning")]);
    assert_eq!(outcome.applied_model.unwrap()["lines"][0]["pipe_refs"], json!([]));

    let outcome = apply_operation(&model, &delete_pipe("pipe:P-2", "Riser; node:N-2->node:N-3; material=material:steel"), None);
    assert_eq!(outcome.validation.application_status, "applied_to_session_model", "{:?}", codes(&outcome));
    assert!(codes(&outcome).is_empty(), "{:?}", codes(&outcome));
}

/// Warnings surface on the outcome without blocking.
#[test]
fn warnings_ride_along_without_blocking() {
    let mut model = every_slot();
    model["unresolved_assumptions"][0]["affected_refs"] = json!(["support:S-absent"]);
    model["components"][0]["provenance_record"]["review_status"] = json!("quarantined");
    let outcome = apply_operation(&model, &rename_node("Elbow", "Elbow (renamed)"), None);
    assert_eq!(outcome.validation.application_status, "applied_to_session_model");
    assert_eq!(outcome.validation.schema_validation, "passed");
    assert_eq!(codes(&outcome), vec![
        ("MODEL-ASSUMPTION-SUBJECT-MISSING", "warning"),
        ("MODEL-PROVENANCE-QUARANTINE", "warning"),
    ]);
    assert_eq!(outcome.applied_model.unwrap()["nodes"][1]["label"], json!("Elbow (renamed)"));
}

/// A document carrying every slot survives an unrelated operation and its
/// undo (the inverse operation) with an equal model hash and equal content,
/// on the single route and the batch route.
#[test]
fn every_slot_document_survives_an_operation_and_its_undo() {
    let model = every_slot();
    let original_hash = model_hash(&model);

    let edit = apply_operation(&model, &rename_node("Elbow", "Elbow (renamed)"), Some(&claim(&model)));
    assert_eq!(edit.validation.application_status, "applied_to_session_model", "{:?}", codes(&edit));
    assert!(edit.diagnostics.is_empty(), "{:?}", codes(&edit));
    let edited = edit.applied_model.unwrap();
    assert_ne!(model_hash(&edited), original_hash);
    for slot in ["lines", "unresolved_assumptions", "constraints", "equipment_interfaces", "rule_pack_refs"] {
        assert_eq!(edited[slot], model[slot], "{slot} is carried unchanged");
    }

    let undo = apply_operation(&edited, &rename_node("Elbow (renamed)", "Elbow"), Some(&claim(&edited)));
    assert_eq!(undo.validation.application_status, "applied_to_session_model", "{:?}", codes(&undo));
    let restored = undo.applied_model.unwrap();
    assert_eq!(restored, model);
    assert_eq!(model_hash(&restored), original_hash);
    assert_eq!(undo.applied_model_backend_hash.as_deref(), Some(original_hash.as_str()));

    let mut back = rename_node("Elbow (renamed)", "Elbow");
    back["operation_id"] = json!("operation:rename-back");
    back["change"]["change_id"] = json!("change:rename-back");
    let batch = json!({"batch_id": "batch:round-trip", "operations": [rename_node("Elbow", "Elbow (renamed)"), back]});
    let outcome = apply_operation_batch(&model, &batch, Some(&claim(&model)));
    assert_eq!(outcome["validation"]["application_status"], json!("applied_to_session_model"), "{outcome}");
    assert_eq!(outcome["applied_model"], model);
    assert_eq!(outcome["applied_model_backend_hash"], json!(original_hash));
}

// ---- entity ids carry no surrounding white space --------------------------

fn id_refusal(outcome: &OperationOutcome) -> Option<&str> {
    outcome
        .diagnostics
        .iter()
        .find(|item| item.code == "MODEL-ID-SURROUNDING-WHITESPACE")
        .inspect(|item| assert_eq!(item.severity, "blocking"))
        .map(|item| item.message.as_str())
}

#[track_caller]
fn refused_for_padded_id(outcome: &OperationOutcome, at: &str) {
    assert!(outcome.applied_model.is_none(), "{:?}", codes(outcome));
    assert!(outcome.applied_model_backend_hash.is_none());
    assert_eq!(outcome.validation.application_status, "blocked");
    assert_eq!(outcome.validation.schema_validation, "blocked");
    let message = id_refusal(outcome).unwrap_or_else(|| panic!("named refusal; found {:?}", codes(outcome)));
    assert!(message.contains(&format!("(at {at})")), "{message}");
}

fn add_load(target_node: &str) -> Value {
    let record = json!({"id": "load:L-1-ALT", "category": "concentrated_force", "target": {"type": "node", "node": target_node},
        "direction": "global_z", "magnitude": {"value": 714.125, "unit": "N"}, "dimension": "force", "provenance": "invented_example"});
    let mut op = intent("add-load", "create", "Load", "load:L-1", "create_primitive_load", "primitive_loads", "not_present", &canonical_json(&record));
    op["change"]["unit"] = json!("N");
    op["change"]["dimension"] = json!("force");
    op
}

/// Add term on `combination:C-OP` (no terms yet), by the form's route
/// (`terms`, appended) or the indexed restore route (`terms.0`).
fn add_term(field_path: &str, load_case: &str, factor: f64) -> Value {
    let term = json!({"load_case": load_case, "factor": factor});
    intent("add-term", "create", "Combination", "combination:C-OP", "create_combination_term", field_path, "not_present", &canonical_json(&term))
}

/// The reproduced Add load: a node `node:N-2 ` beside `node:N-2`. Without the
/// rule the applier trims the target and stores the force on the other node;
/// with it, the document is refused, and so is every operation on it, singly
/// or in a batch.
#[test]
fn add_load_on_a_padded_node_twin_is_refused() {
    let mut model = every_slot();
    model["nodes"].as_array_mut().unwrap().push(json!({"id": "node:N-2 ", "label": "Invented alternate target",
        "position": {"x": 9.0, "y": 0.0, "z": 0.0}, "provenance": "invented_example"}));
    let admission = open_pipe_stress_canonical_json::document_validator::validate_historical_slots(&model);
    assert!(admission.iter().any(|item| item.code == "MODEL-ID-SURROUNDING-WHITESPACE" && item.path == "nodes[3].id" && item.is_blocking()));

    refused_for_padded_id(&apply_operation(&model, &add_load("node:N-2 "), None), "nodes[3].id");
    refused_for_padded_id(&apply_operation(&model, &add_load("node:N-2"), None), "nodes[3].id");
    let batch = json!({"batch_id": "batch:padded", "operations": [add_load("node:N-2 ")]});
    let outcome = apply_operation_batch(&model, &batch, Some(&claim(&model)));
    assert!(outcome["applied_model"].is_null());
    assert!(outcome["diagnostics"].as_array().unwrap().iter().any(|item| item["code"] == json!("MODEL-ID-SURROUNDING-WHITESPACE")));

    // The same operation on the document without the twin applies as before.
    let clean = every_slot();
    let outcome = apply_operation(&clean, &add_load("node:N-2"), None);
    assert_eq!(outcome.validation.application_status, "applied_to_session_model", "{:?}", codes(&outcome));
}

/// The reproduced Add term: a load case `load:L-1 ` beside `load:L-1`.
/// Without the rule the padded operand is trimmed into a duplicate of the
/// unpadded one; with it, the document and the operation are refused.
#[test]
fn add_term_on_a_padded_load_case_twin_is_refused() {
    let mut model = every_slot();
    model["load_cases"].as_array_mut().unwrap().push(json!({"id": "load:L-1 ", "label": "Invented distinct operand",
        "kind": "primitive_user_load", "status": "preview_only", "provenance": "invented_example", "primitive_loads": []}));
    let clean = every_slot();
    for route in ["terms", "terms.0"] {
        refused_for_padded_id(&apply_operation(&model, &add_term(route, "load:L-1 ", 7.125), None), "load_cases[3].id");
        refused_for_padded_id(&apply_operation(&model, &add_term(route, "load:L-1", 7.125), None), "load_cases[3].id");
        let outcome = apply_operation(&clean, &add_term(route, "load:L-1", 7.125), None);
        assert_eq!(outcome.validation.application_status, "applied_to_session_model", "{route}: {:?}", codes(&outcome));
        assert_eq!(outcome.applied_model.unwrap()["combinations"][0]["terms"], json!([{"load_case": "load:L-1", "factor": 7.125}]), "{route}");
    }
}

/// An operation that would write a record with a padded id never stores it.
/// A family that copies the record as written (a material's temperature
/// points) is refused by the rule at the record's path; the same table without
/// the padding applies. Families with their own id handling keep it: a line's
/// id is refused by the line family's pattern, and a primitive load's payload
/// id is written as the trim of what it names.
#[test]
fn a_write_with_a_padded_id_never_stores_it() {
    let model = every_slot();

    let padded = apply_operation(&model, &temperature_points("point:T-20 "), None);
    refused_for_padded_id(&padded, "materials[0].temperature_points[0].id");
    let message = id_refusal(&padded).unwrap();
    assert!(message.contains("\"point:T-20 \""), "{message}");
    let clean = apply_operation(&model, &temperature_points("point:T-20"), None);
    assert_eq!(clean.validation.application_status, "applied_to_session_model", "{:?}", codes(&clean));

    let line = apply_operation(&model, &create_line("line:L-300 ", &["pipe:P-2"]), None);
    assert!(line.applied_model.is_none());
    assert_eq!(codes(&line), vec![("OP-DATA-ID-INVALID", "blocking")]);

    let record = json!({"id": "load:L-1-PAD ", "category": "concentrated_force", "target": {"type": "node", "node": "node:N-2"},
        "direction": "global_z", "magnitude": {"value": 1.0, "unit": "N"}, "dimension": "force", "provenance": "invented_example"});
    let mut op = intent("pad", "create", "Load", "load:L-1", "create_primitive_load", "primitive_loads", "not_present", &canonical_json(&record));
    op["change"]["unit"] = json!("N");
    op["change"]["dimension"] = json!("force");
    let load = apply_operation(&model, &op, None);
    let applied = load.applied_model.expect("applied");
    assert_eq!(applied["load_cases"][0]["primitive_loads"][1]["id"], json!("load:L-1-PAD"));
}

fn temperature_points(id: &str) -> Value {
    let points = json!([{"id": id, "temperature": {"value": 20, "unit": "degC"}, "elastic_modulus": {"value": 200, "unit": "GPa"},
        "poisson_ratio": {"value": 0.3, "unit": "1"}, "provenance": "invented_example"}]);
    intent("points", "modify", "Material", "material:steel", "set_field", "temperature_points", "not_present", &canonical_json(&points))
}

/// Two node ids made only of white space (` ` and `\u{3000}`, both trimming
/// to the empty id) are refused, and so is every operation on the document.
#[test]
fn white_space_only_node_ids_are_refused_through_apply() {
    let mut model = every_slot();
    model["nodes"].as_array_mut().unwrap().push(json!({"id": " ", "label": "Invented blank one",
        "position": {"x": 9.0, "y": 0.0, "z": 0.0}, "provenance": "invented_example"}));
    model["nodes"].as_array_mut().unwrap().push(json!({"id": "\u{3000}", "label": "Invented blank two",
        "position": {"x": 10.0, "y": 0.0, "z": 0.0}, "provenance": "invented_example"}));
    let outcome = apply_operation(&model, &rename_node("Elbow", "Elbow (renamed)"), None);
    refused_for_padded_id(&outcome, "nodes[3].id");
    let messages: Vec<&str> = outcome.diagnostics.iter().filter(|item| item.code == "MODEL-ID-SURROUNDING-WHITESPACE").map(|item| item.message.as_str()).collect();
    assert_eq!(messages.len(), 2, "{messages:?}");
    assert!(messages[1].contains("(at nodes[4].id)"), "{}", messages[1]);
}

const REFERENCE_SYSTEM: &str = include_str!("../../../reference/fixtures/reference_system/reference_system.json");

/// The reviewers' connector-rod case: a hardware edit giving the connector's
/// two rods the ids `rod:a` and `rod:a ` is refused at the padded rod; the
/// same edit with distinct clean ids applies.
#[test]
fn twin_rod_ids_are_refused_through_apply() {
    let model: Value = serde_json::from_str(REFERENCE_SYSTEM).unwrap();
    let index = model["components"].as_array().unwrap().iter()
        .position(|item| item["objective_connector"]["hardware"]["rods"].is_array()).expect("a connector with rods");
    let component = model["components"][index]["id"].as_str().unwrap().to_string();
    let hardware = model["components"][index]["objective_connector"]["hardware"].clone();
    let edit = |first: &str, second: &str| {
        let mut after = hardware.clone();
        after["rods"][0]["id"] = json!(first);
        after["rods"][1]["id"] = json!(second);
        intent("rods", "modify", "Component", &component, "set_field", "objective_connector.hardware", &canonical_json(&hardware), &canonical_json(&after))
    };
    let padded = apply_operation(&model, &edit("rod:a", "rod:a "), Some(&claim(&model)));
    refused_for_padded_id(&padded, &format!("components[{index}].objective_connector.hardware.rods[1].id"));
    let clean = apply_operation(&model, &edit("rod:a", "rod:b"), Some(&claim(&model)));
    assert_eq!(clean.validation.application_status, "applied_to_session_model", "{:?}", codes(&clean));
}

/// The reviewers' boundary case: a support whose boundary association is
/// `boundary:a ` beside one whose association is `boundary:a` is refused at
/// the padded boundary id. The support id `boundary:a :rigid` carries inner
/// white space only and is not this rule's.
#[test]
fn twin_boundary_ids_are_refused_through_apply() {
    let support = |id: &str, boundary: &str, node: &str, restraint: &str| {
        let record = json!({"id": id, "label": "Invented boundary support", "node": node, "provenance": "invented_example",
            "family": "anchor", "restraints": [restraint],
            "boundary_association": {"boundary_id": boundary, "kind": "equipment", "equipment_reference": "EQ-1", "coordinate_system": "global"}});
        intent("boundary", "create", "Support", id, "create_support", "supports", "not_present", &canonical_json(&record))
    };
    let model = every_slot();
    let first = apply_operation(&model, &support("boundary:a:rigid", "boundary:a", "node:N-2", "UX"), Some(&claim(&model)));
    assert_eq!(first.validation.application_status, "applied_to_session_model", "{:?}", codes(&first));
    let model = first.applied_model.unwrap();
    let index = model["supports"].as_array().unwrap().len();
    let padded = apply_operation(&model, &support("boundary:a :rigid", "boundary:a ", "node:N-3", "UY"), Some(&claim(&model)));
    refused_for_padded_id(&padded, &format!("supports[{index}].boundary_association.boundary_id"));
    let clean = apply_operation(&model, &support("boundary:b:rigid", "boundary:b", "node:N-3", "UY"), Some(&claim(&model)));
    assert_eq!(clean.validation.application_status, "applied_to_session_model", "{:?}", codes(&clean));
}
