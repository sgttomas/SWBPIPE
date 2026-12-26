//! A position locates an end on its own member. Only an end without an
//! owner needs the members of its pressure regions to locate it.
use super::{Ids, Motion, Values};
use crate::editor::{creation, routing::same_position, write_fields};
use crate::geometry_operations::convert;
use open_pipe_stress_canonical_json::model::{Author, Datum, Draft, Model, Quantity, Record};
use open_pipe_stress_units::Dimension;
use std::collections::{BTreeMap, BTreeSet};

#[derive(Default)]
pub(in crate::editor) struct Links<'a> {
    owners: BTreeSet<&'a str>,
    regions: Vec<&'a Record>,
}

pub(in crate::editor) fn links(model: &Model) -> BTreeMap<&str, Links<'_>> {
    let mut ends = BTreeMap::<&str, Links>::new();
    for row in &model.records().records {
        if row.kind == "end" {
            ends.entry(&row.id)
                .or_default()
                .owners
                .extend(row.text("element"));
        }
        for id in row.list("ends").unwrap_or_default() {
            ends.entry(id).or_default().owners.insert(&row.id);
        }
        for id in row.list("terminals").unwrap_or_default() {
            ends.entry(id).or_default().regions.push(row);
        }
    }
    ends
}

fn members(region: &Record) -> &[String] {
    region.list("members").unwrap_or_default()
}

pub(in crate::editor) fn nodes<'a>(model: &'a Model, id: &str) -> impl Iterator<Item = &'a str> {
    let member = model.get(id).unwrap();
    let span = member
        .text("replaces_span")
        .map_or(member, |id| model.get(id).unwrap());
    ["from_node", "to_node", "branch_node", "run_node"]
        .into_iter()
        .filter_map(|key| span.text(key))
}

impl<'a> Links<'a> {
    fn candidates(&self, model: &'a Model, end: &'a Record) -> BTreeSet<&'a str> {
        if let Some(node) = end.text("node") {
            return BTreeSet::from([node]);
        }
        if !self.owners.is_empty() {
            return self.owners.iter().flat_map(|id| nodes(model, id)).collect();
        }
        self.regions
            .iter()
            .flat_map(|r| members(r))
            .flat_map(|id| nodes(model, id))
            .collect()
    }

    pub(in crate::editor) fn matches(
        &self,
        model: &'a Model,
        end: &'a Record,
    ) -> Result<Vec<&'a str>, String> {
        let mut found = Vec::new();
        for id in self.candidates(model, end) {
            if same_position(end, model.get(id).unwrap())? {
                found.push(id);
            }
        }
        Ok(found)
    }
}

const XYZ: [&str; 3] = ["x", "y", "z"];

fn located(row: &Record) -> bool {
    XYZ.iter().all(|key| row.quantity(key).is_some())
}

fn uncertain(end: &Record) -> String {
    format!("Name the node of end {} before moving it. Its position does not identify a single destination", end.id)
}

// Why: Rotating two representations separately can give opposite rounding errors near zero.
fn follow(end: &Record, node: &Record, next: &Record, author: Author) -> Result<Values, String> {
    let mut changes = Values::new();
    for key in XYZ {
        if node.quantity(key) == next.quantity(key) {
            continue;
        }
        let q = next
            .quantity(key)
            .ok_or_else(|| creation::missing(next, key))?;
        let unit = end.quantity(key).unwrap().unit.clone();
        let value = convert(q.value, &q.unit, &unit, Dimension::Length).map_err(|e| e.message)?;
        changes.insert(key.into(), Datum::Quantity(Quantity { value, unit }));
    }
    let mut result = end.clone();
    write_fields(&mut result, &changes, author);
    if !same_position(&result, next)? {
        return Err(uncertain(end));
    }
    Ok(changes)
}

pub(in crate::editor) fn move_node(
    model: &Model,
    data: &mut Draft,
    id: &str,
    author: Author,
    related: &mut Vec<String>,
) -> Result<(), String> {
    let old = model.get(id).unwrap();
    if !located(old) {
        return Ok(());
    }
    let next = data
        .records
        .iter()
        .find(|row| row.id == id)
        .unwrap()
        .clone();
    if XYZ
        .iter()
        .all(|key| old.quantity(key) == next.quantity(key))
    {
        return Ok(());
    }
    let links = links(model);
    for row in data
        .records
        .iter_mut()
        .filter(|r| r.kind == "end" && located(r))
    {
        let end = model.get(&row.id).unwrap();
        let link = &links[end.id.as_str()];
        if !link.candidates(model, end).contains(id) || !same_position(end, old)? {
            continue;
        }
        if link.matches(model, end)?.len() != 1 {
            return Err(uncertain(end));
        }
        write_fields(row, &follow(end, old, &next, author)?, author);
        related.push(row.id.clone());
    }
    Ok(())
}

pub(super) fn select(
    model: &Model,
    selected: &mut Ids,
    copying: bool,
    motion: &Motion,
    author: Author,
) -> Result<BTreeMap<String, Values>, String> {
    let mut positions = BTreeMap::new();
    let chosen = |region: &Record| {
        members(region)
            .iter()
            .filter(|id| selected.contains(*id))
            .count()
    };
    let mut full = Ids::new();
    for region in model
        .records()
        .records
        .iter()
        .filter(|r| r.kind == "pressure_region")
    {
        let count = chosen(region);
        if count == 0 {
            continue;
        }
        if count == members(region).len() {
            full.insert(region.id.clone());
        } else if copying {
            return Err(format!(
                "Include the complete pressure region {} when copying",
                region.id
            ));
        }
    }
    for (id, link) in links(model) {
        let end = model.get(id).unwrap();
        let owned = link.owners.iter().any(|id| selected.contains(*id));
        let whole = link.regions.iter().any(|r| full.contains(&r.id));
        let attached = owned || whole;
        if copying {
            if !attached && (!link.owners.is_empty() || !link.regions.is_empty()) {
                continue;
            }
            if attached && link.owners.iter().any(|id| !selected.contains(*id)) {
                return Err(format!("{} belongs to a member outside the copy", end.id));
            }
        }
        let named = end.text("node").is_some_and(|id| selected.contains(id));
        if attached || named {
            selected.insert(id.into());
        }
        if !located(end)
            && (end.text("node").is_some() || !XYZ.iter().any(|key| end.quantity(key).is_some()))
        {
            continue;
        }
        let candidates = link.candidates(model, end);
        let touched = candidates.iter().any(|id| selected.contains(*id));
        if !touched && !attached {
            continue;
        }
        let matches = link.matches(model, end)?;
        let mut destination = None;
        for node in &matches {
            let old = model.get(node).unwrap();
            let mut next = old.clone();
            if selected.contains(*node) {
                selected.insert(id.into());
                write_fields(&mut next, &motion.values(model, old)?, author);
            }
            let changes = follow(end, old, &next, author)?;
            if destination.as_ref().is_some_and(|prior| prior != &changes) {
                return Err(uncertain(end));
            }
            destination = Some(changes);
        }
        if let Some(changes) = destination {
            if selected.contains(id) {
                positions.insert(id.into(), changes);
            }
        } else if owned && link.owners.iter().any(|id| !selected.contains(*id)) {
            return Err(uncertain(end));
        }
    }
    if copying {
        selected.extend(full);
    }
    Ok(positions)
}
