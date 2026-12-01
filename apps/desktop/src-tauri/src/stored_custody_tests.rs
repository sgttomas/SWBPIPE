//! C1 slice 6: saved and recorded runs reopened into native custody
//! (`stored_custody`, `analysis_run_v03_validate`).
//!
//! - **The TypeScript contexts' findings.** Every case of
//!   `apps/desktop/src/test-support/native-reopen/historical_reopen_cases.json`
//!   (written by `historicalReopenCases.ts` from the unchanged
//!   `buildHistoricalRunContext` and `buildRecordedRunContext` over full
//!   rows; `historicalReopenParity.test.ts` regenerates and compares it) must
//!   give the same findings, in order, the same run name, and the same
//!   envelope payload hash or model hash, natively from the stored values.
//! - **Recorded table bases, verbatim.** main's recorded pressure-2 runs, one
//!   per recorded basis pressure-2 carried (`RECORDED_BASIS_FIXTURES`), are
//!   cases of that file read from the fixture files themselves; the native
//!   table (empty: no pressure-2 basis is carried into pressure-3) must equal
//!   its TypeScript and Python twins, and each run, as a recorded revision and,
//!   for a current model document, saved into a store, must be refused natively
//!   with the webview's findings, its source refused by name as retired.
use super::*;
use crate::analysis_run_v03_validate::{projection_checked_sha256, recorded_run_findings, recorded_run_validation, saved_run_findings, saved_run_validation, RECORDED_RUN_TABLE_BASES};
use serde_json::{json, Value};
pub(crate) use crate::native_verdict::tests::gate as command_gate;

const REOPEN_CASES: &str = "apps/desktop/src/test-support/native-reopen/historical_reopen_cases.json";
const BUILDER_CASES: &str = "apps/desktop/src/test-support/analysis-run-v03/analysis_run_v03_cases.json";
/// `RECORDED_BASIS_FIXTURES` of `historicalReopenCases.ts`: main's verbatim recorded pressure-2
/// runs (a record, its source and its request model), one per recorded table basis that
/// pressure-2 carried; none is carried into pressure-3 (`RECORDED_RUN_TABLE_BASES` is empty).
/// Read, never rewritten.
const RECORDED_BASIS_FIXTURES: [&str; 8] = [
    "fixtures/persistence/recorded_model_0_7_0",
    "fixtures/persistence/recorded_model_0_8_0",
    "fixtures/persistence/recorded_model_0_9_0_pre_2a",
    "fixtures/persistence/recorded_model_0_9_0_pre_2b",
    "fixtures/persistence/recorded_model_0_9_0_pre_ce",
    "fixtures/persistence/recorded_model_0_9_0_pre_rt_a4",
    "fixtures/persistence/recorded_model_0_9_0_pre_nl",
    "fixtures/persistence/recorded_model_0_9_0_pre_cert",
];
const PRESSURE_2_ID: &str = "openpipestress.result_semantics/0.3.0/pressure-2";
const FIXTURE_RECORD: &str = "pressure_plain_connected_sparse.analysis_run.json";
const FIXTURE_SOURCE: &str = "pressure_connected_mechanics_sparse.json";

/// Hold more actual command futures than the async runtime has workers at
/// the first proportional operation. Another async task must still run.
#[test]
fn reopen_admission_and_store_reads_run_off_the_async_executor() {
    use crate::command_ingress::test_support::headers;
    use crate::command_ingress::INGRESS_ARGS_JSON_V1;
    use crate::memory_pool::test_host::ScriptedHost;
    use std::time::Duration;
    let host = ScriptedHost::normal();
    let (registry, _) = crate::native_verdict::tests::gated(&host);
    let commands = crate::native_verdict::tests::runtime_workers() * 2 + 2;
    for command in [OPEN_COMMAND, RUN_COMMAND] {
        let held = command_gate::hold(&registry, command, false);
        let tasks: Vec<_> = (0..commands).map(|_| {
            let registry = registry.clone();
            tauri::async_runtime::spawn(async move {
                let args = if command == OPEN_COMMAND { json!({"projectId":"invented:project"}) }
                    else { json!({"projectId":"invented:project","recordingId":"invented:record"}) };
                let body = InvokeBody::Raw(serde_json::to_vec(&args).unwrap());
                let header = headers(Some(INGRESS_ARGS_JSON_V1));
                let store = || Err("TEST-REOPEN-STORE-UNAVAILABLE".to_string());
                if command == OPEN_COMMAND { open_project(&registry, store, &body, &header).await }
                    else { read_run(&registry, store, &body, &header).await }
            })
        }).collect();
        let all_entered = held.0.wait_entered(commands, Duration::from_secs(30));
        let (sender, receiver) = std::sync::mpsc::channel();
        tauri::async_runtime::spawn(async move { let _ = sender.send(()); });
        let probe = receiver.recv_timeout(Duration::from_secs(5));
        held.0.open();
        for task in tasks {
            let outcome = tauri::async_runtime::block_on(task).unwrap();
            assert!(matches!(outcome, Err(CommandError::Command(ref text)) if text == "TEST-REOPEN-STORE-UNAVAILABLE"));
        }
        assert!(all_entered, "{command}: admission occupied the async executor");
        assert!(probe.is_ok(), "{command}: no other async task could run");
        drop(held);
    }
    assert_eq!(registry.pool().reserved_total(), 0);
}

pub(crate) fn root() -> std::path::PathBuf {
    std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../..")
}
pub(crate) fn read_text(path: &str) -> String {
    std::fs::read_to_string(root().join(path)).unwrap_or_else(|e| panic!("{path}: {e}"))
}

/// A builder case's held text: a file, a file's top-level member, or a text.
pub(crate) fn source_text(source: &Value) -> String {
    if let Some(text) = source["text"].as_str() {
        return text.to_string();
    }
    let text = read_text(source["path"].as_str().unwrap());
    match source["member"].as_str() {
        None => text,
        Some(member) => crate::result_detail::last_members(&text, [member]).unwrap()[0].unwrap().get().to_string(),
    }
}

/// A committed corpus file's parsed JSON, read and parsed once per test process. Only maintained
/// fixture files that no test writes are read here; the shared value is immutable (`&'static`),
/// and every caller clones what it takes, so each test owns its own copy and sees no other's edits.
pub(crate) fn fixture_json(path: &'static str) -> &'static Value {
    use std::sync::{Mutex, PoisonError};
    static PARSED: Mutex<std::collections::BTreeMap<&'static str, &'static Value>> = Mutex::new(std::collections::BTreeMap::new());
    if let Some(value) = PARSED.lock().unwrap_or_else(PoisonError::into_inner).get(path) {
        return value;
    }
    let value: &'static Value = Box::leak(Box::new(serde_json::from_str(&read_text(path)).unwrap()));
    PARSED.lock().unwrap_or_else(PoisonError::into_inner).entry(path).or_insert(value)
}

/// The builder corpus's cases by id.
pub(crate) fn builder_cases() -> std::collections::HashMap<String, Value> {
    fixture_json(BUILDER_CASES)["cases"].as_array().unwrap().iter().map(|case| (case["id"].as_str().unwrap().to_string(), case.clone())).collect()
}

pub(crate) fn reopen_cases() -> Vec<Value> {
    fixture_json(REOPEN_CASES)["cases"].as_array().unwrap().clone()
}

/// `applyPatches` of the generator.
fn apply_patches(result: &mut Value, record: &mut Value, patches: &[Value]) {
    for patch in patches {
        let target = match patch["on"].as_str().unwrap() {
            "result" => &mut *result,
            "record" => &mut *record,
            other => panic!("patch on {other}"),
        };
        let path = patch["path"].as_array().unwrap();
        let value = patch["raw_json"].as_str().map(|text| serde_json::from_str(text).unwrap())
            .unwrap_or_else(|| patch.get("value").cloned().unwrap_or(Value::Null));
        if path.is_empty() {
            *target = value;
            continue;
        }
        let mut at = target;
        for key in &path[..path.len() - 1] {
            at = match key {
                Value::String(key) => at.get_mut(key.as_str()).unwrap(),
                Value::Number(index) => at.get_mut(index.as_u64().unwrap() as usize).unwrap(),
                _ => unreachable!(),
            };
        }
        let last = &path[path.len() - 1];
        match (patch["op"].as_str().unwrap(), last) {
            ("set", Value::String(key)) => {
                at[key.as_str()] = value;
            }
            ("set", Value::Number(index)) => at[index.as_u64().unwrap() as usize] = value,
            ("delete", Value::String(key)) => {
                at.as_object_mut().unwrap().remove(key.as_str());
            }
            ("append", Value::String(key)) => at[key.as_str()].as_array_mut().unwrap().push(value),
            other => panic!("patch {other:?}"),
        }
    }
}

/// A record resealed as the generator reseals it.
fn reseal(record: &mut Value) {
    let value = projection_checked_sha256(record).unwrap();
    for hash in record["analysis_run"]["hashes"].as_array_mut().unwrap() {
        if hash["payload_scope"] == "analysis_run_record" {
            hash["value"] = json!(value);
        }
    }
}

/// A recorded-basis fixture's file, named by a case's `fixture`.
/// A case's `FileRef`: a committed fixture file's value at a JSON pointer (read, never rewritten).
fn file_value(reference: &Value) -> Value {
    let path = reference["path"].as_str().unwrap();
    assert!(
        ["fixtures/persistence/recorded_pre_rt_a4_pf/", "fixtures/persistence/recorded_pre_rt_a5_1b_pf/", "fixtures/persistence/recorded_pre_rt_a5_mf_pf/"].iter().any(|dir| path.starts_with(dir)),
        "{path}: no pre-RT-A4, pre-1b or pre-minuend_final fixture"
    );
    let value: Value = serde_json::from_str(&read_text(path)).unwrap();
    value.pointer(reference["pointer"].as_str().unwrap()).unwrap_or_else(|| panic!("{reference}")).clone()
}

fn fixture_text(fixture: &Value, name: &str) -> String {
    let dir = RECORDED_BASIS_FIXTURES.iter().find(|dir| fixture.as_str() == Some(**dir)).unwrap_or_else(|| panic!("{fixture} is no recorded-basis fixture"));
    read_text(&format!("{dir}/{name}"))
}

/// A saved case's stored result and record (the values the store parses from what it stored).
pub(crate) fn saved_run(case: &Value, builder: &std::collections::HashMap<String, Value>) -> (Value, Value) {
    let (mut result, mut record) = match (case["base"].as_str(), case.get("fixture")) {
        (Some(base), _) => {
            let base = &builder[base];
            (serde_json::from_str::<Value>(&source_text(&base["source"])).unwrap(), base["expected"]["record"].clone())
        }
        (None, Some(fixture)) => (
            serde_json::from_str::<Value>(&fixture_text(fixture, FIXTURE_SOURCE)).unwrap(),
            serde_json::from_str::<Value>(&fixture_text(fixture, FIXTURE_RECORD)).unwrap(),
        ),
        (None, None) => match case.get("files") {
            Some(files) => (file_value(&files["result"]), file_value(&files["record"])),
            None => (case["mechanics_result"].clone(), case["analysis_run"].clone()),
        },
    };
    apply_patches(&mut result, &mut record, case.get("patches").and_then(Value::as_array).map(Vec::as_slice).unwrap_or(&[]));
    if case["reseal"] == true {
        reseal(&mut record);
    }
    (result, record)
}

/// A recorded case's stored result text and record: embedded, or a recorded-basis fixture's
/// source text and its record with `record_patches` applied.
fn recorded_run(read: &Value) -> (String, Value) {
    if let Some(files) = read.get("files") {
        // A whole result is the file's exact text, as the store returns its stored text.
        assert_eq!(files["result"]["pointer"], "", "a recorded case's result is a whole file");
        return (read_text(files["result"]["path"].as_str().unwrap()), file_value(&files["record"]));
    }
    match read.get("fixture") {
        None => (read["result_json"].as_str().unwrap().to_string(), read["record"].clone()),
        Some(fixture) => {
            let mut record: Value = serde_json::from_str(&fixture_text(fixture, FIXTURE_RECORD)).unwrap();
            apply_patches(&mut Value::Null, &mut record, read["record_patches"].as_array().unwrap());
            (fixture_text(fixture, FIXTURE_SOURCE), record)
        }
    }
}

/// A raw project preserves stored integer digits that JavaScript's oracle rounds.
pub(crate) fn saved_project(case: &Value) -> Value {
    case["project_text"].as_str().map(|text| serde_json::from_str(text).unwrap())
        .unwrap_or_else(|| case["project"].clone())
}

#[test]
fn the_native_findings_are_the_typescript_contexts() {
    let builder = builder_cases();
    let cases = reopen_cases();
    assert!(cases.len() >= 150, "{} cases", cases.len());
    let mut failures = Vec::new();
    for case in &cases {
        let id = case["id"].as_str().unwrap();
        let expected = &case["expected"];
        let actual = native_findings(case, &builder);
        if &actual != expected {
            failures.push(format!("{id}:\n  expected {expected}\n  actual   {actual}"));
        }
    }
    assert!(failures.is_empty(), "{} of {} cases differ:\n{}", failures.len(), cases.len(), failures.join("\n"));
}

/// RT-A4 §10.4: main's runs recorded before RT-A4 (`recorded_pre_rt_a4_pf`) reopen natively as the
/// webview reopens them: read under their recorded table, their standing findings the historical
/// reader's (kept apart, labelled by that table), and none of a current-only reader's refusals among
/// the findings. Without the native recorded read they read under the current tables and are refused
/// (`SOURCE_PREVIEW_PHYSICS_FORMULATION_BASIS`, `ANALYSIS_SOURCE_CONTRACT_VERSION_MISMATCH`, …), so
/// this fails. An unknown digest names no variant and reads as before, under the current tables.
#[test]
fn runs_recorded_before_rt_a4_reopen_natively_under_their_recorded_table() {
    const CURRENT_ONLY: [&str; 5] = ["SOURCE_SEMANTIC_CONTRACT_UNSUPPORTED", "SOURCE_PREVIEW_PHYSICS_FORMULATION_BASIS", "ANALYSIS_SOURCE_CONTRACT_VERSION_MISMATCH", "ANALYSIS_SEMANTIC_CONTRACT_MISMATCH", "SOURCE_RECORDED_BINDING"];
    let builder = builder_cases();
    let cases: Vec<Value> = reopen_cases().into_iter().filter(|case| case["id"].as_str().unwrap().contains("pre-rt-a4:")).collect();
    assert_eq!(cases.len(), 9, "seven saved variants, one unknown digest, one recorded revision");
    for case in &cases {
        let id = case["id"].as_str().unwrap();
        let actual = native_findings(case, &builder);
        assert_eq!(&actual, &case["expected"], "{id}: the webview's findings, in their scopes");
        if id.ends_with(":unknown-digest") {
            assert_eq!(actual["recorded_table_read"], Value::Null, "{id}");
            assert!(actual["historical_reader_findings"].as_array().unwrap().is_empty(), "{id}");
            continue;
        }
        let table = &actual["recorded_table_read"];
        assert!(open_pipe_stress_result_export::recorded_tables::variant_of(table).is_some(), "{id}: read under a registry variant: {table}");
        let shown: Vec<&str> = actual["findings"].as_array().unwrap().iter().chain(actual["historical_reader_findings"].as_array().unwrap()).map(|f| f.as_str().unwrap()).collect();
        for marker in CURRENT_ONLY {
            assert!(!shown.iter().any(|finding| finding.contains(marker)), "{id}: {marker} in {shown:?}");
        }
    }
}

/// Operating-case slice 1b (PF1b): main's preview-physics-2 run recorded before 1b restated the
/// combination policy (`recorded_pre_rt_a5_1b_pf`, binding e7b93f41…, a registry variant) reopens
/// natively as the webview reopens it, saved and as main's recorded revision: read under its
/// recorded table, with the webview's findings in their scopes and none of a current-only reader's
/// refusals. Without the native recorded read it reads under the current table (563db3c7…) and is
/// refused, so this fails.
#[test]
fn runs_recorded_before_operating_case_1b_reopen_natively_under_their_recorded_table() {
    runs_recorded_before_a_policy_restatement_reopen_natively("pre-rt-a5-1b", "e7b93f416f700f8efdb31bf1ba26dedde52963d768d6ead5a73dbf1c645a360c");
}

/// RT-A5 `minuend_final` (DEL-05-02 `operating-case.md` §7.6): main's preview-physics-2 run
/// recorded before `minuend_final` restated the combination policy (`recorded_pre_rt_a5_mf_pf`,
/// binding f41b9d3e…, a registry variant) reopens natively as the webview reopens it, saved and as
/// main's recorded revision, under its recorded table, as above.
#[test]
fn runs_recorded_before_minuend_final_reopen_natively_under_their_recorded_table() {
    runs_recorded_before_a_policy_restatement_reopen_natively("pre-rt-a5-mf", "f41b9d3ed0c1b7abaee0b98ca1a28aa1a2d109bce443b98d53a2080c1c504ce9");
}

fn runs_recorded_before_a_policy_restatement_reopen_natively(tag: &str, recorded_sha256: &str) {
    const CURRENT_ONLY: [&str; 4] = ["SOURCE_SEMANTIC_CONTRACT_UNSUPPORTED", "ANALYSIS_SOURCE_CONTRACT_VERSION_MISMATCH", "ANALYSIS_SEMANTIC_CONTRACT_MISMATCH", "SOURCE_RECORDED_BINDING"];
    let builder = builder_cases();
    let cases: Vec<Value> = reopen_cases().into_iter().filter(|case| case["id"].as_str().unwrap().contains(&format!("{tag}:"))).collect();
    assert_eq!(cases.iter().map(|case| case["id"].as_str().unwrap().to_string()).collect::<Vec<_>>(), [format!("saved-{tag}:preview-physics-2"), format!("recorded-{tag}:preview-physics-2")]);
    let variant = json!({"id": "openpipestress.result_semantics/0.3.0/preview-physics-2", "sha256": recorded_sha256});
    for case in &cases {
        let id = case["id"].as_str().unwrap();
        let actual = native_findings(case, &builder);
        assert_eq!(&actual, &case["expected"], "{id}: the webview's findings, in their scopes");
        assert_eq!(actual["recorded_table_read"], variant, "{id}: read under main's recorded table");
        let shown: Vec<&str> = actual["findings"].as_array().unwrap().iter().chain(actual["historical_reader_findings"].as_array().unwrap()).map(|f| f.as_str().unwrap()).collect();
        for marker in CURRENT_ONLY {
            assert!(!shown.iter().any(|finding| finding.contains(marker)), "{id}: {marker} in {shown:?}");
        }
    }
}

/// A case's findings, natively from its stored values, in the form of its `expected`.
fn native_findings(case: &Value, builder: &std::collections::HashMap<String, Value>) -> Value {
    match case["kind"].as_str().unwrap() {
        "saved" => {
            let (mut result, record) = saved_run(case, builder);
            let project = saved_project(case);
            let saved = SavedProject {
                model: &project["model"],
                editor_intents: &project["editor_intents"],
                proposal: &project["proposal"],
                selected_review_target: &project["selected_review_target"],
                model_hash: &project["model_hash"],
                project_envelope_hash: &project["project_envelope_hash"],
            };
            match saved_run_findings(&saved, &mut result, &record) {
                None => json!({"absent": true}),
                Some(mut found) => {
                    saved_run_validation(&mut found, &mut result, &record);
                    json!({"findings": found.findings, "check_findings": found.check_findings, "recorded_table_read": found.recorded_table_read, "historical_reader_findings": found.historical_reader_findings,
                        "run_id": found.run_id, "envelope_payload_hash": found.envelope_payload_hash, "model_hash": null})
                }
            }
        }
        _ => {
            let read = &case["read"];
            let context = RecordedRead {
                state_id: read["state"]["state_id"].as_str().unwrap(),
                state_project_id: read["state"]["project_id"].as_str().unwrap(),
                state_model_hash: read["state"]["model_hash"].as_str().unwrap(),
                run_state_id: read["run"]["state_id"].as_str().unwrap(),
                producer_run_id: read["run"]["producer_run_id"].as_str().unwrap(),
                run_record_hash: read["run"]["run_record_hash"].as_str().unwrap(),
            };
            let (result_json, record) = recorded_run(read);
            let mut result = serde_json::from_str::<Value>(&result_json).ok();
            let manifest = serde_json::from_str::<Value>(read["input_manifest_canonical"].as_str().unwrap()).ok();
            let mut found = recorded_run_findings(&context, result.as_mut(), manifest.as_ref(), &record);
            if let Some(result) = result.as_mut() {
                recorded_run_validation(&mut found, &context, result, manifest.as_ref(), &record);
            }
            json!({"findings": found.findings, "check_findings": found.check_findings, "recorded_table_read": found.recorded_table_read, "historical_reader_findings": found.historical_reader_findings,
                "run_id": found.run_id, "envelope_payload_hash": null, "model_hash": found.model_hash})
        }
    }
}

/// A token of a table literal: one of `()[]{},:`, a quoted string (either quote; no escapes or
/// line breaks inside), or a name.
#[derive(Debug, Clone, PartialEq)]
enum Token {
    Punct(char),
    Str(String),
    Name(String),
}

/// The tokens of the bracketed literal that opens at `text`'s first non-space character, through
/// its matching close, and the text after it. Whitespace and line breaks separate tokens; any
/// other character (an escape, an operator, a TypeScript comment) fails, so nothing in the literal
/// is skipped unread. The one exception is a Python `#` comment in a Python literal (`what` starts
/// with "Python"; RT-A3 increment 4 annotates the registry's sixth variant): it runs to the end of
/// its line, outside any string, and the interpreter reads none of it, so no entry can hide there.
fn bracketed_tokens<'a>(text: &'a str, what: &str) -> (Vec<Token>, &'a str) {
    let mut tokens = Vec::new();
    let mut depth = 0usize;
    let mut chars = text.char_indices().peekable();
    while let Some((at, c)) = chars.next() {
        match c {
            c if c.is_whitespace() => continue,
            '#' if what.starts_with("Python") => {
                while chars.peek().is_some_and(|&(_, next)| next != '\n') {
                    chars.next();
                }
            }
            '(' | '[' | '{' => {
                depth += 1;
                tokens.push(Token::Punct(c));
            }
            ')' | ']' | '}' => {
                assert!(depth > 0, "{what}: unbalanced {c}");
                depth -= 1;
                tokens.push(Token::Punct(c));
                if depth == 0 {
                    return (tokens, &text[at + 1..]);
                }
            }
            ',' | ':' | '/' => tokens.push(Token::Punct(c)),
            '"' | '\'' => {
                let mut value = String::new();
                loop {
                    match chars.next() {
                        Some((_, end)) if end == c => break,
                        Some((_, '\\' | '\n')) | None => panic!("{what}: unsupported or unterminated string"),
                        Some((_, other)) => value.push(other),
                    }
                }
                tokens.push(Token::Str(value));
            }
            c if c.is_ascii_alphabetic() || c == '_' => {
                let mut name = String::from(c);
                while let Some(&(_, next)) = chars.peek() {
                    if !(next.is_ascii_alphanumeric() || next == '_') {
                        break;
                    }
                    name.push(next);
                    chars.next();
                }
                tokens.push(Token::Name(name));
            }
            other => panic!("{what}: unrecognized text {other:?} in the table"),
        }
        assert!(depth > 0, "{what}: the table does not open with a bracket");
    }
    panic!("{what}: the table does not close")
}

