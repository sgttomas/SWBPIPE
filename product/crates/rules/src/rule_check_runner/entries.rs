//! Check the form of the entries without looking up anything in a project.
//! Missing readings and unresolved references remain questions for evaluation.

use super::{
    CaseChoice, Source, Unit, decode_dimension, decode_expression, named_quantity, relation,
};
use crate::expression_evaluator::{
    Dimension, Expression, Power as UnitPower, UserTable, grammar_version_supported,
};
use serde_json::Value;
use std::collections::HashSet;

fn only(value: &Value, keys: &[&str]) -> bool {
    value
        .as_object()
        .is_some_and(|map| map.keys().all(|key| keys.contains(&key.as_str())))
}

fn unpadded(text: &str) -> bool {
    !text.is_empty() && text.trim() == text
}

fn identifier(value: &Value) -> bool {
    value.as_str().is_some_and(unpadded)
}

fn flags(entry: &Value) -> bool {
    ["unit_required", "dimension_check_required"]
        .iter()
        .all(|key| entry.get(key).is_none_or(Value::is_boolean))
}

fn unit(symbol: &str, dimension: Dimension) -> bool {
    symbol.trim() != "TBD" && Unit::entered(symbol, dimension).is_ok()
}

fn quantity(entry: &Value) -> bool {
    let intent = &entry["quantity_intent"];
    let Some(dimension) = intent["dimension"].as_str().and_then(decode_dimension) else {
        return false;
    };
    if dimension == Dimension::Tbd
        || !only(
            intent,
            &[
                "dimension",
                "unit_ref",
                "unit_required",
                "dimension_check_required",
            ],
        )
        || !flags(intent)
    {
        return false;
    }
    // Why: The reading may supply its own unit when the intent specifies only a dimension.
    if let Some(symbol) = intent.get("unit_ref")
        && !symbol
            .as_str()
            .is_some_and(|s| s.is_empty() || unit(s, dimension))
    {
        return false;
    }
    // Why: A draft can lack a value, but a malformed value must be reported when the file opens.
    entry.get("supplied_value").is_none_or(|given| {
        only(given, &["value", "unit_ref"])
            && named_quantity(entry).is_some_and(|value| unit(&value.unit_ref, value.dimension))
    })
}

fn slot(entry: &Value) -> bool {
    only(
        entry,
        &["slot_id", "name", "quantity_intent", "supplied_value"],
    ) && quantity(entry)
}

fn input(entry: &Value) -> bool {
    if !quantity(entry)
        || !["provenance_required", "redistribution_status_required"]
            .iter()
            .all(|key| entry.get(key).is_none_or(Value::is_boolean))
    {
        return false;
    }
    // Why: An input has just one source. In particular a result cannot carry a fallback value.
    let source = match Source::read(entry).1 {
        Source::Result(_) => Some("solver_result_ref"),
        Source::Model(_) => Some("model_value_ref"),
        Source::Named(_) => Some("supplied_value"),
        Source::Library => None,
        Source::Unusable(_) => return false,
    };
    let allowed = |key: &String| Some(key.as_str()) == source || INPUT_KEYS.contains(&key.as_str());
    if !entry
        .as_object()
        .is_some_and(|fields| fields.keys().all(allowed))
    {
        return false;
    }
    match source {
        Some(key @ ("solver_result_ref" | "model_value_ref")) => {
            entry[key].as_object().is_some_and(|fields| {
                fields.values().all(|field| match field {
                    Value::Array(items) => items.iter().all(identifier),
                    _ => identifier(field),
                })
            })
        }
        _ => true,
    }
}

const INPUT_KEYS: &[&str] = &[
    "input_id",
    "name",
    "source_kind",
    "quantity_intent",
    "provenance_required",
    "redistribution_status_required",
];

fn reference(value: &Value, kind: &str) -> bool {
    only(value, &["ref_id", "ref_type"])
        && value["ref_type"] == kind
        && identifier(&value["ref_id"])
}

fn references(entry: &Value, key: &str, kind: &str) -> bool {
    entry.get(key).is_none_or(|list| {
        list.as_array().is_some_and(|items| {
            let mut ids = HashSet::new();
            items
                .iter()
                .all(|item| reference(item, kind) && ids.insert(item["ref_id"].as_str()))
        })
    })
}

