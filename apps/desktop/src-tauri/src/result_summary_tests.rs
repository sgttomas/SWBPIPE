//! C1 slice 2: S, the summary of a retained result (`result_summary`).
//!
//! - **Committed outcomes.** Every case of `fixtures/results/result_summary_cases.json`
//!   (written by `resultSummaryCases.ts`: the result fixtures the TypeScript
//!   builders' tests and the replay use, each with its model, and invented
//!   cases for the withheld, missing, tied, signed and mixed-unit paths) is
//!   built here and must equal its committed response in
//!   `fixtures/results/result_summary_outcomes.json`, byte for byte.
//!   `RESULT_SUMMARY_OUTCOMES_WRITE=1` rewrites that file. The vitest leg
//!   (`resultSummaryParity.test.ts`) decodes the same responses and compares
//!   them with the TypeScript builders over the full rows.
//! - Each case whose standing states findings is also read through the
//!   command on a real retained job, with the same bytes.
//! - The planes are checked bit for bit against the rows, and the layout's
//!   refusals by name.
use super::*;
use crate::command_ingress::test_support::headers;
use crate::command_ingress::INGRESS_ARGS_JSON_V1;
pub(crate) use crate::native_verdict::tests::gate;
use crate::memory_pool::test_host::ScriptedHost;
use crate::memory_pool::{MemoryPool, PressureLevel, ResourceRefusal};
use crate::result_planes::{decode, Decoded, DISPLAY_COLUMNS, MAGIC, SOURCE_OFFSETS, SOURCE_REFS, STRESS_COLUMNS};
use crate::solve_jobs::test_support::wait_terminal;
use crate::solve_jobs::SolveJobError;
use crate::solve_worker::test_support::Gate;
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use std::sync::Arc;
use std::time::Duration;

const CASES: &str = "fixtures/results/result_summary_cases.json";
const OUTCOMES: &str = "fixtures/results/result_summary_outcomes.json";
const MODEL: &[u8] = br#"{"project":{"id":"p"},"nodes":[1,2,3]}"#;

fn root() -> std::path::PathBuf {
    std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../..")
}
fn read_text(path: &str) -> String {
    std::fs::read_to_string(root().join(path)).unwrap_or_else(|e| panic!("{path}: {e}"))
}

// ---------------------------------------------------------------------------
// Cases and outcomes
// ---------------------------------------------------------------------------

enum StandingSpec {
    None,
    Findings { eligible: bool, findings: Vec<String> },
    Health { eligible: bool, health: Value, findings: Vec<String> },
}

struct SummaryCase {
    name: String,
    source: String,
    model: String,
    standing: StandingSpec,
}

/// A case's text: a file's own text, a member of a file (by JSON pointer)
/// written by serde_json, or an inline text.
fn text_of(reference: &Value) -> String {
    if let Some(text) = reference["text"].as_str() {
        return text.to_string();
    }
    let path = reference["path"].as_str().expect("a path or a text");
    let pointer = reference["pointer"].as_str().unwrap_or("");
    let text = read_text(path);
    if pointer.is_empty() {
        return text;
    }
    let value: Value = serde_json::from_str(&text).unwrap();
    serde_json::to_string(value.pointer(pointer).unwrap_or_else(|| panic!("{path}#{pointer}"))).unwrap()
}

fn cases() -> Vec<SummaryCase> {
    let file: Value = serde_json::from_str(&read_text(CASES)).unwrap();
    file["cases"]
        .as_array()
        .unwrap()
        .iter()
        .map(|case| {
            let standing = match &case["standing"] {
                Value::Null => StandingSpec::None,
                s if s.get("health").is_some() => StandingSpec::Health {
                    eligible: s["eligible"].as_bool().unwrap(),
                    health: s["health"].clone(),
                    findings: s.get("findings").and_then(Value::as_array).map_or_else(Vec::new, |f| f.iter().map(|f| f.as_str().unwrap().to_string()).collect()),
                },
                s => StandingSpec::Findings {
                    eligible: s["eligible"].as_bool().unwrap(),
                    findings: s["findings"].as_array().unwrap().iter().map(|f| f.as_str().unwrap().to_string()).collect(),
                },
            };
            SummaryCase { name: case["name"].as_str().unwrap().into(), source: text_of(&case["result"]), model: text_of(&case["model"]), standing }
        })
        .collect()
}

/// A case's response, built from its parsed texts.
fn built(case: &SummaryCase) -> Vec<u8> {
    let source: Value = serde_json::from_str(&case.source).unwrap();
    let model: Value = serde_json::from_str(&case.model).unwrap();
    let (health, standing) = match &case.standing {
        StandingSpec::None => (Value::Null, None),
        StandingSpec::Findings { eligible, findings } => {
            let findings_list = findings.clone();
            let findings = serde_json::to_string(findings).unwrap();
            let text = open_pipe_stress_operation_applier::numerical_health_json(&case.source, Some(&findings)).unwrap();
            let health: Value = serde_json::from_str(&text).unwrap();
            let view = tables::health_view(&health);
            (health, Some(Standing { eligible: *eligible, health: view, findings: findings_list }))
        }
        StandingSpec::Health { eligible, health, findings } => (health.clone(), Some(Standing { eligible: *eligible, health: tables::health_view(health), findings: findings.clone() })),
    };
    let presentation = crate::diagnostics_presentation::facts(&case.source, &source, None, None);
    build(&case.name, &source, &model, standing.as_ref(), &health, None, &presentation, |_| Ok::<(), ()>(())).unwrap().0
}

pub(crate) fn base64(bytes: &[u8]) -> String {
    const ALPHABET: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::with_capacity(bytes.len().div_ceil(3) * 4);
    for chunk in bytes.chunks(3) {
        let n = (chunk[0] as u32) << 16 | (*chunk.get(1).unwrap_or(&0) as u32) << 8 | *chunk.get(2).unwrap_or(&0) as u32;
        for i in 0..4 {
            if i <= chunk.len() {
                out.push(ALPHABET[(n >> (18 - 6 * i) & 63) as usize] as char);
            } else {
                out.push('=');
            }
        }
    }
    out
}

fn sha256(bytes: &[u8]) -> String {
    Sha256::digest(bytes).iter().map(|b| format!("{b:02x}")).collect()
}

#[test]
fn summaries_are_the_committed_outcomes() {
    let cases = cases();
    assert!(cases.len() >= 30, "{} cases", cases.len());
    let entries: Vec<Value> = cases
        .iter()
        .map(|case| {
            let bytes = built(case);
            json!({"name": case.name, "length": bytes.len(), "sha256": sha256(&bytes), "response": base64(&bytes)})
        })
        .collect();
    let outcomes = json!({
        "document_kind": "swbpipe.test.result_summary_outcomes",
        "note": "Written by RESULT_SUMMARY_OUTCOMES_WRITE=1 cargo test summaries_are_the_committed_outcomes (apps/desktop/src-tauri); read by resultSummaryParity.test.ts.",
        "cases": entries,
    });
    let text = serde_json::to_string_pretty(&outcomes).unwrap() + "\n";
    if std::env::var("RESULT_SUMMARY_OUTCOMES_WRITE").is_ok() {
        std::fs::write(root().join(OUTCOMES), &text).unwrap();
        return;
    }
    let committed: Value = serde_json::from_str(&read_text(OUTCOMES)).unwrap();
    let committed = committed["cases"].as_array().unwrap();
    assert_eq!(committed.len(), entries.len(), "the committed outcomes list another set of cases");
    let misses: Vec<String> = entries
        .iter()
        .zip(committed)
        .filter(|(got, want)| got["name"] != want["name"] || got["sha256"] != want["sha256"] || got["response"] != want["response"])
        .map(|(got, want)| format!("{} (committed {}): {} != {}", got["name"], want["name"], got["sha256"], want["sha256"]))
        .collect();
    assert!(misses.is_empty(), "{} summaries differ from the committed outcomes:\n{}", misses.len(), misses.join("\n"));
}

// ---------------------------------------------------------------------------
// The planes, bit for bit
// ---------------------------------------------------------------------------

fn code_value<'v>(values: &'v [Value], code: f64) -> Option<&'v Value> {
    assert!(code.fract() == 0.0 && code >= -1.0 && code < values.len() as f64, "code {code} of {} values", values.len());
    (code >= 0.0).then(|| &values[code as usize])
}

/// The display rows: every row of a viewport kind, and each row an
/// intensified-bending row names (the last row of its id).
fn expected_display(rows: &[Value]) -> (Vec<usize>, Vec<Vec<i64>>) {
    let kinds: Vec<&str> = [
        "displacement_magnitude",
        "global_nodal_displacement_x",
        "global_nodal_displacement_y",
        "global_nodal_displacement_z",
        "global_nodal_rotation_x",
        "global_nodal_rotation_y",
        "global_nodal_rotation_z",
        tables::REACTION_COMPONENT_KIND,
        tables::REACTION_FORCE_MAGNITUDE_KIND,
        tables::REACTION_MOMENT_MAGNITUDE_KIND,
    ]
    .into_iter()
    .chain(tables::COLOUR_QUANTITIES.iter().map(|q| q.1))
    .collect();
    let last = |id: &Value| rows.iter().rposition(|row| row.get("id") == Some(id)).map_or(-1, |i| i as i64);
    let mut sources = std::collections::BTreeSet::new();
    let mut refs = vec![Vec::new(); rows.len()];
    for (i, row) in rows.iter().enumerate() {
        if row["kind"] == "component_equal_factor_intensified_bending_stress_v1" {
            for reference in row["source_result_refs"].as_array().map(Vec::as_slice).unwrap_or(&[]) {
                let at = last(reference);
                refs[i].push(at);
                if at >= 0 {
                    sources.insert(at as usize);
                }
            }
        }
    }
    let display: Vec<usize> = (0..rows.len()).filter(|i| rows[*i]["kind"].as_str().is_some_and(|k| kinds.contains(&k)) || sources.contains(i)).collect();
    let refs = display.iter().map(|i| refs[*i].clone()).collect();
    (display, refs)
}

fn same_bits(plane: f64, value: Option<&Value>) -> bool {
    match tables::finite(value) {
        Some(x) => plane.to_bits() == x.to_bits(),
        None => plane.is_nan(),
    }
}

fn check_planes(name: &str, source: &Value, decoded: &Decoded) {
    let rows = tables::rows(source);
    let header = &decoded.header;
    let values = header["values"].as_array().unwrap();
    let (display, refs) = expected_display(rows);
    let ordinals = decoded.plane("display.ordinal");
    assert_eq!(ordinals.iter().map(|o| *o as usize).collect::<Vec<_>>(), display, "{name}: display rows");
    assert_eq!(header["display"]["rows"], json!(display.len()), "{name}");
    let members: [fn(&Value) -> Option<&Value>; 10] = [
        |r| r.get("kind"),
        |r| r.get("entity_ref"),
        |r| r.get("basis_ref"),
        |r| r.get("unit"),
        |r| tables::meta(r, "coordinate_system"),
        |r| tables::meta(r, "component"),
        |r| tables::meta(r, "location"),
        |r| tables::meta(r, "basis"),
        |r| tables::meta(r, "sign_convention"),
        |r| r.get("dimension"),
    ];
    let offsets = decoded.plane(SOURCE_OFFSETS);
    let source_refs = decoded.plane(SOURCE_REFS);
    assert_eq!(offsets.len(), display.len() + 1, "{name}");
    assert_eq!(offsets[display.len()] as usize, source_refs.len(), "{name}");
    for (i, &ordinal) in display.iter().enumerate() {
        let row = &rows[ordinal];
        assert!(same_bits(decoded.plane("display.value")[i], row.get("value")), "{name}: row {ordinal}'s value");
        for (column, member) in members.iter().enumerate() {
            let plane = decoded.plane(DISPLAY_COLUMNS[column + 2]);
            assert_eq!(code_value(values, plane[i]), member(row), "{name}: row {ordinal}'s {}", DISPLAY_COLUMNS[column + 2]);
        }
        let got: Vec<i64> = source_refs[offsets[i] as usize..offsets[i + 1] as usize].iter().map(|r| *r as i64).collect();
        assert_eq!(got, refs[i], "{name}: row {ordinal}'s sources");
    }
    // Stress rows: each group's admitted rows, in row order, bit for bit.
    let cases = header["tables"]["support_load_cases"].as_array().unwrap();
    let mut covered = 0usize;
    for group in header["tables"]["stress_ratio"]["groups"].as_array().unwrap() {
        let (first, count) = (group["rows"]["first"].as_u64().unwrap() as usize, group["rows"]["count"].as_u64().unwrap() as usize);
        assert_eq!(first, covered, "{name}: groups are contiguous");
        covered += count;
        let mut previous = None;
        for i in first..first + count {
            let ordinal = decoded.plane("stress.ordinal")[i] as usize;
            assert!(previous.map_or(true, |p| p < ordinal), "{name}: row order in {}", group["id"]);
            previous = Some(ordinal);
            let row = &rows[ordinal];
            assert_eq!(row["kind"], group["ref"], "{name}");
            assert!(same_bits(decoded.plane("stress.value")[i], row.get("value")), "{name}: stress row {ordinal}");
            let case = &cases[decoded.plane("stress.case")[i] as usize];
            assert_eq!(Some(case["key"].as_str().unwrap().to_string()), tables::basis_key(row.get("basis_ref")), "{name}");
            assert_eq!(code_value(values, decoded.plane("stress.entity_ref")[i]), row.get("entity_ref"), "{name}");
            assert_eq!(code_value(values, decoded.plane("stress.unit")[i]), row.get("unit"), "{name}");
            let text = |key| tables::meta(row, key).filter(|v| v.is_string()).cloned().unwrap_or(Value::Null);
            assert_eq!(code_value(values, decoded.plane("stress.station")[i]), Some(&text("location")), "{name}");
            assert_eq!(code_value(values, decoded.plane("stress.component")[i]), Some(&text("component")), "{name}");
            let basis = tables::section_basis_of(row).map_or(Value::Null, |b| json!(b));
            assert_eq!(code_value(values, decoded.plane("stress.section_basis")[i]), Some(&basis), "{name}");
            code_value(values, decoded.plane("stress.case_label")[i]).expect("a label");
        }
    }
    assert_eq!(covered, decoded.plane("stress.ordinal").len(), "{name}");
    for column in STRESS_COLUMNS {
        assert_eq!(decoded.plane(column).len(), covered, "{name}: {column}");
    }
}

#[test]
fn the_planes_are_the_rows_bit_for_bit() {
    for case in cases() {
        let bytes = built(&case);
        let decoded = decode(&bytes).unwrap_or_else(|e| panic!("{}: {e}", case.name));
        let source: Value = serde_json::from_str(&case.source).unwrap();
        assert_eq!(decoded.header["row_count"], json!(tables::rows(&source).len()));
        check_planes(&case.name, &source, &decoded);
    }
}

/// The layout: the magic, the header's little-endian length, zero padding to
/// 8, the planes 8-aligned from the buffer's start, nothing after the last.
#[test]
fn the_layout_is_exact_and_little_endian() {
    let case = cases().into_iter().find(|c| c.name.starts_with("results/preview_physics_connected_sparse")).unwrap();
    let bytes = built(&case);
    assert_eq!(&bytes[..8], MAGIC);
    let header_len = u64::from_le_bytes(bytes[8..16].try_into().unwrap()) as usize;
    let header: Value = serde_json::from_slice(&bytes[16..16 + header_len]).unwrap();
    let start = (16 + header_len).div_ceil(8) * 8;
    assert!(bytes[16 + header_len..start].iter().all(|b| *b == 0));
    assert_eq!(bytes.len(), start + header["planes_bytes"].as_u64().unwrap() as usize);
    let first = &header["planes"][0];
    assert_eq!(first["name"], "display.ordinal");
    let ordinal = f64::from_le_bytes(bytes[start..start + 8].try_into().unwrap());
    assert_eq!(ordinal, decode(&bytes).unwrap().plane("display.ordinal")[0]);
}

