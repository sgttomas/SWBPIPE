//! Apply decimal labels in the supplied node order, then report all shared labels.
use super::*;
use std::collections::BTreeMap;
inventory::submit! { Binding {
    module: module_path!(),
    declaration: include_str!("../../../declarations/renumber_nodes.json"),
    resolve: renumber,
} }

#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
struct Numbering {
    range: Vec<String>,
    first: String,
    step: String,
}

fn renumber(
    list: &Catalogue,
    model: &Model,
    input: ExpansionInput<'_>,
) -> Result<Expansion, String> {
    let Numbering { range, first, step } = input.decode()?;
    if range.first().map(String::as_str) != Some(input.target) {
        return Err("Start at the first node in the range".into());
    }
    let integer = |s: &str| {
        s.parse::<i128>()
            .map_err(|_| format!("Expected a signed 128-bit decimal integer, got {s}"))
    };
    let mut number = integer(&first)?;
    let step = integer(&step)?;
    let digits = first.trim_start_matches(['+', '-']);
    let width = digits.len();
    let mut labels = BTreeMap::new();
    let mut calls = Vec::new();
    let mut selection = Vec::new();
    let operation = &list.operation("rename_node")?.name;
    for (i, id) in range.iter().enumerate() {
        if !model.get(id).is_some_and(|row| row.kind == "node") {
            return Err(format!("Expected a node at {id}"));
        }
        let label = if i == 0 || step == 0 {
            first.clone()
        } else {
            number = number
                .checked_add(step)
                .ok_or("Node numbering exceeds the signed 128-bit range")?;
            let sign = if number < 0 {
                "-"
            } else if first.starts_with('+') {
                "+"
            } else {
                ""
            };
            format!("{sign}{:0width$}", number.unsigned_abs())
        };
        labels.insert(id, label.clone());
        selection.push(Selection::Record { record: id.clone() });
        calls.push(Call {
            id: format!("{}-{i}", input.id),
            operation: operation.clone(),
            arguments: Arguments::Enter {
                target: id.clone(),
                values: Values::from([("number".into(), Datum::Text(label))]),
            },
        });
    }
    let mut groups = BTreeMap::<String, Vec<String>>::new();
    for node in model.records().records.iter().filter(|r| r.kind == "node") {
        if let Some(n) = labels
            .get(&node.id)
            .map(String::as_str)
            .or_else(|| node.text("number"))
        {
            groups.entry(n.into()).or_default().push(node.id.clone());
        }
    }
    for (number, nodes) in groups {
        if nodes.len() > 1 {
            selection.push(Selection::SharedNumber { number, nodes });
        }
    }
    Ok(Expansion {
        retain: &["first", "step"],
        calls,
        selection,
    })
}
