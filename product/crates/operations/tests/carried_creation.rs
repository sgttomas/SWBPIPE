//! A single direct creation can take material, section and other selected columns from its junction.
#[path = "support/editor.rs"]
mod fixture;
#[path = "support/requests.rs"]
mod requests;

use open_pipe_stress_canonical_json::model::{Author, Model, Origin};
use open_pipe_stress_operation_applier::editor::Editor;
use requests::*;
use serde_json::{json, Value};

fn field(value: Value) -> Value {
    json!({"entered":{"value":value,"source":{"origin":{"kind":"entered"},"author":"person","pending":false}}})
}

fn starting() -> Value {
    let mut data: Value = serde_json::from_str(fixture::document().stored()).unwrap();
    let source = data["project"]["source"].clone();
    let rows = data["records"].as_array_mut().unwrap();
    let row = rows.iter_mut().find(|row| row["id"] == "pipe").unwrap();
    row["fields"]["from_node"] = field(json!("origin"));
    row["fields"]["section"] = field(json!("section"));
    row["fields"]["material"] = field(json!("material"));
    row["fields"]["installation_temperature"] = field(json!({"value":-0.0,"unit":"degC"}));
    row["fields"]["insulation_thickness"] = field(json!({"value":1.25,"unit":"in"}));
    row["fields"]["exposed_to_wind"] = field(json!(false));
    for (name, temperature) in [("hot", 350), ("cold", 270)] {
        rows.push(json!({"kind":"condition","id":name,"source":source,"fields":{"name":field(json!(name))}}));
        rows.push(json!({"kind":"operating_values","id":format!("{name}-source"),"source":source,
            "fields":{"element":field(json!("pipe")),"condition":field(json!(name)),
            "temperature":field(json!({"value":temperature,"unit":"K"})),
            "pressure":field(json!({"value":180,"unit":"kPa"})),
            "contents_name":field(json!("Water")),"contents_density":field(json!({"value":950,"unit":"kg/m^3"}))}}));
    }
    data
}
fn model(data: &Value) -> Model {
    Model::open(&data.to_string()).unwrap()
}

fn branch(from: &str) -> Value {
    json!({"id":"row","operation":"connect_pipe_run","arguments":{"target":"new","position":0,
        "values":{"from_node":from,"to_node":"bend-start","local_y_x":{"value":0,"unit":"1"},
        "local_y_y":{"value":0,"unit":"1"},"local_y_z":{"value":1,"unit":"1"}},
        "carried":["section","material","installation_temperature","insulation_thickness","exposed_to_wind"]}})
}
fn condition(id: &str) -> Value {
    json!({"id":id,"operation":"assign_condition_set","arguments":{"target":format!("{id}-next"),"position":1,
        "values":{"condition":id,"element":"new"},"carried":["temperature","pressure","contents_name","contents_density"]}})
}

#[test]
fn created_values_and_their_receipts_identify_the_actual_source_and_condition() {
    let list = catalogue();
    for actor in AUTHORS {
        let start = model(&starting());
        let mut editor = Editor::new(&list, start.clone(), ()).unwrap();
        let batch = json!([branch("end"), condition("cold"), condition("hot")]);
        let receipts = apply(&mut editor, actor, &batch);
        for (i, from) in ["pipe", "cold-source", "hot-source"].iter().enumerate() {
            let change = &receipts[i];
            let row = editor.model().get(&change.target).unwrap();
            for field in batch[i]["arguments"]["carried"].as_array().unwrap() {
                let key = field.as_str().unwrap();
                let entry = &change.entries[key];
                assert_eq!(&entry.value, start.get(from).unwrap().entered(key).unwrap());
                assert_eq!(
                    entry.source.origin,
                    Origin::Carried {
                        record: from.to_string(),
                        field: key.to_string()
                    }
                );
                assert_eq!(entry.source.author, actor);
                assert_eq!(entry.source.pending, actor == Author::Assistant);
                assert_eq!(row.fields[key].entered.as_ref(), Some(entry));
            }
            for key in batch[i]["arguments"]["values"].as_object().unwrap().keys() {
                assert_eq!(
                    change.entries[key].source.origin,
                    match actor {
                        Author::Person => Origin::Entered {},
                        Author::Assistant => Origin::EnteredByAssistant {},
                    }
                );
            }
        }
        let row = editor.model().get("new").unwrap();
        assert_eq!(
            row.quantity("installation_temperature")
                .unwrap()
                .value
                .to_bits(),
            (-0.0f64).to_bits()
        );
        assert_eq!(row.quantity("insulation_thickness").unwrap().unit, "in");
        assert!(row.entered("coating_density").is_none());
        let mut typed = branch("end");
        typed["arguments"]["target"] = json!("another");
        typed["arguments"]["values"]["section"] = json!("section");
        typed["arguments"]["carried"] = json!(["material"]);
        let receipt = apply(&mut editor, actor, &typed);
        assert_eq!(
            receipt[0].entries["section"].source.origin,
            receipt[0].entries["from_node"].source.origin
        );
    }
}