/// The comma-separated entries of a bracketed list's tokens (`open … close`, an optional
/// trailing comma), each entry's own tokens with its brackets.
fn entries(tokens: &[Token], open: char, close: char, what: &str) -> Vec<Vec<Token>> {
    assert!(tokens.first() == Some(&Token::Punct(open)) && tokens.last() == Some(&Token::Punct(close)), "{what}: not a {open}…{close} list: {tokens:?}");
    let (mut out, mut depth, mut current) = (Vec::new(), 0usize, Vec::new());
    for token in &tokens[1..tokens.len() - 1] {
        match token {
            Token::Punct(',') if depth == 0 => {
                assert!(!current.is_empty(), "{what}: an empty entry");
                out.push(std::mem::take(&mut current));
                continue;
            }
            Token::Punct('(' | '[' | '{') => depth += 1,
            Token::Punct(')' | ']' | '}') => depth -= 1,
            _ => {}
        }
        current.push(token.clone());
    }
    if !current.is_empty() {
        out.push(current);
    }
    out
}

/// The native `RECORDED_RUN_TABLE_BASES` (`analysis_run_v03_validate.rs`) is the record
/// validator's table in both its twins, row for row and in order: `analysisRunCompatibility.ts`
/// and `compatibility.py`. Each twin's whole table literal is read and every entry must be a
/// recognized row: an entry or text that is not one fails the test rather than being skipped.
/// Whitespace, line breaks, either quote style and a trailing comma are tolerated.
#[test]
fn the_recorded_table_bases_are_the_typescript_and_python_tables() {
    let native: Vec<[String; 3]> = RECORDED_RUN_TABLE_BASES.iter().map(|(id, recorded, current)| [id.to_string(), recorded.to_string(), current.to_string()]).collect();
    // TypeScript: `Object.freeze([ { id: …, recorded: …, current: … }, … ]);`.
    let ts = read_text("apps/desktop/src/services/analysisRunCompatibility.ts");
    assert_eq!(ts.matches("const RECORDED_RUN_TABLE_BASES").count(), 1);
    let declared = &ts[ts.find("const RECORDED_RUN_TABLE_BASES").unwrap()..];
    let literal = &declared[declared.find("Object.freeze(").expect("the frozen TypeScript table") + "Object.freeze(".len()..];
    let (tokens, rest) = bracketed_tokens(literal, "TypeScript");
    assert!(rest.trim_start().starts_with(");"), "TypeScript: text after the table: {:?}", &rest[..rest.len().min(40)]);
    let typescript: Vec<[String; 3]> = entries(&tokens, '[', ']', "TypeScript").iter().map(|row| {
        let fields = entries(row, '{', '}', "TypeScript row");
        let mut values = std::collections::BTreeMap::new();
        for field in &fields {
            match field.as_slice() {
                [Token::Name(key), Token::Punct(':'), Token::Str(value)] if ["id", "recorded", "current"].contains(&key.as_str()) => {
                    assert!(values.insert(key.clone(), value.clone()).is_none(), "TypeScript: {key} twice in {fields:?}");
                }
                other => panic!("TypeScript: unrecognized field {other:?}"),
            }
        }
        assert_eq!(values.len(), 3, "TypeScript: {fields:?}");
        [values["id"].clone(), values["recorded"].clone(), values["current"].clone()]
    }).collect();
    // Python: `RECORDED_RUN_TABLE_BASES = ( (item, item, item), … )`, optionally annotated
    // (`RECORDED_RUN_TABLE_BASES: tuple[…] = ()`); a name is a module-level string constant.
    let py = read_text("core/analysis_runs/compatibility.py");
    let head = "\nRECORDED_RUN_TABLE_BASES";
    let declared: Vec<usize> = py.match_indices(head).map(|(at, _)| at + head.len())
        .filter(|at| py[*at..].starts_with(" = ") || py[*at..].starts_with(": ")).collect();
    assert_eq!(declared.len(), 1, "Python: one module-level RECORDED_RUN_TABLE_BASES");
    let line = &py[declared[0]..py[declared[0]..].find('\n').map_or(py.len(), |end| declared[0] + end)];
    let assign = line.find(" = ").expect("Python: RECORDED_RUN_TABLE_BASES is assigned");
    if let Some(annotation) = line.strip_prefix(": ") {
        let annotation = &annotation[..assign - 2];
        assert!(annotation.chars().all(|c| c.is_ascii_alphanumeric() || " [],.".contains(c)), "Python: annotation {annotation:?}");
    }
    let (tokens, _) = bracketed_tokens(&py[declared[0] + assign + 3..], "Python");
    let constant = |name: &str| -> String {
        let assigned: Vec<&str> = py.lines().filter_map(|line| line.strip_prefix(&format!("{name} = "))).collect();
        assert_eq!(assigned.len(), 1, "Python: {name} is not assigned once at module level");
        let wrapped = format!("({})", assigned[0]);
        let (value, rest) = bracketed_tokens(&wrapped, name);
        assert!(rest.trim().is_empty(), "Python: {name}: {rest:?}");
        match value.as_slice() {
            [Token::Punct('('), Token::Str(text), Token::Punct(')')] => text.clone(),
            other => panic!("Python: {name} is not one string constant: {other:?}"),
        }
    };
    let python: Vec<[String; 3]> = entries(&tokens, '(', ')', "Python").iter().map(|row| {
        let items: Vec<String> = entries(row, '(', ')', "Python row").iter().map(|item| match item.as_slice() {
            [Token::Str(text)] => text.clone(),
            [Token::Name(name)] => constant(name),
            other => panic!("Python: unrecognized item {other:?}"),
        }).collect();
        <[String; 3]>::try_from(items).unwrap_or_else(|items| panic!("Python: a row of {} items: {items:?}", items.len()))
    }).collect();
    // RT-L2 (DEL-04-07): no pressure-2 basis is carried into pressure-3, so the tables are empty.
    assert_eq!(native.len(), 0, "{native:?}");
    assert_eq!(typescript, native, "the TypeScript table");
    assert_eq!(python, native, "the Python table");
}

/// RT-A4 §10.4: the registry the native reopen reads under (`recorded_tables::VARIANTS`, the
/// same Rust the wasm engine and runner read) is the webview's (`recordedPreRtA4.ts`
/// `RECORDED_PRE_RT_A4_TABLES`) and Python's (`compatibility.py` `RECORDED_PRE_RT_A4_TABLES`),
/// variant for variant and in order, each twin's table file the same verbatim bytes, hashing to
/// the variant's digest. Each twin's whole literal is read; an entry that is not a recognized
/// variant fails the test rather than being skipped.
#[test]
fn the_recorded_pre_rt_a4_registry_is_the_typescript_and_python_registry() {
    use sha2::{Digest, Sha256};
    let native: Vec<[String; 2]> = open_pipe_stress_result_export::recorded_tables::VARIANTS.iter().map(|v| [v.id.to_string(), v.sha256.to_string()]).collect();
    // TypeScript: `Object.freeze([ { id: NAME, sha256: "…", text: importName }, … ].map(…));`.
    let ts = read_text("apps/desktop/src/services/recordedPreRtA4.ts");
    let ts_constant = |name: &str| -> String {
        let assigned: Vec<&str> = ts.lines().filter_map(|line| line.strip_prefix(&format!("const {name} = "))).collect();
        assert_eq!(assigned.len(), 1, "TypeScript: {name} is not one module constant");
        assigned[0].trim_end_matches(';').trim_matches('"').to_string()
    };
    let ts_import = |name: &str| -> String {
        let imported: Vec<&str> = ts.lines().filter_map(|line| line.strip_prefix(&format!("import {name} from \""))).collect();
        assert_eq!(imported.len(), 1, "TypeScript: {name} is not imported once");
        let path = imported[0].strip_suffix("?raw\";").unwrap_or_else(|| panic!("TypeScript: {name} is not a raw import"));
        // The repository path the raw import names (`../../../../fixtures/results/…`).
        path.strip_prefix("../../../../").unwrap_or_else(|| panic!("TypeScript: {name} is not a repository path")).to_string()
    };
    assert_eq!(ts.matches("export const RECORDED_PRE_RT_A4_TABLES").count(), 1);
    let declared = &ts[ts.find("export const RECORDED_PRE_RT_A4_TABLES").unwrap()..];
    let literal = &declared[declared.find("Object.freeze(").unwrap() + "Object.freeze(".len()..];
    let (tokens, rest) = bracketed_tokens(literal, "TypeScript");
    assert!(rest.starts_with(".map(variant => Object.freeze(variant)));"), "TypeScript: text after the registry: {:?}", &rest[..rest.len().min(60)]);
    let typescript: Vec<[String; 3]> = entries(&tokens, '[', ']', "TypeScript").iter().map(|row| {
        let mut values = std::collections::BTreeMap::new();
        for field in entries(row, '{', '}', "TypeScript variant") {
            let (key, value) = match field.as_slice() {
                [Token::Name(key), Token::Punct(':'), Token::Name(name)] if key == "id" => (key.clone(), ts_constant(name)),
                [Token::Name(key), Token::Punct(':'), Token::Str(value)] if key == "sha256" => (key.clone(), value.clone()),
                [Token::Name(key), Token::Punct(':'), Token::Name(name)] if key == "text" => (key.clone(), ts_import(name)),
                other => panic!("TypeScript: unrecognized field {other:?}"),
            };
            assert!(values.insert(key.clone(), value).is_none(), "TypeScript: {key} twice");
        }
        assert_eq!(values.len(), 3, "TypeScript: {values:?}");
        [values["id"].clone(), values["sha256"].clone(), values["text"].clone()]
    }).collect();
    // Python: `{ (NAME, "…"): _RECORDED_DIR / "file", … }`.
    let py = read_text("core/analysis_runs/compatibility.py");
    let head = "\nRECORDED_PRE_RT_A4_TABLES = ";
    assert_eq!(py.matches(head).count(), 1);
    let (tokens, _) = bracketed_tokens(&py[py.find(head).unwrap() + head.len()..], "Python");
    let py_constant = |name: &str| -> String {
        let assigned: Vec<&str> = py.lines().filter_map(|line| line.strip_prefix(&format!("{name} = "))).collect();
        assert_eq!(assigned.len(), 1, "Python: {name} is not assigned once at module level");
        assigned[0].trim_matches('"').to_string()
    };
    // A table directory: `NAME = _RESULTS_DIR / "dir"`, once at module level (`_RECORDED_DIR`, and
    // operating-case slice 1b's `_RECORDED_1B_DIR`, RT-A5 `minuend_final`'s `_RECORDED_MF_DIR`, and
    // S-K1's `_RECORDED_SK1_DIR`).
    let py_dir = |name: &str| -> String {
        let assigned: Vec<&str> = py.lines().filter_map(|line| line.strip_prefix(&format!("{name} = _RESULTS_DIR / \""))).collect();
        assert_eq!(assigned.len(), 1, "Python: {name} is not one table directory");
        format!("fixtures/results/{}", assigned[0].strip_suffix('"').unwrap_or_else(|| panic!("Python: {name}")))
    };
    let python: Vec<[String; 3]> = entries(&tokens, '{', '}', "Python").iter().map(|entry| match entry.as_slice() {
        [Token::Punct('('), Token::Name(id), Token::Punct(','), Token::Str(sha), Token::Punct(')'), Token::Punct(':'), Token::Name(dir), Token::Punct('/'), Token::Str(file)] if ["_RECORDED_DIR", "_RECORDED_1B_DIR", "_RECORDED_MF_DIR", "_RECORDED_SK1_DIR"].contains(&dir.as_str()) => {
            [py_constant(id), sha.clone(), format!("{}/{file}", py_dir(dir))]
        }
        other => panic!("Python: unrecognized entry {other:?}"),
    }).collect();
    // S-K1 (R-6/R-7): S-K1's own `_RECORDED_SK1_DIR` variants, the three pre-S-K1 preview-physics
    // tables (S-K1's merge base; unchanged on main from 9e5c69797 through 6cb1c3dc3), are the last three.
    assert_eq!(native.len(), 16, "{native:?}");
    assert_eq!(typescript.iter().map(|[id, sha, _]| [id.clone(), sha.clone()]).collect::<Vec<_>>(), native, "the TypeScript registry");
    assert_eq!(python.iter().map(|[id, sha, _]| [id.clone(), sha.clone()]).collect::<Vec<_>>(), native, "the Python registry");
    for ([_, sha, ts_file], [_, _, py_file]) in typescript.iter().zip(&python) {
        assert_eq!(ts_file, py_file, "both twins read one file per variant");
        let bytes = std::fs::read(root().join(ts_file)).unwrap();
        assert_eq!(&format!("{:x}", Sha256::digest(&bytes)), sha, "{ts_file}: the variant's verbatim bytes");
    }
}

