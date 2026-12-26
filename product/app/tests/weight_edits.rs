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

fn eccentric_valve(list: &Capabilities) -> Model {
    let node = |id, x, y| {
        step(
            "create_node",
            id,
            json!({"x":q(x,"m"),"y":q(y,"m"),"z":q(0.,"m")}),
        )
    };
    let member = |from: &str, to: &str| {
        json!({
            "from_node":from, "to_node":to, "material":"material", "section":"section",
            "local_y_x":q(0.,"1"), "local_y_y":q(0.,"1"), "local_y_z":q(1.,"1")
        })
    };
    let mut valve = member("B", "C");
    valve.as_object_mut().unwrap().extend(
        json!({
            "geometry_source":"Invented", "modifier_source":"Invented",
            "use_pipe_section":true, "rigid_body_length":q(1.,"m"), "end_a_size":q(200.,"mm"),
            "end_b_size":q(200.,"mm"), "stiffness_behaviour_reference":"Invented",
            "stiffness_scale":q(10.,"1"), "component_weight":q(1000.,"N"),
            "centre_of_gravity_x":q(-500.,"mm"), "centre_of_gravity_y":q(0.25,"m"),
            "centre_of_gravity_z":q(0.,"m")
        })
        .as_object()
        .unwrap()
        .clone(),
    );
    let changes = json!([
        node("A",0.,0.),node("B",2.,0.),node("C",3.,0.),node("D",5.,0.),node("E",2.,1.),
        step("create_node","F",json!({"x":q(2.,"m"),"y":q(0.,"m"),"z":q(1.,"m")})),
        step("connect_pipe_run","AB",member("A","B")),
        step("connect_pipe_run","CD",member("C","D")),
        {"id":"V","operation":"insert_component_symbol","arguments":{"target":"V","position":0,
            "record":"valve","values":valve}},
        step("create_load_case","case",json!({"category":"Weight","loads":[],"pressure_regions":[]}))
    ]);
    let session = start(list, properties());
    command(
        &session,
        None,
        "apply_changes",
        &request(json!({"changes":changes}), 1),
    )
    .unwrap();
    let mut data = session.current().1.records().clone();
    let row = data.records.iter_mut().find(|r| r.id == "V").unwrap();
    let z = row
        .fields
        .get_mut("centre_of_gravity_z")
        .unwrap()
        .entered
        .as_mut()
        .unwrap();
    z.source.note = Some("On the valve midplane".into());
    Model::from_records(data).unwrap()
}

// Why: The session planner excludes valves, so the generator needs the edited static projection.
fn generated_case(model: &Model) -> Value {
    use swbpipe_case_solving::self_weight::{
        SelfWeightGravity, SelfWeightRequest, generate_self_weight_operations,
    };
    assert!(model.weight_plan_model().unwrap_err().contains("valve[V]"));
    let projection = model.straight_static_input().unwrap();
    let hash = open_pipe_stress_operation_applier::sha256_hex(
        &swbpipe_model_records::canonical_json(&projection["model"]),
    );
    let input = serde_json::from_value(projection["model"].clone()).unwrap();
    let request = SelfWeightRequest {
        case_id: "generated".into(),
        label: "Valve weight".into(),
        pipe_refs: vec!["V".into()],
        gravity: SelfWeightGravity {
            value: -9.81,
            unit: "m/s^2".into(),
            axis: "global_z".into(),
        },
        provenance: "Invented".into(),
        source_model_hash: format!("sha256:{hash}"),
    };
    let plan = generate_self_weight_operations(&input, &request).unwrap();
    assert!(plan.warnings.is_empty());
    let mut drafts = plan
        .changes
        .iter()
        .map(|change| serde_json::from_str::<Value>(&change.after).unwrap());
    let mut case = drafts.next().unwrap();
    case["primitive_loads"] = Value::Array(drafts.collect());
    case
}

fn valve_loads(model: &Model, at: &str) -> [Point; 2] {
    let case = generated_case(model);
    assert_eq!(case["primitive_loads"].as_array().unwrap().len(), 3);
    loads_at(&case, at)
}

fn loads_at(case: &Value, at: &str) -> [Point; 2] {
    let mut loads = [[0.; 3]; 2];
    for load in case["primitive_loads"].as_array().unwrap() {
        assert_eq!(load["target"], json!({"type":"node","node":at}));
        let direction = load["direction"].as_str().unwrap();
        let i = [
            "global_x",
            "global_y",
            "global_z",
            "rotation_x",
            "rotation_y",
            "rotation_z",
        ]
        .iter()
        .position(|s| *s == direction)
        .unwrap();
        assert_eq!(load["magnitude"]["unit"], ["N", "N*m"][i / 3]);
        loads[i / 3][i % 3] += load["magnitude"]["value"].as_f64().unwrap();
    }
    loads
}

