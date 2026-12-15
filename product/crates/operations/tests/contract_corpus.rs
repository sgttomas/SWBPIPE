//! The original 115 outcomes run at the historical entry. Here they also constrain the live editor boundary.
#[path = "support/native.rs"]
pub mod native;
use native::*;
use std::collections::BTreeSet;
use std::fs;
use std::path::{Path, PathBuf};

const REQUIRED_ACCEPTED_KINDS: [&str; 19] = [
    "set_field",
    "update_load",
    "update_support",
    "create_node",
    "delete_node",
    "connect_pipe_run",
    "delete_pipe_run",
    "create_section",
    "create_material",
    "create_support",
    "create_load_case",
    "delete_load_case",
    "create_primitive_load",
    "delete_primitive_load",
    "create_combination",
    "delete_combination",
    "create_combination_term",
    "delete_support",
    "delete_combination_term",
];

const EXPECTED_CORPUS_CASES: usize = 90;

const REQUIRED_BLOCK_CODES: [&str; 21] = [
    "OP-TARGET-ALREADY-EXISTS",                   // duplicate id
    "OP-TARGET-NOT-FOUND",                        // missing target
    "OP-UNIT-MISMATCH-CONVERSION-UNAVAILABLE",    // unit mismatch
    "OP-UNIT-DIMENSION-UNKNOWN",                  // invalid dimension
    "OP-STALE-BEFORE-VALUE",                      // stale before-value
    "OP-FIELD-EDIT-DEFERRED",                     // deferred field
    "OP-FIELD-PATH-UNSUPPORTED",                  // unsupported field path
    "OP-VALUE-NOT-NUMERIC",                       // non-finite magnitude
    "OP-VALUE-EMPTY",                             // empty required text
    "OP-UNIT-DIMENSION-MISMATCH",                 // dynamic terms.N.factor block
    "OP-NODE-DELETE-REFERENCED",                  // node still referenced by model entities
    "OP-SUPPORT-DELETE-REFERENCED",               // support still referenced by primitive load
    "OP-LOAD-CASE-DELETE-REFERENCED",             // load case still referenced by combination
    "OP-PIPE-DELETE-REFERENCED",                  // pipe still referenced by primitive load
    "OP-REFERENCE-NOT-FOUND",                     // dangling entity reference on an optional slot
    "OP-VALUE-NEGATIVE",                          // negative mill-tolerance reduction
    "OP-ID-PATTERN-INVALID",                      // malformed schema-Id slot value
    "OP-ENUM-TOKEN-INVALID",                      // closed-vocabulary token violation
    "OP-CLAIMED-MODEL-HASH-MISMATCH",             // stale claimed model snapshot
    "OP-CLAIMED-MODEL-HASH-METADATA-INVALID",     // malformed claimed hash evidence
    "OP-CLAIMED-MODEL-HASH-METADATA-UNSUPPORTED", // incomparable hash basis
];

fn corpus_dir() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../fixtures/model_operations/contract_corpus")
}

fn case_paths() -> Vec<PathBuf> {
    let mut paths: Vec<PathBuf> = fs::read_dir(corpus_dir())
        .expect("contract corpus directory must exist")
        .filter_map(|entry| entry.ok().map(|item| item.path()))
        .filter(|path| {
            path.is_file() && path.extension().and_then(|ext| ext.to_str()) == Some("json")
        })
        .collect();
    paths.sort();
    assert_eq!(
        paths.len(),
        EXPECTED_CORPUS_CASES,
        "contract corpus completeness drifted: existing accepted cases must not be deleted or repurposed when new coverage is added"
    );
    paths
}

fn load_case(path: &Path) -> Value {
    let raw = fs::read_to_string(path)
        .unwrap_or_else(|error| panic!("case file {} must be readable: {error}", path.display()));
    serde_json::from_str(&raw)
        .unwrap_or_else(|error| panic!("case file {} must be valid JSON: {error}", path.display()))
}

