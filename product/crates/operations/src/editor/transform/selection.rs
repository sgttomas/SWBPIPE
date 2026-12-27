//! Resolve identities once, before changing the geometry. Only an explicit join may reuse a node.
use super::{component, terminals, Ids, Run, RunMode};
use crate::editor::routing::same_position;
use open_pipe_stress_canonical_json::model::{Model, Record};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Join {
    pub source: String,
    pub target: String,
}

const CONNECTIONS: [&str; 4] = ["from_node", "to_node", "branch_node", "run_node"];

fn connections(row: &Record) -> impl Iterator<Item = &str> {
    CONNECTIONS.into_iter().filter_map(|key| row.text(key))
}

pub(super) fn span(model: &Model, row: &Record) -> Result<(), String> {
    // Why: A cap or an imported part can have just one connection. No chord is implied.
    if matches!(row.kind.as_str(), "pipe" | "bend")
        || (row.text("from_node").is_some() && row.text("to_node").is_some())
    {
        component::check_span(model, row)?;
    }
    Ok(())
}

impl Run {
    pub(super) fn members<'a>(&self, model: &'a Model) -> Vec<&'a Record> {
        let mut members = Vec::new();
        let mut seen = Ids::new();
        for part in self.pipes.iter().filter_map(|id| model.get(id)) {
            let span = part.text("replaces_span").and_then(|id| model.get(id));
            for row in std::iter::once(part).chain(span) {
                if seen.insert(row.id.clone()) {
                    members.push(row);
                }
            }
        }
        members
    }

    pub(super) fn selection(&self, model: &Model) -> Result<Ids, String> {
        let mut names: Ids = self.pipes.iter().cloned().collect();
        for id in &self.pipes {
            if !model
                .get(id)
                .is_some_and(|r| r.kind == "pipe" || component::is_component(&r.kind))
            {
                return Err(format!("Unknown pipe or component {id}"));
            }
        }
        let members = self.members(model);
        let mut connections_at: BTreeMap<&str, BTreeSet<&str>> = BTreeMap::new();
        let mut parts = Ids::new();
        for &row in &members {
            span(model, row)?;
            // Why: A joint and its replaced pipe make a single connection at each end.
            let owner = row.text("replaces_span").unwrap_or(&row.id);
            for node in connections(row) {
                connections_at.entry(node).or_default().insert(owner);
            }
            for key in ["centre", "tangent"] {
                names.extend(row.text(key).map(String::from));
            }
            if !matches!(row.kind.as_str(), "pipe" | "bend") {
                parts.insert(row.id.clone());
                parts.insert(owner.to_string());
            }
        }
        // Why: A cap may name only its closed end. A terminal can be the only connection of an imported part.
        if !parts.is_empty() {
            let chosen: Ids = members.iter().map(|r| r.id.clone()).collect();
            for (id, link) in terminals::links(model) {
                let Some(node) = model.get(id).unwrap().text("node") else {
                    continue;
                };
                for owner in link.selected_owners(&parts, &chosen) {
                    let row = model.get(owner).unwrap();
                    connections_at
                        .entry(node)
                        .or_default()
                        .insert(row.text("replaces_span").unwrap_or(owner));
                }
            }
        }
        names.extend(connections_at.keys().map(|id| id.to_string()));
        if let Some(map) = &self.identities {
            if !map.keys().eq(names.iter()) {
                return Err(
                    "The copy map must name each selected member and node exactly once".into(),
                );
            }
        }
        if let Some(join) = &self.join {
            let endpoint = connections_at
                .get(join.source.as_str())
                .is_some_and(|owners| owners.len() == 1);
            if self.mode != RunMode::Copy
                || !endpoint
                || self
                    .identities
                    .as_ref()
                    .and_then(|map| map.get(&join.source))
                    != Some(&join.target)
                || !model
                    .get(&join.target)
                    .is_some_and(|node| node.kind == "node")
            {
                return Err(format!(
                    "Join one end node {} to its named existing node {} in the copy map",
                    join.source, join.target
                ));
            }
        }
        names.extend(members.iter().map(|row| row.id.clone()));
        Ok(names)
    }

    pub(super) fn reuse(&self, model: &Model, row: &Record) -> Result<bool, String> {
        let Some(join) = self.join.as_ref().filter(|join| join.target == row.id) else {
            return Ok(false);
        };
        if !same_position(row, model.get(&join.target).unwrap())? {
            return Err(format!(
                "The transformed node {} does not reach {}",
                join.source, join.target
            ));
        }
        Ok(true)
    }
}
