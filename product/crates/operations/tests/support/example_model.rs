//! Common starting record set for the shipped operation examples.
use super::document;
use open_pipe_stress_canonical_json::model::Model;
use serde_json::{json, Value};

pub fn example_document() -> Model {
    let mut raw: Value = serde_json::from_str(document().stored()).unwrap();
    let author = raw["project"]["source"].clone();
    let field = |value: Value| json!({"entered":{"source":author,"value":value}});
    raw["project"]["fields"]["pressure_treatment"] = field(json!("exact_pressure_v3"));
    let records = raw["records"].as_array_mut().unwrap();
    for kind in ["section", "material"] {
        let mut copy = records
            .iter()
            .find(|row| row["id"] == kind)
            .unwrap()
            .clone();
        copy["id"] = json!(format!("layout-{kind}"));
        records.push(copy);
    }
    let quantity = |value| field(json!({"value":value,"unit":"1"}));
    records.push(
        json!({"source":author,"kind":"pipe","id":"next-row","fields":{
            "section":field(json!("layout-section")), "material":field(json!("layout-material")),
            "from_node":field(json!("origin")), "to_node":field(json!("end")),
            "local_y_x":quantity(0.), "local_y_y":quantity(1.), "local_y_z":quantity(0.)
        }}),
    );
    for (id, y) in [("turn", 0.), ("turn-far", 6.)] {
        records.push(json!({"source":author,"kind":"node","id":id,"fields":{
            "x":field(json!({"value":5000.,"unit":"mm"})),"y":field(json!({"value":y,"unit":"m"})),
            "z":field(json!({"value":0.,"unit":"in"}))
        }}));
    }
    for (id, from, to) in [
        ("leg-in", "origin", "turn"),
        ("leg-out", "turn", "turn-far"),
    ] {
        records.push(json!({"source":author,"kind":"pipe","id":id,"fields":{
            "section":field(json!("layout-section")), "material":field(json!("layout-material")),
            "from_node":field(json!(from)), "to_node":field(json!(to)),
            "local_y_x":quantity(0.), "local_y_y":quantity(0.), "local_y_z":quantity(1.)
        }}));
    }
    for (kind, id, fields) in [
        ("condition", "hot", json!({"name":field(json!("Hot run"))})),
        (
            "condition",
            "unused-condition",
            json!({"name":field(json!("Spare"))}),
        ),
        (
            "case",
            "run-case",
            json!({"temperature_condition":field(json!("hot")),"use_added_weight":field(json!(false))}),
        ),
        (
            "case",
            "test-case",
            json!({"hydrostatic":field(json!(true))}),
        ),
    ] {
        records.push(json!({"source":author,"kind":kind,"id":id,"fields":fields}));
    }
    Model::open(&raw.to_string()).unwrap()
}
