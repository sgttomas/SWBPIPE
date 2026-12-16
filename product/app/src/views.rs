//! Project native geometry and selection keys from exactly the records in the view.
use crate::wire::value;
use serde::Serialize;
use serde_json::Value;
use swbpipe_model_records::model::{Draft, Record};

#[derive(Serialize)]
struct Point<'a> {
    id: &'a str,
    metres: [Option<f64>; 3],
}
#[derive(Serialize)]
struct Connection<'a> {
    id: &'a str,
    kind: &'a str,
    nodes: std::collections::BTreeMap<&'a str, &'a str>,
}
#[derive(Serialize)]
struct Geometry<'a> {
    revision: u64,
    points: Vec<Point<'a>>,
    connections: Vec<Connection<'a>>,
}
#[derive(Serialize)]
struct View<'a> {
    revision: u64,
    state: String,
    document: &'a Draft,
    geometry: Geometry<'a>,
}
#[derive(Serialize)]
struct Selection<'a> {
    revision: u64,
    state: String,
    record: &'a Record,
}
use swbpipe_model_records::model::Model;
use swbpipe_units::{Dimension, UnitId, convert_for_dimension, unit_by_symbol};

pub(crate) fn model_view(model: &Model, revision: u64) -> Value {
    let mut points = Vec::new();
    let mut connections = Vec::new();
    for row in &model.records().records {
        if row.kind == "node" {
            let coordinates = ["x", "y", "z"].map(|key| {
                let q = row.quantity(key)?;
                // Why: Model validation has already checked each entered coordinate as a length.
                let from = unit_by_symbol(&q.unit, Dimension::Length).unwrap();
                let to = UnitId::Meter;
                convert_for_dimension(q.value, Dimension::Length, from, to)
                    .ok()
                    .filter(|n| n.is_finite())
            });
            points.push(Point {
                id: &row.id,
                metres: coordinates,
            });
        }
        let mut nodes = std::collections::BTreeMap::new();
        for field in [
            "from_node",
            "to_node",
            "branch_node",
            "run_node",
            "node",
            "centre_node",
            "tangent_in",
            "tangent_out",
        ] {
            if let Some(id) = row.text(field) {
                nodes.insert(field, id);
            }
        }
        if !nodes.is_empty() {
            connections.push(Connection {
                id: &row.id,
                kind: &row.kind,
                nodes,
            });
        }
    }
    value(View {
        revision,
        state: model.state_id(),
        document: model.records(),
        geometry: Geometry {
            revision,
            points,
            connections,
        },
    })
}

pub(crate) fn details(model: &Model, revision: u64, args: &Value) -> Result<Value, String> {
    if args["revision"].as_u64() != Some(revision) {
        return Err("Selection belongs to a different revision".into());
    }
    let id = args["record"].as_str().ok_or("Supply a record identity")?;
    let row = model
        .get(id)
        .ok_or_else(|| format!("Unknown record {id}"))?;
    Ok(value(Selection {
        revision,
        state: model.state_id(),
        record: row,
    }))
}
