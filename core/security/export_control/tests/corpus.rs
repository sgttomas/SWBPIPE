//! DEL-12-02 AC-002 to AC-005 and AC-011, the shared invented corpus
//! (`fixtures/redaction_export_controls/cases.json`):
//!
//! - every case's decision is the one the corpus writes from the scope's rules;
//! - every corpus item, in every context with and without the wrapper's local-private intent and
//!   in the user-released context with and without the wrapper's release intent, is decided as
//!   the TypeScript decides it, through the item classifier, the generic route and the
//!   user-release projector;
//! - every statement case (each blocking statement at each position, each non-statement, the
//!   named cases and the raw cases) gives, in every setting, the statement decisions and the
//!   whole decision lists the corpus writes, and the TypeScript's whole outcome.
//!
//! Run: `cargo test --manifest-path core/security/export_control/Cargo.toml --test corpus`.
//! Invented data only.

mod common;

use common::*;
use open_pipe_stress_export_control::{
    classify_export_item, control_route, control_user_released_report_package_request, Action, Content, ExportContext, Records, RuleError,
};
use serde_json::{json, Map, Value};

fn corpus() -> Value {
    parse(CORPUS)
}

#[test]
fn every_corpus_case_gets_the_decision_the_scope_rules_give() {
    let corpus = corpus();
    let cases = corpus["cases"].as_array().unwrap();
    assert_eq!(cases.len(), 136);
    for case in cases {
        let id = case["case_id"].as_str().unwrap();
        let item = case["item"].as_object().unwrap();
        let release = case.get("explicit_user_release_intent").and_then(Value::as_bool).unwrap_or(false);
        let decided = classify_export_item(item, context(case["export_context"].as_str().unwrap()), case["explicit_local_private_intent"].as_bool().unwrap(), release)
            .unwrap_or_else(|error| panic!("{id}: {error}"));
        let expected = &case["expected"];
        assert_eq!(decided.action.as_str(), expected["action"], "{id}");
        assert_eq!(decided.reason_code.as_str(), expected["reason_code"], "{id}");
        assert_eq!(decided.source_metadata_present, expected["source_metadata_present"], "{id}");
        match decided.finding() {
            None => assert!(expected["finding"].is_null(), "{id}"),
            Some(finding) => {
                assert_eq!(finding.class.as_str(), expected["finding"]["class"], "{id}");
                assert_eq!(finding.severity.as_str(), expected["finding"]["severity"], "{id}");
            }
        }
    }
}

#[test]
fn user_release_intent_is_refused_outside_its_context() {
    let item = Map::new();
    for context in ExportContext::ALL.iter().filter(|context| **context != ExportContext::UserReleasedReport) {
        assert_eq!(classify_export_item(&item, *context, false, true), Err(RuleError::UserReleaseIntentOutsideContext { export_context: *context }));
    }
    let payload = json!({});
    for context in ExportContext::ALL {
        let refused = control_route(Content::Value(&payload), &request("DREP-JSON-002", *context, false, false), Records::All, false);
        assert_eq!(refused.is_err(), *context == ExportContext::UserReleasedReport, "{context}");
    }
    for context in ExportContext::ALL {
        let refused = control_route(Content::Value(&payload), &request("DREP-PACKAGE-USER-RELEASE-010", *context, false, false), Records::All, false);
        assert!(matches!(refused, Err(RuleError::UserReleaseRouteRequired { .. })), "{context}");
    }
}

