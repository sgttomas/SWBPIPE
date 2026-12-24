//! Transform a selected run once per shared node. Derive attachment
//! membership from the original document before changing any references.
mod beside;
mod joined;
mod motion;
mod weight;
use super::{catalogue::identified, component, creation, fields, source, write_fields, Values};
use crate::load_state_authoring::explicit_weight;
pub(super) use motion::Motion;
use open_pipe_stress_canonical_json::model::{
    definition::{Form, MODEL},
    Author, Datum, Draft, Entry, Model, Origin, Quantity, Record,
};
use open_pipe_stress_units::Dimension;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::{BTreeMap, BTreeSet};
pub(super) use weight::{divide, relied, settle, swung, turned, Reliance};

type Names = BTreeMap<String, String>;
type Ids = BTreeSet<String>;

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum RunMode {
    InPlace,
    Copy,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Run {
    pub mode: RunMode,
    pub pipes: Vec<String>,
    pub transform: Value,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub identities: Option<Names>,
}

impl Run {
    pub(super) fn check(&self, target: &str) -> Result<Motion<'_>, String> {
        if self.pipes.first().map(String::as_str) != Some(target) {
            return Err("The target must be the first pipe in the selection".into());
        }
        let mut seen = BTreeSet::new();
        for id in &self.pipes {
            if !identified(id) || !seen.insert(id) {
                return Err(format!("Blank, padded or repeated pipe {id}"));
            }
        }
        if (self.mode == RunMode::Copy) != self.identities.is_some() {
            return Err("Supply new identities only when copying a run".into());
        }
        if let Some(map) = &self.identities {
            let mut distinct = BTreeSet::new();
            for (old, new) in map {
                if !identified(old) || !identified(new) || !distinct.insert(new) {
                    return Err(format!(
                        "Give distinct, unpadded copy identities for {old} and {new}"
                    ));
                }
            }
        }
        Motion::resolve(&self.transform)
    }

    fn selection(&self, model: &Model) -> Result<Ids, String> {
        let mut names = Ids::new();
        for id in &self.pipes {
            let pipe = model
                .get(id)
                .filter(|r| ["pipe", "bend"].contains(&r.kind.as_str()))
                .ok_or_else(|| format!("Unknown pipe or bend {id}"))?;
            if pipe.kind == "bend" && self.mode == RunMode::Copy {
                return Err(format!("A copy cannot include bend {id} yet"));
            }
            component::check_span(model, pipe)?;
            names.insert(id.clone());
            for key in ["centre", "tangent"] {
                names.extend(pipe.text(key).map(String::from));
            }
            for key in ["from_node", "to_node"] {
                names.insert(pipe.text(key).unwrap().into());
            }
        }
        if let Some(map) = &self.identities {
            if !map.keys().eq(names.iter()) {
                return Err(
                    "The copy map must name each selected pipe and endpoint exactly once".into(),
                );
            }
        }
        Ok(names)
    }

    pub(super) fn apply(
        &self,
        model: &Model,
        data: &mut Draft,
        target: &str,
        author: Author,
        related: &mut Vec<String>,
        movement: Motion<'_>,
    ) -> Result<(BTreeMap<String, Entry>, Vec<String>), String> {
        let mut selected = self.selection(model)?;
        let mut copies = self.identities.clone().unwrap_or_default();
        let mut used = data.identities();
        for name in copies.values() {
            if !used.insert(name.clone()) {
                return Err(format!("Copy identity {name} is already in use"));
            }
        }
        let copying = self.mode == RunMode::Copy;
        let prefix = copies.get(target).map_or(target, |v| v).to_owned();
        let mut reserve = |old: &str| {
            let mut name = format!("{prefix}:{old}");
            while used.contains(&name) {
                name.push(':');
            }
            used.insert(name.clone());
            name
        };
        let shared = attachments(model, &mut selected, copying)?;
        let mut edits = BTreeMap::new();
        let mut retained = BTreeMap::new();
        for row in &data.records {
            if selected.contains(&row.id) {
                let changes = movement.values(model, row)?;
                if copying || (shared.contains(&row.id) && !changes.is_empty()) {
                    copies
                        .entry(row.id.clone())
                        .or_insert_with(|| reserve(&row.id));
                }
                edits.insert(row.id.clone(), changes);
                continue;
            }
            if ![
                "wind_load",
                "seismic_load",
                "temperature_load",
                "weight_load",
                "pressure_load",
            ]
            .contains(&row.kind.as_str())
            {
                continue;
            }
            let (chosen, other) = targets(row, &selected);
            if chosen.is_empty() {
                continue;
            }
            let mut changes = movement.values(model, row)?;
            if copying || (!changes.is_empty() && !other.is_empty()) {
                copies.insert(row.id.clone(), reserve(&row.id));
                changes.extend(chosen);
                if !copying {
                    retained.insert(row.id.clone(), other);
                }
            }
            edits.insert(row.id.clone(), changes);
        }

        let mut entries = BTreeMap::new();
        let mut added = Vec::new();
        for row in &mut data.records {
            if let Some(mut changes) = edits.remove(&row.id) {
                remap(row, &mut changes, &copies);
                if let Some(id) = copies.get(&row.id) {
                    let mut next = if copying {
                        duplicate(row, id, author)
                    } else {
                        super::split::continuation(row, id, author)
                    };
                    write_part(&mut next, changes, author);
                    added.push(next);
                    if let Some(kept) = retained.remove(&row.id) {
                        write_part(row, kept, author);
                    }
                } else {
                    let written = write_fields(row, &changes, author);
                    if row.id == target {
                        entries = written;
                    }
                }
            }
            if ["case", "line"].contains(&row.kind.as_str()) {
                super::authoring::extend_lists(
                    row,
                    &["elements", "loads", "resisted_loads", "pressure_regions"],
                    author,
                    |items| {
                        let mut list = items.to_vec();
                        list.extend(items.iter().filter_map(|id| copies.get(id).cloned()));
                        list
                    },
                );
            }
        }
        data.records.extend(added);
        let mut corrected = Vec::new();
        if !copying {
            // Why: Advice about a weight on a component would only lead to the refusal of the turn itself.
            corrected = weight::neighbours(&movement, model, data, &selected, author)
                .map_err(|reason| self.beside(model, None, &movement).err().unwrap_or(reason))?;
            // Why: The motion also turned these into their new axes. Nobody edited them.
            let rows = data.records.iter().filter(|r| selected.contains(&r.id));
            let weights = rows.filter(|r| explicit_weight(r) && !copies.contains_key(&r.id));
            corrected.extend(weights.map(|r| r.id.clone()));
        }
        self.stations(model, data, author)?;
        for row in &data.records {
            if row.id != target && model.get(&row.id) != Some(row) {
                related.push(row.id.clone());
            }
        }
        Ok((entries, corrected))
    }

    fn stations(&self, before: &Model, data: &mut Draft, author: Author) -> Result<(), String> {
        let updated: BTreeMap<_, _> = data.records.iter().map(|r| (r.id.as_str(), r)).collect();
        let mut members = BTreeMap::new();
        for id in &self.pipes {
            let name = self.identities.as_ref().map_or(id, |map| &map[id]);
            members.insert(name.as_str(), before.get(id).unwrap());
        }
        // Why: A joint spans the pipe that it replaces, so a load at its far end follows the same length.
        let joints = data.records.iter().filter_map(|row| {
            let (name, previous) = members.get_key_value(row.text("replaces_span")?)?;
            Some((row.id.as_str(), (*name, *previous)))
        });
        let joints: BTreeMap<_, _> = joints.collect();
        let mut corrections = Vec::new();
        for (index, row) in data.records.iter().enumerate() {
            let Some(member) = row.text("element") else {
                continue;
            };
            let joint = joints.get(member);
            let own = members.get(member).map(|previous| (member, *previous));
            let Some((member, previous)) = own.or(joint.copied()) else {
                continue;
            };
            let current = updated[member];
            let a = before.get(previous.text("from_node").unwrap()).unwrap();
            let b = before.get(previous.text("to_node").unwrap()).unwrap();
            let c = updated[current.text("from_node").unwrap()];
            let d = updated[current.text("to_node").unwrap()];
            // Why: Nothing limits a load on a joint, so one that does not fit its span stays as entered.
            if joint.is_some() {
                let fits = ["distance", "end", "start"].iter().all(|key| {
                    row.quantity(key).is_none_or(|q| {
                        creation::distance(a, b, &q.unit).is_ok_and(|length| q.value <= length)
                    })
                });
                if !fits || super::load::interval(before, previous, row).is_err() {
                    continue;
                }
            }
            let mut edits = Values::new();
            let mut shifted_end = None;
            let metres =
                |q: &Quantity| crate::quantity_value_in_unit(q, "m", Dimension::Length).unwrap();
            for key in ["distance", "end", "start"] {
                if let Some(q) = row.quantity(key) {
                    // Why: A distance along a bend follows its arc, measured as the later check does.
                    let reach = |member: &Record, from: &Record, to: &Record| {
                        if member.kind == "bend" {
                            creation::arc(member, || creation::chord(from, to), &q.unit)
                        } else {
                            creation::distance(from, to, &q.unit).map(Some)
                        }
                    };
                    let (Some(original), Some(length)) =
                        (reach(previous, a, b)?, reach(current, c, d)?)
                    else {
                        continue;
                    };
                    if q.value > original {
                        return Err(format!(
                            "{}.{key} lies beyond the original {}",
                            row.id, previous.kind
                        ));
                    }
                    // Why: The stored endpoints of a rigid turn may measure a rounding step shorter or longer.
                    // Why: Moving the far bound alone could collapse or invert a narrow interval.
                    if q.value == original
                        || q.value > length
                        || shifted_end.is_some_and(|limit| metres(q) >= limit)
                    {
                        let value = length - (original - q.value);
                        let mut adjusted = Quantity {
                            value,
                            unit: q.unit.clone(),
                        };
                        if key == "end" {
                            shifted_end = Some(metres(&adjusted));
                        } else if let Some(limit) = shifted_end {
                            // Why: Different units can round the two bounds of a valid interval onto one station.
                            if metres(&adjusted) >= limit {
                                let bound = Quantity {
                                    value: limit.next_down(),
                                    unit: "m".into(),
                                };
                                let upper = crate::quantity_value_in_unit(
                                    &bound,
                                    &q.unit,
                                    Dimension::Length,
                                )
                                .unwrap_or(length);
                                adjusted.value = upper.min(length);
                                // Why: The nearest representable value in the start unit may still round to the end in metres.
                                if metres(&adjusted) >= limit {
                                    adjusted.value = adjusted.value.next_down();
                                }
                            }
                        }
                        edits.insert(key.into(), Datum::Quantity(adjusted));
                    }
                }
            }
            if !edits.is_empty() {
                // Why: Moving the bounds must not turn an originally empty interval into a valid load.
                super::load::interval(before, previous, row)?;
                corrections.push((index, edits));
            }
        }
        for (index, edits) in corrections {
            write_fields(&mut data.records[index], &edits, author);
        }
        Ok(())
    }

    pub(super) fn beside(
        &self,
        before: &Model,
        after: Option<&Model>,
        movement: &Motion<'_>,
    ) -> Result<(), String> {
        if self.mode == RunMode::Copy {
            return Ok(());
        }
        beside::check(self, movement, before, after)
    }

    pub(super) fn joined(
        &self,
        before: &Model,
        after: &Model,
        movement: &Motion<'_>,
    ) -> Result<(), String> {
        if self.mode == RunMode::Copy {
            return Ok(());
        }
        joined::check(self, movement, before, after)
    }

    pub(super) fn verify(&self, model: &Model, related: &[String]) -> Result<(), String> {
        for id in &self.pipes {
            let name = self.identities.as_ref().map_or(id, |map| &map[id]);
            let span = model.get(name).unwrap();
            component::check_span(model, span)?;
            for item in &model.records().records {
                if item.text("replaces_span") == Some(name)
                    && item.text("from_node").is_some()
                    && item.text("to_node").is_some()
                {
                    super::joint::check(model, item)?;
                }
                if item.kind == "distributed_load" && item.text("element") == Some(name) {
                    super::load::interval(model, span, item)?;
                }
            }
        }
        for id in related {
            let row = model.get(id).unwrap();
            if row.kind == "node" {
                fields::check_incident_spans(model, row)?;
            }
        }
        Ok(())
    }
}

