//! Turn a pipe and a valve that carry entered weights, through the commands both clients use.
pub mod support;
use support::*;

type Point = [f64; 3];

fn vector(names: [&str; 3], at: Point, unit: &str) -> Value {
    names
        .into_iter()
        .zip(at)
        .map(|(key, v)| (key.to_owned(), q(v, unit)))
        .collect()
}

fn line() -> Model {
    let position = |at| vector(["x", "y", "z"], at, "m");
    let facing = ["local_y_x", "local_y_y", "local_y_z"];
    let mut pipe = vector(facing, [0., 1., 0.], "1");
    let mut valve = pipe.clone();
    for (row, ends) in [(&mut pipe, ["A", "B"]), (&mut valve, ["B", "C"])] {
        row["from_node"] = json!(ends[0]);
        row["to_node"] = json!(ends[1]);
        row["material"] = json!("material");
        row["section"] = json!("section");
    }
    valve["geometry_source"] = json!("Invented body");
    valve["stiffness_behaviour_reference"] = json!("Invented rigid body");
    valve["component_weight"] = q(500., "N");
    for key in ["rigid_body_length", "end_a_size", "end_b_size"] {
        valve[key] = q(0.2, "m");
    }
    for key in ["x", "y", "z"] {
        valve[format!("centre_of_gravity_{key}")] = q(0., "m");
    }
    let weight = |id: &str, element: &str, weight: bool| {
        let mut values = json!({"element":element,"axes":"local","z":q(-23.,"N/m")});
        if weight {
            values["is_weight"] = json!(true);
        }
        json!({"id":id,"operation":"create_primitive_load","arguments":{"target":id,"position":0,
            "record":"distributed_load","case":"case","values":values}})
    };
    let node = |id: &str, at: Point| json!({"id":id,"operation":"create_node","arguments":{"target":id,"position":0,"values":position(at)}});
    let steps = json!([
        node("A", [0., 0., 0.]),
        node("B", [3., 0., 0.]),
        node("C", [6., 0., 0.]),
        node("D", [3., 0., 4.]),
        {"id":"pipe","operation":"connect_pipe_run","arguments":{"target":"pipe","position":0,"values":pipe}},
        {"id":"valve","operation":"insert_component_symbol","arguments":{"target":"valve","position":0,
            "record":"valve","values":valve}},
        {"id":"case","operation":"create_load_case","arguments":{"target":"case","position":0,
            "values":{"category":"Weight","loads":[]}}},
        weight("hung", "pipe", true),
        weight("thrust", "pipe", false),
        weight("bonnet", "valve", true),
    ]);
    let list = catalogue();
    let session = start(&list, properties());
    command(
        &session,
        None,
        "apply_changes",
        &request(json!({"changes":steps}), 1),
    )
    .unwrap();
    session.current().1
}

fn force(model: &Model, id: &str) -> Point {
    let row = model.get(id).unwrap();
    ["x", "y", "z"].map(|key| row.quantity(key).map_or(0., |q| q.value))
}

fn close(actual: Point, expected: Point) {
    for (a, b) in actual.into_iter().zip(expected) {
        assert!((a - b).abs() < 1e-12 * 23., "{actual:?} {expected:?}");
    }
}

fn set(target: &str, record: &str, values: Value) -> Value {
    json!({"id":target,"operation":"set_field","arguments":{"target":target,"record":record,"values":values}})
}

