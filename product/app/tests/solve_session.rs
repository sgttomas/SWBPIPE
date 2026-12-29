//! Execute real child solves, including a held solve while the other layer edits the load.
pub mod support;
use std::collections::BTreeSet;
use std::sync::{Mutex, mpsc};
use std::time::Duration;
use support::*;
use swbpipe_app::SolveBytes;
use swbpipe_case_solving::{PreviewSolverMode, solve_straight_model};

#[path = "support/currency.rs"]
mod currency;
#[path = "support/reading_names.rs"]
mod reading_names;
#[path = "support/published.rs"]
mod published;

fn read(saved: &SolveBytes) -> Value {
    let (mut context, rows) = published::read(saved, published::kinds());
    context["results"] = json!(rows);
    context
}

fn result_instructions(commands: &std::collections::BTreeMap<String, Value>) -> Value {
    let help = |name: &str| commands[name]["description"].as_str().unwrap();
    for (name, words) in [
        ("read_results", &["read_result_page"][..]),
        (
            "read_result_page",
            &[
                "filter.set",
                "filter.case",
                "load_case",
                "entities",
                "family",
                "displacement",
                "reaction",
                "total",
            ],
        ),
        (
            "read_result_array",
            &[
                "read_result_page",
                "row.kind",
                "row.basis_ref",
                "ref_id",
                "ref_type",
            ],
        ),
        (
            "read_view_array",
            &["read_result_page", "row.kind", "row.basis_ref", "SI"],
        ),
        (
            "prepare_result_table",
            &["read_result_page", "stored", "si"],
        ),
    ] {
        for word in words {
            assert!(
                help(name)
                    .split(|c: char| !c.is_ascii_alphanumeric() && c != '_' && c != '.')
                    .any(|token| token.trim_end_matches('.') == *word),
                "Missing {word} in {name} instructions"
            );
        }
    }
    let page = help("read_result_page");
    let example = &page[page.find('{').expect("Missing initial query")..];
    serde_json::Deserializer::from_str(example)
        .into_iter::<Value>()
        .next()
        .unwrap()
        .unwrap()
}

#[test]
fn invalid_queries_and_mismatched_revisions_never_produce_a_reading() {
    let list = catalogue();
    let session = start(&list, properties());
    command(&session, None, "apply_changes", &construction()).unwrap();
    let updates = session.subscribe();
    let job = command(
        &session,
        None,
        "solve",
        &request(json!({"mode":"sparse_interactive"}), 2),
    )
    .unwrap();
    let id = job["job_id"].as_str().unwrap();
    receive(&session, id, &updates, "progress", 2);
    assert_eq!(
        receive(&session, id, &updates, "outcome", 2)["report"]["state"],
        "completed"
    );
    let host = session.begin("trial", "R").unwrap();
    let kind = "global_nodal_displacement_y";
    for who in [None, Some(&host)] {
        let page = |query| {
            command(
                &session,
                who,
                "read_result_page",
                &request(json!({"solve":id,"revision":2,"query":query}), 2),
            )
        };
        for bad in [
            json!({}),
            json!({"offset":0,"limit":0}),
            json!({"offset":0,"limit":1001}),
            json!({"offset":1,"limit":1,"fields":[]}),
            json!({"offset":0,"limit":1,"sort":{"column":"missing"}}),
            json!({"offset":"1","limit":1}),
            json!({"offset":0,"limit":1,"locate":-1}),
        ] {
            assert!(page(bad.clone()).is_err(), "{bad}");
        }
        let first = page(json!({"offset":0,"limit":1,"locate":0})).unwrap();
        assert_eq!(first["located"], 0);
        assert_eq!(first["rows"].as_array().unwrap().len(), 1);
        let offered = match who {
            Some(actor) => actor.tools().unwrap(),
            None => session.window_commands(),
        };
        let mut query = result_instructions(&offered);
        let start = page(query.clone()).unwrap();
        assert_eq!(start["offset"], 0);
        assert_eq!(start["total"], first["total"]);
        assert!(!start["rows"].as_array().unwrap().is_empty());
        query["filter"] = json!({"set":"case","entities":["anchor"],"family":"reaction"});
        let reactions = page(query.clone()).unwrap();
        query["filter"] =
            json!({"case":"load_case:case","entities":["anchor"],"family":"reaction"});
        assert_eq!(page(query).unwrap(), reactions);
        let array = |basis: Value, name: &str, at: u64| {
            command(
                &session,
                who,
                "read_result_array",
                &request(
                    json!({"solve":id,"revision":at,"kind":name,"basis":basis}),
                    2,
                ),
            )
        };
        for invalid in [
            json!({}),
            json!({"ref_type":"", "ref_id":"case"}),
            json!({"ref_type":"load_case","ref_id":" "}),
            json!({"ref_type":"load_case","ref_id":"case","other":"x"}),
        ] {
            assert!(array(invalid, kind, 2).is_err());
        }
        let basis = json!({"ref_type":"load_case","ref_id":"case"});
        let entry = reactions["rows"]
            .as_array()
            .unwrap()
            .iter()
            .find(|entry| entry["row"]["metadata"]["component"] == "Mz")
            .expect("Missing signed reaction on the anchor");
        let row = &entry["row"];
        assert_eq!(row["basis_ref"], basis);
        let reading = array(row["basis_ref"].clone(), row["kind"].as_str().unwrap(), 2).unwrap();
        assert!(reading["entries"].as_array().unwrap().contains(entry));
        assert!(array(basis.clone(), "unknown", 2).is_err());
        let invalid_view = request(
            json!({"solve":id,"revision":2,"kind":"unknown","basis":basis}),
            2,
        );
        assert_eq!(
            command(&session, who, "read_view_array", &invalid_view).unwrap_err(),
            "Undeclared result kind unknown"
        );
        assert!(array(basis.clone(), kind, 1).is_err());
        for model in [
            json!({ "model": false }),
            json!({ "model": true, "ref_type": "load_case", "ref_id": "case" }),
            json!({ "model": "true" }),
        ] {
            let query = request(json!({"solve":id,"revision":2,"kind":kind,"basis":model}), 2);
            assert!(command(&session, who, "read_view_array", &query).is_err());
        }
        let query = request(json!({"solve":id,"revision":2,"kind":kind,"basis":{"model":true}}), 2);
        let projected = command(&session, who, "read_view_array", &query).unwrap();
        assert_eq!(projected["entries"], json!([]));
        assert_eq!(
            array(basis, kind, 2).unwrap()["entries"]
                .as_array()
                .unwrap()
                .len(),
            2
        );
    }
    let read = |name: &str, args: Value, at: u64| {
        command(&session, None, name, &request(args, at)).unwrap()
    };
    let source = read("read_model", json!({}), 2);
    let mut extra = construction()["arguments"]["changes"][0].clone();
    extra["id"] = json!("later");
    extra["arguments"]["target"] = json!("later");
    extra["arguments"]["values"] = json!({"x":q(7.,"m"),"y":q(2.,"m"),"z":q(3.,"m")});
    apply(&session, Some(&host), extra, 2).unwrap();
    let open = read("read_model", json!({}), 3);
    assert_ne!(open["geometry"]["points"], source["geometry"]["points"]);
    for who in [None, Some(&host)] {
        let view = |revision| {
            command(
                &session,
                who,
                "read_solved_view",
                &request(json!({"solve":id,"revision":revision}), 3),
            )
        };
        assert!(view(3).is_err());
        let prior = view(2).unwrap();
        assert_eq!(prior["current"], false);
        assert_eq!(prior["geometry"], source["geometry"]);
        assert_eq!(prior["document"], source["document"]);
        assert_eq!(prior["state"], source["state"]);
        let overlay = |revision| {
            command(
                &session,
                who,
                "read_view_array",
                &request(
                    json!({"solve":id,"revision":revision,"kind":kind,
                "basis":{"ref_type":"load_case","ref_id":"case"}}),
                    3,
                ),
            )
        };
        assert!(overlay(3).is_err());
        let array = overlay(2).unwrap();
        assert_eq!(array["current"], false);
        assert_eq!(array["identity"]["state"], source["state"]);
        assert_eq!(array["entries"].as_array().unwrap().len(), 2);
        assert_eq!(read("read_model", json!({}), 3), open);
    }
}