#[test]
fn contract_corpus_covers_the_required_kinds_and_block_classes() {
    let mut accepted_kinds: BTreeSet<String> = BTreeSet::new();
    let mut blocked_codes: BTreeSet<String> = BTreeSet::new();
    let mut accepted_dynamic_paths: BTreeSet<&'static str> = BTreeSet::new();
    let mut blocked_dynamic_paths: BTreeSet<&'static str> = BTreeSet::new();

    for path in case_paths() {
        let case = load_case(&path);
        let case_id = case["case_id"].as_str().unwrap_or_default().to_string();
        let expected = &case["expected"];
        assert!(
            !expected.is_null(),
            "case {case_id}: expected outcome missing — coverage cannot be evaluated"
        );
        let change_kind = case["intent"]["change"]["change_kind"]
            .as_str()
            .unwrap_or_default()
            .to_string();
        let field_path = case["intent"]["change"]["field_path"]
            .as_str()
            .unwrap_or_default();
        let accepted =
            expected["outcome"]["validation"]["application_status"] == "applied_to_session_model";
        let is_primitive_magnitude = field_path
            .strip_prefix("primitive_loads.")
            .and_then(|rest| rest.split_once('.'))
            .is_some_and(|(index, tail)| {
                !index.is_empty()
                    && index.chars().all(|ch| ch.is_ascii_digit())
                    && tail == "magnitude.value"
            });
        let is_term_factor = field_path
            .strip_prefix("terms.")
            .and_then(|rest| rest.split_once('.'))
            .is_some_and(|(index, tail)| {
                !index.is_empty() && index.chars().all(|ch| ch.is_ascii_digit()) && tail == "factor"
            });
        if accepted {
            accepted_kinds.insert(change_kind);
            if is_primitive_magnitude {
                accepted_dynamic_paths.insert("primitive_loads.N.magnitude.value");
            }
            if is_term_factor {
                accepted_dynamic_paths.insert("terms.N.factor");
            }
        } else {
            if is_primitive_magnitude {
                blocked_dynamic_paths.insert("primitive_loads.N.magnitude.value");
            }
            if is_term_factor {
                blocked_dynamic_paths.insert("terms.N.factor");
            }
        }
        if let Some(diagnostics) = expected["outcome"]["diagnostics"].as_array() {
            for item in diagnostics {
                if item["blocking"] == true {
                    blocked_codes.insert(item["code"].as_str().unwrap_or_default().to_string());
                }
            }
        }
    }

    for kind in REQUIRED_ACCEPTED_KINDS {
        assert!(
            accepted_kinds.contains(kind),
            "coverage floor violated: no accepted-apply corpus case for operation kind `{kind}`"
        );
    }
    for code in REQUIRED_BLOCK_CODES {
        assert!(
            blocked_codes.contains(code),
            "coverage floor violated: no corpus case produces blocking diagnostic `{code}`"
        );
    }
    for dynamic_path in ["primitive_loads.N.magnitude.value", "terms.N.factor"] {
        assert!(
            accepted_dynamic_paths.contains(dynamic_path),
            "coverage floor violated: no accepted-apply corpus case edits dynamic path `{dynamic_path}`"
        );
        assert!(
            blocked_dynamic_paths.contains(dynamic_path),
            "coverage floor violated: no blocked corpus case targets dynamic path `{dynamic_path}`"
        );
    }
}

const CONDITION_SET_CORPUS: &str =
    "../../../fixtures/model_operations/condition_set_contract_corpus.json";
const EXPECTED_CONDITION_SET_CASES: usize = 25;
const CONDITION_SET_KINDS: [&str; 9] = [
    "create_condition_set",
    "update_condition_set",
    "delete_condition_set",
    "assign_condition_set",
    "set_load_case_condition_use",
    "clear_load_case_condition_use",
    "create_load_case",
    "set_load_case_test_condition",
    "clear_load_case_test_condition",
];
const CONDITION_SET_BLOCK_CODES: [&str; 8] = [
    "OP-CONDITION-SET-IN-USE",
    "LOAD_CASE_CONDITION_CONTENTS_UNSUPPORTED",
    "LOAD_CASE_CONDITION_PRESSURE_WITHOUT_PRESSURE_CONTRACT",
    "LOAD_CASE_CONDITION_USE_EXACT_UNSUPPORTED",
    "OP-STALE-BEFORE-VALUE",
    "OP-DATA-UNCHANGED",
    "LOAD_CASE_TEST_CONDITION_PRESSURE_FREE",
    "OP-CONNECT-PIPE-PAYLOAD-INVALID",
];

