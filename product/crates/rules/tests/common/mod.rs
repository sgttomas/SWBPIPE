//! An invented model, results and rule pack for the evaluation tests. Every name and
//! number is made up, and none comes from a published code.
#![allow(dead_code)]

use std::sync::Arc;

use open_pipe_stress_canonical_json::model::{
    Attribution, Author, Datum, Draft, Entry, Field, Model, Origin, Quantity, Record,
};
use serde_json::{json, Value};
use swbpipe_results::reader::{Basis, Builder, Frame, Held, Identity, Kinds, Metadata, Row};
use swbpipe_rules::rule_check_runner::{
    evaluate_rule_pack, Evaluation, LibraryValue, Outcome, PackEvaluation, RunInput, Standing,
};

fn source() -> Attribution {
    Attribution { origin: Origin::Entered {}, author: Author::Person, pending: false, confirmation: None, note: None }
}

pub fn record(kind: &str, id: &str, fields: &[(&str, Datum)]) -> Record {
    let entry = |value: &Datum| Field {
        entered: Some(Entry { value: value.clone(), source: source() }),
        offered: None,
    };
    Record {
        id: id.into(),
        kind: kind.into(),
        source: source(),
        fields: fields.iter().map(|(name, value)| (name.to_string(), entry(value))).collect(),
        kept: Vec::new(),
    }
}

pub fn word(text: &str) -> Datum {
    Datum::Text(text.into())
}

pub fn size(value: f64, unit: &str) -> Datum {
    Datum::Quantity(Quantity { value, unit: unit.into() })
}

pub fn case(kind: &str, id: &str, category: &str) -> Record {
    record(kind, id, &[("name", word(&format!("Case {id}"))), ("category", word(category))])
}

/// The records given, with one pipe called 'pipe' beside them.
pub fn model(mut records: Vec<Record>) -> Model {
    records.push(record("pipe", "pipe", &[]));
    let project = record("project", "invented_project", &[("up", word("+Z"))]);
    Model::from_records(Draft { schema_version: "1.0.0".into(), project, records }).unwrap()
}

/// A result of 'invented_stress' in MPa on one case at one end of one pipe.
#[derive(Clone)]
pub struct Found {
    pub id: Option<&'static str>,
    pub basis_text: &'static str,
    pub basis: (&'static str, &'static str),
    pub entity: &'static str,
    pub location: &'static str,
    pub component: &'static str,
    pub kind: &'static str,
    pub value: Option<f64>,
    pub unit: &'static str,
}

pub fn stress(case: &'static str, entity: &'static str, value: f64) -> Found {
    let basis = ("load_case", case);
    Found { id: None, basis_text: "invented", basis, entity, location: "i", component: "total", kind: "invented_stress", value: Some(value), unit: "MPa" }
}

pub fn on_combination(id: &'static str, entity: &'static str, value: f64) -> Found {
    Found { basis: ("combination", id), ..stress("", entity, value) }
}

fn declaration(kind: &str) -> String {
    let basis = json!({"ref_type": "load_case", "ref_id": "Example"});
    let force = kind == "connector_tie_rod_force_v1";
    let (symbol, family) = if force { ("N", "force") } else { ("MPa", "stress") };
    json!({
        "kind": kind, "label": "Invented stress", "axes": "member", "place": "member",
        "units": {symbol: {"dimension": family, "family": family}},
        "section": if force { "not_applicable" } else { "nominal" }, "sign": "Invented sign.",
        "negative": if kind == "invented_magnitude" { "never" } else { "possible" },
        "combine": if kind == "invented_magnitude" { "magnitude" } else { "signed_component" },
        "example": {"id": "reading-1", "kind": kind, "unit": symbol, "entity_ref": "member-1", "value": 1.0, "basis_ref": basis}
    })
    .to_string()
}

pub fn held(model: &Model, found: &[Found]) -> Held {
    held_with(model, found, json!([]))
}

