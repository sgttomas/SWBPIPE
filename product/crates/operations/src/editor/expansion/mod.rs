//! Resolve a named model edit on the private state at its place in the batch.
use super::{
    history, parse, snapshot, Action, Arguments, Author, Call, Catalogue, Change, Datum, Document,
    Editor, Model, RecordChange, RunFields, Values,
};
use serde::{de::DeserializeOwned, Deserialize, Serialize};
use std::collections::HashSet;

automod::dir!("src/editor/expansion");
pub(super) use receipt::resolved;
#[cfg(test)]
mod tests;

// Why: A name alone cannot tell whether an installed declaration still fits its resolver.
#[derive(Clone, Copy)]
pub(super) struct Binding<'a> {
    pub module: &'a str,
    pub declaration: &'a str,
    pub resolve: Expander,
}

inventory::collect!(Binding<'static>);

// Why: A new source file is invisible to Cargo until an existing compiler input changes.
pub(super) fn check_stamp<'a>(
    names: impl Iterator<Item = &'a str>,
    stamp: &str,
) -> Result<(), String> {
    let paths: String = names
        .map(|name| format!("declarations/{name}.json\tsrc/editor/expansion/{name}.rs\n"))
        .collect();
    if stamp != format!("{}\n", crate::sha256_hex(&paths)) {
        return Err("Stale expansion module stamp".into());
    }
    Ok(())
}

/// A resolver reads the current records and the declared inputs. It must be deterministic
/// and side-effect free. Only the editor applies the resulting calls.
pub type Expander = fn(&Catalogue, &Model, ExpansionInput<'_>) -> Result<Expansion, String>;

/// The change identity lets a resolver distinguish its calls from the rest of the batch.
pub struct ExpansionInput<'a> {
    pub id: &'a str,
    pub target: &'a str,
    pub run: &'a RunFields,
}

impl ExpansionInput<'_> {
    /// Decode the structured arguments with the individual operation's types and checks.
    pub fn decode<T: DeserializeOwned + Serialize>(&self) -> Result<T, String> {
        parse(&serde_json::to_string(self.run).map_err(|e| e.to_string())?)
    }
}

#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
struct Attribute {
    name: String,
    text: String,
}

#[derive(Deserialize, Serialize)]
#[serde(untagged, deny_unknown_fields)]
enum Range {
    Records(Vec<String>),
    ByAttribute { kept: Attribute },
}

pub(super) fn check_range(run: &RunFields) -> Result<(), String> {
    if let Some(raw) = run.get("range") {
        let range: Range = parse(&raw.to_string()).map_err(|_| "Invalid edit range")?;
        match range {
            Range::Records(ids) => {
                let mut seen = HashSet::new();
                if ids.is_empty()
                    || ids
                        .iter()
                        .any(|id| !super::catalogue::identified(id) || !seen.insert(id))
                {
                    return Err("Give an ordered list of distinct record identities".into());
                }
            }
            Range::ByAttribute {
                kept: Attribute { name, text: _ },
            } => {
                if name.trim().is_empty() {
                    return Err("Name the kept attribute".into());
                }
            }
        }
    }
    Ok(())
}

pub struct Expansion {
    /// Non-selector run fields to keep alongside the ordered record identities.
    pub retain: &'static [&'static str],
    pub calls: Vec<Call>,
    pub selection: Vec<Selection>,
}

impl Expansion {
    fn history_values(&self, run: &RunFields, model: &Model) -> Result<RunFields, String> {
        let mut values = RunFields::new();
        for &key in self.retain {
            if key == "range" {
                return Err("An edit must resolve its range".into());
            }
            if let Some(value) = run.get(key) {
                values.insert(key.into(), value.clone());
            }
        }
        if values.len() == run.len() {
            return Ok(values);
        }

        // Why: Only the chosen identities survive the request, never the way they were chosen.
        let mut seen = HashSet::new();
        let mut records = Vec::new();
        for item in &self.selection {
            if let Selection::Record { record } = item {
                if model.get(record).is_none() || !seen.insert(record) {
                    return Err(format!("Unknown or repeated selected record {record}"));
                }
                records.push(record);
            }
        }
        let resolved = serde_json::json!(records);
        if records.is_empty()
            || run
                .get("range")
                .is_some_and(|r| r.is_array() && *r != resolved)
        {
            return Err("The resolved record list does not match the edit range".into());
        }
        values.insert("range".into(), resolved);
        Ok(values)
    }
}