/// Preserve the coverage floors independently of the historical executable comparison.
#[test]
fn the_condition_corpus_keeps_the_accepted_blocked_and_staged_controls() {
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join(CONDITION_SET_CORPUS);
    let corpus = load_case(&path);
    let cases = corpus["cases"]
        .as_array()
        .expect("the corpus file carries a cases array");
    assert_eq!(
        cases.len(),
        EXPECTED_CONDITION_SET_CASES,
        "condition-set corpus completeness drifted"
    );
    let mut accepted: BTreeSet<String> = BTreeSet::new();
    let mut blocked: BTreeSet<String> = BTreeSet::new();
    let mut warned: BTreeSet<String> = BTreeSet::new();
    let mut carried: BTreeSet<String> = BTreeSet::new();
    for case in cases {
        let case_id = case["case_id"].as_str().expect("case_id").to_string();
        assert!(!case_id.is_empty());
        let outcome = &case["expected"]["outcome"];
        if outcome["validation"]["application_status"] == "applied_to_session_model" {
            accepted.insert(
                case["intent"]["change"]["change_kind"]
                    .as_str()
                    .unwrap_or_default()
                    .to_string(),
            );
        }
        for item in outcome["diagnostics"].as_array().into_iter().flatten() {
            let code = item["code"].as_str().unwrap_or_default().to_string();
            if item["blocking"] == true {
                blocked.insert(code);
            } else if item["severity"] == "info" {
                carried.insert(code);
            } else {
                warned.insert(code);
            }
        }
    }
    for kind in CONDITION_SET_KINDS {
        assert!(
            accepted.contains(kind),
            "no accepted condition-set corpus case for `{kind}`"
        );
    }
    for code in CONDITION_SET_BLOCK_CODES {
        assert!(
            blocked.contains(code),
            "no condition-set corpus case blocks with `{code}`"
        );
    }
    for code in [
        "OPERATING_CONDITION_SET_MISSING",
        "EQUIVALENT_STATIC_INPUT_MISSING",
        "LOAD_CASE_TEST_CONTENTS_UNSELECTED",
        "LOAD_CASE_TEST_SELF_WEIGHT_MISSING",
    ] {
        assert!(
            warned.contains(code) && !blocked.contains(code),
            "`{code}` is a staged warning in the corpus"
        );
    }
    for code in [
        "LOAD_CASE_TEST_CONDITION_PRESSURE_FREE",
        "SNUBBER_DYNAMIC_ONLY_UNSUPPORTED",
    ] {
        assert!(
            carried.contains(code),
            "no condition-set corpus case reports `{code}` as a carried refusal (info)"
        );
    }
}

#[test]
fn earlier_intents_cannot_replace_the_held_model_and_their_admitted_kinds_have_native_examples() {
    let mut cases: Vec<_> = case_paths().into_iter().map(|p| load_case(&p)).collect();
    let conditions = load_case(&Path::new(env!("CARGO_MANIFEST_DIR")).join(CONDITION_SET_CORPUS));
    cases.extend(conditions["cases"].as_array().unwrap().iter().cloned());
    assert_eq!(cases.len(), 115);
    trial(|t| {
        for case in &cases {
            let intent = &case["intent"];
            if case["case_id"] == "block-missing-intent-fields" {
                assert!(intent.get("change").is_none());
                assert!(case["expected"]["outcome"]["diagnostics"]
                    .as_array()
                    .unwrap()
                    .iter()
                    .any(|finding| finding["code"] == "OP-INTENT-FIELD-MISSING"
                        && finding["blocking"] == true));
            } else {
                assert!(
                    intent["change"]["change_kind"].is_string(),
                    "{}",
                    case["case_id"]
                );
            }
            t.reject(intent.clone());
            t.reject(json!([t.example("rename_node"), intent]));
        }
    });
    let admitted = REQUIRED_ACCEPTED_KINDS
        .into_iter()
        .chain(CONDITION_SET_KINDS)
        .collect::<BTreeSet<_>>();
    for kind in admitted {
        trial(|t| {
            let mut step = t.example(kind);
            let receipt = t.apply(step.clone());
            assert_eq!(receipt[0].operation, kind);
            step["model"] = json!({"schema_version":"0.9.0"});
            t.reject(step);
        });
    }
}