#[path = "support/rule_pack.rs"]
mod rule_pack;

fn exercise_service<D: open_pipe_stress_operation_applier::editor::Document + serde::Serialize>(
    session: &Session<'_, D>,
    actor: Option<&Assistant<'_, D>>,
    exercised: &mut BTreeSet<String>,
    name: &str,
    args: Value,
) -> Value {
    let (revision, model) = session.current();
    let unpaid = session.unsaved();
    let events = session.subscribe();
    let valid = request(args, revision);
    let refuses = |message: Value| {
        assert!(
            command(session, actor, name, &message).is_err(),
            "{name} accepted {message}"
        );
        let (after, held) = session.current();
        assert_eq!(after, revision, "{name}");
        assert_eq!(held.stored(), model.stored(), "{name}");
        assert_eq!(session.unsaved(), unpaid, "{name}");
        assert!(events.try_recv().is_err(), "{name}");
    };
    let mut missing = valid.clone();
    missing.as_object_mut().unwrap().remove("arguments");
    refuses(missing);
    refuses(request(json!([]), revision));
    for key in valid["arguments"].as_object().unwrap().keys() {
        let mut missing = valid.clone();
        missing["arguments"].as_object_mut().unwrap().remove(key);
        refuses(missing);
        let mut wrong = valid.clone();
        wrong["arguments"][key] = Value::Null;
        refuses(wrong);
    }
    for field in [
        "/arguments/record",
        "/arguments/pipe_refs/0",
        "/arguments/changes/2/arguments/values/from_node",
    ] {
        let mut absent = valid.clone();
        if let Some(id) = absent.pointer_mut(field) {
            *id = json!("missing-record");
            refuses(absent);
        }
    }
    if name == "open_library" {
        assert!(actor.is_none());
        let refusal = command(session, None, name, &valid).unwrap_err();
        assert_eq!(refusal, "Use the window to choose a library file");
        assert!(exercised.insert(name.to_owned()));
        return Value::String(refusal);
    }
    if matches!(name, "open_library_for_use" | "release_library") {
        assert!(actor.is_none());
        let refusal = command(session, None, name, &valid).unwrap_err();
        assert!(exercised.insert(name.to_owned()));
        return Value::String(refusal);
    }
    if matches!(name, "open_model" | "save_model" | "open_project" | "save_project") {
        assert!(actor.is_none());
        let refusal = command(session, None, name, &valid).unwrap_err();
        let kind = if name.ends_with("_project") { "project" } else { "model" };
        assert_eq!(refusal, format!("Use the window to choose a {kind} file"));
        assert!(exercised.insert(name.to_owned()));
        #[cfg(feature = "native-smoke")]
        return session.native_smoke_document(name, &valid.to_string(), &|_| Ok(None)).unwrap();
        #[cfg(not(feature = "native-smoke"))]
        return Value::String(refusal);
    }
    if name == "save_rule_outcomes" {
        assert!(actor.is_none());
        let refusal = command(session, None, name, &valid).unwrap_err();
        assert_eq!(refusal, "Save rule outcomes from the native window");
        assert!(exercised.insert(name.to_owned()));
        #[cfg(feature = "native-smoke")]
        return session.native_smoke_save_outcomes(&valid.to_string(), &|| Ok(None)).unwrap();
        #[cfg(not(feature = "native-smoke"))]
        return Value::String(refusal);
    }
    if name == "save_result_table" {
        assert!(actor.is_none());
        let refusal = command(session, None, name, &valid).unwrap_err();
        assert_eq!(refusal, "Save results from the native window");
        assert!(exercised.insert(name.to_owned()));
        #[cfg(feature = "native-smoke")]
        return session.native_smoke_save_table(&valid.to_string(), &|| Ok(None)).unwrap();
        #[cfg(not(feature = "native-smoke"))]
        return Value::String(refusal);
    }
    let reply = command(session, actor, name, &valid)
        .unwrap_or_else(|e| panic!("{name} refused its control: {e}"));
    assert!(exercised.insert(name.to_owned()));
    reply
}

