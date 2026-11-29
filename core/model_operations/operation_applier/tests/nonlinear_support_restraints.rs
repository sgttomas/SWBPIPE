//! A one-way, gap, lift-off or friction support acts on its own `nonlinear.dof` through the
//! active-set loop; with no restraint and no stiffness the solve forms no linear row for it,
//! so `restraints: []` is its authored form (the reference system's `support:RS-LO1`). The
//! applier admits an actually empty list on create, on a direct restraint replacement and on
//! a configuration replacement only when the support's `nonlinear` member names its
//! behaviour exactly and a DOF exactly from the vocabulary the solve admits for it: `UX`..`RZ`
//! for one-way and lift-off, `UX`, `UY` or `UZ` for gap and friction. Every other empty list
//! keeps `OP-RESTRAINT-SET-EMPTY`, on all three routes, so a support is never left with nothing.
//! A linear restraint on the nonlinear DOF is not the applier's to refuse: the solve's checks
//! refuse it as `SUPPORT_LINEAR_NONLINEAR_DOF_CONFLICT`, and that is asserted here unchanged.
use open_pipe_stress_operation_applier::{apply_operation, canonical_json, model_checks, sha256_hex, validate_model_document, validate_operation, OperationOutcome};
use serde_json::{json, Value};

const REFERENCE_SYSTEM: &str = include_str!("../../../../fixtures/reference_system/reference_system.json");

fn q(value: f64, unit: &str) -> Value {
    json!({"value": value, "unit": unit})
}

/// The nonlinear support's node, and a second node with a plain vertical support on it, the
/// source a derived friction normal reads (on its own node, so that it shares no DOF with the
/// supports under test).
fn base() -> Value {
    json!({"schema_version":"0.9.0","document_kind":"openpipestress.product_preview.model","project":{"id":"project:nls","units":{"length":"m","force":"N","angle":"rad","pressure":"Pa","temperature":"K"}},
        "data_boundary":{"public_examples_policy":"invented_or_cleared_data_only","protected_source_policy":"no_bundled_protected_owner_or_standards_data","private_data_policy":"no_private_project_data","professional_boundary":"technical_preview_requires_human_engineering_review"},
        "analysis_status":{"mechanics":"ready_for_preview_diagnostics","rule_check":"not_performed_user_rule_inputs_missing","professional_acceptance":"not_provided"},"diagnostics":[],
        "nodes":[{"id":"node:n","label":"Node","position":{"x":0,"y":0,"z":0},"provenance":"user"},{"id":"node:m","label":"Rest node","position":{"x":1,"y":0,"z":0},"provenance":"user"}],
        "supports":[{"id":"support:v","label":"Rest","node":"node:m","family":"vertical_support","restraints":["UZ"],"provenance":"user"}],
        "materials":[],"sections":[],"pipe_segments":[],"components":[],"load_cases":[],"combinations":[]})
}

/// The four behaviours, each in the form the solve reads: (name, nonlinear member).
fn behaviours() -> Vec<(&'static str, Value)> {
    vec![
        ("one_way", json!({"behavior":"one_way","dof":"UZ","initial_state":"active","active_when":"positive_reaction"})),
        ("gap", json!({"behavior":"gap","dof":"UX","initial_state":"inactive","closes_when":"positive_displacement","gap":q(5.0,"mm")})),
        ("lift_off", json!({"behavior":"lift_off","dof":"UZ","initial_state":"active","contact_when":"positive_reaction"})),
        ("friction from a source", json!({"behavior":"friction","dof":"UX","initial_state":"sticking","friction_coefficient":q(0.3,"none"),
            "normal_reaction_source":{"support_ref":"support:v","dof":"UZ"}})),
        ("friction with an entered normal", json!({"behavior":"friction","dof":"UY","initial_state":"sticking","friction_coefficient":q(0.3,"none"),
            "normal_reaction":q(1200.0,"N")})),
    ]
}

fn support(nonlinear: Value, restraints: Value) -> Value {
    json!({"id":"support:nl","label":"Nonlinear","node":"node:n","family":"nonlinear","restraints":restraints,"nonlinear":nonlinear,"provenance":"user"})
}

fn with(record: &Value) -> Value {
    let mut model = base();
    model["supports"].as_array_mut().unwrap().push(record.clone());
    model
}

fn claim(model: &Value) -> Value {
    json!({"algorithm":"sha256","canonicalization":"rfc8785_jcs","payload_scope":"model_payload","value":format!("sha256:{}",sha256_hex(&canonical_json(model)))})
}