fn linked(row: &Record, key: &str, selected: &Ids) -> bool {
    row.text(key).is_some_and(|id| selected.contains(id))
}

fn attachments(model: &Model, selected: &mut Ids, copying: bool) -> Result<Ids, String> {
    let rows = &model.records().records;
    for row in rows {
        if linked(row, "replaces_span", selected) {
            selected.insert(row.id.clone());
        }
    }
    let mut shared = Ids::new();
    let mut original_frames = Ids::new();
    let mut joint_parts = Ids::new();
    for row in rows {
        if row.kind == "expansion_joint" {
            let parts = if selected.contains(&row.id) {
                &mut joint_parts
            } else {
                &mut original_frames
            };
            for name in ["end_i_axes", "end_j_axes", "joint_axes"] {
                if let Some(id) = row.text(name) {
                    parts.insert(id.into());
                }
            }
            parts.extend(row.list("rods").unwrap_or_default().iter().cloned());
        }
        if row.kind == "end" {
            continue;
        }
        if linked(row, "element", selected) || linked(row, "node", selected) {
            selected.insert(row.id.clone());
        }
    }
    shared.extend(joint_parts.intersection(&original_frames).cloned());
    selected.extend(joint_parts);
    for row in rows {
        if linked(row, "support", selected) {
            selected.insert(row.id.clone());
        }
    }
    terminals(model, selected, copying)?;
    Ok(shared)
}