#[test]
fn every_installed_service_refuses_bad_arguments_and_accepts_its_control() {
    let list = catalogue();
    for automated in [false, true] {
        let s = Session::open(&list, properties(), swbpipe_app::WorkingPack::default(),
            Default::default(), jobs(), Bindings::default()).unwrap();
        let host = s.begin("matrix", "R").unwrap();
        let actor = automated.then_some(&host);
        let available = if automated {
            host.tools().unwrap()
        } else {
            s.window_commands()
        };
        let required: BTreeSet<_> = available
            .into_iter()
            .filter_map(|(name, entry)| entry.get("handler").map(|_| name))
            .collect();
        let mut exercised = BTreeSet::new();
        let mut call = |name: &str, args| exercise_service(&s, actor, &mut exercised, name, args);
        assert_eq!(call("read_model", json!({}))["revision"], 1);
        assert_eq!(call("read_pack", json!({}))["revision"], 1);
        assert!(call("read_capabilities", json!({})).is_object());
        let changes = construction()["arguments"].clone();
        assert_eq!(call("check_changes", changes.clone())["model"], 1);
        assert_eq!(call("apply_changes", changes)["model"], 2);
        let snapshot = s.current().1;
        let identity = call("canonical_value", json!({"text":snapshot.stored()}));
        assert_eq!(identity["canonical"], snapshot.stored());
        assert_eq!(identity["sha256"], snapshot.state_id());
        assert_eq!(
            call(
                "display_numbers",
                json!({"numbers":[-0.0,1e-7,1_000_000_000_000_000.25]})
            ),
            json!(["0", "0.0000001", "1000000000000000.3"])
        );
        let offsets = call(
            "convert_quantities",
            json!({"items":[
                {"id":"x","value":1,"from_unit":"in","to_unit":"m","dimension_id":"length"},
                {"id":"y","value":-1,"from_unit":"ft","to_unit":"m","dimension_id":"length"},
                {"id":"z","value":25,"from_unit":"mm","to_unit":"m","dimension_id":"length"},
                {"id":"wrong","value":1,"from_unit":"N","to_unit":"m","dimension_id":"length"}
            ]}),
        );
        for (i, (axis, metres)) in [("x", 0.0254), ("y", -0.3048), ("z", 0.025)]
            .into_iter()
            .enumerate()
        {
            assert_eq!(
                offsets["items"][i],
                json!({"id":axis, "value":metres, "unit":"m", "status":"converted"})
            );
        }
        assert_eq!(offsets["items"][3]["id"], "wrong");
        assert_eq!(offsets["items"][3]["status"], "unavailable");
        assert!(offsets["items"][3].get("value").is_none());
        assert_eq!(s.current().1.stored(), snapshot.stored());
        let modulus = call(
            "derive_shear_modulus",
            json!({"unit":"GPa","elastic_modulus":200.0,"poisson_ratio":0.25}),
        );
        assert_eq!(modulus, q(80e9, "Pa"));
        let report = call(
            "check_document",
            json!({"scope":"model","text":snapshot.stored()}),
        );
        assert_eq!(report["scope"], "model");
        assert_eq!(report["report"]["blocking"], false);
        let preview = call("preview_conditions", json!({}));
        assert_eq!(preview["revision"], 2);
        assert_eq!(preview["state"], snapshot.state_id());
        let projected = snapshot.straight_static_input().unwrap()["model"].to_string();
        let from_text = call("preview_condition_source", json!({"text":projected}));
        assert_eq!(preview["resolution"], from_text);
        assert_eq!(s.current().1.stored(), snapshot.stored());
        let record = call("read_record", json!({"record":"tip","revision":2}));
        assert_eq!(record["record"]["id"], "tip");
        let events = s.subscribe();
        let start = call("solve", json!({"mode":"sparse_interactive"}));
        let id = start["job_id"].as_str().unwrap();
        assert_eq!(receive(&s, id, &events, "progress", 2)["solve"], id);
        let outcome = receive(&s, id, &events, "outcome", 2);
        assert_eq!(outcome["report"]["state"], "completed");
        let pid = outcome["report"]["resource"]["worker_pid"]
            .as_u64()
            .unwrap();
        assert_ne!(pid, std::process::id() as u64);
        println!("Completed worker {pid}");
        assert_eq!(call("solve_status", json!({"solve":id}))["revision"], 2);
        assert_eq!(
            call("read_results", json!({"solve":id,"revision":2}))["current"],
            true
        );
        let solved = call(
            "read_solved_record",
            json!({"solve":id,"revision":2,"record":"pull"}),
        );
        assert_eq!(solved["record"]["id"], "pull");
        let kind = "global_nodal_displacement_y";
        let page = call(
            "read_result_page",
            json!({"solve":id,"revision":2,
            "query":{"offset":0,"limit":1,"filter":{"kinds":[kind],"entities":["tip"]}}}),
        );
        let array = call(
            "read_result_array",
            json!({"solve":id,"revision":2,
            "kind":kind, "basis":{"ref_type":"load_case","ref_id":"case"}}),
        );
        assert_eq!(page["identity"], array["identity"]);
        assert_eq!(page["identity"]["solve"], id);
        assert_eq!(page["identity"]["revision"], 2);
        assert_eq!(page["current"], true);
        assert_eq!(array["current"], true);
        assert_eq!(page["total"], 1);
        assert_eq!(page["rows"][0]["row"]["entity_ref"], "tip");
        assert!(
            array["entries"]
                .as_array()
                .unwrap()
                .contains(&page["rows"][0])
        );
        let shown = call(
            "prepare_result_table",
            json!({"solve":id,"revision":2,"units":"si",
            "query":{"offset":0,"limit":3,"filter":{"kinds":[kind],"entities":["tip"]}}}),
        );
        assert_eq!(shown["identity"], page["identity"]);
        assert_eq!(shown["total"], 1);
        assert_eq!(shown["rows"][0]["value"], page["rows"][0]["row"]["value"]);
        assert_eq!(shown["rows"][0]["cells"][7], "m");
        let model = call("read_solved_view", json!({"solve":id,"revision":2}));
        assert_eq!(model["current"], true);
        assert_eq!(model["solve"], id);
        assert_eq!(model["revision"], 2);
        assert_eq!(model["state"], page["identity"]["state"]);
        assert_eq!(model["document"], json!(snapshot.records()));
        assert_eq!(model["geometry"]["revision"], 2);
        let groups = model["quantities"].as_array().unwrap();
        let group = groups
            .iter()
            .filter(|q| {
                q["kind"] == kind && q["basis"] == json!({"ref_type":"load_case","ref_id":"case"})
            })
            .collect::<Vec<_>>();
        assert_eq!(group.len(), 1);
        assert_eq!(group[0]["count"], 2);
        assert_eq!(group[0]["place"], "node");
        assert_eq!(group[0]["axes"], "model");
        assert_eq!(group[0]["quantity"], "Nodal displacement Y");
        assert_eq!(group[0]["units"], json!({"mm":{"dimension":"length","family":"displacement"}}));
        assert!(group[0].get("entries").is_none());
        let overlay = call(
            "read_view_array",
            json!({"solve":id,"revision":2,"basis":{"ref_type":"load_case","ref_id":"case"},"kind":kind}),
        );
        assert_eq!(overlay["current"], true);
        assert_eq!(overlay["identity"], array["identity"]);
        assert_eq!(overlay["quantity"], "Nodal displacement Y");
        assert_eq!(overlay["combine"], "signed_component");
        let entries = overlay["entries"].as_array().unwrap();
        assert_eq!(entries.len(), 2);
        for (drawn, original) in entries.iter().zip(array["entries"].as_array().unwrap()) {
            assert_eq!(drawn["row"], original["row"]);
            assert_eq!(drawn["ordinal"], original["ordinal"]);
            assert_eq!(drawn["si_unit"], "m");
            if drawn["row"]["entity_ref"] == "tip" {
                assert_eq!(drawn["shown"], "0.493647 mm");
                assert_eq!(drawn["si_shown"], "0.000493647 m");
                assert_eq!(
                    drawn["si_value"],
                    drawn["row"]["value"].as_f64().unwrap() * 0.001
                );
            }
        }
        if automated {
            assert!(shown["selection"].is_null());
            assert!(!host.tools().unwrap().contains_key("save_result_table"));
        } else {
            let saved = call(
                "save_result_table",
                json!({"solve":id,"revision":2,"selection":shown["selection"]}),
            );
            #[cfg(feature = "native-smoke")]
            assert!(saved.is_null());
            #[cfg(not(feature = "native-smoke"))]
            assert_eq!(saved, "Save results from the native window");
        }
        let history = call("read_history", json!({}));
        assert_eq!(history["steps"].as_array().unwrap().len(), 1);
        assert_eq!(history["steps"][0]["changes"].as_array().unwrap().len(), 6);
        let original = s.current().1;
        let edit = apply(&s, Some(&host), change_force(-1000.), 2).unwrap();
        assert_eq!(edit["step"], 2);
        let step = json!({"step":edit["step"]});
        assert_eq!(call("undo_change", step.clone())["model"], 4);
        assert_eq!(s.current().1.stored(), original.stored());
        for who in [None, Some(&host)] {
            let result = command(
                &s,
                who,
                "read_results",
                &request(json!({"solve":id,"revision":2}), 4),
            )
            .unwrap();
            assert_eq!(result["current"], false);
            assert_eq!(result["revision"], 2);
            assert_eq!(result["state"], original.state_id());
            let solved_view = command(
                &s,
                who,
                "read_solved_view",
                &request(json!({"solve":id,"revision":2}), 4),
            )
            .unwrap();
            assert_eq!(solved_view["current"], false);
            assert_eq!(solved_view["document"], json!(original.records()));
            assert_eq!(solved_view["geometry"], model["geometry"]);
        }
        assert_eq!(call("redo_change", step.clone())["model"], 5);
        assert_eq!(call("undo", json!({}))["model"], 6);
        assert_eq!(call("redo", json!({}))["model"], 7);
        assert_eq!(call("undo_request", step)["model"], 8);
        if automated {
            assert_eq!(s.current().1.stored(), properties().stored());
        } else {
            assert_eq!(s.current().1.stored(), original.stored());
        }
        let write = json!({"id":"pack","request":"R","expected":{"pack":1},
            "arguments":{"target":"rule_pack","values":{"text":rule_pack::pack().to_string()}}});
        command(&s, actor, &operations().operation("write_rule_pack").unwrap().name, &write).unwrap();
        let rules = call("evaluate_rules", json!({"solve":id,"revision":2,"query":{"limit":1}}));
        assert_eq!(rules["identity"], page["identity"]);
        assert_eq!(rules["current"], false);
        assert_eq!(rules["rows"][0]["kind"], "exceeding");
        if automated {
            assert!(!host.tools().unwrap().contains_key("save_rule_outcomes"));
        } else {
            let saved = call("save_rule_outcomes", json!({"solve":id,"revision":2,
                "evaluated_pack":rules["pack"]["sha256"],"query":{}}));
            #[cfg(feature = "native-smoke")]
            assert!(saved.is_null());
            #[cfg(not(feature = "native-smoke"))]
            assert_eq!(saved, "Save rule outcomes from the native window");
        }
        let discarded = call("discard_solve_preview", json!({"solve":id,"revision":2}));
        assert_eq!(discarded["event"], "preview_discarded");
        assert_eq!(discarded["solve"], id);
        assert_eq!(discarded["revision"], 2);
        assert_eq!(s.current().0, 8);
        assert_eq!(discarded["current"], false);
        assert!(s.solved(id, 2).is_err());
        let history = call("read_project_history", json!({}));
        assert_eq!(history["states"][0]["solves"][0]["solve"], id);
        let warnings = call("read_project_warnings", page["identity"].clone());
        assert_eq!(warnings["identity"], page["identity"]);
        assert_eq!(warnings["current"], false);
        assert_eq!(warnings["project_revision"], 8);
        assert!(warnings["warnings_of_no_case"].is_array());
        let kept = call("read_project_page", json!({"solve":id,"revision":2,
            "state":snapshot.state_id(),
            "query":{"offset":0,"limit":1,"filter":{"kinds":[kind],"entities":["tip"]}}}));
        assert_eq!(kept["identity"], page["identity"]);
        assert_eq!(kept["rows"], page["rows"]);
        assert_eq!(kept["current"], false);
        let query = json!({"kind":"library","offset":0,"limit":4});
        let sources = call("read_project_sources", json!({"state":snapshot.state_id(),"query":query}));
        assert_eq!(sources, json!({"state":snapshot.state_id(),"query":query,
            "project_revision":8,"current":false,"rows":[],"more":false}));
        assert_eq!(call("read_open_library", json!({"query":{}})), Value::Null);
        if !automated {
            assert_eq!(call("open_library", json!({})), "Use the window to choose a library file");
            assert_eq!(call("open_library_for_use", json!({})), "Use the window to choose a library for use");
            assert_eq!(call("release_library", json!({"instance":"unopened"})), "That library is not open in this project");
            for action in ["open_model", "save_model", "open_project", "save_project"] {
                let answer = call(action, json!({}));
                #[cfg(feature = "native-smoke")]
                assert_eq!(answer, Value::Null);
                #[cfg(not(feature = "native-smoke"))]
                {
                    let kind = if action.ends_with("_project") { "project" } else { "model" };
                    assert_eq!(answer, format!("Use the window to choose a {kind} file"));
                }
            }
            assert_eq!(call("stop_request", json!(host.key()))["event"], "ended");
        }

        // Why: Weight planning needs a density, which the straight solve cannot yet accept.
        let with_density = start_weight_model(&list, false);
        let planning = with_density.begin("weight", "R").unwrap();
        let answer = exercise_service(
            &with_density,
            automated.then_some(&planning),
            &mut exercised,
            "generate_self_weight_operation_plan",
            weight_arguments(),
        );
        assert_eq!(answer["status"], "ready");
        assert_eq!(exercised, required);
    }
}

