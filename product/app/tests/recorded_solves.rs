//! A real solve is recorded only against the state it solved, for every kind the solver admits.
pub mod support;
use std::{collections::BTreeSet, fs, time::Duration};
use support::*;
use swbpipe_model_records::model::definition::MODEL;
use swbpipe_project_store::{Lease, Memory, Need, NewSolve, Project, ProjectError, Solver};
use swbpipe_results::reader::{Kinds, Query};

#[derive(Debug)]
struct Unmetered;
impl Lease for Unmetered {
    fn shrink_to(&mut self, _: u64) {}
}
impl Memory for Unmetered {
    fn reserve(&self, _: &str, _: u64) -> Result<Box<dyn Lease>, String> {
        Ok(Box::new(Unmetered))
    }
}

// Why: The store's own test supplies results for the kinds that are not here.
fn changes() -> Vec<(&'static str, &'static str, &'static str, Value)> {
    vec![
        ("project", "study", "up", json!("+Y")),
        ("node", "a", "x", q(-0.5, "m")),
        ("pipe", "span", "name", json!("Header")),
        ("material", "material", "elastic_modulus", q(190e9, "Pa")),
        ("section", "section", "wall_thickness", q(0.02, "m")),
        ("support", "hanger", "installed_load", q(90., "N")),
        ("support_choice", "choice", "notes", json!("Reviewed")),
        ("point_load", "pull", "force_z", q(-500., "N")),
        ("case", "tip-load", "category", json!("Revised")),
        ("combination", "sum", "name", json!("Revised")),
        ("term", "term", "factor", q(2., "1")),
        ("envelope", "limits", "name", json!("Revised")),
        ("line", "line", "name", json!("Line 2")),
        ("import_frame", "frame", "source_up", json!("+Z")),
        ("rule_pack_ref", "rules", "version", json!("2")),
        ("intended_finding", "finding", "intended", json!(false)),
        ("spectrum", "spectrum", "damping_ratio", q(0.05, "1")),
        ("spectrum_point", "peak", "frequency", q(3., "Hz")),
        ("bend", "elbow", "flexibility_in_plane", q(4., "1")),
        ("intensification", "factors", "in_plane", q(1.5, "1")),
        ("valve", "valve", "component_weight", q(900., "N")),
        ("flange", "flange", "stiffness_scale", q(8., "1")),
        ("material_point", "warm", "elastic_modulus", q(185e9, "Pa")),
        ("condition", "running", "name", json!("Revised")),
        (
            "operating_values",
            "contents",
            "contents_density",
            q(900., "kg/m^3"),
        ),
        ("end", "far", "name", json!("Revised")),
        ("pressure_region", "bore", "pressure", q(2e6, "Pa")),
        (
            "wind_profile",
            "hill",
            "reference_density",
            q(1.1, "kg/m^3"),
        ),
        ("distributed_load", "wind", "y", q(60., "N/m")),
        ("temperature_load", "heat", "interval", q(40., "K")),
    ]
}

fn field(value: Value) -> Value {
    json!({"entered":{"value":value,
        "source":{"author":"person","origin":{"kind":"entered"},"pending":false}}})
}

fn row(kind: &str, id: &str, fields: Value) -> Value {
    let fields: serde_json::Map<_, _> = fields
        .as_object()
        .unwrap()
        .iter()
        .map(|(name, value)| (name.clone(), field(value.clone())))
        .collect();
    json!({"kind":kind,"id":id,"fields":fields,
        "source":{"author":"person","origin":{"kind":"entered"},"pending":false}})
}

