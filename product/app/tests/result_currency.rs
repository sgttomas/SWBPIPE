//! Cross the native result boundary on both sides of one edit at a time.
extern crate swbpipe_model_records as open_pipe_stress_canonical_json;
#[path = "support/currency.rs"]
mod currency;
pub mod support;
use open_pipe_stress_operation_applier::editor::{
    Action, Catalogue, Definition, RecordKinds, Sources,
};
use support::*;
#[path = "../../crates/operations/tests/support/editor.rs"]
mod fixture;
use fixture::document;
#[path = "../../crates/operations/tests/support/example_model.rs"]
mod example_model;
use std::time::Duration;
use swbpipe_model_records::model::Datum;

fn model() -> Model {
    let mut data = json!(example_model::example_document().records());
    let source = data["project"]["source"].clone();
    let field = |value: Value| json!({"entered":{"source":source,"value":value}});
    data["project"]["fields"]["shear_model"] = field(json!("euler_bernoulli"));
    data["project"]["fields"]["invented_values_statement"] =
        field(json!("All values in this test are invented."));
    let rows = data["records"].as_array_mut().unwrap();
    rows.retain(|row| {
        row["id"] != "unused-node"
            && row["id"] != "example-spring"
            && row["id"] != "example-bearing"
            && row["id"] != "example-friction"
            && matches!(
                row["kind"].as_str().unwrap(),
                "pipe"
                    | "node"
                    | "support"
                    | "material"
                    | "section"
                    | "line"
                    | "case"
                    | "point_load"
                    | "rule_pack_ref"
                    | "combination"
                    | "term"
            )
    });
    let mut loads = Vec::new();
    for row in rows {
        let id = row["id"].as_str().unwrap().to_owned();
        let kind = row["kind"].as_str().unwrap().to_owned();
        let f = &mut row["fields"];
        match kind.as_str() {
            "node" if id == "node" => f["z"] = field(q(0., "m")),
            "material" => {
                *f = json!({"constitutive_basis":field(json!("homogeneous_isotropic_E_nu_v1")),
                "elastic_modulus":field(q(200.,"GPa")),"poisson_ratio":field(q(0.3,"1"))})
            }
            "section" => f["corrosion_allowance"] = field(q(0., "m")),
            "support" => {
                *f = json!({"family":field(json!("anchor")), "node":field(json!("origin")),
                "restraints":field(json!(["UX","UY","UZ","RX","RY","RZ"]))})
            }
            "pipe" => {
                let (from, to) = match id.as_str() {
                    "pipe" => ("node", "end"),
                    "leg-in" => ("origin", "turn"),
                    "leg-out" => ("turn", "turn-far"),
                    "bound-pipe" => ("origin", "bend-start"),
                    "next-row" => ("bend-start", "bend-end"),
                    "spare-pipe" => ("origin", "node"),
                    _ => panic!("{id}"),
                };
                let section = if id == "bound-pipe" {
                    "bound-size"
                } else {
                    "layout-section"
                };
                *f = json!({"from_node":field(json!(from)),"to_node":field(json!(to)),
                    "material":field(json!("layout-material")), "section":field(json!(section)),
                    "local_y_x":field(q(0.,"1")),"local_y_y":field(q(0.,"1")),"local_y_z":field(q(1.,"1"))});
                if id == "pipe" {
                    f["line"] = field(json!("line"));
                }
            }
            "case" => {
                let load = if id == "case" {
                    "load".to_string()
                } else {
                    let name = format!("pull-{id}");
                    loads.push(json!({"kind":"point_load","source":source,"id":name,
                        "fields":{"node":field(json!("node")),"axes":field(json!("model")),"force_z":field(q(-50.,"N"))}}));
                    name
                };
                *f = json!({"category":field(json!("Invented check")), "loads":field(json!([load])),
                    "pressure_regions":field(json!([]))});
            }
            _ => {}
        }
    }
    data["records"].as_array_mut().unwrap().extend(loads);
    Model::open(&data.to_string()).unwrap()
}

fn start_case(list: &Capabilities, start: Model) -> Session<'_, ()> {
    let mut inputs = Sources::default();
    inputs.layout(&["bound-pipe", "next-row"]).unwrap();
    inputs
        .add_library(
            "sample",
            "opened-library.json",
            include_bytes!("../../crates/operations/tests/fixtures/opened-library.json"),
        )
        .unwrap();
    Session::open(list, start, (), inputs, jobs(), Bindings::new()).unwrap()
}