#[test]
fn every_corpus_item_in_every_setting_is_decided_as_the_typescript_decides_it() {
    let corpus = corpus();
    let vectors = parse(PARITY_VECTORS);
    let route_settings = settings(&vectors);
    let item_settings: Vec<(ExportContext, bool, bool)> = vectors["item_settings"]
        .as_array()
        .unwrap()
        .iter()
        .map(|setting| (context(setting[0].as_str().unwrap()), setting[1].as_bool().unwrap(), setting[2].as_bool().unwrap()))
        .collect();
    assert_eq!(item_settings.len(), 8);
    let items = vectors["corpus_items"].as_array().unwrap();
    let cases = corpus["cases"].as_array().unwrap();
    assert_eq!(items.len(), cases.len());
    let mut compared = 0;
    for (case, vector) in cases.iter().zip(items) {
        let id = case["case_id"].as_str().unwrap();
        assert_eq!(vector["case_id"], id);
        let item = case["item"].as_object().unwrap();
        for ((context, local, release), expected) in zip_exact(&item_settings, list(&vector["classify"], id), id) {
            let decided = classify_export_item(item, *context, *local, *release).unwrap();
            let row = json!([
                decided.action.as_str(),
                decided.reason_code.as_str(),
                decided.source_metadata_present,
                decided.field_class,
                decided.privacy_classification,
                decided.redistribution_status,
                decided.review_status
            ]);
            assert_eq!(&row, expected, "{id} classify {context} {local} {release}");
            compared += 1;
        }
        let payload = json!({ "item": case["item"] });
        for ((context, intent), expected) in zip_exact(&route_settings, list(&vector["route"], id), id) {
            let controlled = control_all(&payload, "DREP-JSON-002", *context, *intent, false);
            assert_eq!(json!(sorted_lines(&controlled.records)), expected["decisions"], "{id} route {context} {intent}");
            assert_eq!(json!(controlled.blocked), expected["blocked"], "{id} route {context} {intent}");
            assert_eq!(json!(payload_kind(&controlled, &payload)), expected["payload"], "{id} route {context} {intent}");
            assert_eq!(payload_digest(&controlled), expected["payload_sha256"], "{id} route {context} {intent}");
            assert_eq!(controlled.admits_content_unchanged(), typescript_admits_unchanged(expected, &payload), "{id} route {context} {intent}");
            compared += 1;
        }
        let model = json!({});
        for (intent, expected) in zip_exact(&[false, true], list(&vector["user_release"], id), id) {
            let controlled =
                control_user_released_report_package_request(Content::Value(&payload), Content::Value(&model), *intent, Records::All, true).unwrap();
            assert_eq!(json!(sorted_lines(&controlled.records)), expected["decisions"], "{id} user release {intent}");
            assert_eq!(json!(controlled.blocked), expected["blocked"], "{id} user release {intent}");
            assert_eq!(json!(controlled.materialization_withheld), expected["materialization_withheld"], "{id} user release {intent}");
            // What is returned: a payload exactly where the TypeScript returns one, with its digest.
            assert_eq!(json!(payload_kind(&controlled, &payload)), expected["payload"], "{id} user release {intent}");
            assert_eq!(payload_digest(&controlled), expected["payload_sha256"], "{id} user release {intent}");
            assert_eq!(controlled.admits_content_unchanged(), typescript_admits_unchanged(expected, &payload), "{id} user release {intent}");
            compared += 1;
        }
    }
    assert_eq!(compared, 136 * (8 + 6 + 2));
}

/// The position's payload with the member named `@statement` replaced by `members`.
fn with_statement(value: &Value, members: &Value) -> Value {
    match value {
        Value::Array(items) => Value::Array(items.iter().map(|item| with_statement(item, members)).collect()),
        Value::Object(map) => {
            let mut output = Map::new();
            for (key, item) in map {
                if key == "@statement" {
                    for (member, member_value) in members.as_object().unwrap() {
                        output.insert(member.clone(), member_value.clone());
                    }
                } else {
                    output.insert(key.clone(), with_statement(item, members));
                }
            }
            Value::Object(output)
        }
        scalar => scalar.clone(),
    }
}

struct StatementCase {
    id: String,
    payload: Value,
    /// `[path, reason]`, paths without the projector's prefix.
    statement_decisions: Option<Vec<(String, String)>>,
    /// `[path, action, reason]`, paths without the projector's prefix.
    expected_decisions: Option<Vec<(String, String, String)>>,
    raw: Option<Value>,
}

fn rows<T>(value: &Value, row: impl Fn(&Value) -> T) -> Vec<T> {
    value.as_array().unwrap().iter().map(row).collect()
}