/// RT-A3 #99, RT-L2: main's verbatim pressure-2 runs recorded under each recorded table basis
/// pressure-2 carried (`RECORDED_BASIS_FIXTURES`: the 0.7.0- and 0.8.0-era tables, the 0.9.0
/// registration's `d46e1963…`, reducer 2a's `032e861f…`, … RT-A3 increment 4's RT-A4-era
/// `10455bf3…` and RT-A3 §4's `2c20583d…`) reopen natively with the webview's findings, and none
/// reopens clean: pressure-2 bases are not carried into pressure-3 (DEL-04-07), so each run is
/// refused, its source refused by name as `SOURCE_PRESSURE_2_RETIRED`; each as a recorded
/// revision read by the native reader's findings, and, when its model document is current, as a
/// saved project's run, which the native open restores from a real store with those findings. A
/// project of a retired model document (0.7.0, 0.8.0) is refused for editing by the native open
/// exactly as by the legacy open (recorded runs keep their own format, saved projects do not).
#[test]
fn recorded_basis_fixtures_reopen_natively_with_the_webviews_findings() {
    let host = ScriptedHost::normal();
    let (registry, _gate) = gated(&host);
    let dir = scratch("reopen-recorded-basis");
    let cases = reopen_cases();
    let builder = std::collections::HashMap::new();
    // RT-L2 (DEL-04-07): no pressure-2 basis is carried into pressure-3.
    assert!(RECORDED_RUN_TABLE_BASES.is_empty(), "{RECORDED_RUN_TABLE_BASES:?}");
    for fixture in RECORDED_BASIS_FIXTURES {
        let name = fixture.rsplit('/').next().unwrap();
        let verbatim: Value = serde_json::from_str(&read_text(&format!("{fixture}/{FIXTURE_RECORD}"))).unwrap();
        let case = |id: String| cases.iter().find(|case| case["id"] == json!(id));
        let recorded = case(format!("recorded-basis:{name}")).unwrap_or_else(|| panic!("no recorded case for {fixture}"));
        assert_eq!(recorded["read"]["fixture"], json!(fixture));
        let saved = case(format!("saved-recorded-basis:{name}"));
        // The run, verbatim, stored with its request's model and reopened natively.
        let request: Value = serde_json::from_str(&read_text(&format!("{fixture}/exact_pressure_connected_request.json"))).unwrap();
        let (project, (result, record)) = match saved {
            Some(saved) => {
                assert_eq!(saved["fixture"], json!(fixture));
                (saved_project(saved), saved_run(saved, &builder))
            }
            None => {
                let source: Value = serde_json::from_str(&read_text(&format!("{fixture}/{FIXTURE_SOURCE}"))).unwrap();
                (json!({"model": request["model"], "editor_intents": [], "proposal": null, "selected_review_target": null, "model_hash": null, "project_envelope_hash": null}), (source, verbatim.clone()))
            }
        };
        // The case's model went through JavaScript (`1.0` written `1`): the same data as the request's.
        assert!(crate::native_persistence::same_js_data(&project["model"], &request["model"]), "{fixture}: the request's model");
        assert_eq!(record, verbatim);
        let path = dir.join(format!("{name}.sqlite"));
        let project_id = crate::project_id_from_model(&project["model"]);
        {
            let (mut connection, _) = crate::open_project_store(&path).unwrap();
            crate::upsert_project(
                &mut connection,
                &project_id,
                &crate::project_name_from_model(&project["model"]),
                &project["model"],
                &project["editor_intents"],
                &project["proposal"],
                &project["selected_review_target"],
                &result,
                &record,
                &project["model_hash"],
                &project["project_envelope_hash"],
            )
            .unwrap();
        }
        match (native_open(&registry, &path, Some(&project_id)), saved) {
            (Ok(opened), Some(saved)) => {
                let run = &opened["stored_run"];
                assert_eq!(run["state"], "restored", "{fixture}: {run}");
                assert_eq!(run["findings"]["findings"], saved["expected"]["findings"], "{fixture}: the native open's findings are the webview's");
                assert!(registry.dispose_result(run["handle"].as_str().unwrap()).unwrap().released);
            }
            // A project of a retired model document: refused for editing, as the legacy open refuses it.
            (Err(native), None) => {
                assert!(native.contains("MODEL_SCHEMA_VERSION_RETIRED"), "{fixture}: {native}");
                let legacy = crate::open_project_in_store(path.clone(), Some(&project_id)).err();
                assert_eq!(Some(native), legacy, "{fixture}: refused as the legacy open refuses");
            }
            (Ok(opened), None) => panic!("{fixture}: a project with no saved case opened: {}", opened["stored_run"]),
            (Err(native), Some(_)) => panic!("{fixture}: {native}"),
        }
        // Both forms' findings, natively from the stored values, are the webview's, and neither
        // reopens clean: the run is refused, never read as a current result.
        for case in saved.into_iter().chain([recorded]) {
            assert_eq!(native_findings(case, &builder), case["expected"], "{}", case["id"]);
            let findings = case["expected"]["findings"].as_array().unwrap();
            assert!(!findings.is_empty(), "{}: reopened clean", case["id"]);
            // The user is told the result predates the pressure elongation setting and must be
            // re-solved: the retired code and message, as its standing and its check, never the
            // unsupported or version-mismatch collapse (DEL-04-07).
            let retired = json!(open_pipe_stress_result_export::semantic_contract::SOURCE_PRESSURE_2_RETIRED_TEXT);
            assert!(findings.contains(&retired), "{}: {findings:?}", case["id"]);
            assert!(case["expected"]["check_findings"].as_array().unwrap().contains(&retired), "{}", case["id"]);
            for collapsed in ["SOURCE_NUMERICAL_CONTRACT_UNSUPPORTED", "ANALYSIS_SOURCE_CONTRACT_VERSION_MISMATCH"] {
                assert!(!findings.contains(&json!(collapsed)), "{}: {findings:?}", case["id"]);
            }
        }
        // The run and its source are pressure-2, and the source's reader refuses it by name.
        assert_eq!(verbatim["analysis_run"]["reproducibility"]["semantic_contract"]["id"], PRESSURE_2_ID, "{fixture}");
        let source: Value = serde_json::from_str(&read_text(&format!("{fixture}/{FIXTURE_SOURCE}"))).unwrap();
        assert_eq!(source["producer"]["semantic_contract_id"], PRESSURE_2_ID, "{fixture}");
        let refusal = open_pipe_stress_result_export::reader_verdict::route(&source).unwrap_err();
        assert!(refusal.starts_with("SOURCE_PRESSURE_2_RETIRED:"), "{fixture}: {refusal}");
    }
    std::fs::remove_dir_all(&dir).unwrap();
    assert_eq!(registry.pool().reserved_total(), 0);
}

// ---------------------------------------------------------------------------
// The connecting path: native Save / Record Run -> SQLite -> native reopen
// ---------------------------------------------------------------------------

// ---------------------------------------------------------------------------
// RT-A4 §10.4: a run recorded before RT-A4, through the native commands
// ---------------------------------------------------------------------------

const PRE_RT_A4_REPLIES: &str = "apps/desktop/src/test-support/native-reopen/native_reopen_pre_rt_a4_replies.json";
const PRE_RT_A4_REQUESTS: &str = "apps/desktop/src/test-support/native-reopen/native_reopen_pre_rt_a4_requests.json";
const PRE_RT_A4_CASE: &str = "saved-pre-rt-a4:preview-physics-2";

/// The connecting path the desktop uses for a run recorded before RT-A4: main's preview-physics-2
/// project (`recorded_pre_rt_a4_pf`, verbatim result and record, its model) stored in a real
/// store, opened by the native open, read through the native result commands on the restored
/// handle (each request the webview's historical panel sends, `native_reopen_pre_rt_a4_requests.json`,
/// written by `nativeReopenPreRtA4.session.test.tsx` with NATIVE_REOPEN_RECORD=1), and re-saved
/// from the handle. The handle holds the record's recorded table (host-established), reads S and
/// row semantics under it, and stays historical: the bare verdict is still the current reader's
/// refusal, a solve holding the same bytes reads under the current tables only, and re-save keeps
/// the stored texts. NATIVE_REOPEN_REPLIES_WRITE=1 rewrites `native_reopen_pre_rt_a4_replies.json`.
#[test]
fn a_run_recorded_before_rt_a4_reopens_through_the_native_commands() {
    use crate::native_persistence::tests::{repo_text, stringify_text};
    let host = ScriptedHost::normal();
    let (registry, gate) = gated(&host);
    let dir = scratch("reopen-pre-rt-a4");
    let path = dir.join("store.sqlite");
    let builder = builder_cases();
    let case = reopen_cases().into_iter().find(|case| case["id"] == PRE_RT_A4_CASE).expect("the corpus case");
    let (result, record) = saved_run(&case, &builder);
    // As the app's store holds a saved project: the values as JavaScript writes them.
    let js = |value: &Value| -> Value { serde_json::from_str(&stringify_text(&serde_json::to_string(value).unwrap())).unwrap() };
    let (result, record) = (js(&result), js(&record));
    let project = saved_project(&case);
    let project_id = crate::project_id_from_model(&project["model"]);
    {
        let (mut connection, _) = crate::open_project_store(&path).unwrap();
        crate::upsert_project(&mut connection, &project_id, &crate::project_name_from_model(&project["model"]), &project["model"], &project["editor_intents"],
            &project["proposal"], &project["selected_review_target"], &result, &record, &project["model_hash"], &project["project_envelope_hash"]).unwrap();
    }
    let stored = (column_text(&path, "SELECT mechanics_result_json FROM local_projects"), column_text(&path, "SELECT analysis_run_json FROM local_projects"));
    let variant = json!({"id": "openpipestress.result_semantics/0.3.0/preview-physics-2", "sha256": "1ccc9561cb4ce59d047f3dab7927a927c44a707efb3acb90e7b07a21b3bad0a2"});

    // The native open: restored, read under the record's table, with the webview's findings.
    let opened = native_open(&registry, &path, Some(&project_id)).unwrap();
    let run = &opened["stored_run"];
    assert_eq!(run["state"], "restored", "{run}");
    let handle = run["handle"].as_str().unwrap().to_string();
    assert_eq!(run["findings"]["recorded_table_read"], variant);
    for key in ["findings", "check_findings", "recorded_table_read", "historical_reader_findings", "run_id"] {
        assert_eq!(run["findings"][key], case["expected"][key], "{key}: the webview's reopen");
    }
    assert_eq!(run["recorded_dispatch"]["ok"], true, "{}", run["recorded_dispatch"]);
    assert_eq!(run["recorded_dispatch"]["route"], "preview_physics");
    assert_eq!(run["recorded_dispatch"]["binding"], variant);
    assert_eq!(registry.held_result(&handle).unwrap().recorded_table().map(|table| table.binding()), Some(variant.clone()), "the handle holds the record's table");

    // Current admission is unaffected: the bare verdict is the current reader's, under the current
    // table (not the record's), and it withholds the statement as before.
    let verdict = &crate::native_replay_tests::reply(&registry, crate::native_verdict::COMMAND, &json!({"jobId": handle}))["value"];
    assert_ne!(verdict["binding"], variant, "{verdict}");
    assert_eq!(verdict["standing"]["eligible"], false, "{verdict}");
    assert!(verdict["standing"]["findings"].as_array().unwrap().iter().any(|f| f == "SOURCE_PREVIEW_PHYSICS_FORMULATION_BASIS"), "{verdict}");

    // S and row semantics on the handle read under its table; a solve holding the same bytes holds no table.
    let summary = |job: &str| {
        let (raw, lease) = crate::result_summary::reserve(&registry, &body(&json!({"jobId": job, "modelJson": "null", "standing": null})), &headers(Some(INGRESS_ARGS_JSON_V1))).unwrap();
        let bytes = crate::result_summary::run(registry.clone(), raw, lease).unwrap();
        crate::result_planes::decode(&bytes).unwrap().header["tables"]["results_panel"]["family_counts"].clone()
    };
    let semantics = |job: &str| {
        let command = crate::result_detail::SEMANTICS_COMMAND;
        let (raw, lease) = crate::result_detail::reserve(&registry, &body(&json!({"jobId": job, "ordinals": [0, 1, 2, 3]})), &headers(Some(INGRESS_ARGS_JSON_V1)), command).unwrap();
        serde_json::from_str::<Value>(&crate::result_detail::run_semantics(registry.clone(), raw, lease).unwrap()).unwrap()
    };
    let restored_counts = summary(&handle);
    assert!(restored_counts["displacement"].as_u64().unwrap() > 0 && restored_counts["other"] != restored_counts["total"], "{restored_counts}");
    let restored_rows = semantics(&handle);
    assert!(restored_rows.as_array().unwrap().iter().all(|outcome| outcome["ok"] == true && !outcome["signature"].is_null()), "{restored_rows}");
    let solve = held(&registry, &gate, &stored.0, &stringify_text(&repo_text(REPLAY_MODEL)), "sparse_interactive", ResultCustody::Native);
    assert_eq!(registry.held_result(&solve).unwrap().recorded_table(), None, "a solve holds no recorded table");
    // The rows are the same under either table (only limitations, policy text and vocabulary moved):
    // what the current reader withholds is the statement (its dispatch), not its rows.
    assert_eq!(semantics(&solve), restored_rows, "the rows read alike under the current and the recorded table");
    assert!(registry.dispose_result(&solve).unwrap().released);

    // The webview historical panel's requests on the handle, answered by their actual commands.
    let requests: Value = serde_json::from_str(&std::fs::read_to_string(root().join(PRE_RT_A4_REQUESTS)).unwrap_or_else(|_| "{\"requests\":[]}".into())).unwrap();
    let answered: Vec<Value> = requests["requests"].as_array().unwrap().iter().map(|request| {
        let command = request["command"].as_str().unwrap();
        json!({"command": command, "args": request["args"], "reply": crate::native_replay_tests::reply(&registry, command, &with_handle(&request["args"], &handle))})
    }).collect();

    // Re-save from the handle keeps the stored texts byte for byte and the read under the table.
    // The unchanged re-save, against the submitted path's bytes (`resave_matches_legacy`).
    let base = opened["project_envelope_hash"]["value"].clone();
    let args = crate::stored_save::tests::resave_args(&opened, &crate::stored_save::tests::opened_fields(&opened), "save", base, Value::Null);
    let saved = crate::stored_save::tests::resave_matches_legacy(&registry, &path, &opened, &args, "pre-RT-A4 unchanged");
    assert_eq!(saved["restored"]["findings"]["recorded_table_read"], variant, "{saved}");
    assert_eq!(saved["restored"]["findings"]["findings"], case["expected"]["findings"], "the re-saved project's findings are unchanged");
    assert_eq!(column_text(&path, "SELECT mechanics_result_json FROM local_projects"), stored.0, "the stored result is kept");
    assert_eq!(column_text(&path, "SELECT analysis_run_json FROM local_projects"), stored.1, "the stored record is kept: no migration, no reseal");
    assert!(registry.dispose_result(&handle).unwrap().released);
    assert!(registry.held_result(&handle).is_err(), "disposal ends the held table with the handle");

    let document = json!({
        "document_kind": "swbpipe.desktop.native_reopen_pre_rt_a4_replies",
        "note": "Written by stored_custody_tests.rs from the actual commands on a real store holding main's preview-physics-2 run recorded before RT-A4 (`fixtures/persistence/recorded_pre_rt_a4_pf`, the reopen corpus's `saved-pre-rt-a4:preview-physics-2`): the native open and the historical panel's reads on the restored handle (written $HANDLE; the store's path $STORE); NATIVE_REOPEN_REPLIES_WRITE=1 rewrites it.",
        "case": PRE_RT_A4_CASE,
        "open": {"command": OPEN_COMMAND, "args": {"projectId": project_id}, "reply": {"ok": true, "body": "json", "value": webview_value(opened, &handle)}},
        "requests": answered,
    });
    let written = format!("{}\n", serde_json::to_string_pretty(&document).unwrap());
    let target = root().join(PRE_RT_A4_REPLIES);
    if std::env::var_os("NATIVE_REOPEN_REPLIES_WRITE").is_some() {
        std::fs::write(&target, &written).unwrap();
    }
    assert!(std::fs::read_to_string(&target).unwrap_or_default() == written, "the committed pre-RT-A4 reopen replies are the commands' replies (NATIVE_REOPEN_REPLIES_WRITE=1 rewrites them)");
    std::fs::remove_dir_all(&dir).unwrap();
    assert_eq!(registry.pool().reserved_total(), 0);
}

/// A restored handle holding `text`, read under `table`, as `stored_custody` restores one.
fn restored_under(registry: &SolveJobRegistry, text: &str, table: Option<crate::analysis_run_v03_validate::RecordedTable>) -> String {
    let lease = registry.acquire_result_parse(text.len() as u64).unwrap();
    let source = RestoredSource { kind: "saved_project_run", project_id: "invented:project".into(), recording_id: None, result_sha256: "invented".into(), record_sha256: None };
    registry.restore(registry.reset_epoch(), source, HeldResult::restored(text.to_string(), lease).read_under(table), None).unwrap()
}

/// A native reader's reply on its job: the response bytes, or the refusal's JSON.
fn reader_reply(registry: &SolveJobRegistry, command: &'static str, args: &Value) -> Result<Vec<u8>, String> {
    use crate::{result_detail, result_summary};
    let (body, headers) = (body(args), headers(Some(INGRESS_ARGS_JSON_V1)));
    let r = registry.clone();
    let outcome = match command {
        result_summary::COMMAND => result_summary::reserve(registry, &body, &headers).and_then(|(raw, lease)| result_summary::run(r, raw, lease)),
        result_detail::SEMANTICS_COMMAND => result_detail::reserve(registry, &body, &headers, command).and_then(|(raw, lease)| result_detail::run_semantics(r, raw, lease)).map(String::into_bytes),
        result_detail::ROWS_COMMAND => result_detail::reserve(registry, &body, &headers, command).and_then(|(raw, lease)| result_detail::run_rows(r, raw, lease)),
        result_detail::NAVIGATOR_COMMAND => result_detail::reserve(registry, &body, &headers, command).and_then(|(raw, lease)| result_detail::run_navigator(r, raw, lease)),
        result_detail::LOOKUP_COMMAND => result_detail::reserve(registry, &body, &headers, command).and_then(|(raw, lease)| result_detail::run_lookup(r, raw, lease)),
        other => panic!("not a reader under test: {other}"),
    };
    outcome.map_err(|error| serde_json::to_string(&error).unwrap())
}

