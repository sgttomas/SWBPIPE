//! Every row a solve published is read by the selector that names it, and by no other.
//! The rows are those of the committed results. Only their names are used here.

mod common;

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};
use std::sync::Arc;

use common::{case, model, record};
use open_pipe_stress_canonical_json::model::Datum;
use serde_json::{json, Value};
use swbpipe_results::reader::{Basis, Builder, Frame, Held, Identity, Kinds, Metadata, Row};
use swbpipe_rules::rule_check_runner::{evaluate_rule_pack, RunInput};

const TIE_ROD_KIND: &str = "connector_tie_rod_force_v1";
const HELD_OPERAND: &str = "held_status_operand";

fn json_files(folder: &Path, out: &mut Vec<PathBuf>) {
    for entry in std::fs::read_dir(folder).unwrap() {
        let path = entry.unwrap().path();
        if path.is_dir() {
            json_files(&path, out);
        } else if path.extension().is_some_and(|extension| extension == "json") {
            out.push(path);
        }
    }
}

fn published<'a>(value: &'a Value, out: &mut Vec<&'a Value>) {
    match value {
        Value::Object(members) => {
            let rows = members.get("results").and_then(Value::as_array);
            if rows.is_some_and(|rows| rows.iter().any(|row| row.get("basis_ref").is_some())) {
                out.push(value);
            }
            members.values().for_each(|member| published(member, out));
        }
        Value::Array(items) => items.iter().for_each(|item| published(item, out)),
        _ => {}
    }
}

fn text(value: &Value, pointer: &str) -> String {
    value.pointer(pointer).and_then(Value::as_str).unwrap_or_default().to_string()
}

fn row(value: &Value, kinds: &Kinds) -> Option<Row> {
    let basis = Basis::new(text(value, "/basis_ref/ref_type"), text(value, "/basis_ref/ref_id"));
    let known = kinds.get(&text(value, "/kind")).is_ok() && ["load_case", "combination"].contains(&basis.ref_type.as_str());
    known.then(|| Row {
        id: text(value, "/id"),
        kind: text(value, "/kind"),
        // Why: This is about which row is read. A row without a number has its own test.
        value: Some(1.0),
        unit: text(value, "/unit"),
        entity_ref: text(value, "/entity_ref"),
        basis_ref: Some(basis),
        source_result_refs: Vec::new(),
        metadata: value.get("metadata").filter(|metadata| metadata.is_object()).map(|metadata| Metadata {
            component: text(metadata, "/component"),
            coordinate_system: text(metadata, "/coordinate_system"),
            location: text(metadata, "/location"),
            basis: text(metadata, "/basis"),
            sign_convention: text(metadata, "/sign_convention"),
        }),
        component_body: None,
    })
}

// Why: Some of these solves gave a case and a combination one id, which a model no longer can.
fn tell_apart(rows: &mut [Row]) {
    let of = |row: &Row, kind| row.basis_ref.as_ref().filter(|basis| basis.ref_type == kind).map(|basis| basis.ref_id.clone());
    let cases: BTreeSet<String> = rows.iter().filter_map(|row| of(row, "load_case")).collect();
    for row in rows {
        if let Some(id) = of(row, "combination").filter(|id| cases.contains(id)) {
            row.basis_ref = Some(Basis::new("combination", format!("{id} combination")));
        }
    }
}

fn rods(envelope: &Value) -> BTreeMap<String, BTreeSet<String>> {
    let mut rods: BTreeMap<String, BTreeSet<String>> = BTreeMap::new();
    let records = envelope.pointer("/contract_evidence/connector").and_then(Value::as_array);
    for record in records.into_iter().flatten() {
        let of = record["tie_rods"].as_array().into_iter().flatten().map(|rod| text(rod, "/id"));
        rods.entry(text(record, "/component_id")).or_default().extend(of);
    }
    rods
}

// Why: Worked out from the row alone, never by the code under test.
fn selector(row: &Row, rods: &BTreeMap<String, BTreeSet<String>>) -> Value {
    let mut selector = json!({"result_kind": row.kind, "entity_ref": row.entity_ref});
    let Some(metadata) = row.metadata.as_ref() else { return selector };
    selector["location"] = json!(metadata.location);
    selector["component"] = json!(metadata.component);
    if let Some((_, basis)) = metadata.basis.split_once("; section_basis=") {
        selector["section_basis"] = json!(basis);
    }
    if row.kind == TIE_ROD_KIND {
        let ends = |rod: &&String| row.id.ends_with(&format!(":tie_rod:{}:t_r", rod.replace(':', "-")));
        selector["tie_rod"] = json!(rods[&row.entity_ref].iter().find(ends).unwrap());
    }
    selector
}