// Why: Every mapped hanger needs an explicit choice in every case before a solve.
fn with_hanger(model: &Model) -> Model {
    let mut document = json!(model.records());
    let source = document["project"]["source"].clone();
    let field = |value: Value| json!({"entered":{"source":source,"value":value}});
    let rows = document["records"].as_array_mut().unwrap();
    rows.push(json!({"kind":"support","id":"suspension","source":source,"fields":{
        "node":field(json!("end")), "family":field(json!("constant_effort_support")),
        "hanger_type":field(json!("constant_effort_support")), "restraints":field(json!(["UZ"])),
        "constant_load":field(q(125.,"N")), "travel":field(q(50.,"mm")),
        "source_reference":field(json!("Invented suspension"))
    }}));
    for case in model
        .records()
        .records
        .iter()
        .filter(|row| row.kind == "case")
    {
        let id = if case.id == "base-case" {
            "spare-choice".into()
        } else {
            format!("choice-{}", case.id)
        };
        rows.push(
            json!({"kind":"support_choice","id":id,"source":source,"fields":{
                "case":field(json!(case.id)), "support":field(json!("suspension")),
                "behaviour":field(json!("as_designed"))
            }}),
        );
    }
    Model::open(&document.to_string()).unwrap()
}

// Why: A solve before a linked creation cannot prove currency for an edit made alone.
fn prerequisites(
    op: &Definition,
    solved: &Model,
    draft: &Model,
) -> Option<(Model, Option<&'static str>, Vec<Value>)> {
    let (ids, reason): (&[&str], _) = match &op.effect {
        Action::Create {
            record: RecordKinds::Fixed(kind),
            ..
        } => match kind.as_str() {
            "pressure_region" => (&["inlet-end", "outlet-end"], None),
            "support_choice" if op.name == "create_friction_override" => {
                (&["example-bearing", "example-friction"], None)
            }
            "support_choice" => (
                &["example-spring"],
                Some("support[example-spring].family linear_spring has no straight static mapping"),
            ),
            _ => return None,
        },
        Action::Delete {
            record: RecordKinds::Fixed(kind),
        } => match kind.as_str() {
            "material_point" => (&["spare-point"], None),
            "material_basis" => (
                &["spare-basis"],
                Some("material_basis[spare-basis] requires a separate solver mapping"),
            ),
            "end" => (&["spare-end"], None),
            "pressure_region" => (&["spare-region", "inlet-end", "outlet-end"], None),
            _ => return None,
        },
        _ => return None,
    };
    let mut data = solved.records().clone();
    let mut linked = Vec::new();
    for &id in ids {
        let mut row = draft.get(id).unwrap().clone();
        if row.kind == "material_point" {
            let material = solved.get("layout-material").unwrap();
            row.fields.insert(
                "poisson_ratio".into(),
                material.fields["poisson_ratio"].clone(),
            );
            // Why: Select a strict interior temperature that depends on the point being deleted.
            let temperature = |value| {
                let mut field = row.fields["temperature"].clone();
                let Datum::Quantity(t) = &mut field.entered.as_mut().unwrap().value else {
                    unreachable!()
                };
                assert_eq!(t.unit, "degC");
                t.value = value;
                field
            };
            let mut cold = row.clone();
            cold.id = "cold-point".into();
            cold.fields.insert("temperature".into(), temperature(10.));
            cold.fields.insert(
                "elastic_modulus".into(),
                material.fields["elastic_modulus"].clone(),
            );
            data.records.push(cold);
            let case = data.records.iter_mut().find(|r| r.id == "case").unwrap();
            case.fields
                .insert("modulus_basis_temperature".into(), temperature(30.));
        }
        if id == "spare-end" {
            let member = solved.get("next-row").unwrap();
            row.fields
                .insert("node".into(), member.fields["to_node"].clone());
        }
        if matches!(op.effect, Action::Create { .. }) {
            let values: Value = row
                .fields
                .iter()
                .map(|(k, v)| (k.clone(), json!(v.entered.as_ref().unwrap().value)))
                .collect();
            linked.push(match row.kind.as_str() {
                "end" => json!({"id":id,"operation":"create_end","arguments":{"target":id,"position":0,"values":values}}),
                "support" => json!({"id":id,"operation":"create_support","arguments":{"target":id,"position":0,"values":values}}),
                _ => unreachable!(),
            });
        }
        data.records.push(row);
    }
    if !linked.is_empty() {
        linked.push(json!({"id":"linked","operation":op.name,"arguments":op.example}));
    }
    Some((Model::from_records(data).unwrap(), reason, linked))
}