fn statement_cases(spec: &Value) -> Vec<StatementCase> {
    let mut cases = Vec::new();
    for position in spec["positions"].as_array().unwrap() {
        let name = position["name"].as_str().unwrap();
        let statement_path = position["statement_path"].as_str().unwrap();
        for statement in spec["statements"].as_array().unwrap() {
            let reason = statement["reason"].as_str().unwrap();
            cases.push(StatementCase {
                id: format!("{name}/{}", statement["name"].as_str().unwrap()),
                payload: with_statement(&position["payload"], &statement["members"]),
                statement_decisions: Some(rows(&position["statement_decisions"], |row| {
                    (row[0].as_str().unwrap().replace("{statement_path}", statement_path), row[1].as_str().unwrap().replace("{reason}", reason))
                })),
                expected_decisions: None,
                raw: None,
            });
        }
        if let Some(expected) = position.get("expected_decisions") {
            for other in spec["non_statements"].as_array().unwrap() {
                cases.push(StatementCase {
                    id: format!("{name}/{}", other["name"].as_str().unwrap()),
                    payload: with_statement(&position["payload"], &other["members"]),
                    statement_decisions: Some(Vec::new()),
                    expected_decisions: Some(rows(expected, |row| {
                        (row[0].as_str().unwrap().to_owned(), row[1].as_str().unwrap().to_owned(), row[2].as_str().unwrap().to_owned())
                    })),
                    raw: None,
                });
            }
        }
    }
    for named in spec["named_cases"].as_array().unwrap() {
        let route = &named["route"];
        cases.push(StatementCase {
            id: named["case_id"].as_str().unwrap().to_owned(),
            payload: named["payload"].clone(),
            statement_decisions: Some(rows(&route["statement_decisions"], |row| (row[0].as_str().unwrap().to_owned(), row[1].as_str().unwrap().to_owned()))),
            expected_decisions: route.get("expected_decisions").map(|expected| {
                rows(expected, |row| (row[0].as_str().unwrap().to_owned(), row[1].as_str().unwrap().to_owned(), row[2].as_str().unwrap().to_owned()))
            }),
            raw: None,
        });
    }
    for raw in spec["raw_cases"].as_array().unwrap() {
        cases.push(StatementCase {
            id: raw["case_id"].as_str().unwrap().to_owned(),
            payload: raw["payload"].clone(),
            statement_decisions: None,
            expected_decisions: None,
            raw: Some(raw["route"].clone()),
        });
    }
    cases
}

const STEP_1_TO_8: [&str; 7] = [
    "PROFESSIONAL_BOUNDARY_BLOCKED",
    "CLOUD_OR_NETWORK_REFERENCE_BLOCKED",
    "DIRECT_SQL_ACCESS_BLOCKED",
    "STORAGE_BYPASS_BLOCKED",
    "SECRET_MATERIAL_BLOCKED",
    "PAYLOAD_METADATA_ONLY_REQUIRED",
    "PROTECTED_CONTENT_BLOCKED",
];

fn unprefixed(path: &str) -> String {
    path.replace("__route_key__", "")
}

fn sorted<T: Ord>(mut rows: Vec<T>) -> Vec<T> {
    rows.sort();
    rows
}