fn case(entry: &Value) -> bool {
    only(
        entry,
        &[
            "required_load_case_id",
            "name",
            "basis_ref",
            "model_category",
        ],
    ) && match CaseChoice::from_required_load_case(entry) {
        Some(CaseChoice::Named(basis)) => reference(&entry["basis_ref"], &basis.ref_type),
        Some(CaseChoice::Category(_)) => true,
        None => false,
    }
}

fn mapping(entry: &Value) -> bool {
    only(entry, &["category_ref", "required_load_case_refs"])
        && reference(&entry["category_ref"], "stress_category")
        && entry["required_load_case_refs"]
            .as_array()
            .is_some_and(|items| !items.is_empty())
        && references(entry, "required_load_case_refs", "required_load_case")
}

fn rule(entry: &Value) -> bool {
    only(
        entry,
        &[
            "check_id",
            "name",
            "category_ref",
            "formula_ref",
            "required_input_refs",
            "value_slot_refs",
            "acceptability_relation",
        ],
    ) && reference(&entry["category_ref"], "stress_category")
        && reference(&entry["formula_ref"], "formula")
        && references(entry, "required_input_refs", "required_input")
        && references(entry, "value_slot_refs", "value_slot")
        && (entry.get("acceptability_relation").is_none() || relation(entry).is_ok())
}

fn table(raw: &Value, table: &UserTable, minimum: usize) -> bool {
    only(
        raw,
        &[
            "table_id",
            "argument_dimension",
            "argument_unit_ref",
            "result_dimension",
            "result_unit_ref",
            "rows",
        ],
    ) && unpadded(&table.table_id)
        && unit(&table.argument_unit_ref, table.argument_dimension)
        && unit(&table.result_unit_ref, table.result_dimension)
        // Why: Rows are already finite and one formula error covers all bad pairs without copying the table ID.
        && table.rows.len() >= minimum
        && table.rows.windows(2).all(|pair| pair[0].argument < pair[1].argument)
        && raw["rows"]
            .as_array()
            .is_some_and(|rows| rows.iter().all(|row| only(row, &["argument", "result"])))
}

// Why: The working grammar also reads incomplete expressions. A file must account for every supplied field.
fn node(raw: &Value, decoded: &Expression) -> bool {
    use Expression::*;
    match decoded {
        Literal(q) => {
            let quantity = &raw["quantity"];
            only(raw, &["node", "quantity"])
                && only(
                    quantity,
                    &[
                        "value",
                        "unit_ref",
                        "dimension",
                        "unit_required",
                        "dimension_check_required",
                    ],
                )
                && flags(quantity)
                && unit(&q.unit_ref, q.dimension)
        }
        VariableRef(id) => only(raw, &["node", "variable_id"]) && unpadded(id),
        Unary { operand, .. } => {
            only(raw, &["node", "operator", "operand"]) && node(&raw["operand"], operand)
        }
        Root { degree, operand } => {
            only(raw, &["node", "degree", "operand"])
                && UnitPower::new(1, i64::from(*degree)).is_some()
                && node(&raw["operand"], operand)
        }
        Binary { left, right, .. } | Compare { left, right, .. } | Logical { left, right, .. } => {
            only(raw, &["node", "operator", "left", "right"])
                && node(&raw["left"], left)
                && node(&raw["right"], right)
        }
        Power { base, exponent } => {
            only(raw, &["node", "base", "exponent"])
                && node(&raw["base"], base)
                && node(&raw["exponent"], exponent)
        }
        Select {
            condition,
            then_branch,
            else_branch,
        } => {
            only(raw, &["node", "condition", "then", "else"])
                && node(&raw["condition"], condition)
                && node(&raw["then"], then_branch)
                && node(&raw["else"], else_branch)
        }
        Aggregate { operands, .. } => {
            only(raw, &["node", "function", "operands"])
                && !operands.is_empty()
                && operands
                    .iter()
                    .enumerate()
                    .all(|(index, operand)| node(&raw["operands"][index], operand))
        }
        Interpolate {
            table: rows,
            argument,
        } => {
            only(raw, &["node", "table", "argument"])
                && table(&raw["table"], rows, 2)
                && node(&raw["argument"], argument)
        }
        Lookup {
            table: rows,
            argument,
            ..
        } => {
            only(raw, &["node", "mode", "table", "argument"])
                && table(&raw["table"], rows, 1)
                && node(&raw["argument"], argument)
        }
        UnsupportedForm { .. } | UnsafeHostAccess { .. } => false,
    }
}