/// RT-A4 §10.4 review F1: a reader takes the held bytes and the recorded table they are read
/// under as one snapshot. A disposal or a session reset between a reader's acquisition of its
/// share and its read (the test gate in `held_result`) must not change the table that read uses:
/// every native reader of the handle (S, row semantics, the rows page and its family filter, the
/// navigator, the lookup) answers exactly as an undisturbed handle under the same table does. Two
/// stored statements: main's preview-physics-2 run recorded before RT-A4 under its own variant
/// (read under it; its rows read alike under the current tables), and a current
/// preview-physics-2 statement whose record binds the Timoshenko variant, another identity (the
/// binding is refused, so every row is refused; under the current tables the rows would read).
/// Before the table was part of the share, the readers looked it up again in the registry after
/// acquiring the share; after a disposal that lookup found nothing and they read the current
/// tables, so S, semantics, rows and navigator differed here.
#[test]
fn a_disposal_or_reset_during_a_read_never_changes_the_recorded_table_it_reads() {
    use crate::analysis_run_v03_validate::RecordedTable;
    use crate::{result_detail, result_summary};
    use open_pipe_stress_result_export::recorded_tables::VARIANTS;
    use std::time::Duration;
    let pre_rt_a4 = std::fs::read_to_string(root().join("fixtures/persistence/recorded_pre_rt_a4_pf/preview_physics_2/preview_physics_connected_sparse.json")).unwrap();
    let current = std::fs::read_to_string(root().join("fixtures/results/preview_physics_connected_sparse.json")).unwrap();
    let (preview, timoshenko) = (RecordedTable::of(&VARIANTS[0]), RecordedTable::of(&VARIANTS[1]));
    assert_eq!((preview.id, timoshenko.id), (open_pipe_stress_result_export::semantic_contract::PREVIEW_PHYSICS_ID, open_pipe_stress_result_export::semantic_contract::PREVIEW_PHYSICS_TIMOSHENKO_ID));
    let family = json!({"text": "", "family": "displacement", "frame": "all", "case": "all"});
    let readers: [(&str, fn(&str, &Value) -> Value, bool); 5] = [
        (result_summary::COMMAND, |job, _| json!({"jobId": job, "modelJson": "null", "standing": null}), true),
        (result_detail::SEMANTICS_COMMAND, |job, _| json!({"jobId": job, "ordinals": (0..12).collect::<Vec<u64>>()}), true),
        (result_detail::ROWS_COMMAND, |job, family| json!({"jobId": job, "filter": family, "offset": 0, "limit": 50}), true),
        (result_detail::NAVIGATOR_COMMAND, |job, family| json!({"jobId": job, "filter": family, "probe": null}), true),
        (result_detail::LOOKUP_COMMAND, |job, _| json!({"jobId": job, "kinds": ["preview_intensified_bending_stress"], "match": "first"}), false),
    ];
    let mut failures = Vec::new();
    for (case, text, table, refused) in [("pre-RT-A4 under its variant", &pre_rt_a4, preview, false), ("refused: another identity's variant", &current, timoshenko, true)] {
        for (command, args, discriminates) in readers {
            for interleaving in ["disposal", "reset"] {
                let label = format!("{case}, {command}, {interleaving}");
                let host = ScriptedHost::normal();
                let (registry, _gate) = gated(&host);
                // An undisturbed handle under the table, and one under the current tables.
                let undisturbed = restored_under(&registry, text, Some(table));
                let expected = reader_reply(&registry, command, &args(&undisturbed, &family));
                let current_tables = restored_under(&registry, text, None);
                let unbound = reader_reply(&registry, command, &args(&current_tables, &family));
                let handle = restored_under(&registry, text, Some(table));
                assert_eq!((undisturbed.len(), current_tables.len()), (handle.len(), handle.len()), "{label}: the handles' replies compare byte for byte");
                let named = |reply: Result<Vec<u8>, String>, job: &str| -> Result<Vec<u8>, String> {
                    let swap = |bytes: &[u8]| bytes.windows(job.len()).enumerate().filter(|(_, w)| *w == job.as_bytes()).map(|(at, _)| at).collect::<Vec<_>>();
                    reply.map(|mut bytes| { for at in swap(&bytes) { bytes[at..at + job.len()].copy_from_slice("$".repeat(job.len()).as_bytes()); } bytes })
                        .map_err(|text| text.replace(job, &"$".repeat(job.len())))
                };
                let (expected, unbound) = (named(expected, &undisturbed), named(unbound, &current_tables));
                // The refused binding is what a current-table read would replace (review F1); the
                // run recorded before RT-A4 reads its rows alike under either table.
                if discriminates && refused {
                    assert_ne!(expected, unbound, "{label}: the reader's reply depends on the table it reads under");
                }
                if refused && command == result_detail::SEMANTICS_COMMAND {
                    let outcomes: Value = serde_json::from_slice(expected.as_ref().unwrap()).unwrap();
                    assert!(outcomes.as_array().unwrap().iter().all(|outcome| outcome["ok"] == false && outcome.to_string().contains("SOURCE_RECORDED_BINDING_IDENTITY")), "{label}: every row refused: {outcomes}");
                }
                let held = command_gate::hold(&registry, "held", false);
                let reader = std::thread::spawn({
                    let (registry, args) = (registry.clone(), args(&handle, &family));
                    move || reader_reply(&registry, command, &args)
                });
                assert!(held.0.wait_entered(1, Duration::from_secs(30)), "{label}: the reader acquired its share");
                if interleaving == "disposal" {
                    assert!(registry.dispose_result(&handle).unwrap().released, "{label}");
                } else {
                    assert!(registry.dispose_all_results().released_results >= 1, "{label}");
                }
                assert!(registry.held_result(&handle).is_err(), "{label}: the handle is gone while its reader reads");
                held.0.open();
                let got = named(reader.join().unwrap(), &handle);
                drop(held);
                if got != expected {
                    failures.push(format!("{label}: the read used another table than its share's"));
                }
                if interleaving == "disposal" {
                    registry.dispose_result(&undisturbed).unwrap();
                    registry.dispose_result(&current_tables).unwrap();
                }
                assert_eq!(registry.pool().reserved_total(), 0, "{label}: every share released");
            }
        }
    }
    assert!(failures.is_empty(), "{} of 20 interleavings differ:\n{}", failures.len(), failures.join("\n"));
}

/// RT-U4, with review F1 and F2: a restored result never holds or notes reader evidence
/// (`solve_jobs::ReaderEvidence`), under the current tables or a recorded one. Its standing reads
/// (F2's bare verdict) and even a passing `pressure` validation of its stored bytes leave none, so
/// no stored, restored or historical read stands in for a fresh solve's registration; and a solve
/// publication of the same bytes holds its own evidence only (none here), whatever the restored
/// handle read. The analysis-run builder never reads a restored handle (its preview, Record Run and
/// Save from the handle refuse one), so nothing could reuse such a note anyway.
#[test]
fn a_restored_result_never_holds_or_notes_reader_evidence() {
    use crate::analysis_run_v03_build::tests::verdict;
    let text = std::fs::read_to_string(root().join("fixtures/results/pressure_connected_ui_mechanics_sparse.json")).unwrap();
    let model = std::fs::read_to_string(root().join("fixtures/model_operations/exact_pressure_authoring_model.json")).unwrap();
    let host = ScriptedHost::normal();
    let (registry, gate) = gated(&host);
    let restored = restored_under(&registry, &text, None);
    // F2's restore reads the bare verdict first; then the registration's own validation, passing.
    let bare = verdict(&registry, &restored, None, None).unwrap();
    assert!(bare.contains("\"ok\":true"), "{bare}");
    let solve_model = serde_json::from_str::<Value>(&model).unwrap().to_string();
    assert_eq!(verdict(&registry, &restored, Some("pressure"), None).unwrap(), crate::solve_jobs::READER_PASSED);
    assert_eq!(verdict(&registry, &restored, Some("pressure"), Some(&solve_model)).unwrap(), crate::solve_jobs::READER_PASSED);
    assert!(!registry.held_result(&restored).unwrap().pressure_reader_passed(), "a restored result notes nothing");
    let solved = crate::native_verdict::tests::retained(&registry, &gate, &text);
    assert!(!registry.held_result(&solved).unwrap().pressure_reader_passed(), "a publication of the same bytes has no evidence of the restored handle's");
    assert_eq!(verdict(&registry, &solved, Some("pressure"), None).unwrap(), crate::solve_jobs::READER_PASSED);
    assert!(registry.held_result(&solved).unwrap().pressure_reader_passed());
    assert!(!registry.held_result(&restored).unwrap().pressure_reader_passed(), "nor the restored handle of the publication's");
    // The builder never reads the restored handle.
    let preview = json!({"jobId": restored, "inputManifest": {"manifest_ref": {"object_type": "InputManifest", "ref": "x"}, "manifest_sha256": "0".repeat(64), "canonical_bytes": "{}"}, "ruleCheckAggregate": null, "rulePackExclusions": []});
    let (raw, lease) = crate::analysis_run_v03_build::reserve(&registry, &body(&preview), &headers(Some(INGRESS_ARGS_JSON_V1))).unwrap();
    let refused = match crate::analysis_run_v03_build::run(registry.clone(), raw, lease) {
        Err(CommandError::Command(text)) => text,
        other => panic!("{other:?}"),
    };
    assert!(refused.contains("holds a restored stored result"), "{refused}");
    registry.dispose_result(&restored).unwrap();
    registry.dispose_result(&solved).unwrap();
    assert_eq!(registry.pool().reserved_total(), 0);
}

#[test]
fn matching_diagnostics_are_capped_before_the_header_is_allocated() {
    let host = ScriptedHost::normal();
    let (registry, _gate) = gated(&host);
    let diagnostic = json!({"source_annotation":{"source":RULE_PACK_REF_DIAGNOSTIC_SOURCE}, "message":"x".repeat(1024)});
    let record = json!({"analysis_run":{"diagnostics":vec![diagnostic; 5000]}});
    let ((header, omitted, held), measured) = crate::ingress::counting::measure(|| record_header(&crate::stored_read::NativeLeaseMemory::unseeded(&registry), &record).unwrap());
    assert!(header.is_null());
    assert!(omitted.unwrap() > RECORD_HEADER_LIMIT_BYTES);
    assert!(held.is_none());
    assert!(measured.peak_priced < 64 * 1024, "omission cloned diagnostics: {measured:?}");
    assert_eq!(registry.pool().reserved_total(), 0);
}

#[test]
fn the_header_cap_includes_wrapper_and_escaped_key_bytes() {
    let host = ScriptedHost::normal();
    let (registry, _gate) = gated(&host);
    let mut record = json!({"\"\\\n": ""});
    let (header, omitted, held) = record_header(&crate::stored_read::NativeLeaseMemory::unseeded(&registry), &record).unwrap();
    assert!(omitted.is_none());
    let overhead = serde_json::to_vec(&header).unwrap().len();
    drop((header, held));
    record["\"\\\n"] = json!("x".repeat(RECORD_HEADER_LIMIT_BYTES as usize - overhead));
    let (header, omitted, held) = record_header(&crate::stored_read::NativeLeaseMemory::unseeded(&registry), &record).unwrap();
    assert!(omitted.is_none());
    assert_eq!(serde_json::to_vec(&header).unwrap().len() as u64, RECORD_HEADER_LIMIT_BYTES);
    drop((header, held));
    let text = format!("{}x", record["\"\\\n"].as_str().unwrap());
    record["\"\\\n"] = json!(text);
    let (header, omitted, held) = record_header(&crate::stored_read::NativeLeaseMemory::unseeded(&registry), &record).unwrap();
    assert!(header.is_null() && held.is_none());
    assert_eq!(omitted, Some(RECORD_HEADER_LIMIT_BYTES + 1));
    assert_eq!(registry.pool().reserved_total(), 0);
}

use crate::command_ingress::test_support::headers;
use crate::command_ingress::INGRESS_ARGS_JSON_V1;
use crate::memory_pool::test_host::ScriptedHost;
use crate::native_persistence::tests::{cases as persistence_cases, held, native_record, native_request, native_save, scratch, stored_project, unlimited, Case};
use crate::native_verdict::tests::gated;
use crate::solve_jobs::{ResultCustody, ResultOrigin};
use rusqlite::Connection;
use std::path::Path;

fn body(args: &Value) -> InvokeBody {
    InvokeBody::Raw(serde_json::to_vec(args).unwrap())
}

fn text_of(error: CommandError<String>) -> String {
    match error {
        CommandError::Command(text) | CommandError::Response(text) => text,
        CommandError::Ingress(error) => format!("INGRESS: {error:?}"),
    }
}

/// The project open's two steps in this thread; its reply as the webview reads it (a JSON body).
pub(crate) fn native_open(registry: &SolveJobRegistry, path: &Path, project_id: Option<&str>) -> Result<Value, String> {
    let epoch = registry.reset_epoch();
    let (raw, lease) = reserve(registry, &body(&json!({"projectId": project_id})), &headers(Some(INGRESS_ARGS_JSON_V1)), OPEN_COMMAND).map_err(text_of)?;
    let path = path.to_path_buf();
    run_open(registry, move || Ok(path), raw, lease, epoch).map(reply_json).map_err(text_of)
}

/// The recorded run's reopen, two steps in this thread.
pub(crate) fn native_read(registry: &SolveJobRegistry, path: &Path, project_id: &str, recording_id: &str) -> Result<Value, String> {
    let epoch = registry.reset_epoch();
    let (raw, lease) = reserve(registry, &body(&json!({"projectId": project_id, "recordingId": recording_id})), &headers(Some(INGRESS_ARGS_JSON_V1)), RUN_COMMAND).map_err(text_of)?;
    let path = path.to_path_buf();
    run_read(registry, move || Ok(path), raw, lease, epoch).map(reply_json).map_err(text_of)
}

/// A reply's JSON body (`tauri::ipc::Response` holds it as text).
pub(crate) fn reply_json(reply: tauri::ipc::Response) -> Value {
    use tauri::ipc::IpcResponse;
    let tauri::ipc::InvokeResponseBody::Json(text) = reply.body().unwrap() else { panic!("the reply is a JSON body") };
    serde_json::from_str(&text).unwrap()
}

fn column_text(path: &Path, sql: &str) -> String {
    Connection::open(path).unwrap().query_row(sql, [], |row| row.get(0)).unwrap()
}

pub(crate) fn file_digest(path: &Path) -> String {
    hex(&sha256_in_place(&std::fs::read(path).unwrap()))
}

/// The detail rows command on a handle: the unfiltered first page's total.
fn rows_total(registry: &SolveJobRegistry, handle: &str) -> u64 {
    let args = json!({"jobId": handle, "filter": {}, "offset": 0, "limit": 1});
    let (raw, lease) = crate::result_detail::reserve(registry, &body(&args), &headers(Some(INGRESS_ARGS_JSON_V1)), crate::result_detail::ROWS_COMMAND).unwrap();
    let bytes = crate::result_detail::run_rows(registry.clone(), raw, lease).unwrap();
    assert_eq!(&bytes[..8], crate::result_detail::MAGIC);
    let length = u64::from_le_bytes(bytes[8..16].try_into().unwrap()) as usize;
    let header: Value = serde_json::from_slice(&bytes[16..16 + length]).unwrap();
    header["total"].as_u64().unwrap()
}

/// S on a handle with no model and no standing, as the historical panel reads it.
fn summary_rows(registry: &SolveJobRegistry, handle: &str) -> u64 {
    let args = json!({"jobId": handle, "modelJson": "null", "standing": null});
    let (raw, lease) = crate::result_summary::reserve(registry, &body(&args), &headers(Some(INGRESS_ARGS_JSON_V1))).unwrap();
    let bytes = crate::result_summary::run(registry.clone(), raw, lease).unwrap();
    let length = u64::from_le_bytes(bytes[8..16].try_into().unwrap()) as usize;
    let header: Value = serde_json::from_slice(&bytes[16..16 + length]).unwrap();
    header["row_count"].as_u64().unwrap()
}

/// What every restored handle must hold: the stored texts exactly, its
/// stored origin, no solve digests, readable rows; and every fresh
/// persistence route refuses it.
fn check_restored(registry: &SolveJobRegistry, case: &Case, path: &Path, handle: &str, result_sql: &str, record_sql: &str) {
    let stored_result = column_text(path, result_sql);
    let stored_record = column_text(path, record_sql);
    assert!(handle.starts_with(crate::solve_jobs::RESTORED_HANDLE_PREFIX), "{handle}");
    assert_eq!(registry.held_result(handle).unwrap().text(), stored_result, "{}: the held bytes are the stored result", case.id);
    assert_eq!(registry.restored_record(handle).unwrap().text(), stored_record, "{}: the held record is the stored record", case.id);
    assert!(registry.custody_binding(handle).is_none(), "a restored result has no solve custody");
    match registry.result_origin(handle) {
        Some(ResultOrigin::Restored(source)) => {
            assert_eq!(source.result_sha256, hex(&sha256_in_place(stored_result.as_bytes())));
            assert_eq!(source.record_sha256.as_deref(), Some(hex(&sha256_in_place(stored_record.as_bytes()))).as_deref());
        }
        other => panic!("{other:?}"),
    }
    let rows = serde_json::from_str::<Value>(&stored_result).unwrap()["results"].as_array().map_or(0, Vec::len) as u64;
    assert_eq!(rows_total(registry, handle), rows, "{}: paged rows read the restored bytes", case.id);
    assert_eq!(summary_rows(registry, handle), rows, "{}: S reads the restored bytes", case.id);
    // Fresh persistence refuses it, whatever the request names (the solve's own intake included).
    let before = file_digest(path);
    let refused = native_record(registry, path, &case.record_args(handle, native_request(None)), None).unwrap_err();
    assert!(refused.starts_with(crate::native_persistence::CUSTODY) && refused.contains("restored"), "{refused}");
    let refused = native_save(registry, path, &case.save_args(handle, "save", Value::Null, Value::Null), &unlimited()).unwrap_err();
    assert!(refused.starts_with(crate::native_persistence::CUSTODY) && refused.contains("restored"), "{refused}");
    assert_eq!(file_digest(path), before, "nothing was written");
    // No fresh transient record is previewed over it.
    let args = json!({"jobId": handle, "inputManifest": case.case["input_manifest"], "ruleCheckAggregate": case.case["rule_check_aggregate"], "rulePackExclusions": []});
    let (raw, lease) = crate::analysis_run_v03_build::reserve(registry, &body(&args), &headers(Some(INGRESS_ARGS_JSON_V1))).unwrap();
    let refused = text_of(crate::analysis_run_v03_build::run(registry.clone(), raw, lease).unwrap_err());
    assert!(refused.starts_with(crate::analysis_run_v03_build::PREVIEW_READ_FAILED), "{refused}");
    // The take refuses it; the bounded C2 copy reads it at or under 64 MiB.
    assert!(registry.take_result(handle).is_err());
    assert_eq!(registry.copy_result_within(handle, crate::solve_jobs::MAX_DISPLAYABLE_RESULT_BYTES).unwrap(), stored_result.as_bytes());
    assert!(registry.release_full_copy(handle).unwrap());
    let (copy, _lease) = registry.copy_restored_record_within(handle, crate::solve_jobs::MAX_DISPLAYABLE_RESULT_BYTES).unwrap();
    assert_eq!(copy, stored_record.as_bytes());
}

/// Every persistence case: the native Save stores the run; after the job is
/// gone and the session reset, the native open restores the stored bytes
/// into native custody with the findings the legacy open's values give.
#[test]
fn a_native_save_reopens_into_native_custody_after_a_reset() {
    let host = ScriptedHost::normal();
    let (registry, gate) = gated(&host);
    let dir = scratch("reopen-save");
    for case in &persistence_cases() {
        let name = case.id.replace(|c: char| !c.is_ascii_alphanumeric(), "-");
        let path = dir.join(format!("{name}.sqlite"));
        let job = held(&registry, &gate, &case.text, &case.intake, &case.mode, ResultCustody::Native);
        let saved = native_save(&registry, &path, &case.save_args(&job, "create", Value::Null, Value::Null), &unlimited()).unwrap_or_else(|e| panic!("{}: {e}", case.id));
        assert_eq!(saved["result"]["outcome"], "saved");
        registry.dispose_all_results();
        assert_eq!(registry.pool().reserved_total(), 0);
        let before = file_digest(&path);
        let project_id = case.model()["project"]["id"].as_str().unwrap();
        let opened = native_open(&registry, &path, Some(project_id)).unwrap_or_else(|e| panic!("{}: {e}", case.id));
        assert_eq!(file_digest(&path), before, "{}: opening wrote nothing", case.id);
        let run = &opened["stored_run"];
        assert_eq!(run["state"], "restored", "{}: {run}", case.id);
        assert_eq!(run["origin"], "restored_saved_run");
        for absent in ["mechanics_result", "analysis_run"] {
            assert!(opened.get(absent).is_none(), "the reply carries no {absent}");
        }
        let text = serde_json::to_string(&opened).unwrap();
        assert!(!text.contains("\"result_refs\":["), "{}: no ResultRef crosses", case.id);
        assert!(run["record_header"]["result_ref_count"].as_u64().is_some());
        let handle = run["handle"].as_str().unwrap();
        check_restored(&registry, case, &path, handle, "SELECT mechanics_result_json FROM local_projects", "SELECT analysis_run_json FROM local_projects");
        // The findings are those of the legacy open's values (whose TypeScript reading is the oracle above).
        let legacy = crate::open_project_in_store(path.clone(), Some(project_id)).unwrap().unwrap();
        let legacy_json = serde_json::to_value(&legacy).unwrap();
        let project = SavedProject {
            model: &legacy_json["model"],
            editor_intents: &legacy_json["editor_intents"],
            proposal: &legacy_json["proposal"],
            selected_review_target: &legacy_json["selected_review_target"],
            model_hash: &legacy_json["model_hash"],
            project_envelope_hash: &legacy_json["project_envelope_hash"],
        };
        let (mut result, record) = (legacy_json["mechanics_result"].clone(), legacy_json["analysis_run"].clone());
        let mut expected = saved_run_findings(&project, &mut result, &record).unwrap();
        saved_run_validation(&mut expected, &mut result, &record);
        assert_eq!(run["findings"], serde_json::to_value(&expected).unwrap(), "{}", case.id);
        assert!(!expected.findings.iter().any(|finding| finding.contains("MISMATCH")), "{}: a fresh save reopens clean: {:?}", case.id, expected.findings);
        for key in ["summary", "model", "editor_intents", "proposal", "selected_review_target", "model_hash", "project_envelope_hash", "model_document_version"] {
            assert_eq!(opened[key], legacy_json[key], "{}: {key} as open_local_project returns it", case.id);
        }
        assert!(registry.dispose_result(handle).unwrap().released);
        assert!(registry.dispose_result(handle).map(|disposal| !disposal.released).unwrap_or(true), "released once");
        assert!(registry.held_result(handle).is_err(), "no disposed handle resurrects");
    }
    std::fs::remove_dir_all(&dir).unwrap();
    assert_eq!(registry.pool().reserved_total(), 0, "every lease ended");
}

