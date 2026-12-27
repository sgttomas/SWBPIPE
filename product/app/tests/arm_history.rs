//! Selective history must not leave a valve's entered arm on a different chord.
pub mod support;
use support::*;

fn valve(list: &Capabilities) -> Model {
    let node = |id, x, y| {
        step(
            &operations().operation("create_node").unwrap().name,
            id,
            json!({"x":q(x,"m"),"y":q(y,"m"),"z":q(0.,"m")}),
        )
    };
    let part = json!({"from_node":"B","to_node":"C","material":"material","section":"section",
        "local_y_x":q(0.,"1"),"local_y_y":q(0.,"1"),"local_y_z":q(1.,"1"),
        "geometry_source":"Invented","modifier_source":"Invented","use_pipe_section":true,
        "rigid_body_length":q(1.,"m"),"end_a_size":q(200.,"mm"),"end_b_size":q(200.,"mm"),
        "stiffness_behaviour_reference":"Invented","stiffness_scale":q(10.,"1"),
        "component_weight":q(1000.,"N"),"centre_of_gravity_x":q(0.,"m"),
        "centre_of_gravity_y":q(0.,"m"),"centre_of_gravity_z":q(0.,"m")});
    let changes = json!([
        node("B",2.,0.),node("C",3.,0.),node("D",5.,0.),node("E",2.,1.),
        {"id":"CD","operation":"connect_pipe_run","arguments":{"target":"CD","position":0,
            "values":{"from_node":"C","to_node":"D","material":"material","section":"section",
            "local_y_x":q(0.,"1"),"local_y_y":q(0.,"1"),"local_y_z":q(1.,"1")}}},
        {"id":"V","operation":"insert_component_symbol","arguments":{"target":"V","position":0,
            "record":"valve","values":part}},
        {"id":"case","operation":"create_load_case","arguments":{"target":"case","position":0,
            "values":{"category":"Weight","loads":[],"pressure_regions":[]}}}
    ]);
    let s = start(list, properties());
    command(
        &s,
        None,
        "apply_changes",
        &request(json!({"changes":changes}), 1),
    )
    .unwrap();
    s.current().1
}

fn set(id: &str, kind: &str, values: Value) -> Value {
    json!({"id":id,"operation":"set_field","arguments":{"target":id,"record":kind,"values":values}})
}

fn turn() -> Value {
    set("C", "node", json!({"x":q(2.,"m"),"y":q(1.,"m")}))
}
fn offset(x: f64, y: f64, z: f64) -> Value {
    set(
        "V",
        "valve",
        json!({"centre_of_gravity_x":q(x,"m"),"centre_of_gravity_y":q(y,"m"),"centre_of_gravity_z":q(z,"m")}),
    )
}

