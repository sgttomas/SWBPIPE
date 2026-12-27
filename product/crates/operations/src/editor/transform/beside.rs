//! Refuse to turn a selection in place where it meets a component left out. A transform cannot turn
//! that component, so its directions and loads would stay as they were without a word.
use super::{Motion, Run};
use crate::editor::{component::is_component, routing::same_position};
use open_pipe_stress_canonical_json::model::definition::{Form, MODEL};
use open_pipe_stress_canonical_json::model::{Model, Record};
use std::collections::BTreeSet;

pub(super) fn check(
    run: &Run,
    motion: &Motion,
    model: &Model,
    after: Option<&Model>,
) -> Result<(), String> {
    if motion.translated() || motion.still() {
        return Ok(());
    }
    let rows = &model.records().records;
    let pipes = run.members(model);
    let mut turned = reached(model, &pipes);
    // Why: A whole region can supply a connection on the turn axis even when its terminal has no coordinates.
    let selected = run.selection(model)?;
    for region in rows.iter().filter(|row| row.kind == "pressure_region") {
        let members = region.list("members").unwrap_or_default();
        if !members.is_empty()
            && members
                .iter()
                .all(|id| pipes.iter().any(|row| row.id == *id))
        {
            for id in region.list("terminals").unwrap_or_default() {
                let end = model.get(id).unwrap();
                if end.text("node").is_some_and(|node| selected.contains(node))
                    || !motion.values(model, end)?.is_empty()
                {
                    turned.ends.insert(id);
                    turned.nodes.extend(end.text("node"));
                }
            }
        }
    }
    for row in rows {
        if after.is_some_and(|after| after.get(&row.id) != Some(row)) {
            match row.kind.as_str() {
                "node" => drop(turned.nodes.insert(&row.id)),
                "end" => {
                    turned.ends.insert(&row.id);
                    turned.nodes.extend(row.text("node"));
                }
                _ => {}
            }
        }
    }
    let mut left = Vec::new();
    let mut tied = Vec::new();
    let chosen = |row: &Record| pipes.iter().any(|pipe| pipe.id == row.id);
    for row in rows.iter().filter(|r| is_component(&r.kind) && !chosen(r)) {
        let span = row.text("replaces_span").and_then(|id| model.get(id));
        let own: Vec<_> = [Some(row), span].into_iter().flatten().collect();
        let mut part = reached(model, &own);
        for id in unclaimed(model, &own) {
            part.ends.insert(id);
            part.nodes
                .extend(model.get(id).and_then(|end| end.text("node")));
        }
        if !span.is_some_and(chosen) {
            let meets = !part.nodes.is_disjoint(&turned.nodes)
                || !part.ends.is_disjoint(&turned.ends)
                || stands(model, &part.ends, &turned.nodes)
                || stands(model, &turned.ends, &part.nodes);
            if meets {
                left.push(called(row));
            }
            continue;
        }
        let regions = rows
            .iter()
            .filter(|region| region.kind == "pressure_region");
        let mut regions = regions.filter(|region| belongs(region, "members", &own));
        // Why: Nothing moves a third node, an end or a terminal along with a joint.
        if part.nodes.len() != 2 || !part.ends.is_empty() || regions.next().is_some() {
            tied.push(called(row));
        }
    }
    let act = if motion.reflected() {
        "Mirroring"
    } else {
        "Rotating"
    };
    let mut reasons = Vec::new();
    if !left.is_empty() {
        let stayed = if left.len() == 1 {
            "as it was"
        } else {
            "as they were"
        };
        reasons.push(format!(
            "{act} these pipes in place would leave {} {stayed}. Select the components too. \
             An unselected expansion joint can turn only with the pipe that it replaces.",
            left.join(", ")
        ));
    }
    if !tied.is_empty() {
        reasons.push(format!(
            "{act} these pipes in place could leave something of {} behind. An expansion joint \
             can turn with its pipe only if they name two nodes and no end, and neither \
             is in a pressure region.",
            tied.join(", ")
        ));
    }
    if !reasons.is_empty() {
        let reasons = reasons.join(" ");
        return Err(format!(
            "{reasons} A shift or a copy is not refused for this reason"
        ));
    }
    Ok(())
}