fn receive<D: open_pipe_stress_operation_applier::editor::Document + serde::Serialize>(
    session: &Session<'_, D>,
    job: &str,
    events: &mpsc::Receiver<Value>,
    kind: &str,
    revision: u64,
) -> Value {
    let e = wait_for_job(session, job, events, Duration::from_secs(20));
    assert_eq!(e["event"], kind, "{e}");
    assert_eq!(e["revision"], revision, "{e}");
    if kind == "outcome" {
        assert_eq!(e["report"]["state"], "completed", "{e}");
    }
    e
}

fn signed(result: &Value, sign: f64) {
    assert_eq!(
        result["status"]["mechanics"], "MECHANICS_SOLVED",
        "{}",
        result["diagnostics"]
    );
    assert_eq!(result["model_ref"], "cantilever");
    let i = std::f64::consts::PI * (0.2f64.powi(4) - 0.18f64.powi(4)) / 64.;
    let factor = 2f64.powi(3) * 1000. / (3. * 200e9 * i);
    for (id, value, unit) in [
        ("result:disp:tip:uy", 1000. * sign * factor, "mm"),
        ("result:disp:tip:uz", -400. * factor, "mm"),
        (
            "result:support-action:4:case:6:anchor:Fy",
            -1000. * sign,
            "N",
        ),
        ("result:support-action:4:case:6:anchor:Fz", 400., "N"),
        ("result:support-action:4:case:6:anchor:My", -800., "N*m"),
        (
            "result:support-action:4:case:6:anchor:Mz",
            -2000. * sign,
            "N*m",
        ),
    ] {
        let row = result["results"]
            .as_array()
            .unwrap()
            .iter()
            .find(|r| r["id"] == id)
            .unwrap();
        assert_eq!(row["unit"], unit);
        assert!(
            (row["value"].as_f64().unwrap() - value).abs() < 1e-10 * value.abs(),
            "{row} expected {value}"
        );
    }
}

