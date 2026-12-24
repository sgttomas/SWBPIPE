//! A place on a bend cannot supply an intensification for the rest of the arc.
pub mod support;
use std::collections::BTreeSet;
use support::*;
use swbpipe_case_solving::{PreviewSolverMode, solve_straight_model};

const STRESS: &str = "curved_bend_directional_intensified_bending_stress_v1";
const MAXIMUM: &str = "curved_bend_directional_intensified_bending_maximum_v1";

fn elbow(list: &Capabilities, rotated: bool) -> Model {
    let mut data = json!(properties().records());
    if rotated {
        let section = data["records"]
            .as_array_mut()
            .unwrap()
            .iter_mut()
            .find(|r| r["kind"] == "section")
            .unwrap();
        section["fields"]["corrosion_allowance"]["entered"]["value"] = q(2., "mm");
    }
    let session = start(list, Model::open(&data.to_string()).unwrap());
    let mut steps = construction();
    let edits = &mut steps["arguments"]["changes"];
    let (tip, direction, load) = if rotated {
        (
            [0., 1., 1.],
            [0., 1., 0.],
            json!({
                "node":"tip", "axes":"model", "force_y":q(-600., "N"), "force_z":q(-800., "N"),
                "moment_x":q(800., "N*m"), "moment_y":q(-400., "N*m"), "moment_z":q(300., "N*m")
            }),
        )
    } else {
        (
            [1., 1., 0.],
            [1., 0., 0.],
            json!({
                "node":"tip", "axes":"model", "force_x":q(900., "N"), "moment_z":q(1000., "N*m")
            }),
        )
    };
    for (i, axis) in ["x", "y", "z"].into_iter().enumerate() {
        edits[1]["arguments"]["values"][axis] = q(tip[i], "m");
        edits[2]["arguments"]["values"][format!("local_y_{axis}")] = q(direction[i], "1");
    }
    edits[5]["arguments"]["values"] = load;
    edits[2]["operation"] = json!(
        operations()
            .operation("insert_component_symbol")
            .unwrap()
            .name
    );
    edits[2]["arguments"]["record"] = json!("bend");
    let bend = &mut edits[2]["arguments"]["values"];
    bend["name"] = json!("Steam elbow");
    bend["angle"] = q(90., "deg");
    bend["radius"] = q(1., "m");
    bend["geometry_source"] = json!("Invented arc");
    bend["modifier_source"] = json!("Invented factors");
    bend["flexibility_in_plane"] = q(2., "1");
    bend["flexibility_out_of_plane"] = q(3., "1");
    command(&session, None, "apply_changes", &steps).unwrap();
    Model::open(session.current().1.stored()).unwrap()
}

fn pair(id: &str, place: &str, inside: f64) -> Value {
    step(
        &operations()
            .operation("create_intensification")
            .unwrap()
            .name,
        id,
        json!({
            "element":"pipe","place":place, "in_plane":q(inside,"1"),"out_of_plane":q(3.,"1")
        }),
    )
}

#[test]
fn the_window_and_assistant_cannot_overlap_a_whole_bend_pair() {
    let list = catalogue();
    let model = elbow(&list, false);
    for assistant in [false, true] {
        let session = start(&list, model.clone());
        let client = session.begin("client", "R").unwrap();
        let who = assistant.then_some(&client);
        let mut invalid = pair("pair", "whole_bend", 2.);
        invalid["arguments"]["values"]["distance"] = q(1., "m");
        assert!(apply(&session, who, invalid, 1).is_err());
        apply(&session, who, pair("pair", "whole_bend", 2.), 1).unwrap();
        let (revision, saved) = session.current();
        let place = saved.get("pair").unwrap().fields["place"]
            .entered
            .as_ref()
            .unwrap();
        assert_eq!(place.source.pending, assistant);
        for location in ["start", "end", "whole_bend"] {
            assert!(apply(&session, who, pair("conflict", location, 3.), revision).is_err());
            assert_eq!(session.current().0, revision);
            assert_eq!(session.current().1.stored(), saved.stored());
        }
    }
}

