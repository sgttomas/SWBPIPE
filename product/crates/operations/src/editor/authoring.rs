//! Edit records on the private batch copy, including a load's case membership.
use super::{record, source, value, write_fields, ModelEdit, Values};
use open_pipe_stress_canonical_json::model::{
    Author, Confirmation, Datum, Draft, Entry, Field, Model, Record,
};
use std::collections::BTreeMap;

#[derive(Default)]
pub(super) struct Transfers {
    pub copies: BTreeMap<String, String>,
    pub replaced: Vec<(String, &'static str)>,
    pub preserved: Vec<(String, String)>,
}

pub(super) struct Effect {
    pub transfers: Transfers,
    pub entries: BTreeMap<String, Entry>,
    pub related: Vec<String>,
    pub corrected: Vec<String>,
}

pub(super) fn extend_lists(
    row: &mut Record,
    keys: &[&str],
    author: Author,
    extend: impl Fn(&[String]) -> Vec<String>,
) {
    let mut values = Values::new();
    for &key in keys {
        if let Some(old) = row.list(key) {
            let updated = extend(old);
            if updated != old {
                values.insert(key.into(), Datum::List(updated));
            }
        }
    }
    write_fields(row, &values, author);
    if let Some(Datum::List(list)) = row
        .fields
        .get_mut("resisted_loads")
        .and_then(|f| f.offered.as_mut())
    {
        *list = extend(list);
    }
}

fn load_case<'a>(data: &'a mut Draft, case: &str) -> Result<&'a mut Record, String> {
    record(data, case)
        .filter(|row| row.kind == "case")
        .ok_or_else(|| format!("Unknown case {case}"))
}

fn holds(case: &Record, load: &str) -> bool {
    case.list("loads")
        .is_some_and(|loads| loads.iter().any(|id| id == load))
}

fn release(data: &mut Draft, cases: &[String], load: &str, author: Author) -> Result<(), String> {
    for case in cases {
        let row = load_case(data, case)?;
        if !holds(row, load) {
            return Err(format!("Case {case} does not contain {load}"));
        }
        // Why: A case can only have its snubbers resist, or be offered, loads that it uses.
        extend_lists(row, &["loads", "resisted_loads"], author, |ids| {
            ids.iter().filter(|id| *id != load).cloned().collect()
        });
    }
    let missed: Vec<_> = data
        .records
        .iter()
        .filter(|row| row.kind == "case" && holds(row, load))
        .map(|row| row.id.as_str())
        .collect();
    if !missed.is_empty() {
        return Err(format!(
            "Load {load} is still used by {}. To delete it, name every case that uses it",
            missed.join(", ")
        ));
    }
    let concerned = data.records.iter().find(|row| {
        row.kind == "intended_finding"
            && row
                .list("concerning")
                .is_some_and(|ids| ids.iter().any(|id| id == load))
    });
    match concerned {
        Some(finding) => Err(format!(
            "Load {load} cannot be deleted while the intended finding {} concerns it",
            finding.id
        )),
        None => Ok(()),
    }
}

fn attach(data: &mut Draft, case: &str, target: &str, author: Author) -> Result<(), String> {
    let row = load_case(data, case)?;
    let mut loads = row.list("loads").unwrap_or_default().to_vec();
    loads.push(target.to_owned());
    let update = Values::from([("loads".into(), Datum::List(loads))]);
    write_fields(row, &update, author);
    Ok(())
}

fn release_members(data: &mut Draft, line: &str, remaining: &[String], related: &mut Vec<String>) {
    for member in &mut data.records {
        if member.text("line") == Some(line) && !remaining.contains(&member.id) {
            member.fields.remove("line");
            related.push(member.id.clone());
        }
    }
}

fn remove_terms(data: &mut Draft, combination: &str, related: &mut Vec<String>) {
    data.records.retain(|row| {
        if row.kind == "term" && row.text("combination") == Some(combination) {
            related.push(row.id.clone());
            return false;
        }
        true
    });
}

pub(super) fn clear_entry(row: &mut Record, key: &str) -> bool {
    let Some(field) = row.fields.get_mut(key) else {
        return false;
    };
    let changed = field.entered.take().is_some();
    if field.offered.is_none() {
        row.fields.remove(key);
    }
    changed
}

