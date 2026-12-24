//! Rule-pack format 0.5.0 at validation (W-17; DEL-06-01 Design
//! `rule-pack-0.5.0.md` §2.1, §2.5, §2.9 and §5 "Format").
//!
//! Every pack is the invented demonstration pack or an edit of it; category,
//! load case and mapping names are invented. No protected standards content.
//! Nothing here is a professional, certification, sealing, authentication, or
//! code-compliance claim.

use swbpipe_rules::rule_pack_document::{
    compute_rule_pack_checksum, plan_check_bases, validate_rule_pack_document, BasisRef, CaseChoice,
    RulePackDocumentValidation, RULE_PACK_DUPLICATE_ID, RULE_PACK_MAPPING_INCOMPLETE,
    RULE_PACK_PROVENANCE_INCOMPLETE, RULE_PACK_RECORD_INCOMPLETE, RULE_PACK_REFERENCE_UNRESOLVED,
    RULE_PACK_SCHEMA_VERSION, RULE_PACK_SCHEMA_VERSION_UNSUPPORTED, RULE_SOLVER_RESULT_REF_MISSING,
};
use serde_json::{json, Value};

fn demo() -> Value {
    serde_json::from_str(include_str!(
        "../../../../examples/rule_packs/invented_demo.yaml"
    ))
    .expect("demo pack is strict JSON")
}

/// Re-stamp the checksum so only the edit under test is a finding.
fn restamped(mut pack: Value) -> Value {
    let computed = compute_rule_pack_checksum(&pack).expect("checksum computes");
    pack["checksums"]["rule_pack_checksum"]["value"] = json!(computed.value);
    pack
}

fn validate(pack: &Value) -> RulePackDocumentValidation {
    validate_rule_pack_document(pack, false)
}

fn codes(outcome: &RulePackDocumentValidation) -> Vec<&str> {
    outcome
        .document_findings
        .iter()
        .map(|finding| finding.code.as_str())
        .collect()
}

/// The demo pack's record provenance (invented), for records a test adds.
fn provenance() -> Value {
    demo()["stress_categories"][0]["provenance"].clone()
}

fn category_ref(id: &str) -> Value {
    json!({"ref_id": id, "ref_type": "stress_category"})
}

fn load_case_ref(id: &str) -> Value {
    json!({"ref_id": id, "ref_type": "required_load_case"})
}

#[test]
fn the_demo_pack_is_current_and_validates_clean() {
    let outcome = validate(&demo());
    assert_eq!(RULE_PACK_SCHEMA_VERSION, "0.5.0");
    assert!(
        outcome.document_findings.is_empty(),
        "{:?}",
        outcome.document_findings
    );
    assert!(!outcome.has_blocking_findings);
    assert_eq!(outcome.checksum.match_status, "match");
}

#[test]
fn other_versions_are_refused_by_name_and_the_checksum_is_still_computed() {
    let edits: [(&str, fn(&mut Value)); 4] = [
        ("0.4.0", |pack| {
            pack["schema_version"] = json!("0.4.0");
            pack["metadata"]["schema_version"] = json!("0.4.0");
        }),
        ("absent", |pack| {
            pack.as_object_mut().unwrap().remove("schema_version");
        }),
        ("metadata absent", |pack| {
            pack["metadata"]
                .as_object_mut()
                .unwrap()
                .remove("schema_version");
        }),
        ("mismatched metadata", |pack| {
            pack["metadata"]["schema_version"] = json!("0.4.0");
        }),
    ];
    for (label, edit) in edits {
        let mut pack = demo();
        edit(&mut pack);
        let pack = restamped(pack);
        let outcome = validate(&pack);
        assert!(outcome.has_blocking_findings, "{label}");
        let refusal = outcome
            .document_findings
            .iter()
            .find(|finding| finding.code == RULE_PACK_SCHEMA_VERSION_UNSUPPORTED)
            .unwrap_or_else(|| panic!("{label}: {:?}", outcome.document_findings));
        assert!(refusal.blocking, "{label}");
        assert!(
            refusal.message.contains("'0.5.0'"),
            "{label}: {}",
            refusal.message
        );
        // A refused pack is never also a checksum mismatch.
        assert_eq!(outcome.checksum.match_status, "match", "{label}");
        assert!(outcome.checksum.computed.is_some(), "{label}");
        assert!(!codes(&outcome).contains(&"CHECKSUM_MISMATCH"), "{label}");
    }
    // The 0.4.0 refusal names the version found.
    let mut pack = demo();
    pack["schema_version"] = json!("0.4.0");
    pack["metadata"]["schema_version"] = json!("0.4.0");
    let outcome = validate(&restamped(pack));
    let message = &outcome.document_findings[0].message;
    assert!(message.contains("'0.4.0'"), "{message}");
}