fn original_weight_is_current(model: &Model, case: &Value, current: bool) {
    use swbpipe_case_solving::self_weight::{AppliedSelfWeightState, inspect_applied_self_weight};
    let mut projection = model.straight_static_input().unwrap()["model"].take();
    projection["load_cases"] = json!([case]);
    let status = inspect_applied_self_weight(&serde_json::from_value(projection).unwrap(), None);
    assert_eq!(status.len(), 3);
    for primitive in status {
        assert_eq!(
            primitive.state,
            if current {
                AppliedSelfWeightState::Fresh
            } else {
                AppliedSelfWeightState::Stale
            }
        );
    }
}

fn move_c() -> Value {
    set("C", "node", json!({"x":q(2.,"m"),"y":q(1.,"m")}))
}

fn shift(pipes: &[&str]) -> Value {
    json!({"id":"shift","operation":"transform_pipe_run","arguments":{"target":pipes[0],"run":{
        "pipes":pipes,"mode":"in_place","transform":{"kind":"translate",
        "translation":{"x":-1.,"y":1.,"z":0.,"unit":"m"}}}}})
}

#[test]
fn a_valve_turns_with_its_chord_for_both_clients() {
    let list = catalogue();
    let before = eccentric_valve(&list);
    let old_case = generated_case(&before);
    let down = [0., 0., -1000.];
    let original = [down, [-250., -500., 0.]];
    assert_eq!(valve_loads(&before, "C"), original);
    // Why: The turned arm (-0.25, -0.5, 0) m crossed with the fixed downward force gives the moment at C.
    let turned = [down, [500., -250., 0.]];
    for (call, at, expected) in [
        (move_c(), "C", turned),
        (shift(&["CD"]), "C", turned),
        (shift(&["AB", "CD"]), "C", original),
        (set("C", "node", json!({"x":q(4.,"m")})), "C", original),
        (
            set("V", "valve", json!({"to_node":"A"})),
            "A",
            [down, [250., 500., 0.]],
        ),
        (
            set(
                "V",
                "valve",
                json!({"to_node":"E","local_y_z":q(0.,"1"),"local_y_x":q(1.,"1")}),
            ),
            "E",
            turned,
        ),
        (
            set(
                "V",
                "valve",
                json!({"to_node":"E","centre_of_gravity_x":q(100.,"mm"),
                    "centre_of_gravity_y":q(0.25,"m"),"centre_of_gravity_z":q(0.,"m")}),
            ),
            "E",
            [down, [-250., 100., 0.]],
        ),
        (set("V", "valve", json!({"to_node":"E"})), "E", turned),
        (
            set(
                "V",
                "valve",
                json!({"local_y_y":q(1.,"1"),"local_y_z":q(0.,"1")}),
            ),
            "C",
            original,
        ),
    ] {
        let actual = [false, true].map(|assistant| {
            let session = start(&list, before.clone());
            let client = session.begin("client", "R").unwrap();
            let who = assistant.then_some(&client);
            let batch = request(json!({"changes":[call]}), 1);
            let checked = command(&session, who, "check_changes", &batch).unwrap();
            assert_eq!(session.current().1.stored(), before.stored());
            let applied = apply(&session, who, call.clone(), 1).unwrap();
            assert!(applied["changes"][0]["records"].is_array());
            assert_eq!(
                checked["changes"][0]["records"],
                applied["changes"][0]["records"]
            );
            let after = session.current().1;
            let rows = applied["changes"][0]["records"].as_array().unwrap();
            let valve_changes = rows
                .iter()
                .filter(|r| r["after"]["record"]["id"] == "V")
                .count();
            assert_eq!(
                valve_changes,
                usize::from(after.get("V") != before.get("V"))
            );
            let loads = valve_loads(&after, at);
            original_weight_is_current(&after, &old_case, expected == original);
            let valve = after.get("V").unwrap();
            let prior = before.get("V").unwrap();
            assert_eq!(
                valve.fields["centre_of_gravity_z"],
                prior.fields["centre_of_gravity_z"]
            );
            for (axis, unit) in [("x", "mm"), ("y", "m")] {
                let key = format!("centre_of_gravity_{axis}");
                assert_eq!(valve.quantity(&key).unwrap().unit, unit);
                let field = &valve.fields[&key];
                if valve.quantity(&key) == prior.quantity(&key) {
                    assert_eq!(field, &prior.fields[&key]);
                } else {
                    let source = &field.entered.as_ref().unwrap().source;
                    assert_eq!(
                        source.author,
                        if assistant {
                            Author::Assistant
                        } else {
                            Author::Person
                        }
                    );
                    assert_eq!(source.pending, assistant);
                }
            }
            command(&session, who, "undo", &request(json!({}), 2)).unwrap();
            assert_eq!(session.current().1.stored(), before.stored());
            command(&session, who, "redo", &request(json!({}), 3)).unwrap();
            assert_eq!(session.current().1.stored(), after.stored());
            loads
        });
        assert_eq!(actual, [expected; 2], "{call}");
    }
}

