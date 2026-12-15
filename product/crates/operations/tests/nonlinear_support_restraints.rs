//! A one-way, gap, lift-off or friction support acts on its own `nonlinear.dof` through the
//! active-set loop; with no restraint and no stiffness the solve forms no linear row for it,
//! so `restraints: []` is its authored form (the reference system's `support:RS-LO1`). The
//! applier admits an actually empty list on create, on a direct restraint replacement and on
//! a configuration replacement for two kinds of support only: the variable spring hanger
//! (`variable_spring_hanger_restraints.rs`), and a support whose `nonlinear` member names its
//! behaviour exactly and a DOF exactly from the vocabulary the solve admits for it: `UX`..`RZ`
//! for one-way and lift-off, `UX`, `UY` or `UZ` for gap and friction. For the second the member
//! decides and the family is not read. A change that would write any other empty list is
//! refused on all three routes and nothing is written, so no operation leaves a support with
//! nothing.
//!
//! Two limits of that rule. The configuration replacement applies the empty-list check only
//! to a configuration that differs from the stored one: an unchanged resubmission skips that
//! check (its payload validation still runs) and leaves the document as it is. So an empty
//! list a document already carries outside the admission (before this rule the configuration
//! replacement did not refuse one) stays as stored, and a changed configuration is judged on
//! the list and the member it proposes: still empty outside the admission, it is refused;
//! given a restraint or an admitted member, it is accepted. An edit of another field of such
//! a record (its label, its node, its provenance) is not a configuration replacement and does
//! not look at the list. And the admission reads the
//! member's behaviour and DOF only: the rest of the member (its initial state, its contact
//! sense) is the rich validator's on create and on a configuration replacement, and the
//! solve's on a stored record, whose direct restraint replacement does not look at it.
//!
//! Which code answers depends on the route. Create and the restraint replacement judge the
//! list before they validate the `nonlinear` member, so an empty list with no member, or with
//! one outside the admission, is refused as `OP-RESTRAINT-SET-EMPTY` however the member is
//! malformed. The configuration replacement validates the
//! whole replacement first (`rich_authoring::validate_support_configuration`), so a `nonlinear`
//! member that is malformed as a payload (null, no DOF, a DOF or behaviour outside the
//! model's vocabulary) is refused there as `OP-RICH-PAYLOAD-INVALID`, which names what is
//! wrong with the member; a well-formed member outside the exact admission (an alias, a lower
//! case DOF, a rotational gap or friction) reaches the empty-list rule and is refused as
//! `OP-RESTRAINT-SET-EMPTY`. The table in `every_other_empty_list_keeps_its_refusal` asserts
//! each case's code on each route.
//!
//! A linear restraint on the nonlinear DOF is not the applier's to refuse: the solve's checks
//! refuse it as `SUPPORT_LINEAR_NONLINEAR_DOF_CONFLICT`, and that is asserted here unchanged.
//! The embedded agent's propose-operations description states the same admission; a test here
//! reads the rule it states against the engine's answers.
use open_pipe_stress_operation_applier::{apply_operation, canonical_json, model_checks, sha256_hex, validate_model_document, validate_operation, OperationOutcome};
use serde_json::{json, Value};

const REFERENCE_SYSTEM: &str = include_str!("../../../../fixtures/reference_system/reference_system.json");
const CATALOG: &str = include_str!("../../../../apps/desktop/src-tauri/resources/agent-capability-catalog.json");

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

