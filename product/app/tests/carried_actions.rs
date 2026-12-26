//! Both clients must see the same refusal before a rounded frame reverses a load.
pub mod support;
use support::*;

fn loaded(list: &Capabilities, y: [f64; 2], reference: [f64; 2]) -> Model {
    let node = |id, x, y| {
        step(
            &operations().operation("create_node").unwrap().name,
            id,
            json!({"x":q(x,"m"),"y":q(y,"m"),"z":q(0.,"m")}),
        )
    };
    let edits = json!([
        node("A",0.,y[0]), node("B",2.,y[1]),
        step(&operations().operation("connect_pipe_run").unwrap().name,"AB",json!({"from_node":"A","to_node":"B","material":"material",
            "section":"section","local_y_x":q(reference[0],"1"),"local_y_y":q(reference[1],"1"),"local_y_z":q(0.,"1")})),
        step(&operations().operation("create_load_case").unwrap().name,"case",json!({"category":"Weight","loads":[]})),
        {"id":"P","operation":"create_primitive_load","arguments":{"target":"P","case":"case",
            "record":"point_load","position":0,"values":{"element":"AB","axes":"local",
            "distance":q(500.,"mm"),"force_y":q(0.1,"kN"),"eccentricity_x":q(0.,"mm"),"eccentricity_y":q(0.,"mm"),"eccentricity_z":q(250.,"mm"),
            "moment_y":q(7.,"N*m"),"moment_z":q(11.,"N*m")}}},
        {"id":"W1","operation":"create_primitive_load","arguments":{"target":"W1","case":"case",
            "record":"distributed_load","position":0,"values":{"element":"AB","axes":"local",
            "is_weight":true,"y":q(-13.,"N/m")}}}
    ]);
    let session = start(list, properties());
    command(
        &session,
        None,
        "apply_changes",
        &request(json!({"changes":edits}), 1),
    )
    .unwrap();
    session.current().1
}

#[test]
fn a_failed_turn_leaves_both_actions_and_the_entire_batch_alone() {
    let list = catalogue();
    let origin = json!({"x":0.,"y":0.,"z":0.,"unit":"m"});
    for (rise, reason) in [
        (1e-10, "P on AB"),
        (2e-10, "Invalid local y reference on AB"),
        (1e-4, ""),
    ] {
        let before = loaded(&list, [1e7; 2], [1., rise]);
        for motion in [
            json!({"kind":"rotate","origin":origin,"axis":{"x":0,"y":0,"z":1},
                "angle":q(std::f64::consts::FRAC_PI_2-2e-10,"rad")}),
            json!({"kind":"mirror","origin":origin,"normal":{"x":1.,"y":-1.+2e-10,"z":0.}}),
        ] {
            let edit = json!({"id":"move","operation":"transform_pipe_run","arguments":{"target":"AB",
                "run":{"mode":"in_place","pipes":["AB"],"transform":motion}}});
            let batch = json!({"changes":[{"id":"rename","operation":"rename_node","arguments":{
                "target":"A","values":{"name":"Pivot"}}},edit]});
            for assistant in [false, true] {
                let session = start(&list, before.clone());
                let client = session.begin("client", "R").unwrap();
                let who = assistant.then_some(&client);
                let run = |name| command(&session, who, name, &request(batch.clone(), 1));
                if !reason.is_empty() {
                    let direct = apply(&session, who, edit.clone(), 1).unwrap_err();
                    assert!(
                        direct.contains(reason) && !direct.contains("W1"),
                        "{direct}"
                    );
                    for name in ["check_changes", "apply_changes"] {
                        let why = run(name).unwrap_err();
                        assert!(why.contains(reason) && !why.contains("W1"), "{why}");
                        assert_eq!(session.current().0, 1);
                        assert_eq!(session.current().1.stored(), before.stored());
                    }
                    continue;
                }
                run("apply_changes").unwrap();
                let after = session.current().1;
                let pull = after.get("P").unwrap();
                let mirror = motion["kind"] == "mirror";
                assert_eq!(
                    pull.fields["force_y"],
                    before.get("P").unwrap().fields["force_y"]
                );
                assert_eq!(
                    pull.quantity("eccentricity_z").unwrap().value,
                    if mirror { -250. } else { 250. }
                );
                assert_eq!(
                    pull.quantity("moment_y").unwrap().value,
                    if mirror { -7. } else { 7. }
                );
                assert_eq!(pull.quantity("moment_z").unwrap().value, 11.);
                command(&session, who, "undo", &request(json!({}), 2)).unwrap();
                assert_eq!(session.current().1.stored(), before.stored());
                command(&session, who, "redo", &request(json!({}), 3)).unwrap();
                assert_eq!(session.current().1.stored(), after.stored());
            }
        }
    }
}

#[test]
fn a_shift_that_would_reverse_a_force_is_refused_on_a_copy_too() {
    let list = catalogue();
    let before = loaded(&list, [0., 4e-13], [1e4, 1e-9]);
    let mut run = json!({"mode":"in_place","pipes":["AB"],"transform":{
        "kind":"translate","translation":{"x":0.,"y":1e7,"z":0.,"unit":"m"}}});
    for copy in [false, true] {
        if copy {
            run["mode"] = json!("copy");
            run["identities"] = json!({"AB":"span","A":"start","B":"finish"});
        }
        let edit = json!({"id":"shift","operation":"transform_pipe_run","arguments":{"target":"AB","run":run}});
        for assistant in [false, true] {
            let session = start(&list, before.clone());
            let client = session.begin("client", "R").unwrap();
            let reason =
                apply(&session, assistant.then_some(&client), edit.clone(), 1).unwrap_err();
            assert!(
                reason.contains("P on AB") && reason.contains("local y"),
                "{reason}"
            );
            assert_eq!(session.current().1.stored(), before.stored());
        }
    }
}