fn expression(entry: &Value) -> bool {
    let payload = &entry["declaration_payload"];
    let raw = &payload["expression_ast"];
    only(
        entry,
        &["formula_id", "name", "declaration_payload", "input_refs"],
    ) && only(payload, &["expression_ast"])
        && references(entry, "input_refs", "required_input")
        && decode_expression(raw).is_ok_and(|decoded| node(raw, &decoded))
}

type List = (&'static str, &'static str, fn(&Value) -> bool);
const LISTS: &[List] = &[
    ("required_inputs", "/input_id", input),
    ("value_slots", "/slot_id", slot),
    ("formula_declarations", "/formula_id", expression),
    ("required_load_cases", "/required_load_case_id", case),
    ("load_case_mappings", "/category_ref/ref_id", mapping),
    ("check_definitions", "/check_id", rule),
];

fn has_nul(value: &Value) -> bool {
    value.as_str().is_some_and(|text| text.contains('\0'))
}

// Why: Keep each character within its JSON byte count. Debug would expand a one-byte DEL to six bytes.
fn quoted_id(id: &str) -> String {
    let mut name = String::from("\"");
    for ch in id.chars() {
        match ch {
            '\u{8}' => name.push_str(r"\b"),
            '\u{c}' => name.push_str(r"\f"),
            '\0'..='\u{1f}' | '"' | '\\' => name.extend(ch.escape_debug()),
            _ => name.push(ch),
        }
    }
    name.push('"');
    name
}

// Why: History reads these identifiers verbatim. Other IDs stay local to the pack.
fn history_field_with_nul(list: &str, entry: &Value) -> Option<&'static str> {
    match list {
        "required_inputs" if entry["source_kind"] == "private_library_value" => {
            has_nul(&entry["input_id"]).then_some("input_id")
        }
        "required_load_cases" => {
            has_nul(&entry["basis_ref"]["ref_id"]).then_some("basis_ref.ref_id")
        }
        "check_definitions" => has_nul(&entry["check_id"]).then_some("check_id"),
        _ => None,
    }
}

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
    if !document["grammar_version"]
        .as_str()
        .is_some_and(|version| unpadded(version) && grammar_version_supported(version))
    {
        bad.push("grammar_version".into());
    }
    let metadata = &document["metadata"];
    if has_nul(&metadata["name"]) {
        bad.push("metadata.name (remove NUL)".into());
    } else if !identifier(&metadata["name"]) {
        bad.push("metadata.name".into());
    }
    if let Some(fields) = metadata.as_object() {
        for (key, value) in fields {
            let valid = match key.as_str() {
                "name" => continue,
                "rule_pack_id" => identifier(value),
                "rule_pack_version" if has_nul(value) => {
                    bad.push("metadata.rule_pack_version (remove NUL)".into());
                    continue;
                }
                "rule_pack_version" => value.as_str().is_some_and(|s| !s.trim().is_empty()),
                _ => false,
            };
            if !valid {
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
        let mut reported = HashSet::new();
        for (index, entry) in entries.iter().enumerate() {
            let Some(id) = entry
                .pointer(pointer)
                .and_then(Value::as_str)
                .filter(|s| !s.trim().is_empty())
            else {
                bad.push(format!("{list}[{index}]"));
                continue;
            };
            let duplicate = !seen.insert(id);
            if let Some(field) = history_field_with_nul(list, entry) {
                let quoted = quoted_id(id);
                let repeat = if duplicate { " (duplicate ID)" } else { "" };
                let issue = if list == "required_load_cases" {
                    let choice = if case(entry) {
                        ""
                    } else {
                        " and give one valid case choice"
                    };
                    format!("{list}[{index}] {quoted} (remove NUL from {field}{choice}){repeat}")
                } else {
                    format!("{list}[{index}].{field} {quoted} (remove NUL){repeat}")
                };
                bad.push(issue);
            } else if (!unpadded(id)
                || duplicate
                || !entry.get("name").is_none_or(identifier)
                || !readable(entry))
                && reported.insert(id)
            {
                if id.contains('\0') {
                    bad.push(format!("{list}: {}", quoted_id(id)));
                } else {
                    bad.push(format!("{list}: {id}"));
                }
            }
        }
    }
    bad
}