#[test]
fn the_worker_solves_the_model_built_by_either_layer_and_retains_the_solved_state() {
    for mode in ["sparse_interactive", "dense_scrutiny"] {
        for automatic in [false, true] {
            let list = catalogue();
            let initial = properties();
            assert_eq!(initial.records().records.len(), 2);
            let session = start(&list, initial);
            let assistant = session.begin("trial", "R").unwrap();
            let actor = automatic.then_some(&assistant);
            let offered = if automatic {
                assistant.tools().unwrap()
            } else {
                session.window_commands()
            };
            let help = offered["solve"]["description"].as_str().unwrap();
            for word in [mode, "job_id", "solve_status"] {
                assert!(
                    help.split(|c: char| !c.is_ascii_alphanumeric() && c != '_')
                        .any(|token| token == word),
                    "Missing {word} in solve instructions: {help}"
                );
            }
            let editor = command(&session, actor, "apply_changes", &construction()).unwrap();
            assert_eq!(editor["model"], 2);
            assert_eq!(editor["changes"].as_array().unwrap().len(), 6);
            let (revision, built) = session.current();
            let model = Model::open(built.stored()).unwrap();
            assert_eq!(model.get("case").unwrap().list("loads").unwrap(), ["pull"]);
            assert_eq!(model.get("pipe").unwrap().text("to_node"), Some("tip"));
            let source = &model.get("pull").unwrap().fields["force_y"]
                .entered
                .as_ref()
                .unwrap()
                .source;
            assert_eq!(source.pending, automatic);
            let events = session.subscribe();
            let bad = request(json!({"mode":"static"}), revision);
            let refusal = command(&session, actor, "solve", &bad).unwrap_err();
            assert_eq!(
                refusal,
                "Unknown solver mode. Use sparse_interactive or dense_scrutiny."
            );
            assert!(
                refusal
                    .split_whitespace()
                    .any(|name| name.trim_end_matches('.') == mode)
            );
            assert!(events.try_recv().is_err());
            assert_eq!(session.current().0, revision);
            let start = command(
                &session,
                actor,
                "solve",
                &request(json!({"mode":mode}), revision),
            )
            .unwrap();
            let id = start["job_id"].as_str().unwrap();
            let progress = receive(&session, id, &events, "progress", revision);
            assert_eq!(progress["solve"], id);
            let event = receive(&session, id, &events, "outcome", revision);
            let report = &event["report"];
            assert_eq!(report["state"], "completed", "{report}");
            assert_eq!(report["job_id"], id);
            assert_eq!(report["resource"]["received"], true);
            assert_ne!(report["resource"]["worker_pid"], std::process::id());
            assert!(
                report["resource"]["worker_peak_footprint_bytes"]
                    .as_u64()
                    .unwrap()
                    > 0
            );
            assert_eq!(event["current"], true);
            let raw = session.solved(id, revision).unwrap();
            assert_eq!(
                report["result_bytes"],
                raw.bytes(),
                "{mode} assistant={automatic}"
            );
            assert!(raw.reserved() >= raw.bytes() as u64);
            let direct =
                solve_straight_model(&model, PreviewSolverMode::from_wire(mode).unwrap()).unwrap();
            let output = published::compare(
                &raw,
                &serde_json::to_string(&direct).unwrap(),
                published::kinds(),
            );
            let answer: Value = serde_json::from_str(&output).unwrap();
            signed(&answer, 1.);
            let projection = model.straight_static_input().unwrap();
            swbpipe_app::rule_gate::qualify_rule_mechanics_with_context(
                &projection["model"],
                &answer,
                Some(&json!({"request":projection})),
            )
            .unwrap();
            let args = json!({"solve":id,"revision":revision});
            for reader in [None, Some(&assistant)] {
                let current = command(
                    &session,
                    reader,
                    "read_results",
                    &request(args.clone(), revision),
                )
                .unwrap();
                assert_eq!(current["state"], model.state_id());
                assert_eq!(current["current"], true);
            }
            apply(&session, actor, change_force(-1000.), revision).unwrap();
            for reader in [None, Some(&assistant)] {
                let old = command(
                    &session,
                    reader,
                    "read_results",
                    &request(args.clone(), revision + 1),
                )
                .unwrap();
                assert_eq!(old["current"], false);
                assert_eq!(old["revision"], revision);
                let history = command(
                    &session,
                    reader,
                    "read_solved_record",
                    &request(
                        json!({"solve":id,"revision":revision,"record":"pull"}),
                        revision + 1,
                    ),
                )
                .unwrap();
                assert_eq!(
                    history["record"]["fields"]["force_y"]["entered"]["value"],
                    q(1., "kN")
                );
                assert_eq!(history["solve"], id);
                assert_eq!(history["current"], false);
                assert!(
                    command(
                        &session,
                        reader,
                        "read_results",
                        &request(json!({"solve":id,"revision":revision+1}), revision + 1)
                    )
                    .is_err()
                );
            }
            let (new_revision, new) = session.current();
            assert_eq!(new_revision, revision + 1);
            assert_eq!(
                new.get("pull").unwrap().quantity("force_y").unwrap().value,
                -1000.
            );
        }
    }
}

