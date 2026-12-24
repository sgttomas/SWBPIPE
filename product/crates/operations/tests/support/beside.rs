//! Build a line of pipes around one component, and turn the pipes as each actor.
#[path = "../../../model-records/tests/support/cantilever.rs"]
pub mod beam;
#[path = "requests.rs"]
pub mod requests;
pub use beam::{get, list, q, row, set, text};
use open_pipe_stress_canonical_json::model::{Author, Datum, Draft, Model, Record};
use open_pipe_stress_operation_applier::editor::{Catalogue, Editor};
pub use requests::*;
use serde_json::{json, Value};
use std::sync::LazyLock;

pub static OPERATIONS: LazyLock<Catalogue> = LazyLock::new(catalogue);

pub type Point = [f64; 3];
pub const X: Point = [1., 0., 0.];
pub const Y: Point = [0., 1., 0.];
pub const Z: Point = [0., 0., 1.];

pub fn vector(r: &mut Record, group: &str, values: Point, unit: &str) {
    for (axis, value) in ["x", "y", "z"].into_iter().zip(values) {
        let key = format!("{group}_{axis}");
        q(r, key.trim_start_matches('_'), value, unit);
    }
}

pub fn node(id: &str, at: Point) -> Record {
    let mut n = row("node", id);
    vector(&mut n, "", at, "m");
    n
}

pub fn pipe(id: &str, start: &str, end: &str) -> Record {
    let mut p = row("pipe", id);
    text(&mut p, "from_node", start);
    text(&mut p, "to_node", end);
    text(&mut p, "material", "material");
    text(&mut p, "section", "section");
    p
}

pub fn loaded(end: &str) -> Draft {
    let mut d = beam::properties();
    let mut anchor = row("support", "anchor");
    text(&mut anchor, "node", "A");
    text(&mut anchor, "family", "anchor");
    let fixed = ["UX", "UY", "UZ", "RX", "RY", "RZ"];
    list(&mut anchor, "restraints", &fixed);
    let mut pull = row("point_load", "pull");
    text(&mut pull, "node", end);
    text(&mut pull, "axes", "model");
    vector(&mut pull, "force", [300., 200., -400.], "N");
    let mut case = row("case", "case");
    text(&mut case, "category", "Turned layout");
    list(&mut case, "loads", &["pull"]);
    list(&mut case, "pressure_regions", &[]);
    d.records.extend([anchor, pull, case]);
    d
}

pub fn elbow() -> Model {
    let mut d = loaded("B");
    d.records.extend([
        node("A", [0.; 3]),
        node("C", [5., 0., 0.]),
        node("B", [5., 6., 0.]),
        pipe("first", "A", "C"),
        pipe("next", "C", "B"),
    ]);
    for id in ["first", "next"] {
        vector(get(&mut d, id), "local_y", Z, "1");
    }
    let mut editor = Editor::new(&OPERATIONS, Model::from_records(d).unwrap(), ()).unwrap();
    let corner = json!({"node":"C","incoming":"first","outgoing":"next","tangent_in":"T1",
        "tangent_out":"T2","mode":"new","radius":{"value":500,"unit":"mm"},
        "geometry_source":"Invented radius","modifier_source":"Invented factors",
        "flexibility_in_plane":{"value":8,"unit":"1"},
        "flexibility_out_of_plane":{"value":8,"unit":"1"}});
    let step = json!({"id":"corner","operation":"insert_bend_at_corner",
        "arguments":{"target":"elbow","corner":corner}});
    apply(&mut editor, Author::Person, &step);
    editor.model().clone()
}

pub fn inline(kind: &str) -> Draft {
    let mut d = loaded("B");
    let mut part = pipe("part", "F", "G");
    part.kind = kind.into();
    vector(&mut part, "local_y", Z, "1");
    d.records.extend([
        node("A", [0.; 3]),
        node("F", [2., 0., 0.]),
        node("G", [2.6, 0., 0.]),
        node("B", [5., 0., 0.]),
        pipe("first", "A", "F"),
        pipe("next", "G", "B"),
    ]);
    if ["tee", "branch", "olet"].contains(&kind) {
        text(&mut part, "branch_node", "S");
        let ends = [node("S", [2.3, 1., 0.]), node("E", [2.3, 3., 0.])];
        d.records.extend(ends);
        d.records.push(pipe("side", "S", "E"));
    }
    d.records.push(part);
    d
}

pub fn rotate(at: Point, axis: Point, degrees: f64) -> Value {
    json!({"kind":"rotate","origin":{"x":at[0],"y":at[1],"z":at[2],"unit":"m"},
        "axis":{"x":axis[0],"y":axis[1],"z":axis[2]},"angle":{"value":degrees,"unit":"deg"}})
}

pub fn through(mut motion: Value, at: Point) -> Value {
    motion["origin"] = json!({"x":at[0],"y":at[1],"z":at[2],"unit":"m"});
    motion
}

pub fn mirror(normal: Point) -> Value {
    json!({"kind":"mirror","origin":{"x":0,"y":0,"z":0,"unit":"m"},
        "normal":{"x":normal[0],"y":normal[1],"z":normal[2]}})
}

pub fn shift(by: Point) -> Value {
    json!({"kind":"translate","translation":{"x":by[0],"y":by[1],"z":by[2],"unit":"m"}})
}

pub fn turn(pipes: &[&str], motion: Value) -> Value {
    json!({"id":"turn","operation":"transform_pipe_run","arguments":{"target":pipes[0],
        "run":{"mode":"in_place","pipes":pipes,"transform":motion}}})
}

pub fn refused(before: &Model, step: &Value) -> Option<String> {
    let [person, assistant] = AUTHORS.map(|actor| {
        let mut editor = Editor::new(&OPERATIONS, before.clone(), ()).unwrap();
        if editor.check(actor, "try", &step.to_string()).is_err() {
            return Some(reject(&mut editor, actor, step));
        }
        apply(&mut editor, actor, step);
        None
    });
    assert_eq!(person, assistant);
    person
}

pub fn turned(before: &Model, step: &Value) -> Model {
    let mut editor = Editor::new(&OPERATIONS, before.clone(), ()).unwrap();
    apply(&mut editor, Author::Person, step);
    editor.model().clone()
}