/// Ordered observations the resolver supplies for preview and the applied receipt.
#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum Selection {
    Record {
        record: String,
    },
    Match {
        record: String,
        field: String,
        value: Datum,
    },
    SharedNumber {
        number: String,
        nodes: Vec<String>,
    },
    Omitted {
        record: String,
        retained: String,
        omitted_values: Values,
        retained_values: Values,
    },
}

/// Retained edit parameters and the ordered operations that actually ran.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Expanded {
    pub values: RunFields,
    pub selection: Vec<Selection>,
    pub operations: Vec<Resolved>,
}

#[derive(Clone, Debug, Serialize)]
pub struct Resolved {
    pub arguments: Arguments,
    #[serde(flatten)]
    pub change: Change,
}

impl PartialEq for Resolved {
    fn eq(&self, other: &Self) -> bool {
        self.change == other.change && history::identical(&self.arguments, &other.arguments)
    }
}

impl<D: Document> Editor<'_, D> {
    pub(super) fn expand(
        &mut self,
        author: Author,
        request: &str,
        call: &Call,
        run: &RunFields,
        plan: Expansion,
        observe: &mut impl FnMut(&Model, &Call, history::Capture),
    ) -> Result<Change, String> {
        if plan.calls.is_empty() {
            return Err(format!("{} resolved to no operations", call.operation));
        }
        let values = plan.history_values(run, &self.model)?;
        let mut selection = plan.selection;
        let mut operations = Vec::with_capacity(plan.calls.len());
        let next = crate::atomic_batch::staged(self, &plan.calls, |editor, _, part| {
            // Why: A generated call must pass the same shape and number checks as a supplied one.
            let wire = serde_json::to_string(part).map_err(|e| e.to_string())?;
            let mut checked: Call = parse(&wire)?;
            // Why: Each join sees the actual preceding copy, but may copy only the original attachments.
            if let (Arguments::Transform { run: generated, .. }, Arguments::Transform { run, .. }) =
                (&part.arguments, &mut checked.arguments)
            {
                run.resolve_copy(
                    generated,
                    &self.model,
                    &editor.model,
                    author,
                    &mut selection,
                )?;
            }
            let part = checked;
            let definition = editor.operations.operation(&part.operation)?;
            // Why: The caller checked a model revision, not a pack revision. Resolve only one level.
            if matches!(
                definition.effect,
                Action::Expand { .. } | Action::Other { .. }
            ) {
                return Err(format!(
                    "Cannot expand {} into {}",
                    call.operation, part.operation
                ));
            }
            let (change, captured) = editor.step(author, request, &part, None, None)?;
            observe(&editor.model, &part, captured);
            operations.push(Resolved {
                arguments: part.arguments,
                change,
            });
            Ok(())
        })?;
        let mut change = Change::new(call, author, request);
        let mut records = HashSet::new();
        let mut loads = HashSet::new();
        for part in &operations {
            for row in &part.change.records {
                let Some(snapshot_id) = row.before.as_ref().or(row.after.as_ref()) else {
                    continue;
                };
                let id = &snapshot_id.record.id;
                if records.insert(id) {
                    let before = snapshot(&self.model, id);
                    let after = snapshot(&next.model, id);
                    if before.is_some() || after.is_some() {
                        change.records.push(RecordChange { before, after });
                    }
                }
            }
            for id in &part.change.affected_loads {
                if loads.insert(id) {
                    change.affected_loads.push(id.clone());
                }
            }
        }
        change.expansion = Some(Box::new(Expanded {
            values,
            selection,
            operations,
        }));
        *self = next;
        Ok(change)
    }
}