#[test]
fn change_the_open_load_after_the_child_has_taken_its_input() {
    let list = catalogue();
    let (arrived, ready) = mpsc::channel();
    let (release, go) = mpsc::channel();
    let go = Mutex::new(go);
    let jobs = jobs().receive(move |revision| {
        arrived.send(revision).unwrap();
        go.lock()
            .unwrap()
            .recv_timeout(Duration::from_secs(30))
            .unwrap();
    });
    let session = Session::open(
        &list,
        properties(),
        (),
        Default::default(),
        jobs,
        Bindings::new(),
    )
    .unwrap();
    session
        .window("apply_changes", &construction().to_string())
        .unwrap();
    let (_, model) = session.current();
    let events = session.subscribe();
    let solve = request(json!({"mode":"dense_scrutiny"}), 2);
    let start = session.window("solve", &solve.to_string()).unwrap();
    let id = start["job_id"].as_str().unwrap();
    receive(&session, id, &events, "progress", 2);
    assert_eq!(
        wait_for_job(&session, id, &ready, Duration::from_secs(10)),
        2
    );
    let discard = request(json!({"solve":id,"revision":2}), 2);
    assert_eq!(
        session
            .window("discard_solve_preview", &discard.to_string())
            .unwrap_err(),
        "No completed preview is available for this solve"
    );
    let assistant = session.begin("trial", "R").unwrap();
    apply(&session, Some(&assistant), change_force(-1000.), 2).unwrap();
    assert_eq!(session.current().0, 3);
    release.send(()).unwrap();
    for name in ["started", "change", "view"] {
        assert_eq!(
            events.recv_timeout(Duration::from_secs(5)).unwrap()["event"],
            name
        );
    }
    let event = receive(&session, id, &events, "outcome", 2);
    assert_eq!(event["current"], false);
    let raw = session.solved(id, 2).unwrap();
    let direct = solve_straight_model(&model, PreviewSolverMode::DenseScrutiny).unwrap();
    let output = published::compare(
        &raw,
        &serde_json::to_string(&direct).unwrap(),
        published::kinds(),
    );
    signed(&serde_json::from_str(&output).unwrap(), 1.);
    let newer = command(
        &session,
        Some(&assistant),
        "solve",
        &request(json!({"mode":"dense_scrutiny"}), 3),
    )
    .unwrap();
    let newer_id = newer["job_id"].as_str().unwrap();
    receive(&session, newer_id, &events, "progress", 3);
    assert_eq!(
        wait_for_job(&session, newer_id, &ready, Duration::from_secs(10)),
        3
    );
    release.send(()).unwrap();
    assert_eq!(
        receive(&session, newer_id, &events, "outcome", 3)["current"],
        true
    );
    let changed = session.solved(newer_id, 3).unwrap();
    signed(&read(&changed), -1.);
}

#[test]
fn the_rule_gate_checks_identity_and_case_coverage_independently_of_standing() {
    use swbpipe_app::rule_gate::qualify_rule_mechanics_with_context as gate;
    let list = catalogue();
    let session = start(&list, properties());
    command(&session, None, "apply_changes", &construction()).unwrap();
    let (_, held) = session.current();
    let input = held.straight_static_input().unwrap();
    let model = &input["model"];
    let context = json!({"request":input});
    let solved = solve_straight_model(&held, PreviewSolverMode::SparseInteractive).unwrap();
    let result = json!(solved);
    gate(model, &result, Some(&context)).unwrap();
    gate(model, &result, None).unwrap();
    let mismatch = json!({"request":{"model":{"project":{"id":"other"}}}});
    assert_eq!(
        gate(model, &result, Some(&mismatch)).unwrap_err(),
        "RULE_NUMERICAL_INVOCATION_MODEL_MISMATCH"
    );
    let mut different = result.clone();
    different["numerical_quality"]["cases"][0]["solve_quality"] = json!("sensitive");
    different["numerical_quality"]["status"] = json!("sensitive");
    gate(model, &different, Some(&context)).unwrap();
    for (pointer, replacement, reason) in [
        (
            "/status/mechanics",
            json!("blocked"),
            "RULE_MECHANICS_NOT_SOLVED",
        ),
        (
            "/model_ref",
            json!("other"),
            "RULE_NUMERICAL_PROJECT_MISMATCH",
        ),
        (
            "/schema_version",
            json!("unknown"),
            "RULE_NUMERICAL_SOURCE_UNSUPPORTED",
        ),
        (
            "/producer/semantic_contract_id",
            json!("other"),
            "RULE_NUMERICAL_SOURCE_UNSUPPORTED",
        ),
        (
            "/producer/component_version",
            json!("wrong"),
            "RULE_NUMERICAL_SOURCE_UNSUPPORTED",
        ),
        (
            "/numerical_quality/cases",
            Value::Null,
            "RULE_NUMERICAL_CASE_COVERAGE_UNAVAILABLE",
        ),
        (
            "/numerical_quality/cases",
            json!([]),
            "RULE_NUMERICAL_CASE_COVERAGE_UNAVAILABLE",
        ),
        (
            "/numerical_quality/cases/0/basis_ref/ref_id",
            json!("another"),
            "RULE_NUMERICAL_CASE_COVERAGE_UNAVAILABLE",
        ),
        (
            "/numerical_quality/cases/0/basis_ref/ref_type",
            json!("combination"),
            "RULE_NUMERICAL_CASE_COVERAGE_UNAVAILABLE",
        ),
    ] {
        let mut changed = result.clone();
        *changed.pointer_mut(pointer).unwrap() = replacement;
        assert!(
            gate(model, &changed, Some(&context))
                .unwrap_err()
                .starts_with(reason),
            "{pointer}"
        );
    }
    for (pointer, replacement) in [
        ("/project/id", json!(" ")),
        ("/load_cases", json!([])),
        ("/load_cases", json!([{}])),
        ("/load_cases", json!([{"id":"case"},{"id":"case"}])),
        ("/load_cases/0/id", json!("  ")),
    ] {
        let mut changed = model.clone();
        *changed.pointer_mut(pointer).unwrap() = replacement;
        assert!(
            gate(&changed, &result, None)
                .unwrap_err()
                .starts_with("RULE_NUMERICAL_CASE_COVERAGE_UNAVAILABLE"),
            "{pointer}"
        );
    }
    let mut two = model.clone();
    two["load_cases"] = json!([{"id":"case"},{"id":"other"}]);
    let mut incomplete = result.clone();
    let original = &result["numerical_quality"]["cases"][0];
    incomplete["numerical_quality"]["cases"] = json!([original, original]);
    assert!(gate(&two, &incomplete, None).is_err());
    incomplete["numerical_quality"]["cases"][1]["basis_ref"]["ref_id"] = json!("other");
    gate(&two, &incomplete, None).unwrap();
}

