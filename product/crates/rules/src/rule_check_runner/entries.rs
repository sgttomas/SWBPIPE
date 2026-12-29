//! Check the form of the entries without looking up anything in a project.
//! Missing readings and unresolved references remain questions for evaluation.

use super::{
    CaseChoice, Source, Unit, decode_dimension, decode_expression, named_quantity, reference,
    references, relation, text,
};
use crate::expression_evaluator::grammar_version_supported;
use crate::rule_pack_document::expression_contains_refusal_marker;
use serde_json::Value;
use std::collections::HashSet;

fn quantity(entry: &Value) -> bool {
    let Some(dimension) = text(entry, "/quantity_intent/dimension").and_then(decode_dimension)
    else {
        return false;
    };
    let intent = &entry["quantity_intent"];
    if !["unit_required", "dimension_check_required"]
        .iter()
        .all(|key| intent.get(key).is_none_or(Value::is_boolean))
    {
        return false;
    }
    if let Some(unit) = intent.get("unit_ref")
        && !unit
            .as_str()
            .is_some_and(|unit| unit.is_empty() || Unit::entered(unit, dimension).is_ok())
    {
        return false;
    }
    // Why: A draft can lack a value, but a malformed value must be reported when the file opens.
    entry.get("supplied_value").is_none()
        || named_quantity(entry)
            .is_some_and(|value| Unit::entered(&value.unit_ref, value.dimension).is_ok())
}

fn input(entry: &Value) -> bool {
    quantity(entry) && !matches!(Source::read(entry).1, Source::Unusable(_))
}

fn expression(entry: &Value) -> bool {
    references(entry, "input_refs", "required_input").is_ok()
        && decode_expression(&entry["declaration_payload"]["expression_ast"])
            .is_ok_and(|expression| !expression_contains_refusal_marker(&expression))
}

fn mapping(entry: &Value) -> bool {
    reference(&entry["category_ref"], "stress_category").is_some()
        && references(entry, "required_load_case_refs", "required_load_case")
            .is_ok_and(|cases| !cases.is_empty())
}

fn rule(entry: &Value) -> bool {
    reference(&entry["category_ref"], "stress_category").is_some()
        && reference(&entry["formula_ref"], "formula").is_some()
        && references(entry, "required_input_refs", "required_input").is_ok()
        && references(entry, "value_slot_refs", "value_slot").is_ok()
        && (entry.get("acceptability_relation").is_none() || relation(entry).is_ok())
}

type List = (&'static str, &'static str, fn(&Value) -> bool);
const LISTS: &[List] = &[
    ("required_inputs", "/input_id", input),
    ("value_slots", "/slot_id", quantity),
    ("formula_declarations", "/formula_id", expression),
    ("required_load_cases", "/required_load_case_id", |entry| {
        CaseChoice::from_required_load_case(entry).is_some()
    }),
    ("load_case_mappings", "/category_ref/ref_id", mapping),
    ("check_definitions", "/check_id", rule),
];

pub(crate) fn unreadable(document: &Value) -> Vec<String> {
    let Some(members) = document.as_object() else {
        return vec!["rule pack".into()];
    };
    let mut bad = Vec::new();
    for key in members.keys() {
        if !matches!(key.as_str(), "grammar_version" | "metadata")
            && !LISTS.iter().any(|(list, _, _)| key == list)
        {
            bad.push(key.clone());
        }
    }
    if !text(document, "/grammar_version").is_some_and(grammar_version_supported) {
        bad.push("grammar_version".into());
    }
    let metadata = &document["metadata"];
    if text(metadata, "/name").is_none() {
        bad.push("metadata.name".into());
    }
    if let Some(fields) = metadata.as_object() {
        for (key, value) in fields {
            if key != "name"
                && (!matches!(key.as_str(), "rule_pack_id" | "rule_pack_version")
                    || !value.as_str().is_some_and(|label| !label.trim().is_empty()))
            {
                bad.push(format!("metadata.{key}"));
            }
        }
    }
    for &(list, pointer, readable) in LISTS {
        let Some(entries) = document[list].as_array() else {
            if members.contains_key(list) || list == "check_definitions" {
                bad.push(list.into());
            }
            continue;
        };
        let mut seen = HashSet::new();
        for (index, entry) in entries.iter().enumerate() {
            match text(entry, pointer) {
                None => bad.push(format!("{list}[{index}]")),
                Some(id) if !seen.insert(id) || !readable(entry) => {
                    bad.push(format!("{list}: {id}"))
                }
                _ => {}
            }
        }
    }
    bad
}
