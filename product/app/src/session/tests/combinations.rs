//! A withheld combination keeps the solver's own reason through a saved and reopened project.
use super::*;
use swbpipe_case_solving::{
    Diagnostic, MechanicsEnvelope, PreviewSolverMode, run_linear_static_preview_value_with_mode,
};

struct Solved(Vec<u8>);
impl WorkerLauncher for Solved {
    fn command(&self) -> std::io::Result<Command> {
        let mut command = Reply.command()?;
        command.arg("valid").arg(json!(self.0).to_string());
        Ok(command)
    }
}

fn combination(id: &str) -> Value {
    let (basis, [first, second], declared) = match id {
        "solved" => ("result_state_subtraction", ["case", "other"], false),
        "difference" => ("result_state_subtraction", ["case", "other"], true),
        "after difference" => ("result_state_subtraction", ["case", "difference"], false),
        "sum" => ("mechanics", ["case", "other"], false),
        // Why: This one still publishes its first operand's modulus basis record.
        "after sum" => ("result_state_subtraction", ["case", "sum"], false),
        _ => unreachable!(),
    };
    let mut row = json!({"id":id,"basis":basis,"terms":[],"provenance":"invented"});
    if basis == "mechanics" {
        row["terms"] =
            json!([{"load_case":first,"factor":1.0},{"load_case":second,"factor":1.0}]);
    } else {
        row["minuend_id"] = json!(first);
        row["subtrahend_id"] = json!(second);
    }
    if declared {
        row["difference_basis"] = json!("operating_minus_sustained");
    }
    row
}

fn model(names: &[&str]) -> Model {
    let list = Capabilities::installed().unwrap();
    let seed = build(&list, SolveJobRegistry::native().unwrap());
    let mut model = seed.current().1.records().clone();
    let mut other = model.records.iter().find(|r| r.kind == "case").unwrap().clone();
    let source = json!(other.source);
    other.id = "other".into();
    model.records.push(other);
    for id in names {
        let method = json!({"entered":{"value":"algebraic","source":source}});
        let row = json!({"kind":"combination","id":id,"source":source,"fields":{"method":method}});
        model.records.push(serde_json::from_value(row).unwrap());
    }
    Model::from_records(model).unwrap()
}

// Why: The editor does not yet send its combinations, so the solver answers the same model with them added.
fn answer(model: &Model, names: &[&str]) -> MechanicsEnvelope {
    let mut input = model.straight_static_input().unwrap();
    input["model"]["combinations"] = names.iter().map(|id| combination(id)).collect();
    if names.contains(&"sum") {
        let rest = json!({"id":"rest","node":"tip","family":"nonlinear","restraints":[],"provenance":"invented",
            "nonlinear":{"behavior":"one_way","dof":"UZ","initial_state":"active","active_when":"positive_reaction"}});
        input["model"]["supports"].as_array_mut().unwrap().push(rest);
    }
    let answer =
        run_linear_static_preview_value_with_mode(input, PreviewSolverMode::SparseInteractive);
    let answer = answer.unwrap();
    assert_eq!(answer.status.mechanics, "MECHANICS_SOLVED", "{:?}", json!(answer.diagnostics));
    answer
}

/// Record through the native session, close it, and read the ends from the reopened file.
fn reopened(model: &Model, answer: MechanicsEnvelope) -> BTreeMap<String, Value> {
    let list = Capabilities::installed().unwrap();
    let frame = crate::publication::encode(answer, usize::MAX).unwrap();
    let open = |model: Model, jobs| {
        Session::open(&list, model, (), Sources::default(), jobs, Bindings::new()).unwrap()
    };
    let native = || SolveJobRegistry::native().unwrap();
    let session = open(model.clone(), native().process(Arc::new(Solved(frame))));
    let events = session.subscribe();
    let first = |args: Value| request(args, 1).to_string();
    let job = session.window("solve", &first(json!({"mode":MODE}))).unwrap();
    let id = job["job_id"].as_str().unwrap();
    let event = || wait_for_job(&session, id, &events, Duration::from_secs(20));
    assert_eq!(event()["event"], "progress");
    let end = event();
    assert_eq!(end["report"]["state"], "completed", "{end}");
    let mut nonce = [0; 8];
    getrandom::fill(&mut nonce).unwrap();
    let name = format!("swbpipe-withheld-{:016x}.swbpipe", u64::from_be_bytes(nonce));
    let path = std::env::temp_dir().join(name);
    let choose = |_: crate::services::Prompt| Ok(Some(path.clone()));
    session.window_with_dialog("save_project", &first(json!({})), &choose).unwrap();
    session.disconnect();
    drop(session);

    let fresh = open(blank(), native());
    fresh.window_with_dialog("open_project", &first(json!({})), &choose).unwrap();
    std::fs::remove_file(&path).unwrap();
    let query = request(json!({}), fresh.current().0).to_string();
    let history = fresh.window("read_project_history", &query).unwrap();
    let solve = &history["states"][0]["solves"][0];
    assert_eq!(solve["solve"], id);
    solve["cases"]
        .as_array()
        .unwrap()
        .iter()
        .map(|case| (case["id"].as_str().unwrap().to_owned(), case["result"].clone()))
        .collect()
}

#[test]
fn every_withheld_combination_keeps_its_reason_and_places_beside_the_solved_ones() {
    let kinds = [
        ("difference", "LOAD_COMBINATION_DECLARED_DIFFERENCE_WITHHELD", vec!["difference"]),
        ("after difference", "LOAD_COMBINATION_OPERAND_WITHHELD", vec!["after difference", "difference"]),
        ("sum", "NONLINEAR_COMBINATION_REQUIRES_SOLVE", vec!["sum"]),
        ("after sum", "LOAD_COMBINATION_OPERAND_WITHHELD", vec!["after sum", "sum"]),
    ];
    for group in [&kinds[..1], &kinds[..2], &kinds[2..3], &kinds[2..], &kinds[..]] {
        let mut names: Vec<_> = group.iter().map(|kind| kind.0).collect();
        names.push("solved");
        let model = model(&names);
        let answer = answer(&model, &names);
        let sent: Vec<Diagnostic> = answer.diagnostics.clone();
        let ends = reopened(&model, answer);
        assert_eq!(ends.len(), names.len() + 2);
        for id in ["case", "other", "solved"] {
            assert!(ends[id]["end"].as_str().unwrap().starts_with("solved"), "{id} {}", ends[id]);
        }
        for (id, code, places) in group {
            let mut messages = sent.iter().filter(|d| d.code == *code && d.affected_refs == *places);
            let message = &messages.next().unwrap().message;
            assert!(messages.next().is_none());
            let expected = json!({"end":"not_solved","reason":message,"places":places});
            assert_eq!(ends[*id], expected, "{names:?}");
        }
    }
}

#[test]
fn a_combination_with_no_results_and_no_message_says_that_no_reason_was_given() {
    let names = ["difference", "solved"];
    let model = model(&names);
    let mut answer = answer(&model, &names);
    answer.diagnostics.retain(|d| d.code != "LOAD_COMBINATION_DECLARED_DIFFERENCE_WITHHELD");
    let ends = reopened(&model, answer);
    assert_eq!(
        ends["difference"],
        json!({"end":"not_solved","places":["difference"],
            "reason":"The solve gave neither results nor a reason for this combination."})
    );
    assert!(ends["solved"]["end"].as_str().unwrap().starts_with("solved"));
}