#[test]
fn neither_client_can_rotate_the_pipes_past_the_unselected_valve() {
    let list = catalogue();
    let before = eccentric_valve(&list);
    let turn = json!({"operation":"transform_pipe_run","arguments":{"target":"AB","run":{
        "pipes":["AB","CD"],"mode":"in_place","transform":{"kind":"rotate",
        "origin":{"x":0.,"y":0.,"z":0.,"unit":"m"},"axis":{"x":0.,"y":0.,"z":1.},
        "angle":q(90.,"deg")}}}});
    for assistant in [false, true] {
        let session = start(&list, before.clone());
        let client = session.begin("client", "R").unwrap();
        let reason = apply(&session, assistant.then_some(&client), turn.clone(), 1).unwrap_err();
        assert!(reason.contains("valve") && reason.contains("V"), "{reason}");
        assert_eq!(session.current().0, 1);
        assert_eq!(session.current().1.stored(), before.stored());
    }
}

fn without(model: &Model, id: &str, fields: &[&str]) -> Model {
    let mut data = model.records().clone();
    let row = data.records.iter_mut().find(|r| r.id == id).unwrap();
    for key in fields {
        row.fields.remove(*key).unwrap();
    }
    Model::from_records(data).unwrap()
}

#[test]
fn ambiguous_valve_turns_refuse_the_whole_batch_for_both_clients() {
    let list = catalogue();
    let valve = eccentric_valve(&list);
    let no_y = without(&valve, "V", &["local_y_x", "local_y_y", "local_y_z"]);
    let partial = without(&valve, "V", &["centre_of_gravity_z"]);
    for (before, call, remedy) in [
        (&no_y, move_c(), "local y"),
        (&no_y, set("V", "valve", json!({"to_node":"A"})), "local y"),
        (&partial, move_c(), "all three"),
        (
            &valve,
            set(
                "V",
                "valve",
                json!({"to_node":"F","local_y_x":q(1.,"1"),"local_y_z":q(0.,"1")}),
            ),
            "local y",
        ),
        (
            &valve,
            set(
                "V",
                "valve",
                json!({"to_node":"E","centre_of_gravity_x":q(-500.,"mm")}),
            ),
            "all three",
        ),
    ] {
        let batch = request(
            json!({"changes":[set("D","node",json!({"x":q(6.,"m")})),call]}),
            1,
        );
        for assistant in [false, true] {
            let session = start(&list, before.clone());
            let client = session.begin("client", "R").unwrap();
            let who = assistant.then_some(&client);
            for name in ["check_changes", "apply_changes"] {
                let reason = command(&session, who, name, &batch).unwrap_err();
                assert!(
                    reason.contains("V")
                        && reason.contains("centre of gravity")
                        && reason.contains(remedy),
                    "{reason}"
                );
                assert_eq!(session.current().0, 1);
                assert_eq!(session.current().1.stored(), before.stored());
            }
        }
    }
}

