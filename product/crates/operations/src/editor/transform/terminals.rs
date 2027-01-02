//! Locate an end on its owner first. Use the pressure region only when no owner node is placed.
use super::{Ids, Motion, Values};
use crate::editor::{
    creation,
    routing::{same_coordinates, same_position},
    write_fields,
};
use crate::geometry_operations::convert;
use open_pipe_stress_canonical_json::model::{Author, Datum, Draft, Model, Quantity, Record};
use open_pipe_stress_units::Dimension;
use std::collections::{BTreeMap, BTreeSet};

#[derive(Default)]
pub(in crate::editor) struct Links<'a> {
    pub(super) owners: BTreeSet<&'a str>,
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
        if let Some(id) = row.text("closed_end") {
            ends.entry(id).or_default().owners.insert(&row.id);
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
    pub(super) fn whole_regions<'b>(
        &'b self,
        chosen: &'b Ids,
    ) -> impl Iterator<Item = &'a [String]> + 'b {
        self.regions
            .iter()
            .filter(|region| members(region).iter().all(|id| chosen.contains(id)))
            .map(|region| members(region))
    }

    fn candidates(&self, model: &'a Model, end: &'a Record) -> BTreeSet<&'a str> {
        if let Some(node) = end.text("node") {
            return BTreeSet::from([node]);
        }
        let own: BTreeSet<_> = self.owners.iter().flat_map(|id| nodes(model, id)).collect();
        if own.iter().any(|id| located(model.get(id).unwrap())) {
            return own;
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
            // Why: A far node may not have been placed yet.
            let node = model.get(id).unwrap();
            if located(node) && same_position(end, node)? {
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

fn positioned(end: &Record) -> bool {
    XYZ.iter().any(|key| end.quantity(key).is_some())
}

fn uncertain(end: &Record) -> String {
    format!("Name the node of end {} before moving it. Its position does not identify a single destination", end.id)
}

// Why: Rotating two representations separately can give opposite rounding errors near zero.
fn follow(end: &Record, node: &Record, next: &Record, author: Author) -> Result<Values, String> {
    let mut changes = Values::new();
    // Why: Restating one axis in a different unit must not replace an end's source or pending mark.
    for (key, unchanged) in XYZ.into_iter().zip(same_coordinates(node, next)?) {
        if unchanged {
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
    let stationary = same_position(old, &next)?;
    let links = links(model);
    for row in data
        .records
        .iter_mut()
        .filter(|r| r.kind == "end" && positioned(r))
    {
        let end = model.get(&row.id).unwrap();
        let link = &links[end.id.as_str()];
        if !link.candidates(model, end).contains(id) {
            continue;
        }
        let matched = same_position(end, old)?;
        if stationary {
            // Why: Restating the node in the end's unit can make an exact comparison replace a converted one.
            if matched != same_position(end, &next)? {
                return Err(format!(
                    "Changing units would change the attachment of end {}. Name its node first",
                    end.id
                ));
            }
            continue;
        }
        if !matched {
            continue;
        }
        if link.matches(model, end)?.len() != 1 {
            return Err(uncertain(end));
        }
        write_fields(row, &follow(end, old, &next, author)?, author);
        if row != end {
            related.push(row.id.clone());
        }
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
    let mut bindings = Vec::new();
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
            if attached && end.text("element").is_some_and(|id| !selected.contains(id)) {
                return Err(format!("{} belongs to a member outside the copy", end.id));
            }
        }
        let named = end.text("node").is_some_and(|id| selected.contains(id));
        if copying && attached && end.text("node").is_some() && !named {
            return Err(format!(
                "End {} names node {} outside the copy. Check its owner and the region’s connections",
                end.id, end.text("node").unwrap()
            ));
        }
        if attached || named {
            selected.insert(id.into());
        }
        if !positioned(end) {
            continue;
        }
        let candidates = link.candidates(model, end);
        let touched = candidates.iter().any(|id| selected.contains(*id));
        if !touched && !attached {
            continue;
        }
        let mut matches = link.matches(model, end)?;
        if copying {
            // Why: A neighbour can list the original end without owning the copy.
            matches.retain(|id| selected.contains(*id));
        }
        if matches.iter().any(|id| selected.contains(*id)) {
            selected.insert(id.into());
        }
        if !matches.is_empty() && selected.contains(id) {
            bindings.push((end, matches));
        } else if !copying && owned && link.owners.iter().any(|id| !selected.contains(*id)) {
            return Err(uncertain(end));
        }
    }
    if copying {
        selected.extend(full);
    }
    destinations(model, selected, motion, author, bindings)
}

// Why: At a loop closure both nodes can move together. Moving them in different units can separate them.
fn destinations<'a>(
    model: &'a Model,
    selected: &Ids,
    motion: &Motion,
    author: Author,
    bindings: Vec<(&'a Record, Vec<&'a str>)>,
) -> Result<BTreeMap<String, Values>, String> {
    let mut positions = BTreeMap::new();
    let mut placed = BTreeMap::new();
    // Why: A node can serve both a shared terminal and a separate, explicitly owned end.
    for (_, nodes) in &bindings {
        for id in nodes {
            if placed.contains_key(id) {
                continue;
            }
            let old = model.get(id).unwrap();
            let mut new = old.clone();
            if selected.contains(*id) {
                let changes = motion.values(model, old)?;
                write_fields(&mut new, &changes, author);
                positions.insert(old.id.clone(), changes);
            }
            placed.insert(*id, new);
        }
    }
    for (_, nodes) in &bindings {
        let first = model.get(nodes[0]).unwrap();
        if nodes.len() < 2 || !nodes.iter().all(|id| selected.contains(*id)) {
            continue;
        }
        for id in &nodes[1..] {
            let old = model.get(id).unwrap();
            if same_position(old, first)? {
                let changes = follow(old, first, &placed[nodes[0]], author)?;
                let mut new = old.clone();
                write_fields(&mut new, &changes, author);
                placed.insert(*id, new);
                positions.insert(old.id.clone(), changes);
            }
        }
    }
    // Why: A joined end must follow the stored target exactly, even when the turn leaves a rounding error.
    if let Some(join) = motion.join {
        if let Some(node) = placed.get_mut(join.source.as_str()) {
            *node = model.get(&join.target).unwrap().clone();
        }
    }
    for (end, nodes) in bindings {
        let old = model.get(nodes[0]).unwrap();
        let changes = follow(end, old, &placed[nodes[0]], author)?;
        let mut result = end.clone();
        write_fields(&mut result, &changes, author);
        for node in nodes {
            if !same_position(&result, &placed[node])? {
                return Err(uncertain(end));
            }
        }
        positions.insert(end.id.clone(), changes);
    }
    Ok(positions)
}
