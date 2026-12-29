//! Replace entered values through the same declarations that govern single-record edits.
use super::*;
use open_pipe_stress_canonical_json::model::{
    definition::{Domain, MODEL},
    same_after_conversion, Quantity, Record,
};
use open_pipe_stress_units::{canonical_unit, convert_for_dimension, unit_by_symbol, Dimension};
inventory::submit! { Binding {
    module: module_path!(),
    declaration: include_str!("../../../declarations/find_and_change.json"),
    resolve: replace_matches,
} }

#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
struct Replace {
    range: Range,
    field: String,
    find: Datum,
    replace: Datum,
}

fn equivalent(domain: &Domain, value: &Datum, sought: &Datum) -> Result<bool, String> {
    let (Datum::Quantity(a), Datum::Quantity(b)) = (value, sought) else {
        return Ok(value == sought);
    };
    for name in &domain.of {
        let dim =
            Dimension::from_schema_value(name).map_err(|_| format!("Unknown dimension {name}"))?;
        let (Ok(left), Ok(right)) = (unit_by_symbol(&a.unit, dim), unit_by_symbol(&b.unit, dim))
        else {
            continue;
        };
        // Why: Legacy C and degC denote one unit, so conversion tolerance must not apply.
        if left == right {
            return Ok(a.value == b.value);
        }
        let to = canonical_unit(dim).ok_or("Missing canonical unit")?;
        let convert = |q: &Quantity, from| -> Result<f64, String> {
            let converted = convert_for_dimension(q.value, dim, from, to)
                .map_err(|_| format!("Cannot convert {}", q.unit))?;
            if !converted.is_finite()
                || converted == 0. && q.value != 0. && dim != Dimension::Temperature
            {
                return Err(format!("Cannot represent {} {}", q.value, q.unit));
            }
            Ok(converted)
        };
        return Ok(same_after_conversion(convert(a, left)?, convert(b, right)?));
    }
    Ok(false)
}

// Why: Resolve by the installed declarations, including independently supplied field edits.
fn edit(
    list: &Catalogue,
    row: &Record,
    field: &str,
    value: &Datum,
    id: String,
) -> Result<Call, String> {
    let target = &row.id;
    let kind = &row.kind;
    let values = || Values::from([(field.to_owned(), value.clone())]);
    let enter = || Arguments::Enter {
        target: target.clone(),
        values: values(),
    };
    for definition in list.operations() {
        let arguments = match &definition.effect {
            Action::Modify { records, .. }
                if records
                    .get(kind)
                    .is_some_and(|keys| keys.iter().any(|k| k == field)) =>
            {
                Arguments::Modify {
                    target: target.clone(),
                    record: Some(kind.clone()),
                    values: values(),
                    remove: None,
                }
            }
            Action::Enter { record, fields, .. }
                if record == kind && fields.iter().any(|k| k == field) =>
            {
                enter()
            }
            Action::Setting {}
                if super::super::choices::owner(field).is_ok_and(|owner| owner == kind) =>
            {
                enter()
            }
            Action::DisplayUnit {} if kind == "project" && field.starts_with("display_") => enter(),
            Action::AssignSection {} if kind == "pipe" && field == "section" => {
                let Datum::Text(section) = value else {
                    return Err(format!("Expected a section on {target}"));
                };
                Arguments::AssignSection {
                    target: target.clone(),
                    section: section.clone(),
                }
            }
            _ => continue,
        };
        return Ok(Call {
            id,
            operation: definition.name.clone(),
            arguments,
        });
    }
    Err(format!(
        "No installed direct edit for {kind}.{field} on {target}"
    ))
}

