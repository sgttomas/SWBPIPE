//! DEL-12-02 AC-011, the input-reading sweeps:
//!
//! - `input_contract_sweep.json` (100,744 cases): every case gives the recorded contract
//!   decision, and none is decided less strictly than any implementation's recorded earlier
//!   decision (strictness monotonicity), with the set-aside column and its pinned counts exactly
//!   as the TypeScript and Python twins hold them;
//! - `value_record_sweep.json` (7,730 cases): every case gives the recorded exposure and
//!   decision set, and exposes nothing that an earlier implementation withheld.
//!
//! Run: `cargo test --manifest-path core/security/export_control/Cargo.toml --test sweeps`.
//! Invented data only.

mod common;

use common::*;
use open_pipe_stress_export_control::{classify_export_item, ExportContext};
use serde_json::{json, Map, Value};

const SWEEP: &str = include_str!("../../../../fixtures/redaction_export_controls/input_contract_sweep.json");
const SWEEP_DECISIONS: &str = include_str!("../../../../fixtures/redaction_export_controls/input_contract_sweep_decisions.json");
const VALUE_RECORDS: &str = include_str!("../../../../fixtures/redaction_export_controls/value_record_sweep.json");
const VALUE_RECORD_DECISIONS: &str = include_str!("../../../../fixtures/redaction_export_controls/value_record_sweep_decisions.json");

const CASE_COUNT: usize = 100_744;

struct SweepCase {
    family: &'static str,
    item: Map<String, Value>,
    context: ExportContext,
    local: bool,
    release: bool,
}

fn put(target: &mut Map<String, Value>, absent: &str, key: &str, value: &Value) {
    if value.as_str() != Some(absent) {
        target.insert(key.into(), value.clone());
    }
}

fn values(value: &Value) -> &Vec<Value> {
    value.as_array().expect("a list")
}

