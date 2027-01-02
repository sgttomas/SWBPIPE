//! Project native geometry and selection keys from exactly the records in the view.
use crate::wire::value;
use serde::Serialize;
use serde_json::Value;
use swbpipe_model_records::model::{Draft, Model, Record, definition::MODEL};
use swbpipe_units::{Dimension, UnitId, convert_for_dimension, unit_by_symbol};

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
    ends: Vec<Point<'a>>,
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
    names: crate::names::Names<'a>,
}

fn point(row: &Record) -> Point<'_> {
    let metres = ["x", "y", "z"].map(|key| {
        let q = row.quantity(key)?;
        // Why: Model validation has already checked each entered coordinate as a length.
        let from = unit_by_symbol(&q.unit, Dimension::Length).unwrap();
        convert_for_dimension(q.value, Dimension::Length, from, UnitId::Meter)
            .ok()
            .filter(|n| n.is_finite())
    });
    Point {
        id: &row.id,
        metres,
    }
}

#[derive(Serialize)]
pub(crate) struct SolvedPoint<'a> {
    #[serde(flatten)]
    position: Point<'a>,
    shown_metres: [Option<String>; 3],
}

pub(crate) fn solved_point<'a>(model: &'a Model, id: &str) -> Option<SolvedPoint<'a>> {
    let record = model.solved_record(id)?;
    let node = match record.kind.as_str() {
        "node" => record,
        "support" => model.get(record.text("node")?)?,
        _ => return None,
    };
    (node.kind == "node").then(|| {
        let position = point(node);
        let shown = position.metres.map(|n| n.map(swbpipe_results::reader::rounded));
        SolvedPoint { position, shown_metres: shown }
    })
}

pub(crate) fn model_view(model: &Model, revision: u64) -> Value {
    value(projected_model(model, revision))
}

pub(crate) fn projected_model(model: &Model, revision: u64) -> impl Serialize + '_ {
    let mut points = Vec::new();
    let mut ends = Vec::new();
    let mut connections = Vec::new();
    for row in &model.records().records {
        match row.kind.as_str() {
            "node" => points.push(point(row)),
            "end" => ends.push(point(row)),
            _ => {}
        }
        let mut nodes = std::collections::BTreeMap::new();
        for (field, domain) in &MODEL.records[&row.kind].fields {
            if domain == "node_ref" {
                if let Some(id) = row.text(field) {
                    nodes.insert(field.as_str(), id);
                }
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
    View {
        revision,
        state: model.state_id(),
        document: model.records(),
        geometry: Geometry {
            revision,
            points,
            ends,
            connections,
        },
    }
}

pub(crate) fn details(model: &Model, revision: u64, args: &Value) -> Result<Value, String> {
    selection(model, revision, args, Model::get)
}

pub(crate) fn solved_details(model: &Model, revision: u64, args: &Value) -> Result<Value, String> {
    selection(model, revision, args, Model::solved_record)
}

fn selection(
    model: &Model,
    revision: u64,
    args: &Value,
    lookup: for<'a> fn(&'a Model, &str) -> Option<&'a Record>,
) -> Result<Value, String> {
    if args["revision"].as_u64() != Some(revision) {
        return Err("Selection belongs to a different revision".into());
    }
    let id = args["record"].as_str().ok_or("Supply a record identity")?;
    let row = lookup(model, id).ok_or_else(|| format!("Unknown record {id}"))?;
    Ok(value(Selection {
        revision,
        state: model.state_id(),
        record: row,
        names: crate::names::Names::record(model, row),
    }))
}