fn op(kind: &str, change_kind: &str, target: &str, path: &str, before: &str, after: &str) -> Value {
    json!({"operation_id":format!("operation:{change_kind}:{path}"),"operation_kind":kind,"operation_status":"proposed","author_type":"user",
        "target":{"object_type":"Support","ref":target},
        "change":{"change_id":format!("change:{change_kind}:{path}"),"change_kind":change_kind,"field_label":"Support","field_path":path,"before":before,"after":after,"unit":"none","dimension":"dimensionless","source_note":"Explicit fixture"},
        "validation":{"schema_validation":"not_run","constraint_validation":"not_run","unit_validation":"not_run","diff_preview_status":"not_generated","application_status":"not_applied"},
        "audit_boundary":{"mutation_route":"structured_operations_only","direct_model_mutation_allowed":false,"requires_user_acceptance":true,"mutates_accepted_model_state":false},
        "professional_boundary":{"human_review_required":true,"software_makes_compliance_claim":false,"software_makes_certification_claim":false,"software_makes_sealing_claim":false,"software_makes_approval_claim":false,"software_makes_authentication_claim":false},
        "rationale":"Explicit fixture"})
}

fn create(record: &Value) -> Value {
    op("create", "create_support", record["id"].as_str().unwrap(), "supports", "not_present", &record.to_string())
}

fn set_restraints(id: &str, before: &str, after: &str) -> Value {
    op("modify", "update_support", id, "restraints", before, after)
}

const CONFIG: [&str; 6] = ["family", "restraints", "stiffness", "hanger", "nonlinear", "provenance"];

fn projection(s: &Value) -> Value {
    Value::Object(CONFIG.into_iter().filter_map(|k| s.get(k).map(|v| (k.into(), v.clone()))).collect())
}

/// The support form's configuration replacement from `current` to `next`.
fn configure(current: &Value, next: &Value) -> Value {
    op("modify", "update_support", current["id"].as_str().unwrap(), "configuration", &canonical_json(&projection(current)), &projection(next).to_string())
}

fn delete(record: &Value) -> Value {
    op("delete", "delete_support", record["id"].as_str().unwrap(), "supports", record["label"].as_str().unwrap(), "not_present")
}

fn blocking(outcome: &OperationOutcome) -> Vec<String> {
    outcome.diagnostics.iter().filter(|d| d.severity == "blocking").map(|d| d.code.clone()).collect()
}

/// Validate, then apply: no blocking finding, the same diff preview, no document from
/// validation, and the input never changes.
fn applied(model: &Value, intent: &Value) -> Value {
    let original = model.clone();
    let preview = validate_operation(model, intent, Some(&claim(model)));
    let outcome = apply_operation(model, intent, Some(&claim(model)));
    assert!(preview.applied_model.is_none());
    assert!(blocking(&preview).is_empty(), "preview: {:?}", preview.diagnostics);
    assert_eq!(serde_json::to_value(&preview.diff_preview).unwrap(), serde_json::to_value(&outcome.diff_preview).unwrap());
    assert_eq!(*model, original, "the input is never mutated");
    outcome.applied_model.unwrap_or_else(|| panic!("not applied: {:?}", outcome.diagnostics))
}

fn refused(model: &Value, intent: &Value, code: &str) {
    let original = model.clone();
    for outcome in [validate_operation(model, intent, Some(&claim(model))), apply_operation(model, intent, Some(&claim(model)))] {
        assert!(outcome.applied_model.is_none(), "{code}: applied unexpectedly");
        assert!(blocking(&outcome).iter().any(|found| found == code), "{code} not in {:?}", outcome.diagnostics);
    }
    assert_eq!(*model, original);
}

fn stored<'a>(model: &'a Value, id: &str) -> &'a Value {
    model["supports"].as_array().unwrap().iter().find(|s| s["id"] == id).unwrap()
}

/// The solve's blocking support findings on a model (its other findings, such as a missing
/// pipe on these one-node models, are not this test's).
fn support_findings(model: &Value) -> Vec<String> {
    let checks = model_checks(model);
    assert_eq!(checks["checked"], json!(true), "{checks}");
    checks["diagnostics"].as_array().unwrap().iter()
        .filter(|d| d["severity"] == "blocking")
        .filter_map(|d| d["code"].as_str())
        .filter(|code| code.starts_with("SUPPORT_") || code.starts_with("NONLINEAR_"))
        .map(str::to_string)
        .collect()
}

#[test]
fn each_behaviour_is_created_with_an_actually_empty_list() {
    for (name, nonlinear) in behaviours() {
        let record = support(nonlinear, json!([]));
        let created = applied(&base(), &create(&record));
        assert_eq!(canonical_json(stored(&created, "support:nl")), canonical_json(&record), "{name}: stored as authored");
        assert!(support_findings(&created).is_empty(), "{name}: {:?}", support_findings(&created));
        assert!(!validate_model_document(&created).iter().any(|d| d.is_blocking()), "{name}");
        // Undo by the inverse delete and redo by the same create.
        let undone = applied(&created, &delete(&record));
        assert_eq!(undone, base(), "{name}");
        assert_eq!(canonical_json(&applied(&undone, &create(&record))), canonical_json(&created), "{name}");
    }
}

