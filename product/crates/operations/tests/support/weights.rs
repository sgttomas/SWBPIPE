//! Two connected pipes with entered weights. The first pipe is the selected run.
use super::beam::{self, list, q, row, set, text};
use open_pipe_stress_canonical_json::model::{Datum, Draft, Record};
use serde_json::{json, Value};

pub type Point = [f64; 3];

pub const KEYS: [&str; 3] = ["x", "y", "z"];

pub fn vector(r: &mut Record, group: &str, values: Point, unit: &str) {
    for (axis, value) in KEYS.into_iter().zip(values) {
        if value != 0. {
            q(r, &format!("{group}{axis}"), value, unit);
        }
    }
}

pub fn read(r: &Record, group: &str) -> Point {
    KEYS.map(|axis| {
        r.quantity(&format!("{group}{axis}"))
            .map_or(0., |v| v.value)
    })
}

pub fn point(id: &str, node: &str, force: Point, moment: Point) -> Record {
    let mut r = row("point_load", id);
    text(&mut r, "node", node);
    text(&mut r, "axes", "model");
    set(&mut r, "is_weight", Datum::Flag(true));
    vector(&mut r, "force_", force, "N");
    vector(&mut r, "moment_", moment, "N*m");
    r
}

pub fn station(id: &str, pipe: &str, force: Point, moment: Point) -> Record {
    let mut r = point(id, "", force, moment);
    r.fields.remove("node");
    text(&mut r, "element", pipe);
    text(&mut r, "axes", "local");
    q(&mut r, "distance", 0.5, "m");
    r
}

pub fn line(id: &str, pipe: &str, force: Point) -> Record {
    let mut r = row("distributed_load", id);
    text(&mut r, "element", pipe);
    text(&mut r, "axes", "local");
    set(&mut r, "is_weight", Datum::Flag(true));
    vector(&mut r, "", force, "N/m");
    r
}

/// Two connected pipes. The first moves and the second shares its far node.
pub fn pair(points: [Point; 3], references: [Option<Point>; 2], loads: Vec<Record>) -> Draft {
    let mut data = beam::properties();
    for (id, p) in ["A", "B", "C"].into_iter().zip(points) {
        let mut node = row("node", id);
        for (key, value) in KEYS.into_iter().zip(p) {
            q(&mut node, key, value, "m");
        }
        data.records.push(node);
    }
    for ((id, ends), y) in [("AB", ["A", "B"]), ("BC", ["B", "C"])]
        .into_iter()
        .zip(references)
    {
        let mut pipe = row("pipe", id);
        text(&mut pipe, "from_node", ends[0]);
        text(&mut pipe, "to_node", ends[1]);
        text(&mut pipe, "material", "material");
        text(&mut pipe, "section", "section");
        for (key, value) in KEYS.into_iter().zip(y.into_iter().flatten()) {
            q(&mut pipe, &format!("local_y_{key}"), value, "1");
        }
        data.records.push(pipe);
    }
    let mut case = row("case", "case");
    let ids: Vec<_> = loads.iter().map(|r| r.id.as_str()).collect();
    list(&mut case, "loads", &ids);
    list(&mut case, "pressure_regions", &[]);
    data.records.push(case);
    data.records.extend(loads);
    data
}

pub fn triple(p: Point) -> Value {
    json!({"x":p[0],"y":p[1],"z":p[2]})
}

pub fn placed(p: Point) -> Value {
    let mut v = triple(p);
    v["unit"] = json!("m");
    v
}

pub fn shift(by: Point) -> Value {
    json!({"kind":"translate","translation":placed(by)})
}

pub fn mirror(origin: Point, normal: Point) -> Value {
    json!({"kind":"mirror","origin":placed(origin),"normal":triple(normal)})
}

pub fn rotate(origin: Point, axis: Point, degrees: f64) -> Value {
    json!({"kind":"rotate","origin":placed(origin),"axis":triple(axis),"angle":{"value":degrees,"unit":"deg"}})
}

pub fn step(motion: Value, copy: bool) -> Value {
    let mut input = json!({"id":"move","operation":"transform_pipe_run","arguments":{"target":"AB",
        "run":{"mode":"in_place","pipes":["AB"],"transform":motion}}});
    if copy {
        input["arguments"]["run"]["mode"] = json!("copy");
        input["arguments"]["run"]["identities"] = json!({"AB":"AB2","A":"A2","B":"B2"});
    }
    input
}

pub fn apart(chord: Point, y: Option<Point>) -> Vec<Record> {
    let far = std::array::from_fn(|i| [0., 9., 0.][i] + chord[i]);
    let mut records = pair([[0., 9., 0.], far, [50., 9., 0.]], [y, None], vec![]).records;
    records.retain(|r| ["A", "B", "AB"].contains(&r.id.as_str()));
    for (r, id) in records.iter_mut().zip(["D", "E", "DE"]) {
        r.id = id.into();
    }
    text(&mut records[2], "from_node", "D");
    text(&mut records[2], "to_node", "E");
    records
}