/// Each §2.9 finding, reached by one edit of the valid demo pack.
#[test]
fn each_static_finding_is_reached() {
    type Edit = fn(&mut Value);
    let cases: Vec<(&str, Edit, &str)> = vec![
        (
            "mapping names an unknown category",
            |p| {
                p["load_case_mappings"][0]["category_ref"] = category_ref("no_such_category");
            },
            RULE_PACK_REFERENCE_UNRESOLVED,
        ),
        (
            "mapping names an unknown load case",
            |p| {
                p["load_case_mappings"][0]["required_load_case_refs"][1] =
                    load_case_ref("no_such_case");
            },
            RULE_PACK_REFERENCE_UNRESOLVED,
        ),
        (
            "check names an unknown category",
            |p| {
                p["check_definitions"][0]["category_ref"] = category_ref("no_such_category");
            },
            RULE_PACK_REFERENCE_UNRESOLVED,
        ),
        (
            "check names no category",
            |p| {
                p["check_definitions"][0]
                    .as_object_mut()
                    .unwrap()
                    .remove("category_ref");
            },
            RULE_PACK_REFERENCE_UNRESOLVED,
        ),
        (
            "duplicate required load case id",
            |p| {
                p["required_load_cases"][1]["required_load_case_id"] =
                    json!("demo_required_case_1");
            },
            RULE_PACK_DUPLICATE_ID,
        ),
        (
            "duplicate basis_ref",
            |p| {
                p["required_load_cases"][1]["basis_ref"]["ref_id"] = json!("load:L-100");
            },
            RULE_PACK_DUPLICATE_ID,
        ),
        (
            "two required load cases choose one category",
            |p| {
                for case in p["required_load_cases"].as_array_mut().unwrap() {
                    case.as_object_mut().unwrap().remove("basis_ref");
                    case["model_category"] = json!("Occasional");
                }
            },
            RULE_PACK_DUPLICATE_ID,
        ),
        (
            "a load case and a category in one required load case",
            |p| {
                p["required_load_cases"][0]["model_category"] = json!("Occasional");
            },
            RULE_PACK_REFERENCE_UNRESOLVED,
        ),
        (
            "an empty category",
            |p| {
                let case = p["required_load_cases"][0].as_object_mut().unwrap();
                case.remove("basis_ref");
                case.insert("model_category".into(), json!(" "));
            },
            RULE_PACK_REFERENCE_UNRESOLVED,
        ),
        (
            "a selector of every pipe that also names one record",
            |p| {
                p["required_inputs"][0]["solver_result_ref"]["record_kind"] = json!("pipe");
            },
            RULE_SOLVER_RESULT_REF_MISSING,
        ),
        (
            "stations without a kind of record",
            |p| {
                p["required_inputs"][0]["solver_result_ref"]["locations"] = json!(["end_i"]);
            },
            RULE_SOLVER_RESULT_REF_MISSING,
        ),
        (
            "a station named twice",
            |p| {
                p["required_inputs"][0]["solver_result_ref"] =
                    json!({"result_kind": "invented", "record_kind": "pipe", "locations": ["i", "i"]});
            },
            RULE_SOLVER_RESULT_REF_MISSING,
        ),
        (
            "duplicate category id",
            |p| {
                let copy = p["stress_categories"][0].clone();
                p["stress_categories"].as_array_mut().unwrap().push(copy);
            },
            RULE_PACK_DUPLICATE_ID,
        ),
        (
            "same load case twice in one mapping",
            |p| {
                p["load_case_mappings"][0]["required_load_case_refs"][1] =
                    load_case_ref("demo_required_case_1");
            },
            RULE_PACK_DUPLICATE_ID,
        ),
        (
            "category with no mapping",
            |p| {
                p["stress_categories"].as_array_mut().unwrap().push(json!({
                    "category_id": "demo_category_b", "name": "Invented category B",
                    "provenance": provenance()
                }));
                let mut check = p["check_definitions"][0].clone();
                check["check_id"] = json!("demo_second_check");
                check["category_ref"] = category_ref("demo_category_b");
                p["check_definitions"].as_array_mut().unwrap().push(check);
            },
            RULE_PACK_MAPPING_INCOMPLETE,
        ),
        (
            "category with two mappings",
            |p| {
                let mut copy = p["load_case_mappings"][0].clone();
                copy["mapping_id"] = json!("demo_mapping_copy");
                p["load_case_mappings"].as_array_mut().unwrap().push(copy);
            },
            RULE_PACK_MAPPING_INCOMPLETE,
        ),
        (
            "required load case in no mapping",
            |p| {
                p["load_case_mappings"][0]["required_load_case_refs"]
                    .as_array_mut()
                    .unwrap()
                    .pop();
            },
            RULE_PACK_MAPPING_INCOMPLETE,
        ),
        (
            "no required load cases",
            |p| {
                p["required_load_cases"] = json!([]);
                p["load_case_mappings"][0]["required_load_case_refs"] = json!([]);
            },
            RULE_PACK_MAPPING_INCOMPLETE,
        ),
        (
            "solver input without a selector",
            |p| {
                p["required_inputs"][0]
                    .as_object_mut()
                    .unwrap()
                    .remove("solver_result_ref");
            },
            RULE_SOLVER_RESULT_REF_MISSING,
        ),
        (
            "solver input with a 0.4.0 result_id selector",
            |p| {
                p["required_inputs"][0]["solver_result_ref"] =
                    json!({"result_id": "result:stress:demo"});
            },
            RULE_SOLVER_RESULT_REF_MISSING,
        ),
        (
            "selector carrying result_id beside the new members",
            |p| {
                p["required_inputs"][0]["solver_result_ref"]["result_id"] =
                    json!("result:stress:demo");
            },
            RULE_SOLVER_RESULT_REF_MISSING,
        ),
        (
            "selector with an unknown section basis",
            |p| {
                p["required_inputs"][0]["solver_result_ref"]["section_basis"] =
                    json!("invented_section");
            },
            RULE_SOLVER_RESULT_REF_MISSING,
        ),
    ];
    for (label, edit, expected) in cases {
        let mut pack = demo();
        edit(&mut pack);
        let outcome = validate(&restamped(pack));
        assert!(outcome.has_blocking_findings, "{label}");
        assert!(
            codes(&outcome).contains(&expected),
            "{label}: expected {expected}, got {:?}",
            outcome.document_findings
        );
        assert!(
            !codes(&outcome).contains(&RULE_PACK_SCHEMA_VERSION_UNSUPPORTED),
            "{label}"
        );
    }
}