#[test]
fn each_behaviour_is_emptied_by_a_restraint_or_configuration_replacement() {
    for (name, nonlinear) in behaviours() {
        // A disjoint linear restraint beside the nonlinear DOF: UY for the UZ and UX
        // behaviours, RX for the friction support acting on UY.
        let disjoint = if nonlinear["dof"] == "UY" { "RX" } else { "UY" };
        let with_restraint = support(nonlinear.clone(), json!([disjoint]));
        let model = with(&with_restraint);
        let empty = support(nonlinear, json!([]));

        let emptied = applied(&model, &set_restraints("support:nl", disjoint, ""));
        assert_eq!(canonical_json(stored(&emptied, "support:nl")), canonical_json(&empty), "{name}: restraint replacement");
        assert_eq!(applied(&emptied, &set_restraints("support:nl", "", disjoint)), model, "{name}: the inverse restores it");

        let configured = applied(&model, &configure(&with_restraint, &empty));
        assert_eq!(canonical_json(stored(&configured, "support:nl")), canonical_json(&empty), "{name}: configuration replacement");
        assert_eq!(canonical_json(&configured), canonical_json(&emptied), "{name}: both routes write the same record");

        // An unrelated configuration edit keeps the empty list.
        let mut relabelled = empty.clone();
        relabelled["provenance"] = json!("user, revised");
        assert_eq!(stored(&applied(&emptied, &configure(&empty, &relabelled)), "support:nl")["restraints"], json!([]), "{name}");

        // Removing the nonlinear member from the empty-list support would leave nothing.
        let mut bare = empty.clone();
        bare.as_object_mut().unwrap().remove("nonlinear");
        refused(&emptied, &configure(&empty, &bare), "OP-RESTRAINT-SET-EMPTY");
        // With a restraint entered in the same replacement it is an ordinary support again.
        let mut linear = bare.clone();
        linear["restraints"] = json!([disjoint]);
        linear["family"] = json!("guide");
        assert_eq!(stored(&applied(&emptied, &configure(&empty, &linear)), "support:nl")["restraints"], json!([disjoint]), "{name}");
    }
}

#[test]
fn the_rotational_vocabulary_follows_the_behaviour() {
    // One-way and lift-off may act on a rotation; the solve refuses a rotational gap or
    // friction support, so those keep the empty-list refusal.
    for nonlinear in [
        json!({"behavior":"one_way","dof":"RX","initial_state":"active","active_when":"positive_reaction"}),
        json!({"behavior":"lift_off","dof":"RZ","initial_state":"active","contact_when":"negative_reaction"}),
    ] {
        let record = support(nonlinear, json!([]));
        assert_eq!(canonical_json(stored(&applied(&base(), &create(&record)), "support:nl")), canonical_json(&record));
    }
    for nonlinear in [
        json!({"behavior":"gap","dof":"RX","initial_state":"inactive","closes_when":"positive_displacement","gap":q(5.0,"mm")}),
        json!({"behavior":"friction","dof":"RY","initial_state":"sticking","friction_coefficient":q(0.3,"none"),"normal_reaction":q(1200.0,"N")}),
    ] {
        refused(&base(), &create(&support(nonlinear.clone(), json!([]))), "OP-RESTRAINT-SET-EMPTY");
        refused(&with(&support(nonlinear, json!(["UY"]))), &set_restraints("support:nl", "UY", ""), "OP-RESTRAINT-SET-EMPTY");
    }
}

