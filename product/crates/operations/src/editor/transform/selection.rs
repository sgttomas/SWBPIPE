//! Resolve identities once, before changing the geometry. Only an explicit join may reuse a node.
use super::{component, terminals, Ids, Run, RunMode};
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

    pub(super) fn selection<'a>(&self, model: &'a Model) -> Result<Ids, String> {
        self.select_members(model, false)
    }

    pub(in crate::editor) fn check_pattern(&self, model: &Model) -> Result<(), String> {
        self.select_members(model, true).map(drop)
    }

    fn select_members<'a>(&self, model: &'a Model, first: bool) -> Result<Ids, String> {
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
            if self.mode == RunMode::Copy || !matches!(row.kind.as_str(), "pipe" | "bend") {
                parts.insert(row.id.clone());
                parts.insert(owner.to_string());
            }
        }
        // Why: An explicitly owned end can be the only connection of a cap or name an extra node on a copy.
        let links = terminals::links(model);
        let named = || {
            links
                .iter()
                .filter_map(|(id, link)| Some((model.get(id)?.text("node")?, link)))
        };
        let owner = |id: &'a str| model.get(id).unwrap().text("replaces_span").unwrap_or(id);
        for (node, link) in named() {
            for id in link.owners.iter().copied().filter(|id| parts.contains(*id)) {
                connections_at.entry(node).or_default().insert(owner(id));
            }
        }
        // Why: A region can locate an unfinished member. It cannot give a placed valve every other member’s ends.
        let connected: BTreeSet<_> = connections_at.values().flatten().copied().collect();
        let chosen: Ids = members.iter().map(|r| r.id.clone()).collect();
        let mut inferred = Vec::new();
        for (node, link) in named().filter(|(_, link)| link.owners.is_empty()) {
            for region in link.whole_regions(&chosen) {
                if connections_at
                    .get(node)
                    .is_some_and(|direct| region.iter().any(|id| direct.contains(owner(id))))
                {
                    continue;
                }
                for id in region {
                    if parts.contains(id) && !connected.contains(owner(id)) {
                        inferred.push((node, owner(id)));
                    }
                }
            }
        }
        for (node, id) in inferred {
            connections_at.entry(node).or_default().insert(id);
        }
        names.extend(connections_at.keys().map(|id| id.to_string()));
        if let Some(map) = &self.identities {
            if let Some(missing) = names.iter().find(|id| !map.contains_key(*id)) {
                return Err(format!("The copy map must name each selected member and node exactly once. Supply an identity for {missing}"));
            }
            if map.len() != names.len() {
                return Err(
                    "The copy map must name each selected member and node exactly once".into(),
                );
            }
        }
        if let Some(join) = &self.join {
            let endpoint = connections_at
                .get(join.source.as_str())
                .is_some_and(|owners| owners.len() == 1);
            if first
                && !connections_at
                    .get(join.target.as_str())
                    .is_some_and(|owners| owners.len() == 1)
            {
                return Err(format!(
                    "{} must be an end of the original pattern",
                    join.target
                ));
            }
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
}
