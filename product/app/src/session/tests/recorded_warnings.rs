//! A recorded warning follows the original model, including after a different state opens.
use super::*;
use swbpipe_results::reader::{Basis, Builder};

const READ: &str = "read_project_warnings";
const KINK: &str = "CURVED_BEND_TANGENT_DISCONTINUITY";

struct Answer(Vec<u8>);

impl WorkerLauncher for Answer {
    fn command(&self) -> std::io::Result<Command> {
        let mut command = Reply.command()?;
        command.arg("valid").arg(json!(self.0).to_string());
        Ok(command)
    }
}

fn supplied(list: &Capabilities, rows: usize, kink: bool) -> Answer {
    let mut messages = vec![
        json!({"code":"LOAD_CATEGORY_PREVIEW_MAPPED","severity":"warning",
            "affected_refs":["pull","case"],"message":"Load category mapped."}),
        json!({"code":"NOTE","severity":"info","message":"Information only."}),
    ];
    if kink {
        messages.push(
            json!({"code":KINK,"severity":"warning","message":"The bend meets a pipe at an angle.",
            "affected_refs":["elbow","pipe","tip"]}),
        );
        messages.push(
            json!({"code":"OTHER","severity":"warning","message":"Separate warning.",
            "affected_refs":["later"]}),
        );
    }
    if rows > 0 {
        messages.push(
            json!({"code":"LINKED","severity":"warning","message":"Last result.",
            "affected_refs":["last"]}),
        );
    }
    let context = json!({"model_ref":"cantilever","diagnostics":messages,"status":{
        "mechanics":if rows > 0 {"MECHANICS_SOLVED"} else {"MODEL_INCOMPLETE"},
        "rule_check":"RULE_INPUTS_INCOMPLETE","professional_acceptance":"NOT_PROVIDED"}});
    let mut builder = Builder::with_context(rows, usize::MAX, context.to_string()).unwrap();
    for i in 0..rows {
        let mut row = list
            .kinds
            .get("global_nodal_displacement_y")
            .unwrap()
            .example
            .clone();
        row.id = if i + 1 == rows {
            "last".into()
        } else {
            format!("row-{i}")
        };
        row.basis_ref = Some(Basis::new("load_case", "case"));
        row.entity_ref = "tip".into();
        builder.push(row).unwrap();
    }
    Answer(builder.finish().unwrap())
}

#[test]
fn recorded_warnings_are_separate_from_cases_after_edit_save_and_reopen() {
    let list = Capabilities::installed().unwrap();
    for (rows, kink) in [(0, true), (12, true), (12, false)] {
        let worker = supplied(&list, rows, kink);
        let session = build(
            &list,
            SolveJobRegistry::native()
                .unwrap()
                .process(Arc::new(worker)),
        );
        let events = session.subscribe();
        let job = solve(&session);
        assert_eq!(outcome(&session, &events, &job)["state"], "completed");
        let id = json!({"solve":job,"revision":2,"state":session.current().1.state_id()});
        let codes = if kink {
            json!([KINK, "OTHER"])
        } else {
            json!([])
        };
        assert_eq!(
            session.window(READ, &packet(id.clone())).unwrap()["warnings_of_no_case"],
            codes
        );
        let history = session
            .window("read_project_history", &packet(json!({})))
            .unwrap();
        let recorded = &history["states"][0]["solves"][0];
        assert_eq!(recorded["rows"], rows);
        let end = &recorded["cases"][0]["result"];
        if rows == 0 {
            assert_eq!(end["end"], "not_solved");
        } else {
            assert_eq!(
                end["warnings"],
                json!(["LINKED", "LOAD_CATEGORY_PREVIEW_MAPPED"])
            );
        }
        let add = example::step(
            &list.operations.operation("create_load_case").unwrap().name,
            "later",
            json!({"category":"Different case","loads":[],"pressure_regions":[]}),
        );
        session
            .window("apply_changes", &packet(json!({"changes":[add]})))
            .unwrap();
        assert_ne!(session.current().1.state_id(), id["state"]);
        let path = std::env::temp_dir().join(format!(
            "recorded-warnings-{}-{rows}-{kink}.swbpipe",
            std::process::id()
        ));
        let choose = |_: crate::services::Prompt| Ok(Some(path.clone()));
        session
            .window_with_dialog("save_project", &request(json!({}), 3).to_string(), &choose)
            .unwrap();
        drop(session);
        let pool = MemoryPool::new(ScriptedHost::normal());
        let fresh = build(&list, SolveJobRegistry::new(pool.clone()).unwrap());
        fresh
            .window_with_dialog("open_project", &packet(json!({})), &choose)
            .unwrap();
        let actor = fresh.begin("review", "R").unwrap();
        assert!(actor.reads_project(READ));
        assert!(actor.reads_project("read_project_page"));
        assert!(!actor.reads_project("read_result_page"));
        assert!(!actor.reads_project("open_project"));
        let before = fresh.current().1.stored().to_owned();
        let read = |args: Value, revision| request(args, revision).to_string();
        let valid = read(id.clone(), 3);
        let expected =
            json!({"identity":id,"current":false,"project_revision":3,"warnings_of_no_case":codes});
        assert_eq!(fresh.window(READ, &valid).unwrap(), expected);
        assert_eq!(actor.call(READ, &valid).unwrap(), expected);
        assert!(fresh.window(READ, &packet(id.clone())).is_err());
        for (key, value) in [
            ("state", json!(fresh.current().1.state_id())),
            ("revision", json!(3)),
            ("solve", json!("absent")),
        ] {
            let mut wrong = id.clone();
            wrong[key] = value;
            let invalid = read(wrong, 3);
            assert!(fresh.window(READ, &invalid).is_err());
            assert!(actor.call(READ, &invalid).is_err());
        }
        let used = pool.reserved_total();
        let settings = pool.settings();
        let project = fresh.state().project().unwrap();
        let jobs = &fresh.0.jobs;
        let input = admit_raw(jobs, valid.as_bytes()).unwrap().bytes();
        let selection = project
            .table(&job)
            .unwrap()
            .price(&swbpipe_project_store::Need::Warnings)
            .unwrap();
        let model = project
            .with_model(id["state"].as_str().unwrap(), jobs, |_| {
                pool.reserved_total() - used
            })
            .unwrap();
        let combined = used + input + selection + model;
        // Why: A single oversized request is refused before checking concurrent leases.
        pool.configure(settings.0, 3 << 20, false).unwrap();
        let limited = fresh.window(READ, &valid).unwrap_err();
        assert!(limited.contains("IngressExceedsBudget"), "{limited}");
        assert_eq!(pool.reserved_total(), used);
        // Why: Admitting the input, lookup and model still leaves the list of case names to reserve.
        pool.configure(combined, combined, false).unwrap();
        let exhausted = fresh.window(READ, &valid).unwrap_err();
        assert!(
            exhausted.contains("recorded case names") && exhausted.contains("PoolExhausted"),
            "{exhausted}"
        );
        assert_eq!(pool.reserved_total(), used);
        pool.configure(settings.0, settings.1, false).unwrap();
        assert_eq!(fresh.window(READ, &valid).unwrap(), expected);
        assert_eq!(pool.reserved_total(), used);
        assert_eq!(fresh.current().1.stored(), before);
        assert!(fresh.unsaved().is_empty());
        drop(actor);
        drop(fresh);
        std::fs::remove_file(path).unwrap();
    }
}