#[test]
fn every_other_empty_list_keeps_its_refusal() {
    let lift_off = json!({"behavior":"lift_off","dof":"UZ","initial_state":"active","contact_when":"positive_reaction"});
    let variant = |key: &str, value: Option<Value>| {
        let mut n = lift_off.clone();
        match value {
            Some(v) => n[key] = v,
            None => {
                n.as_object_mut().unwrap().remove(key);
            }
        }
        n
    };
    // No DOF, a DOF not exactly canonical, an unknown DOF or behaviour, a behaviour alias
    // the solve reads but the exact rule does not, and a null member: refused by the
    // empty-list code itself, on create and on a direct replacement.
    for nonlinear in [
        variant("dof", None),
        variant("dof", Some(json!("uz"))),
        variant("dof", Some(json!(" UZ"))),
        variant("dof", Some(json!("UQ"))),
        variant("dof", Some(Value::Null)),
        variant("behavior", Some(json!("lift-off"))),
        variant("behavior", Some(json!("bounce"))),
        variant("behavior", None),
        Value::Null,
    ] {
        refused(&base(), &create(&support(nonlinear.clone(), json!([]))), "OP-RESTRAINT-SET-EMPTY");
        if nonlinear.is_null() {
            continue;
        }
        let model = with(&support(nonlinear.clone(), json!(["UY"])));
        let outcome = apply_operation(&model, &set_restraints("support:nl", "UY", ""), Some(&claim(&model)));
        assert!(outcome.applied_model.is_none(), "{nonlinear}");
        assert!(blocking(&outcome).iter().any(|c| c == "OP-RESTRAINT-SET-EMPTY"), "{nonlinear}: {:?}", outcome.diagnostics);
    }
    // A list of blank tokens is not an actually empty list.
    refused(&base(), &create(&support(lift_off.clone(), json!([" "]))), "OP-RESTRAINT-SET-EMPTY");
    refused(&with(&support(lift_off, json!(["UY"]))), &set_restraints("support:nl", "UY", " "), "OP-RESTRAINT-SET-EMPTY");

    // An ordinary support keeps its refusal on all three routes.
    let plain = json!({"id":"support:p","label":"Stop","node":"node:n","family":"guide","restraints":[],"provenance":"user"});
    refused(&base(), &create(&plain), "OP-RESTRAINT-SET-EMPTY");
    let mut guide = plain.clone();
    guide["restraints"] = json!(["UY"]);
    refused(&with(&guide), &set_restraints("support:p", "UY", ""), "OP-RESTRAINT-SET-EMPTY");
    refused(&with(&guide), &configure(&guide, &plain), "OP-RESTRAINT-SET-EMPTY");
    // So does a constant-effort support, whose force axis is its restraint.
    let constant = json!({"id":"support:ce","label":"Constant effort","node":"node:n","family":"constant_effort_support","restraints":["UZ"],"provenance":"user",
        "hanger":{"hanger_type":"constant_effort_support","source_reference":"user","constant_load":q(2.0,"kN"),"travel_range":q(0.05,"m")}});
    let mut constant_empty = constant.clone();
    constant_empty["restraints"] = json!([]);
    refused(&with(&constant), &configure(&constant, &constant_empty), "OP-RESTRAINT-SET-EMPTY");
}

/// The overlap of a linear restraint with the nonlinear DOF is the solve's to refuse, by its
/// existing code; the operation writes the record, as it did before this admission, and the
/// empty list cannot create a same-record overlap.
#[test]
fn a_linear_restraint_on_the_nonlinear_dof_is_the_solves_refusal() {
    for (name, nonlinear) in behaviours() {
        let dof = nonlinear["dof"].as_str().unwrap().to_string();
        let overlap = applied(&base(), &create(&support(nonlinear.clone(), json!([dof]))));
        assert!(support_findings(&overlap).iter().any(|c| c == "SUPPORT_LINEAR_NONLINEAR_DOF_CONFLICT"), "{name}: {:?}", support_findings(&overlap));
        let empty = applied(&base(), &create(&support(nonlinear, json!([]))));
        assert!(!support_findings(&empty).iter().any(|c| c == "SUPPORT_LINEAR_NONLINEAR_DOF_CONFLICT"), "{name}");
    }
    // Another record's rigid restraint on the same node and DOF is the same refusal.
    let lift_off = json!({"behavior":"lift_off","dof":"UZ","initial_state":"active","contact_when":"positive_reaction"});
    let mut at_rest_node = support(lift_off, json!([]));
    at_rest_node["node"] = json!("node:m");
    let beside = applied(&base(), &create(&at_rest_node));
    assert!(support_findings(&beside).iter().any(|c| c == "SUPPORT_LINEAR_NONLINEAR_DOF_CONFLICT"));
}

#[test]
fn the_reference_systems_rs_lo1_is_authored_as_stored() {
    let model: Value = serde_json::from_str(REFERENCE_SYSTEM).unwrap();
    let supports = model["supports"].as_array().unwrap();
    let index = supports.iter().position(|s| s["id"] == "support:RS-LO1").unwrap();
    let record = supports[index].clone();
    assert_eq!(record["restraints"], json!([]));
    let mut without = model.clone();
    without["supports"].as_array_mut().unwrap().remove(index);
    let created = applied(&without, &create(&record));
    assert_eq!(canonical_json(stored(&created, "support:RS-LO1")), canonical_json(&record), "the fixture's record, canonical JSON equal");
    // Re-inserted at its place, the document is the fixture's.
    let mut placed = created.clone();
    let list = placed["supports"].as_array_mut().unwrap();
    let at = list.iter().position(|s| s["id"] == "support:RS-LO1").unwrap();
    let entered = list.remove(at);
    list.insert(index, entered);
    assert_eq!(canonical_json(&placed), canonical_json(&model));
}