/// Design §2.9 (review round 2, finding 5): a required load case mapped only
/// to a category no check names is refused, so a missing load case cannot
/// escape the aggregate.
#[test]
fn a_required_load_case_no_check_reaches_is_refused() {
    let mut pack = demo();
    pack["required_load_cases"]
        .as_array_mut()
        .unwrap()
        .push(json!({
            "required_load_case_id": "demo_required_case_3",
            "name": "Invented required load case 3",
            "basis_ref": {"ref_type": "combination", "ref_id": "combination:C-OPER-ALT"},
            "provenance": provenance()
        }));
    pack["stress_categories"]
        .as_array_mut()
        .unwrap()
        .push(json!({
            "category_id": "demo_category_unused", "name": "Invented category with no checks",
            "provenance": provenance()
        }));
    pack["load_case_mappings"]
        .as_array_mut()
        .unwrap()
        .push(json!({
            "mapping_id": "demo_mapping_unused",
            "category_ref": category_ref("demo_category_unused"),
            "required_load_case_refs": [load_case_ref("demo_required_case_3")]
        }));
    let outcome = validate(&restamped(pack.clone()));
    let unreached: Vec<_> = outcome
        .document_findings
        .iter()
        .filter(|finding| finding.code == RULE_PACK_MAPPING_INCOMPLETE)
        .collect();
    assert_eq!(unreached.len(), 1, "{:?}", outcome.document_findings);
    assert_eq!(unreached[0].subject, "demo_required_case_3");
    assert!(unreached[0].message.contains("reached by no check"));

    // The same load case also mapped by the checked category is reached: a
    // load case may feed more than one category.
    pack["load_case_mappings"][0]["required_load_case_refs"]
        .as_array_mut()
        .unwrap()
        .push(load_case_ref("demo_required_case_3"));
    let outcome = validate(&restamped(pack));
    assert!(
        outcome.document_findings.is_empty(),
        "{:?}",
        outcome.document_findings
    );
}