fn weight_arguments() -> Value {
    json!({"case_id":"weight","label":"Invented pipe","pipe_refs":["pipe"],
        "gravity":{"axis":"global_z","value":-7.0,"unit":"m/s^2"},"provenance":"invented values"})
}

fn start_weight_model(list: &Capabilities, insulated: bool) -> Session<'_, ()> {
    let mut initial = json!(properties().records());
    let source = initial["project"]["source"].clone();
    initial["records"][0]["fields"]["density"] =
        json!({"entered":{"source":source,"value":q(7850.0,"kg/m^3")}});
    let session = start(list, Model::open(&initial.to_string()).unwrap());
    let mut construct = construction();
    if insulated {
        let fields = &mut construct["arguments"]["changes"][2]["arguments"]["values"];
        fields["insulation_thickness"] = q(25., "mm");
        fields["insulation_density"] = q(85., "kg/m^3");
    }
    command(&session, None, "apply_changes", &construct).unwrap();
    session
}

#[test]
fn both_callers_generate_the_native_weight_plan_from_entered_properties_only() {
    use open_pipe_stress_operation_applier::sha256_hex;
    use swbpipe_model_records::canonical_json;
    let list = catalogue();
    let args = weight_arguments();
    let plan = "generate_self_weight_operation_plan";
    let incomplete = start(&list, properties());
    assert!(command(&incomplete, None, plan, &request(args.clone(), 1)).is_err());
    command(&incomplete, None, "apply_changes", &construction()).unwrap();
    let no_density = command(&incomplete, None, plan, &request(args.clone(), 2)).unwrap();
    assert_eq!(no_density["status"], "blocked");
    assert!(no_density["plan"].is_null());
    // Why: The two command paths share the same generator. Preserve its complete answers from before the browser removal.
    assert_eq!(
        sha256_hex(&canonical_json(&no_density)),
        "8c6a5e0508a93ac91b4e2b6ee5c8a84e500d99f1bde37b5f55a73eb19dc4769e"
    );
    assert!(
        command(
            &incomplete,
            None,
            "solve",
            &request(json!({"mode":"other"}), 2)
        )
        .unwrap_err()
        .contains("Unknown solver mode")
    );
    for insulated in [false, true] {
        let session = start_weight_model(&list, insulated);
        let (revision, held) = session.current();
        assert!(held.straight_static_input().is_err());
        let original = held.weight_plan_model().unwrap();
        let mut direct = args.clone();
        direct["source_model_hash"] =
            json!(format!("sha256:{}", sha256_hex(&canonical_json(&original))));
        let expected = swbpipe_weight_plan::generate_plan(&original, &direct);
        assert_eq!(expected["status"], "ready", "{expected}");
        let client = session.begin("plan", "R").unwrap();
        let events = session.subscribe();
        for actor in [None, Some(&client)] {
            let answer = command(&session, actor, plan, &request(args.clone(), revision)).unwrap();
            assert_eq!(
                sha256_hex(&canonical_json(&answer)),
                if insulated {
                    "56cd5e341160feaded49d32ab6d0422e058f2f3b99a56a0a94fe216bdb0a212f"
                } else {
                    "e3b8aeac198096f3edd8a442978554c6e79865d6d45485eeac4f12cf744fd099"
                }
            );
            assert_eq!(
                answer,
                json!({"plan":expected["plan"],"status":"ready","diagnostics":[]})
            );
            let evidence = &answer["plan"]["source_evidence"][0];
            let bare = 7850. * (0.2_f64.powi(2) - 0.18_f64.powi(2));
            let coating = if insulated {
                85. * (0.25_f64.powi(2) - 0.2_f64.powi(2))
            } else {
                0.
            };
            let mass = std::f64::consts::PI * (bare + coating) / 4.;
            assert!((evidence["mass_kg_per_m"].as_f64().unwrap() - mass).abs() < 1e-10);
            let magnitude = &evidence["generated_payload"]["magnitude"];
            assert_eq!(magnitude["unit"], "N/m");
            assert!((magnitude["value"].as_f64().unwrap() + 7. * mass).abs() < 1e-9);
            assert_eq!(evidence["insulation_absent"], !insulated);
            let mut malformed = args.clone();
            malformed["pipe_refs"] = json!([1]);
            assert_eq!(
                command(&session, actor, plan, &request(malformed, revision)).unwrap_err(),
                "Each pipe needs its identity"
            );
            for invalid in [json!(0), json!(["missing"]), json!(["root"])] {
                let mut wrong = args.clone();
                wrong["pipe_refs"] = invalid;
                assert!(command(&session, actor, plan, &request(wrong, revision)).is_err());
            }
            assert_eq!(
                command(&session, actor, plan, &request(args.clone(), revision - 1)).unwrap_err(),
                format!("Expected the current model revision {revision}")
            );
            assert!(
                command(
                    &session,
                    actor,
                    "solve",
                    &request(json!({"mode":"other"}), revision)
                )
                .is_err()
            );
            assert_eq!(session.current().0, revision);
            assert_eq!(session.current().1.stored(), held.stored());
            assert!(events.try_recv().is_err());
        }
    }
}

