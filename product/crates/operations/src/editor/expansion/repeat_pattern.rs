//! Each placement is relative to the original pattern, including its attachments.
use super::*;
use crate::editor::transform::Run;
use serde_json::Value;
use std::collections::BTreeMap;

inventory::submit! { Binding {
    module: module_path!(),
    declaration: include_str!("../../../declarations/repeat_pattern.json"),
    resolve: repeat,
} }

#[derive(Deserialize, Serialize)]
#[serde(tag = "mode", rename_all = "snake_case", deny_unknown_fields)]
enum Placement {
    Apart,
    Joined { start: String, end: String },
}

#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
struct CopyInput {
    identities: BTreeMap<String, String>,
    transform: Value,
}

#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
struct Pattern {
    range: Range,
    placement: Placement,
    copies: Vec<CopyInput>,
}

fn repeat(list: &Catalogue, model: &Model, input: ExpansionInput<'_>) -> Result<Expansion, String> {
    let Pattern {
        range,
        placement,
        copies,
    } = input.decode()?;
    let Range::Records(range) = range else {
        return Err("Repeat needs explicit member identities in the pattern range".into());
    };
    if range.first().map(String::as_str) != Some(input.target) {
        return Err("Target the first member in the pattern".into());
    }
    if copies.is_empty() {
        return Err("Give a placement for each new copy".into());
    }
    let mut previous = match &placement {
        Placement::Apart => None,
        Placement::Joined { start, end } => {
            if start == end {
                return Err("Name two distinct ends of the pattern".into());
            }
            Some(end.clone())
        }
    };
    let mut calls = Vec::new();
    let operation = &list.operation("transform_pipe_run")?.name;
    for (i, copy) in copies.into_iter().enumerate() {
        let mut names = copy.identities;
        let join = match &placement {
            Placement::Apart => None,
            Placement::Joined { start, end } => {
                let target = previous.take().unwrap();
                if names.insert(start.clone(), target.clone()).is_some() {
                    return Err(format!("The joined start {start} needs no new identity"));
                }
                previous = Some(
                    names
                        .get(end)
                        .ok_or_else(|| format!("Missing copy of end {end}"))?
                        .clone(),
                );
                Some((start.clone(), target))
            }
        };
        let run = Run::repeat(range.clone(), copy.transform, names, join, i == 0);
        // Why: The first join must reach an end of the original selection as well.
        if i == 0 {
            run.check_pattern(model)?;
        }
        calls.push(Call {
            id: format!("{}-{i}", input.id),
            operation: operation.clone(),
            arguments: Arguments::Transform {
                target: input.target.into(),
                run,
            },
        });
    }
    Ok(Expansion {
        calls,
        selection: range
            .into_iter()
            .map(|record| Selection::Record { record })
            .collect(),
        retain: &["placement", "copies"],
    })
}