fn readings(rows: &[Row], rods: &BTreeMap<String, BTreeSet<String>>, kinds: &Arc<Kinds>) -> Vec<Vec<usize>> {
    let mut records = Vec::new();
    let bases: BTreeSet<(&str, &str)> =
        rows.iter().filter_map(|row| row.basis_ref.as_ref()).map(|basis| (basis.ref_type.as_str(), basis.ref_id.as_str())).collect();
    for (ref_type, id) in &bases {
        records.push(case(if *ref_type == "load_case" { "case" } else { "combination" }, id, "x"));
    }
    let every: BTreeSet<&String> = rods.values().flatten().collect();
    records.extend(every.into_iter().map(|rod| record("tie_rod", rod, &[])));
    for (joint, rods) in rods {
        let rods: Vec<String> = rods.iter().cloned().collect();
        records.push(record("expansion_joint", joint, &[("rods", Datum::List(rods))]));
    }
    let model = model(records);
    let mut builder = Builder::with_context(rows.len(), usize::MAX, r#"{"diagnostics": []}"#.into()).unwrap();
    rows.iter().for_each(|row| builder.push(row.clone()).unwrap());
    let identity = Identity { solve: "published".into(), state: model.state_id(), revision: 0 };
    let held = Held::new(identity, Frame::open(builder.finish().unwrap()).unwrap(), kinds.clone()).unwrap();

    let refer = |id: &str, kind: &str| json!([{"ref_id": id, "ref_type": kind}]);
    let named = |index: usize| format!("row {index}");
    let of = |basis: &Basis| format!("{} {}", basis.ref_type, basis.ref_id);
    let pack = json!({
        "grammar_version": "1.1.0",
        "metadata": {"name": "Every published row"},
        "required_inputs": rows.iter().enumerate().map(|(index, row)| json!({
            "input_id": named(index), "source_kind": "solver_result", "solver_result_ref": selector(row, rods),
            "quantity_intent": {"dimension": "dimensionless", "unit_ref": row.unit}
        })).collect::<Vec<_>>(),
        "required_load_cases": bases.iter().map(|(ref_type, id)| json!({
            "required_load_case_id": format!("{ref_type} {id}"), "basis_ref": {"ref_type": ref_type, "ref_id": id}
        })).collect::<Vec<_>>(),
        "load_case_mappings": bases.iter().map(|(ref_type, id)| {
            let id = format!("{ref_type} {id}");
            json!({"category_ref": refer(&id, "stress_category")[0], "required_load_case_refs": refer(&id, "required_load_case")})
        }).collect::<Vec<_>>(),
        "check_definitions": rows.iter().enumerate().map(|(index, row)| json!({
            "check_id": named(index), "required_input_refs": refer(&named(index), "required_input"),
            "category_ref": refer(&of(row.basis_ref.as_ref().unwrap()), "stress_category")[0]
        })).collect::<Vec<_>>()
    });
    let run = evaluate_rule_pack(RunInput { pack: &pack, model: &model, results: &held, library_values: &[] }).unwrap();
    assert_eq!(run.evaluations.len(), rows.len());
    run.evaluations.iter().map(|one| one.readings.iter().map(|reading| reading.ordinal).collect()).collect()
}

#[test]
fn every_published_row_is_read_by_exactly_its_own_selector() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../..");
    let kinds = Arc::new(Kinds::discover(&root.join("product/crates/results/kinds")).unwrap());
    let mut files = Vec::new();
    for folder in ["fixtures/results", "validation/witness"] {
        json_files(&root.join(folder), &mut files);
    }
    let of_connectors = files.iter().position(|path| path.ends_with("pressure_v3_connector_reader_corpus.json")).unwrap();
    let (mut holding, mut connector_rows) = (0, 0);
    let (mut solves, mut own, mut on_rods, mut held_operands, mut unmarked) = (0, 0, 0, 0, 0);
    for (number, path) in files.iter().enumerate() {
        let Ok(document) = serde_json::from_str::<Value>(&std::fs::read_to_string(path).unwrap()) else { continue };
        let mut envelopes = Vec::new();
        published(&document, &mut envelopes);
        holding += usize::from(!envelopes.is_empty());
        for envelope in envelopes {
            let mut rows: Vec<Row> = envelope["results"].as_array().unwrap().iter().filter_map(|value| row(value, &kinds)).collect();
            tell_apart(&mut rows);
            let rods = rods(envelope);
            solves += 1;
            connector_rows += if number == of_connectors { rows.len() } else { 0 };
            let is_held = |row: &Row| row.metadata.as_ref().is_some_and(|metadata| metadata.basis == HELD_OPERAND);
            for (index, (row, read)) in rows.iter().zip(readings(&rows, &rods, &kinds)).enumerate() {
                if is_held(row) {
                    // Why: Such a row is a step towards a combination. Its names lead to the combination's own row.
                    assert!(!read.iter().any(|&at| is_held(&rows[at])), "{}: {}", path.display(), row.id);
                    held_operands += 1;
                } else {
                    assert_eq!(read, [index], "{}: {}", path.display(), row.id);
                    own += 1;
                    on_rods += usize::from(row.kind == TIE_ROD_KIND);
                    unmarked += usize::from(row.metadata.is_none());
                }
            }
        }
    }
    println!("{solves} solves in {holding} files, {own} rows, {unmarked} without metadata, {on_rods} of tie rods, {held_operands} held");
    // Why: The earlier version's test covered this much. A loss of the data must not pass unseen.
    assert!(holding >= 37 && solves >= 55 && own >= 20_856 && on_rods >= 6 && held_operands > 0 && unmarked > 0 && connector_rows > 0);
}
