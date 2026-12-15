//! Changes to shared properties, explicit local copies and existing engineering fields.
use super::{creation, record, same_stored_value, source, support, write_fields, Values};
use open_pipe_stress_canonical_json::model::{Author, Datum, Draft, Entry, Model, Record};
use std::collections::{BTreeMap, BTreeSet};

fn invalidate_weight(row: &mut Record) -> bool {
    if row.fields.remove("section_weight").is_none() {
        return false;
    }
    if row.text("bare_basis") == Some("from_section") {
        row.fields.remove("conversion_basis");
    }
    true
}

fn changed(row: &Record, values: &Values, remove: &[String], key: &str) -> bool {
    if let Some(next) = values.get(key) {
        return !row
            .entered(key)
            .is_some_and(|old| same_stored_value(old, next));
    }
    remove.iter().any(|k| k == key)
}

pub(super) fn modify(
    data: &mut Draft,
    id: &str,
    kind: &str,
    values: &Values,
    remove: &[String],
    author: Author,
    related: &mut Vec<String>,
) -> Result<BTreeMap<String, Entry>, String> {
    let row = super::choices::target(data, id, kind)?;
    let edits = |key: &str| changed(row, values, remove, key);
    let affects_weight = match kind {
        "section" => ["outside_diameter", "wall_thickness", "area"]
            .into_iter()
            .any(edits),
        "material" => edits("density"),
        "pipe" => edits("material"),
        _ => false,
    };
    for key in remove {
        let slot = row
            .fields
            .get_mut(key)
            .filter(|slot| slot.entered.is_some())
            .ok_or_else(|| format!("No entered value at {id}.{key}"))?;
        slot.entered = None;
        if slot.offered.is_none() {
            row.fields.remove(key);
        }
    }
    let entries = write_fields(row, values, author);
    if affects_weight {
        if kind == "pipe" {
            invalidate_weight(row);
        } else {
            for member in &mut data.records {
                if member.text(kind) == Some(id) && invalidate_weight(member) {
                    related.push(member.id.clone());
                }
            }
        }
    }
    Ok(entries)
}

pub(super) fn section(
    data: &mut Draft,
    target: &str,
    section: &str,
    copy: Option<(&str, usize)>,
    author: Author,
    related: &mut Vec<String>,
) -> Result<BTreeMap<String, Entry>, String> {
    let current = super::choices::target(data, target, "pipe")?;
    let selected = if let Some((local, index)) = copy {
        crate::section_bindings::detach_source(current.text("section"), section)?;
        if index > data.records.len() {
            return Err(format!("Invalid section position {index}"));
        }
        // Why: The validated pipe already refers to this section. Its quantities keep their original attributions.
        let mut private = record(data, section).unwrap().clone();
        private.id = local.into();
        private.source = source(author);
        private.kept.clear();
        data.records.insert(index, private);
        related.push(local.to_string());
        local
    } else {
        if current.text("section") != Some(section) {
            invalidate_weight(current);
        }
        section
    };
    let values = Values::from([("section".into(), Datum::Text(selected.into()))]);
    Ok(write_fields(record(data, target).unwrap(), &values, author))
}

pub(super) fn check_section(model: &Model, row: &Record) -> Result<(), String> {
    let id = row.text("section").unwrap();
    creation::section(model.get(id).unwrap())
}

fn check_incident_spans(model: &Model, node: &Record) -> Result<(), String> {
    creation::position(node)?;
    let mut incident = BTreeSet::new();
    for pipe in &model.records().records {
        if pipe.kind != "pipe" {
            continue;
        }
        if ["from_node", "to_node"]
            .iter()
            .any(|key| pipe.text(key) == Some(&node.id))
        {
            creation::span(model, pipe, true)?;
            incident.insert(pipe.id.as_str());
        }
    }
    for action in &model.records().records {
        if action.kind == "point_load"
            && action
                .text("element")
                .is_some_and(|id| incident.contains(id))
        {
            creation::point(model, action)?;
        }
    }
    Ok(())
}

pub(super) fn check(
    model: &Model,
    row: &Record,
    values: &Values,
    remove: &[String],
) -> Result<(), String> {
    let labels = ["name", "number", "notes", "tags"];
    if values
        .keys()
        .chain(remove)
        .all(|key| labels.contains(&key.as_str()))
    {
        return Ok(());
    }
    match row.kind.as_str() {
        "section" => creation::section(row),
        "material" => creation::material(row),
        "node" => check_incident_spans(model, row),
        "pipe" => creation::pipe(model, row),
        "support" => support::check(model, row),
        "intensification" => super::component::intensification(model, row),
        kind if super::component::is_component(kind) => super::component::check(model, row),
        _ => Ok(()),
    }
}