struct Reached<'a> {
    nodes: BTreeSet<&'a str>,
    ends: BTreeSet<&'a str>,
}

fn reached<'a>(model: &'a Model, own: &[&'a Record]) -> Reached<'a> {
    let rows = model.records().records.iter();
    let ends = rows.filter(|end| end.kind == "end" && belongs(end, "element", own));
    let mut ends: BTreeSet<_> = ends.map(|end| end.id.as_str()).collect();
    ends.extend(own.iter().flat_map(|row| named(model, row, "end")));
    let mut nodes: BTreeSet<_> = ends
        .iter()
        .filter_map(|id| model.get(id)?.text("node"))
        .collect();
    nodes.extend(own.iter().flat_map(|row| named(model, row, "node")));
    Reached { nodes, ends }
}

// Why: An imported part can state where it joins the line by a position alone.
fn stands(model: &Model, ends: &BTreeSet<&str>, nodes: &BTreeSet<&str>) -> bool {
    let placed = |id: &&str| {
        let row = model.get(id)?;
        let whole = ["x", "y", "z"]
            .iter()
            .all(|key| row.quantity(key).is_some());
        whole.then_some(row)
    };
    let mut ends = ends.iter().filter_map(placed);
    ends.any(|end| {
        let mut nodes = nodes.iter().filter_map(placed);
        // Why: A coordinate that cannot be read in metres must not stop a turn elsewhere in the model.
        nodes.any(|node| same_position(end, node).unwrap_or(false))
    })
}

// Why: Only the region links such a terminal to the part, for example at an end that is not entered yet.
pub(super) fn unclaimed<'a>(model: &'a Model, own: &[&Record]) -> Vec<&'a str> {
    let mut found = Vec::new();
    let rows = model.records().records.iter();
    for region in rows.filter(|row| belongs(row, "members", own)) {
        let members = region.list("members").unwrap_or_default().iter();
        let others: Vec<_> = members
            .filter(|id| own.iter().all(|row| row.id != **id))
            .filter_map(|id| model.get(id))
            .flat_map(|row| {
                [
                    Some(row),
                    row.text("replaces_span").and_then(|id| model.get(id)),
                ]
            })
            .flatten()
            .collect();
        let others = reached(model, &others);
        for id in region.list("terminals").unwrap_or_default() {
            let node = model.get(id).and_then(|end| end.text("node"));
            let claimed = others.ends.contains(id.as_str())
                || node.is_some_and(|node| others.nodes.contains(node))
                || stands(model, &BTreeSet::from([id.as_str()]), &others.nodes);
            if !claimed {
                found.push(id.as_str());
            }
        }
    }
    found
}

fn called(row: &Record) -> String {
    format!("{} {}", row.kind.replace('_', " "), row.id)
}

fn belongs(row: &Record, key: &str, own: &[&Record]) -> bool {
    let listed = row.list(key).unwrap_or_default().iter().map(String::as_str);
    row.text(key)
        .into_iter()
        .chain(listed)
        .any(|id| own.iter().any(|row| row.id == id))
}

fn named<'a>(model: &Model, row: &'a Record, kind: &str) -> Vec<&'a str> {
    let spec = &MODEL.records[&row.kind];
    let mut ids = Vec::new();
    for key in row.fields.keys() {
        match MODEL.types[&spec.fields[key]].form {
            Form::Reference => ids.extend(row.text(key)),
            Form::References => {
                ids.extend(row.list(key).unwrap_or_default().iter().map(String::as_str))
            }
            _ => {}
        }
    }
    ids.retain(|id| model.get(id).is_some_and(|other| other.kind == kind));
    ids
}