// Why: Each component continues the run, so a change to any of them reaches the solver.
fn run() -> Vec<Value> {
    let place = |id: &str, x: f64, y: f64| {
        row("node", id, json!({"x":q(x,"m"),"y":q(y,"m"),"z":q(0.,"m")}))
    };
    let member = |kind: &str, id: &str, ends: [&str; 2], more: Value| {
        let mut fields = json!({"from_node":ends[0],"to_node":ends[1],"material":"material",
            "section":"section","local_y_x":q(1.,"1"),"local_y_y":q(0.,"1"),
            "local_y_z":q(0.,"1"),"geometry_source":"Invented","modifier_source":"Invented"});
        let more = more.as_object().unwrap().clone();
        fields.as_object_mut().unwrap().extend(more);
        row(kind, id, fields)
    };
    let body = |length: f64| {
        json!({"use_pipe_section":true,"rigid_body_length":q(length,"m"),"end_a_size":q(200.,"mm"),
            "end_b_size":q(200.,"mm"),"centre_of_gravity_x":q(0.,"m"),
            "centre_of_gravity_y":q(length / 2.,"m"),"centre_of_gravity_z":q(0.,"m"),
            "stiffness_scale":q(10.,"1"),"stiffness_behaviour_reference":"Invented",
            "component_weight":q(800.,"N")})
    };
    let point = |id: &str, at: f64, modulus: f64| {
        row(
            "material_point",
            id,
            json!({"material":"material","temperature":q(at,"degC"),
            "elastic_modulus":q(modulus,"Pa"),"poisson_ratio":q(0.3,"1"),
            "expansion_coefficient":q(1.2e-5,"1/K")}),
        )
    };
    let end = |id: &str, node: &str| {
        let fields = json!({"node":node,"kind":"closed","element":"span","name":"Invented"});
        row("end", id, fields)
    };
    vec![
        place("c", 3., 1.),
        place("d", 3., 1.8),
        place("e", 3., 2.),
        member(
            "bend",
            "elbow",
            ["b", "c"],
            json!({"angle":q(90.,"deg"),"radius":q(1.,"m"),"flexibility_in_plane":q(2.,"1"),
            "flexibility_out_of_plane":q(3.,"1"),"local_y_x":q(0.,"1"),"local_y_y":q(1.,"1")}),
        ),
        row(
            "intensification",
            "factors",
            json!({"element":"elbow","place":"whole_bend","in_plane":q(2.,"1"),
            "out_of_plane":q(3.,"1")}),
        ),
        member("valve", "valve", ["c", "d"], body(0.8)),
        member("flange", "flange", ["d", "e"], body(0.2)),
        point("cool", -20., 200e9),
        point("warm", 300., 180e9),
        row("condition", "running", json!({"name":"Invented"})),
        row(
            "operating_values",
            "contents",
            json!({"condition":"running","element":"span","contents_density":q(800.,"kg/m^3")}),
        ),
        end("near", "a"),
        end("far", "b"),
        row(
            "pressure_region",
            "bore",
            json!({"members":["span"],"pressure":q(1e6,"Pa"),"pressure_basis":"gauge",
            "terminals":["near","far"]}),
        ),
        row(
            "distributed_load",
            "wind",
            json!({"element":"span","axes":"model","y":q(50.,"N/m")}),
        ),
        row(
            "temperature_load",
            "heat",
            json!({"elements":["span"],"interval":q(30.,"K")}),
        ),
    ]
}

fn invented() -> Value {
    let mut model: Value =
        serde_json::from_str(include_str!("fixtures/supplied-model.json")).unwrap();
    let records = model["records"].as_array_mut().unwrap();
    let case = records.iter_mut().find(|r| r["id"] == "tip-load").unwrap();
    case["fields"]["loads"] = field(json!(["pull", "wind", "heat"]));
    case["fields"]["pressure_regions"] = field(json!(["bore"]));
    case["fields"]["modulus_basis_temperature"] = field(q(20., "degC"));
    let metal = records.iter_mut().find(|r| r["id"] == "material").unwrap();
    metal["fields"]["expansion_coefficient"] = field(q(1.2e-5, "1/K"));
    records.extend(run());
    records.extend([
        row(
            "support",
            "hanger",
            json!({"node":"b","family":"variable_spring_hanger",
            "hanger_type":"variable_spring_hanger","installed_load":q(100.,"N"),"cold_load":q(110.,"N"),"hot_load":q(100.,"N"),"source_reference":"Invented","restraints":["UZ"],"travel":q(0.1,"m"),
            "spring_stiffness":q(1000.,"N/m"),"stiffness_axis":"UZ"}),
        ),
        row(
            "support_choice",
            "choice",
            json!({"case":"tip-load","support":"hanger",
            "behaviour":"as_designed","notes":"Invented"}),
        ),
        row(
            "combination",
            "sum",
            json!({"method":"algebraic","name":"Invented"}),
        ),
        row(
            "term",
            "term",
            json!({"combination":"sum","operand":"tip-load","factor":q(1.,"1")}),
        ),
        row(
            "envelope",
            "limits",
            json!({"operands":["tip-load"],"name":"Invented"}),
        ),
        row(
            "import_frame",
            "frame",
            json!({"source_up":"+Y","file":"invented.pcf"}),
        ),
        row("line", "line", json!({"elements":["span"],"name":"Line 1"})),
        row(
            "wind_profile",
            "hill",
            json!({"reference_density":q(1.2,"kg/m^3")}),
        ),
        row(
            "rule_pack_ref",
            "rules",
            json!({"name":"Invented","version":"1",
            "checksum":"b".repeat(64)}),
        ),
        row(
            "intended_finding",
            "finding",
            json!({"concerning":["b"],"finding":"Invented",
            "intended":true}),
        ),
        row(
            "spectrum",
            "spectrum",
            json!({"abscissa":"frequency","ordinate":"acceleration",
            "x_interpolation":"linear","y_interpolation":"linear","damping_ratio":q(0.02,"1")}),
        ),
        row(
            "spectrum_point",
            "peak",
            json!({"spectrum":"spectrum","frequency":q(2.,"Hz"),
            "acceleration":q(1.,"m/s^2")}),
        ),
    ]);
    model
}