fn terminals(model: &Model, selected: &mut Ids, copying: bool) -> Result<(), String> {
    let rows = &model.records().records;
    let mut owners: BTreeMap<&str, Vec<&Record>> = BTreeMap::new();
    let mut regions: BTreeMap<&str, Vec<&Record>> = BTreeMap::new();
    for member in rows {
        for end in member.list("ends").unwrap_or_default() {
            owners.entry(end).or_default().push(member);
        }
        if let Some(ids) = member.list("members") {
            let included = ids.iter().any(|id| selected.contains(id));
            if included && ids.iter().all(|id| selected.contains(id)) {
                if copying {
                    selected.insert(member.id.clone());
                }
                selected.extend(member.list("terminals").unwrap_or_default().iter().cloned());
            } else if copying && included {
                return Err(format!(
                    "Include the complete pressure region {} when copying",
                    member.id
                ));
            } else {
                // Why: An unselected region can still have a terminal on a node shared with the run.
                for end in member.list("terminals").unwrap_or_default() {
                    regions
                        .entry(end)
                        .or_default()
                        .extend(ids.iter().map(|id| model.get(id).unwrap()));
                }
            }
        }
    }
    for end in rows.iter().filter(|row| row.kind == "end") {
        let members = owners.entry(&end.id).or_default();
        if let Some(id) = end.text("element") {
            members.push(model.get(id).unwrap());
        }
        if members.iter().any(|r| selected.contains(&r.id)) {
            selected.insert(end.id.clone());
        }
        if selected.contains(&end.id) {
            if copying && end.text("element").is_some_and(|id| !selected.contains(id)) {
                return Err(format!("{} belongs to a member outside the copy", end.id));
            }
            continue;
        }
        if copying && (!members.is_empty() || regions.contains_key(end.id.as_str())) {
            continue;
        }
        if end.text("node").is_some() {
            if linked(end, "node", selected) {
                selected.insert(end.id.clone());
            }
            continue;
        }
        for member in members
            .iter()
            .chain(regions.get(end.id.as_str()).into_iter().flatten())
        {
            let span = member
                .text("replaces_span")
                .map_or(*member, |id| model.get(id).unwrap());
            for key in ["from_node", "to_node", "branch_node", "run_node"] {
                if let Some(node) = span.text(key) {
                    if selected.contains(node)
                        && super::routing::same_position(end, model.get(node).unwrap())?
                    {
                        selected.insert(end.id.clone());
                    }
                }
            }
        }
    }
    Ok(())
}