#[test]
fn an_axial_or_zero_arm_follows_a_flange_without_roll() {
    let list = catalogue();
    let valve = eccentric_valve(&list);
    for x in [-500., 0.] {
        let mut data = without(&valve, "V", &["local_y_x", "local_y_y", "local_y_z"])
            .records()
            .clone();
        let row = data.records.iter_mut().find(|r| r.id == "V").unwrap();
        row.kind = "flange".into();
        for (key, value) in [
            ("centre_of_gravity_x", q(x, "mm")),
            ("centre_of_gravity_y", q(0., "m")),
        ] {
            row.fields
                .get_mut(key)
                .unwrap()
                .entered
                .as_mut()
                .unwrap()
                .value = serde_json::from_value(value).unwrap();
        }
        let before = Model::from_records(data).unwrap();
        for assistant in [false, true] {
            let session = start(&list, before.clone());
            let client = session.begin("client", "R").unwrap();
            let who = assistant.then_some(&client);
            let reverse = set("V", "flange", json!({"to_node":"A"}));
            let stretch = set("C", "node", json!({"x":q(4.,"m")}));
            let batch = request(json!({"changes":[stretch,reverse]}), 1);
            let preview = command(&session, who, "check_changes", &batch).unwrap();
            let result = command(&session, who, "apply_changes", &batch).unwrap();
            assert_eq!(result["changes"], preview["changes"]);
            let after = session.current().1;
            let flange = after.get("V").unwrap();
            assert_eq!(flange.quantity("centre_of_gravity_x").unwrap().value, -x);
            assert_eq!(flange.quantity("centre_of_gravity_y").unwrap().value, 0.);
            assert!(flange.entered("local_y_z").is_none());
            command(&session, who, "undo", &request(json!({}), 2)).unwrap();
            assert_eq!(session.current().1.stored(), before.stored());
            command(&session, who, "redo", &request(json!({}), 3)).unwrap();
            assert_eq!(session.current().1.stored(), after.stored());

            let session = start(&list, before.clone());
            let client = session.begin("client", "R").unwrap();
            apply(&session, assistant.then_some(&client), move_c(), 1).unwrap();
            let turned = session.current().1;
            let flange = turned.get("V").unwrap();
            assert_eq!(flange.quantity("centre_of_gravity_x").unwrap().value, 0.);
            assert_eq!(
                flange.quantity("centre_of_gravity_y").unwrap().value,
                x / 1000.
            );
        }
    }
}

fn unchanged_valve(list: &Capabilities, before: Model) {
    for assistant in [false, true] {
        let session = start(list, before.clone());
        let client = session.begin("client", "R").unwrap();
        apply(&session, assistant.then_some(&client), move_c(), 1).unwrap();
        let after = session.current().1;
        let node = after.get("C").unwrap();
        assert_eq!(node.quantity("x").unwrap().value, 2.);
        assert_eq!(node.quantity("y").unwrap().value, 1.);
        assert_eq!(after.get("V"), before.get("V"));
    }
}

#[test]
fn a_turn_does_not_supply_a_missing_offset() {
    let list = catalogue();
    let valve = eccentric_valve(&list);
    let missing = without(
        &valve,
        "V",
        &[
            "centre_of_gravity_x",
            "centre_of_gravity_y",
            "centre_of_gravity_z",
        ],
    );
    unchanged_valve(&list, missing);
}

#[test]
fn placing_the_first_chord_keeps_the_entered_offset() {
    let list = catalogue();
    let valve = eccentric_valve(&list);
    unchanged_valve(&list, without(&valve, "C", &["y"]));
}

#[test]
fn the_old_reference_determines_roll_out_of_plane() {
    let list = catalogue();
    let before = eccentric_valve(&list);
    let turn = set(
        "C",
        "node",
        json!({"x":q(2.,"m"),"y":q(3.,"m"),"z":q(4.,"m")}),
    );
    // Why: The arm is -0.5 m along (0, 3/5, 4/5) and -0.25 m along the new third axis (+X).
    for assistant in [false, true] {
        let session = start(&list, before.clone());
        let client = session.begin("client", "R").unwrap();
        apply(&session, assistant.then_some(&client), turn.clone(), 1).unwrap();
        let after = session.current().1;
        let valve = after.get("V").unwrap();
        close(
            ["x", "y", "z"].map(|axis| {
                valve
                    .quantity(&format!("centre_of_gravity_{axis}"))
                    .unwrap()
                    .value
            }),
            [-250., -0.3, -0.4],
        );
        let [force, moment] = valve_loads(&after, "C");
        close(force, [0., 0., -1000.]);
        close(moment, [300., -250., 0.]);
    }
}

#[test]
fn reconnecting_to_an_unplaced_node_cannot_drop_a_direction() {
    let list = catalogue();
    let before = without(&eccentric_valve(&list), "E", &["x"]);
    let call = set("V", "valve", json!({"to_node":"E"}));
    for assistant in [false, true] {
        let session = start(&list, before.clone());
        let client = session.begin("client", "R").unwrap();
        let reason = apply(&session, assistant.then_some(&client), call.clone(), 1).unwrap_err();
        assert!(reason.contains("E") && reason.contains("x"), "{reason}");
        assert_eq!(session.current().1.stored(), before.stored());
    }
}