/// The results of a solve that gave these diagnostics.
pub fn held_with(model: &Model, found: &[Found], diagnostics: Value) -> Held {
    held_rows(model, found, diagnostics, |_| {})
}

pub fn held_rows(model: &Model, found: &[Found], diagnostics: Value, change: impl Fn(&mut Row)) -> Held {
    let context = json!({"model_ref": "invented", "status": {}, "diagnostics": diagnostics}).to_string();
    let mut builder = Builder::with_context(found.len(), usize::MAX, context).unwrap();
    for (index, found) in found.iter().enumerate() {
        let mut row = Row {
            id: found.id.map_or(format!("row-{index}"), str::to_string),
            kind: found.kind.into(),
            value: found.value,
            unit: found.unit.into(),
            entity_ref: found.entity.into(),
            basis_ref: Some(Basis::new(found.basis.0, found.basis.1)),
            source_result_refs: Vec::new(),
            metadata: Some(Metadata {
                component: found.component.into(),
                coordinate_system: "member".into(),
                location: found.location.into(),
                basis: found.basis_text.into(),
                sign_convention: "invented".into(),
            }),
            component_body: None,
        };
        change(&mut row);
        builder.push(row).unwrap();
    }
    let kinds = Kinds::from_resources(["invented_stress", "invented_demo_quantity", "invented_magnitude", "connector_tie_rod_force_v1"].map(declaration)).unwrap();
    let identity = Identity { solve: "solve-1".into(), state: model.state_id(), revision: 1 };
    Held::new(identity, Frame::open(builder.finish().unwrap()).unwrap(), Arc::new(kinds)).unwrap()
}