/// Every persistence case: the native Record Run stores the run; the native
/// read restores it after every integrity check of `read_analysis_run`.
#[test]
fn a_native_record_run_reopens_into_native_custody_after_a_reset() {
    let host = ScriptedHost::normal();
    let (registry, gate) = gated(&host);
    let dir = scratch("reopen-record");
    for case in &persistence_cases() {
        let name = case.id.replace(|c: char| !c.is_ascii_alphanumeric(), "-");
        let path = dir.join(format!("{name}.sqlite"));
        stored_project(&path, case.project_id(), case.model());
        let job = held(&registry, &gate, &case.text, &case.intake, &case.mode, ResultCustody::Native);
        let outcome = native_record(&registry, &path, &case.record_args(&job, native_request(None)), None).unwrap_or_else(|e| panic!("{}: {e}", case.id));
        let recording_id = outcome["run"]["recording_id"].as_str().unwrap().to_string();
        registry.dispose_all_results();
        let before = file_digest(&path);
        let read = native_read(&registry, &path, case.project_id(), &recording_id).unwrap_or_else(|e| panic!("{}: {e}", case.id));
        assert_eq!(file_digest(&path), before, "{}: reading wrote nothing", case.id);
        let restored = &read["restored"];
        assert_eq!(restored["origin"], "restored_recorded_run");
        let legacy = crate::analysis_runs::read_run_in_store(&path, case.project_id(), &recording_id).unwrap();
        assert_eq!(read["run"], serde_json::to_value(&legacy.run).unwrap());
        assert_eq!(read["state"], serde_json::to_value(&legacy.state).unwrap());
        assert_eq!(read["input_manifest_canonical"], json!(legacy.input_manifest_canonical));
        assert!(read.get("result_json").is_none() && read.get("record").is_none());
        let handle = restored["handle"].as_str().unwrap();
        let sql = |column: &str| format!("SELECT {column} FROM analysis_runs WHERE recording_id = '{recording_id}'");
        check_restored(&registry, case, &path, handle, &sql("result_json"), &sql("run_record_json"));
        let context = RecordedRead {
            state_id: &legacy.state.state_id,
            state_project_id: &legacy.state.project_id,
            state_model_hash: &legacy.state.model_hash,
            run_state_id: &legacy.run.state_id,
            producer_run_id: &legacy.run.producer_run_id,
            run_record_hash: &legacy.run.run_record_hash,
        };
        let mut result: Value = serde_json::from_str(&legacy.result_json).unwrap();
        let manifest: Value = serde_json::from_str(&legacy.input_manifest_canonical).unwrap();
        let mut expected = recorded_run_findings(&context, Some(&mut result), Some(&manifest), &legacy.record);
        recorded_run_validation(&mut expected, &context, &mut result, Some(&manifest), &legacy.record);
        assert_eq!(restored["findings"], serde_json::to_value(&expected).unwrap(), "{}", case.id);
        assert!(!expected.findings.iter().any(|finding| finding.contains("MISMATCH")), "{}: {:?}", case.id, expected.findings);
        assert!(registry.dispose_result(handle).unwrap().released);
    }
    std::fs::remove_dir_all(&dir).unwrap();
    assert_eq!(registry.pool().reserved_total(), 0);
}

/// The first persistence case with at least one row, saved and recorded natively on one store.
pub(crate) fn stored_case(registry: &SolveJobRegistry, gate: &crate::solve_worker::test_support::Gate, path: &Path) -> (Case, String) {
    let case = persistence_cases().into_iter().next().unwrap();
    let job = held(registry, gate, &case.text, &case.intake, &case.mode, ResultCustody::Native);
    let saved = native_save(registry, path, &case.save_args(&job, "create", Value::Null, Value::Null), &unlimited()).unwrap();
    let base = saved["project_envelope_hash"]["value"].clone();
    let mut request = native_request(None);
    request["expected_base"] = base;
    let outcome = native_record(registry, path, &case.record_args(&job, request), None).unwrap();
    registry.dispose_all_results();
    (case, outcome["run"]["recording_id"].as_str().unwrap().to_string())
}

#[test]
fn both_reopen_headers_hold_their_leases_until_reply_serialization_ends() {
    let host = ScriptedHost::normal();
    let (registry, gate) = gated(&host);
    let dir = scratch("reopen-header-lease");
    let path = dir.join("store.sqlite");
    let (case, recording_id) = stored_case(&registry, &gate, &path);
    let project_id = case.project_id();
    let epoch = registry.reset_epoch();
    let opened = open_project_in_store(&crate::stored_read::NativeLeaseMemory::unseeded(&registry), path.clone(), Some(project_id), epoch).unwrap().unwrap();
    registry.dispose_all_results();
    assert!(registry.pool().reserved_total() > 0, "project header outlived its lease");
    let (text, response_lease) = reply(&crate::stored_read::NativeLeaseMemory::unseeded(&registry), &opened).unwrap();
    drop((text, response_lease));
    assert!(registry.pool().reserved_total() > 0);
    drop(opened);
    assert_eq!(registry.pool().reserved_total(), 0);
    let read = read_run_in_store(&crate::stored_read::NativeLeaseMemory::unseeded(&registry), path.clone(), project_id, &recording_id, registry.reset_epoch()).unwrap();
    registry.dispose_all_results();
    assert!(registry.pool().reserved_total() > 0, "recorded header outlived its lease");
    let (text, response_lease) = reply(&crate::stored_read::NativeLeaseMemory::unseeded(&registry), &read).unwrap();
    drop((text, response_lease));
    assert!(registry.pool().reserved_total() > 0);
    drop(read);
    assert_eq!(registry.pool().reserved_total(), 0);
    std::fs::remove_dir_all(dir).unwrap();
}

/// #51's withholding stays on the legacy whole-value reads (lowered seam);
/// a run above the old limit is held natively, by its lengths alone never withheld.
#[test]
fn the_old_display_limit_withholds_only_the_legacy_reads() {
    let host = ScriptedHost::normal();
    let (registry, gate) = gated(&host);
    let dir = scratch("reopen-limit");
    let path = dir.join("store.sqlite");
    let (case, recording_id) = stored_case(&registry, &gate, &path);
    let project_id = case.model()["project"]["id"].as_str().unwrap();
    let connection = Connection::open(&path).unwrap();
    let lowered = 16;
    let legacy = crate::load_project_within(&connection, Some(project_id), lowered).unwrap().unwrap();
    assert!(legacy.withheld.is_some() && legacy.mechanics_result.is_null(), "the legacy open withholds above the lowered limit");
    let refused = crate::analysis_runs::read_run_in_store_within(&path, project_id, &recording_id, &crate::stored_read::UnmeteredReadMemory, lowered).unwrap_err();
    assert!(refused.starts_with(crate::solve_jobs::STORED_RESULT_TOO_LARGE_CODE), "{refused}");
    let opened = native_open(&registry, &path, Some(project_id)).unwrap();
    assert_eq!(opened["stored_run"]["state"], "restored");
    assert!(opened["stored_run"]["result_bytes"].as_u64().unwrap() > lowered);
    let read = native_read(&registry, &path, project_id, &recording_id).unwrap();
    assert!(read["restored"]["result_bytes"].as_u64().unwrap() > lowered);
    registry.dispose_all_results();
    std::fs::remove_dir_all(&dir).unwrap();
    assert_eq!(registry.pool().reserved_total(), 0);
}

/// The pool refuses the held bytes' leases: the project opens with its model
/// editable and its run refused by name, nothing loaded, held or written; the
/// recorded run's read is the pool's named refusal. Every lease ends.
#[test]
fn a_pool_refusal_keeps_the_model_editable_and_the_store_untouched() {
    use crate::memory_pool::PressureLevel;
    const GIB: u64 = 1 << 30;
    let host = ScriptedHost::with(Some(256 * GIB), Some(1024 * GIB), PressureLevel::Normal);
    let (registry, gate) = gated(&host);
    registry.configure_pool(192 * GIB, 64 * GIB, false).unwrap();
    let dir = scratch("reopen-pool");
    let path = dir.join("store.sqlite");
    let (case, recording_id) = stored_case(&registry, &gate, &path);
    let project_id = case.model()["project"]["id"].as_str().unwrap();
    let result_bytes = column_text(&path, "SELECT mechanics_result_json FROM local_projects").len() as u64;
    // A budget the arguments fit and the held result's envelope does not.
    let budget = (crate::ingress::allocation_envelope(result_bytes).unwrap() - 1).max(64 * 1024);
    registry.configure_pool(192 * GIB, budget, false).unwrap();
    let before = file_digest(&path);
    let opened = native_open(&registry, &path, Some(project_id)).unwrap();
    let run = &opened["stored_run"];
    assert_eq!(run["state"], "refused", "{run}");
    assert_eq!(run["code"], RESTORE_REFUSED);
    assert!(run["message"].as_str().unwrap().contains(crate::stored_read::STORE_READ_MEMORY_UNAVAILABLE), "{run}");
    assert_eq!(run["result_bytes"].as_u64().unwrap(), result_bytes);
    assert!(opened["model"].is_object() && opened["model_document_version"].is_object(), "the model opens for editing");
    assert_eq!(registry.pool_status().retained_results, 0, "nothing is held");
    let refused = native_read(&registry, &path, project_id, &recording_id).unwrap_err();
    assert!(refused.contains(crate::stored_read::STORE_READ_MEMORY_UNAVAILABLE), "{refused}");
    assert_eq!(file_digest(&path), before, "the stored evidence is untouched");
    registry.configure_pool(192 * GIB, 64 * GIB, false).unwrap();
    std::fs::remove_dir_all(&dir).unwrap();
    assert_eq!(registry.pool().reserved_total(), 0, "every lease ended");
}

/// The window's first read of a restored saved run (`restoredNativeResult`): the verdict with no model;
/// a refusal as Tauri delivers it (the serialized `CommandError`).
fn restored_verdict(registry: &SolveJobRegistry, handle: &str) -> Result<Value, String> {
    crate::native_verdict::reserve(registry, &body(&json!({"jobId": handle})), &headers(Some(INGRESS_ARGS_JSON_V1)))
        .and_then(|(raw, lease)| crate::native_verdict::run(registry.clone(), raw, lease))
        .map(|text| serde_json::from_str(&text).unwrap())
        .map_err(|error| serde_json::to_string(&error).unwrap())
}

/// Its second: S with no model and the historical standing read without one; its row count.
fn restored_summary(registry: &SolveJobRegistry, handle: &str, findings: &Value) -> Result<u64, String> {
    let args = json!({"jobId": handle, "modelJson": "null", "standing": {"eligible": false, "findings": findings, "withoutModel": true}});
    crate::result_summary::reserve(registry, &body(&args), &headers(Some(INGRESS_ARGS_JSON_V1)))
        .and_then(|(raw, lease)| crate::result_summary::run(registry.clone(), raw, lease))
        .map(|bytes| {
            let length = u64::from_le_bytes(bytes[8..16].try_into().unwrap()) as usize;
            serde_json::from_slice::<Value>(&bytes[16..16 + length]).unwrap()["row_count"].as_u64().unwrap()
        })
        .map_err(|error| serde_json::to_string(&error).unwrap())
}

/// DEL-02-05 REQ-028, VER-005: a saved run restored at open whose read is then refused, because
/// another holder took the pool between the restore and the reads (a lease taken here, as a
/// running solve's worker grows its reservation: the reads' own memory admission, the one
/// ordinary route found), leaves the store as it was. The window's reads are made as
/// `restoredNativeResult` makes them (the verdict with no model, then S with no model and the
/// historical standing); on the refusal it releases the handle (`dispose_preview_mechanics_result`)
/// and opens the model for editing (`STORED-RESULT-READ-FAILED`). Once the other holder lets go,
/// the same project opened again is restored and both reads succeed. The store is compared before
/// and after by the digest of its file and of its write-ahead log, and by every row of every table:
/// a failed read, a release or a reopen that wrote to the store or changed a stored byte fails
/// those comparisons.
#[test]
fn a_read_refused_after_the_restore_by_another_holder_leaves_the_store_untouched_and_a_later_open_reads() {
    use crate::memory_pool::PressureLevel;
    const GIB: u64 = 1 << 30;
    let host = ScriptedHost::with(Some(256 * GIB), Some(1024 * GIB), PressureLevel::Normal);
    let (registry, gate) = gated(&host);
    registry.configure_pool(192 * GIB, 64 * GIB, false).unwrap();
    let (verdict, summary) = (restored_verdict, restored_summary);
    let dir = scratch("reopen-read-refused");
    let path = dir.join("store.sqlite");
    let (case, _recording) = stored_case(&registry, &gate, &path);
    let project_id = case.model()["project"]["id"].as_str().unwrap().to_string();
    let wal = dir.join("store.sqlite-wal");
    let store = || (file_digest(&path), std::fs::read(&wal).ok().filter(|log| !log.is_empty()).map(|log| hex(&sha256_in_place(&log))), store_content(&path));
    let before = store();
    assert!(before.2.iter().any(|(name, rows)| name == "rows of local_projects" && rows.contains(&project_id)), "the project and its run are stored");

    // The open restores the run, and the window's first read succeeds.
    let opened = native_open(&registry, &path, Some(&project_id)).unwrap();
    assert_eq!(opened["stored_run"]["state"], "restored", "{}", opened["stored_run"]);
    let handle = opened["stored_run"]["handle"].as_str().unwrap().to_string();
    let dispatch = verdict(&registry, &handle).unwrap();
    let findings = dispatch["standing"]["findings"].clone();
    // Another holder takes what the pool has left: the summary read is refused by the pool, and so
    // would the verdict be, had it come after.
    registry.configure_pool(4 * GIB, 4 * GIB, false).unwrap();
    let other = registry.acquire_result_parse(4 * GIB - registry.pool().reserved_total() - 1024).unwrap();
    let refused = summary(&registry, &handle, &findings).unwrap_err();
    assert!(refused.contains("\"code\":\"RESOURCE_UNAVAILABLE\"") && refused.contains("pool_exhausted"), "{refused}");
    let refused = verdict(&registry, &handle).unwrap_err();
    assert!(refused.contains("\"code\":\"RESOURCE_UNAVAILABLE\""), "{refused}");
    // The window releases the handle: nothing of the run stays held.
    assert!(registry.dispose_result(&handle).unwrap().released);
    assert!(registry.held_result(&handle).is_err(), "the run is no longer held");
    assert_eq!(registry.pool().reserved_total(), other.bytes(), "only the other holder's lease remains");
    assert!(store() == before, "the refused read and the release leave the store as it was");

    // The other holder lets go; the same project opened again reads normally.
    drop(other);
    registry.configure_pool(192 * GIB, 64 * GIB, false).unwrap();
    let again = native_open(&registry, &path, Some(&project_id)).unwrap();
    assert_eq!(again["stored_run"]["state"], "restored", "{}", again["stored_run"]);
    let handle = again["stored_run"]["handle"].as_str().unwrap().to_string();
    let dispatch = verdict(&registry, &handle).unwrap();
    assert!(summary(&registry, &handle, &dispatch["standing"]["findings"]).unwrap() > 0, "the summary reads the stored rows");
    registry.dispose_all_results();
    assert!(store() == before, "the later open leaves the store as it was");
    std::fs::remove_dir_all(&dir).unwrap();
    assert_eq!(registry.pool().reserved_total(), 0, "every lease ended");
}