fn with_change(model: &Value, id: &str, name: &str, value: &Value) -> Model {
    let mut model = model.clone();
    let target = if model["project"]["id"] == id {
        &mut model["project"]
    } else {
        let rows = model["records"].as_array_mut().unwrap();
        rows.iter_mut().find(|row| row["id"] == id).unwrap()
    };
    let old = target["fields"].get(name).cloned();
    target["fields"][name] = field(value.clone());
    assert_ne!(old.as_ref(), Some(&target["fields"][name]), "{id}.{name}");
    Model::open(&model.to_string()).unwrap()
}

fn solve(session: &Session<'_, ()>, revision: u64) -> Arc<swbpipe_app::SolveBytes> {
    let events = session.subscribe();
    let input = request(json!({"mode":"sparse_interactive"}), revision);
    let receipt = session.window("solve", &input.to_string()).unwrap();
    let job = receipt["job_id"].as_str().unwrap();
    loop {
        let event = wait_for_job(session, job, &events, Duration::from_secs(60));
        if event["event"] == "outcome" {
            assert_eq!(event["report"]["state"], "completed", "{event}");
            break;
        }
    }
    session.solved(job, revision).unwrap()
}

fn offer(
    project: &Project,
    state: &str,
    list: &Capabilities,
    model: &Model,
) -> Result<(), ProjectError> {
    let session = start(list, model.clone());
    let solved = solve(&session, 1);
    let kinds = Kinds::discover(&root().join("../crates/results/kinds"));
    let mut answer = None;
    solved
        .with_reader(Arc::new(kinds.unwrap()), |table| {
            // Why: A refused solve has messages and no rows. It would say nothing about a real solve.
            assert!(!table.is_empty(), "{}", solved.context());
            let solve = NewSolve {
                state,
                model,
                table,
                mode: "sparse_interactive",
                solver: Solver::Person,
                build: "trial",
                cases: vec![],
            };
            answer = Some(project.record_solve(solve, &Unmetered));
            Ok(())
        })
        .unwrap();
    answer.unwrap()
}