// Why: The primitive chooses which fields to change independently of the author of a direct entry.
fn only_requested_field(
    list: &Catalogue,
    model: &Model,
    field: &str,
    calls: &[Call],
) -> Result<(), String> {
    // Why: Labels cannot move an attachment or invalidate a weight.
    if matches!(field, "name" | "number" | "notes" | "tags") {
        return Ok(());
    }
    let mut staged = Editor::new(list, model.clone(), ())?;
    for call in calls {
        let (change, _) = staged.step(Author::Person, "inspect", call, None, None)?;
        let mut affected = Vec::new();
        for pair in change.records {
            let (Some(before), Some(after)) = (pair.before, pair.after) else {
                return Err(format!(
                    "{} would add or remove a record for {}",
                    call.operation, change.target
                ));
            };
            let id = &before.record.id;
            let prior = &before.record.fields;
            let next = &after.record.fields;
            for key in prior
                .keys()
                .chain(next.keys().filter(|k| !prior.contains_key(*k)))
            {
                if id == &change.target && key == field {
                    continue;
                }
                if !history::identical(prior.get(key), next.get(key)) {
                    affected.push(format!("{id}.{key}"));
                }
            }
        }
        if !affected.is_empty() {
            return Err(format!(
                "Changing {}.{field} also changes {}. Use {} directly to make that edit.",
                change.target,
                affected.join(", "),
                call.operation
            ));
        }
    }
    Ok(())
}

fn replace_matches(
    list: &Catalogue,
    model: &Model,
    input: ExpansionInput<'_>,
) -> Result<Expansion, String> {
    let Replace {
        range,
        field,
        find,
        replace,
    } = input.decode()?;
    if field == "kept" || field.starts_with("kept.") || field.starts_with("kept[") {
        return Err("Cannot change a kept attribute".into());
    }
    let ids = match range {
        Range::Records(ids) => ids,
        Range::ByAttribute { kept } => model
            .records()
            .records
            .iter()
            .filter(|row| {
                row.kept
                    .iter()
                    .any(|a| a.key == kept.name && a.bytes == kept.text.as_bytes())
            })
            .map(|row| row.id.clone())
            .collect(),
    };
    if ids.is_empty() {
        return Err("No records match the kept attribute".into());
    }
    if ids.first().map(String::as_str) != Some(input.target) {
        return Err("Target must be the first selected record".into());
    }
    let mut calls = Vec::new();
    let mut selection: Vec<_> = ids
        .iter()
        .map(|id| Selection::Record { record: id.clone() })
        .collect();
    for (i, id) in ids.iter().enumerate() {
        let row = model
            .get(id)
            .ok_or_else(|| format!("Unknown record {id}"))?;
        let Some(value) = row.entered(&field) else {
            continue;
        };
        let domain_name = &MODEL.records[&row.kind].fields[&field];
        let domain = &MODEL.types[domain_name];
        if !equivalent(domain, value, &find)? {
            continue;
        }
        // Why: The project reports moments about a node without attaching anything to it.
        let reporting_reference = row.kind == "project" && field == "moment_reference";
        if !reporting_reference
            && matches!(
                domain_name.as_str(),
                "node_ref" | "element_ref" | "replaced_span" | "ends"
            )
        {
            return Err(format!(
                "Cannot change connectivity through {}.{field} on {id}. Use a connection edit.",
                row.kind
            ));
        }
        if !domain.accepts_literal(&replace) {
            return Err(format!("Invalid replacement for {id}.{field}"));
        }
        selection.push(Selection::Match {
            record: id.clone(),
            field: field.clone(),
            value: value.clone(),
        });
        // Why: Keep every match in the preview, but an unchanged assignment rejects a redundant write.
        let call = edit(list, row, &field, &replace, format!("{}-{i}", input.id))?;
        if !super::super::same_stored_value(value, &replace) {
            calls.push(call);
        }
    }
    if selection.len() == ids.len() {
        return Err(format!("No match for {field}"));
    }
    if calls.is_empty() {
        return Err("All matches already hold the replacement".into());
    }
    only_requested_field(list, model, &field, &calls)?;
    Ok(Expansion {
        retain: &["field", "find", "replace"],
        calls,
        selection,
    })
}