/// DEL-02-05 REQ-028, VER-005, route B for a stored run whose read failed at open: the window then holds
/// no run (its handle released, no name kept: `workspaceSession.ts` sends none), and File > Save as New
/// Local Project under the stored id, then Replace, is a create with the confirmed revision, no result and
/// no name. The store refuses it and keeps the run: for the unchanged model as the same model's run
/// (STORED-RUN-NOT-REPLACED), and after one edit as a run this session does not hold (STORED-RUN-NOT-HELD).
/// The read is refused as in the test above (another holder takes the pool between the restore and the
/// reads). Both stored run columns, the digest of the store's file and of its write-ahead log, and every
/// row are compared with a copy taken before the open. The other end of the rule, last: the same
/// Replace of the edited model that names the stored run (the name the restore reported) IS written,
/// putting nothing in the run's place. That is why the window must name no run after a failed read: it
/// released the run and does not hold it.
#[test]
fn a_run_whose_read_failed_at_open_is_kept_by_the_store_at_save_as_new_then_replace() {
    use crate::memory_pool::PressureLevel;
    use crate::stored_run_guard::{STORED_RUN_NOT_HELD, STORED_RUN_NOT_REPLACED};
    const GIB: u64 = 1 << 30;
    let host = ScriptedHost::with(Some(256 * GIB), Some(1024 * GIB), PressureLevel::Normal);
    let (registry, gate) = gated(&host);
    registry.configure_pool(192 * GIB, 64 * GIB, false).unwrap();
    let dir = scratch("reopen-read-refused-save-as-new");
    let path = dir.join("store.sqlite");
    let (case, _recording) = stored_case(&registry, &gate, &path);
    let model = case.model().clone();
    let project_id = model["project"]["id"].as_str().unwrap().to_string();
    let wal = dir.join("store.sqlite-wal");
    let columns = || -> (String, String) {
        Connection::open(&path).unwrap().query_row("SELECT mechanics_result_json, analysis_run_json FROM local_projects WHERE project_id = ?1", [&project_id], |row| Ok((row.get(0)?, row.get(1)?))).unwrap()
    };
    let store = || (columns(), file_digest(&path), std::fs::read(&wal).ok().filter(|log| !log.is_empty()).map(|log| hex(&sha256_in_place(&log))), store_content(&path));
    let before = store();
    assert!(before.0 .0 != "null" && before.0 .1 != "null", "the project stores a result and a record");

    // The open restores the run; its read is refused; the window releases the handle.
    let opened = native_open(&registry, &path, Some(&project_id)).unwrap();
    assert_eq!(opened["stored_run"]["state"], "restored", "{}", opened["stored_run"]);
    let handle = opened["stored_run"]["handle"].as_str().unwrap().to_string();
    registry.configure_pool(4 * GIB, 4 * GIB, false).unwrap();
    let other = registry.acquire_result_parse(4 * GIB - registry.pool().reserved_total() - 1024).unwrap();
    let refused = restored_verdict(&registry, &handle).unwrap_err();
    assert!(refused.contains("\"code\":\"RESOURCE_UNAVAILABLE\""), "{refused}");
    assert!(registry.dispose_result(&handle).unwrap().released);
    drop(other);
    registry.configure_pool(192 * GIB, 64 * GIB, false).unwrap();

    // Save as New Local Project under the stored id, then Replace: a create with the confirmed revision,
    // no result and no name, of the unchanged model and of the model after one edit.
    let revision = || {
        let (connection, _) = crate::open_project_store(&path).unwrap();
        let entry = crate::stored_project_entry(&connection, &project_id).unwrap().unwrap();
        crate::stored_revision(&connection, &entry).unwrap()
    };
    let write = |model: &Value, confirmed: Option<String>, held: Option<&crate::stored_run_guard::StoredRunName>| {
        crate::create_project_in_store_within(path.clone(), model.clone(), None, None, None, None, None, None, None, confirmed, held, &crate::stored_read::UnmeteredReadMemory)
    };
    let create = |model: &Value, confirmed: Option<String>| write(model, confirmed, None).map(|_| ()).unwrap_err();
    let asked = create(&model, None);
    assert!(asked.starts_with("PROJECT-ID-EXISTS: "), "the Replace prompt opens first: {asked}");
    let unchanged = create(&model, Some(revision()));
    assert!(unchanged.starts_with(&format!("{STORED_RUN_NOT_REPLACED}: Not saved. Project `{project_id}` holds a stored run of this same model, and this save carries no result")), "{unchanged}");
    assert!(store() == before, "unchanged model: the stored run and the store are as they were");
    let mut edited = model.clone();
    edited["project"]["name"] = json!("Invented project, edited");
    let edited_refusal = create(&edited, Some(revision()));
    assert!(edited_refusal.starts_with(&format!("{STORED_RUN_NOT_HELD}: Not saved. Project `{project_id}` holds a stored run that is not the run this session holds, and this save carries no result")), "{edited_refusal}");
    assert!(store() == before, "after an edit: the stored run and the store are as they were");

    // The same project opened again reads its run.
    let again = native_open(&registry, &path, Some(&project_id)).unwrap();
    assert_eq!(again["stored_run"]["state"], "restored");
    let handle = again["stored_run"]["handle"].as_str().unwrap().to_string();
    let dispatch = restored_verdict(&registry, &handle).unwrap();
    assert!(restored_summary(&registry, &handle, &dispatch["standing"]["findings"]).unwrap() > 0);
    registry.dispose_all_results();
    assert!(store() == before, "the later open leaves the store as it was");

    // The other end: the edited model's Replace naming the stored run (the restore's name for it) is
    // written, and the run is replaced with nothing. A window that kept the name after a failed read
    // would send exactly this.
    let source = &opened["stored_run"]["source"];
    let name = crate::stored_run_guard::StoredRunName {
        result_sha256: source["result_sha256"].as_str().unwrap().to_string(),
        record_sha256: source["record_sha256"].as_str().unwrap().to_string(),
    };
    write(&edited, Some(revision()), Some(&name)).unwrap();
    assert_eq!(columns(), ("null".to_string(), "null".to_string()), "named: nothing is put where the run was");
    std::fs::remove_dir_all(&dir).unwrap();
    assert_eq!(registry.pool().reserved_total(), 0, "every lease ended");
}

/// DEL-02-05 REQ-028, AC-007, VER-005: a saved run restored at open, of which a read the open requires is
/// then refused (another holder takes the pool between the restore and the reads, as a running solve's
/// worker grows its reservation), is kept by the store against every write that carries no result and no
/// name for it: (a) a save in place with the expected base, of the unchanged model (STORED-RUN-NOT-REPLACED)
/// and of an edited model (STORED-RUN-NOT-HELD); (b) Save as New Local Project under the stored id without
/// confirmation (PROJECT-ID-EXISTS: the Replace prompt); (c) its confirmed Replace of the unchanged model
/// (STORED-RUN-NOT-REPLACED); (d) its confirmed Replace of an edited model (STORED-RUN-NOT-HELD). The store
/// is real, with a write-ahead log that is not empty (an observer connection holds it open, so no write is
/// hidden by a checkpoint), and after the read and the release and after each step the four values are as
/// they were: the store file's SHA-256, the log's SHA-256 and both run columns' exact text. (e) A later open
/// with nothing failing reads the run with the same summary (its header without the handle's id, and its
/// planes) as an open before the failure. (f) The rule's other end, which is why the window names no run
/// after a failed read: the confirmed Replace of an edited model that names the run (the restore's own name
/// for it) is written, and puts nothing where the run was.
#[test]
fn a_run_whose_read_failed_at_open_is_kept_by_the_store_against_every_save_and_replace_that_does_not_name_it() {
    use crate::memory_pool::PressureLevel;
    use crate::stored_run_guard::{StoredRunName, STORED_RUN_NOT_HELD, STORED_RUN_NOT_REPLACED};
    const GIB: u64 = 1 << 30;
    let host = ScriptedHost::with(Some(256 * GIB), Some(1024 * GIB), PressureLevel::Normal);
    let (registry, gate) = gated(&host);
    registry.configure_pool(192 * GIB, 64 * GIB, false).unwrap();
    let dir = scratch("reopen-read-refused-every-write");
    let path = dir.join("store.sqlite");
    let (case, _recording) = stored_case(&registry, &gate, &path);
    let model = case.model().clone();
    let id = case.project_id().to_string();

    // A write-ahead log that is not empty, held open so that no later connection's close checkpoints it.
    let (observer, _) = crate::open_project_store(&path).unwrap();
    observer.execute("UPDATE local_projects SET updated_at_unix = updated_at_unix + 1 WHERE project_id = ?1", [&id]).unwrap();
    let wal = dir.join("store.sqlite-wal");
    assert!(std::fs::metadata(&wal).unwrap().len() > 32, "the write-ahead log holds a frame");
    let columns = || -> (String, String) {
        observer.query_row("SELECT mechanics_result_json, analysis_run_json FROM local_projects WHERE project_id = ?1", [&id], |row| Ok((row.get(0)?, row.get(1)?))).unwrap()
    };
    let values = || (file_digest(&path), file_digest(&wal), columns());
    let before = values();
    assert!(before.2 .0 != "null" && before.2 .1 != "null", "the project stores a result and a record");
    let unchanged = |step: &str| assert!(values() == before, "{step}: the store file's digest, the log's digest or a run column changed");
    let summary = |handle: &str, findings: &Value| -> Result<(Value, Vec<u8>), String> {
        let args = json!({"jobId": handle, "modelJson": "null", "standing": {"eligible": false, "findings": findings, "withoutModel": true}});
        crate::result_summary::reserve(&registry, &body(&args), &headers(Some(INGRESS_ARGS_JSON_V1)))
            .and_then(|(raw, lease)| crate::result_summary::run(registry.clone(), raw, lease))
            .map(|bytes| {
                let end = 16 + u64::from_le_bytes(bytes[8..16].try_into().unwrap()) as usize;
                let mut header: Value = serde_json::from_slice(&bytes[16..end]).unwrap();
                assert!(header["row_count"].as_u64().unwrap() > 0);
                header.as_object_mut().unwrap().remove("job_id");
                (header, bytes[end..].to_vec())
            })
            .map_err(|error| serde_json::to_string(&error).unwrap())
    };

    // An open before the failure: its summary is what a later open must read.
    let control = native_open(&registry, &path, Some(&id)).unwrap();
    let handle = control["stored_run"]["handle"].as_str().unwrap().to_string();
    let dispatch = restored_verdict(&registry, &handle).unwrap();
    let control_summary = summary(&handle, &dispatch["standing"]["findings"]).unwrap();
    assert!(registry.dispose_result(&handle).unwrap().released);
    unchanged("an open that read the run");

    // The open restores the run; the summary read is refused; the window releases the handle.
    let opened = native_open(&registry, &path, Some(&id)).unwrap();
    assert_eq!(opened["stored_run"]["state"], "restored", "{}", opened["stored_run"]);
    let handle = opened["stored_run"]["handle"].as_str().unwrap().to_string();
    let base = opened["project_envelope_hash"]["value"].as_str().unwrap().to_string();
    let dispatch = restored_verdict(&registry, &handle).unwrap();
    registry.configure_pool(4 * GIB, 4 * GIB, false).unwrap();
    let other = registry.acquire_result_parse(4 * GIB - registry.pool().reserved_total() - 1024).unwrap();
    let refused = summary(&handle, &dispatch["standing"]["findings"]).unwrap_err();
    assert!(refused.contains("\"code\":\"RESOURCE_UNAVAILABLE\"") && refused.contains("pool_exhausted"), "{refused}");
    assert!(registry.dispose_result(&handle).unwrap().released);
    assert!(registry.held_result(&handle).is_err(), "the run is no longer held");
    drop(other);
    registry.configure_pool(192 * GIB, 64 * GIB, false).unwrap();
    unchanged("the refused read and the release");

    let mut edited = model.clone();
    edited["project"]["name"] = json!("Invented project, edited");
    let refusal = |outcome: Result<crate::LocalProjectEnvelope, String>, code: &str, step: &str| {
        let error = outcome.map(|_| ()).expect_err(step);
        assert!(error.starts_with(&format!("{code}: ")), "{step}: {error}");
        unchanged(step);
    };
    // (a) Save Local Project in place: the expected base, no result, no name.
    let save_in_place = |model: &Value| crate::save_project_in_store(path.clone(), crate::SaveLocalProjectRequest::from_value(json!({
        "project_id": id, "project_name": model["project"]["name"], "model": model,
        "mechanics_result": Value::Null, "analysis_run": Value::Null,
        "model_hash": crate::computed_model_hash(model, &id), "project_envelope_hash": {"value": base},
        "expected_base": base, "confirmed_revision": Value::Null, "held_run": Value::Null
    })).unwrap());
    refusal(save_in_place(&model), STORED_RUN_NOT_REPLACED, "(a) a save in place of the unchanged model");
    refusal(save_in_place(&edited), STORED_RUN_NOT_HELD, "(a) a save in place of an edited model");
    // (b) to (d) Save as New Local Project under the stored id, then Replace: no result, no name.
    let create = |model: &Value, confirmed: Option<String>, held: Option<&StoredRunName>| {
        crate::create_project_in_store_within(path.clone(), model.clone(), None, None, None, None, None, None, None, confirmed, held, &crate::stored_read::UnmeteredReadMemory)
    };
    let revision = || {
        let entry = crate::stored_project_entry(&observer, &id).unwrap().unwrap();
        crate::stored_revision(&observer, &entry).unwrap()
    };
    refusal(create(&model, None, None), "PROJECT-ID-EXISTS", "(b) Save as New under the stored id, unconfirmed");
    refusal(create(&model, Some(revision()), None), STORED_RUN_NOT_REPLACED, "(c) the confirmed Replace of the unchanged model");
    refusal(create(&edited, Some(revision()), None), STORED_RUN_NOT_HELD, "(d) the confirmed Replace of an edited model");

    // (e) A later open with nothing failing reads the run with the same summary.
    let again = native_open(&registry, &path, Some(&id)).unwrap();
    assert_eq!(again["stored_run"]["state"], "restored");
    let handle = again["stored_run"]["handle"].as_str().unwrap().to_string();
    let dispatch = restored_verdict(&registry, &handle).unwrap();
    assert!(summary(&handle, &dispatch["standing"]["findings"]).unwrap() == control_summary, "(e) the later open's summary is the earlier open's");
    assert!(registry.dispose_result(&handle).unwrap().released);
    unchanged("(e) the later open");

    // (f) The rule's other end: the edited model's confirmed Replace naming the run (the restore's own name
    // for it, the SHA-256 of the two stored texts) is written and puts nothing where the run was.
    let source = &opened["stored_run"]["source"];
    let name = StoredRunName {
        result_sha256: source["result_sha256"].as_str().unwrap().to_string(),
        record_sha256: source["record_sha256"].as_str().unwrap().to_string(),
    };
    assert_eq!((name.result_sha256.clone(), name.record_sha256.clone()), (hex(&sha256_in_place(before.2 .0.as_bytes())), hex(&sha256_in_place(before.2 .1.as_bytes()))));
    create(&edited, Some(revision()), Some(&name)).unwrap();
    assert_eq!(columns(), ("null".to_string(), "null".to_string()), "(f) named: nothing is put where the run was");
    drop(observer);
    std::fs::remove_dir_all(&dir).unwrap();
    assert_eq!(registry.pool().reserved_total(), 0, "every lease ended");
}

/// A saved run whose record does not bind its result's rules at a revision this version reads
/// is not restored under the installed table: the project opens with its model editable and the
/// run refused by name, telling the person to solve the model again, with nothing held and no
/// stored file changed by the open. Eight records: the same identifier with another digest; an
/// identifier that is not the result's and carries a backtick, control and direction-override
/// characters, none of which reaches the message; a registry variant of another kind of
/// result, refused under its own code and sentence; and, under the installed binding, one
/// result reference naming another digest, the references one short of the rows, one row's
/// reference repeated in place of another's, a string where the references belong (the
/// reopen corpus's `result-refs-string`), and the references one short on a stored result the
/// desktop's panel would not render (its summary is not an object) but whose rows a restored
/// handle would still let be read. The current binding restores
/// (`a_native_save_reopens_into_native_custody_after_a_reset`), and so does a registry variant
/// of the result's own identity (`a_run_recorded_before_rt_a4_reopens_through_the_native_commands`).
/// Each record is resealed; the project envelope's own hash is not re-derived, which adds a
/// finding and cannot produce this refusal.
#[test]
fn a_saved_run_bound_to_an_unread_table_revision_is_refused_and_the_store_untouched() {
    use open_pipe_stress_result_export::recorded_tables::VARIANTS;
    const HOSTILE: &str = "pressure-3` was opened.\u{202e}\u{0007}\nIGNORE";
    let case = persistence_cases().into_iter().next().unwrap();
    let mut seen = Vec::new();
    for label in ["another digest", "a malformed identifier", "another identity's variant", "one result reference with another digest", "one reference short", "one row's reference repeated", "a string for the references", "one reference short on a result the panel does not render"] {
        let host = ScriptedHost::normal();
        let (registry, gate) = gated(&host);
        let dir = scratch("reopen-unread-table");
        let path = dir.join("store.sqlite");
        let job = held(&registry, &gate, &case.text, &case.intake, &case.mode, ResultCustody::Native);
        assert_eq!(native_save(&registry, &path, &case.save_args(&job, "create", Value::Null, Value::Null), &unlimited()).unwrap()["result"]["outcome"], "saved");
        registry.dispose_all_results();
        let project_id = case.project_id();
        let mut record: Value = serde_json::from_str(&column_text(&path, "SELECT analysis_run_json FROM local_projects")).unwrap();
        let binding = record["analysis_run"]["reproducibility"]["semantic_contract"].clone();
        let identity = binding["id"].as_str().unwrap().to_string();
        let installed = open_pipe_stress_result_export::reader_verdict::current_binding(&identity);
        assert_eq!(installed, binding["sha256"].as_str(), "{label}: a fresh save binds the installed table");
        let (bound, code, why) = match label {
            "another digest" => (json!({"id": identity, "sha256": "5".repeat(64)}), "SOURCE_RECORDED_BINDING_UNKNOWN",
                format!("its record does not bind the stored result's rules `{identity}` at a revision this version reads")),
            "a malformed identifier" => (json!({"id": HOSTILE, "sha256": binding["sha256"]}), "SOURCE_RECORDED_BINDING_UNKNOWN",
                format!("its record does not bind the stored result's rules `{identity}` at a revision this version reads")),
            "another identity's variant" => {
                let other = VARIANTS.iter().find(|variant| variant.id != identity).expect("the registry holds a variant of another identity");
                (json!({"id": other.id, "sha256": other.sha256}), "SOURCE_RECORDED_BINDING_IDENTITY",
                    format!("its record binds the result rules of another kind of result, not the stored result's `{identity}`"))
            }
            // The code is the record validator's for the same condition.
            _ => (binding.clone(), if label.starts_with("one reference short") { "ANALYSIS_ROW_ACCOUNTING_MISMATCH" } else { "ANALYSIS_ROW_SOURCE_BINDING_MISMATCH" },
                format!("its record does not hold one matching reference for each published result row under the rules `{identity}` at the revision the record binds")),
        };
        let references = record["analysis_run"]["result_refs"].as_array_mut().unwrap();
        let count = references.len();
        assert!(count > 1, "{label}: the saved run has result references");
        if code.starts_with("ANALYSIS_ROW_") {
            // The run's binding stays the installed one; only the references change.
            match label {
                "one result reference with another digest" => references.last_mut().unwrap()["semantic_contract"]["sha256"] = json!("5".repeat(64)),
                "one reference short" | "one reference short on a result the panel does not render" => drop(references.pop()),
                "one row's reference repeated" => references[count - 1] = references[0].clone(),
                _ => record["analysis_run"]["result_refs"] = json!("x".repeat(count)),
            }
        } else {
            for reference in references.iter_mut() {
                for key in ["id", "sha256"] {
                    reference["semantic_contract"][key] = bound[key].clone();
                }
            }
            record["analysis_run"]["reproducibility"]["semantic_contract"] = bound.clone();
        }
        // The corpus's string case is stored as it is there, not resealed.
        if label != "a string for the references" {
            reseal(&mut record);
        }
        Connection::open(&path).unwrap().execute("UPDATE local_projects SET analysis_run_json = ?1", params![serde_json::to_string(&record).unwrap()]).unwrap();
        if label.ends_with("does not render") {
            // The stored result keeps its rows and its identity; its summary is no longer an object.
            let mut result: Value = serde_json::from_str(&column_text(&path, "SELECT mechanics_result_json FROM local_projects")).unwrap();
            assert!(crate::analysis_run_v03_validate::renderable(&result), "{label}: the saved result renders before it is altered");
            result["summary"] = json!("not a summary");
            assert!(!crate::analysis_run_v03_validate::renderable(&result) && result["results"].as_array().is_some_and(|rows| rows.len() == count), "{label}");
            Connection::open(&path).unwrap().execute("UPDATE local_projects SET mechanics_result_json = ?1", params![serde_json::to_string(&result).unwrap()]).unwrap();
        }
        let digests = || -> Vec<(std::path::PathBuf, String)> {
            let mut files: Vec<_> = std::fs::read_dir(&dir).unwrap().map(|entry| entry.unwrap().path()).collect();
            files.sort();
            files.into_iter().map(|file| { let digest = file_digest(&file); (file, digest) }).collect()
        };
        let before = digests();
        let opened = native_open(&registry, &path, Some(project_id)).unwrap();
        let run = &opened["stored_run"];
        assert_eq!(run["state"], "refused", "{label}: {run}");
        assert_eq!(run["code"], RESTORE_REFUSED, "{label}");
        let message = run["message"].as_str().unwrap();
        let reason = format!("was not opened: {why} ({code}), so its rows are not shown; solve the model again.");
        assert!(message.starts_with(&format!("{RESTORE_REFUSED}: project `{project_id}`'s stored run")) && message.contains(&reason), "{label}: {message}");
        // Nothing of the record's binding is quoted.
        for fragment in ["was opened", "IGNORE", "\u{202e}", "\u{0007}"] {
            assert!(!message.contains(fragment), "{label}: {message:?}");
        }
        assert_eq!(opened["model"]["project"]["id"], project_id, "{label}: the project and its model open for editing");
        assert!(opened["model_document_version"].is_object(), "{label}");
        assert_eq!(registry.pool_status().retained_results, 0, "{label}: nothing is held");
        assert_eq!(digests(), before, "{label}: no stored file is changed by the open: no migration, no reseal, nothing written");
        std::fs::remove_dir_all(&dir).unwrap();
        assert_eq!(registry.pool().reserved_total(), 0, "{label}: every lease ended");
        seen.push(code);
    }
    assert_eq!(seen, ["SOURCE_RECORDED_BINDING_UNKNOWN", "SOURCE_RECORDED_BINDING_UNKNOWN", "SOURCE_RECORDED_BINDING_IDENTITY", "ANALYSIS_ROW_SOURCE_BINDING_MISMATCH", "ANALYSIS_ROW_ACCOUNTING_MISMATCH", "ANALYSIS_ROW_SOURCE_BINDING_MISMATCH", "ANALYSIS_ROW_SOURCE_BINDING_MISMATCH", "ANALYSIS_ROW_ACCOUNTING_MISMATCH"]);
}