#[test]
fn an_ambiguous_root_refuses_only_the_columns_on_which_the_incident_elements_differ() {
    let list = catalogue();
    let mut data = starting();
    let mut editor = Editor::new(&list, model(&data), ()).unwrap();
    apply(&mut editor, Author::Person, &branch("origin"));
    let mut other = data["records"]
        .as_array()
        .unwrap()
        .iter()
        .find(|r| r["id"] == "pipe")
        .unwrap()
        .clone();
    other["id"] = json!("another");
    other["fields"].as_object_mut().unwrap().remove("line");
    other["fields"]["to_node"] = field(json!("bend-end"));
    other["fields"]["section"] = field(json!("bound-size"));
    other.as_object_mut().unwrap().remove("kept");
    data["records"].as_array_mut().unwrap().push(other);
    let mut editor = Editor::new(&list, model(&data), ()).unwrap();
    reject(&mut editor, Author::Person, &branch("origin"));
    let mut typed = branch("origin");
    typed["arguments"]["values"]["section"] = json!("section");
    typed["arguments"]["carried"] = json!(["material"]);
    apply(&mut editor, Author::Person, &typed);
    let mut another = branch("end");
    another["arguments"]["target"] = json!("further");
    apply(&mut editor, Author::Person, &another);
}

#[test]
fn a_side_connection_and_a_junction_without_unanimous_operating_values() {
    let list = catalogue();
    let mut data = starting();
    let rows = data["records"].as_array_mut().unwrap();
    let mut tee = rows.iter().find(|r| r["id"] == "pipe").unwrap().clone();
    tee["kind"] = json!("tee");
    tee["id"] = json!("junction");
    tee.as_object_mut().unwrap().remove("kept");
    let fields = tee["fields"].as_object_mut().unwrap();
    fields.retain(|key, _| ["from_node", "to_node", "material", "section"].contains(&key.as_str()));
    fields.insert("to_node".into(), field(json!("bend-start")));
    fields.insert("branch_node".into(), field(json!("side")));
    rows.push(
        json!({"kind":"node","id":"side","source":tee["source"],"fields":{
            "x":field(json!({"value":1,"unit":"m"})),
            "y":field(json!({"value":4,"unit":"m"})),
            "z":field(json!({"value":0,"unit":"m"}))
        }}),
    );
    rows.push(tee);
    let mut editor = Editor::new(&list, model(&data), ()).unwrap();
    let mut side = branch("side");
    side["arguments"]["carried"] = json!(["material", "section"]);
    let result = apply(&mut editor, Author::Person, &side);
    assert_eq!(
        result[0].entries["material"].source.origin,
        Origin::Carried {
            record: "junction".into(),
            field: "material".into(),
        }
    );
    let mut root = branch("origin");
    root["arguments"]["carried"] = json!(["material", "section"]);
    root["arguments"]["target"] = json!("next");
    root["arguments"]["values"]["to_node"] = json!("bend-end");
    let mut condition = condition("hot");
    condition["arguments"]["values"]["element"] = json!("next");
    let reason = reject(&mut editor, Author::Person, &json!([root, condition]));
    assert_eq!(reason, "No matching row on junction");
}

#[test]
fn an_unsupported_column_bad_link_or_missing_assignment_never_enters_a_partial_row() {
    let list = catalogue();
    let initial = model(&starting());
    let mut editor = Editor::new(&list, initial.clone(), ()).unwrap();
    for key in [
        "section",
        "from_node",
        "origin",
        "coating_density",
        "pressure",
        "",
    ] {
        let mut bad = branch("end");
        bad["arguments"]["carried"]
            .as_array_mut()
            .unwrap()
            .push(json!(key));
        reject(&mut editor, Author::Person, &bad);
    }
    for from in ["unused-node", "missing", "node", "bend-start"] {
        reject(&mut editor, Author::Person, &branch(from));
    }
    let mut invalid = branch("end");
    invalid["arguments"]["values"]["material"] = json!("material");
    reject(&mut editor, Author::Person, &invalid);
    let mut missing = branch("end");
    missing["arguments"]["values"]
        .as_object_mut()
        .unwrap()
        .remove("from_node");
    reject(&mut editor, Author::Person, &missing);
    for (key, value) in [("element", "absent"), ("condition", "absent")] {
        let mut wrong = condition("hot");
        wrong["arguments"]["values"][key] = json!(value);
        reject(&mut editor, Author::Person, &json!([branch("end"), wrong]));
    }
    let mut bad = condition("cold");
    bad["arguments"]["carried"] = json!(["insulation_thickness"]);
    reject(&mut editor, Author::Person, &json!([branch("end"), bad]));
    let mut unsupported = branch("end");
    unsupported["operation"] =
        serde_json::from_str::<Value>(include_str!("../declarations/create_node.json")).unwrap()
            ["name"]
            .clone();
    reject(&mut editor, Author::Person, &unsupported);
    editor
        .import_record(
            Author::Person,
            "request",
            "example",
            "source",
            &branch("end").to_string(),
        )
        .unwrap_err();
    assert_eq!(editor.model().stored(), initial.stored());
}