fn undo_redo(
    session: &Session<'_, ()>,
    who: Option<&Assistant<'_, ()>>,
    initial: &Model,
    edit: &Value,
) {
    let after = session.current().1;
    for (action, at, restored) in [("undo", 2, initial), ("redo", 3, &after)] {
        let moved = command(session, who, action, &request(json!({}), at)).unwrap();
        assert_eq!(moved["movement"]["steps"], json!([1]));
        assert_eq!(moved["movement"]["changes"], edit["changes"]);
        assert_eq!(session.current().0, at + 1);
        assert_eq!(session.current().1.stored(), restored.stored());
    }
}

fn refused_before_edit(list: &Capabilities, op: &Definition, initial: &Model, reason: &str) {
    assert_eq!(initial.straight_static_input().unwrap_err(), reason);
    for by_assistant in [false, true] {
        let session = start_case(list, initial.clone());
        let host = session.begin("trial", "R").unwrap();
        let who = by_assistant.then_some(&host);
        let events = session.subscribe();
        let solve = request(json!({"mode":"sparse_interactive"}), 1);
        assert_eq!(command(&session, who, "solve", &solve).unwrap_err(), reason);
        assert!(events.try_recv().is_err());
        assert_eq!(session.current().0, 1);
        assert_eq!(session.current().1.stored(), initial.stored());
        let args = json!(op.example);
        let edit = command(&session, who, &op.name, &request(args.clone(), 1)).unwrap();
        assert_eq!(edit["model"], 2);
        assert_eq!(edit["step"], 1);
        let after = session.current().1;
        let target = args["target"].as_str().unwrap();
        if matches!(op.effect, Action::Delete { .. }) {
            assert!(initial.get(target).is_some() && after.get(target).is_none());
        } else {
            let row = after.get(target).unwrap();
            assert!(initial.get(target).is_none());
            for (field, value) in args["values"].as_object().unwrap() {
                assert_eq!(json!(row.entered(field)), *value);
            }
        }
        undo_redo(&session, who, initial, &edit);
    }
}

// Why: An edit that requires an unmapped input still needs its real prerequisite in both layers.
fn example(op: &Definition, solved: &Model, draft: &Model) -> (Model, Value, Option<String>) {
    let mut args = json!(op.example);
    let mut data = solved.records().clone();
    let mut missing = None;
    let target = args["target"].as_str().unwrap().to_owned();
    let mut add = |id: &str| {
        let mut row = draft.get(id).unwrap().clone();
        if row.kind == "intensification" {
            row.fields
                .get_mut("element")
                .unwrap()
                .entered
                .as_mut()
                .unwrap()
                .value = Datum::Text("pipe".into());
        }
        assert!(
            matches!(
                row.kind.as_str(),
                "condition" | "bend" | "intensification" | "joint_axes" | "wind_span"
            ),
            "Supply the missing pre-edit record for {}",
            op.name
        );
        if row.kind != "condition" {
            missing = Some(format!(
                "{}[{id}] requires a separate solver mapping",
                row.kind
            ));
        }
        data.records.push(row);
    };
    match &op.effect {
        Action::SelectRecord {} => {
            args = json!({"target":"section","entry":"section-size","provider":"sample"})
        }
        Action::Create { .. } if args["values"]["element"] == "fitting" => {
            args["values"]["element"] = json!("pipe")
        }
        Action::Enter { .. } if args["values"]["temperature_condition"].is_string() => {
            args["values"] = json!({"use_added_weight":false});
        }
        Action::Assign { .. } if args["values"]["condition"].is_string() => add("hot"),
        Action::Delete { .. } if target == "spare-choice" => {
            return (with_hanger(solved), args, None);
        }
        Action::Delete { .. } if target == "spare-envelope" => {
            data.records.push(draft.get(&target).unwrap().clone())
        }
        Action::Delete { .. } if target == "unused-node" => {
            let mut node = draft.get("origin").unwrap().clone();
            node.id = target;
            let x = &mut node
                .fields
                .get_mut("x")
                .unwrap()
                .entered
                .as_mut()
                .unwrap()
                .value;
            let Datum::Quantity(distance) = x else {
                unreachable!()
            };
            distance.value = -1.;
            data.records.push(node);
        }
        Action::Delete { .. } | Action::Modify { .. } | Action::Enter { .. }
            if solved.get(&target).is_none() =>
        {
            add(&target);
        }
        Action::BareWeight {} | Action::ClearFields { .. } => {
            let field = if matches!(op.effect, Action::BareWeight {}) {
                "imported_weight"
            } else {
                args["field"].as_str().unwrap_or("use_added_weight")
            };
            let item = data.records.iter_mut().find(|r| r.id == target).unwrap();
            item.fields.insert(
                field.to_owned(),
                draft.get(&target).unwrap().fields[field].clone(),
            );
            missing = Some(format!(
                "{}[{target}].{field} has no static mapping yet",
                item.kind
            ));
        }
        _ => {}
    }
    (Model::from_records(data).unwrap(), args, missing)
}