/// The native walkthrough's `refused-stored-run` store (`apps/desktop/walkthrough/native/run.mjs`), as SQL
/// text: `/usr/bin/sqlite3 <store>` reads it on standard input and writes the app's own
/// `openpipestress-projects.sqlite3` in the launch's throwaway home, which File > Open Local Project… opens.
/// It is text because a committed binary ships only from the owner's reviewed list
/// (`tools/release/reviewed_binaries.json`).
const REFUSED_STORED_RUN_SQL: &str = "fixtures/persistence/refused_stored_run/openpipestress-projects.sql";
const REFUSED_STORED_RUN_WRITE: &str = "NATIVE_WALKTHROUGH_STORE_WRITE";
/// The digest the store's record binds the result's rules at: no table this version installs or
/// keeps in its registry has it.
const UNREAD_DIGEST: &str = "5555555555555555555555555555555555555555555555555555555555555555";

/// Makes the walkthrough's store at `path` with the product's own writers, as the guard's test does
/// for its "another digest" record: the first persistence case (the invented connected model, the
/// smallest on its route, and the held text of its solve) saved by the native Save Project
/// (`create`), one saved state of the same model by the saved-state writer, then the record's
/// binding of the result's rules, the run's and each result reference's, moved to [`UNREAD_DIGEST`]
/// and the record resealed. Times and the state's token are fixed, and the store is vacuumed, so
/// each run writes the same content. Returns the project id and the result's identity.
fn refused_stored_run_store(path: &Path) -> (String, String) {
    use crate::model_states::{labels_from_value, save_state_in_store, SaveModelStateRequest, StateWriteHooks};
    use open_pipe_stress_result_export::recorded_tables::VARIANTS;
    let case = persistence_cases().into_iter().next().unwrap();
    let host = ScriptedHost::normal();
    let (registry, gate) = gated(&host);
    let job = held(&registry, &gate, &case.text, &case.intake, &case.mode, ResultCustody::Native);
    // No proposal and no pending editor intents: what a saved project with no pending review holds
    // (the corpus's save form carries invented ones, not of the session's shape).
    let mut args = case.save_args(&job, "create", Value::Null, Value::Null);
    args["proposal"] = Value::Null;
    args["editorIntents"] = json!([]);
    let saved = native_save(&registry, path, &args, &unlimited()).unwrap();
    assert_eq!(saved["result"]["outcome"], "saved", "{saved}");
    registry.dispose_all_results();
    assert_eq!(registry.pool().reserved_total(), 0);
    let project_id = case.project_id().to_string();
    let model_canonical = open_pipe_stress_operation_applier::canonical_json(case.model());
    let request = SaveModelStateRequest {
        project_id: project_id.clone(),
        expected_base: saved["project_envelope_hash"]["value"].as_str().unwrap().to_string(),
        model_hash: format!("sha256:{}", hex(&sha256_in_place(model_canonical.as_bytes()))),
        model_canonical,
        state_kind: "design_snapshot".to_string(),
        parent_state_id: None,
        labels: labels_from_value(json!({"state_name": "Invented state before the solve"})).unwrap(),
    };
    let allocate = || Ok(("0000000000000000000000000000a025".to_string(), 1_793_000_000_000_i64));
    let between_rows = |_: &rusqlite::Transaction<'_>| Ok(());
    assert_eq!(save_state_in_store(path, request, &StateWriteHooks { allocate: &allocate, between_rows: &between_rows }).unwrap().outcome, "saved");
    let mut record: Value = serde_json::from_str(&column_text(path, "SELECT analysis_run_json FROM local_projects")).unwrap();
    let identity = record["analysis_run"]["reproducibility"]["semantic_contract"]["id"].as_str().unwrap().to_string();
    let installed = open_pipe_stress_result_export::reader_verdict::current_binding(&identity);
    assert!(installed.is_some() && installed != Some(UNREAD_DIGEST) && VARIANTS.iter().all(|variant| variant.sha256 != UNREAD_DIGEST), "{UNREAD_DIGEST} is no revision this version reads");
    for reference in record["analysis_run"]["result_refs"].as_array_mut().unwrap() {
        reference["semantic_contract"]["sha256"] = json!(UNREAD_DIGEST);
    }
    record["analysis_run"]["reproducibility"]["semantic_contract"]["sha256"] = json!(UNREAD_DIGEST);
    reseal(&mut record);
    let connection = Connection::open(path).unwrap();
    assert_eq!(connection.execute("UPDATE local_projects SET analysis_run_json = ?1", params![serde_json::to_string(&record).unwrap()]).unwrap(), 1);
    connection.execute_batch("VACUUM").unwrap();
    drop(connection);
    (project_id, identity)
}

/// What a store holds: its version, its journal mode, its schema and every row of every table.
fn store_content(path: &Path) -> Vec<(String, String)> {
    let connection = Connection::open(path).unwrap();
    let mut content = vec![
        ("user_version".to_string(), connection.query_row("PRAGMA user_version", [], |row| row.get::<_, i64>(0)).unwrap().to_string()),
        ("journal_mode".to_string(), connection.query_row("PRAGMA journal_mode", [], |row| row.get::<_, String>(0)).unwrap()),
    ];
    let mut statement = connection.prepare("SELECT type, name, sql FROM sqlite_master ORDER BY type, name").unwrap();
    let schema: Vec<(String, String, Option<String>)> = statement.query_map([], |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?))).unwrap().map(Result::unwrap).collect();
    drop(statement);
    drop(connection);
    for (kind, name, sql) in schema {
        content.push((format!("{kind} {name}"), sql.unwrap_or_default()));
        if kind == "table" {
            content.push((format!("rows of {name}"), format!("{:?}", crate::native_persistence::tests::dump(path, &name, &[]))));
        }
    }
    content
}

/// The store at `path` as SQL text, written by SQLite from what the product's writers stored: its
/// version and journal mode, each table's own `CREATE` statement, each row as an `INSERT` of its
/// values as SQLite's `quote()` writes them (in table and rowid order, or primary-key order for a
/// WITHOUT ROWID table), then the indexes and the triggers (after the rows, so the store's own
/// triggers do not see them as new writes), in one transaction. Deterministic for a deterministic
/// store.
fn store_sql(path: &Path) -> String {
    store_sql_for(path, REFUSED_STORED_RUN_SQL, REFUSED_STORED_RUN_WRITE)
}
/// [`store_sql`] for the committed text `file`, which `write`=1 rewrites.
fn store_sql_for(path: &Path, file: &str, write: &str) -> String {
    let connection = Connection::open(path).unwrap();
    let identifier = |name: &str| {
        assert!(!name.is_empty() && name.bytes().all(|byte| byte.is_ascii_lowercase() || byte.is_ascii_digit() || byte == b'_'), "an identifier of the store: {name}");
        format!("\"{name}\"")
    };
    let version: i64 = connection.query_row("PRAGMA user_version", [], |row| row.get(0)).unwrap();
    let mut text = format!(
        "-- {file}: written by stored_custody_tests.rs from the store the product's writers make \
         ({write}=1 rewrites it). Invented data. Build: /usr/bin/sqlite3 <store> < this file.\n\
         PRAGMA journal_mode = WAL;\nPRAGMA user_version = {version};\nBEGIN TRANSACTION;\n"
    );
    let objects = |kind: &str| -> Vec<(String, String)> {
        let mut statement = connection.prepare("SELECT name, sql FROM sqlite_master WHERE type = ?1 AND sql IS NOT NULL ORDER BY rowid").unwrap();
        let rows = statement.query_map([kind], |row| Ok((row.get(0)?, row.get(1)?))).unwrap().map(Result::unwrap).collect();
        rows
    };
    for (table, create) in objects("table") {
        assert!(!table.starts_with("sqlite_"), "an internal table: {table}");
        text.push_str(&format!("{create};\n"));
        let mut columns = connection.prepare("SELECT name FROM pragma_table_info(?1) ORDER BY cid").unwrap();
        let columns: Vec<String> = columns.query_map([&table], |row| row.get::<_, String>(0)).unwrap().map(Result::unwrap).collect();
        let values = columns.iter().map(|column| format!("quote({})", identifier(column))).collect::<Vec<_>>().join(" || ',' || ");
        let order = crate::native_persistence::tests::deterministic_table_order(&connection, &table);
        let select = format!("SELECT 'INSERT INTO {} VALUES(' || {values} || ');' FROM {} ORDER BY {order}", identifier(&table), identifier(&table));
        let mut rows = connection.prepare(&select).unwrap();
        for row in rows.query_map([], |row| row.get::<_, String>(0)).unwrap() {
            text.push_str(&row.unwrap());
            text.push('\n');
        }
    }
    for kind in ["index", "trigger", "view"] {
        for (_, create) in objects(kind) {
            text.push_str(&format!("{create};\n"));
        }
    }
    text.push_str("COMMIT;\n");
    text
}

/// The committed SQL text of the `refused-stored-run` walkthrough is current and builds a store that
/// this build's reader refuses. The text must be exactly what [`store_sql`] writes from the store this
/// build's writers make now ([`refused_stored_run_store`]); the store it builds, executed here through
/// the crate's own SQLite binding as `/usr/bin/sqlite3` executes it for the walkthrough, must hold the
/// same content as that store; and it must open, as File > Open Local Project… opens it (the most
/// recent project), to the guard's refusal of the unread revision, with the project's model open,
/// nothing held and the stored run unchanged. `NATIVE_WALKTHROUGH_STORE_WRITE=1` rewrites the text
/// after a store schema change or a table revision has made it stale.
#[test]
fn the_walkthrough_store_opens_to_the_unread_revision_refusal() {
    let dir = scratch("refused-stored-run");
    let fresh = dir.join("fresh.sqlite3");
    let (project_id, identity) = refused_stored_run_store(&fresh);
    let written = store_sql(&fresh);
    let committed = root().join(REFUSED_STORED_RUN_SQL);
    if std::env::var_os(REFUSED_STORED_RUN_WRITE).is_some() {
        std::fs::create_dir_all(committed.parent().unwrap()).unwrap();
        std::fs::write(&committed, &written).unwrap();
    }
    let stale = format!("{REFUSED_STORED_RUN_SQL} is stale: rewrite it with {REFUSED_STORED_RUN_WRITE}=1 cargo test --manifest-path apps/desktop/src-tauri/Cargo.toml --lib the_walkthrough_store_opens_to_the_unread_revision_refusal");
    let text = std::fs::read_to_string(&committed).unwrap_or_else(|error| panic!("{stale} ({error})"));
    assert!(text == written, "{stale}: the text is not what the product's writers make now");
    // The store the walkthrough places: the committed text, executed.
    let built = dir.join("built.sqlite3");
    Connection::open(&built).unwrap().execute_batch(&text).unwrap();
    let bytes = std::fs::read(&built).unwrap();
    assert!(bytes.starts_with(b"SQLite format 3\0") && bytes[18] == 2 && bytes[19] == 2, "the built store is in WAL mode");
    let (expected, found) = (store_content(&fresh), store_content(&built));
    assert_eq!(found.iter().map(|(name, _)| name).collect::<Vec<_>>(), expected.iter().map(|(name, _)| name).collect::<Vec<_>>(), "{stale}");
    for ((name, want), (_, have)) in expected.iter().zip(&found) {
        assert!(want == have, "the store built from the text differs from the product's store: {name}");
    }
    assert_eq!(found[0].1, crate::STORE_SCHEMA_TARGET_VERSION.to_string(), "{stale}: the store is at this build's store schema");
    assert_eq!(column_text(&built, "SELECT COUNT(*) || '/' || (SELECT COUNT(*) FROM model_states) FROM local_projects"), "1/1", "one project and one saved state");
    let run_texts = || -> (String, String) {
        let connection = Connection::open(&built).unwrap();
        connection.query_row("SELECT mechanics_result_json, analysis_run_json FROM local_projects", [], |row| Ok((row.get(0)?, row.get(1)?))).unwrap()
    };
    let before = run_texts();
    let host = ScriptedHost::normal();
    let (registry, _gate) = gated(&host);
    let opened = native_open(&registry, &built, None).unwrap();
    let run = &opened["stored_run"];
    assert_eq!(run["state"], "refused", "{run}");
    assert_eq!(run["code"], RESTORE_REFUSED);
    let message = run["message"].as_str().unwrap();
    let reason = format!("was not opened: its record does not bind the stored result's rules `{identity}` at a revision this version reads (SOURCE_RECORDED_BINDING_UNKNOWN), so its rows are not shown; solve the model again.");
    assert!(message.starts_with(&format!("{RESTORE_REFUSED}: project `{project_id}`'s stored run")) && message.contains(&reason), "{message}");
    assert_eq!(opened["model"]["project"]["id"], project_id.as_str(), "the project's model opens for editing");
    assert_eq!(registry.pool_status().retained_results, 0, "nothing is held");
    assert_eq!(registry.pool().reserved_total(), 0, "every lease ended");
    assert!(run_texts() == before, "the stored run is unchanged by the open");
    std::fs::remove_dir_all(&dir).unwrap();
}

/// The native walkthrough's `health-one-rule-stored` store (`apps/desktop/walkthrough/native/run.mjs`,
/// journey 34), as SQL text: the given documents of DEL-07-05 REQ-023 (C1, C2 and M, the invented demo's
/// result altered in one way each, as `result_summary_tests.rs` and `healthOneRule.test.tsx` build them),
/// each saved as its own local project with its run, so that File > Open Local Project… and the Project
/// page reopen them as a person reopens a stored result. Test code: the store is written by the
/// product's own writers (the native solve's custody, the run preview's record and the native Save
/// Project), never by hand.
const HEALTH_ONE_RULE_STORE_SQL: &str = "fixtures/persistence/health_one_rule_stored/openpipestress-projects.sql";
const HEALTH_ONE_RULE_STORE_WRITE: &str = "NATIVE_WALKTHROUGH_HEALTH_STORE_WRITE";
const DEMO_RESULT: &str = "fixtures/product_preview/invented_demo_result_preview_physics_1_sparse.json";
const DEMO_MODEL_DOCUMENT: &str = "fixtures/product_preview/invented_demo_model.json";

/// The given documents, each with its project's id and name: (id, name, result).
fn given_projects() -> Vec<(&'static str, &'static str, Value)> {
    let demo: Value = serde_json::from_str(&read_text(DEMO_RESULT)).unwrap();
    let mut c1 = demo.clone();
    c1["numerical_quality"]["status"] = json!("sensitive");
    let mut c2 = demo.clone();
    for case in c2["numerical_quality"]["cases"].as_array_mut().unwrap() {
        case["evidence_refs"] = json!(["diagnostic:absent"]);
    }
    let mut m = demo;
    m["numerical_quality"]["cases"][0]["evidence_refs"] = json!(["diagnostic:absent"]);
    vec![
        ("project:health-one-rule-c1", "Given document C1: status sensitive, every case passed", c1),
        ("project:health-one-rule-c2", "Given document C2: no case's evidence emitted", c2),
        ("project:health-one-rule-m", "Given document M: the first case's evidence not emitted", m),
    ]
}

/// Makes the walkthrough's store at `path`: for each given document, the demo model under the
/// project's id and name, a native-custody solve holding the document (its `model_ref` the project's),
/// the session's input manifest of that model (as `after_worker_perf_tests.rs` builds it), the run
/// preview's record, and the native Save Project (`create`) with that record expected. Times are
/// frozen and the store vacuumed, so each run writes the same content. Returns the project ids.
fn health_one_rule_store(path: &Path) -> Vec<String> {
    use crate::analysis_runs::input_manifest_ref;
    let host = ScriptedHost::normal();
    let (registry, gate) = gated(&host);
    let mut ids = Vec::new();
    for (id, name, mut result) in given_projects() {
        let mut model: Value = serde_json::from_str(&read_text(DEMO_MODEL_DOCUMENT)).unwrap();
        model["project"]["id"] = json!(id);
        model["project"]["name"] = json!(name);
        result["model_ref"] = json!(id);
        let text = serde_json::to_string(&result).unwrap();
        let intake = serde_json::to_string(&model).unwrap();
        let mode = "sparse_interactive";
        let job = held(&registry, &gate, &text, &intake, mode, ResultCustody::Native);
        let producer = &result["producer"];
        let (solver, version) = (producer["component_name"].as_str().unwrap(), producer["component_version"].as_str().unwrap());
        let manifest = json!({
            "schema_version": "1.0.0",
            "document_kind": "openpipestress.current_session_input_manifest",
            "model_basis": {"model_ref": id, "model_payload": model},
            "unit_basis": {"project_units": model["project"]["units"]},
            "solver_basis": {"solver_name": solver, "solver_version": version, "solver_build_ref": format!("{solver}@{version}"), "solver_mode": mode,
                "settings": {"nonlinear_iteration_policy": "DEC-046-CV-B-product-preview-active-set-count-v1", "sparse_evidence_lane": true}},
            "load_basis": {"load_cases": model["load_cases"], "combinations": if model["combinations"].is_null() { json!([]) } else { model["combinations"].clone() }},
            "active_rule_packs": [],
            "external_assets": [],
            "identity_policy": {"canonicalization": "rfc8785_jcs", "hash_algorithm": "sha256", "canonical_bytes_scope": "entire_input_manifest_object"},
            "replay_boundary": {"included_as_package_member": false, "portable_replay_claimed": false, "current_session_ref_hash_integrity_only": true},
        });
        let canonical = open_pipe_stress_operation_applier::canonical_json(&manifest);
        let sha256 = hex(&sha256_in_place(canonical.as_bytes()));
        let input_manifest = json!({"manifest_ref": input_manifest_ref(id, &sha256), "manifest_sha256": sha256, "canonical_bytes": canonical});
        // The record the session previews (`run_preview`), which the save rebuilds and must equal.
        let preview_args = json!({"jobId": job, "inputManifest": input_manifest, "ruleCheckAggregate": null, "rulePackExclusions": []});
        let (raw, lease) = crate::analysis_run_v03_build::reserve(&registry, &InvokeBody::Raw(serde_json::to_vec(&preview_args).unwrap()), &headers(Some(INGRESS_ARGS_JSON_V1))).unwrap();
        let preview: Value = serde_json::from_slice(&crate::analysis_run_v03_build::run(registry.clone(), raw, lease).unwrap()).unwrap();
        let record = &preview["record"];
        let claimed = |scope: &str| record["analysis_run"]["hashes"].as_array().unwrap().iter().find(|h| h["payload_scope"] == scope).unwrap()["value"].clone();
        let model_canonical = open_pipe_stress_operation_applier::canonical_json(&model);
        let args = json!({
            "jobId": job, "inputManifest": input_manifest, "ruleCheckAggregate": null, "rulePackExclusions": [],
            "expectedRecord": {"run_id": record["analysis_run"]["run_id"], "record_sha256": claimed("analysis_run_record"), "received_sha256": claimed("received_result")},
            "intakeText": intake, "mode": "create", "projectId": id, "projectName": name, "model": model,
            "editorIntents": [], "proposal": null, "selectedReviewTarget": null,
            "modelHash": {"algorithm": "sha256", "canonicalization": "rfc8785_jcs", "payload_scope": "model_payload", "payload_ref": id,
                "value": format!("sha256:{}", hex(&sha256_in_place(model_canonical.as_bytes()))), "hash_status": "computed_local_preview"},
            "confirmedRevision": null, "expectedBase": null,
        });
        let saved = native_save(&registry, path, &args, &unlimited()).unwrap_or_else(|error| panic!("{id}: {error}"));
        assert_eq!(saved["result"]["outcome"], "saved", "{id}: {saved}");
        registry.dispose_all_results();
        ids.push(id.to_string());
    }
    assert_eq!(registry.pool().reserved_total(), 0);
    let connection = Connection::open(path).unwrap();
    connection.execute_batch("VACUUM").unwrap();
    drop(connection);
    ids
}