/// What a rule applies to: a load case, a combination or a category by name.
#[derive(Clone, Copy)]
pub enum On {
    Case(&'static str),
    Combination(&'static str),
    Category(&'static str),
}

#[derive(Clone)]
pub struct Rule {
    pub id: &'static str,
    pub formula: Value,
    pub reads: Vec<&'static str>,
    pub relation: Option<&'static str>,
    pub limit: Option<Value>,
    pub on: Vec<On>,
}

/// The stress of every pipe at its end i against an upper limit in MPa, that limit included.
pub fn stress_rule(id: &'static str, limit: f64, on: &[On]) -> Rule {
    Rule {
        id,
        formula: read("stress"),
        reads: vec!["stress"],
        relation: Some("less_than_or_equal"),
        limit: Some(mpa(limit)),
        on: on.to_vec(),
    }
}

pub fn read(id: &str) -> Value {
    json!({"node": "variable_ref", "variable_id": id})
}

pub fn binary(operator: &str, left: Value, right: Value) -> Value {
    json!({"node": "binary", "operator": operator, "left": left, "right": right})
}

pub fn literal(value: f64, unit: &str, dimension: &str) -> Value {
    json!({"node": "literal", "quantity": {"value": value, "dimension": dimension, "unit_ref": unit}})
}

pub fn mpa(value: f64) -> Value {
    number(value, "MPa", "stress")
}

/// A number as the pack holds it, for a limit or an input.
pub fn number(value: f64, unit: &str, dimension: &str) -> Value {
    json!({
        "quantity_intent": {"dimension": dimension, "unit_ref": unit},
        "supplied_value": {"value": value, "unit_ref": unit}
    })
}

pub fn result_input(id: &str, reference: Value) -> Value {
    json!({
        "input_id": id, "source_kind": "solver_result", "solver_result_ref": reference,
        "quantity_intent": {"dimension": "stress", "unit_ref": "MPa"}
    })
}

pub fn model_input(id: &str, dimension: &str, reference: Value) -> Value {
    json!({
        "input_id": id, "source_kind": "model_input", "model_value_ref": reference,
        "quantity_intent": {"dimension": dimension, "unit_ref": ""}
    })
}

/// The stress of every pipe at its end i.
pub fn of_every_pipe() -> Value {
    of_every("pipe", &["i"])
}

pub fn of_every(record_kind: &str, locations: &[&str]) -> Value {
    result_input("stress", json!({
        "result_kind": "invented_stress", "record_kind": record_kind, "locations": locations, "component": "total"
    }))
}

pub fn pack(name: &str, inputs: Vec<Value>, rules: &[Rule]) -> Value {
    let refer = |id: &str, kind: &str| json!({"ref_id": id, "ref_type": kind});
    let mut cases = Vec::new();
    let mut mappings = Vec::new();
    for rule in rules {
        let mut chosen = Vec::new();
        for (index, on) in rule.on.iter().enumerate() {
            let id = format!("{}-{index}", rule.id);
            chosen.push(refer(&id, "required_load_case"));
            cases.push(match on {
                On::Case(case) => {
                    json!({"required_load_case_id": id, "basis_ref": {"ref_type": "load_case", "ref_id": case}})
                }
                On::Combination(case) => {
                    json!({"required_load_case_id": id, "basis_ref": {"ref_type": "combination", "ref_id": case}})
                }
                On::Category(category) => json!({"required_load_case_id": id, "model_category": category}),
            });
        }
        mappings.push(json!({"category_ref": refer(rule.id, "stress_category"), "required_load_case_refs": chosen}));
    }
    json!({
        "grammar_version": "1.1.0",
        "metadata": {"rule_pack_id": name.to_lowercase().replace(' ', "_"), "name": name},
        "required_inputs": inputs,
        "required_load_cases": cases,
        "load_case_mappings": mappings,
        "formula_declarations": rules.iter().map(|rule| json!({
            "formula_id": rule.id,
            "declaration_payload": {"expression_ast": rule.formula},
            "input_refs": rule.reads.iter().map(|id| refer(id, "required_input")).collect::<Vec<_>>()
        })).collect::<Vec<_>>(),
        "value_slots": rules.iter().filter_map(|rule| {
            let mut slot = rule.limit.clone()?;
            slot["slot_id"] = json!(rule.id);
            Some(slot)
        }).collect::<Vec<_>>(),
        "check_definitions": rules.iter().map(|rule| {
            let mut check = json!({
                "check_id": rule.id,
                "category_ref": refer(rule.id, "stress_category"),
                "required_input_refs": rule.reads.iter().map(|id| refer(id, "required_input")).collect::<Vec<_>>(),
                "formula_ref": refer(rule.id, "formula")
            });
            if rule.limit.is_some() {
                check["value_slot_refs"] = json!([refer(rule.id, "value_slot")]);
            }
            if let Some(relation) = rule.relation {
                check["acceptability_relation"] = json!(relation);
            }
            check
        }).collect::<Vec<_>>()
    })
}

pub fn run(pack: &Value, model: &Model, results: &Held) -> PackEvaluation {
    run_with(pack, model, results, &[])
}

pub fn run_with(pack: &Value, model: &Model, results: &Held, library_values: &[LibraryValue]) -> PackEvaluation {
    evaluate_rule_pack(RunInput { pack, model, results, library_values }).unwrap()
}

pub fn outcome(evaluation: &Evaluation) -> &Outcome {
    evaluation.result.as_ref().unwrap_or_else(|reasons| panic!("{}: {reasons:?}", evaluation.label()))
}

pub fn standings(run: &PackEvaluation) -> Vec<(String, Option<Standing>)> {
    let standing = |evaluation: &Evaluation| evaluation.result.as_ref().ok().map(|outcome| outcome.standing);
    run.evaluations.iter().map(|evaluation| (evaluation.label(), standing(evaluation))).collect()
}

pub fn reasons(evaluation: &Evaluation) -> Vec<(&str, &str)> {
    let reasons = evaluation.result.as_ref().unwrap_err();
    reasons.iter().map(|reason| (reason.code.as_str(), reason.subject.as_str())).collect()
}