fn check_readers(
    session: &Session<'_, ()>,
    host: &Assistant<'_, ()>,
    id: &str,
    original: &Model,
    current: bool,
    op: &str,
) {
    let revision = if current { 1 } else { 2 };
    for who in [None, Some(host)] {
        let role = if who.is_some() { "assistant" } else { "window" };
        for (name, query) in [
            (
                "read_result_page",
                json!({"solve":id, "revision":1, "query":{"offset":0,"limit":1}}),
            ),
            (
                "read_result_array",
                json!({"solve":id, "revision":1, "kind":"global_nodal_displacement_y",
                    "basis":{"ref_type":"load_case","ref_id":"case"}}),
            ),
        ] {
            let answer = command(session, who, name, &request(query, revision)).unwrap();
            assert_eq!(
                answer["identity"],
                json!({"solve":id,"state":original.state_id(),"revision":1}),
                "{op} {role} {name}"
            );
            assert_eq!(answer["current"], current, "{op} {role} {name}");
        }
        for (name, args) in [
            ("solve_status", json!({"solve":id})),
            ("read_results", json!({"solve":id,"revision":1})),
            (
                "read_solved_record",
                json!({"solve":id,"revision":1,"record":"pipe"}),
            ),
        ] {
            let response = command(session, who, name, &request(args, revision)).unwrap();
            assert_eq!(response["current"], current, "{op} {role} {name}");
            assert_eq!(response["revision"], 1, "{op} {role} {name}");
            assert_eq!(response["solve"], id);
            if name != "solve_status" {
                assert_eq!(response["state"], original.state_id());
            }
            if name == "read_solved_record" {
                assert_eq!(response["record"], json!(original.get("pipe").unwrap()));
            }
        }
    }
}

#[test]
fn an_incomplete_material_point_refuses_a_solve_but_can_be_removed() {
    let mut data = model().records().clone();
    data.records.push(
        example_model::example_document()
            .get("spare-point")
            .unwrap()
            .clone(),
    );
    let op = operations().operation("delete_material_point").unwrap();
    refused_before_edit(
        &catalogue(),
        op,
        &Model::from_records(data).unwrap(),
        "material_point[spare-point].poisson_ratio is missing",
    );
}