#[test]
fn a_load_case_shared_by_two_categories_validates_and_plans_in_mapping_order() {
    let mut pack = demo();
    pack["stress_categories"]
        .as_array_mut()
        .unwrap()
        .push(json!({
            "category_id": "demo_category_b", "name": "Invented category B",
            "provenance": provenance()
        }));
    pack["load_case_mappings"]
        .as_array_mut()
        .unwrap()
        .push(json!({
            "mapping_id": "demo_mapping_b",
            "category_ref": category_ref("demo_category_b"),
            "required_load_case_refs": [load_case_ref("demo_required_case_2")]
        }));
    let mut check = pack["check_definitions"][0].clone();
    check["check_id"] = json!("demo_second_check");
    check["category_ref"] = category_ref("demo_category_b");
    pack["check_definitions"]
        .as_array_mut()
        .unwrap()
        .push(check);
    let outcome = validate(&restamped(pack.clone()));
    assert!(
        outcome.document_findings.is_empty(),
        "{:?}",
        outcome.document_findings
    );

    let plans = plan_check_bases(&pack);
    assert_eq!(plans.len(), 2);
    assert_eq!(plans[0].check_id, "demo_training_check");
    assert_eq!(plans[0].category_ref, "demo_category_a");
    let first: Vec<CaseChoice> = plans[0]
        .bases
        .as_ref()
        .unwrap()
        .iter()
        .map(|basis| basis.chooses.clone())
        .collect();
    assert_eq!(
        first,
        vec![
            CaseChoice::Named(BasisRef::new("load_case", "load:L-100")),
            CaseChoice::Named(BasisRef::new("load_case", "load:L-200"))
        ]
    );
    let second = plans[1].bases.as_ref().unwrap();
    assert_eq!(second.len(), 1);
    assert_eq!(second[0].required_load_case_id, "demo_required_case_2");
}

#[test]
fn a_structural_defect_gives_the_check_no_basis_list() {
    let mut pack = demo();
    pack["check_definitions"][0]["category_ref"] = category_ref("no_such_category");
    let plans = plan_check_bases(&pack);
    assert!(plans[0].bases.is_err());
    let mut pack = demo();
    pack["load_case_mappings"][0]["required_load_case_refs"][1] =
        load_case_ref("demo_required_case_1");
    assert!(plan_check_bases(&pack)[0].bases.is_err());
}