#[test]
fn a_small_change_in_chord_can_roll_a_valve() {
    let list = catalogue();
    let setup = start(&list, eccentric_valve(&list));
    let aim = set(
        "V",
        "valve",
        json!({
            "local_y_x":q(1.,"1"),"local_y_y":q(1e-10,"1"),"local_y_z":q(0.,"1"),
            "centre_of_gravity_x":q(0.,"m"),"centre_of_gravity_y":q(0.,"m"),"centre_of_gravity_z":q(0.25,"m")
        }),
    );
    apply(&setup, None, aim, 1).unwrap();
    let before = setup.current().1;
    let down = [0., 0., -1000.];
    assert_eq!(loads_at(&generated_case(&before), "C"), [down, [0.; 3]]);
    let actual = [false, true].map(|assistant| {
        let session = start(&list, before.clone());
        let client = session.begin("client", "R").unwrap();
        let who = assistant.then_some(&client);
        let stretch = set("C", "node", json!({"x":q(4.,"m")}));
        apply(&session, who, stretch, 1).unwrap();
        assert_eq!(session.current().1.get("V"), before.get("V"));
        command(&session, who, "undo", &request(json!({}), 2)).unwrap();
        let tip = set("C", "node", json!({"z":q(1e-14,"m")}));
        apply(&session, who, tip, 3).unwrap();
        let after = session.current().1;
        let valve = after.get("V").unwrap();
        let arm = ["x", "y", "z"].map(|axis| {
            valve
                .quantity(&format!("centre_of_gravity_{axis}"))
                .unwrap()
                .value
        });
        let loads = loads_at(&generated_case(&after), "C");
        command(&session, who, "undo", &request(json!({}), 4)).unwrap();
        assert_eq!(session.current().1.stored(), before.stored());
        command(&session, who, "redo", &request(json!({}), 5)).unwrap();
        assert_eq!(session.current().1.stored(), after.stored());
        (arm, loads)
    });
    // Why: The chord crossed with the reference points along (-1e-14, 1e-4, 1), the new third axis.
    let z = 0.25 / 1_f64.hypot(1e-4);
    for (arm, [force, moment]) in actual {
        close(force, down);
        close(moment, [-0.1 * z, -1e-11 * z, 0.]);
        close(arm, [-1e-14 * z, 1e-4 * z, z]);
        assert!((moment[1] / (-1e-11 * z) - 1.).abs() < 64. * f64::EPSILON);
    }
}

#[test]
fn a_skew_axial_arm_in_mixed_units_needs_no_roll() {
    let list = catalogue();
    let setup = start(&list, eccentric_valve(&list));
    let skew = set("C", "node", json!({"x":q(5.,"m"),"y":q(4.,"m")}));
    apply(&setup, None, skew, 1).unwrap();
    let arm = set(
        "V",
        "valve",
        json!({"centre_of_gravity_x":q(-0.3,"m"),"centre_of_gravity_y":q(-400.,"mm"),"centre_of_gravity_z":q(0.,"m")}),
    );
    apply(&setup, None, arm, 2).unwrap();
    let before = without(
        &setup.current().1,
        "V",
        &["local_y_x", "local_y_y", "local_y_z"],
    );
    let off_axis = start(&list, before.clone());
    apply(
        &off_axis,
        None,
        set("V", "valve", json!({"centre_of_gravity_z":q(1e-16,"m")})),
        1,
    )
    .unwrap();
    let transverse = off_axis.current().1;
    for assistant in [false, true] {
        let session = start(&list, before.clone());
        let client = session.begin("client", "R").unwrap();
        apply(&session, assistant.then_some(&client), move_c(), 1).unwrap();
        let after = session.current().1;
        let valve = after.get("V").unwrap();
        close(
            ["x", "y", "z"].map(|axis| {
                valve
                    .quantity(&format!("centre_of_gravity_{axis}"))
                    .unwrap()
                    .value
            }),
            [0., -500., 0.],
        );

        let session = start(&list, transverse.clone());
        let client = session.begin("client", "R").unwrap();
        let reason = apply(&session, assistant.then_some(&client), move_c(), 1).unwrap_err();
        assert!(
            reason.contains("local y") && reason.contains("V"),
            "{reason}"
        );
        assert_eq!(session.current().1.stored(), transverse.stored());
    }
}