fn check_action(m: &Model, moment: [f64; 3]) {
    use swbpipe_case_solving::self_weight::{
        SelfWeightGravity, SelfWeightRequest, generate_self_weight_operations,
    };
    let projection = m.straight_static_input().unwrap();
    let hash = open_pipe_stress_operation_applier::sha256_hex(
        &swbpipe_model_records::canonical_json(&projection["model"]),
    );
    let input = serde_json::from_value(projection["model"].clone()).unwrap();
    let request = SelfWeightRequest {
        case_id: "generated".into(),
        label: "Valve".into(),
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
    let mut result = [[0.; 3]; 2];
    for change in plan.changes.iter().skip(1) {
        let load: Value = serde_json::from_str(&change.after).unwrap();
        assert_eq!(
            load["target"],
            json!({"type":"node","node":m.get("V").unwrap().text("to_node").unwrap()})
        );
        let i = [
            "global_x",
            "global_y",
            "global_z",
            "rotation_x",
            "rotation_y",
            "rotation_z",
        ]
        .iter()
        .position(|x| load["direction"] == *x)
        .unwrap();
        assert_eq!(load["magnitude"]["unit"], ["N", "N*m"][i / 3]);
        result[i / 3][i % 3] += load["magnitude"]["value"].as_f64().unwrap();
    }
    assert_eq!(result, [[0., 0., -1000.], moment]);
}

fn state(s: &Session<'_, ()>) -> Value {
    let (revision, m) = s.current();
    let history = command(s, None, "read_history", &request(json!({}), revision)).unwrap();
    json!([revision, m.stored(), history])
}

fn refuse(
    s: &Session<'_, ()>,
    who: Option<&Assistant<'_, ()>>,
    name: &str,
    step: u64,
    first: &str,
) {
    let held = state(s);
    let reason = command(s, who, name, &request(json!({"step":step}), s.current().0)).unwrap_err();
    for word in [
        "centre of gravity",
        "V",
        "step 1",
        "step 2",
        "person",
        "assistant",
        first,
    ] {
        assert!(reason.contains(word), "{reason} lacks {word}");
    }
    assert_eq!(state(s), held);
}

#[test]
fn the_turn_and_the_offset_must_be_restored_in_order() {
    let list = catalogue();
    let base = valve(&list);
    let shift = json!({"id":"shift","operation":"transform_pipe_run","arguments":{"target":"CD",
        "run":{"pipes":["CD"],"mode":"in_place","transform":{"kind":"translate",
        "translation":{"x":-1.,"y":1.,"z":0.,"unit":"m"}}}}});
    for motion in [turn(), set("V", "valve", json!({"to_node":"E"})), shift] {
        for arm in [
            offset(0., -0.5, 0.),
            set("V", "valve", json!({"centre_of_gravity_y":q(-500.,"mm")})),
        ] {
            for assistant in [false, true] {
                let s = start(&list, base.clone());
                let client = s.begin("room", "R").unwrap();
                let who = assistant.then_some(&client);
                apply(&s, who, motion.clone(), 1).unwrap();
                apply(&s, (!assistant).then_some(&client), arm.clone(), 2).unwrap();
                let entered = s.current().1;
                // Why: Minus half a metre along Y crossed with -1000 Z gives +500 X at the far end.
                check_action(&entered, [500., 0., 0.]);
                refuse(&s, who, "undo_change", 1, "undo step 2");
                if assistant {
                    refuse(&s, None, "undo_request", 1, "undo step 2");
                }
                for (step, rev) in [(2, 3), (1, 4)] {
                    command(&s, who, "undo_change", &request(json!({"step":step}), rev)).unwrap();
                }
                assert_eq!(s.current().1.stored(), base.stored());
                refuse(&s, who, "redo_change", 2, "redo step 1");
                for (step, rev) in [(1, 5), (2, 6)] {
                    command(&s, who, "redo_change", &request(json!({"step":step}), rev)).unwrap();
                }
                assert_eq!(s.current().1.stored(), entered.stored());
            }
        }
    }
}

#[test]
fn a_restored_turn_cannot_change_the_meaning_of_an_offset_entered_in_its_absence() {
    let list = catalogue();
    for assistant in [false, true] {
        let s = start(&list, valve(&list));
        let client = s.begin("room", "R").unwrap();
        let who = assistant.then_some(&client);
        apply(&s, who, turn(), 1).unwrap();
        command(&s, who, "undo", &request(json!({}), 2)).unwrap();
        apply(&s, (!assistant).then_some(&client), offset(-0.5, 0., 0.), 3).unwrap();
        check_action(&s.current().1, [0., -500., 0.]);
        refuse(&s, who, "redo_change", 1, "undo step 2");
        command(&s, who, "undo", &request(json!({}), 4)).unwrap();
        command(&s, who, "redo_change", &request(json!({"step":1}), 5)).unwrap();
        refuse(&s, who, "redo_change", 2, "undo step 1");
    }
}

fn field(key: &str, value: f64, unit: &str) -> Value {
    set(
        "V",
        "valve",
        json!({(format!("centre_of_gravity_{key}")):q(value,unit)}),
    )
}

fn alone(list: &Capabilities, base: &Model, who: bool, change: &Value) -> Model {
    let s = start(list, base.clone());
    let client = s.begin("room", "R").unwrap();
    apply(&s, who.then_some(&client), change.clone(), 1).unwrap();
    s.current().1
}

#[test]
fn an_edit_that_no_turn_can_misplace_stays_when_the_turn_goes_back() {
    let list = catalogue();
    let zero = valve(&list);
    let lying = alone(&list, &zero, false, &offset(-0.5, 0., 0.));
    let raised = alone(&list, &zero, false, &offset(0., 0., 0.25));
    let place = |values: Value| set("C", "node", values);
    let [along, none] = [[0., -500., 0.], [0.; 3]];
    for (base, first, second, moments) in [
        // Why: A longer chord and a chord in other units still point the same way.
        (
            &zero,
            place(json!({"x":q(4.,"m")})),
            offset(-0.5, 0., 0.),
            [along; 2],
        ),
        (
            &zero,
            place(json!({"x":q(3000.,"mm")})),
            offset(-0.5, 0., 0.),
            [along; 2],
        ),
        (
            &zero,
            place(json!({"x":q(3000.,"mm")})),
            offset(0., -0.5, 0.),
            [[500., 0., 0.]; 2],
        ),
        // Why: The chord turns about Z, so an offset along Z keeps its place.
        (&zero, turn(), offset(0., 0., 0.25), [none; 2]),
        (&raised, turn(), field("z", 0.5, "m"), [none; 2]),
        (&raised, turn(), field("z", 250., "mm"), [none; 2]),
        (&zero, turn(), offset(0., 0., 0.), [none; 2]),
        // Why: The turn carries the first offset. The edit gave only the part along Z.
        (
            &lying,
            turn(),
            field("z", 0.25, "m"),
            [[500., 0., 0.], along],
        ),
        (
            &zero,
            turn(),
            json!({"id":"note","operation":"set_source_note","arguments":{"target":"V",
            "field":"centre_of_gravity_y","note":"Read from the drawing"}}),
            [none; 2],
        ),
        (
            &zero,
            turn(),
            json!({"id":"name","operation":"rename_node","arguments":{"target":"C",
            "values":{"name":"Outlet"}}}),
            [none; 2],
        ),
        (
            &zero,
            set(
                "V",
                "valve",
                json!({"local_y_y":q(1.,"1"),"local_y_z":q(0.,"1")}),
            ),
            offset(-0.5, 0., 0.),
            [along; 2],
        ),
    ] {
        for assistant in [false, true] {
            let s = start(&list, base.clone());
            let client = s.begin("room", "R").unwrap();
            let who = assistant.then_some(&client);
            let other = (!assistant).then_some(&client);
            apply(&s, who, first.clone(), 1).unwrap();
            apply(&s, other, second.clone(), 2).unwrap();
            let entered = s.current().1;
            check_action(&entered, moments[0]);
            let step = request(json!({"step":1}), 3);
            command(&s, who, "undo_change", &step).unwrap_or_else(|e| panic!("{second}: {e}"));
            let left = s.current().1;
            check_action(&left, moments[1]);
            assert_eq!(
                left.stored(),
                alone(&list, base, !assistant, &second).stored()
            );
            command(&s, who, "redo_change", &request(json!({"step":1}), 4)).unwrap();
            assert_eq!(s.current().1.stored(), entered.stored());
        }
    }
}

// Why: Doing exactly what a refusal says must make the refused act possible.
fn follow(s: &Session<'_, ()>, who: Option<&Assistant<'_, ()>>, reason: &str) {
    let (_, way) = reason.split_once("First ").unwrap();
    for part in way.split(", then ") {
        let (act, step) = part.split_once(" step ").unwrap();
        let input = request(json!({"step":step.parse::<u64>().unwrap()}), s.current().0);
        command(s, who, &format!("{act}_change"), &input).unwrap();
    }
}

#[test]
fn a_first_offset_or_one_placed_with_its_valve_holds_the_turn_before_it() {
    let list = catalogue();
    let full = valve(&list);
    let mut data = full.records().clone();
    let row = data.records.iter_mut().find(|r| r.id == "V").unwrap();
    let mut whole = json!(row.fields);
    row.fields
        .retain(|key, _| !key.starts_with("centre_of_gravity_"));
    let bare = Model::from_records(data.clone()).unwrap();
    data.records.retain(|r| r.id != "V");
    let absent = Model::from_records(data).unwrap();
    for value in whole.as_object_mut().unwrap().values_mut() {
        *value = value["entered"]["value"].take();
    }
    whole["centre_of_gravity_y"] = q(-0.5, "m");
    let insert = json!({"id":"V","operation":"insert_component_symbol","arguments":{"target":"V",
        "position":0,"record":"valve","values":whole}});
    for (base, entry) in [(bare, offset(0., -0.5, 0.)), (absent, insert)] {
        for assistant in [false, true] {
            let s = start(&list, base.clone());
            let client = s.begin("room", "R").unwrap();
            let who = assistant.then_some(&client);
            apply(&s, who, turn(), 1).unwrap();
            apply(&s, (!assistant).then_some(&client), entry.clone(), 2).unwrap();
            check_action(&s.current().1, [500., 0., 0.]);
            let held = state(&s);
            let input = request(json!({"step":1}), s.current().0);
            let reason = command(&s, who, "undo_change", &input).unwrap_err();
            assert_eq!(state(&s), held);
            assert!(reason.contains("The centre of gravity on V"), "{reason}");
            follow(&s, who, &reason);
            let input = request(json!({"step":1}), s.current().0);
            command(&s, who, "undo_change", &input).unwrap();
        }
    }
}

#[test]
fn a_request_goes_back_whole_only_after_a_later_request_that_placed_the_offset() {
    let list = catalogue();
    let base = valve(&list);
    let undo = |s: &Session<'_, ()>, who: &Assistant<'_, ()>, step: u64| {
        command(
            s,
            Some(who),
            "undo_request",
            &request(json!({"step":step}), s.current().0),
        )
    };
    let s = start(&list, base.clone());
    let first = s.begin("room", "R").unwrap();
    apply(&s, Some(&first), turn(), 1).unwrap();
    apply(&s, Some(&first), offset(0., -0.5, 0.), 2).unwrap();
    undo(&s, &first, 1).unwrap();
    assert_eq!(s.current().1.stored(), base.stored());

    let s = start(&list, base.clone());
    let first = s.begin("room", "R").unwrap();
    apply(&s, Some(&first), turn(), 1).unwrap();
    first.end("Done").unwrap();
    let second = s.begin("room", "R").unwrap();
    apply(&s, Some(&second), offset(0., -0.5, 0.), 2).unwrap();
    let held = state(&s);
    let reason = undo(&s, &second, 1).unwrap_err();
    assert!(reason.contains("First undo step 2"), "{reason}");
    assert_eq!(state(&s), held);
    undo(&s, &second, 2).unwrap();
    undo(&s, &second, 1).unwrap();
    assert_eq!(s.current().1.stored(), base.stored());
}

// Why: Each decimal here leaves about 1e-16 m between the movements of the two ends.
const SHIFTS: [[f64; 2]; 8] = [
    [0.3, 0.7],
    [1.1, 0.4],
    [-0.7, 0.2],
    [0.1, 0.9],
    [13.37, -2.6],
    [4.71, 0.],
    [5.29, 4.46],
    // Why: The coordinates' own rounding does not account for all that this one leaves.
    [-6.44, 0.],
];

fn skew(list: &Capabilities, local_y: bool, arm: Option<[f64; 2]>) -> Model {
    let mut data = valve(list).records().clone();
    if !local_y {
        let row = data.records.iter_mut().find(|r| r.id == "V").unwrap();
        row.fields.retain(|key, _| !key.starts_with("local_y_"));
    }
    let s = start(list, Model::from_records(data).unwrap());
    let mut changes = vec![
        json!({"id":"A","operation":operations().operation("create_node").unwrap().name,"arguments":{"target":"A","position":0,
            "values":{"x":q(0.1,"m"),"y":q(0.2,"m"),"z":q(0.,"m")}}}),
        json!({"id":"AB","operation":operations().operation("connect_pipe_run").unwrap().name,"arguments":{"target":"AB","position":0,
            "values":{"from_node":"A","to_node":"B","material":"material","section":"section",
            "local_y_x":q(0.,"1"),"local_y_y":q(0.,"1"),"local_y_z":q(1.,"1")}}}),
        place("B", [2.1, 0.2]),
        place("C", [2.4, 0.6]),
    ];
    changes.extend(arm.map(|[x, y]| offset(x, y, 0.)));
    let input = request(json!({"changes":changes}), 1);
    command(&s, None, "apply_changes", &input).unwrap();
    s.current().1
}

fn place(node: &str, at: [f64; 2]) -> Value {
    set(node, "node", json!({"x":q(at[0],"m"),"y":q(at[1],"m")}))
}

#[test]
fn a_valve_shifted_whole_has_not_turned() {
    let list = catalogue();
    for local_y in [true, false] {
        let base = skew(&list, local_y, None);
        for ([x, y], assistant) in SHIFTS.into_iter().flat_map(|d| [(d, false), (d, true)]) {
            let s = start(&list, base.clone());
            let client = s.begin("room", "R").unwrap();
            let who = assistant.then_some(&client);
            let shift = json!({"id":"shift","operation":operations().operation("transform_pipe_run").unwrap().name,
                "arguments":{"target":"AB","run":{"pipes":["AB","CD"],"mode":"in_place","transform":{
                "kind":"translate","translation":{"x":x,"y":y,"z":0.,"unit":"m"}}}}});
            apply(&s, who, shift, 1).unwrap();
            let arm = offset(0.4, -0.3, 0.);
            apply(&s, (!assistant).then_some(&client), arm.clone(), 2).unwrap();
            command(&s, who, "undo_change", &request(json!({"step":1}), 3)).unwrap();
            let expected = alone(&list, &base, !assistant, &arm);
            assert_eq!(
                s.current().1.stored(),
                expected.stored(),
                "{x} {y} {local_y}"
            );
        }
        let base = skew(&list, local_y, Some([0.4, -0.3]));
        for ([x, y], assistant) in SHIFTS.into_iter().flat_map(|d| [(d, false), (d, true)]) {
            let s = start(&list, base.clone());
            let client = s.begin("room", "R").unwrap();
            let nodes = [("P", 2.1 + x, 0.2 + y), ("Q", 2.4 + x, 0.6 + y)].map(|(id, x, y)| {
                step(
                    &operations().operation("create_node").unwrap().name,
                    id,
                    json!({"x":q(x,"m"),"y":q(y,"m"),"z":q(0.,"m")}),
                )
            });
            command(
                &s,
                None,
                "apply_changes",
                &request(json!({"changes":nodes}), 1),
            )
            .unwrap();
            let ends = set("V", "valve", json!({"from_node":"P","to_node":"Q"}));
            apply(&s, assistant.then_some(&client), ends, 2).unwrap();
            let (moved, held) = (s.current().1, base.get("V").unwrap());
            for axis in ["x", "y", "z"] {
                let key = format!("centre_of_gravity_{axis}");
                let after = &moved.get("V").unwrap().fields[&key];
                assert_eq!(after, &held.fields[&key], "{x} {y} {local_y}");
            }
        }
    }
}

#[test]
fn a_slight_turn_is_still_found_when_both_ends_move() {
    let list = catalogue();
    for lift in [1e-3, 1e-12] {
        let s = start(&list, skew(&list, true, None));
        let moves = [place("B", [2.4, 0.9]), place("C", [2.7, 1.3 + lift])];
        command(
            &s,
            None,
            "apply_changes",
            &request(json!({"changes":moves}), 1),
        )
        .unwrap();
        apply(&s, None, offset(0.4, -0.3, 0.), 2).unwrap();
        let input = request(json!({"step":1}), 3);
        let reason = command(&s, None, "undo_change", &input).unwrap_err();
        assert!(
            reason.contains("The centre of gravity on V"),
            "{lift} {reason}"
        );
    }
}