/// Assembles a response from a header and planes, for the refusal cases.
fn assemble(mut header: Value, planes: &[(&str, u64, Vec<f64>)], pad: u8, extra: &[u8]) -> Vec<u8> {
    let mut body = Vec::new();
    let mut descriptors = Vec::new();
    for (name, offset, values) in planes {
        descriptors.push(json!({"name": name, "offset": offset, "count": values.len()}));
        body.extend(values.iter().flat_map(|v| v.to_le_bytes()));
    }
    header["planes"] = json!(descriptors);
    if header.get("planes_bytes").is_none() {
        header["planes_bytes"] = json!(body.len());
    }
    let text = serde_json::to_vec(&header).unwrap();
    let mut out = MAGIC.to_vec();
    out.extend((text.len() as u64).to_le_bytes());
    out.extend(&text);
    while out.len() % 8 != 0 {
        out.push(pad);
    }
    out.extend(body);
    out.extend(extra);
    out
}

#[test]
fn a_malformed_or_truncated_response_is_refused_by_name() {
    let good = assemble(json!({"x": 1}), &[("a", 0, vec![1.0, -0.0]), ("b", 16, vec![f64::NAN])], 0, &[]);
    let decoded = decode(&good).unwrap();
    assert_eq!(decoded.plane("a")[1].to_bits(), (-0.0f64).to_bits());
    assert!(decoded.plane("b")[0].is_nan());
    let refused = |bytes: &[u8], reason: &str| {
        let error = decode(bytes).unwrap_err();
        assert!(error.starts_with(result_planes::MALFORMED) && error.contains(reason), "{error} (wanted {reason})");
    };
    // Every truncation is refused.
    for len in 0..good.len() {
        assert!(decode(&good[..len]).is_err(), "a response cut at {len} bytes was read");
    }
    refused(&good[..15], "not a result summary");
    let mut foreign = good.clone();
    foreign[0] = b'X';
    refused(&foreign, "not a result summary");
    let mut long = good.clone();
    long[8..16].copy_from_slice(&u64::MAX.to_le_bytes());
    refused(&long, "the header runs past the end");
    refused(&[good.clone(), vec![0]].concat(), "remaining bytes");
    refused(&assemble(json!({"x": 1}), &[("a", 0, vec![1.0])], 7, &[]), "padding is not zero");
    refused(&assemble(json!({"x": 1}), &[("a", 0, vec![1.0]), ("b", 16, vec![2.0])], 0, &[]), "not where the previous one ends");
    refused(&assemble(json!({"x": 1}), &[("a", 0, vec![1.0]), ("a", 8, vec![2.0])], 0, &[]), "stated twice");
    refused(&assemble(json!({"planes_bytes": 16}), &[("a", 0, vec![1.0])], 0, &[0; 8]), "bytes follow the last plane");
    refused(&assemble(json!({"planes_bytes": 8}), &[("a", 0, vec![1.0, 2.0])], 0, &[]), "remaining bytes");
    let mut text_header = good.clone();
    text_header[16] = b'[';
    refused(&text_header, "the header is not JSON");
}

// ---------------------------------------------------------------------------
// S grows with entities and sets, not with station rows
// ---------------------------------------------------------------------------

/// An invented rack: `pipes` members in a line, a support at every fourth
/// node, three load cases and a combination; per member and set, `kinds`
/// stress kinds at the five stations and two section bases each.
fn rack(pipes: usize, kinds: usize) -> (Value, Value, Value) {
    let nodes: Vec<Value> = (0..=pipes).map(|i| json!({"id": format!("node:{i}"), "position": {"x": i, "y": 0, "z": 0}})).collect();
    let pipe_segments: Vec<Value> = (0..pipes).map(|i| json!({"id": format!("pipe:{i}"), "from": format!("node:{i}"), "to": format!("node:{}", i + 1)})).collect();
    let supports: Vec<Value> = (0..=pipes).step_by(4).map(|i| json!({"id": format!("support:{i}"), "node": format!("node:{i}"), "family": "guide"})).collect();
    let sets: Vec<Value> = ["L1", "L2", "L3"].iter().map(|c| json!({"ref_type": "load_case", "ref_id": c})).chain([json!({"ref_type": "combination", "ref_id": "C1"})]).collect();
    let model = json!({
        "nodes": nodes, "pipe_segments": pipe_segments, "supports": supports, "components": [],
        "load_cases": [{"id": "L1", "label": "One"}, {"id": "L2", "label": "Two"}, {"id": "L3", "label": "Three"}],
        "combinations": [{"id": "C1", "label": "Sum"}]
    });
    let mut rows = Vec::new();
    let mut value = 0.5f64;
    let mut next = || {
        value = value * 1.000_37 + 0.013;
        value
    };
    for (s, set) in sets.iter().enumerate() {
        for i in 0..=pipes {
            for kind in ["global_nodal_displacement_x", "global_nodal_displacement_y", "global_nodal_displacement_z", "global_nodal_rotation_x", "global_nodal_rotation_y", "global_nodal_rotation_z", "displacement_magnitude"] {
                rows.push(json!({"id": format!("r:{s}:{kind}:node:{i}"), "kind": kind, "entity_ref": format!("node:{i}"), "basis_ref": set, "value": next(), "unit": "mm", "metadata": {"coordinate_system": "global"}}));
            }
        }
        for i in (0..=pipes).step_by(4) {
            for component in ["Fx", "Fy", "Fz", "Mx", "My", "Mz"] {
                rows.push(json!({"id": format!("r:{s}:reaction:{i}:{component}"), "kind": tables::REACTION_COMPONENT_KIND, "entity_ref": format!("support:{i}"), "basis_ref": set, "value": next(), "unit": "N", "metadata": {"coordinate_system": "global", "component": component, "sign_convention": "support-on-pipe"}}));
            }
        }
        for i in 0..pipes {
            for (kind, _) in tables::STRESS_KINDS.iter().take(kinds) {
                for station in ["end_i", "quarter_1", "midspan", "quarter_3", "end_j"] {
                    for basis in ["nominal_section", "reduced_section"] {
                        rows.push(json!({
                            "id": format!("r:{s}:{kind}:pipe:{i}:{station}:{basis}"), "kind": kind, "entity_ref": format!("pipe:{i}"), "basis_ref": set,
                            "value": next(), "unit": "Pa", "metadata": {"coordinate_system": "pipe_section", "location": station, "component": "sigma_plus", "basis": format!("station; section_basis={basis}"), "sign_convention": "j-side section action"}
                        }));
                    }
                }
            }
        }
    }
    let source = json!({
        "schema_version": "0.2.0", "document_kind": "mechanics_result", "run_id": "run:rack", "model_ref": "model:rack",
        "status": {"mechanics": "MECHANICS_SOLVED", "rule_check": "not_run", "professional_acceptance": "not_claimed"},
        "summary": {}, "results": rows, "diagnostics": []
    });
    let health_cases: Vec<Value> = ["L1", "L2", "L3"]
        .iter()
        .map(|c| json!({"case_id": c, "state": "checks_passed", "code": null, "integrity_diagnostic_id": null, "rcond": null, "conditioning_sensitive": false, "causes": [], "record_eligible": true}))
        .collect();
    let health = json!({
        "route": "generic", "verdict_only": false,
        "cases": health_cases,
        "combinations": [{"combination_id": "C1", "state": "checks_passed", "cases": ["L1", "L2", "L3"], "withheld": false}]
    });
    (source, model, health)
}

fn rack_summary(pipes: usize, kinds: usize) -> (usize, usize, usize) {
    let (source, model, health) = rack(pipes, kinds);
    let standing = Standing { eligible: true, health: tables::health_view(&health), findings: Vec::new() };
    let presentation = crate::diagnostics_presentation::facts(&serde_json::to_string(&source).unwrap(), &source, None, None);
    let bytes = build("rack", &source, &model, Some(&standing), &health, None, &presentation, |_| Ok::<(), ()>(())).unwrap().0;
    let header_len = u64::from_le_bytes(bytes[8..16].try_into().unwrap()) as usize;
    let decoded = decode(&bytes).unwrap();
    check_planes("rack", &source, &decoded);
    (header_len, bytes.len() - header_len, serde_json::to_string(&source).unwrap().len())
}

#[test]
fn s_json_grows_with_entities_and_sets_not_station_rows() {
    // The same 40 members and 4 sets, with 1 and then 12 stress kinds at every
    // station and basis: 12 times the station rows.
    let (header_1, planes_1, text_1) = rack_summary(40, 1);
    let (header_12, planes_12, text_12) = rack_summary(40, 12);
    assert!(text_12 > 5 * text_1, "{text_1} -> {text_12}");
    assert!(planes_12 > 5 * planes_1, "{planes_1} -> {planes_12}");
    // The JSON part adds only each new kind's group and its name.
    assert!(header_12 < header_1 + 12 * 1024, "S's JSON part grew with station rows: {header_1} -> {header_12}");
    assert!(header_12 * 10 < text_12, "S's JSON part is not small beside the envelope: {header_12} of {text_12}");
    // Twice the members, about twice the JSON part.
    let (header_80, _, _) = rack_summary(80, 12);
    assert!(header_80 < header_12 * 9 / 4 && header_80 > header_12 * 3 / 2, "{header_12} -> {header_80}");
}

// ---------------------------------------------------------------------------
// The command: admission, custody and the executor
// ---------------------------------------------------------------------------