#[test]
fn both_clients_keep_each_weight_fixed_and_undo_it_with_the_edit() {
    let before = line();
    let list = catalogue();
    let aim = vector(["local_y_x", "local_y_y", "local_y_z"], [0., 0., 1.], "1");
    let mut turned = aim.clone();
    turned["to_node"] = json!("D");
    turned["local_y_x"] = q(1., "1");
    turned["local_y_z"] = q(0., "1");
    // Why: Each pair is the fixed downward weight resolved by hand in the new axes of that member.
    for (call, hung, bonnet) in [
        (
            set("A", "node", json!({"z":q(4.,"m")})),
            [18.4, 0., -13.8],
            [0., 0., -23.],
        ),
        (set("pipe", "pipe", aim), [0., -23., 0.], [0., 0., -23.]),
        (
            json!({"id":"join","operation":"reconnect_pipe_run","arguments":{"target":"pipe",
                "connection":{"end":"from","previous":"A","node":"D","local_y":[1.,0.,0.]}}}),
            [23., 0., 0.],
            [0., 0., -23.],
        ),
        // Why: The valve now stands on B, so its first axis points up and the weight acts back along it.
        (
            set("valve", "valve", turned),
            [0., 0., -23.],
            [-23., 0., 0.],
        ),
    ] {
        for assistant in [false, true] {
            let session = start(&list, before.clone());
            let client = session.begin("client", "R").unwrap();
            let who = assistant.then_some(&client);
            let reply = apply(&session, who, call.clone(), 1).unwrap();
            let after = session.current().1;
            close(force(&after, "hung"), hung);
            close(force(&after, "bonnet"), bonnet);
            assert_eq!(after.get("thrust"), before.get("thrust"));
            let listed = reply["changes"][0]["records"].to_string();
            for id in ["hung", "bonnet"] {
                let moved = after.get(id) != before.get(id);
                assert_eq!(listed.contains(&format!("\"id\":\"{id}\"")), moved, "{id}");
            }
            command(&session, who, "undo", &request(json!({}), 2)).unwrap();
            assert_eq!(session.current().1.stored(), before.stored());
            command(&session, who, "redo", &request(json!({}), 3)).unwrap();
            assert_eq!(session.current().1.stored(), after.stored());
        }
    }
}

#[test]
fn a_refused_turn_names_the_weight_and_pipe_and_changes_nothing_for_either_client() {
    let mut data = line().records().clone();
    let couple =
        json!({"kind":"point_load","id":"couple","source":data.project.source,"fields":{}});
    let mut couple: swbpipe_model_records::model::Record = serde_json::from_value(couple).unwrap();
    let template = data.records.iter().find(|r| r.id == "hung").unwrap();
    for key in ["element", "is_weight"] {
        couple
            .fields
            .insert(key.into(), template.fields[key].clone());
    }
    let field = |value: Value| json!({"entered":{"source":data.project.source,"value":value}});
    for (key, value) in [
        ("axes", json!("model")),
        ("distance", q(1., "m")),
        ("moment_y", q(12., "N*m")),
    ] {
        couple
            .fields
            .insert(key.into(), serde_json::from_value(field(value)).unwrap());
    }
    data.records.push(couple);
    // Why: The other weights in its case show which way gravity acts on the couple.
    let case = data.records.iter_mut().find(|r| r.id == "case").unwrap();
    let loads = field(json!(["hung", "thrust", "bonnet", "couple"]));
    case.fields
        .insert("loads".into(), serde_json::from_value(loads).unwrap());
    let before = Model::from_records(data).unwrap();
    let list = catalogue();
    let lift = set("A", "node", json!({"z":q(4.,"m")}));
    let batch = json!({"changes":[set("C", "node", json!({"y":q(1.,"m")})), lift]});
    for assistant in [false, true] {
        let session = start(&list, before.clone());
        let client = session.begin("client", "R").unwrap();
        let who = assistant.then_some(&client);
        for name in ["check_changes", "apply_changes"] {
            let reason = command(&session, who, name, &request(batch.clone(), 1)).unwrap_err();
            for word in ["couple", "pipe", "moment arm"] {
                assert!(reason.contains(word), "{reason}");
            }
        }
        let reason = apply(&session, who, lift.clone(), 1).unwrap_err();
        assert!(reason.contains("couple"), "{reason}");
        assert_eq!(session.current().0, 1);
        assert_eq!(session.current().1.stored(), before.stored());
    }
}