#[test]
fn a_solved_component_name_and_its_input_belong_to_the_editable_bend() {
    let list = catalogue();
    let session = start(&list, elbow(&list, false));
    let events = session.subscribe();
    let solve = command(
        &session,
        None,
        "solve",
        &request(json!({"mode":"sparse_interactive"}), 1),
    )
    .unwrap();
    let job = solve["job_id"].as_str().unwrap();
    loop {
        let event = wait_for_job(&session, job, &events, std::time::Duration::from_secs(30));
        if event["event"] == "outcome" {
            assert_eq!(event["report"]["state"], "completed");
            break;
        }
        assert_eq!(event["event"], "progress");
    }
    let client = session.begin("client", "R").unwrap();
    for who in [None, Some(&client)] {
        let read = |command_name, mut args: Value| {
            args["solve"] = json!(job);
            args["revision"] = json!(1);
            command(&session, who, command_name, &request(args, 1)).unwrap()
        };
        let query =
            json!({"offset":0,"limit":10,"filter":{"kinds":["curved_bend_macro_element_review"]}});
        let page = read("read_result_page", json!({"query":query}));
        assert_eq!(page["total"], 2);
        let component = page["rows"][0]["row"]["entity_ref"].as_str().unwrap();
        assert_ne!(component, "pipe");
        let table = read("prepare_result_table", json!({"query":query,"units":"si"}));
        let array = read("read_view_array", json!({
            "basis":{"model":true}, "kind":"curved_bend_macro_element_review"
        }));
        for display in [&page, &table, &array] {
            assert_eq!(display["names"][component]["name"], "Steam elbow");
            assert_eq!(display["names"][component]["kind"], "bend");
            assert_eq!(display["names"][component]["member"], "pipe");
        }
        let detail = read("read_solved_record", json!({"record":component}));
        assert_eq!(detail["record"]["id"], "pipe");
        assert!(
            command(
                &session,
                who,
                "read_record",
                &request(json!({"record":component, "revision":1}), 1)
            )
            .is_err()
        );
    }
}

#[test]
fn an_end_pair_never_supplies_the_opposite_end_or_the_maximum() {
    let list = catalogue();
    let model = elbow(&list, false);
    let mode = PreviewSolverMode::SparseInteractive;
    for places in [
        vec![("start", 2.)],
        vec![("end", 2.)],
        vec![("start", 2.), ("end", 2.)],
        vec![("end", 1.5), ("start", 2.)],
    ] {
        let session = start(&list, model.clone());
        for (place, factor) in places {
            apply(
                &session,
                None,
                pair(place, place, factor),
                session.current().0,
            )
            .unwrap();
        }
        let opened = Model::open(session.current().1.stored()).unwrap();
        let reply = solve_straight_model(&opened, mode);
        assert!(
            matches!(reply, Err(ref reason) if reason.contains(".place") && reason.contains("whole_bend")),
            "a local pair must stop before any arc-wide stress or governing maximum is published"
        );
    }
    let bare = solve_straight_model(&model, mode).unwrap();
    assert_eq!(bare.status.mechanics, "MECHANICS_SOLVED");
    assert!(
        bare.diagnostics
            .iter()
            .any(|d| d.code == "BEND_USER_MODIFIER_INPUT_MISSING")
    );
    assert!(
        !bare
            .results
            .iter()
            .any(|row| matches!(row.kind.as_str(), STRESS | MAXIMUM))
    );
}

