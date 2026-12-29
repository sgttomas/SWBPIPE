//! A single direct creation can take material, section and other selected columns from its junction.
#[path = "support/isolated.rs"]
mod isolated;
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
fn a_joint_supplies_the_following_row_and_its_condition_instead_of_the_replaced_pipe() {
    let list = catalogue();
    let mut data = starting();
    let rows = data["records"].as_array_mut().unwrap();
    let span = rows.iter_mut().find(|row| row["id"] == "pipe").unwrap();
    let mut joint = json!({"kind":"expansion_joint","id":"joint","source":span["source"],
        "fields":{"replaces_span":field(json!("pipe"))}});
    for key in ["material", "section", "from_node", "to_node"] {
        joint["fields"][key] = span["fields"][key].clone();
    }
    for key in [
        "installation_temperature",
        "insulation_thickness",
        "exposed_to_wind",
    ] {
        joint["fields"][key] = span["fields"].as_object_mut().unwrap().remove(key).unwrap();
    }
    rows.push(joint);
    let hot = rows
        .iter_mut()
        .find(|row| row["id"] == "hot-source")
        .unwrap();
    hot["fields"]["element"] = field(json!("joint"));
    for actor in AUTHORS {
        let start = model(&data);
        let mut editor = Editor::new(&list, start.clone(), ()).unwrap();
        let batch = json!([branch("end"), condition("hot")]);
        let changes = apply(&mut editor, actor, &batch);
        for (index, source) in ["joint", "hot-source"].iter().enumerate() {
            for field in batch[index]["arguments"]["carried"].as_array().unwrap() {
                let name = field.as_str().unwrap();
                let entry = &changes[index].entries[name];
                assert_eq!(
                    &entry.value,
                    start.get(source).unwrap().entered(name).unwrap()
                );
                assert_eq!(
                    entry.source.origin,
                    Origin::Carried {
                        record: source.to_string(),
                        field: name.into(),
                    }
                );
            }
        }
        assert!(reject(&mut editor, actor, &condition("cold")).contains("No matching row on joint"));
        let mut other = data.clone();
        secondary(&mut other, "pipe", "to_node", "end");
        other["records"].as_array_mut().unwrap().last_mut().unwrap()["fields"]["section"] =
            field(json!("bound-size"));
        let mut conflicted = Editor::new(&list, model(&other), ()).unwrap();
        assert!(reject(&mut conflicted, actor, &branch("end")).contains("disagree on section"));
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

fn secondary(document: &mut Value, kind: &str, key: &str, start: &str) {
    let rows = document["records"].as_array_mut().unwrap();
    let mut neighbour = rows.iter().find(|row| row["id"] == "pipe").unwrap().clone();
    neighbour["id"] = json!("second");
    neighbour["kind"] = json!(kind);
    neighbour.as_object_mut().unwrap().remove("kept");
    let fields = neighbour["fields"].as_object_mut().unwrap();
    fields.retain(|key, _| {
        [
            "material",
            "section",
            "installation_temperature",
            "insulation_thickness",
            "exposed_to_wind",
        ]
        .contains(&key.as_str())
    });
    fields.insert(key.into(), field(json!(start)));
    rows.push(neighbour);
}

#[test]
fn the_run_side_of_a_branch_supplies_or_contradicts_a_root_column_for_either_actor() {
    let list = catalogue();
    for kind in ["branch", "olet"] {
        for actor in AUTHORS {
            let mut data = starting();
            secondary(&mut data, kind, "run_node", "origin");
            let second = data["records"].as_array_mut().unwrap().last_mut().unwrap();
            second["fields"]["section"] = field(json!("bound-size"));
            let mut editor = Editor::new(&list, model(&data), ()).unwrap();
            assert_eq!(
                reject(&mut editor, actor, &branch("origin")),
                "The elements at origin disagree on section"
            );
            data["records"].as_array_mut().unwrap().last_mut().unwrap()["fields"]["run_node"] =
                field(json!("unused-node"));
            let node = data["records"]
                .as_array_mut()
                .unwrap()
                .iter_mut()
                .find(|r| r["id"] == "unused-node")
                .unwrap();
            node["fields"] = json!({"x":field(json!({"value":4,"unit":"m"})),
                "y":field(json!({"value":1,"unit":"m"})),"z":field(json!({"value":0,"unit":"m"}))});
            let mut from = branch("unused-node");
            from["arguments"]["values"]["to_node"] = json!("origin");
            let mut editor = Editor::new(&list, model(&data), ()).unwrap();
            let result = apply(&mut editor, actor, &from);
            assert_eq!(
                result[0].entries["section"].source.origin,
                Origin::Carried {
                    record: "second".into(),
                    field: "section".into()
                }
            );
        }
    }
}

#[test]
fn a_predecessor_takes_priority_and_only_bitwise_equal_values_can_be_offered_at_a_root() {
    let list = catalogue();
    for actor in AUTHORS {
        for start in ["origin", "end"] {
            let mut data = starting();
            secondary(&mut data, "pipe", "from_node", start);
            let mut editor = Editor::new(&list, model(&data), ()).unwrap();
            let result = apply(&mut editor, actor, &branch(start));
            assert_eq!(
                result[0].entries["section"].source.origin,
                Origin::Carried {
                    record: "pipe".into(),
                    field: "section".into()
                }
            );
            for (key, quantity) in [
                (
                    "installation_temperature",
                    json!({"value":0.0,"unit":"degC"}),
                ),
                ("insulation_thickness", json!({"value":1.25,"unit":"mm"})),
            ] {
                let mut changed = data.clone();
                changed["records"]
                    .as_array_mut()
                    .unwrap()
                    .last_mut()
                    .unwrap()["fields"][key] = field(quantity);
                let mut editor = Editor::new(&list, model(&changed), ()).unwrap();
                if start == "end" {
                    apply(&mut editor, actor, &branch(start));
                } else {
                    assert_eq!(
                        reject(&mut editor, actor, &branch(start)),
                        format!("The elements at {start} disagree on {key}")
                    );
                }
            }
        }
    }
}

#[test]
fn empty_lists_are_typed_inputs_but_null_and_a_carried_import_are_refused() {
    let list = catalogue();
    for actor in AUTHORS {
        let mut editor = Editor::new(&list, model(&starting()), ()).unwrap();
        let mut pipe = branch("end");
        pipe["arguments"]["values"]["material"] = json!("material");
        pipe["arguments"]["values"]["section"] = json!("section");
        let mut values = condition("cold");
        values["arguments"]["values"]["temperature"] = json!({"value":270,"unit":"K"});
        pipe["arguments"]["carried"] = Value::Null;
        reject(&mut editor, actor, &pipe);
        pipe["arguments"]["carried"] = json!([]);
        values["arguments"]["carried"] = Value::Null;
        reject(&mut editor, actor, &json!([pipe, values]));
        values["arguments"]["carried"] = json!([]);
        for item in [&pipe, &branch("end")] {
            assert!(editor
                .check_import_record(actor, "ticket", "demo", "row", &item.to_string())
                .is_err());
            assert!(editor
                .import_record(actor, "ticket", "demo", "row", &item.to_string())
                .is_err());
        }
        let receipt = apply(&mut editor, actor, &json!([pipe, values]));
        for change in receipt {
            for entry in change.entries.values() {
                assert_eq!(
                    entry.source.origin,
                    if actor == Author::Person {
                        Origin::Entered {}
                    } else {
                        Origin::EnteredByAssistant {}
                    }
                );
            }
        }
    }
}

#[test]
fn discovery_checks_carried_columns_in_the_declared_examples() {
    use open_pipe_stress_operation_applier::editor::Catalogue;
    let path = std::env::temp_dir().join(format!("carried-example-{}", std::process::id()));
    std::fs::create_dir(&path).unwrap();
    for (name, raw) in isolated::expansions() {
        std::fs::write(path.join(name), raw).unwrap();
    }
    let example = path.join("sample.json");
    let check = |record: &str, carried: Value| {
        let descriptor = json!({"name":"plant","description":"Plant an example","effect":{"action":"create","record":record},
            "example":{"position":0,"target":"sample","values":{"name":"Test"},"carried":carried}});
        std::fs::write(&example, descriptor.to_string()).unwrap();
        Catalogue::discover(&path).is_ok()
    };
    let answers = [
        check("pipe", json!(["material"])),
        check("pipe", json!(["section", "section"])),
        check("pipe", json!(["name"])),
        check("node", json!(["section"])),
        check("pipe", json!(["occult"])),
    ];
    std::fs::remove_dir_all(&path).unwrap();
    assert_eq!(answers, [true, false, false, false, false]);
}

#[test]
fn a_row_refuses_an_installation_temperature_below_absolute_zero_from_either_source() {
    let list = catalogue();
    let mut data = starting();
    let row = data["records"]
        .as_array_mut()
        .unwrap()
        .iter_mut()
        .find(|r| r["id"] == "pipe")
        .unwrap();
    row["fields"]["installation_temperature"] = field(json!({"value":-300,"unit":"degC"}));
    for actor in AUTHORS {
        let mut editor = Editor::new(&list, model(&data), ()).unwrap();
        assert!(reject(&mut editor, actor, &branch("end")).contains("installation_temperature"));
        let mut typed = branch("end");
        typed["arguments"]["carried"] = json!(["section", "material"]);
        typed["arguments"]["values"]["installation_temperature"] = json!({"value":0,"unit":"K"});
        assert!(reject(&mut editor, actor, &typed).contains("installation_temperature"));
    }
}

#[test]
fn fittings_can_decline_the_section_and_carry_a_pending_value_without_confirming_its_source() {
    let list = catalogue();
    let mut data = starting();
    let pipe = data["records"]
        .as_array_mut()
        .unwrap()
        .iter_mut()
        .find(|r| r["id"] == "pipe")
        .unwrap();
    pipe["fields"]["material"]["entered"]["source"] =
        json!({"origin":{"kind":"entered_by_assistant"},"author":"assistant","pending":true});
    let layer = [
        "insulation_density",
        "lining_thickness",
        "lining_density",
        "coating_thickness",
        "coating_density",
    ];
    for key in layer {
        pipe["fields"][key] =
            field(json!({"value":2.5,"unit":if key.ends_with("density") {"kg/m^3"}else{"mm"}}));
    }
    let base = model(&data);
    let descriptor: Value =
        serde_json::from_str(include_str!("../declarations/insert_component_symbol.json")).unwrap();
    let q = |number, unit: &str| json!({"value":number,"unit":unit});
    for actor in AUTHORS {
        for kind in ["valve", "flange"] {
            for use_section in [true, false] {
                let mut editor = Editor::new(&list, base.clone(), ()).unwrap();
                let mut request = create(
                    descriptor["name"].as_str().unwrap(),
                    "fitting-2",
                    0,
                    json!({
                    "from_node":"end","to_node":"origin","use_pipe_section":use_section,
                    "geometry_source":"Measured example","stiffness_behaviour_reference":"Rigid trial",
                    "rigid_body_length":q(2.,"m"),"end_a_size":q(100.,"mm"),"end_b_size":q(100.,"mm"),
                    "component_weight":q(1.,"kN"),"centre_of_gravity_x":q(0.,"m"),
                    "centre_of_gravity_y":q(0.,"m"),"centre_of_gravity_z":q(0.,"m")}),
                );
                let mut selected = Vec::from(layer);
                selected.push("material");
                if use_section {
                    selected.push("section");
                }
                request["arguments"]["record"] = json!(kind);
                request["arguments"]["carried"] = json!(selected);
                let result = apply(&mut editor, actor, &request);
                assert_eq!(editor.model().get("pipe"), base.get("pipe"));
                let row = editor.model().get("fitting-2").unwrap();
                assert_eq!(row.entered("section").is_some(), use_section);
                for key in selected {
                    let entry = &result[0].entries[key];
                    assert_eq!(entry.source.author, actor);
                    assert_eq!(entry.source.pending, actor == Author::Assistant);
                    assert_eq!(
                        entry.source.origin,
                        Origin::Carried {
                            record: "pipe".into(),
                            field: key.into()
                        }
                    );
                    assert_eq!(row.entered(key), base.get("pipe").unwrap().entered(key));
                }
            }
        }
    }
}

#[test]
fn a_condition_column_requires_both_the_new_element_and_the_chosen_condition() {
    let list = catalogue();
    let initial = model(&starting());
    for actor in AUTHORS {
        for field in ["element", "condition"] {
            let mut editor = Editor::new(&list, initial.clone(), ()).unwrap();
            let mut values = condition("hot");
            values["arguments"]["values"]
                .as_object_mut()
                .unwrap()
                .remove(field);
            assert_eq!(
                reject(&mut editor, actor, &json!([branch("end"), values])),
                format!("Missing hot-next.{field}")
            );
            assert!(editor.model().get("new").is_none());
        }
    }
}

#[test]
fn history_keeps_the_sources_of_columns_carried_into_new_rows() {
    use open_pipe_stress_operation_applier::editor::{History, RequestScope, Travel};
    use Author::{Assistant, Person};

    let list = catalogue();
    let mut data = starting();
    let pipe = data["records"]
        .as_array_mut()
        .unwrap()
        .iter_mut()
        .find(|row| row["id"] == "pipe")
        .unwrap();
    for (key, value) in [("local_y_x", 0), ("local_y_y", 1), ("local_y_z", 0)] {
        pipe["fields"][key] = field(json!({"value": value, "unit":"1"}));
    }
    let start = Editor::new(&list, model(&data), ()).unwrap();
    let request = RequestScope {
        session: "designer".into(),
        sequence: 1,
    };
    let rename = json!({"id":"name","operation":"rename_node",
        "arguments":{"target":"origin","values":{"name":"Inlet"}}})
    .to_string();
    let positive_zero = json!({"id":"temperature","operation":"set_field","arguments":{
        "record":"pipe","target":"pipe","values":{"installation_temperature":{"value":0.0,"unit":"degC"}}}});
    let pressure = json!({"id":"pressure","operation":"update_condition_set","arguments":{
        "record":"operating_values","target":"hot-source","values":{"pressure":{"value":210,"unit":"kPa"}}}});
    let rows = json!([branch("end"), condition("cold"), condition("hot")]).to_string();
    for (edit, dependent, expected) in [
        (positive_zero, "new", 0.0_f64),
        (pressure, "hot-next", -0.0_f64),
    ] {
        let setup = edit.to_string();
        for actor in AUTHORS {
            let mut history = History::new(start.clone());
            history
                .apply_assistant(request.clone(), "initial", &setup)
                .unwrap();
            history.apply(Person, "name", &rename).unwrap();
            let receipts = history.apply(actor, "rows", &rows).unwrap();
            let carried = history
                .model()
                .get("new")
                .unwrap()
                .quantity("installation_temperature")
                .unwrap();
            assert_eq!(carried.value.to_bits(), expected.to_bits());
            let assembled = history.model().stored().to_owned();
            let steps = json!(history.steps().collect::<Vec<_>>());
            let error = history
                .travel(Person, "remove source", Travel::UndoRequest(1))
                .unwrap_err();
            assert!(
                error.contains(&format!("edit to {dependent} depends on")),
                "{error}"
            );
            assert_eq!(history.model().stored(), assembled);
            assert_eq!(json!(history.steps().collect::<Vec<_>>()), steps);

            history
                .travel(Assistant, "undo name", Travel::UndoStep(2))
                .unwrap();
            let mut independent = start.clone();
            independent.apply(Assistant, "initial", &setup).unwrap();
            independent.apply(actor, "rows", &rows).unwrap();
            assert_eq!(history.model().stored(), independent.model().stored());
            history
                .travel(Person, "restore name", Travel::Redo)
                .unwrap();
            assert_eq!(history.model().stored(), assembled);

            let undo = history.travel(Person, "remove rows", Travel::Undo).unwrap();
            assert_eq!(undo.changes, receipts);
            history
                .travel(Person, "remove source", Travel::UndoRequest(1))
                .unwrap();
            let mut named = start.clone();
            named.apply(Person, "name", &rename).unwrap();
            assert_eq!(history.model().stored(), named.model().stored());
            assert!(history
                .travel(Assistant, "restore rows", Travel::RedoStep(3))
                .is_err());
            assert_eq!(history.model().stored(), named.model().stored());
            history
                .travel(Assistant, "restore source", Travel::Redo)
                .unwrap();
            history
                .travel(Assistant, "restore rows", Travel::Redo)
                .unwrap();
            assert_eq!(history.model().stored(), assembled);
            assert_eq!(json!(history.steps().collect::<Vec<_>>()), steps);
        }
    }
}