/// The sweep expanded exactly as `redactionInputContractSweep.test.ts` expands it.
fn expand(spec: &Value) -> Vec<SweepCase> {
    let absent = spec["absent"].as_str().unwrap();
    let contexts: Vec<(ExportContext, bool, bool)> =
        values(&spec["contexts"]).iter().map(|c| (context(c[0].as_str().unwrap()), c[1].as_bool().unwrap(), c[2].as_bool().unwrap())).collect();
    let mut items: Vec<(&'static str, Map<String, Value>)> = Vec::new();
    let labels = &spec["labels"];
    for privacy in values(&labels["privacy"]) {
        for redistribution in values(&labels["redistribution"]) {
            for review in values(&labels["review"]) {
                for placement in values(&labels["placements"]) {
                    let mut item = Map::new();
                    item.insert("value".into(), json!("x"));
                    match placement.as_str().unwrap() {
                        "item" => {
                            put(&mut item, absent, "privacy_classification", privacy);
                            put(&mut item, absent, "redistribution_status", redistribution);
                            put(&mut item, absent, "review_status", review);
                        }
                        "provenance" => {
                            let mut provenance = Map::new();
                            put(&mut provenance, absent, "privacy_classification", privacy);
                            put(&mut provenance, absent, "redistribution_status", redistribution);
                            put(&mut provenance, absent, "review_status", review);
                            item.insert("provenance".into(), Value::Object(provenance));
                        }
                        _ => {
                            put(&mut item, absent, "privacy_classification", privacy);
                            let mut provenance = Map::new();
                            provenance.insert("privacy_classification".into(), json!("public"));
                            provenance.insert("redistribution_status".into(), json!("public_permissive"));
                            provenance.insert("review_status".into(), json!(if review == "quarantined" { "quarantined" } else { "accepted" }));
                            put(&mut provenance, absent, "redistribution_status", redistribution);
                            item.insert("provenance".into(), Value::Object(provenance));
                            put(&mut item, absent, "review_status", review);
                        }
                    }
                    items.push(("labels", item));
                }
            }
        }
    }
    for key in values(&spec["flags"]["keys"]) {
        let key = key.as_str().unwrap();
        for value in values(&spec["flags"]["values"]) {
            for base in values(&spec["bases"]) {
                let mut item = Map::new();
                item.insert("value".into(), json!("x"));
                item.extend(base.as_object().unwrap().clone());
                match key.strip_prefix("export_policy.") {
                    Some(policy) => {
                        item.insert("export_policy".into(), json!({ policy: value }));
                    }
                    None => {
                        item.insert(key.into(), value.clone());
                    }
                }
                items.push(("flags", item));
            }
        }
    }
    for value in values(&spec["claims"]["values"]) {
        for base in values(&spec["bases"]) {
            let mut item = Map::new();
            item.insert("value".into(), json!("x"));
            item.extend(base.as_object().unwrap().clone());
            put(&mut item, absent, "professional_claim", value);
            items.push(("claims", item));
        }
    }
    let aliases = &spec["aliases"];
    let alias_labels = |privacy: &Value, alias: &Value, redistribution: &Value| {
        let mut labels = Map::new();
        put(&mut labels, absent, "privacy_classification", privacy);
        put(&mut labels, absent, "classification", alias);
        put(&mut labels, absent, "redistribution_status", redistribution);
        labels
    };
    let mut alias_grid = Vec::new();
    for privacy in values(&aliases["privacy_classification"]) {
        for alias in values(&aliases["classification"]) {
            for redistribution in values(&aliases["redistribution"]) {
                alias_grid.push((privacy, alias, redistribution));
            }
        }
    }
    for (privacy, alias, redistribution) in &alias_grid {
        for placement in values(&aliases["item_placements"]) {
            let labels = alias_labels(privacy, alias, redistribution);
            let mut item = Map::new();
            item.insert("value".into(), json!("x"));
            if placement == "provenance" {
                item.insert("provenance".into(), Value::Object(labels));
            } else {
                item.extend(labels);
            }
            if placement == "item_private_provenance" {
                item.insert("provenance".into(), aliases["private_provenance"].clone());
            }
            items.push(("alias_items", item));
        }
    }
    let mut cases: Vec<SweepCase> = items
        .into_iter()
        .flat_map(|(family, item)| contexts.iter().map(move |(context, local, release)| SweepCase { family, item: item.clone(), context: *context, local: *local, release: *release }))
        .collect();
    let projector = &aliases["projector"];
    let leaf_key = projector["leaf_key"].as_str().unwrap();
    let projector_contexts: Vec<(ExportContext, bool)> =
        values(&projector["contexts"]).iter().map(|c| (context(c[0].as_str().unwrap()), c[1].as_bool().unwrap())).collect();
    for (privacy, alias, redistribution) in &alias_grid {
        for placement in values(&projector["placements"]) {
            let mut record = alias_labels(privacy, alias, redistribution);
            if placement == "record_public_provenance" {
                record.insert("provenance".into(), projector["public_provenance"].clone());
            }
            record.insert(leaf_key.into(), projector["leaf_value"].clone());
            for (context, local) in &projector_contexts {
                cases.push(SweepCase { family: "alias_projector", item: record.clone(), context: *context, local: *local, release: false });
            }
        }
    }
    let proto = &spec["proto"];
    let member = proto["member"].as_str().unwrap();
    let mut proto_grid = Vec::new();
    for privacy in values(&proto["privacy_classification"]) {
        for alias in values(&proto["classification"]) {
            for redistribution in values(&proto["redistribution"]) {
                for member_value in values(&proto["member_values"]) {
                    proto_grid.push((privacy, alias, redistribution, member_value));
                }
            }
        }
    }
    for (privacy, alias, redistribution, member_value) in &proto_grid {
        for placement in values(&proto["item_placements"]) {
            let mut labels = alias_labels(privacy, alias, redistribution);
            labels.insert(member.into(), (*member_value).clone());
            let mut item = Map::new();
            item.insert("value".into(), json!("x"));
            if placement == "provenance" {
                item.insert("provenance".into(), Value::Object(labels));
            } else {
                item.extend(labels);
            }
            for (context, local, release) in &contexts {
                cases.push(SweepCase { family: "proto_items", item: item.clone(), context: *context, local: *local, release: *release });
            }
        }
    }
    for (privacy, alias, redistribution, member_value) in &proto_grid {
        for placement in values(&proto["projector_placements"]) {
            let mut record = alias_labels(privacy, alias, redistribution);
            if placement == "provenance" {
                let mut provenance = projector["public_provenance"].as_object().unwrap().clone();
                provenance.insert(member.into(), (*member_value).clone());
                record.insert("provenance".into(), Value::Object(provenance));
            } else {
                record.insert(member.into(), (*member_value).clone());
                if placement == "record_public_provenance" {
                    record.insert("provenance".into(), projector["public_provenance"].clone());
                }
            }
            record.insert(leaf_key.into(), projector["leaf_value"].clone());
            for (context, local) in &projector_contexts {
                cases.push(SweepCase { family: "proto_projector", item: record.clone(), context: *context, local: *local, release: false });
            }
        }
    }
    cases
}

/// `action/reason` for one case: the classifier's for an item, the route projector's for the one
/// leaf of a projector record.
fn decide(spec: &Value, case: &SweepCase) -> String {
    if case.family == "alias_projector" || case.family == "proto_projector" {
        let projector = &spec["aliases"]["projector"];
        let record_key = projector["record_key"].as_str().unwrap();
        let payload = json!({ record_key: Value::Object(case.item.clone()) });
        let controlled = control_all(&payload, projector["route_id"].as_str().unwrap(), case.context, case.local, false);
        let leaf = format!("$.{record_key}.{}", projector["leaf_key"].as_str().unwrap());
        let decided: Vec<String> = controlled
            .records
            .iter()
            .filter(|record| record.path.replace("__route_key__", "") == leaf)
            .map(|record| format!("{}/{}", record.action, record.reason_code))
            .collect();
        assert_eq!(decided.len(), 1, "one decision at {leaf}");
        return decided[0].clone();
    }
    let decided = classify_export_item(&case.item, case.context, case.local, case.release).expect("decided");
    format!("{}/{}", decided.action, decided.reason_code)
}

fn decoded_column(frozen: &Value, name: &str) -> Vec<String> {
    let alphabet: Vec<char> = frozen["alphabet"].as_str().unwrap().chars().collect();
    let codes = values(&frozen["codes"]);
    values(&frozen["decisions"][name])
        .iter()
        .flat_map(|line| line.as_str().unwrap().chars().collect::<Vec<_>>())
        .map(|symbol| codes[alphabet.iter().position(|known| *known == symbol).unwrap()].as_str().unwrap().to_owned())
        .collect()
}

const ACTION_ORDER: [&str; 4] = ["include", "warning_only", "redact_value", "block_export"];
const BEFORE_COLUMNS: [&str; 3] = ["python_before", "typescript_before", "rust_before"];
const NO_DECISION: [&str; 2] = ["raised/TypeError", "not_mirrored/NO_ROUTE_PROJECTOR"];

fn held_to(family: &str, name: &str, code: &str) -> bool {
    !NO_DECISION.contains(&code) && !(family == "proto_projector" && name == "typescript_before")
}

fn strictness(code: &str) -> usize {
    let action = code.split('/').next().unwrap();
    ACTION_ORDER.iter().position(|known| *known == action).unwrap_or_else(|| panic!("unordered action in {code}"))
}

#[test]
fn the_input_contract_sweep_gives_the_contract_decision_and_is_never_less_strict_than_before() {
    let spec = parse(SWEEP);
    let frozen = parse(SWEEP_DECISIONS);
    let cases = expand(&spec);
    assert_eq!(cases.len(), CASE_COUNT);
    assert_eq!(frozen["case_count"], json!(CASE_COUNT));
    assert_eq!(frozen["action_order"], json!(ACTION_ORDER));
    let contract = decoded_column(&frozen, "contract");
    let before: Vec<(&str, Vec<String>)> = BEFORE_COLUMNS.iter().map(|name| (*name, decoded_column(&frozen, name))).collect();
    let mut mismatches = Vec::new();
    let mut looser: Vec<(&str, Vec<usize>)> = BEFORE_COLUMNS.iter().map(|name| (*name, Vec::new())).collect();
    for (index, case) in cases.iter().enumerate() {
        let decided = decide(&spec, case);
        if decided != contract[index] {
            mismatches.push((index, decided.clone(), contract[index].clone()));
        }
        for ((name, column), (_, found)) in before.iter().zip(looser.iter_mut()) {
            if held_to(case.family, name, &column[index]) && strictness(&decided) < strictness(&column[index]) {
                found.push(index);
            }
        }
    }
    assert!(mismatches.is_empty(), "{} mismatches, first {:?}", mismatches.len(), &mismatches[..mismatches.len().min(5)]);
    for (name, found) in &looser {
        assert!(found.is_empty(), "{name}: {} decided less strictly, first {:?}", found.len(), found.first());
    }
    // The set-aside column, pinned as the twins pin it.
    let python = &before[0].1;
    let typescript = &before[1].1;
    let set_aside: Vec<usize> = (0..CASE_COUNT).filter(|index| cases[*index].family == "proto_projector").collect();
    assert_eq!(set_aside.len(), 10_080);
    assert!(set_aside[0] >= 82_600);
    assert!(set_aside.iter().all(|index| !NO_DECISION.contains(&python[*index].as_str())));
    assert_eq!(set_aside.iter().filter(|index| strictness(&typescript[**index]) < strictness(&contract[**index])).count(), 1_920);
    assert_eq!(set_aside.iter().filter(|index| strictness(&typescript[**index]) > strictness(&contract[**index])).count(), 0);
    let proto: Vec<usize> = (0..CASE_COUNT).filter(|index| matches!(cases[*index].family, "proto_items" | "proto_projector")).collect();
    assert_eq!((proto.len(), proto[0]), (18_144, 82_600));
    assert_eq!(proto.iter().filter(|index| strictness(&contract[**index]) > strictness(&python[**index])).count(), 1_932);
}

// --- The value-record sweep, expanded as `redactionValueRecords.test.ts` expands it.

fn expand_value_records(spec: &Value) -> Vec<(Value, ExportContext, bool)> {
    let absent = spec["absent"].as_str().unwrap();
    let max_axes = spec["max_axes"].as_u64().unwrap() as usize;
    let axes: Vec<(&str, &Vec<Value>)> = values(&spec["axes"]).iter().map(|axis| (axis[0].as_str().unwrap(), values(&axis[1]))).collect();
    let mut records = Vec::new();
    let mut digits = vec![0usize; axes.len()];
    loop {
        let chosen: Vec<(&str, &Value)> = axes.iter().enumerate().map(|(index, (key, options))| (*key, &options[digits[index]])).collect();
        if chosen.iter().filter(|(_, value)| value.as_str() != Some(absent)).count() <= max_axes {
            let mut record = Map::new();
            record.insert("value".into(), json!("INVENTED"));
            for (key, value) in chosen {
                if value.as_str() != Some(absent) {
                    record.insert(key.into(), value.clone());
                }
            }
            records.push(Value::Object(record));
        }
        let mut position = axes.len();
        let mut exhausted = true;
        while position > 0 {
            position -= 1;
            digits[position] += 1;
            if digits[position] < axes[position].1.len() {
                exhausted = false;
                break;
            }
            digits[position] = 0;
        }
        if exhausted {
            break;
        }
    }
    records.extend(values(&spec["extra_records"]).iter().cloned());
    let contexts: Vec<(ExportContext, bool)> = values(&spec["contexts"]).iter().map(|c| (context(c[0].as_str().unwrap()), c[1].as_bool().unwrap())).collect();
    records.into_iter().flat_map(|record| contexts.iter().map(move |(context, intent)| (record.clone(), *context, *intent))).collect()
}

/// `JSON.stringify` of a string list, every UTF-16 unit from U+0080 written `\uXXXX`.
fn ascii_json_strings(items: &[String]) -> String {
    let mut out = String::from("[");
    for (index, item) in items.iter().enumerate() {
        if index > 0 {
            out.push(',');
        }
        out.push_str(&ascii_json(&Value::String(item.clone())));
    }
    out.push(']');
    out
}

fn ascii_json(value: &Value) -> String {
    let text = serde_json::to_string(value).unwrap();
    let mut out = String::new();
    for unit in text.encode_utf16() {
        if unit >= 0x80 {
            out.push_str(&format!("\\u{unit:04x}"));
        } else {
            out.push(unit as u8 as char);
        }
    }
    out
}

fn js_order(a: &str, b: &str) -> std::cmp::Ordering {
    open_pipe_stress_export_control::vocab::utf16_cmp(a, b)
}

/// "B" when blocked, else every key path and visible scalar leaf of the payload, sorted.
fn exposure(blocked: bool, payload: &Option<Value>) -> String {
    if blocked {
        return "B".into();
    }
    fn walk(value: &Value, at: &str, entries: &mut Vec<String>) {
        match value {
            Value::Array(items) => items.iter().enumerate().for_each(|(index, item)| walk(item, &format!("{at}[{index}]"), entries)),
            Value::Object(map) => {
                for (key, item) in map {
                    let name = key.replace("__route_key__", "");
                    entries.push(format!("k:{at}.{name}"));
                    walk(item, &format!("{at}.{name}"), entries);
                }
            }
            Value::String(text) if text == "[REDACTED]" => {}
            scalar => entries.push(format!("v:{at}={}", ascii_json(scalar))),
        }
    }
    let mut entries = Vec::new();
    walk(payload.as_ref().unwrap_or(&Value::Null), "$", &mut entries);
    entries.sort_by(|a, b| js_order(a, b));
    ascii_json_strings(&entries)
}

fn column(frozen: &Value, name: &str, table: &Value) -> Vec<String> {
    let table = values(table);
    values(&frozen["columns"][name])
        .iter()
        .map(|line| line.as_str().unwrap())
        .collect::<Vec<_>>()
        .join(",")
        .split(',')
        .map(|index| table[index.parse::<usize>().unwrap()].as_str().unwrap().to_owned())
        .collect()
}

fn compare(next: &str, old: &str) -> (bool, bool) {
    if old == "B" || next == "B" {
        return (old == "B" && next != "B", next == "B" && old != "B");
    }
    let next: Vec<String> = serde_json::from_str(next).unwrap();
    let old: Vec<String> = serde_json::from_str(old).unwrap();
    let subset = next.iter().all(|entry| old.contains(entry));
    let next_set: std::collections::BTreeSet<&String> = next.iter().collect();
    let old_set: std::collections::BTreeSet<&String> = old.iter().collect();
    (!subset, subset && next_set.len() < old_set.len())
}

#[test]
fn the_value_record_sweep_gives_the_contract_exposure_and_decisions_and_is_never_less_strict_than_before() {
    let spec = parse(VALUE_RECORDS);
    let frozen = parse(VALUE_RECORD_DECISIONS);
    let cases = expand_value_records(&spec);
    assert_eq!(cases.len(), 7_730);
    assert_eq!(frozen["case_count"], json!(7_730));
    let contract = column(&frozen, "contract", &frozen["exposures"]);
    let contract_decisions = column(&frozen, "contract_decisions", &frozen["decision_sets"]);
    let names = ["python_before", "typescript_before"];
    let before: Vec<Vec<String>> = names.iter().map(|name| column(&frozen, name, &frozen["exposures"])).collect();
    let record_key = spec["record_key"].as_str().unwrap();
    let route_id = spec["route_id"].as_str().unwrap();
    let mut mismatches = Vec::new();
    let mut looser = vec![Vec::new(); names.len()];
    let mut stricter = vec![0usize; names.len()];
    for (index, (record, context, intent)) in cases.iter().enumerate() {
        let payload = json!({ record_key: record });
        let controlled = control_all(&payload, route_id, *context, *intent, false);
        let mut decided: Vec<Vec<String>> = controlled
            .records
            .iter()
            .map(|record| vec![record.path.replace("__route_key__", ""), record.action.as_str().into(), record.reason_code.as_str().into()])
            .collect();
        decided.sort_by(|a, b| {
            for i in 0..a.len().max(b.len()) {
                let ordering = js_order(a.get(i).map_or("", String::as_str), b.get(i).map_or("", String::as_str));
                if ordering.is_ne() {
                    return ordering;
                }
            }
            std::cmp::Ordering::Equal
        });
        let decision_set = format!("[{}]", decided.iter().map(|row| ascii_json_strings(row)).collect::<Vec<_>>().join(","));
        let exposed = exposure(controlled.blocked, &controlled.payload);
        if exposed != contract[index] || decision_set != contract_decisions[index] {
            mismatches.push(index);
        }
        for (column_index, column) in before.iter().enumerate() {
            let (less, more) = compare(&exposed, &column[index]);
            if less {
                looser[column_index].push(index);
            }
            stricter[column_index] += usize::from(more);
        }
    }
    assert!(mismatches.is_empty(), "{} mismatches, first {:?}", mismatches.len(), &mismatches[..mismatches.len().min(5)]);
    assert!(looser.iter().all(Vec::is_empty), "less strict than an earlier implementation: {looser:?}");
    assert_eq!(contract[7_719], "B");
    assert_eq!(stricter, vec![1_762, 1_593]);
}