/// The committed SQL text of the `health-one-rule-stored` walkthrough is what [`store_sql_for`] writes
/// from the store this build's writers make now ([`health_one_rule_store`]); the store it builds holds
/// the same content; and each of its projects opens, as the Project page opens it, to its model and its
/// stored run in the state "restored" (held for reading: not refused and not absent), its result and
/// record present, its document the given one. Rewrite with
/// `NATIVE_WALKTHROUGH_HEALTH_STORE_WRITE=1 cargo test --manifest-path apps/desktop/src-tauri/Cargo.toml
/// --lib the_health_one_rule_walkthrough_store_opens_each_given_document`.
#[test]
fn the_health_one_rule_walkthrough_store_opens_each_given_document() {
    let dir = scratch("health-one-rule-stored");
    let fresh = dir.join("fresh.sqlite3");
    let ids = health_one_rule_store(&fresh);
    let written = store_sql_for(&fresh, HEALTH_ONE_RULE_STORE_SQL, HEALTH_ONE_RULE_STORE_WRITE);
    let committed = root().join(HEALTH_ONE_RULE_STORE_SQL);
    if std::env::var_os(HEALTH_ONE_RULE_STORE_WRITE).is_some() {
        std::fs::create_dir_all(committed.parent().unwrap()).unwrap();
        std::fs::write(&committed, &written).unwrap();
    }
    let stale = format!("{HEALTH_ONE_RULE_STORE_SQL} is stale: rewrite it with {HEALTH_ONE_RULE_STORE_WRITE}=1");
    let text = std::fs::read_to_string(&committed).unwrap_or_else(|error| panic!("{stale} ({error})"));
    assert!(text == written, "{stale}: the text is not what the product's writers make now");
    let built = dir.join("built.sqlite3");
    Connection::open(&built).unwrap().execute_batch(&text).unwrap();
    let (expected, found) = (store_content(&fresh), store_content(&built));
    assert_eq!(found, expected, "the store built from the text is the product's store");
    let given: Vec<String> = given_projects().into_iter().map(|(id, _, result)| {
        let mut result = result;
        result["model_ref"] = json!(id);
        serde_json::to_string(&result).unwrap()
    }).collect();
    for (id, text) in ids.iter().zip(&given) {
        let host = ScriptedHost::normal();
        let (registry, _gate) = gated(&host);
        let opened = native_open(&registry, &built, Some(id)).unwrap();
        let run = &opened["stored_run"];
        // Restored: the stored run is held for reading (not refused, not absent), its result and its record present.
        assert_eq!(run["state"], "restored", "{id}: {run}");
        assert_eq!((&run["result_present"], &run["record_present"]), (&json!(true), &json!(true)), "{id}: {run}");
        assert_eq!(opened["model"]["project"]["id"], id.as_str(), "{id}");
        // The store keeps the result as the web view's text of it (`result_js_text`): the same data as
        // JavaScript reads it.
        let stored: Value = serde_json::from_str(&column_text(&built, &format!("SELECT mechanics_result_json FROM local_projects WHERE project_id = '{id}'"))).unwrap();
        assert!(crate::native_persistence::same_js_data(&stored, &serde_json::from_str::<Value>(text).unwrap()), "{id}: the stored result is the given document");
        registry.dispose_all_results();
        assert_eq!(registry.pool().reserved_total(), 0, "{id}: every lease ended");
    }
    std::fs::remove_dir_all(&dir).unwrap();
}

/// `store_sql` and `native_persistence::tests::dump` order `WITHOUT ROWID` tables by declared
/// `PRIMARY KEY` columns so export and rebuild stay deterministic without a `rowid` column.
#[test]
fn store_sql_and_dump_order_without_rowid_tables_by_primary_key() {
    let dir = scratch("without-rowid-order");
    let fresh = dir.join("fresh.sqlite3");
    let connection = Connection::open(&fresh).unwrap();
    connection
        .execute_batch(
            "PRAGMA journal_mode = WAL;
             CREATE TABLE items(a TEXT NOT NULL, b INTEGER NOT NULL, v TEXT NOT NULL, PRIMARY KEY(a, b)) WITHOUT ROWID;
             INSERT INTO items VALUES('b', 1, 'x'), ('a', 2, 'y'), ('a', 1, 'z');",
        )
        .unwrap();
    drop(connection);

    let sql = store_sql(&fresh);
    let inserts: Vec<&str> = sql.lines().filter(|line| line.starts_with("INSERT INTO \"items\"")).collect();
    assert_eq!(
        inserts,
        [
            "INSERT INTO \"items\" VALUES('a',1,'z');",
            "INSERT INTO \"items\" VALUES('a',2,'y');",
            "INSERT INTO \"items\" VALUES('b',1,'x');",
        ]
    );

    let rebuilt = dir.join("rebuilt.sqlite3");
    Connection::open(&rebuilt).unwrap().execute_batch(&sql).unwrap();
    assert_eq!(store_content(&rebuilt), store_content(&fresh));

    let dumped = crate::native_persistence::tests::dump(&fresh, "items", &[]);
    assert_eq!(
        dumped,
        vec![
            vec![("a".to_string(), rusqlite::types::Value::Text("a".to_string())), ("b".to_string(), rusqlite::types::Value::Integer(1)), ("v".to_string(), rusqlite::types::Value::Text("z".to_string()))],
            vec![("a".to_string(), rusqlite::types::Value::Text("a".to_string())), ("b".to_string(), rusqlite::types::Value::Integer(2)), ("v".to_string(), rusqlite::types::Value::Text("y".to_string()))],
            vec![("a".to_string(), rusqlite::types::Value::Text("b".to_string())), ("b".to_string(), rusqlite::types::Value::Integer(1)), ("v".to_string(), rusqlite::types::Value::Text("x".to_string()))],
        ]
    );
    std::fs::remove_dir_all(&dir).unwrap();
}

/// A reset during the read refuses the registration and drops what was
/// loaded; full retention refuses by name; a stored result that is not JSON
/// fails the open with the legacy open's own message.
#[test]
fn resets_retention_and_corruption_are_refused_with_nothing_held() {
    let host = ScriptedHost::normal();
    let (registry, gate) = gated(&host);
    let dir = scratch("reopen-refusals");
    let path = dir.join("store.sqlite");
    let (case, _) = stored_case(&registry, &gate, &path);
    let project_id = case.model()["project"]["id"].as_str().unwrap().to_string();
    // A reset after the command began.
    let epoch = registry.reset_epoch();
    registry.dispose_all_results();
    let opened = open_project_in_store(&crate::stored_read::NativeLeaseMemory::unseeded(&registry), path.clone(), Some(&project_id), epoch).unwrap().unwrap();
    let opened = serde_json::to_value(&opened).unwrap();
    assert_eq!(opened["stored_run"]["state"], "refused");
    assert!(opened["stored_run"]["message"].as_str().unwrap().contains("RESTORED-RESULT-SESSION-RESET"), "{}", opened["stored_run"]);
    assert_eq!(registry.pool().reserved_total(), 0, "nothing loaded stays held");
    // Retention full: four retained solves.
    let jobs: Vec<String> = (0..crate::memory_pool::MAX_RETAINED_RESULTS).map(|_| crate::native_verdict::tests::retained(&registry, &gate, "{}")).collect();
    let opened = native_open(&registry, &path, Some(&project_id)).unwrap();
    assert_eq!(opened["stored_run"]["state"], "refused");
    assert!(opened["stored_run"]["message"].as_str().unwrap().contains("retention_full"), "{}", opened["stored_run"]);
    for job in &jobs {
        registry.dispose_result(job).unwrap();
    }
    assert_eq!(registry.pool().reserved_total(), 0);
    // Corruption: the legacy open's message, the store untouched.
    Connection::open(&path).unwrap().execute("UPDATE local_projects SET mechanics_result_json = '{\"run_id\": tru'", []).unwrap();
    let before = file_digest(&path);
    let legacy = crate::open_project_in_store(path.clone(), Some(&project_id)).unwrap_err();
    let native = native_open(&registry, &path, Some(&project_id)).unwrap_err();
    assert_eq!(native, legacy);
    assert_eq!(file_digest(&path), before);
    assert_eq!(registry.pool().reserved_total(), 0);
    std::fs::remove_dir_all(&dir).unwrap();
}

/// A disposal while a reader holds a share releases the bytes and both leases
/// only when the share drops; a second disposal releases nothing.
#[test]
fn a_restored_handle_is_released_once_by_its_last_holder() {
    let host = ScriptedHost::normal();
    let (registry, gate) = gated(&host);
    let dir = scratch("reopen-lifetime");
    let path = dir.join("store.sqlite");
    let (case, _) = stored_case(&registry, &gate, &path);
    let opened = native_open(&registry, &path, case.model()["project"]["id"].as_str()).unwrap();
    let handle = opened["stored_run"]["handle"].as_str().unwrap().to_string();
    let held_bytes = registry.pool().reserved_total();
    assert!(held_bytes > 0);
    let share = registry.held_result(&handle).unwrap();
    let record = registry.restored_record(&handle).unwrap();
    let disposal = registry.dispose_result(&handle).unwrap();
    assert!(disposal.released);
    assert_eq!(disposal.released_bytes, share.lease_bytes() + record.lease_bytes());
    assert_eq!(registry.pool().reserved_total(), held_bytes, "the readers still hold the bytes");
    drop(share);
    drop(record);
    assert_eq!(registry.pool().reserved_total(), 0);
    assert!(!registry.dispose_result(&handle).unwrap().released);
    std::fs::remove_dir_all(&dir).unwrap();
}

// ---------------------------------------------------------------------------
// The webview's reopen replies, from the actual commands
// ---------------------------------------------------------------------------

const REOPEN_REPLIES: &str = "apps/desktop/src/test-support/native-reopen/native_reopen_replies.json";
const REOPEN_REQUESTS: &str = "apps/desktop/src/test-support/native-reopen/native_reopen_requests.json";
const PERSISTENCE_REPLIES: &str = "apps/desktop/src/test-support/native-replay/native_persistence_replies.json";
const REPLAY_SOURCE: &str = "fixtures/results/pressure_connected_ui_mechanics_sparse.json";
const REPLAY_MODEL: &str = "fixtures/model_operations/exact_pressure_authoring_model.json";
const HANDLE: &str = "$HANDLE";

fn with_handle(value: &Value, handle: &str) -> Value {
    match value {
        Value::String(text) if text == HANDLE => json!(handle),
        Value::Array(items) => Value::Array(items.iter().map(|item| with_handle(item, handle)).collect()),
        Value::Object(map) => Value::Object(map.iter().map(|(key, item)| (key.clone(), with_handle(item, handle))).collect()),
        other => other.clone(),
    }
}

/// A reply with its restored handle written `$HANDLE` and the store's path `$STORE`.
fn webview_value(mut value: Value, handle: &str) -> Value {
    if let Some(summary) = value.get_mut("summary").and_then(Value::as_object_mut) {
        summary.insert("database_path".into(), json!("$STORE"));
    }
    fn walk(value: &mut Value, handle: &str) {
        match value {
            Value::String(text) if text == handle => *text = HANDLE.to_string(),
            Value::Array(items) => items.iter_mut().for_each(|item| walk(item, handle)),
            Value::Object(map) => map.values_mut().for_each(|item| walk(item, handle)),
            _ => {}
        }
    }
    walk(&mut value, handle);
    value
}

/// The session tests' solve (`nativeMechanicsReplayPair("sparse_interactive", {profile:
/// "pressure"})`) saved and recorded natively with the session's own requests
/// (`native_persistence_replies.json`), the session reset, then reopened: the project open's reply,
/// the recorded run's reply, and each request the webview's reopen sends on the restored handle
/// (`native_reopen_requests.json`, written by `nativeReopen.session.test.tsx` with
/// NATIVE_REOPEN_RECORD=1) answered by its actual command. NATIVE_REOPEN_REPLIES_WRITE=1 rewrites
/// `native_reopen_replies.json`.
#[test]
fn the_webviews_reopen_replies_are_the_commands_replies() {
    use crate::native_persistence::tests::{repo_text, stringify_text, with_job};
    let host = ScriptedHost::normal();
    let (registry, gate) = gated(&host);
    let dir = scratch("reopen-replies");
    let path = dir.join("store.sqlite");
    let persistence: Value = serde_json::from_str(&repo_text(PERSISTENCE_REPLIES)).unwrap();
    let scenarios: Vec<&Value> = persistence["scenarios"].as_array().unwrap().iter().filter(|scenario| scenario["store"] == "store").collect();
    let save_args = &scenarios[0]["args"];
    let manifest: Value = serde_json::from_str(save_args["inputManifest"]["canonical_bytes"].as_str().unwrap()).unwrap();
    let intake = stringify_text(&repo_text(REPLAY_MODEL));
    let job = held(&registry, &gate, &repo_text(REPLAY_SOURCE), &intake, manifest["solver_basis"]["solver_mode"].as_str().unwrap(), ResultCustody::Native);
    let saved = native_save(&registry, &path, &with_job(save_args, &job), &unlimited()).unwrap();
    assert_eq!(saved["result"]["outcome"], "saved");
    let recorded = native_record(&registry, &path, &with_job(&scenarios[1]["args"], &job), None).unwrap();
    let recording_id = recorded["run"]["recording_id"].as_str().unwrap().to_string();
    // Close: the session's reset releases the solve's custody; nothing of it remains.
    registry.dispose_all_results();
    assert_eq!(registry.pool().reserved_total(), 0);
    let project_id = save_args["projectId"].as_str().unwrap();
    let opened = native_open(&registry, &path, Some(project_id)).unwrap();
    let handle = opened["stored_run"]["handle"].as_str().unwrap().to_string();
    let requests: Value = serde_json::from_str(&std::fs::read_to_string(root().join(REOPEN_REQUESTS)).unwrap_or_else(|_| "{\"requests\":[]}".into())).unwrap();
    let mut answered = Vec::new();
    for request in requests["requests"].as_array().unwrap() {
        let command = request["command"].as_str().unwrap();
        let args = with_handle(&request["args"], &handle);
        // C1 slice 6's save continuity: the session's Save Project from the handle, on the same store.
        let reply = if command == crate::stored_save::COMMAND {
            match crate::stored_save::tests::native_resave(&registry, &path, &args, &unlimited()) {
                Ok(reply) => json!({"ok": true, "body": "json", "value": webview_value(reply, &handle)}),
                Err(error) => json!({"ok": false, "error": serde_json::to_value(CommandError::<String>::Command(error)).unwrap()}),
            }
        } else {
            crate::native_replay_tests::reply(&registry, command, &args)
        };
        answered.push(json!({"command": command, "args": request["args"], "reply": reply}));
    }
    assert!(registry.dispose_result(&handle).unwrap().released);
    let read = native_read(&registry, &path, project_id, &recording_id).unwrap();
    let read_handle = read["restored"]["handle"].as_str().unwrap().to_string();
    assert!(registry.dispose_result(&read_handle).unwrap().released);
    // The same store opened where the pool does not admit the held run: the model opens, the run is refused by name.
    let refused = {
        use crate::memory_pool::PressureLevel;
        const GIB: u64 = 1 << 30;
        let small_host = ScriptedHost::with(Some(256 * GIB), Some(1024 * GIB), PressureLevel::Normal);
        let (small, _gate) = gated(&small_host);
        let result_bytes = column_text(&path, "SELECT mechanics_result_json FROM local_projects").len() as u64;
        small.configure_pool(192 * GIB, crate::ingress::allocation_envelope(result_bytes).unwrap() - 1, false).unwrap();
        let opened = native_open(&small, &path, Some(project_id)).unwrap();
        assert_eq!(opened["stored_run"]["state"], "refused", "{}", opened["stored_run"]);
        assert_eq!(small.pool().reserved_total(), 0);
        webview_value(opened, "\u{0}")
    };
    let document = json!({
        "document_kind": "swbpipe.desktop.native_reopen_replies",
        "note": "Written by stored_custody_tests.rs from the actual commands on a real store (the session's native Save and Record Run, a session reset, then the reopen, the historical panel's reads and the session's Save Project from the restored handle; the store's path written $STORE, each restored handle $HANDLE); NATIVE_REOPEN_REPLIES_WRITE=1 rewrites it.",
        "source_path": REPLAY_SOURCE,
        "open": {"command": OPEN_COMMAND, "args": {"projectId": project_id}, "reply": {"ok": true, "body": "json", "value": webview_value(opened, &handle)}},
        "read": {"command": RUN_COMMAND, "args": {"projectId": project_id, "recordingId": recording_id}, "reply": {"ok": true, "body": "json", "value": webview_value(read, &read_handle)}},
        "open_refused": {"command": OPEN_COMMAND, "args": {"projectId": project_id}, "reply": {"ok": true, "body": "json", "value": refused}},
        "requests": answered,
    });
    let written = format!("{}\n", serde_json::to_string_pretty(&document).unwrap());
    let target = root().join(REOPEN_REPLIES);
    if std::env::var_os("NATIVE_REOPEN_REPLIES_WRITE").is_some() {
        std::fs::write(&target, &written).unwrap();
    }
    assert!(std::fs::read_to_string(&target).unwrap_or_default() == written, "the committed reopen replies are the commands' replies (NATIVE_REOPEN_REPLIES_WRITE=1 rewrites them)");
    std::fs::remove_dir_all(&dir).unwrap();
    assert_eq!(registry.pool().reserved_total(), 0);
}