pub(super) fn edit(
    original: &Model,
    data: &mut Draft,
    target: &str,
    edit: ModelEdit<'_>,
    author: Author,
    id: &str,
) -> Result<Effect, String> {
    let mut transfers = Transfers::default();
    let mut related = Vec::new();
    let mut corrected = Vec::new();
    let entries = match edit {
        ModelEdit::Create(kind, position, values, case, unanswered, carried) => {
            if position > data.records.len() {
                return Err(format!(
                    "Record position {position} is past the end of the model"
                ));
            }
            let mut row = Record {
                id: target.into(),
                kind: kind.into(),
                source: source(author),
                fields: BTreeMap::new(),
                kept: Vec::new(),
            };
            let mut entries = write_fields(&mut row, values, author);
            if let Some(field) = unanswered {
                let offered = super::inputs::behaviour_offer(original, &row)?;
                row.fields.insert(
                    field.into(),
                    Field {
                        entered: None,
                        offered: Some(offered),
                    },
                );
            }
            for field in carried.unwrap_or_default() {
                let entry = super::sources::at_start(original, &row, field, author)?;
                row.fields.insert(
                    field.clone(),
                    Field {
                        entered: Some(entry.clone()),
                        offered: None,
                    },
                );
                entries.insert(field.clone(), entry);
            }
            if let Some(case) = case {
                attach(data, case, target, author)?;
                related.push(case.to_owned());
            }
            data.records.insert(position, row);
            entries
        }
        ModelEdit::Delete(kind, cases) => {
            let index = data
                .records
                .iter()
                .position(|row| row.id == target && row.kind == kind)
                .ok_or_else(|| format!("Unknown {kind} {target}"))?;
            if super::catalogue::is_load(kind) {
                release(data, cases, target, author)?;
            }
            related.extend_from_slice(cases);
            data.records.remove(index);
            if super::component::is_component(kind) {
                data.records.retain(|row| {
                    if row.kind == "intensification" && row.text("element") == Some(target) {
                        related.push(row.id.clone());
                        return false;
                    }
                    true
                });
            }
            if kind == "pipe" {
                if let Some(pair) = data.records.iter().find(|record| {
                    record.kind == "intensification" && record.text("element") == Some(target)
                }) {
                    return Err(format!(
                        "Pipe {target} still carries intensification {}",
                        pair.id
                    ));
                }
            }
            if kind == "line" {
                release_members(data, target, &[], &mut related);
            } else if kind == "combination" {
                remove_terms(data, target, &mut related);
            }
            if kind == "pipe" || super::component::is_component(kind) {
                for line in data.records.iter_mut().filter(|row| row.kind == "line") {
                    let mut members = line.list("elements").unwrap_or_default().to_vec();
                    if crate::model_data_authoring::remove_member(&mut members, target) {
                        let change = Values::from([("elements".into(), Datum::List(members))]);
                        write_fields(line, &change, author);
                        related.push(line.id.clone());
                    }
                }
            }
            BTreeMap::new()
        }
        ModelEdit::Modify(kind, values, remove) => {
            let written =
                super::fields::modify(data, target, kind, values, remove, author, &mut related)?;
            if kind == "node" {
                super::transform::terminals::move_node(
                    original,
                    data,
                    target,
                    author,
                    &mut related,
                )?;
            }
            written
        }
        ModelEdit::Reconnect(connection) => connection.reconnect(original, data, target, author)?,
        ModelEdit::Corner(corner, radius) => {
            corner.insert(data, target, author, &mut related, radius)?
        }
        ModelEdit::Split(plan) => {
            plan.insert(original, data, target, author, &mut related, &mut transfers)?
        }
        ModelEdit::Transform(run, motion) => {
            let written = run.apply(
                original, data, target, author, &mut related, motion, &mut transfers,
            )?;
            corrected = written.1;
            written.0
        }
        ModelEdit::Section(section, copy) => {
            if let Some((local, _)) = copy {
                transfers.copies.insert(section.into(), local.into());
            }
            super::fields::section(data, target, section, copy, author, &mut related)?
        }
        ModelEdit::Set(kind, values) => {
            let row = super::choices::target(data, target, kind)?;
            let (field, next) = values.first_key_value().unwrap();
            if row
                .entered(field)
                .is_some_and(|old| super::same_stored_value(old, next))
            {
                return Err(format!("Unchanged setting {target}.{field}"));
            }
            write_fields(row, values, author)
        }
        ModelEdit::Clear(kind, key) => {
            let row = super::choices::target(data, target, kind)?;
            if !clear_entry(row, key) {
                return Err(format!("No entered setting {target}.{key}"));
            }
            BTreeMap::new()
        }
        ModelEdit::ClearFields(kind, keys) => {
            let row = super::choices::target(data, target, kind)?;
            let mut changed = false;
            for key in keys {
                changed |= clear_entry(row, key);
            }
            if !changed {
                return Err(format!("No selected fields on {target}"));
            }
            BTreeMap::new()
        }
        ModelEdit::Weight(field, basis, gravity) => {
            let row = record(data, target).ok_or_else(|| format!("Unknown record {target}"))?;
            let fields = super::choices::weight_choice(original, row, field, basis, gravity)?;
            // Why: The conversion basis describes the selected source, even when two sources have the same dimension.
            if row.text("bare_basis") != Some(basis) {
                row.fields.remove("conversion_basis");
                transfers.replaced.push((row.id.clone(), "conversion_basis"));
            }
            write_fields(row, &fields, author)
        }
        ModelEdit::Enter(kind, values, require_change) => {
            let row = record(data, target).ok_or_else(|| format!("Unknown record {target}"))?;
            if row.kind != kind {
                return Err(format!("{} is not a {kind}", row.id));
            }
            if require_change
                && values.iter().all(|(key, next)| {
                    row.entered(key)
                        .is_some_and(|previous| super::same_stored_value(previous, next))
                })
            {
                return Err(format!("Unchanged {kind} {target}"));
            }
            let replacing_members = kind == "line" && row.list("elements").is_some();
            let entries = write_fields(row, values, author);
            if replacing_members {
                if let Some(Datum::List(members)) = values.get("elements") {
                    release_members(data, target, members, &mut related);
                }
            }
            entries
        }
        ModelEdit::Note(field, note) => {
            let row = record(data, target).ok_or_else(|| format!("Unknown record {target}"))?;
            let entry = value(row, field)?;
            entry.source.note = note.map(String::from);
            BTreeMap::from([(field.into(), entry.clone())])
        }
        ModelEdit::Confirm(field) => {
            let row = record(data, target).ok_or_else(|| format!("Unknown record {target}"))?;
            let entry = value(row, field)?;
            if entry.source.pending && author == Author::Person {
                entry.source.pending = false;
                entry.source.confirmation = Some(Confirmation {
                    by: author,
                    change: id.to_owned(),
                });
            }
            BTreeMap::from([(field.into(), entry.clone())])
        }
    };
    Ok(Effect {
        transfers,
        entries,
        related,
        corrected,
    })
}