#[test]
fn every_statement_case_in_every_setting_gives_the_corpus_decisions_and_the_typescript_outcome() {
    let corpus = corpus();
    let spec = &corpus["statement_cases"];
    let route_id = spec["route_id"].as_str().unwrap();
    let cases = statement_cases(spec);
    assert_eq!(cases.len(), 8 * 16 + 2 * 14 + 6 + 47);
    let vectors = parse(PARITY_VECTORS);
    let route_settings = settings(&vectors);
    let typescript = vectors["statement_cases"].as_array().unwrap();
    assert_eq!(typescript.len(), cases.len());
    let carried = spec["carried_text"].as_str().unwrap();
    let mut failures = Vec::new();
    for (case, vector) in cases.iter().zip(typescript) {
        assert_eq!(vector["case_id"], case.id.as_str());
        for ((context, intent), expected) in zip_exact(&route_settings, list(&vector["route"], &case.id), &case.id) {
            let where_ = format!("{} {context} {intent}", case.id);
            let controlled = control_all(&case.payload, route_id, *context, *intent, false);
            for difference in outcome_differences(&controlled, &case.payload, expected) {
                failures.push(format!("{where_}: {difference}"));
            }
            let decided: Vec<(String, String, String)> =
                controlled.records.iter().map(|record| (record.path.clone(), record.action.as_str().to_owned(), record.reason_code.as_str().to_owned())).collect();
            if let Some(statement_decisions) = &case.statement_decisions {
                let blocks: Vec<(String, String)> = decided
                    .iter()
                    .filter(|(_, action, reason)| action == "block_export" && STEP_1_TO_8.contains(&reason.as_str()))
                    .map(|(path, _, reason)| (unprefixed(path), reason.clone()))
                    .collect();
                if sorted(blocks) != sorted(statement_decisions.clone()) {
                    failures.push(format!("{where_}: statement decisions"));
                }
                if !statement_decisions.is_empty() && !(controlled.blocked && controlled.payload.is_none()) {
                    failures.push(format!("{where_}: a statement leaves the export open"));
                }
            }
            if let Some(expected_decisions) = &case.expected_decisions {
                let all: Vec<(String, String, String)> = decided.iter().map(|(path, action, reason)| (unprefixed(path), action.clone(), reason.clone())).collect();
                if sorted(all) != sorted(expected_decisions.clone()) {
                    failures.push(format!("{where_}: expected decisions"));
                }
            }
            if let Some(raw) = &case.raw {
                let side = if *context == ExportContext::LocalPrivate && !intent {
                    raw.get("decisions_local_private_without_intent").or(raw.get("decisions_local_private")).unwrap_or(&raw["decisions"])
                } else if *context == ExportContext::LocalPrivate {
                    raw.get("decisions_local_private").unwrap_or(&raw["decisions"])
                } else {
                    &raw["decisions"]
                };
                let expected = rows(side, |row| (row[0].as_str().unwrap().to_owned(), row[1].as_str().unwrap().to_owned(), row[2].as_str().unwrap().to_owned()));
                if sorted(decided.clone()) != sorted(expected) {
                    failures.push(format!("{where_}: raw decisions {decided:?}"));
                }
                for label in raw.get("labels").and_then(Value::as_array).into_iter().flatten() {
                    let at: Vec<Value> = controlled
                        .records
                        .iter()
                        .filter(|record| record.path == label[0].as_str().unwrap())
                        .map(|record| json!([record.privacy_classification, record.redistribution_status, record.review_status]))
                        .collect();
                    if at != vec![json!([label[1], label[2], label[3]])] {
                        failures.push(format!("{where_}: labels at {}", label[0]));
                    }
                }
                let blocks = decided.iter().any(|(_, action, _)| action == "block_export");
                if !blocks {
                    if let Some(payload) = raw.get("payload") {
                        let withheld = *context == ExportContext::LocalPrivate && !intent;
                        if controlled.blocked != withheld || controlled.payload.as_ref() != (!withheld).then_some(payload) {
                            failures.push(format!("{where_}: raw payload"));
                        }
                    }
                }
            }
            let evidence = serde_json::to_string(&(&controlled.records, controlled.findings())).unwrap();
            if evidence.contains(carried) {
                failures.push(format!("{where_}: a value reached the evidence"));
            }
        }
        // Every case has its route-010 vectors, the root array included: a case without them
        // fails here rather than being passed over.
        let model = json!({});
        for (intent, expected) in zip_exact(&[false, true], list(&vector["user_release"], &case.id), &case.id) {
            let controlled =
                control_user_released_report_package_request(Content::Value(&case.payload), Content::Value(&model), *intent, Records::All, true).unwrap();
            for difference in outcome_differences(&controlled, &case.payload, expected) {
                failures.push(format!("{} user release {intent}: {difference}", case.id));
            }
        }
    }
    assert!(failures.is_empty(), "{} failures, first {:?}", failures.len(), &failures[..failures.len().min(10)]);
}

#[test]
fn a_concrete_path_never_turns_a_block_into_a_redaction() {
    let item = json!({"field_id": "invented", "concrete_path_present": true, "privacy_classification": "protected_suspected", "redistribution_status": "public_permissive", "value": "Invented"});
    for context in ExportContext::ALL {
        let decided = classify_export_item(item.as_object().unwrap(), *context, false, false).unwrap();
        assert_eq!((decided.action, decided.reason_code.as_str()), (Action::BlockExport, "PROTECTED_CONTENT_BLOCKED"), "{context}");
    }
}