#[test]
fn a_fifth_solve_needs_an_explicit_discard_of_one_completed_preview() {
    let list = catalogue();
    for from_tool in [false, true] {
        let s = start(&list, properties());
        s.window("apply_changes", &construction().to_string())
            .unwrap();
        let host = s.begin("test", "R").unwrap();
        let who = from_tool.then_some(&host);
        let solve = |revision| {
            command(
                &s,
                who,
                "solve",
                &request(json!({"mode":"sparse_interactive"}), revision),
            )
        };
        let solved = |revision| {
            let events = s.subscribe();
            let receipt = solve(revision).unwrap();
            let id = receipt["job_id"].as_str().unwrap().to_owned();
            assert_eq!(receive(&s, &id, &events, "progress", revision)["solve"], id);
            let report = receive(&s, &id, &events, "outcome", revision);
            assert_eq!(report["report"]["job_id"], id);
            assert_eq!(report["report"]["result_available"], true);
            id
        };
        let first = solved(2);
        let old = solved(2);
        apply(&s, None, change_force(-1000.), 2).unwrap();
        let current = solved(3);
        let recent = solved(3);
        let (revision, model) = s.current();
        let dirty = s.unsaved();
        assert!(solve(3).unwrap_err().contains("RetentionFull"));
        let events = s.subscribe();
        let discard = |id: &str, at: u64| {
            command(
                &s,
                who,
                "discard_solve_preview",
                &request(json!({"solve":id,"revision":at}), 3),
            )
        };
        assert!(discard("unknown", 2).is_err());
        assert!(discard(&old, 3).is_err());
        assert!(discard(&current, 2).is_err());
        assert!(solve(3).unwrap_err().contains("RetentionFull"));
        assert!(events.try_recv().is_err());
        let still_reading = s.solved(&old, 2).unwrap();
        let answer = discard(&old, 2).unwrap();
        assert_eq!(
            answer,
            json!({"event":"preview_discarded","solve":old,"revision":2,"current":false})
        );
        assert_eq!(events.try_recv().unwrap(), answer);
        assert!(discard(&old, 2).is_err());
        assert!(events.try_recv().is_err());
        assert!(s.solved(&old, 2).is_err());
        for reader in [None, Some(&host)] {
            let status = command(
                &s,
                reader,
                "solve_status",
                &request(json!({"solve":old}), 3),
            )
            .unwrap();
            assert_eq!(status["report"]["result_available"], false);
            assert_eq!(status["report"]["state"], "completed");
            assert!(
                command(
                    &s,
                    reader,
                    "read_results",
                    &request(json!({"solve":old,"revision":2}), 3)
                )
                .is_err()
            );
            assert!(
                command(
                    &s,
                    reader,
                    "read_solved_record",
                    &request(json!({"solve":old,"revision":2,"record":"pull"}), 3)
                )
                .is_err()
            );
        }
        signed(&read(&still_reading), 1.);
        drop(still_reading);
        assert_eq!(s.unsaved(), dirty);
        let fifth = solved(3);
        let mut after_fifth = s.unsaved();
        assert!(after_fifth.remove(&Work::Solve(fifth.clone())).is_some());
        assert_eq!(after_fifth, dirty);
        let after_fifth = s.unsaved();
        for (id, at, sign) in [
            (&first, 2, 1.),
            (&current, 3, -1.),
            (&recent, 3, -1.),
            (&fifth, 3, -1.),
        ] {
            signed(&read(&s.solved(id, at).unwrap()), sign);
        }
        assert!(solve(3).unwrap_err().contains("RetentionFull"));
        assert_eq!(s.unsaved(), after_fifth);
        assert_eq!(discard(&current, 3).unwrap()["current"], true);
        assert_eq!(s.current().0, revision);
        assert_eq!(s.current().1.stored(), model.stored());
        assert_eq!(s.unsaved(), after_fifth);
    }
}

#[test]
fn each_history_action_alone_invalidates_a_fresh_solve_for_both_readers() {
    let list = catalogue();
    for by_tool in [false, true] {
        let session = start(&list, properties());
        session
            .window("apply_changes", &construction().to_string())
            .unwrap();
        let original = session.current().1;
        let host = session.begin("history", "R").unwrap();
        let actor = by_tool.then_some(&host);
        let forward = apply(&session, Some(&host), change_force(-1000.), 2).unwrap();
        assert_eq!(forward["step"], 2);
        let reversed = session.current().1;
        for (action, at, arguments, before, after, sign) in [
            ("undo", 3, json!({}), &reversed, &original, -1.),
            ("redo", 4, json!({}), &original, &reversed, 1.),
            (
                "undo_change",
                5,
                json!({"step":2}),
                &reversed,
                &original,
                -1.,
            ),
            (
                "redo_change",
                6,
                json!({"step":2}),
                &original,
                &reversed,
                1.,
            ),
            (
                "undo_request",
                7,
                json!({"step":2}),
                &reversed,
                &original,
                -1.,
            ),
        ] {
            assert_eq!(session.current().1.stored(), before.stored(), "{action}");
            let rx = session.subscribe();
            let job = command(
                &session,
                actor,
                "solve",
                &request(json!({"mode":"sparse_interactive"}), at),
            )
            .unwrap();
            let id = job["job_id"].as_str().unwrap();
            assert_eq!(receive(&session, id, &rx, "progress", at)["solve"], id);
            let report = receive(&session, id, &rx, "outcome", at);
            assert_eq!(report["report"]["state"], "completed");
            assert_eq!(report["report"]["job_id"], id);
            assert_eq!(report["current"], true);
            let bytes = session.solved(id, at).unwrap();
            let publication = read(&bytes);
            signed(&publication, sign);
            let check = |current, revision| {
                for who in [None, Some(&host)] {
                    for (name, args) in [
                        ("solve_status", json!({"solve":id})),
                        ("read_results", json!({"solve":id,"revision":at})),
                        (
                            "read_solved_record",
                            json!({"solve":id,"revision":at,"record":"pull"}),
                        ),
                    ] {
                        let answer =
                            command(&session, who, name, &request(args, revision)).unwrap();
                        assert_eq!(answer["current"], current, "{action} {name}");
                        assert_eq!(answer["revision"], at);
                        assert_eq!(answer["solve"], id);
                        if name != "solve_status" {
                            assert_eq!(answer["state"], before.state_id());
                        }
                        if name == "read_solved_record" {
                            assert_eq!(answer["record"], json!(before.get("pull").unwrap()));
                        }
                    }
                }
            };
            check(true, at);
            let earlier = currency::readings(&session, &host, id, at, before, action, true);
            let moved = command(&session, actor, action, &request(arguments, at)).unwrap();
            assert_eq!(moved["model"], at + 1);
            assert_eq!(moved["movement"]["steps"], json!([2]));
            assert_eq!(moved["movement"]["changes"], forward["changes"]);
            assert_eq!(session.current().1.stored(), after.stored());
            check(false, at + 1);
            assert_eq!(
                currency::readings(&session, &host, id, at, before, action, true),
                earlier,
                "Result data changed on {action}"
            );
            let retained = session.solved(id, at).unwrap();
            assert!(Arc::ptr_eq(&retained, &bytes));
            assert_eq!(read(&retained), publication);
            assert!(session.solved(id, at + 1).is_err());
            drop(bytes);
            let discarded = command(
                &session,
                actor,
                "discard_solve_preview",
                &request(json!({"solve":id,"revision":at}), at + 1),
            )
            .unwrap();
            assert_eq!(discarded["current"], false);
            assert_eq!(session.current().0, at + 1);
        }
    }
}