/// One record of each family that has no nonlinear member and is not the variable spring
/// hanger, with an empty restraint list and otherwise valid (but for the snubber, which no
/// support operation creates): (family, record, the refusal's code on the configuration
/// replacement). A snubber is not a family the support configuration admits, so that route
/// answers for the payload; every other route and family answers for the list.
fn ordinary_families() -> Vec<(&'static str, Value, &'static str)> {
    let plain = |family: &str| json!({"id":"support:nl","label":"Ordinary","node":"node:n","family":family,"restraints":[],"provenance":"user"});
    let mut spring = plain("spring");
    spring["stiffness"] = json!({"dof":"UZ","value":q(5000.0,"N/m")});
    let mut spring_hanger = plain("spring_hanger");
    spring_hanger["hanger"] = json!({"hanger_type":"spring_hanger","source_reference":"user","stiffness":{"dof":"UZ","value":q(42000.0,"N/m")},
        "installed_load":q(460.0,"N"),"cold_load":q(430.0,"N"),"hot_load":q(390.0,"N"),"travel_range":q(0.045,"m")});
    let mut constant = plain("constant_effort_support");
    constant["hanger"] = json!({"hanger_type":"constant_effort_support","source_reference":"user","constant_load":q(2.0,"kN"),"travel_range":q(0.05,"m")});
    let mut omitted = plain("guide");
    omitted.as_object_mut().unwrap().remove("family");
    let mut null_family = plain("guide");
    null_family["family"] = Value::Null;
    const EMPTY: &str = "OP-RESTRAINT-SET-EMPTY";
    vec![
        ("anchor", plain("anchor"), EMPTY),
        ("guide", plain("guide"), EMPTY),
        ("line_stop", plain("line_stop"), EMPTY),
        ("vertical_support", plain("vertical_support"), EMPTY),
        ("spring", spring, EMPTY),
        ("spring_hanger", spring_hanger, EMPTY),
        ("constant_effort_support", constant, EMPTY),
        ("nonlinear with no member", plain("nonlinear"), EMPTY),
        ("no family", omitted, EMPTY),
        ("null family", null_family, EMPTY),
        ("snubber", plain("snubber"), "OP-RICH-PAYLOAD-INVALID"),
    ]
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

/// The member decides, not the family: the solve builds a nonlinear support from the record's
/// `nonlinear` member whatever family the record carries, and forms no linear row for it when
/// it has no restraint and no stiffness, so the admission does not read the family either.
#[test]
fn the_family_is_not_read() {
    let lift_off = json!({"behavior":"lift_off","dof":"UZ","initial_state":"active","contact_when":"positive_reaction"});
    for family in ["vertical_support", "guide", "anchor", "line_stop"] {
        let mut record = support(lift_off.clone(), json!([]));
        record["family"] = json!(family);
        let created = applied(&base(), &create(&record));
        assert_eq!(canonical_json(stored(&created, "support:nl")), canonical_json(&record), "{family}");
        assert!(support_findings(&created).is_empty(), "{family}: {:?}", support_findings(&created));
        // The restraint replacement empties it too; the configuration replacement is in
        // `a_linear_support_becomes_nonlinear_in_one_configuration_replacement`.
        let mut with_uy = record.clone();
        with_uy["restraints"] = json!(["UY"]);
        let emptied = applied(&with(&with_uy), &set_restraints("support:nl", "UY", ""));
        assert_eq!(canonical_json(stored(&emptied, "support:nl")), canonical_json(&record), "{family}: restraint replacement");
    }
}

/// One configuration replacement turns a linear support into a nonlinear one: it introduces
/// the member and removes the last linear restraint together. The stored support does not
/// admit an empty list; the proposed one does, and the proposed one is what is judged. The
/// reference system's rest RS-FR1V is specified as a one-way support of family `nonlinear`
/// and stored for now as a linear `vertical_support` on UZ.
#[test]
fn a_linear_support_becomes_nonlinear_in_one_configuration_replacement() {
    for (name, nonlinear) in behaviours() {
        let dof = nonlinear["dof"].as_str().unwrap().to_string();
        let linear = json!({"id":"support:nl","label":"Nonlinear","node":"node:n","family":"vertical_support","restraints":[dof],"provenance":"user"});
        let model = with(&linear);
        // To family `nonlinear`, and keeping the linear family.
        for family in ["nonlinear", "vertical_support"] {
            let mut next = support(nonlinear.clone(), json!([]));
            next["family"] = json!(family);
            let converted = applied(&model, &configure(&linear, &next));
            assert_eq!(canonical_json(stored(&converted, "support:nl")), canonical_json(&next), "{name}, {family}");
            assert!(support_findings(&converted).is_empty(), "{name}, {family}: {:?}", support_findings(&converted));
            // And back: the inverse replacement restores the linear support.
            assert_eq!(applied(&converted, &configure(&next, &linear)), model, "{name}, {family}");
        }
    }
    let model: Value = serde_json::from_str(REFERENCE_SYSTEM).unwrap();
    let rest = stored(&model, "support:RS-FR1V").clone();
    assert_eq!((rest["family"].clone(), rest["restraints"].clone()), (json!("vertical_support"), json!(["UZ"])), "the fixture's interim record");
    let mut one_way = rest.clone();
    one_way["family"] = json!("nonlinear");
    one_way["restraints"] = json!([]);
    one_way["nonlinear"] = json!({"behavior":"one_way","dof":"UZ","initial_state":"active","active_when":"positive_reaction"});
    let converted = applied(&model, &configure(&rest, &one_way));
    assert_eq!(canonical_json(stored(&converted, "support:RS-FR1V")), canonical_json(&one_way));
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
    const EMPTY: &str = "OP-RESTRAINT-SET-EMPTY";
    const PAYLOAD: &str = "OP-RICH-PAYLOAD-INVALID";
    // (case, nonlinear member, family, code on create, on the restraint replacement, on the
    // configuration replacement). Malformed members are a malformed payload on the
    // configuration route; well-formed members outside the exact admission reach the
    // empty-list rule there too. Every case is refused and writes nothing on every route.
    let cases: Vec<(&str, Value, &str, &str, &str, &str)> = vec![
        ("null member", Value::Null, "nonlinear", EMPTY, EMPTY, PAYLOAD),
        ("no DOF", variant("dof", None), "nonlinear", EMPTY, EMPTY, PAYLOAD),
        ("null DOF", variant("dof", Some(Value::Null)), "nonlinear", EMPTY, EMPTY, PAYLOAD),
        ("DOF TZ", variant("dof", Some(json!("TZ"))), "nonlinear", EMPTY, EMPTY, PAYLOAD),
        ("DOF UQ", variant("dof", Some(json!("UQ"))), "nonlinear", EMPTY, EMPTY, PAYLOAD),
        ("padded DOF", variant("dof", Some(json!(" UZ"))), "nonlinear", EMPTY, EMPTY, PAYLOAD),
        ("unknown behaviour", variant("behavior", Some(json!("bounce"))), "nonlinear", EMPTY, EMPTY, PAYLOAD),
        ("no behaviour", variant("behavior", None), "nonlinear", EMPTY, EMPTY, PAYLOAD),
        ("lower-case DOF", variant("dof", Some(json!("uz"))), "nonlinear", EMPTY, EMPTY, EMPTY),
        ("behaviour alias", variant("behavior", Some(json!("lift-off"))), "nonlinear", EMPTY, EMPTY, EMPTY),
        ("rotational gap", json!({"behavior":"gap","dof":"RX","initial_state":"inactive","closes_when":"positive_displacement","gap":q(5.0,"mm")}), "nonlinear", EMPTY, EMPTY, EMPTY),
        ("rotational friction", json!({"behavior":"friction","dof":"RY","initial_state":"sticking","friction_coefficient":q(0.3,"none"),"normal_reaction":q(1200.0,"N")}), "nonlinear", EMPTY, EMPTY, EMPTY),
        // A snubber is not a family the support configuration admits; its own document rule
        // answers on the restraint replacement.
        ("snubber with a valid member", lift_off.clone(), "snubber", PAYLOAD, "SNUBBER_MEMBER_CONFLICT", PAYLOAD),
    ];
    let valid = support(lift_off.clone(), json!(["UY"]));
    for (name, nonlinear, family, on_create, on_restraints, on_configuration) in cases {
        let mut empty = support(nonlinear, json!([]));
        empty["family"] = json!(family);
        let mut with_uy = empty.clone();
        with_uy["restraints"] = json!(["UY"]);
        for (route, model, intent, code) in [
            ("create", base(), create(&empty), on_create),
            ("restraint replacement", with(&with_uy), set_restraints("support:nl", "UY", ""), on_restraints),
            ("configuration replacement", with(&valid), configure(&valid, &empty), on_configuration),
        ] {
            let outcome = apply_operation(&model, &intent, Some(&claim(&model)));
            assert!(outcome.applied_model.is_none(), "{name}, {route}: no model is written");
            assert!(blocking(&outcome).iter().any(|c| c == code), "{name}, {route}: {code} not in {:?}", blocking(&outcome));
            refused(&model, &intent, code);
        }
    }
    // A list of blank tokens is not an actually empty list.
    refused(&base(), &create(&support(lift_off.clone(), json!([" "]))), EMPTY);
    refused(&with(&support(lift_off, json!(["UY"]))), &set_restraints("support:nl", "UY", " "), "OP-RESTRAINT-SET-EMPTY");

    // Every ordinary family keeps its refusal on all three routes: created empty, emptied by
    // the restraint replacement, and emptied by a configuration replacement from a guide.
    let guide = json!({"id":"support:nl","label":"Ordinary","node":"node:n","family":"guide","restraints":["UY"],"provenance":"user"});
    for (family, empty, on_configuration) in ordinary_families() {
        let mut with_uz = empty.clone();
        with_uz["restraints"] = json!(["UZ"]);
        // The record is valid but for its empty list: with one restraint (UZ, the axis of the
        // spring and hanger records) it is created and the solve's checks find nothing against
        // it. (A plain snubber is not creatable by an operation at all; its empty list is
        // still answered first on create and on the restraint replacement.)
        if family != "snubber" {
            let created = applied(&base(), &create(&with_uz));
            assert_eq!(stored(&created, "support:nl")["restraints"], json!(["UZ"]), "{family}");
            assert!(support_findings(&created).is_empty(), "{family}: {:?}", support_findings(&created));
        }
        for (route, model, intent, code) in [
            ("create", base(), create(&empty), EMPTY),
            ("restraint replacement", with(&with_uz), set_restraints("support:nl", "UZ", ""), EMPTY),
            ("configuration replacement", with(&guide), configure(&guide, &empty), on_configuration),
        ] {
            let outcome = apply_operation(&model, &intent, Some(&claim(&model)));
            assert!(outcome.applied_model.is_none(), "{family}, {route}: no model is written");
            assert!(blocking(&outcome).iter().any(|c| c == code), "{family}, {route}: {code} not in {:?}", blocking(&outcome));
            refused(&model, &intent, code);
        }
    }
    // A constant-effort support emptied in place, whose force axis is its restraint.
    let constant = json!({"id":"support:ce","label":"Constant effort","node":"node:n","family":"constant_effort_support","restraints":["UZ"],"provenance":"user",
        "hanger":{"hanger_type":"constant_effort_support","source_reference":"user","constant_load":q(2.0,"kN"),"travel_range":q(0.05,"m")}});
    let mut constant_empty = constant.clone();
    constant_empty["restraints"] = json!([]);
    refused(&with(&constant), &configure(&constant, &constant_empty), EMPTY);
}

/// The configuration replacement applies the empty-list check only to a configuration that
/// differs from the stored one. A document may already carry an empty list outside the
/// admission (the configuration replacement did not refuse one before this rule). Resubmitted
/// unchanged, it stays as stored. Changed and still empty outside the admission, it is
/// refused. Given a restraint, or an admitted member, it is accepted.
#[test]
fn an_unchanged_resubmission_of_a_stored_empty_list_is_a_no_op() {
    let lift_off = json!({"behavior":"lift_off","dof":"UZ","initial_state":"active","contact_when":"positive_reaction"});
    let mut alias = lift_off.clone();
    alias["behavior"] = json!("lift-off");
    for (name, record) in [
        ("guide", json!({"id":"support:nl","label":"Stop","node":"node:n","family":"guide","restraints":[],"provenance":"user"})),
        ("behaviour alias", support(alias, json!([]))),
        ("rotational gap", support(json!({"behavior":"gap","dof":"RX","initial_state":"inactive","closes_when":"positive_displacement","gap":q(5.0,"mm")}), json!([]))),
    ] {
        let model = with(&record);
        assert_eq!(applied(&model, &configure(&record, &record)), model, "{name}: unchanged");
        let mut changed = record.clone();
        changed["provenance"] = json!("user, revised");
        refused(&model, &configure(&record, &changed), "OP-RESTRAINT-SET-EMPTY");
        let mut restrained = record.clone();
        restrained["restraints"] = json!(["UY"]);
        assert_eq!(stored(&applied(&model, &configure(&record, &restrained)), "support:nl")["restraints"], json!(["UY"]), "{name}: given a restraint");
        let mut admitted = record.clone();
        admitted["nonlinear"] = lift_off.clone();
        assert_eq!(stored(&applied(&model, &configure(&record, &admitted)), "support:nl")["nonlinear"], lift_off, "{name}: given an admitted member");
    }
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

/// The propose-operations description the embedded agent reads states the empty-list rule.
/// This test reads the rule from the text and compares it with the engine's answer: for each
/// form the text names, on each of the six DOFs, on create and on the configuration
/// replacement, which are the agent's two routes to the list; and on create for each record of
/// `ordinary_families()`, which has no nonlinear member and is not a variable spring hanger,
/// so that the text's "only for" says it is refused. A description wider or narrower than the
/// engine in one of those cases fails here.
#[test]
fn the_agents_description_states_the_engines_rule() {
    let catalog: Value = serde_json::from_str(CATALOG).unwrap();
    let description = catalog["tools"].as_array().unwrap().iter()
        .find(|tool| tool["name"] == "swbpipe_propose_operations").unwrap()["description"].as_str().unwrap();
    let start = description.find("create/Support/create_support/supports").expect("the create_support entry");
    let clause = &description[start..];
    let clause = &clause[clause.find("restraints (").unwrap() + "restraints (".len()..];
    let clause = &clause[..clause.find("), family").expect("the restraints clause ends before family")];
    // The vocabulary the clause names, as the clause spells it.
    let dofs = |words: &str| -> Vec<&'static str> {
        match words {
            "UX..RZ" => vec!["UX", "UY", "UZ", "RX", "RY", "RZ"],
            "UX|UY|UZ" => vec!["UX", "UY", "UZ"],
            other => panic!("unread DOF set {other}"),
        }
    };
    assert!(clause.starts_with("at least one of UX..RZ, or [] only for "), "{clause}");
    let rest = &clause["at least one of UX..RZ, or [] only for ".len()..];
    let hanger_lead = "a variable_spring_hanger whose hanger stiffness dof is ";
    assert!(rest.starts_with(hanger_lead), "{rest}");
    let rest = &rest[hanger_lead.len()..];
    let (hanger_dofs, rest) = rest.split_once(", or for a nonlinear support whose behavior is ").expect("the nonlinear part");
    let mut stated: Vec<(String, Vec<&str>)> = vec![("variable_spring_hanger".into(), dofs(hanger_dofs))];
    for part in rest.split(", or ") {
        let (behaviours, set) = part.split_once(" with dof one of ").unwrap_or_else(|| panic!("unread part {part}"));
        for behaviour in behaviours.split(" or ") {
            stated.push((behaviour.to_string(), dofs(set)));
        }
    }
    let named: Vec<&str> = stated.iter().map(|(b, _)| b.as_str()).collect();
    assert_eq!(named, ["variable_spring_hanger", "one_way", "lift_off", "gap", "friction"], "{clause}");

    let guide = json!({"id":"support:nl","label":"Guide","node":"node:n","family":"guide","restraints":["UY"],"provenance":"user"});
    let record = |behaviour: &str, dof: &str| -> Value {
        let stiffness_unit = if dof.starts_with('U') { "N/m" } else { "N*m/rad" };
        match behaviour {
            "variable_spring_hanger" => json!({"id":"support:nl","label":"Hanger","node":"node:n","family":"variable_spring_hanger","restraints":[],"provenance":"user",
                "hanger":{"hanger_type":"variable_spring_hanger","source_reference":"user","stiffness":{"dof":dof,"value":q(42000.0,stiffness_unit)},
                    "installed_load":q(460.0,"N"),"cold_load":q(430.0,"N"),"hot_load":q(390.0,"N"),"travel_range":q(0.045,"m")}}),
            "one_way" => support(json!({"behavior":"one_way","dof":dof,"initial_state":"active","active_when":"positive_reaction"}), json!([])),
            "lift_off" => support(json!({"behavior":"lift_off","dof":dof,"initial_state":"active","contact_when":"positive_reaction"}), json!([])),
            "gap" => support(json!({"behavior":"gap","dof":dof,"initial_state":"inactive","closes_when":"positive_displacement","gap":q(5.0,"mm")}), json!([])),
            "friction" => support(json!({"behavior":"friction","dof":dof,"initial_state":"sticking","friction_coefficient":q(0.3,"none"),"normal_reaction":q(1200.0,"N")}), json!([])),
            other => panic!("{other}"),
        }
    };
    for (behaviour, admitted) in &stated {
        for dof in ["UX", "UY", "UZ", "RX", "RY", "RZ"] {
            let claim_admits = admitted.contains(&dof);
            let proposed = record(behaviour, dof);
            let stored_guide = with(&guide);
            // The agent's two routes to a support's restraint list: create, and the
            // configuration replacement (here from a guide).
            for (route, outcome) in [
                ("create", apply_operation(&base(), &create(&proposed), Some(&claim(&base())))),
                ("configuration replacement", apply_operation(&stored_guide, &configure(&guide, &proposed), Some(&claim(&stored_guide)))),
            ] {
                assert_eq!(outcome.applied_model.is_some(), claim_admits, "{behaviour} {dof}, {route}: the description says {claim_admits}; the engine {:?}", blocking(&outcome));
                if !claim_admits {
                    assert!(blocking(&outcome).iter().any(|c| c == "OP-RESTRAINT-SET-EMPTY"), "{behaviour} {dof}, {route}: {:?}", blocking(&outcome));
                }
            }
        }
    }
    // "only for": a record with no nonlinear member that is not a variable spring hanger is
    // refused with an empty list, whatever its family.
    for (family, record, _) in ordinary_families() {
        let outcome = apply_operation(&base(), &create(&record), Some(&claim(&base())));
        assert!(outcome.applied_model.is_none(), "{family}: the description says only the named forms; the engine wrote it");
        assert!(blocking(&outcome).iter().any(|c| c == "OP-RESTRAINT-SET-EMPTY"), "{family}: {:?}", blocking(&outcome));
    }
}