#[test]
fn independent_edits_keep_the_solved_revision_and_unmapped_inputs_remain_explicit() {
    let list = catalogue();
    let editor = Catalogue::discover(&root().join("../crates/operations/declarations")).unwrap();
    let solved = model();
    let draft = example_model::example_document();
    let mut solved_count = 0;
    let mut unavailable = Vec::new();
    let mut unproved = Vec::new();
    let mut linked_solves = 0;
    let mut friction_solves = std::collections::BTreeSet::new();
    // Why: An edit of the open pack leaves the model and its solve current. tests/evaluate_rules.rs holds that.
    let of_the_model = || editor.operations().filter(|op| !matches!(op.effect, Action::Other { .. }));
    let trials = of_the_model().flat_map(|op| {
        let name = op.name.as_str();
        let mut trials = Vec::new();
        if let Some((initial, reason, linked)) = prerequisites(op, &solved, &draft) {
            if let Some(reason) = reason {
                refused_before_edit(&list, op, &initial, reason);
                unproved.push(format!("{name}: {reason}"));
            } else {
                trials.push((op, initial, json!(op.example), None, name));
            }
            if !linked.is_empty() {
                trials.push((
                    op,
                    solved.clone(),
                    json!({"changes":linked}),
                    None,
                    "apply_changes",
                ));
            }
        } else {
            let (initial, args, unmapped) = example(op, &solved, &draft);
            trials.push((op, initial, args, unmapped, name));
        }
        trials
    });
    for (op, initial, args, unmapped, command_name) in trials {
        let name = op.name.as_str();
        for by_assistant in [false, true] {
            let s = start_case(&list, initial.clone());
            let host = s.begin("trial", "R").unwrap();
            let who = by_assistant.then_some(&host);
            let events = s.subscribe();
            let step = |s: &Session<'_, ()>| {
                let response = command(s, who, command_name, &request(args.clone(), 1))
                    .unwrap_or_else(|e| panic!("{name} assistant={by_assistant}: {e}"));
                assert_eq!(response["model"], 2, "{name}");
                assert_eq!(response["step"], 1, "{name}");
                assert_eq!(
                    response["changes"].as_array().unwrap().last().unwrap()["operation"],
                    name
                );
                response
            };
            let start = command(
                &s,
                who,
                "solve",
                &request(json!({"mode":"sparse_interactive"}), 1),
            );
            let receipt = match start {
                Err(reason) => {
                    assert_eq!(Some(&reason), unmapped.as_ref(), "{name}");
                    assert_eq!(initial.straight_static_input().unwrap_err(), reason);
                    assert!(events.try_recv().is_err());
                    assert_eq!(s.current().0, 1);
                    assert_eq!(s.current().1.stored(), initial.stored());
                    let edit = step(&s);
                    undo_redo(&s, who, &initial, &edit);
                    if !by_assistant {
                        unavailable.push(format!("{name}: {reason}"));
                    }
                    continue;
                }
                Ok(result) => {
                    assert_eq!(unmapped, None, "{name} unexpectedly admitted");
                    result
                }
            };
            let id = receipt["job_id"].as_str().unwrap();
            assert_eq!(
                wait_for_job(&s, id, &events, Duration::from_secs(8))["event"],
                "progress"
            );
            let outcome = wait_for_job(&s, id, &events, Duration::from_secs(20));
            assert_eq!(outcome["event"], "outcome");
            assert_eq!(outcome["report"]["job_id"], id);
            assert_eq!(outcome["report"]["state"], "completed", "{name}: {outcome}");
            assert_eq!(outcome["current"], true);
            assert_eq!(outcome["revision"], 1);
            let before = s.solved(id, 1).unwrap();
            let value: Value = serde_json::from_str(before.context()).unwrap();
            if value["status"]["mechanics"] != "MECHANICS_SOLVED" {
                assert_eq!(
                    args["target"], "unused-node",
                    "{name}: {}",
                    value["diagnostics"]
                );
                assert_eq!(value["status"]["mechanics"], "MODEL_INCOMPLETE");
                assert!(value["diagnostics"].as_array().unwrap().iter().any(|d| {
                    d["severity"] == "blocking" && d["code"] == "NUMERICAL_INTEGRITY_UNRESOLVED"
                }));
                if !by_assistant {
                    unavailable.push(format!("{name}: unattached node"));
                }
            } else {
                if name == "create_friction_override" {
                    assert!(friction_solves.insert((command_name, by_assistant)));
                }
                if command_name == name {
                    solved_count += 1;
                } else if name != "create_friction_override" {
                    linked_solves += 1;
                }
            }
            check_readers(&s, &host, id, &initial, true, name);
            let complete = value["status"]["mechanics"] == "MECHANICS_SOLVED";
            let earlier = currency::readings(&s, &host, id, 1, &initial, name, complete);
            let edit = step(&s);
            check_readers(&s, &host, id, &initial, false, name);
            assert_eq!(
                currency::readings(&s, &host, id, 1, &initial, name, complete),
                earlier,
                "Result data changed on {name}"
            );
            assert!(Arc::ptr_eq(&s.solved(id, 1).unwrap(), &before));
            assert!(s.solved(id, 2).is_err());
            if command_name == "apply_changes" {
                let after = s.current().1;
                for change in args["changes"].as_array().unwrap() {
                    let input = &change["arguments"];
                    let row = after.get(input["target"].as_str().unwrap()).unwrap();
                    for (field, value) in input["values"].as_object().unwrap() {
                        assert_eq!(json!(row.entered(field)), *value);
                    }
                }
            } else if matches!(op.effect, Action::Delete { .. }) {
                let target = args["target"].as_str().unwrap();
                assert!(initial.get(target).is_some() && s.current().1.get(target).is_none());
            } else if matches!(op.effect, Action::Create { .. }) {
                let target = args["target"].as_str().unwrap();
                let after = s.current().1;
                let row = after.get(target).unwrap();
                assert!(initial.get(target).is_none());
                for (field, value) in args["values"].as_object().unwrap() {
                    assert_eq!(json!(row.entered(field)), *value, "{name} {field}");
                }
            }
            undo_redo(&s, who, &initial, &edit);
            assert_eq!(
                currency::readings(&s, &host, id, 1, &initial, name, complete),
                earlier,
                "Result data changed after undo and redo of {name}"
            );
        }
    }
    println!(
        "Successful pre-edit solves {solved_count}. No completed mechanics before these edits {unavailable:?}"
    );
    println!(
        "Unproved individual pre-edit comparisons {unproved:?}. Separately solved linked creations {linked_solves}. Friction comparisons (command, assistant) {friction_solves:?}"
    );
    assert_eq!(unproved.len(), 2);
    assert_eq!(linked_solves, 4);
    if editor.operation("create_friction_override").is_ok() {
        for command in ["create_friction_override", "apply_changes"] {
            for assistant in [false, true] {
                assert!(
                    friction_solves.contains(&(command, assistant)),
                    "Missing pre-edit solve for friction via {command}, assistant={assistant}"
                );
            }
        }
    }
    assert_eq!(
        solved_count + 2 * (unavailable.len() + unproved.len()),
        2 * of_the_model().count()
    );
    assert!(
        unavailable.len() <= 8,
        "Additional missing pre-edit solves: {unavailable:?}"
    );
}