fn write_part(row: &mut Record, mut changes: Values, author: Author) {
    // Why: A subset without these targets is different from an explicit choice of no exposure.
    for key in ["elements", "spans", "regions"] {
        if let Some(Datum::List(subset)) = changes.get(key) {
            if subset.is_empty() && row.list(key).is_some_and(|old| !old.is_empty()) {
                changes.remove(key);
                row.fields.remove(key);
            }
        }
    }
    write_fields(row, &changes, author);
}

fn targets(row: &Record, selected: &Ids) -> (Values, Values) {
    let mut chosen = Values::new();
    let mut other = Values::new();
    let mut active = false;
    let mut rest = false;
    for key in ["elements", "spans", "regions"] {
        if let Some(ids) = row.list(key) {
            let (a, b): (Vec<String>, Vec<String>) =
                ids.iter().cloned().partition(|id| selected.contains(id));
            active |= !a.is_empty();
            rest |= !b.is_empty();
            chosen.insert(key.into(), Datum::List(a));
            other.insert(key.into(), Datum::List(b));
        }
    }
    if !active {
        chosen.clear();
    }
    if !rest {
        other.clear();
    }
    (chosen, other)
}

fn remap(row: &Record, changes: &mut Values, copies: &Names) {
    let spec = &MODEL.records[&row.kind];
    for (key, field) in &row.fields {
        let Some(entered) = &field.entered else {
            continue;
        };
        let form = MODEL.types[&spec.fields[key]].form;
        let value = changes.get(key).unwrap_or(&entered.value);
        match (form, value) {
            (Form::Reference, Datum::Text(id)) => {
                if let Some(next) = copies.get(id) {
                    changes.insert(key.clone(), Datum::Text(next.clone()));
                }
            }
            (Form::References, Datum::List(ids)) => {
                let mapped: Vec<_> = ids
                    .iter()
                    .map(|id| copies.get(id).unwrap_or(id).clone())
                    .collect();
                if mapped != *ids {
                    changes.insert(key.clone(), Datum::List(mapped));
                }
            }
            _ => {}
        }
    }
}

fn duplicate(row: &Record, id: &str, author: Author) -> Record {
    let mut copy = super::split::continuation(row, id, author);
    copy.fields.remove("number");
    copy.fields.remove("source_frame");
    for field in copy.fields.values_mut() {
        if let Some(entry) = &mut field.entered {
            // Why: Copying a run cannot confirm a value still awaiting a person's decision.
            let writer = if entry.source.pending {
                Author::Assistant
            } else {
                author
            };
            let mut new = source(writer);
            if let Origin::Library { .. } | Origin::Proposed { .. } = &entry.source.origin {
                new.origin = entry.source.origin.clone();
            }
            new.note = entry.source.note.clone();
            entry.source = new;
        }
    }
    copy
}