fn gated(host: &Arc<ScriptedHost>) -> (SolveJobRegistry, Arc<Gate>) {
    let gate = Gate::new("summary");
    let pool = MemoryPool::with_timing(host.clone(), Duration::from_millis(5), Duration::from_millis(40), Duration::from_millis(5));
    pool.set_max_running_workers(16);
    let registry = SolveJobRegistry::with_hooks(pool, gate.launcher(), Arc::new(|job: Box<dyn FnOnce() + Send + 'static>| std::thread::Builder::new().spawn(job).map(drop)));
    (registry, gate)
}

fn retained(registry: &SolveJobRegistry, gate: &Gate, text: &str) -> String {
    let started = gate.started_count();
    let receipt = registry.start(MODEL, None).unwrap_or_else(|e| panic!("{e:?}"));
    gate.wait_started(started + 1);
    gate.release(text);
    let status = wait_terminal(registry, &receipt.job_id);
    assert_eq!(status.state, "completed", "{status:?}");
    receipt.job_id
}

fn args(job_id: &str, model: &str, standing: Value) -> Value {
    json!({"jobId": job_id, "modelJson": model, "standing": standing})
}
fn body(args: &Value) -> InvokeBody {
    InvokeBody::Raw(serde_json::to_vec(args).unwrap())
}
fn read_summary(registry: &SolveJobRegistry, args: &Value) -> Result<Vec<u8>, CommandError<String>> {
    let (raw, lease) = reserve(registry, &body(args), &headers(Some(INGRESS_ARGS_JSON_V1)))?;
    run(registry.clone(), raw, lease)
}
fn refusal(error: CommandError<String>) -> ResourceRefusal {
    match error {
        CommandError::Ingress(SolveJobError::ResourceUnavailable { refusal, .. }) => refusal,
        other => panic!("not a resource refusal: {other:?}"),
    }
}
fn invalid_message(error: CommandError<String>) -> String {
    match error {
        CommandError::Ingress(SolveJobError::InvalidRequest { message }) => message,
        other => panic!("not an invalid request: {other:?}"),
    }
}

const DEMO: &str = "fixtures/product_preview/invented_demo_result_preview_physics_1_sparse.json";
const DEMO_MODEL: &str = "fixtures/product_preview/invented_demo_model.json";
fn eligible() -> Value {
    json!({"eligible": true, "findings": []})
}

/// The command's bytes are `build`'s for every case whose standing states
/// findings (or none), read from a real retained job; the result stays
/// retained and the command's own leases are released.
#[test]
fn the_command_reads_each_case_from_a_retained_job() {
    let host = ScriptedHost::normal();
    let (registry, gate) = gated(&host);
    let mut read = 0;
    for case in cases() {
        let standing = match &case.standing {
            StandingSpec::Health { .. } => continue,
            StandingSpec::None => Value::Null,
            StandingSpec::Findings { eligible, findings } => json!({"eligible": eligible, "findings": findings}),
        };
        let job = retained(&registry, &gate, &case.source);
        let held = registry.pool().reserved_total();
        let mut want = built(&case);
        // The job id is the command's; the case's name stands for it in `built`.
        let got = read_summary(&registry, &args(&job, &case.model, standing)).unwrap_or_else(|e| panic!("{}: {e:?}", case.name));
        let decoded = decode(&got).unwrap();
        assert_eq!(decoded.header["job_id"], json!(job));
        let mut header = decoded.header.clone();
        header["job_id"] = json!(case.name);
        let want_decoded = decode(&want).unwrap();
        assert_eq!(header, want_decoded.header, "{}", case.name);
        assert_eq!(decoded.planes.len(), want_decoded.planes.len());
        for ((name, got), (_, want)) in decoded.planes.iter().zip(&want_decoded.planes) {
            assert!(got.iter().zip(want).all(|(a, b)| a.to_bits() == b.to_bits()) && got.len() == want.len(), "{}: {name}", case.name);
        }
        want.clear();
        assert_eq!(registry.pool().reserved_total(), held, "{}", case.name);
        assert!(registry.status(&job).unwrap().result_available);
        registry.dispose_result(&job).unwrap();
        read += 1;
    }
    assert!(read >= 20, "{read}");
    assert_eq!(registry.pool().reserved_total(), 0);
}

#[test]
fn the_summary_needs_a_known_job_and_well_formed_args() {
    let host = ScriptedHost::normal();
    let (registry, gate) = gated(&host);
    let model = read_text(DEMO_MODEL);
    assert!(invalid_message(read_summary(&registry, &args("job-404", &model, Value::Null)).unwrap_err()).starts_with("unknown solve job"));
    let job = retained(&registry, &gate, &read_text(DEMO));
    // The standing is null or {eligible, findings}; the model text is required.
    for bad in [json!({"jobId": job, "standing": null}), args(&job, &model, json!({"eligible": "yes", "findings": []})), args(&job, &model, json!({"eligible": true}))] {
        let message = invalid_message(read_summary(&registry, &bad).unwrap_err());
        assert!(message.contains(COMMAND), "{message}");
    }
    match read_summary(&registry, &args(&job, "{", eligible())).unwrap_err() {
        CommandError::Command(text) => assert_eq!(text, "WASM-ENGINE-INPUT-JSON-INVALID: model is not valid JSON: EOF while parsing an object at line 1 column 1"),
        other => panic!("{other:?}"),
    }
    match reserve(&registry, &body(&args(&job, &model, Value::Null)), &headers(None)) {
        Err(CommandError::Ingress(SolveJobError::InvalidRequest { message })) => assert!(message.starts_with("INGRESS-HEADER-REQUIRED"), "{message}"),
        other => panic!("{:?}", other.map(|_| ())),
    }
    // A delivered result is no longer held natively.
    registry.take_result(&job).unwrap();
    let message = invalid_message(read_summary(&registry, &args(&job, &model, Value::Null)).unwrap_err());
    assert!(message.starts_with("PREVIEW-SOLVE-RESULT-ALREADY-DELIVERED"), "{message}");
    registry.dispose_result(&job).unwrap();
    assert_eq!(registry.pool().reserved_total(), 0);
}

/// The parse lease is admitted before the parse allocates: refused by name,
/// nothing near the parse allocated, and the projection never reached.
#[test]
fn a_refused_parse_lease_allocates_nothing_and_never_reaches_the_projection() {
    let host = ScriptedHost::normal();
    let (registry, gate) = gated(&host);
    let text = read_text(DEMO);
    let model = read_text(DEMO_MODEL);
    let job = retained(&registry, &gate, &text);
    let materialization = ingress::prescan(text.as_bytes()).unwrap().materialization_bytes;
    let held = gate::hold(&registry, "read", true);
    let (raw, lease) = reserve(&registry, &body(&args(&job, &model, eligible())), &headers(Some(INGRESS_ARGS_JSON_V1))).unwrap();
    host.set(|s| s.headroom_bytes = Some(materialization / 2));
    let handle = registry.clone();
    let (outcome, measured) = ingress::counting::measure(|| run(handle, raw, lease));
    assert!(matches!(refusal(outcome.unwrap_err()), ResourceRefusal::HeadroomInsufficient { .. }));
    assert_eq!(held.0.entered(), 0, "the projection was reached");
    assert!(measured.peak_priced < 64 * 1024 && measured.peak_priced * 100 < materialization, "{measured:?} against {materialization}");
    host.set(|s| s.pressure = PressureLevel::Warning);
    host.set(|s| s.headroom_bytes = Some(64 * crate::memory_pool::test_host::GIB));
    assert!(matches!(refusal(read_summary(&registry, &args(&job, &model, eligible())).unwrap_err()), ResourceRefusal::PressureElevated { .. }));
    host.set(|s| s.pressure = PressureLevel::Normal);
    assert!(read_summary(&registry, &args(&job, &model, eligible())).is_ok());
    assert_eq!(held.0.entered(), 1);
    drop(held);
    registry.dispose_result(&job).unwrap();
    assert_eq!(registry.pool().reserved_total(), 0);
}

/// Per-row combination evidence is counted from the borrowed source, never
/// cloned into a temporary Value tree while the source parse is held.
#[test]
fn combination_evidence_is_filtered_before_it_is_copied() {
    let source = |payload: &str| json!({
        "contract_evidence": {"other": {"status": "kept"}, "exact_combinations": [{
            "combination_id": "comb:1", "status": "kept",
            "rows": vec![json!({"payload": payload}); 128],
            "recoveries": vec![json!({"payload": payload}); 128],
            "missing_sources": vec![json!({"payload": payload}); 128],
        }]},
    });
    let small = source("row");
    let large = source(&"x".repeat(4096));
    let expected = envelope(&small);
    let (projected, allocations) = ingress::counting::measure(|| envelope(&large));
    assert_eq!(projected, expected);
    assert_eq!(projected.2[0], json!({"combination_id": "comb:1", "rows": 128, "recoveries": 128, "missing_sources": 128}));
    assert!(allocations.peak_priced < 64 * 1024, "{allocations:?}");
    assert_eq!(large["contract_evidence"]["exact_combinations"][0]["rows"][0]["payload"].as_str().unwrap().len(), 4096);
}

/// The response's lease is asked for its exact length after the counting
/// pass and before the response is allocated; a refusal allocates nothing
/// of the planes' size.
#[test]
fn the_response_is_admitted_at_its_exact_length_before_it_is_allocated() {
    let (source, model, health) = rack(10, 18);
    let standing = Standing { eligible: true, health: tables::health_view(&health), findings: Vec::new() };
    // The diagnostics presentation facts are read in the same pass before admission
    // (`result_summary::run`): measured with it below.
    let text = serde_json::to_string(&source).unwrap();
    let presentation = crate::diagnostics_presentation::facts(&text, &source, None, None);
    let mut asked = None;
    let (bytes, ()) = build("rack", &source, &model, Some(&standing), &health, None, &presentation, |length| {
        asked = Some(length);
        Ok::<(), ()>(())
    })
    .unwrap();
    assert_eq!(asked, Some(bytes.len() as u64));
    let planes = decode(&bytes).unwrap().header["planes_bytes"].as_u64().unwrap();
    let (refused, measured) = ingress::counting::measure(|| {
        let presentation = crate::diagnostics_presentation::facts(&text, &source, None, None);
        build("rack", &source, &model, Some(&standing), &health, None, &presentation, |_| Err::<(), _>("refused"))
    });
    assert_eq!(refused.unwrap_err(), "refused");
    // Before admission the working set is the tables' and header's, bounded by
    // entities and sets: the same members with 18 times the station rows (the
    // planes' rows) hold almost the same, far below the planes' size.
    let (few, ..) = rack(10, 1);
    let few_text = serde_json::to_string(&few).unwrap();
    let (_, few_measured) = ingress::counting::measure(|| {
        let presentation = crate::diagnostics_presentation::facts(&few_text, &few, None, None);
        build("rack", &few, &model, Some(&standing), &health, None, &presentation, |_| Err::<(), _>("refused"))
    });
    assert!(measured.peak_priced < few_measured.peak_priced + planes / 4, "{measured:?} against {few_measured:?} and planes of {planes} bytes");
    let (_, admitted) = ingress::counting::measure(|| build("rack", &source, &model, Some(&standing), &health, None, &presentation, |_| Ok::<(), ()>(())));
    assert!(admitted.peak_priced >= bytes.len() as u64, "{admitted:?}");
}

/// The take is refused busy while a summary reads the result, and a
/// disposal during a read leaves the read whole; the bytes and their lease
/// go together when the read ends.
#[test]
fn custody_holds_while_a_summary_reads() {
    let host = ScriptedHost::normal();
    let (registry, gate) = gated(&host);
    let text = read_text(DEMO);
    let model = read_text(DEMO_MODEL);
    let job = retained(&registry, &gate, &text);
    let want = read_summary(&registry, &args(&job, &model, eligible())).unwrap();
    let result_lease = registry.pool().reserved_total();
    for dispose in [false, true] {
        let held = gate::hold(&registry, "read", false);
        let (registry2, job2, model2) = (registry.clone(), job.clone(), model.clone());
        let reader = std::thread::spawn(move || read_summary(&registry2, &args(&job2, &model2, eligible())));
        assert!(held.0.wait_entered(1, Duration::from_secs(30)));
        if dispose {
            let receipt = registry.dispose_result(&job).unwrap();
            assert!(receipt.released);
            assert!(!registry.status(&job).unwrap().result_available);
        } else {
            let message = match registry.take_result(&job).unwrap_err() {
                SolveJobError::InvalidRequest { message } => message,
                other => panic!("{other:?}"),
            };
            assert!(message.starts_with("PREVIEW-SOLVE-RESULT-BUSY"), "{message}");
        }
        held.0.open();
        let got = reader.join().unwrap().unwrap();
        let (mut a, b) = (decode(&got).unwrap(), decode(&want).unwrap());
        a.header["job_id"] = b.header["job_id"].clone();
        assert_eq!(a.header, b.header);
        drop(held);
        if !dispose {
            assert_eq!(registry.pool().reserved_total(), result_lease);
        }
    }
    // The disposed result's bytes and lease went when the read ended.
    assert_eq!(registry.pool().reserved_total(), 0);
    let message = invalid_message(read_summary(&registry, &args(&job, &model, eligible())).unwrap_err());
    assert!(message.starts_with("PREVIEW-SOLVE-RESULT-UNAVAILABLE"), "{message}");
}

fn runtime_workers() -> usize {
    let workers = tauri::async_runtime::handle().inner().metrics().num_workers();
    assert!(workers > 0 && workers * 2 + 2 <= 512, "{workers} runtime workers");
    workers
}

/// Admission and projection run in a blocking task: more summaries than the
/// runtime has workers are held inside it at once, at each stage, and
/// another async command still completes.
#[test]
fn admission_and_projection_run_off_the_async_executor() {
    let host = ScriptedHost::normal();
    let (registry, gate) = gated(&host);
    let job = retained(&registry, &gate, &read_text(DEMO));
    // A model text of 2 MiB: admission prescans and parses it.
    let model = read_text(DEMO_MODEL);
    let padded = format!("{}, \"pad\": \"{}\"}}", model.trim_end().trim_end_matches('}'), "x".repeat(2 << 20));
    let commands = runtime_workers() * 2 + 2;
    for stage in ["admit", "read"] {
        let held = gate::hold(&registry, stage, false);
        let handles: Vec<_> = (0..commands)
            .map(|_| {
                let (registry, body) = (registry.clone(), body(&args(&job, &padded, eligible())));
                tauri::async_runtime::spawn(async move { summary(&registry, &body, &headers(Some(INGRESS_ARGS_JSON_V1))).await })
            })
            .collect();
        assert!(held.0.wait_entered(commands, Duration::from_secs(60)), "{stage}: only {} of {commands} commands entered", held.0.entered());
        let (sender, receiver) = std::sync::mpsc::channel();
        let (probe_registry, probe_job) = (registry.clone(), job.clone());
        tauri::async_runtime::spawn(async move {
            let _ = sender.send(probe_registry.status(&probe_job).map(|status| status.state));
        });
        let probe = receiver.recv_timeout(Duration::from_secs(10));
        assert_eq!(probe.unwrap_or_else(|_| panic!("{stage}: the runtime ran no other task")).unwrap(), "completed");
        held.0.open();
        for handle in handles {
            assert!(decode(&tauri::async_runtime::block_on(handle).unwrap().unwrap()).is_ok(), "{stage}");
        }
        drop(held);
    }
    registry.dispose_result(&job).unwrap();
    assert_eq!(registry.pool().reserved_total(), 0);
}

// ---------------------------------------------------------------------------
// JavaScript's readings
// ---------------------------------------------------------------------------

#[test]
fn numbers_and_strings_read_as_javascript_reads_them() {
    for (x, text) in [
        (0.0, "0"),
        (-0.0, "0"),
        (1.0, "1"),
        (-2.5, "-2.5"),
        (0.1, "0.1"),
        (1e21, "1e+21"),
        (1e20, "100000000000000000000"),
        (1.5e-7, "1.5e-7"),
        (1e-6, "0.000001"),
        (123456789.125, "123456789.125"),
        (5e-324, "5e-324"),
        (1.7976931348623157e308, "1.7976931348623157e+308"),
        (2f64.powi(53) + 2.0, "9007199254740994"),
    ] {
        assert_eq!(tables::js_number(x), text, "{x:e}");
    }
    // serde_json reads `-0` as negative zero, as JSON.parse does.
    let zero: Value = serde_json::from_str("-0").unwrap();
    assert_eq!(zero.as_f64().unwrap().to_bits(), (-0.0f64).to_bits());
    // UTF-16 order puts a supplementary character before U+FFFD; code points do not.
    assert_eq!(tables::utf16_cmp("\u{1F600}", "\u{FFFD}"), std::cmp::Ordering::Less);
    assert!("\u{1F600}" > "\u{FFFD}");
}



/// Operating-case slice 1b (main's `derivedRowNote.test.ts`, "a declared operating comparison"): a
/// subtraction declaring `operating_minus_sustained` keeps the plain subtraction's basis, is drawn
/// as one solved state with no derived note, and only the navigator names it; the same row with the
/// plain subtraction's sign convention is not named.
#[test]
fn a_declared_operating_comparison_is_drawn_as_a_plain_subtraction_and_named_in_the_navigator() {
    use crate::result_summary_tables::{combination_notes, declared_difference_note, derived_row_note, is_one_solved_state, navigator_cases};
    let sign = "positive value follows explicit user result-state subtraction (minuend minus subtrahend) of matching source result sign conventions; operating minus sustained difference: a signed difference of two independently solved states, each using its own reported support state and carrying its own numerical standing under the static, history-free friction model; derived from case results; not an equilibrium state";
    let declared = json!({"kind": "global_nodal_displacement_x", "value": 1, "unit": "mm", "entity_ref": "node:b", "id": "result:combination:d",
        "basis_ref": {"ref_type": "combination", "ref_id": "comb:o-s"},
        "metadata": {"component": "ux", "coordinate_system": "global", "location": "node", "basis": "explicit_user_result_state_subtraction", "sign_convention": sign}});
    let rows = vec![declared.clone()];
    assert_eq!(derived_row_note(&declared), None);
    assert!(is_one_solved_state(&declared, &combination_notes(&rows)));
    assert_eq!(declared_difference_note(&declared), Some("operating minus sustained difference"));
    let labels = |row: &Value| navigator_cases(&json!({"results": [row]})).iter().map(|case| case["label"].as_str().unwrap().to_string()).collect::<Vec<_>>();
    assert_eq!(labels(&declared), ["Combination comb:o-s (operating minus sustained difference)"]);
    assert_eq!(navigator_cases(&json!({"results": [declared.clone()]}))[0]["note"], json!("operating minus sustained difference"));
    let mut plain = declared.clone();
    plain["metadata"]["sign_convention"] = json!("positive value follows explicit user result-state subtraction (minuend minus subtrahend) of matching source result sign conventions; a signed difference of solved states, not an equilibrium state");
    assert_eq!(declared_difference_note(&plain), None);
    assert_eq!(labels(&plain), ["Combination comb:o-s"]);
    // A load-case row stating the sign is not a combination's: not named.
    let mut case_row = declared.clone();
    case_row["basis_ref"] = json!({"ref_type": "load_case", "ref_id": "load:L-1"});
    assert_eq!(declared_difference_note(&case_row), None);
}

/// S-K1 R-6/R-7 (`supportLoadSummary.ts`): a support's along-direction rows are listed per case
/// as `along` (exactly one row: its value, unit, id, sign convention and derivation) or, with
/// more than one, none with `alongDetail` stating why; `direction` is the model support's stored
/// `direction` member when its x, y and z are numbers. Along rows are never a column or an extreme.
#[test]
fn along_direction_rows_are_listed_per_case_and_never_a_column() {
    use crate::result_summary_tables::{support_load_cases, support_load_summaries, SUPPORT_ALONG_DIRECTION_KIND};
    let l = |case: &str| json!({"ref_type": "load_case", "ref_id": case});
    let fx = |support: &str, case: &str, value: f64| json!({"id": format!("r:{support}:{case}"), "kind": "support_reaction_component_v2", "entity_ref": support,
        "value": value, "unit": "N", "basis_ref": l(case), "metadata": {"component": "Fx", "coordinate_system": "global", "sign_convention": "global +x"}});
    let along = |id: &str, support: &str, case: &str, value: Value, metadata: Value| json!({"id": id, "kind": SUPPORT_ALONG_DIRECTION_KIND, "entity_ref": support,
        "value": value, "unit": "N", "basis_ref": l(case), "metadata": metadata});
    let md = json!({"component": "along_direction", "coordinate_system": "support_direction", "sign_convention": "along +d"});
    let model = json!({"supports": [
        {"id": "S1", "node": "n1", "family": "line_stop", "direction": {"x": 1, "y": 1, "z": -0.0}},
        {"id": "S2", "node": "n2", "family": "line_stop", "direction": {"x": "1", "y": 0, "z": 0}},
        {"id": "S3", "node": "n3", "family": "anchor"}
    ], "load_cases": [{"id": "L1"}, {"id": "L2"}]});
    let source = json!({"status": {"mechanics": "MECHANICS_SOLVED"}, "results": [
        fx("S1", "L1", 1.0), fx("S1", "L2", -2.0), fx("S2", "L1", 3.0), fx("S3", "L1", 4.0),
        along("a1", "S1", "L1", json!(5.5), md.clone()),
        along("a2", "S1", "L2", json!(1.0), md.clone()), along("a3", "S1", "L2", json!(2.0), md.clone()),
        along("a4", "S2", "L1", json!(0.0), Value::Null),
        along("a5", "S3", "L1", Value::Null, md.clone())
    ]});
    let cases = support_load_cases(&model, &source);
    // DEL-07-05 REQ-019: without a numerical standing no case is withheld: each lists its along value,
    // with the standing unavailable (the values historical).
    let unavailable = support_load_summaries(&model, &source, &cases, None);
    let first = &unavailable["supports"][0]["rows"][0];
    assert_eq!(first["standing"]["basis"], "unavailable");
    assert_eq!(first["standing"]["checksPassed"], false);
    assert_eq!(first["along"]["resultId"], "a1");
    assert_eq!(unavailable["standingLine"], first["standing"]["text"]);
    let health_cases: Vec<Value> = ["L1", "L2"].iter().map(|id| json!({"case_id": id, "state": "checks_passed",
        "code": null, "integrity_diagnostic_id": null, "rcond": null, "conditioning_sensitive": false, "causes": [], "record_eligible": true})).collect();
    let health = json!({"route": "generic", "verdict_only": false, "combinations": [], "cases": health_cases});
    let standing = Standing { eligible: true, health: tables::health_view(&health), findings: Vec::new() };
    let summaries = support_load_summaries(&model, &source, &cases, Some(&standing));
    let supports = summaries["supports"].as_array().unwrap();
    let row = |s: usize, case: &str| supports[s]["rows"].as_array().unwrap().iter().find(|r| r["case"]["basis"]["ref_id"] == case).unwrap().clone();
    assert_eq!(row(0, "L1")["along"], json!({"value": 5.5, "unit": "N", "resultId": "a1", "signConvention": "along +d", "derivation": null}));
    assert_eq!(row(0, "L1")["alongDetail"], Value::Null);
    assert_eq!(row(0, "L2")["along"], Value::Null);
    assert_eq!(row(0, "L2")["alongDetail"], json!("more than one along-direction row was emitted for this case; none is listed"));
    assert_eq!(row(1, "L1")["along"], json!({"value": 0.0, "unit": "N", "resultId": "a4", "signConvention": null, "derivation": null}));
    // A value that is not a number is not indexed (as the webview's `Number.isFinite`).
    assert_eq!((row(2, "L1")["along"].clone(), row(2, "L1")["alongDetail"].clone()), (Value::Null, Value::Null));
    assert_eq!(supports[0]["direction"], json!({"x": 1, "y": 1, "z": -0.0}));
    assert_eq!(supports[1]["direction"], Value::Null, "a direction member that is not three numbers");
    assert_eq!(supports[2]["direction"], Value::Null, "no direction member");
    for support in supports {
        for r in support["rows"].as_array().unwrap() {
            assert!(r["values"].as_object().unwrap().keys().all(|k| k == "Fx"), "an along row is never a column: {r}");
        }
        assert!(support["extremes"].as_array().unwrap().iter().all(|e| e["column"] != "along_direction"));
    }
}

/// Release exit criterion 18: S's header carries each case's support-state confirmation outcome
/// from the reader's standing record, so the desktop states a state the solver reports established
/// as the solver's report; none without a standing.
#[test]
fn the_header_carries_each_cases_support_confirmation() {
    let (source_text, model_text) = (read_text(DEMO), read_text(DEMO_MODEL));
    let (source, model): (Value, Value) = (serde_json::from_str(&source_text).unwrap(), serde_json::from_str(&model_text).unwrap());
    let findings = serde_json::to_string(&Vec::<String>::new()).unwrap();
    let health: Value = serde_json::from_str(&open_pipe_stress_operation_applier::numerical_health_json(&source_text, Some(&findings)).unwrap()).unwrap();
    let standing = Standing { eligible: true, health: tables::health_view(&health), findings: Vec::new() };
    let presentation = crate::diagnostics_presentation::facts(&source_text, &source, None, None);
    let header = |standing: Option<&Standing>| decode(&build("demo", &source, &model, standing, &health, None, &presentation, |_| Ok::<(), ()>(())).unwrap().0).unwrap().header;
    let confirmations = header(Some(&standing))["support_confirmations"].clone();
    let outcomes: Vec<&str> = confirmations.as_array().unwrap().iter().map(|c| c["outcome"].as_str().unwrap()).collect();
    assert!(outcomes.contains(&"solver_reported_established"), "{confirmations}");
    assert!(header(None).get("support_confirmations").is_none());
}

/// Release exit criterion 18: a confirmation that quotes its reason
/// (`not_established_detail_quoted`) carries the solver's reason, so the desktop
/// shows it beneath the statement that says it is quoted; every other outcome
/// carries none.
#[test]
fn the_header_carries_a_quoted_confirmation_detail() {
    let corpus: Value = serde_json::from_str(&read_text("fixtures/results/preview_physics_held_status_corpus.json")).unwrap();
    let entry = corpus["documents"].as_array().unwrap().iter().find(|d| d["name"] == "h15c_zero_limit").unwrap();
    let source_text = serde_json::to_string(&entry["document"]).unwrap();
    let (source, model) = (entry["document"].clone(), entry["model"].clone());
    let findings = serde_json::to_string(&Vec::<String>::new()).unwrap();
    let health: Value = serde_json::from_str(&open_pipe_stress_operation_applier::numerical_health_json(&source_text, Some(&findings)).unwrap()).unwrap();
    let standing = Standing { eligible: false, health: tables::health_view(&health), findings: Vec::new() };
    let presentation = crate::diagnostics_presentation::facts(&source_text, &source, None, None);
    let header = decode(&build("held", &source, &model, Some(&standing), &health, None, &presentation, |_| Ok::<(), ()>(())).unwrap().0).unwrap().header;
    let confirmations = header["support_confirmations"].as_array().unwrap().clone();
    let quoted: Vec<&Value> = confirmations.iter().filter(|c| c["outcome"] == "not_established_detail_quoted").collect();
    assert!(!quoted.is_empty(), "{confirmations:?}");
    for c in &quoted {
        assert!(c["detail"].as_str().is_some_and(|d| !d.is_empty()), "{c}");
    }
    for c in confirmations.iter().filter(|c| c["outcome"] != "not_established_detail_quoted") {
        assert_eq!(c["detail"], Value::Null, "{c}");
    }
}

/// Release exit criterion 18: a restored run's S (`modelUse: "confirmations"`)
/// reads its support-state confirmations with the saved model and every table
/// with no model: its header is the no-model read's, but for the
/// confirmations, which are the model read's. Any other `modelUse` is refused.
#[test]
fn a_confirmations_only_model_reads_the_confirmations_and_no_table() {
    let host = ScriptedHost::normal();
    let (registry, gate) = gated(&host);
    let model = read_text(DEMO_MODEL);
    let job = retained(&registry, &gate, &read_text(DEMO));
    let standing = json!({"eligible": false, "findings": []});
    let header = |args: &Value| decode(&read_summary(&registry, args).unwrap()).unwrap().header;
    let with_model = header(&args(&job, &model, standing.clone()));
    let without_model = header(&args(&job, "null", standing.clone()));
    let mut confirmations_only = args(&job, &model, standing.clone());
    confirmations_only["modelUse"] = json!("confirmations");
    let restored = header(&confirmations_only);
    // With no model the header has no confirmations member: the plain read is the summary it was
    // before they were added.
    assert!(without_model.get("support_confirmations").is_none(), "{}", without_model["support_confirmations"]);
    assert!(with_model["support_confirmations"].as_array().unwrap().iter().any(|c| c["outcome"] == "solver_reported_established"));
    assert_eq!(restored["support_confirmations"], with_model["support_confirmations"]);
    let mut expected = without_model.clone();
    expected["support_confirmations"] = with_model["support_confirmations"].clone();
    assert_eq!(restored, expected);
    let mut other = args(&job, &model, standing);
    other["modelUse"] = json!("tables");
    assert!(matches!(read_summary(&registry, &other), Err(CommandError::Command(message)) if message.contains("modelUse")));
    registry.dispose_result(&job).unwrap();
    assert_eq!(registry.pool().reserved_total(), 0);
}

/// Release exit criterion 18: S's confirmations are given only where today's reader reads the
/// result (readable and solved), as the browser path gives them (`reader_report_standing_json`).
/// The invented demo recorded before RT-A4, held as a restored run under its recorded table and
/// read with its saved model for its confirmations, has none; held as a solve of the same bytes
/// (no table), today's reader refuses it, so it has none either.
#[test]
fn a_run_today_s_reader_does_not_read_has_no_confirmations() {
    let host = ScriptedHost::normal();
    let (registry, gate) = gated(&host);
    let text = read_text("fixtures/persistence/recorded_pre_rt_a4_pf/preview_physics_2/invented_demo_result_preview_physics_1_sparse.json");
    let model = read_text(DEMO_MODEL);
    let table = json!({"id": "openpipestress.result_semantics/0.3.0/preview-physics-2", "sha256": "1ccc9561cb4ce59d047f3dab7927a927c44a707efb3acb90e7b07a21b3bad0a2"});
    let confirmations = |job: &str| {
        let mut request = args(job, &model, json!({"eligible": false, "findings": []}));
        request["modelUse"] = json!("confirmations");
        decode(&read_summary(&registry, &request).unwrap()).unwrap().header.get("support_confirmations").cloned()
    };
    let restored = crate::native_replay_tests::restored(&registry, &text, &table);
    assert!(registry.held_result(&restored).unwrap().recorded_table().is_some());
    assert_eq!(confirmations(&restored), None, "a run held under its recorded table");
    registry.dispose_result(&restored).unwrap();
    let solve = retained(&registry, &gate, &text);
    assert_eq!(confirmations(&solve), None, "the same bytes under today's tables, which the reader refuses");
    registry.dispose_result(&solve).unwrap();
    assert_eq!(registry.pool().reserved_total(), 0);
}

/// Release exit criterion 18: a run held under a recorded table that today's reader reads gives the
/// confirmations exactly as the browser path does (`standaloneNumericalHealth` reads them with today's
/// reader and the model, whatever table the run is held under): the nonlinear demo, whose bytes are
/// unchanged since the pre-S-K1 tables, restored under its registered pre-S-K1 table, gives the same
/// outcomes as the same bytes solved today.
#[test]
fn a_recorded_run_today_s_reader_reads_has_its_confirmations() {
    let host = ScriptedHost::normal();
    let (registry, gate) = gated(&host);
    let text = read_text(DEMO);
    let model = read_text(DEMO_MODEL);
    let table = json!({"id": "openpipestress.result_semantics/0.3.0/preview-physics-2", "sha256": "563db3c7c44279face3adc60a76a512de38520357e89ea4b49ad11d20946db89"});
    let confirmations = |job: &str| {
        let mut request = args(job, &model, json!({"eligible": false, "findings": []}));
        request["modelUse"] = json!("confirmations");
        decode(&read_summary(&registry, &request).unwrap()).unwrap().header.get("support_confirmations").cloned()
    };
    let solve = retained(&registry, &gate, &text);
    let today = confirmations(&solve).expect("the solved demo has its confirmations");
    registry.dispose_result(&solve).unwrap();
    assert!(today.as_array().unwrap().iter().any(|c| c["outcome"] == "solver_reported_established"), "{today}");
    let restored = crate::native_replay_tests::restored(&registry, &text, &table);
    assert!(registry.held_result(&restored).unwrap().recorded_table().is_some());
    assert_eq!(confirmations(&restored), Some(today), "a recorded run today's reader reads");
    registry.dispose_result(&restored).unwrap();
    assert_eq!(registry.pool().reserved_total(), 0);
}

/// Release exit criterion 18: a solved nonlinear document today's reader does not read (here its
/// semantic contract is one the reader does not support) has no confirmations, though the
/// standing record could be derived from its messages and model alone; the unchanged document has
/// them.
#[test]
fn an_unreadable_solved_document_has_no_confirmations() {
    let host = ScriptedHost::normal();
    let (registry, gate) = gated(&host);
    let model = read_text(DEMO_MODEL);
    let mut source: Value = serde_json::from_str(&read_text(DEMO)).unwrap();
    let confirmations = |text: &str| {
        let job = retained(&registry, &gate, text);
        let header = decode(&read_summary(&registry, &args(&job, &model, json!({"eligible": false, "findings": []}))).unwrap()).unwrap().header;
        registry.dispose_result(&job).unwrap();
        header.get("support_confirmations").cloned().unwrap_or(Value::Null)
    };
    assert!(confirmations(&read_text(DEMO)).as_array().is_some_and(|cases| cases.iter().any(|c| c["outcome"] == "solver_reported_established")));
    source["producer"]["semantic_contract_id"] = json!("invented.unsupported_contract");
    assert_eq!(source["status"]["mechanics"], "MECHANICS_SOLVED");
    let unreadable = serde_json::to_string(&source).unwrap();
    let parsed: Value = serde_json::from_str(&unreadable).unwrap();
    let standing = rv::standing(&parsed, Some(&serde_json::from_str(&model).unwrap()), None);
    assert_eq!(open_pipe_stress_report_standing::reader_readability::readability(&parsed, &standing)["readable"], false, "{standing}");
    assert!(open_pipe_stress_report_standing::report_standing::historical_standing_record(&parsed, &serde_json::from_str(&model).unwrap(), &json!({"findings": []})).is_ok());
    assert_eq!(confirmations(&unreadable), Value::Null, "no member");
    assert_eq!(registry.pool().reserved_total(), 0);
}

/// A saved project that opens on main opens here: the optional confirmations read of a restored
/// run carries the saved model, so where the interactive ingress cap is smaller than the model text
/// that read is refused with an ingress error, and, under headroom too small for the model text, the
/// plain read of the same job that follows (`"null"`, no `modelUse`, as `nativeReopen.ts` falls back)
/// is admitted, has no confirmations member and leaves the pool holding only the result's own lease,
/// and the job's rows are then read from the same handle; the job is still held, and disposing it
/// releases everything.
#[test]
fn a_refused_confirmations_read_leaves_the_plain_read_and_the_job() {
    let host = ScriptedHost::normal();
    let (registry, gate) = gated(&host);
    let text = read_text(DEMO);
    let job = retained(&registry, &gate, &text);
    let held = registry.pool().reserved_total();
    let materialization = ingress::prescan(text.as_bytes()).unwrap().materialization_bytes;
    // A budget that admits the source's parse and S, and a model text larger than it.
    let budget = 2 * materialization;
    let mut model: Value = serde_json::from_str(&read_text(DEMO_MODEL)).unwrap();
    model["project"]["invented_padding"] = json!("x".repeat((4 * materialization + held) as usize));
    let model = serde_json::to_string(&model).unwrap();
    assert!(model.len() as u64 > budget && "null".len() as u64 * 1024 < budget);
    registry.configure_pool(8 * crate::memory_pool::test_host::GIB, budget, false).unwrap();
    let standing = json!({"eligible": false, "findings": []});
    let mut confirmations = args(&job, &model, standing.clone());
    confirmations["modelUse"] = json!("confirmations");
    assert!(matches!(refusal(read_summary(&registry, &confirmations).unwrap_err()), ResourceRefusal::IngressExceedsBudget { .. }));
    assert_eq!(registry.pool().reserved_total(), held);
    // Headroom that covers the held lease and a lease the budget admits, and not the model text.
    let headroom = held + budget;
    host.set(|s| s.headroom_bytes = Some(headroom));
    assert!(model.len() as u64 > headroom);
    let plain = decode(&read_summary(&registry, &args(&job, "null", standing)).unwrap()).unwrap();
    assert_eq!(plain.header["job_id"], json!(job));
    assert!(plain.header.get("support_confirmations").is_none());
    assert_eq!(registry.pool().reserved_total(), held, "the plain read leaves only the held result's own lease");
    let rows_args = json!({"jobId": job, "filter": {"case": "all", "family": "all", "frame": "all", "text": ""}, "offset": 0, "limit": 5});
    let command = crate::result_detail::ROWS_COMMAND;
    let (raw, lease) = crate::result_detail::reserve(&registry, &body(&rows_args), &headers(Some(INGRESS_ARGS_JSON_V1)), command).unwrap();
    let rows = crate::result_detail::run_rows(registry.clone(), raw, lease).unwrap();
    assert_eq!(&rows[..8], crate::result_detail::MAGIC);
    let length = u64::from_le_bytes(rows[8..16].try_into().unwrap()) as usize;
    let rows_header: Value = serde_json::from_slice(&rows[16..16 + length]).unwrap();
    assert!(rows_header["total"].as_u64().unwrap() > 0, "the rows are read from the same handle");
    assert!(registry.status(&job).unwrap().result_available, "the job is still held");
    registry.dispose_result(&job).unwrap();
    assert_eq!(registry.pool().reserved_total(), 0);
}

/// DEL-07-05 REQ-023, the one rule on the native store: S's tables state a case as one whose
/// solver checks found no problem only where the reader (read natively, as the host does,
/// `reader_dispatch_json`) finds nothing against the result its cases do not account for. The
/// given case is reader E's: the committed demo result with only its aggregate status set to
/// sensitive (C1; the reader finds NUMERICAL_INTEGRITY_NOT_QUALIFIED and
/// NUMERICAL_AGGREGATE_CONTRADICTION). Read with its model, and reopened (no model, its
/// reading's own findings taken out, `withoutModel`), every stated standing is the result's;
/// the unaltered demo reopened keeps its pass; read with a model naming one more case, the
/// coverage finding is the result's and no case reads as a pass.
mod health_one_rule {
    use super::*;

    const PASS: &str = "solver checks found no problem";

    fn c1_text() -> String {
        let mut source: Value = serde_json::from_str(&read_text(DEMO)).unwrap();
        source["numerical_quality"]["status"] = json!("sensitive");
        serde_json::to_string(&source).unwrap()
    }
    /// The reader's standing, read natively with `model` (none: "null"), as `{eligible, findings}`.
    fn native_standing(source: &str, model: &str) -> Value {
        let model = (model != "null").then_some(model);
        let dispatched: Value = serde_json::from_str(&open_pipe_stress_operation_applier::reader_dispatch_json(source, model, None).unwrap()).unwrap();
        json!({"eligible": dispatched["standing"]["eligible"], "findings": dispatched["standing"]["findings"]})
    }
    /// S's tables, read through the command on a retained job with `standing`.
    fn tables(source: &str, model: &str, standing: Value) -> Value {
        let host = ScriptedHost::normal();
        let (registry, gate) = gated(&host);
        let job = retained(&registry, &gate, source);
        let header = decode(&read_summary(&registry, &args(&job, model, standing)).unwrap()).unwrap().header;
        registry.dispose_result(&job).unwrap();
        header["tables"].clone()
    }
    const ROWS: [&str; 4] = [
        "result:nonlinear-support:support-NL-130-FRIC:state-code",
        "result:nonlinear-support:support-NL-140:state-code",
        "result:loadcase:load-L-200:nonlinear-support:support-NL-130-FRIC:state-code",
        "result:loadcase:load-L-200:nonlinear-support:support-NL-140:state-code",
    ];
    fn row_standings(tables: &Value) -> Vec<Value> {
        ROWS.iter().map(|id| tables["support_state_row_standings"][id].clone()).collect()
    }

    #[test]
    fn reader_e_document_states_the_result_standing_on_every_table() {
        let (c1, model) = (c1_text(), read_text(DEMO_MODEL));
        let words = "Result standing: not numerically eligible (NUMERICAL_INTEGRITY_NOT_QUALIFIED, NUMERICAL_AGGREGATE_CONTRADICTION).";
        let standing = native_standing(&c1, &model);
        assert_eq!(standing, json!({"eligible": false, "findings": ["NUMERICAL_INTEGRITY_NOT_QUALIFIED", "NUMERICAL_AGGREGATE_CONTRADICTION"]}));
        let with_model = tables(&c1, &model, standing);
        assert!(!with_model.to_string().contains(PASS), "{with_model}");
        assert!(with_model["displacement_extremes"].to_string().contains(words));
        assert!(with_model["support_load_summaries"].to_string().contains(words));
        assert_eq!(row_standings(&with_model), vec![json!(words); 4]);
        // Reopened: read without a model; its reading's own findings are the reading's.
        let mut reopened = native_standing(&c1, "null");
        assert_eq!(reopened["findings"], json!(["NUMERICAL_INTEGRITY_NOT_QUALIFIED", "REQUESTED_NUMERICAL_BASIS_UNAVAILABLE", "NUMERICAL_CASE_COVERAGE_INCOMPLETE", "NUMERICAL_AGGREGATE_CONTRADICTION"]));
        reopened["withoutModel"] = json!(true);
        let without_model = tables(&c1, "null", reopened);
        assert!(!without_model.to_string().contains(PASS), "{without_model}");
        assert_eq!(row_standings(&without_model), vec![json!(words); 4]);
    }

    /// Every standing the tables state (an object with `basis` and `text`), with the case key beside it
    /// where the value names one: (case key or "", text), distinct, in order of first appearance.
    fn standings_by_case(tables: &Value) -> Vec<(String, String)> {
        fn walk(value: &Value, case: &str, out: &mut Vec<(String, String)>) {
            match value {
                Value::Object(map) => {
                    let case = map.get("caseKey").and_then(Value::as_str).unwrap_or(case).to_string();
                    if let (Some(_), Some(Value::String(text))) = (map.get("basis"), map.get("text")) {
                        let found = (case.clone(), text.clone());
                        if !out.contains(&found) { out.push(found); }
                    }
                    for v in map.values() { walk(v, &case, out); }
                }
                Value::Array(items) => items.iter().for_each(|v| walk(v, case, out)),
                _ => {}
            }
        }
        let mut out = Vec::new();
        walk(tables, "", &mut out);
        out
    }
    /// M's second values on the native store, BY POSITION (DEL-07-05 REQ-019, REQ-023): the support
    /// load summaries' every extreme holds, as its value among the cases whose solver checks found no
    /// problem, load:L-200's own value at that support and column, max and min alike, because load:L-100
    /// is no longer among them. The expected values are derived here from the document's own load:L-200
    /// rows (`invented_demo_result_preview_physics_1_sparse.json`), not written and not from this code
    /// (the spring preload law, DEL-04-11 REQ-014, moved the demo's numbers): Fx to Mz the support's
    /// component rows; F and M its force and moment magnitude rows; ux to rz the rows of the support's node
    /// (`invented_demo_model.json`); none where the support has no such row. At main 4c6b3fff4e the
    /// same 196 positions held the extremes over both cases; 35 of them held load:L-100's number.
    const M_SUPPORTS: [&str; 7] = ["support:S-100", "support:S-120", "support:S-130", "support:NL-140", "support:NL-130-FRIC", "support:SH-140", "support:CE-120"];
    fn m_second_values(demo: &Value, model: &Value) -> Vec<(&'static str, [Option<f64>; 14])> {
        let rows = demo["results"].as_array().unwrap();
        let l200 = |entity: &str, kind: &str, component: Option<&str>| rows.iter().find(|row| row["basis_ref"]["ref_id"] == "load:L-200" && row["entity_ref"] == entity && row["kind"] == kind
            && component.is_none_or(|c| row["metadata"]["component"] == c)).and_then(|row| row["value"].as_f64());
        let node_kinds = ["global_nodal_displacement_x", "global_nodal_displacement_y", "global_nodal_displacement_z", "global_nodal_rotation_x", "global_nodal_rotation_y", "global_nodal_rotation_z"];
        M_SUPPORTS.iter().map(|&support| {
            let node = model["supports"].as_array().unwrap().iter().find(|s| s["id"] == support).unwrap()["node"].as_str().unwrap().to_string();
            let component = |c: &str| l200(support, "support_reaction_component_v2", Some(c));
            let mut values = [None; 14];
            values[..8].copy_from_slice(&[component("Fx"), component("Fy"), component("Fz"), l200(support, "support_reaction_force_magnitude_v2", None),
                component("Mx"), component("My"), component("Mz"), l200(support, "support_reaction_moment_magnitude_v2", None)]);
            for (k, kind) in node_kinds.iter().enumerate() { values[8 + k] = l200(&node, kind, None); }
            (support, values)
        }).collect()
    }
    const SUPPORT_COLUMNS: [&str; 14] = ["Fx", "Fy", "Fz", "F", "Mx", "My", "Mz", "M", "ux", "uy", "uz", "rx", "ry", "rz"];
    type SecondValue = ((String, String, &'static str), Option<(f64, String)>);
    /// The support load summaries' second values by position: (support, column, which) -> (value, case key).
    fn support_second_values(tables: &Value) -> Vec<SecondValue> {
        let mut out = Vec::new();
        for support in tables["support_load_summaries"]["supports"].as_array().unwrap() {
            let id = support["supportId"].as_str().or(support["id"].as_str()).unwrap().to_string();
            for extreme in support["extremes"].as_array().unwrap() {
                let column = extreme["column"].as_str().unwrap().to_string();
                for which in ["max", "min"] {
                    let cell = &extreme["checksPassed"][which];
                    let value = (!cell.is_null()).then(|| (cell["value"].as_f64().unwrap(), cell["caseKey"].as_str().unwrap().to_string()));
                    out.push(((id.clone(), column.clone(), which), value));
                }
            }
        }
        out
    }

    #[test]
    fn m_second_values_are_load_l200_own_values_by_position_and_c2_gives_none() {
        let model = read_text(DEMO_MODEL);
        let m = without_evidence(&[0]);
        let cells = support_second_values(&tables(&m, &model, native_standing(&m, &model)));
        let derived = m_second_values(&serde_json::from_str(&read_text(DEMO)).unwrap(), &serde_json::from_str(&model).unwrap());
        let expected: Vec<SecondValue> = derived.iter().flat_map(|(support, values)| SUPPORT_COLUMNS.iter().zip(values).flat_map(move |(column, value)| {
            ["max", "min"].map(|which| ((support.to_string(), column.to_string(), which), value.map(|v| (v, "load_case:load:L-200".to_string()))))
        })).collect();
        assert_eq!(cells.len(), 196, "M: 7 supports x 14 columns x max and min");
        assert_eq!(cells, expected, "M: each second value is load:L-200's own, by position");
        // C2: no case passes, so every extreme gives none, and the line says why.
        let c2 = without_evidence(&[0, 1]);
        let tables_c2 = tables(&c2, &model, native_standing(&c2, &model));
        let cells = support_second_values(&tables_c2);
        assert_eq!(cells.len(), 196);
        assert!(cells.iter().all(|(_, value)| value.is_none()), "C2: no second value");
        assert_eq!(tables_c2["support_load_summaries"]["standingLine"], json!("No case here has \"solver checks found no problem\": each value is shown with its case's numerical health, and there is no value among such cases to give beside it."));
    }

    /// The support load summaries' governing values by position (each extreme's maximum and minimum:
    /// value and case key), for "no governing value is withheld".
    fn support_governing_values(tables: &Value) -> Vec<Value> {
        tables["support_load_summaries"]["supports"].as_array().unwrap().iter().flat_map(|s| s["extremes"].as_array().unwrap().iter().map(|e| json!([s["supportId"], e["column"], e["max"]["value"], e["max"]["caseKey"], e["min"]["value"], e["min"]["caseKey"]]))).collect()
    }

    /// The demo read with a model naming one more case: the reader finds NUMERICAL_CASE_COVERAGE_INCOMPLETE,
    /// a finding of the whole result, so no case is stated as a pass and no extreme gives a second value
    /// (at main 4c6b3fff4e the same 196 positions each held one; the reviewer counted 180 fewer numeric
    /// cells), while every governing value is the one the demo read with its own model gives.
    #[test]
    fn the_demo_read_with_a_model_naming_one_more_case_gives_no_second_value_and_withholds_no_governing_value() {
        let model: Value = serde_json::from_str(&read_text(DEMO_MODEL)).unwrap();
        let mut more = model.clone();
        let mut extra = more["load_cases"][0].clone();
        extra["id"] = json!("load:L-999");
        more["load_cases"].as_array_mut().unwrap().push(extra);
        let (demo, model, more) = (read_text(DEMO), serde_json::to_string(&model).unwrap(), serde_json::to_string(&more).unwrap());
        let standing = native_standing(&demo, &more);
        assert_eq!(standing, json!({"eligible": false, "findings": ["NUMERICAL_CASE_COVERAGE_INCOMPLETE"]}));
        let tables_more = tables(&demo, &more, standing);
        let cells = support_second_values(&tables_more);
        assert_eq!(cells.len(), 196);
        assert!(cells.iter().all(|(_, value)| value.is_none()), "no second value where no case is stated as a pass");
        assert_eq!(tables_more["support_load_summaries"]["standingLine"], json!("Result standing: not numerically eligible (NUMERICAL_CASE_COVERAGE_INCOMPLETE). Every value here carries this standing."));
        let own = tables(&demo, &model, native_standing(&demo, &model));
        assert_eq!(support_governing_values(&tables_more), support_governing_values(&own), "no governing value is withheld");
        // C2 and M withhold none either.
        for positions in [vec![0usize], vec![0, 1]] {
            let altered = without_evidence(&positions);
            assert_eq!(support_governing_values(&tables(&altered, &model, native_standing(&altered, &model))), support_governing_values(&own));
        }
    }

    /// REQ-023, both kinds: M with the document's own status set to sensitive. The reader finds the
    /// contradiction (a finding of the whole result) and load:L-100's record rejected; every value of
    /// either case, in every table, carries the result's standing alone, never the record's.
    #[test]
    fn a_rejected_record_in_a_result_with_a_finding_of_the_whole_result_states_the_result_standing_alone() {
        let mut source: Value = serde_json::from_str(&without_evidence(&[0])).unwrap();
        source["numerical_quality"]["status"] = json!("sensitive");
        let (text, model) = (serde_json::to_string(&source).unwrap(), read_text(DEMO_MODEL));
        let findings = ["NUMERICAL_INTEGRITY_NOT_QUALIFIED", "NUMERICAL_CASE_EVIDENCE_INCOMPLETE", "NUMERICAL_AGGREGATE_CONTRADICTION"];
        let standing = native_standing(&text, &model);
        assert_eq!(standing, json!({"eligible": false, "findings": findings}));
        let words = format!("Result standing: not numerically eligible ({}).", findings.join(", "));
        let t = tables(&text, &model, standing);
        assert_eq!(standings_by_case(&t), [("", &words), ("load_case:load:L-100", &words), ("load_case:load:L-200", &words)].map(|(c, w)| (c.to_string(), w.to_string())));
        assert!(!t.to_string().contains(RECORD_WORDS));
        assert!(!unquoted(&t).contains(PASS));
    }

    /// A reviewer's document: the solver-written mixed result with one diagnostic id listed twice, so the
    /// reader adds NUMERICAL_EVIDENCE_ID_AMBIGUOUS, a finding of the whole result beside a sensitive case.
    /// One rule for every finding of the whole result (REQ-019): every value of either case, in every
    /// table, carries the result's standing; reopened (no model) the tables hold no value.
    #[test]
    fn the_mixed_result_with_an_ambiguous_id_states_the_result_standing_for_both_cases() {
        let mut source: Value = serde_json::from_str(&read_text("fixtures/results/health_one_rule_mixed-sparse_interactive.raw.json")).unwrap();
        let copy = source["diagnostics"].as_array().unwrap().iter().find(|d| d["id"] == "diagnostic:physics:rule-inputs-missing").unwrap().clone();
        source["diagnostics"].as_array_mut().unwrap().push(copy);
        let text = serde_json::to_string(&source).unwrap();
        let model = serde_json::to_string(&serde_json::from_str::<Value>(&read_text("fixtures/results/health_one_rule_mixed.request.json")).unwrap()["model"]).unwrap();
        let findings = ["NUMERICAL_INTEGRITY_NOT_QUALIFIED", "NUMERICAL_EVIDENCE_ID_AMBIGUOUS", "NUMERICAL_CASE_EVIDENCE_INCOMPLETE"];
        let standing = native_standing(&text, &model);
        assert_eq!(standing, json!({"eligible": false, "findings": findings}));
        let words = format!("Result standing: not numerically eligible ({}).", findings.join(", "));
        let with_model = tables(&text, &model, standing);
        assert_eq!(standings_by_case(&with_model), [("", &words), ("load_case:load:A", &words), ("load_case:load:B", &words)].map(|(c, w)| (c.to_string(), w.to_string())));
        assert!(!unquoted(&with_model).contains(PASS), "{with_model}");
        let mut reopened = native_standing(&text, "null");
        reopened["withoutModel"] = json!(true);
        let without_model = tables(&text, "null", reopened);
        assert!(standings_by_case(&without_model).is_empty(), "reopened with no model, the tables hold no value");
        assert!(!unquoted(&without_model).contains(PASS));
    }

    const RECORD_WORDS: &str = "Numerical standing: this case's record is not numerically eligible (NUMERICAL_CASE_EVIDENCE_INCOMPLETE).";
    /// The demo with `refs` replacing the evidence refs of the cases at `positions`.
    fn without_evidence(positions: &[usize]) -> String {
        let mut source: Value = serde_json::from_str(&read_text(DEMO)).unwrap();
        for &i in positions {
            source["numerical_quality"]["cases"][i]["evidence_refs"] = json!(["diagnostic:absent"]);
        }
        serde_json::to_string(&source).unwrap()
    }
    /// The tables with the words that name the state (a line, a second value's reason) taken out:
    /// what remains states a case's standing.
    fn unquoted(tables: &Value) -> String {
        tables.to_string().replace(&format!("\\\"{PASS}\\\""), "")
    }

    #[test]
    fn a_case_whose_record_the_reader_rejects_states_the_records_finding() {
        let model = read_text(DEMO_MODEL);
        // C2: every case's record rejected; with its model and reopened.
        let c2 = without_evidence(&[0, 1]);
        let standing = native_standing(&c2, &model);
        assert_eq!(standing, json!({"eligible": false, "findings": ["NUMERICAL_CASE_EVIDENCE_INCOMPLETE"]}));
        let with_model = tables(&c2, &model, standing);
        assert!(!unquoted(&with_model).contains(PASS), "{with_model}");
        assert!(with_model["support_load_summaries"].to_string().contains(RECORD_WORDS));
        assert_eq!(row_standings(&with_model), vec![json!(RECORD_WORDS); 4]);
        let mut reopened = native_standing(&c2, "null");
        reopened["withoutModel"] = json!(true);
        assert_eq!(row_standings(&tables(&c2, "null", reopened)), vec![json!(RECORD_WORDS); 4]);
        // M: the first case's record rejected; L-200 keeps its pass.
        let m = without_evidence(&[0]);
        let with_model = tables(&m, &model, native_standing(&m, &model));
        assert_eq!(row_standings(&with_model), vec![json!(RECORD_WORDS), json!(RECORD_WORDS), Value::Null, Value::Null]);
        assert!(with_model["support_load_summaries"].to_string().contains(RECORD_WORDS));
        assert!(with_model["support_load_summaries"].to_string().contains(&format!("Numerical health: {PASS}")));
        let mut reopened = native_standing(&m, "null");
        reopened["withoutModel"] = json!(true);
        assert_eq!(row_standings(&tables(&m, "null", reopened)), vec![json!(RECORD_WORDS), json!(RECORD_WORDS), Value::Null, Value::Null]);
    }

    #[test]
    fn the_mixed_result_the_solver_writes_keeps_its_pass_and_its_sensitive_case() {
        let source = read_text("fixtures/results/health_one_rule_mixed-sparse_interactive.raw.json");
        let request: Value = serde_json::from_str(&read_text("fixtures/results/health_one_rule_mixed.request.json")).unwrap();
        let model = serde_json::to_string(&request["model"]).unwrap();
        let standing = native_standing(&source, &model);
        assert_eq!(standing, json!({"eligible": false, "findings": ["NUMERICAL_INTEGRITY_NOT_QUALIFIED", "NUMERICAL_CASE_EVIDENCE_INCOMPLETE"]}));
        let tables = tables(&source, &model, standing);
        let extremes = tables["displacement_extremes"].to_string();
        assert!(extremes.contains(&format!("Numerical health: {PASS}")), "{extremes}");
        assert!(extremes.contains("Numerical health: sensitive"), "{extremes}");
        assert!(!tables.to_string().contains("not numerically eligible"), "{tables}");
    }

    #[test]
    fn a_reading_without_a_model_is_the_calls_and_one_with_a_model_is_the_results() {
        let (demo, model) = (read_text(DEMO), read_text(DEMO_MODEL));
        // The unaltered demo reopened: its reading's own findings raise no standing of the result.
        let mut reopened = native_standing(&demo, "null");
        assert_eq!(reopened["findings"], json!(["REQUESTED_NUMERICAL_BASIS_UNAVAILABLE", "NUMERICAL_CASE_COVERAGE_INCOMPLETE"]));
        reopened["withoutModel"] = json!(true);
        let without_model = tables(&demo, "null", reopened.clone());
        assert_eq!(row_standings(&without_model), vec![Value::Null; 4], "no row carries another standing");
        assert!(!without_model.to_string().contains("not numerically eligible"), "{without_model}");
        // The same findings, not marked as the reading's: of the result, every case carries them.
        reopened["withoutModel"] = json!(false);
        let unmarked = tables(&demo, "null", reopened);
        assert!(!unmarked.to_string().contains(PASS), "{unmarked}");
        // Read WITH a model that names one more case: the coverage finding is the result's.
        let mut more: Value = serde_json::from_str(&model).unwrap();
        let mut extra = more["load_cases"][0].clone();
        extra["id"] = json!("load:L-999");
        more["load_cases"].as_array_mut().unwrap().push(extra);
        let more = serde_json::to_string(&more).unwrap();
        let standing = native_standing(&demo, &more);
        assert_eq!(standing, json!({"eligible": false, "findings": ["NUMERICAL_CASE_COVERAGE_INCOMPLETE"]}));
        let with_more = tables(&demo, &more, standing);
        assert!(!with_more.to_string().contains(PASS), "{with_more}");
        assert_eq!(row_standings(&with_more), vec![json!("Result standing: not numerically eligible (NUMERICAL_CASE_COVERAGE_INCOMPLETE)."); 4]);
    }
}

/// DEL-07-05 REQ-023: the native summary command's argument `standing.withoutModel` (a restored
/// run's reading, read without a model) is a change at the web view's command boundary. Of the
/// ARGUMENT this holds: it takes the two findings a reading without a model raises of itself
/// (`READING_WITHOUT_MODEL_FINDINGS`) out of the findings the caller already supplies, before the
/// tables state a case's standing; it admits and withholds no row, value or table. Read for the
/// demo, the demo read with a model naming one more case, reader E's, C2, M and the mixed result the
/// solver writes, each read with its model and
/// without one, the command is read three ways, the argument absent (an older caller), false, and
/// true (for the reading with a model, a caller that lies), and compared with the same request's
/// reply before this change (`fixtures/results/native_summary_before_req023.json`, captured from
/// main 4c6b3fff4e by this same module with NATIVE_SUMMARY_BEFORE_WRITE=1): the planes (every
/// row's values) are the same; every number the tables carry was carried before or is a row's
/// value in the planes; no table states a pass where it did not before; and, BY POSITION (every
/// number at its JSON path in the tables), against main the rule changes only the listed cells: M's 35 second value numbers (`M_CHANGED_NUMBERS`, load:L-100's
/// at main, load:L-200's own now), and every second value of C2 and of the demo read with a model
/// naming one more case, where no case is stated as a pass and none is given. No other number of
/// these readings moves. The argument absent and false give the same cells; true for a reading that
/// has its model (a caller that lies) gives main's cells for the demo read with a model naming one
/// more case, and no more. `every_committed_document_states_what_it_stated` holds every committed
/// document unchanged by position. Absent is false,
/// byte for byte, and true is false with those two findings taken out (but for the numerical health
/// projection, which the flag leaves as the findings read it): the flag gives a caller nothing it
/// could not send before by omitting them from its findings. The demo these readings start from is read from
/// the stored copy as it stood when the capture was taken, kept beside the capture
/// (`native_summary_before_req023.demo_result.json`), because the committed demo result now carries the
/// spring preload law's answer (DEL-04-11 REQ-014).
mod without_model_flag {
    use super::*;
    use sha2::{Digest, Sha256};
    use std::collections::{BTreeMap, BTreeSet};

    const MIXED: &str = "fixtures/results/health_one_rule_mixed-sparse_interactive.raw.json";
    const MIXED_REQUEST: &str = "fixtures/results/health_one_rule_mixed.request.json";
    const BEFORE: &str = "fixtures/results/native_summary_before_req023.json";
    /// The demo result as it stood when BEFORE was captured: a wrapper whose `document` is the raw text of
    /// `git show 4c6b3fff4e:fixtures/product_preview/invented_demo_result_preview_physics_1_sparse.json`
    /// (blob a8bf4a83b590), spliced in byte for byte, so that the copy is no committed result document of its
    /// own (`numericalReadingCorpus.test.ts` walks fixtures/ for them).
    const BEFORE_DEMO: &str = "fixtures/results/native_summary_before_req023.demo_result.json";
    /// SHA-256 of the raw bytes of blob a8bf4a83b590 (commit 4c6b3fff4e's demo sparse result), the embedded
    /// document's bytes from the one after `"document": ` to the one before the wrapper's closing `}\n`.
    const BEFORE_DEMO_SHA256: &str = "dd1b91626e86627aac1f5419273519cbede1e87ef355bf5c1e130f78365e9627";

    /// The stored demo, read from the embedded document's own bytes, which must be main's blob: an edit of the
    /// wrapper that touches them fails here, by name.
    fn before_demo() -> Value {
        let text = read_text(BEFORE_DEMO);
        let key = "\"document\": ";
        let start = text.find(key).expect("the wrapper's document") + key.len();
        assert!(text.ends_with("}\n"), "{BEFORE_DEMO}: the wrapper ends with its closing brace and a newline");
        let embedded = &text[start..text.len() - 2];
        assert_eq!(format!("{:x}", Sha256::digest(embedded.as_bytes())), BEFORE_DEMO_SHA256, "{BEFORE_DEMO}: the embedded document is not blob a8bf4a83b590 of 4c6b3fff4e");
        let wrapper: Value = serde_json::from_str(&text).unwrap();
        let demo: Value = serde_json::from_str(embedded).unwrap();
        assert_eq!(wrapper["document"], demo, "{BEFORE_DEMO}: the wrapper's document is its embedded bytes");
        demo
    }
    const READING_OWN: [&str; 2] = ["REQUESTED_NUMERICAL_BASIS_UNAVAILABLE", "NUMERICAL_CASE_COVERAGE_INCOMPLETE"];

    /// (name, source text, model text): the demo, its three given alterations, and the mixed result.
    fn documents() -> Vec<(&'static str, String, String)> {
        let demo = before_demo();
        let model = read_text(DEMO_MODEL);
        let mut c1 = demo.clone();
        c1["numerical_quality"]["status"] = json!("sensitive");
        let mut c2 = demo.clone();
        for case in c2["numerical_quality"]["cases"].as_array_mut().unwrap() {
            case["evidence_refs"] = json!(["diagnostic:absent"]);
        }
        let mut m = demo.clone();
        m["numerical_quality"]["cases"][0]["evidence_refs"] = json!(["diagnostic:absent"]);
        let mixed_model = serde_json::to_string(&serde_json::from_str::<Value>(&read_text(MIXED_REQUEST)).unwrap()["model"]).unwrap();
        let text = |v: &Value| serde_json::to_string(v).unwrap();
        let more = {
            let mut more: Value = serde_json::from_str(&model).unwrap();
            let mut extra = more["load_cases"][0].clone();
            extra["id"] = json!("load:L-999");
            more["load_cases"].as_array_mut().unwrap().push(extra);
            serde_json::to_string(&more).unwrap()
        };
        const PS: &str = "fixtures/product_preview/pressure_source/physics_source/n05-sparse_interactive.raw.json";
        let ps_model = serde_json::to_string(&serde_json::from_str::<Value>(&read_text("fixtures/product_preview/pressure_source/physics_source/n05.request.json")).unwrap()["model"]).unwrap();
        vec![
            ("pressure-source n05", read_text(PS), ps_model),
            ("demo", text(&demo), model.clone()),
            ("demo, a model naming one more case,", text(&demo), more),
            ("C1", text(&c1), model.clone()),
            ("C2", text(&c2), model.clone()),
            ("M", text(&m), model),
            ("mixed", read_text(MIXED), mixed_model),
        ]
    }
    /// The reader's findings for the document, read natively with the model, or with none ("null").
    fn findings(source: &str, model: &str) -> Value {
        let model = (model != "null").then_some(model);
        let dispatched: Value = serde_json::from_str(&open_pipe_stress_operation_applier::reader_dispatch_json(source, model, None).unwrap()).unwrap();
        json!({"eligible": dispatched["standing"]["eligible"], "findings": dispatched["standing"]["findings"]})
    }
    fn reply(source: &str, model: &str, standing: Value) -> Vec<u8> {
        let host = ScriptedHost::normal();
        let (registry, gate) = gated(&host);
        let job = retained(&registry, &gate, source);
        let bytes = read_summary(&registry, &args(&job, model, standing)).unwrap();
        registry.dispose_result(&job).unwrap();
        bytes
    }
    /// What the comparison reads of a reply: a digest of the planes, every number the tables carry
    /// (as bits), and the JSON path of every standing the tables state as a pass.
    fn digest(bytes: &[u8]) -> Value {
        let decoded = decode(bytes).unwrap();
        let mut planes = Sha256::new();
        let mut plane_values = BTreeSet::new();
        for (name, values) in &decoded.planes {
            planes.update(name.as_bytes());
            for v in values {
                planes.update(v.to_bits().to_le_bytes());
                plane_values.insert(format!("{:016x}", v.to_bits()));
            }
        }
        let (mut numbers, mut passes) = (BTreeSet::new(), Vec::new());
        fn walk(value: &Value, path: String, numbers: &mut BTreeSet<String>, passes: &mut Vec<String>) {
            match value {
                Value::Object(map) => {
                    if map.get("checksPassed") == Some(&json!(true)) && map.get("basis") == Some(&json!("case_health")) {
                        passes.push(path.clone());
                    }
                    map.iter().for_each(|(k, v)| walk(v, format!("{path}/{k}"), numbers, passes));
                }
                Value::Array(items) => items.iter().enumerate().for_each(|(i, v)| walk(v, format!("{path}/{i}"), numbers, passes)),
                Value::Number(n) => {
                    numbers.insert(format!("{:016x}", n.as_f64().unwrap().to_bits()));
                }
                _ => {}
            }
        }
        walk(&decoded.header["tables"], String::new(), &mut numbers, &mut passes);
        // Every number at its place: its JSON path in the tables and its bits.
        fn place(value: &Value, path: String, out: &mut Vec<String>) {
            match value {
                Value::Object(map) => map.iter().for_each(|(k, v)| place(v, format!("{path}/{k}"), out)),
                Value::Array(items) => items.iter().enumerate().for_each(|(i, v)| place(v, format!("{path}/{i}"), out)),
                Value::Number(n) => out.push(format!("{path}={:016x}", n.as_f64().unwrap().to_bits())),
                _ => {}
            }
        }
        let mut positions = Vec::new();
        place(&decoded.header["tables"], String::new(), &mut positions);
        // Every member at its place, strings included (support_state_row_standings and every
        // standing's text, a pass or not): its JSON path and its value.
        fn leaf(value: &Value, path: String, out: &mut Vec<String>) {
            match value {
                Value::Object(map) => map.iter().for_each(|(k, v)| leaf(v, format!("{path}/{k}"), out)),
                Value::Array(items) if !items.is_empty() => items.iter().enumerate().for_each(|(i, v)| leaf(v, format!("{path}/{i}"), out)),
                other => out.push(format!("{path}={other}")),
            }
        }
        let mut leaves = Vec::new();
        leaf(&decoded.header["tables"], String::new(), &mut leaves);
        json!({"planes": format!("{:x}", planes.finalize()), "plane_values": plane_values, "numbers": numbers, "passes": passes, "positions": positions, "leaves": leaves})
    }
    fn readings() -> Vec<(String, String, String, Value)> {
        let mut out = Vec::new();
        for (name, source, model) in documents() {
            out.push((format!("{name} with its model"), source.clone(), model.clone(), findings(&source, &model)));
            out.push((format!("{name} reopened"), source.clone(), "null".to_string(), findings(&source, "null")));
        }
        out
    }

    /// The 35 second value cells whose NUMBER the rule changes for M read with its model (each the
    /// support load summary's value among the cases whose solver checks found no problem: load:L-100's
    /// at main 4c6b3fff4e, load:L-200's own now; `health_one_rule::m_second_values` derives the values).
    const M_CHANGED_NUMBERS: [(&str, &str, &str); 35] = [
        ("support:S-100", "Fz", "min"), ("support:S-100", "F", "max"), ("support:S-100", "Mx", "min"), ("support:S-100", "My", "min"),
        ("support:S-100", "M", "max"), ("support:S-120", "Fz", "max"), ("support:S-120", "F", "max"), ("support:S-120", "rx", "max"),
        ("support:S-120", "ry", "max"), ("support:S-130", "Fy", "min"), ("support:S-130", "F", "max"), ("support:S-130", "ux", "max"),
        ("support:S-130", "uz", "min"), ("support:S-130", "rx", "max"), ("support:S-130", "ry", "max"), ("support:NL-140", "Fy", "min"),
        ("support:NL-140", "F", "max"), ("support:NL-140", "ux", "max"), ("support:NL-140", "uz", "min"), ("support:NL-140", "rx", "min"),
        ("support:NL-140", "ry", "max"), ("support:NL-130-FRIC", "Fz", "max"), ("support:NL-130-FRIC", "F", "max"), ("support:NL-130-FRIC", "ux", "max"),
        ("support:NL-130-FRIC", "uz", "min"), ("support:NL-130-FRIC", "rx", "max"), ("support:NL-130-FRIC", "ry", "max"), ("support:SH-140", "Fz", "max"),
        ("support:SH-140", "F", "max"), ("support:SH-140", "ux", "max"), ("support:SH-140", "uz", "min"), ("support:SH-140", "rx", "min"),
        ("support:SH-140", "ry", "max"), ("support:CE-120", "rx", "max"), ("support:CE-120", "ry", "max"),
    ];
    /// The places (JSON paths) where `now`'s numbers differ from `was`'s: a number changed, added or gone.
    fn differing_places(was: &Value, now: &Value) -> BTreeSet<String> {
        let split = |v: &Value| -> BTreeMap<String, String> { v.as_array().unwrap().iter().map(|p| { let (k, b) = p.as_str().unwrap().rsplit_once('=').unwrap(); (k.to_string(), b.to_string()) }).collect() };
        let (was, now) = (split(was), split(now));
        was.keys().chain(now.keys()).filter(|k| was.get(*k) != now.get(*k)).cloned().collect()
    }
    /// Every member of the tables whose value differs from main's, by place: path -> (main's, now).
    fn leaf_differences(was: &Value, now: &Value) -> BTreeMap<String, (Option<String>, Option<String>)> {
        let split = |v: &Value| -> BTreeMap<String, String> { v.as_array().unwrap().iter().map(|p| { let (k, b) = p.as_str().unwrap().split_once('=').unwrap(); (k.to_string(), b.to_string()) }).collect() };
        let (was, now) = (split(was), split(now));
        was.keys().chain(now.keys()).filter(|k| was.get(*k) != now.get(*k)).map(|k| (k.clone(), (was.get(k).cloned(), now.get(k).cloned()))).collect()
    }
    /// Each reading's differences from main's reply, every member by position, LISTED with its reason;
    /// any other difference fails.
    fn listed_differences(name: &str, variant: &str, found: &BTreeMap<String, (Option<String>, Option<String>)>) {
        const ROWS: [&str; 4] = [
            "/support_state_row_standings/result:loadcase:load-L-200:nonlinear-support:support-NL-130-FRIC:state-code",
            "/support_state_row_standings/result:loadcase:load-L-200:nonlinear-support:support-NL-140:state-code",
            "/support_state_row_standings/result:nonlinear-support:support-NL-130-FRIC:state-code",
            "/support_state_row_standings/result:nonlinear-support:support-NL-140:state-code",
        ];
        let words = |findings: &str| Some(format!("\"Result standing: not numerically eligible ({findings}).\""));
        let record = Some("\"Numerical standing: this case's record is not numerically eligible (NUMERICAL_CASE_EVIDENCE_INCOMPLETE).\"".to_string());
        let rows = |rows: &[&str], was: Option<String>, now: Option<String>| -> BTreeMap<String, (Option<String>, Option<String>)> { rows.iter().map(|r| (r.to_string(), (was.clone(), now.clone()))).collect() };
        let stricter = matches!(variant, "absent" | "false");
        let expected = match name {
            // Reopened: the four support-state rows' standings. A caller that says nothing (absent, false)
            // gets the stricter reading, the result's standing with the reading's own two findings; the app
            // sends true, which sets them aside: the demo then states what main stated (no row standing),
            // C1 its own findings without the reading's, C2 every row's and M load:L-100's rows the record's.
            "demo reopened" | "demo, a model naming one more case, reopened" if stricter => rows(&ROWS, None, words("REQUESTED_NUMERICAL_BASIS_UNAVAILABLE, NUMERICAL_CASE_COVERAGE_INCOMPLETE")),
            "C1 reopened" if !stricter => rows(&ROWS, words("NUMERICAL_INTEGRITY_NOT_QUALIFIED, REQUESTED_NUMERICAL_BASIS_UNAVAILABLE, NUMERICAL_CASE_COVERAGE_INCOMPLETE, NUMERICAL_AGGREGATE_CONTRADICTION"), words("NUMERICAL_INTEGRITY_NOT_QUALIFIED, NUMERICAL_AGGREGATE_CONTRADICTION")),
            "C2 reopened" | "M reopened" if stricter => rows(&ROWS, None, words("REQUESTED_NUMERICAL_BASIS_UNAVAILABLE, NUMERICAL_CASE_COVERAGE_INCOMPLETE, NUMERICAL_CASE_EVIDENCE_INCOMPLETE")),
            "C2 reopened" => rows(&ROWS, None, record.clone()),
            "M reopened" => rows(&ROWS[2..], None, record.clone()),
            // Read with its model, where the rule changes the summaries (REQ-019, REQ-023): only the support
            // load summaries (their second values, standings and line), the displacement extremes' case
            // standings, and the support-state rows' standings differ, in these counts; each standing text
            // that differs is the record's words, the result's or a summary's line. A caller that lies about
            // the extra-case demo gets main's reply.
            "C2 with its model" | "M with its model" | "demo, a model naming one more case, with its model" => {
                if name.starts_with("demo") && variant == "true" {
                    BTreeMap::new()
                } else {
                    let count = match name { "C2 with its model" => 2703, "M with its model" => 1085, _ => 2899 };
                    assert_eq!(found.len(), count, "{name}, {variant}: the members that differ from main's");
                    for (path, (_, now)) in found {
                        assert!(path.starts_with("/support_load_summaries/") || (path.starts_with("/displacement_extremes/cases/") && path.contains("/standing/")) || path.starts_with("/support_state_row_standings/"),
                            "{name}, {variant}: {path} differs, outside the summaries and the row standings");
                        if now.is_none() {
                            // Only a second value no longer given is gone.
                            assert!(path.contains("/checksPassed/"), "{name}, {variant}: {path} is gone, outside a second value");
                        } else if path.ends_with("/text") || path.starts_with("/support_state_row_standings/") {
                            let now = now.as_deref().unwrap_or("");
                            assert!(now.starts_with("\"Numerical standing: this case's record") || now.starts_with("\"Result standing: not numerically eligible (NUMERICAL_CASE_COVERAGE_INCOMPLETE)") || now.starts_with("\"Numerical health:"),
                                "{name}, {variant}: {path} now {now}");
                        }
                    }
                    return;
                }
            }
            _ => BTreeMap::new(),
        };
        assert_eq!(found, &expected, "{name}, {variant}: the members that differ from main's, by position");
    }
    /// The place of a support load summary's second value: (support, column, which) -> its value's path.
    fn second_value_place(tables: &Value, support: &str, column: &str, which: &str) -> String {
        let supports = tables["support_load_summaries"]["supports"].as_array().unwrap();
        let i = supports.iter().position(|s| s["supportId"] == support).unwrap();
        let j = supports[i]["extremes"].as_array().unwrap().iter().position(|e| e["column"] == column).unwrap();
        format!("/support_load_summaries/supports/{i}/extremes/{j}/checksPassed/{which}/value")
    }

    #[test]
    fn the_rule_changes_only_the_listed_cells_and_the_argument_gives_a_lying_caller_mains() {
        if std::env::var_os("NATIVE_SUMMARY_BEFORE_WRITE").is_some() {
            // Run on the commit before this change: the replies before it, the argument absent.
            let before: Vec<Value> = readings().into_iter().map(|(name, source, model, standing)| {
                json!({"reading": name, "standing": standing, "digest": digest(&reply(&source, &model, standing.clone()))})
            }).collect();
            let record = json!({"document_kind": "swbpipe.desktop.native_summary_before_req023",
                "note": "The native summary command's replies before DEL-07-05 REQ-023's one rule (main 4c6b3fff4e), read by result_summary_tests.rs without_model_flag with NATIVE_SUMMARY_BEFORE_WRITE=1 on that commit: per reading, a digest of the planes, every number the tables carry and the paths of every standing they state as a pass.",
                "readings": before});
            std::fs::write(root().join(BEFORE), format!("{}\n", serde_json::to_string_pretty(&record).unwrap())).unwrap();
            return;
        }
        let before: Value = serde_json::from_str(&read_text(BEFORE)).unwrap();
        let before = before["readings"].as_array().unwrap();
        let mut report = Vec::new();
        for ((name, source, model, standing), was) in readings().into_iter().zip(before) {
            assert_eq!(was["reading"], json!(name));
            assert_eq!(was["standing"], standing, "{name}: the reader's findings are what they were");
            let with_flag = |flag: Option<bool>| {
                let mut s = standing.clone();
                if let Some(flag) = flag {
                    s["withoutModel"] = json!(flag);
                }
                reply(&source, &model, s)
            };
            let (absent, off, on) = (with_flag(None), with_flag(Some(false)), with_flag(Some(true)));
            assert!(absent == off, "{name}: the argument absent is the argument false, byte for byte");
            let mut taken = standing.clone();
            taken["findings"] = json!(standing["findings"].as_array().unwrap().iter().filter(|f| !READING_OWN.contains(&f.as_str().unwrap())).collect::<Vec<_>>());
            // The flag leaves the numerical health projection as the findings read it (a reading
            // without a model is never verdict-only); everything else is the subtraction's.
            let without_projection = |bytes: &[u8]| {
                let mut d = decode(bytes).unwrap();
                d.header.as_object_mut().unwrap().remove("numerical_health");
                (d.header, d.planes.iter().map(|(n, v)| (n.clone(), v.iter().map(|x| x.to_bits()).collect::<Vec<_>>())).collect::<Vec<_>>())
            };
            assert!(without_projection(&on) == without_projection(&reply(&source, &model, taken)),
                "{name}: the argument true is false with the reading's own findings taken out, but for the projection the findings were read with");
            assert_eq!(decode(&on).unwrap().header["numerical_health"], decode(&off).unwrap().header["numerical_health"], "{name}: the flag leaves the projection as it is");
            let was = &was["digest"];
            let numbers_before: BTreeSet<&str> = was["numbers"].as_array().unwrap().iter().chain(was["plane_values"].as_array().unwrap()).map(|n| n.as_str().unwrap()).collect();
            let passes_before: BTreeSet<&str> = was["passes"].as_array().unwrap().iter().map(|p| p.as_str().unwrap()).collect();
            // By position, against main: the rule changes only the listed cells: M's 35 second value
            // numbers, and, where no case is stated as a pass (C2; the demo read with a model naming one
            // more case), every second value, which is no longer given. No other number moves. The
            // argument absent and false give the same cells; true for a reading that has its model (a
            // caller that lies) sets aside the reading's own findings, so for the demo read with a model
            // naming one more case it gives main's cells and no more.
            let tables_now = decode(&off).unwrap().header["tables"].clone();
            let expected: BTreeSet<String> = match name.as_str() {
                "M with its model" => M_CHANGED_NUMBERS.iter().map(|(s, c, w)| second_value_place(&tables_now, s, c, w)).collect(),
                "C2 with its model" | "demo, a model naming one more case, with its model" => was["positions"].as_array().unwrap().iter().map(|p| p.as_str().unwrap().rsplit_once('=').unwrap().0.to_string()).filter(|p| p.contains("/checksPassed/")).collect(),
                _ => BTreeSet::new(),
            };
            for (variant, bytes) in [("absent", &absent), ("false", &off), ("true", &on)] {
                let places = differing_places(&was["positions"], &digest(bytes)["positions"]);
                let lies = variant == "true" && name == "demo, a model naming one more case, with its model";
                assert_eq!(places, if lies { BTreeSet::new() } else { expected.clone() }, "{name}, {variant}: the cells that differ from main's, by position");
                // Every member, strings included (support_state_row_standings and every standing's text,
                // a pass or not), by position: each difference from main is listed below with its reason.
                listed_differences(&name, variant, &leaf_differences(&was["leaves"], &digest(bytes)["leaves"]));
                let now = digest(bytes);
                assert_eq!(now["planes"], was["planes"], "{name}, {variant}: every row's values are what they were");
                for n in now["numbers"].as_array().unwrap() {
                    assert!(numbers_before.contains(n.as_str().unwrap()), "{name}, {variant}: the tables carry a number {n} neither they nor the planes carried before");
                }
                for p in now["passes"].as_array().unwrap() {
                    assert!(passes_before.contains(p.as_str().unwrap()), "{name}, {variant}: a pass at {p} the tables did not state before");
                }
                report.push(format!("{name}, {variant}: passes {} (before {}), numbers {} (before {})", now["passes"].as_array().unwrap().len(),
                    passes_before.len(), now["numbers"].as_array().unwrap().len(), was["numbers"].as_array().unwrap().len()));
            }
        }
        println!("{}", report.join("\n"));
    }

    const CORPUS: &str = "fixtures/results/numerical_reading_corpus.json";
    const CORPUS_BEFORE: &str = "fixtures/results/native_summary_corpus_before_req023.json";
    const PRELOAD_MOVED: &str = "fixtures/results/preload_law_moved_documents.json";
    const CORPUS_AFTER_PRELOAD: &str = "fixtures/results/native_summary_corpus_after_preload_law.json";
    /// Corpus documents committed after the baseline (main 4c6b3fff4e), so with no reading at main: one list,
    /// read also by `statedStatesBeforeAfter.test.tsx` (each entry its path, the commit that added it and why).
    const ADDED_AFTER_BASELINE: &str = "fixtures/results/stated_states_added_after_baseline.json";
    const CORPUS_ADDED: &str = "fixtures/results/native_summary_corpus_added_after_baseline.json";

    /// A corpus entry's model, as `numerical_reading_corpus.rs` builds it: the committed one with the
    /// members its `set` names, or one naming exactly the document's own load cases.
    fn corpus_model(entry: &Value, source: &Value) -> Value {
        let mut model = match &entry["model"] {
            Value::Null => json!({"load_cases": source["numerical_quality"]["cases"].as_array().unwrap().iter()
                .map(|c| json!({"id": c["basis_ref"]["ref_id"]})).collect::<Vec<_>>()}),
            m => {
                let whole: Value = serde_json::from_str(&read_text(m["path"].as_str().unwrap())).unwrap();
                let pointer = m["pointer"].as_str().unwrap();
                if pointer.is_empty() { whole } else { whole.pointer(pointer).unwrap().clone() }
            }
        };
        if let Some(set) = entry.get("set").and_then(Value::as_object) {
            for (key, value) in set { model[key] = value.clone(); }
        }
        model
    }

    /// A reply's digest as the corpus baseline holds it, BY POSITION: the planes' digest (every row's
    /// values in order), every number the tables carry at its JSON path (`path=bits`), the path of
    /// every standing they state as a pass, and every string the tables carry at its JSON path
    /// (`path="text"`, a pass or not: each standing's text, short, state and basis, the support-state
    /// row standings, each summary's line), the lists in the tables' order; each list as its count and
    /// the digest of its lines (a difference names the reading and the part that differs; rewriting the
    /// baseline on a branch and comparing shows each cell).
    fn held(bytes: &[u8]) -> Value {
        let decoded = decode(bytes).unwrap();
        let (mut numbers, mut strings) = (Vec::new(), Vec::new());
        fn walk(value: &Value, path: String, numbers: &mut Vec<String>, strings: &mut Vec<String>) {
            match value {
                Value::Object(map) => map.iter().for_each(|(k, v)| walk(v, format!("{path}/{k}"), numbers, strings)),
                Value::Array(items) => items.iter().enumerate().for_each(|(i, v)| walk(v, format!("{path}/{i}"), numbers, strings)),
                Value::Number(n) => numbers.push(format!("{path}={:016x}", n.as_f64().unwrap().to_bits())),
                Value::String(_) => strings.push(format!("{path}={value}")),
                _ => {}
            }
        }
        walk(&decoded.header["tables"], String::new(), &mut numbers, &mut strings);
        let summary = digest(bytes);
        let list = |items: Vec<String>| json!({"count": items.len(), "sha256": format!("{:x}", Sha256::digest(items.join("\n").as_bytes()))});
        let passes = summary["passes"].as_array().unwrap().iter().map(|v| v.as_str().unwrap().to_string()).collect();
        json!({"planes": summary["planes"], "numbers": list(numbers), "passes": list(passes), "strings": list(strings)})
    }

    /// The native store's half of the before-and-after (`statedStatesBeforeAfter.test.tsx` is the
    /// session's): every committed result document on the ordinary routes, read with its model and
    /// reopened (the model "null"), with the reader's findings as the app sends them, a recorded run
    /// held under its recorded table and read under it (`recorded_binding`), gives every row's values,
    /// every number and every string at its place in the tables (its JSON path; every standing, a pass
    /// or not, the support-state rows and each summary's line) and every pass the tables stated at main
    /// 4c6b3fff4e. The reopened request carries
    /// `withoutModel: true` as the app now sends it; main's carried nothing. Written on main with
    /// NATIVE_SUMMARY_CORPUS_BEFORE_WRITE=1 (this test, the corpus and its mixed result copied in).
    ///
    /// The documents the spring preload law re-solved (`preload_law_moved_documents.json`, one list read
    /// also by `statedStatesBeforeAfter.test.tsx`) are read instead against a second capture,
    /// `native_summary_corpus_after_preload_law.json`, written by this test with
    /// NATIVE_SUMMARY_CORPUS_AFTER_PRELOAD_WRITE=1 at their bytes after the law. It records this branch's
    /// reading of them, not an independent derivation; each must differ from its capture at main.
    ///
    /// A corpus document committed after the baseline (`stated_states_added_after_baseline.json`) has no
    /// reading at main. It is read instead against its own capture, `native_summary_corpus_added_after_baseline.json`,
    /// written by this test with NATIVE_SUMMARY_CORPUS_ADDED_WRITE=1, as strictly as a moved document's: every
    /// corpus document is in exactly one of the baseline and that list, and no baseline document is listed.
    #[test]
    fn every_committed_document_states_what_it_stated() {
        let write = std::env::var_os("NATIVE_SUMMARY_CORPUS_BEFORE_WRITE").is_some();
        let write_after = std::env::var_os("NATIVE_SUMMARY_CORPUS_AFTER_PRELOAD_WRITE").is_some();
        let write_added = std::env::var_os("NATIVE_SUMMARY_CORPUS_ADDED_WRITE").is_some();
        let added: Value = serde_json::from_str(&read_text(ADDED_AFTER_BASELINE)).unwrap();
        let added: Vec<String> = added["documents"].as_array().unwrap().iter().map(|d| {
            let mut keys: Vec<&str> = d.as_object().unwrap().keys().map(String::as_str).collect();
            keys.sort_unstable();
            assert_eq!(keys, ["commit", "path", "reason"], "an added-after entry names its path, commit and reason only");
            d["path"].as_str().unwrap().to_string()
        }).collect();
        let corpus: Value = serde_json::from_str(&read_text(CORPUS)).unwrap();
        // The documents whose captured reading the preload law changed (one list, read also by the webview's
        // twin), with its criterion, recorded in the list itself: "The preload law changed this document's
        // captured reading when its model was re-solved with an applied cold load; the capture's reading of it
        // is of the bytes at 4c6b3fff4e." The list is the exception to DEL-07-05 VER-007's baseline comparison
        // that the preload law (DEL-04-11 REQ-014) made, decided by Agent 0.
        let moved: Value = serde_json::from_str(&read_text(PRELOAD_MOVED)).unwrap();
        let moved: Vec<String> = moved["documents"].as_array().unwrap().iter().map(|d| d.as_str().unwrap().to_string()).collect();
        let mut now = Vec::new();
        for entry in corpus["documents"].as_array().unwrap() {
            let path = entry["result"].as_str().unwrap();
            if write_after && !moved.iter().any(|m| m == path) {
                continue;
            }
            let is_added = added.iter().any(|a| a == path);
            if (write_added && !is_added) || (write && is_added) {
                continue;
            }
            let text = read_text(path);
            let source: Value = serde_json::from_str(&text).unwrap();
            let model = corpus_model(entry, &source);
            let binding = entry.get("recorded_binding").filter(|b| !b.is_null());
            for (way, model) in [("with its model", Some(&model)), ("reopened", None)] {
                let dispatched = match binding {
                    Some(b) => open_pipe_stress_result_export::reader_verdict::dispatch_recorded(&source, b, model, None),
                    None => open_pipe_stress_result_export::reader_verdict::dispatch(&source, model, None),
                };
                let mut standing = json!({"eligible": dispatched["standing"]["eligible"], "findings": dispatched["standing"]["findings"]});
                if model.is_none() && !write {
                    standing["withoutModel"] = json!(true);
                }
                let host = ScriptedHost::normal();
                let (registry, gate) = gated(&host);
                let job = match binding {
                    Some(b) => crate::native_replay_tests::restored(&registry, &text, b),
                    None => retained(&registry, &gate, &text),
                };
                let model_text = model.map_or_else(|| "null".to_string(), |m| serde_json::to_string(m).unwrap());
                let bytes = read_summary(&registry, &args(&job, &model_text, standing)).unwrap();
                registry.dispose_result(&job).unwrap();
                now.push(json!({"reading": format!("{path}, {way}"), "digest": held(&bytes)}));
            }
        }
        if write_added {
            let record = json!({"document_kind": "swbpipe.desktop.native_summary_corpus_added_after_baseline",
                "note": "The native summary command's replies for the documents of stated_states_added_after_baseline.json (committed after the baseline at main 4c6b3fff4e, so with no reading there), read with its model and reopened: written by result_summary_tests.rs with NATIVE_SUMMARY_CORPUS_ADDED_WRITE=1. It records this branch's reading of them, not an independent derivation.",
                "readings": now});
            std::fs::write(root().join(CORPUS_ADDED), format!("{}\n", serde_json::to_string_pretty(&record).unwrap())).unwrap();
            return;
        }
        if write_after {
            let record = json!({"document_kind": "swbpipe.desktop.native_summary_corpus_after_preload_law",
                "note": "The native summary command's replies for the documents of preload_law_moved_documents.json, read with its model and reopened, at their bytes after the spring preload law (DEL-04-11 REQ-014): written by result_summary_tests.rs without_model_flag every_committed_document_states_what_it_stated with NATIVE_SUMMARY_CORPUS_AFTER_PRELOAD_WRITE=1 on the branch that applied the law. It records that branch's reading of them, not an independent derivation; the test reads every other document against native_summary_corpus_before_req023.json. Per reading, by position, as that capture holds it: a digest of the planes, every number the tables carry at its JSON path, the paths of every standing they state as a pass, and every string the tables carry at its JSON path; each list as its count and the SHA-256 of its lines.",
                "readings": now});
            std::fs::write(root().join(CORPUS_AFTER_PRELOAD), format!("{}\n", serde_json::to_string_pretty(&record).unwrap())).unwrap();
            return;
        }
        if write {
            let record = json!({"document_kind": "swbpipe.desktop.native_summary_corpus_before_req023",
                "note": "The native summary command's replies for every committed result document on the ordinary routes (numerical_reading_corpus.json), read with its model and reopened, before DEL-07-05 REQ-023's one rule (main 4c6b3fff4e): written by result_summary_tests.rs without_model_flag every_committed_document_states_what_it_stated with NATIVE_SUMMARY_CORPUS_BEFORE_WRITE=1 on that commit. Per reading, by position: a digest of the planes, every number the tables carry at its JSON path, the paths of every standing they state as a pass, and every string the tables carry at its JSON path (every standing's text, short, state and basis, a pass or not, the support-state row standings and each summary's line); each list as its count and the SHA-256 of its lines.",
                "readings": now});
            std::fs::write(root().join(CORPUS_BEFORE), format!("{}\n", serde_json::to_string_pretty(&record).unwrap())).unwrap();
            return;
        }
        let before: Value = serde_json::from_str(&read_text(CORPUS_BEFORE)).unwrap();
        let before = before["readings"].as_array().unwrap();
        // The added-after list: each a corpus document, listed once, never a baseline document nor a moved one;
        // its readings are its own capture's, exactly, in corpus order. The rest are read against the baseline.
        let corpus_documents: Vec<&str> = corpus["documents"].as_array().unwrap().iter().map(|e| e["result"].as_str().unwrap()).collect();
        let of = |reading: &str, path: &str| reading.starts_with(&format!("{path}, "));
        for path in &added {
            assert!(corpus_documents.contains(&path.as_str()), "{path} is listed as added after the baseline but is not a corpus document");
            assert_eq!(added.iter().filter(|a| *a == path).count(), 1, "{path} is listed twice");
            assert!(!before.iter().any(|b| of(b["reading"].as_str().unwrap(), path)), "{path} has a reading in the baseline, so it is not added after it");
            assert!(!moved.contains(path), "{path} is listed both as moved and as added after the baseline");
        }
        let is_added = |reading: &str| added.iter().any(|path| of(reading, path));
        let captured_added: Value = serde_json::from_str(&read_text(CORPUS_ADDED)).unwrap();
        let captured_added = captured_added["readings"].as_array().unwrap();
        let now_added: Vec<&Value> = now.iter().filter(|n| is_added(n["reading"].as_str().unwrap())).collect();
        assert_eq!(now_added.len(), 2 * added.len(), "each added document is read both ways");
        assert_eq!(captured_added.iter().collect::<Vec<_>>(), now_added, "the added documents state exactly their own capture");
        let now: Vec<Value> = now.into_iter().filter(|n| !is_added(n["reading"].as_str().unwrap())).collect();
        assert_eq!(before.len(), now.len());
        // Each listed document must be a corpus document; it is read against the capture after the law,
        // which holds exactly its readings, and must differ from its capture at main. Every other reading is
        // read against the capture at main, so a document is read against exactly one of the two, and one
        // neither read nor listed fails.
        let documents: Vec<&str> = corpus["documents"].as_array().unwrap().iter().map(|e| e["result"].as_str().unwrap()).collect();
        for path in &moved {
            assert!(documents.contains(&path.as_str()), "{path} is listed as moved but is not a corpus document");
        }
        let after: Value = serde_json::from_str(&read_text(CORPUS_AFTER_PRELOAD)).unwrap();
        let after = after["readings"].as_array().unwrap();
        let listed = |reading: &str| moved.iter().any(|path| reading.starts_with(&format!("{path}, ")));
        let expected_after: Vec<&Value> = now.iter().filter(|n| listed(n["reading"].as_str().unwrap())).map(|n| &n["reading"]).collect();
        assert_eq!(after.iter().map(|a| &a["reading"]).collect::<Vec<_>>(), expected_after, "the capture after the law holds exactly the listed documents' readings, in corpus order");
        let (mut passes, mut strings, mut moved_readings) = (0, 0, 0);
        for (was, now) in before.iter().zip(&now) {
            assert_eq!(was["reading"], now["reading"]);
            let reading = now["reading"].as_str().unwrap();
            if listed(reading) {
                let captured = &after.iter().find(|a| a["reading"] == now["reading"]).unwrap()["digest"];
                assert_ne!(was["digest"], *captured, "{reading}: listed as moved by the preload law but its capture after the law reads as at main");
                for part in ["planes", "numbers", "passes", "strings"] {
                    assert_eq!(captured[part], now["digest"][part], "{reading}: {part} differ from the capture after the preload law, by position");
                }
                moved_readings += 1;
                continue;
            }
            for part in ["planes", "numbers", "passes", "strings"] {
                assert_eq!(was["digest"][part], now["digest"][part], "{}: {part} differ from main's, by position", now["reading"]);
            }
            assert_eq!(was["digest"], now["digest"], "{}: the reading's digest is what it was", now["reading"]);
            passes += now["digest"]["passes"]["count"].as_u64().unwrap();
            strings += now["digest"]["strings"]["count"].as_u64().unwrap();
        }
        assert_eq!(moved_readings, 2 * moved.len(), "each listed document is read both ways");
        println!("{} readings, {passes} passes and {strings} strings stated as at main; {moved_readings} readings of the {} documents the preload law moved as captured after it", now.len() - moved_readings, moved.len());
    }
}

/// DEL-07-05 REQ-023, the argument off the ordinary routes: the reader raises the two findings a reading
/// without a model raises of itself (REQUESTED_NUMERICAL_BASIS_UNAVAILABLE, NUMERICAL_CASE_COVERAGE_INCOMPLETE)
/// only on the ordinary routes (`reader_verdict::ordinary_findings`). Every committed pressure-source result
/// document, read natively with the model it was solved from and without one, carries neither, so the
/// argument, set for every reopened run whatever its route, has nothing to set aside there; a finding added
/// there later fails this test. The browser's twin is `numericalReadingCorpus.test.ts`.
#[cfg(test)]
mod pressure_source_route {
    use super::*;

    /// The committed pressure-source result documents (`*.raw.json` under the pressure-source fixtures),
    /// each with the request it was solved from (`<name>.request.json` beside it).
    pub(crate) fn documents() -> Vec<(String, String)> {
        let mut out = Vec::new();
        for dir in ["fixtures/product_preview/pressure_source/physics_source", "fixtures/product_preview/pressure_source/load_reference_source"] {
            let mut names: Vec<String> = std::fs::read_dir(root().join(dir)).unwrap().map(|e| e.unwrap().file_name().into_string().unwrap()).filter(|n| n.ends_with(".raw.json")).collect();
            names.sort();
            for name in names {
                let request = format!("{dir}/{}.request.json", name.split('-').next().unwrap());
                out.push((format!("{dir}/{name}"), request));
            }
        }
        out
    }

    #[test]
    fn the_reader_raises_neither_reading_own_finding_on_the_pressure_source_route() {
        let documents = documents();
        assert_eq!(documents.len(), 24);
        for (path, request) in documents {
            let source = read_text(&path);
            let parsed: Value = serde_json::from_str(&source).unwrap();
            assert!(parsed["producer"]["semantic_contract_id"].as_str().unwrap().ends_with("pressure-source-1"), "{path}");
            let model = serde_json::to_string(&serde_json::from_str::<Value>(&read_text(&request)).unwrap()["model"]).unwrap();
            for model in [Some(model.as_str()), None] {
                let dispatched: Value = serde_json::from_str(&open_pipe_stress_operation_applier::reader_dispatch_json(&source, model, None).unwrap()).unwrap();
                assert_eq!(dispatched["route"], "pressure_source", "{path}");
                let findings = dispatched["standing"]["findings"].to_string();
                for code in ["REQUESTED_NUMERICAL_BASIS_UNAVAILABLE", "NUMERICAL_CASE_COVERAGE_INCOMPLETE"] {
                    assert!(!findings.contains(code), "{path}, model {}: {findings}", model.is_some());
                }
            }
        }
    }
}

/// The health record's rcond is the only conditioning value it carries (the webview prints the figure
/// from it), so the reader refuses the record when rcond is outside 0 < rcond <= 1, as the webview's
/// parser does (`numericalHealth.ts`): the refusal of a figure from an rcond above 1 lives on here.
#[test]
fn the_health_view_refuses_an_rcond_outside_zero_to_one() {
    let health = |rcond: Option<Value>| {
        let mut case = json!({"case_id": "L1", "state": "checks_passed", "code": null, "integrity_diagnostic_id": null,
            "conditioning_sensitive": false, "causes": [], "record_eligible": true});
        if let Some(rcond) = rcond {
            case["rcond"] = rcond;
        }
        json!({"route": "generic", "verdict_only": false, "combinations": [], "cases": [case]})
    };
    for kept in [Value::Null, json!(1.0), json!(0.5), json!(1.0578136350861028e-11), json!(f64::from_bits(1))] {
        assert!(tables::health_view(&health(Some(kept.clone()))).is_some(), "{kept}");
    }
    for refused in [json!(0.0), json!(-0.0), json!(-1e-5), json!(1.0000000000000002), json!(2.0), json!("0.5")] {
        assert!(tables::health_view(&health(Some(refused.clone()))).is_none(), "{refused}");
    }
    assert!(tables::health_view(&health(None)).is_none(), "a case without rcond");
}