#[test]
fn clearing_a_reopened_hanger_override_restores_solve_but_not_currency_after_travel() {
    let list = catalogue();
    let repaired = with_hanger(&model());
    let mut data = json!(repaired.records());
    let choice = data["records"]
        .as_array_mut()
        .unwrap()
        .iter_mut()
        .find(|row| row["id"] == "spare-choice")
        .unwrap();
    choice["fields"]["friction_override"] = json!({"entered":{
        "value":false, "source":{"author":"assistant","origin":{"kind":"entered_by_assistant"},"pending":true}
    }});
    let orphan = Model::open(&data.to_string()).unwrap();
    for assistant in [false, true] {
        let s = start_case(&list, orphan.clone());
        let host = s.begin("trial", "R").unwrap();
        let who = assistant.then_some(&host);
        let solve = |revision| request(json!({"mode":"sparse_interactive"}), revision);
        let refusal = "support_choice[spare-choice].friction_override has no static mapping yet";
        assert_eq!(command(&s, who, "solve", &solve(1)).unwrap_err(), refusal);
        let args = json!({"record":"support_choice","target":"spare-choice","values":{},"remove":["friction_override"]});
        let edit = command(&s, who, "set_case_friction", &request(args, 1)).unwrap();
        assert_eq!(s.current().1.stored(), repaired.stored());
        let events = s.subscribe();
        let result = command(&s, who, "solve", &solve(2)).unwrap();
        let id = result["job_id"].as_str().unwrap();
        assert_eq!(
            wait_for_job(&s, id, &events, Duration::from_secs(8))["event"],
            "progress"
        );
        let outcome = wait_for_job(&s, id, &events, Duration::from_secs(20));
        assert_eq!(outcome["report"]["state"], "completed");
        assert_eq!(outcome["current"], true);
        let solved = s.solved(id, 2).unwrap();
        let value: Value = serde_json::from_str(solved.context()).unwrap();
        assert_eq!(value["status"]["mechanics"], "MECHANICS_SOLVED");
        let readings = || currency::readings(&s, &host, id, 2, &repaired, "orphan repair", true);
        let current = readings();
        for (action, at, expected) in [("undo", 2, &orphan), ("redo", 3, &repaired)] {
            let moved = command(&s, who, action, &request(json!({}), at)).unwrap();
            assert_eq!(moved["movement"]["changes"], edit["changes"]);
            assert_eq!(s.current().0, at + 1);
            assert_eq!(s.current().1.stored(), expected.stored());
            assert_eq!(readings(), current);
            if action == "undo" {
                assert_eq!(
                    command(&s, who, "solve", &solve(at + 1)).unwrap_err(),
                    refusal
                );
            }
        }
    }
}