/// PR #1629 review r1 finding 2: the required members of the new records
/// (`RequiredLoadCase`, `StressCategory`, `LoadCaseMapping` and
/// `ProvenanceRecord` of the schema) are validated as blocking findings, so a
/// pack missing one (with its checksum re-stamped) never validates. The
/// desktop run command refuses such a pack with no outcome
/// (`run_rule_checks_command_refuses_a_pack_whose_new_records_lack_required_members`).
#[test]
fn each_required_member_of_the_new_records_is_a_blocking_finding() {
    // The demo pack with one member removed (a JSON pointer).
    let removed = |pointer: &str| {
        let mut pack = demo();
        let (parent, member) = pointer.rsplit_once('/').unwrap();
        pack.pointer_mut(parent)
            .and_then(Value::as_object_mut)
            .and_then(|object| object.remove(member))
            .unwrap_or_else(|| panic!("{pointer} is in the demo pack"));
        pack
    };
    let edited = |edit: fn(&mut Value)| {
        let mut pack = demo();
        edit(&mut pack);
        pack
    };
    let mut cases: Vec<(String, Value, &str, String)> = Vec::new();
    for (record, index) in [("required_load_cases", 1), ("stress_categories", 0)] {
        for member in ["name", "provenance"] {
            cases.push((
                format!("{record}[{index}] without {member}"),
                removed(&format!("/{record}/{index}/{member}")),
                RULE_PACK_RECORD_INCOMPLETE,
                format!("{record}[{index}].{member}"),
            ));
        }
        for member in [
            "source_name",
            "source_type",
            "source_location",
            "source_license",
            "contributor",
            "contributor_certification",
            "redistribution_status",
            "protected_content_review",
            "review_status",
        ] {
            cases.push((
                format!("{record}[{index}] provenance without {member}"),
                removed(&format!("/{record}/{index}/provenance/{member}")),
                RULE_PACK_PROVENANCE_INCOMPLETE,
                format!("{record}[{index}].provenance.{member}"),
            ));
        }
    }
    let mut push = |label: &str, pack: Value, code: &'static str, subject: &str| {
        cases.push((label.to_string(), pack, code, subject.to_string()));
    };
    push(
        "empty name",
        edited(|p| p["stress_categories"][0]["name"] = json!("")),
        RULE_PACK_RECORD_INCOMPLETE,
        "stress_categories[0].name",
    );
    push(
        "non-string name",
        edited(|p| p["required_load_cases"][0]["name"] = json!(7)),
        RULE_PACK_RECORD_INCOMPLETE,
        "required_load_cases[0].name",
    );
    push(
        "non-string description",
        edited(|p| p["required_load_cases"][0]["description"] = json!(["text"])),
        RULE_PACK_RECORD_INCOMPLETE,
        "required_load_cases[0].description",
    );
    push(
        "provenance not an object",
        edited(|p| p["stress_categories"][0]["provenance"] = json!("invented")),
        RULE_PACK_RECORD_INCOMPLETE,
        "stress_categories[0].provenance",
    );
    push(
        "empty provenance text",
        edited(|p| p["stress_categories"][0]["provenance"]["contributor"] = json!("")),
        RULE_PACK_PROVENANCE_INCOMPLETE,
        "stress_categories[0].provenance.contributor",
    );
    push(
        "provenance review status outside the vocabulary",
        edited(|p| p["required_load_cases"][0]["provenance"]["review_status"] = json!("approved")),
        RULE_PACK_PROVENANCE_INCOMPLETE,
        "required_load_cases[0].provenance.review_status",
    );
    // The mapping's required members, reported by the existing codes.
    push(
        "mapping without mapping_id",
        removed("/load_case_mappings/0/mapping_id"),
        RULE_PACK_REFERENCE_UNRESOLVED,
        "load_case_mappings[0]",
    );
    push(
        "mapping without category_ref",
        removed("/load_case_mappings/0/category_ref"),
        RULE_PACK_REFERENCE_UNRESOLVED,
        "load_case_mappings[0].category_ref",
    );
    push(
        "mapping without required_load_case_refs",
        removed("/load_case_mappings/0/required_load_case_refs"),
        RULE_PACK_MAPPING_INCOMPLETE,
        "load_case_mappings[0].required_load_case_refs",
    );
    assert_eq!(cases.len(), 2 * (2 + 9) + 9);
    for (label, pack, code, subject) in cases {
        let outcome = validate(&restamped(pack));
        assert_eq!(outcome.checksum.match_status, "match", "{label}");
        assert!(outcome.has_blocking_findings, "{label}");
        assert!(
            outcome
                .document_findings
                .iter()
                .any(|finding| finding.code == code
                    && finding.subject == subject
                    && finding.blocking),
            "{label}: expected {code} on {subject}, got {:?}",
            outcome.document_findings
        );
    }
}