#[test]
fn saving_a_later_edit_keeps_the_workers_original_model_and_results() {
    let list = catalogue();
    let session = start(&list, properties());
    command(&session, None, "apply_changes", &construction()).unwrap();
    let (revision, original) = session.current();
    let solved = solve(&session, revision);
    apply(&session, None, change_force(-1000.), revision).unwrap();
    let (_, edited) = session.current();
    assert_ne!(original.state_id(), edited.state_id());
    let project = Project::new().unwrap();
    let kinds = Arc::new(Kinds::discover(&root().join("../crates/results/kinds")).unwrap());
    let query = Query {
        filter: Default::default(),
        sort: None,
        offset: 0,
        limit: 31,
        locate: None,
    };
    let (identity, expected) = solved
        .with_reader(kinds.clone(), |table| {
            let record = |model: &Model| {
                project.record_solved_state(
                    NewSolve {
                        state: &model.state_id(),
                        model,
                        table,
                        mode: "sparse_interactive",
                        solver: Solver::Person,
                        build: env!("CARGO_PKG_VERSION"),
                        cases: vec![],
                    },
                    &Unmetered,
                )
            };
            assert!(matches!(
                record(&edited),
                Err(ProjectError::Mismatch { .. })
            ));
            assert!(project.history(&Unmetered).unwrap().is_empty());
            record(&original).unwrap();
            let before = project.history(&Unmetered).unwrap();
            assert!(matches!(record(&original), Err(ProjectError::Fixed(_))));
            assert_eq!(project.history(&Unmetered).unwrap(), before);
            let page = table.page(&query)?;
            assert!(!page.rows.is_empty());
            Ok((page.identity.clone(), page.rows))
        })
        .unwrap();
    let mut token = [0; 16];
    getrandom::fill(&mut token).unwrap();
    let path = std::env::temp_dir().join(format!("{:x}.swbpipe", u128::from_ne_bytes(token)));
    project.save(&path, &edited, &Unmetered).unwrap();
    drop((project, session, solved));
    let moved = path.with_extension("moved.swbpipe");
    fs::rename(&path, &moved).unwrap();
    let opened = Project::open(&moved, &Unmetered).unwrap();
    assert_eq!(opened.model.stored(), edited.stored());
    let history = opened.project.history(&Unmetered).unwrap();
    assert_eq!(history.len(), 2);
    assert!(history[0].saves.is_empty());
    assert_eq!(history[0].solves[0].solve, identity.solve);
    assert_eq!(history[1].saves.len(), 1);
    assert!(history[1].solves.is_empty());
    let source = opened.project.model(&identity.state, &Unmetered).unwrap();
    assert_eq!(source.stored(), original.stored());
    let table = opened.project.table(&identity.solve).unwrap();
    table
        .read(
            kinds,
            history[0].solves[0].revision,
            Need::Rows(query.limit),
            &Unmetered,
            |held| {
                let actual = held.page(&query)?;
                assert_eq!(actual.identity, &identity);
                assert_eq!(actual.rows.len(), expected.len());
                for (found, given) in actual.rows.iter().zip(&expected) {
                    assert_eq!(found.ordinal, given.ordinal);
                    assert_eq!(found.row, given.row);
                    assert_eq!(
                        found.row.value.map(f64::to_bits),
                        given.row.value.map(f64::to_bits)
                    );
                }
                Ok(())
            },
        )
        .unwrap();
    drop((table, opened));
    fs::remove_file(moved).unwrap();
}

#[test]
fn a_solve_of_a_changed_model_is_refused_for_each_kind_the_solver_admits() {
    let list = catalogue();
    let source = invented();
    let model = Model::open(&source.to_string()).unwrap();
    model.straight_static_input().unwrap();
    let project = Project::new().unwrap();
    let state = project.record_state(&model, &Unmetered).unwrap();
    let before = project.history(&Unmetered).unwrap();
    let mut solved = BTreeSet::new();
    for (kind, id, name, value) in changes() {
        let other = with_change(&source, id, name, &value);
        assert_eq!(other.get(id).unwrap().kind, kind);
        match offer(&project, &state, &list, &other) {
            Err(ProjectError::Mismatch {
                solved,
                state: named,
            }) => {
                assert_eq!((solved, named), (other.state_id(), state.clone()));
            }
            answer => panic!("{kind}.{name} gave {answer:?}"),
        }
        assert_eq!(
            project.history(&Unmetered).unwrap(),
            before,
            "{kind}.{name}"
        );
        solved.insert(kind);
    }
    offer(&project, &state, &list, &model).unwrap();
    assert_eq!(project.history(&Unmetered).unwrap()[0].solves.len(), 1);

    // Why: A kind the solver starts to admit must move to the list above.
    let mut supplied = Vec::new();
    let loads = &MODEL.types[&MODEL.records["case"].fields["loads"]].of;
    for kind in MODEL
        .records
        .keys()
        .filter(|kind| !solved.contains(kind.as_str()))
    {
        let mut wider = source.clone();
        let records = wider["records"].as_array_mut().unwrap();
        // Why: A member without these is refused for want of them, whatever its kind.
        let has = |name: &str| MODEL.records[kind].fields.contains_key(name);
        let mut fields = json!({});
        for name in ["material", "section"].into_iter().filter(|n| has(n)) {
            fields[name] = json!(name);
        }
        records.push(row(kind, "extra", fields));
        let wider = Model::open(&wider.to_string()).unwrap_or_else(|e| panic!("{kind} {e:?}"));
        let refusal = wider.straight_static_input().unwrap_err();
        if loads.contains(kind) {
            let load = kind.replace('_', " ");
            let named = format!("This model cannot be solved while it holds {load} extra. ");
            assert!(refusal.starts_with(&named), "{refusal}");
        } else {
            let unmapped = format!("{kind}[extra] requires a separate solver mapping");
            assert_eq!(refusal, unmapped);
        }
        supplied.push(kind.as_str());
    }
    println!("Real solves for {} kinds {solved:?}", solved.len());
    println!("Supplied results for {} kinds {supplied:?}", supplied.len());
    assert_eq!(solved.len() + supplied.len(), MODEL.records.len());
}