#[test]
fn editing_a_radius_defined_bend_preserves_the_absence_of_an_entered_angle() {
    let list = catalogue();
    let mut file = json!(elbow(&list, false).records());
    let arc = file["records"]
        .as_array_mut()
        .unwrap()
        .iter_mut()
        .find(|r| r["kind"] == "bend")
        .unwrap();
    arc["fields"].as_object_mut().unwrap().remove("angle");
    let opened = Model::open(&file.to_string()).unwrap();
    for assistant in [false, true] {
        let session = start(&list, opened.clone());
        let client = session.begin("client", "R").unwrap();
        let who = assistant.then_some(&client);
        let edit = |values| json!({"target":"pipe", "record":"bend", "values":values});
        let change = edit(json!({"flexibility_in_plane":q(4.5, "1")}));
        let set = &operations().operation("set_field").unwrap().name;
        command(&session, who, set, &request(change, 1)).unwrap();
        let updated = Model::open(session.current().1.stored()).unwrap();
        let bend = updated.get("pipe").unwrap();
        assert!(bend.entered("angle").is_none());
        assert_eq!(bend.quantity("flexibility_in_plane").unwrap().value, 4.5);
        let response =
            solve_straight_model(&updated, PreviewSolverMode::SparseInteractive).unwrap();
        assert_eq!(response.status.mechanics, "MECHANICS_SOLVED");
        assert!(
            response
                .results
                .iter()
                .any(|r| r.kind == "curved_bend_macro_element_review" && r.value == 4.5)
        );
        let invalid = edit(json!({"radius":q(20., "mm")}));
        assert!(command(&session, who, set, &request(invalid, 2)).is_err());
        assert_eq!(session.current().1.stored(), updated.stored());
    }
}

#[test]
fn opening_a_conflicting_angle_cannot_silently_solve_the_arc_of_the_chord() {
    let list = catalogue();
    let mut file = json!(elbow(&list, false).records());
    let arc = file["records"]
        .as_array_mut()
        .unwrap()
        .iter_mut()
        .find(|r| r["kind"] == "bend")
        .unwrap();
    arc["fields"]["angle"]["entered"]["value"] = q(80., "deg");
    let model = Model::open(&file.to_string()).unwrap();
    let answer = solve_straight_model(&model, PreviewSolverMode::SparseInteractive).unwrap();
    assert!(answer.results.is_empty());
    assert!(answer.diagnostics.iter().any(|d| d.severity == "blocking"
        && d.message.contains("angle")
        && d.message.contains("chord")));
}

#[test]
fn the_whole_bend_pair_covers_both_sections_and_a_peak_between_sampled_stations() {
    let list = catalogue();
    for rotated in [false, true] {
        let session = start(&list, elbow(&list, rotated));
        apply(&session, None, pair("pair", "whole_bend", 2.), 1).unwrap();
        let model = Model::open(session.current().1.stored()).unwrap();
        for mode in [
            PreviewSolverMode::SparseInteractive,
            PreviewSolverMode::DenseScrutiny,
        ] {
            let reply = solve_straight_model(&model, mode).unwrap();
            assert_eq!(reply.status.mechanics, "MECHANICS_SOLVED");
            let mut seen = BTreeSet::new();
            for row in &reply.results {
                if !matches!(row.kind.as_str(), STRESS | MAXIMUM) {
                    continue;
                }
                assert_eq!(row.entity_ref, "pipe");
                assert_eq!(row.unit, "Pa");
                let meta = row.metadata.as_ref().unwrap();
                let section = meta.basis.split_once("section_basis=").unwrap().1;
                let bore: f64 = match section {
                    "nominal_section" => 0.18,
                    "reduced_section" if rotated => 0.184,
                    "reduced_section" => 0.18,
                    _ => panic!("{section}"),
                };
                let location = meta.location.as_str();
                assert!(seen.insert((section, location)));
                assert_eq!(row.kind == MAXIMUM, location == "governing_station");
                let modulus = std::f64::consts::PI * (0.2_f64.powi(4) - bore.powi(4)) / (32. * 0.2);
                let stress = moment(location, rotated) / modulus;
                assert_eq!(row.value.round(), stress.round(), "{section} {location}");
            }
            assert_eq!(seen.len(), 12);
        }
    }
}

fn moment(location: &str, rotated: bool) -> f64 {
    let station = match location {
        "end_i" => 0.,
        "quarter_1" => 1.,
        "midspan" => 2.,
        "quarter_3" => 3.,
        "end_j" => 4.,
        "governing_station" => return if rotated { 2500. } else { 2000. },
        _ => panic!("{location}"),
    };
    let (s, c) = (station * std::f64::consts::FRAC_PI_8).sin_cos();
    if rotated {
        // Why: Tip equilibrium gives Mz = 600 cos + 800 sin and My = Mz/2, peaking at atan(4/3).
        2.5 * (600. * c + 800. * s)
    } else {
        2. * (1000. - 900. * c)
    }
}
