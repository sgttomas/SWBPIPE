//! A real solve is recorded only against the state it solved, for every kind the solver admits.
pub mod support;
use std::{collections::BTreeSet, time::Duration};
use support::*;
use swbpipe_model_records::model::definition::MODEL;
use swbpipe_project_store::{Lease, Memory, NewSolve, Project, ProjectError, Solver};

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
        ("node", "b", "x", q(2.5, "m")),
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

fn invented() -> Value {
    let mut model: Value =
        serde_json::from_str(include_str!("fixtures/supplied-model.json")).unwrap();
    model["records"].as_array_mut().unwrap().extend([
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

fn offer(
    project: &Project,
    state: &str,
    list: &Capabilities,
    model: &Model,
) -> Result<(), ProjectError> {
    let session = start(list, model.clone());
    let events = session.subscribe();
    let input = request(json!({"mode":"sparse_interactive"}), 1);
    let receipt = session.window("solve", &input.to_string()).unwrap();
    let job = receipt["job_id"].as_str().unwrap();
    loop {
        let event = wait_for_job(&session, job, &events, Duration::from_secs(60));
        if event["event"] == "outcome" {
            assert_eq!(event["report"]["state"], "completed", "{event}");
            break;
        }
    }
    let solved = session.solved(job, 1).unwrap();
    let kinds = swbpipe_results::reader::Kinds::discover(&root().join("../crates/results/kinds"));
    let mut answer = None;
    solved
        .with_reader(Arc::new(kinds.unwrap()), |table| {
            // Why: A refused solve has messages and no rows. It would say nothing about a real solve.
            assert!(!table.is_empty(), "{}", solved.context());
            let solve = NewSolve {
                state,
                model,
                table,
                context: solved.context(),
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
    for kind in MODEL
        .records
        .keys()
        .filter(|kind| !solved.contains(kind.as_str()))
    {
        let mut wider = source.clone();
        let records = wider["records"].as_array_mut().unwrap();
        records.push(row(kind, "extra", json!({})));
        let wider = Model::open(&wider.to_string()).unwrap_or_else(|e| panic!("{kind} {e:?}"));
        let refusal = wider.straight_static_input().unwrap_err();
        assert!(refusal.contains(kind.as_str()), "{kind} {refusal}");
        supplied.push(kind.as_str());
    }
    println!("Real solves for {} kinds {solved:?}", solved.len());
    println!("Supplied results for {} kinds {supplied:?}", supplied.len());
    assert_eq!(solved.len() + supplied.len(), MODEL.records.len());
}
