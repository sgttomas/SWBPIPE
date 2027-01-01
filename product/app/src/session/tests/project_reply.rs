//! Measure the actual project history and its response while unrelated work owns part of the pool.
use super::*;
use swbpipe_project_store::Annotation;
use swbpipe_solve_process::{allocation_envelope, counting::measure};

const READ: &str = "read_project_history";

#[test]
fn project_history_retains_its_grant_through_the_encoded_reply() {
    let list = Capabilities::installed().unwrap();
    let pool = MemoryPool::new(ScriptedHost::normal());
    let jobs = SolveJobRegistry::new(pool.clone()).unwrap();
    let session = build(&list, jobs.clone());
    let model = session.current().1;
    let project = session.state().project().unwrap();
    let state = project.record_state(&model, &jobs).unwrap();
    let label = Annotation {
        name: "Assembly の".into(),
        tags: vec![String::new(); 65_537],
        notes: "line\n\"\\\t".repeat(8192),
    };
    project.label_state(&state, &label, &jobs).unwrap();
    let other = pool.acquire_interactive(8 << 20).unwrap();
    let before = pool.reserved_total();
    let raw = packet(json!({}));
    let ingress = admit_raw(&jobs, raw.as_bytes()).unwrap().bytes();
    let expected = json!({"revision":2,"states":project.history(&jobs).unwrap()});
    let source = project
        .with_history(&jobs, |states| {
            assert_eq!(states[0].label, label);
            pool.reserved_total() - before
        })
        .unwrap();
    let read = || session.window_with_reply(READ, &raw, &|_| unreachable!(), &mut None);
    let (answer, measured) = measure(read);
    let answer = answer.unwrap();
    let held = pool.reserved_total() - before;
    assert_eq!(answer.value(), &expected);
    assert!(measured.live_requested > 2_000_000);
    assert!(measured.live_priced as u64 <= held);
    assert!(measured.peak_priced <= held + source);
    let encoded = expected.to_string();
    let buffer = allocation_envelope(encoded.len() as u64).unwrap();
    let (sent, measured) = measure(|| answer.into_text(|_| 0));
    let (text, reservation) = sent.unwrap();
    assert_eq!(text, encoded);
    assert_eq!(text.capacity(), text.len());
    assert!(measured.peak_priced <= buffer);
    assert_eq!(pool.reserved_total(), before + buffer);
    drop((text, reservation));
    assert_eq!(pool.reserved_total(), before);

    let limit = |room| pool.configure(before + room, before + room, false).unwrap();
    for room in [0, ingress + source - 1, held + source - 1] {
        limit(room);
        let (result, measured) = measure(read);
        let reason = result.err().expect("a short grant");
        if room == held + source - 1 {
            assert!(reason.contains("project reply"), "{reason}");
        } else {
            assert!(measured.peak_requested < 512 * 1024);
        }
        assert_eq!(pool.reserved_total(), before);
    }
    for room in [buffer - 1, buffer] {
        limit(held + source);
        let reply = read().unwrap();
        limit(held + room);
        crate::memory_pool::ledger_probe::LIVE_AT_DROP.set(None);
        let (result, measured) = measure(|| reply.into_text(|_| 0));
        if room == buffer {
            let (text, reservation) = result.unwrap();
            assert_eq!(text, encoded);
            assert_eq!(pool.reserved_total(), before + buffer);
            drop((text, reservation));
        } else {
            assert!(result.unwrap_err().contains("project reply"));
            assert!(measured.peak_requested < 4096);
            // Why: The refused reply was already live when measurement began. Its storage must go before its lease.
            let at_drop = crate::memory_pool::ledger_probe::LIVE_AT_DROP
                .take()
                .unwrap();
            assert!(
                at_drop < -2_000_000,
                "still held the reply at release ({at_drop})"
            );
        }
        assert_eq!(pool.reserved_total(), before);
    }
    limit(held + source);
    assert_eq!(session.window(READ, &raw).unwrap(), expected);
    let actor = session.begin("history", "R").unwrap();
    assert_eq!(actor.call(READ, &raw).unwrap(), expected);
    let reply = actor.call_with_reply(READ, &raw).unwrap();
    assert_eq!(pool.reserved_total(), before + held);
    let (text, reservation) = reply.into_text(|_| 65_536).unwrap();
    assert_eq!(text, encoded);
    assert_eq!(pool.reserved_total(), before + buffer + 65_536);
    drop((text, reservation));
    actor.end("done").unwrap();
    assert!(actor.call_with_reply(READ, &raw).is_err());
    assert!(
        session
            .window(READ, &request(json!({}), 1).to_string())
            .is_err()
    );
    assert_eq!(pool.reserved_total(), before);
    drop((actor, other, project, session));
    assert_eq!(pool.reserved_total(), 0);
}

#[test]
fn recorded_pages_and_warnings_keep_their_identity_and_charge_until_handover() {
    use swbpipe_case_solving::{Diagnostic, PreviewSolverMode, solve_straight_model};
    use swbpipe_project_store::{NewSolve, Solver};
    use swbpipe_results::reader::{DisplayUnits, Held as Table, Identity, Query};

    let list = Capabilities::installed().unwrap();
    let pool = MemoryPool::new(ScriptedHost::normal());
    let jobs = SolveJobRegistry::new(pool.clone()).unwrap();
    let session = build(&list, jobs.clone());
    let (revision, model) = session.current();
    let project = session.state().project().unwrap();
    let state = model.state_id();
    let mut result = solve_straight_model(&model, PreviewSolverMode::SparseInteractive).unwrap();
    let code = "unassigned".repeat(8192);
    result.diagnostics.push(Diagnostic {
        id: "trial".into(),
        severity: "warning".into(),
        code: code.clone(),
        message: "No case".into(),
        source: None,
        affected_refs: Vec::new(),
    });
    let frame =
        crate::publication::receive(crate::publication::encode(result, usize::MAX).unwrap())
            .unwrap();
    let identity = Identity {
        state: state.clone(),
        revision,
        solve: "recorded".into(),
    };
    let table = Table::new(identity.clone(), frame, list.kinds.clone()).unwrap();
    project
        .record_solved_state(
            NewSolve {
                state: &state,
                model: &model,
                table: &table,
                mode: MODE,
                solver: Solver::Person,
                build: "trial",
                cases: vec![],
            },
            &jobs,
        )
        .unwrap();
    let actor = session.begin("inspect", "R").unwrap();
    let other = pool.acquire_interactive(1 << 20).unwrap();
    let before = pool.reserved_total();
    let query: Query = serde_json::from_value(json!({"offset":0,"limit":100})).unwrap();
    for (name, units) in [
        ("read_project_page", None),
        ("read_project_page", Some(DisplayUnits::Stored)),
        ("read_project_warnings", None),
    ] {
        let mut args = json!(identity);
        if name == "read_project_page" {
            args["query"] = json!({"offset":0,"limit":100});
            if let Some(units) = units {
                args["query"]["units"] = json!(units);
            }
        }
        let raw = packet(args);
        let expected = session.window(name, &raw).unwrap();
        assert_eq!(expected["current"], false);
        assert_eq!(expected["identity"], json!(identity));
        assert_eq!(expected["project_revision"], revision);
        if name == "read_project_warnings" {
            assert!(
                expected["warnings_of_no_case"]
                    .as_array()
                    .unwrap()
                    .contains(&json!(code))
            );
        } else if let Some(units) = units {
            assert_eq!(
                expected["rows"],
                json!(table.table(&query, units).unwrap().rows)
            );
            assert!(expected["places"]["tip"]["shown_metres"].is_array());
        } else {
            assert_eq!(expected["rows"], json!(table.page(&query).unwrap().rows));
        }
        let (reply, measured) = measure(|| actor.call_with_reply(name, &raw).unwrap());
        let held = pool.reserved_total() - before;
        assert!(measured.live_requested > 64 * 1024);
        assert!(measured.live_priced as u64 <= held);
        assert_eq!(reply.value(), &expected);
        let (text, reservation) = reply.into_text(|_| 0).unwrap();
        assert_eq!(text, expected.to_string());
        assert_eq!(
            pool.reserved_total() - before,
            allocation_envelope(text.len() as u64).unwrap()
        );
        drop((text, reservation));
        assert_eq!(pool.reserved_total(), before);
    }
    drop((other, actor, project, session));
    assert_eq!(pool.reserved_total(), 0);
}

#[test]
fn a_large_page_and_warning_refuse_before_building_or_encoding_an_unfunded_reply() {
    use swbpipe_project_store::{Need, NewSolve, Solver};
    use swbpipe_results::reader::{
        Basis, Builder, DisplayUnits, Frame, Held as Table, Identity, Query,
    };

    let list = Capabilities::installed().unwrap();
    let pool = MemoryPool::new(ScriptedHost::normal());
    let jobs = SolveJobRegistry::new(pool.clone()).unwrap();
    let session = Session::open(
        &list,
        properties(),
        (),
        Sources::default(),
        jobs.clone(),
        Bindings::new(),
    )
    .unwrap();
    let edits = construction().to_string().replace("\"tip\"", "\"'-tip\"");
    session.window("apply_changes", &edits).unwrap();
    let (revision, model) = session.current();
    let project = session.state().project().unwrap();
    let identity = Identity {
        state: model.state_id(),
        revision,
        solve: "large".into(),
    };
    let code = "W".repeat(4 << 20);
    let context = json!({"model_ref":"cantilever", "status":{"mechanics":"MECHANICS_SOLVED"},
        "diagnostics":[{"severity":"warning","code":code,"message":"No case"}]});
    let mut builder = Builder::with_context(1000, usize::MAX, context.to_string()).unwrap();
    let mut row = list
        .kinds
        .get("global_nodal_displacement_y")
        .unwrap()
        .example
        .clone();
    row.entity_ref = "'-tip".into();
    row.basis_ref = Some(Basis::new("load_case", "case"));
    for index in 0..1000 {
        row.id = format!("{index}-{}", "x".repeat(2048));
        builder.push(row.clone()).unwrap();
    }
    let frame = Frame::open(builder.finish().unwrap()).unwrap();
    let table = Table::new(identity.clone(), frame, list.kinds.clone()).unwrap();
    project
        .record_solved_state(
            NewSolve {
                state: &identity.state,
                model: &model,
                table: &table,
                mode: MODE,
                solver: Solver::Person,
                build: "trial",
                cases: vec![],
            },
            &jobs,
        )
        .unwrap();
    let stored = project.table("large").unwrap();
    let actor = session.begin("inspect", "R").unwrap();
    let other = pool.acquire_interactive(1 << 20).unwrap();
    let before = pool.reserved_total();
    let limit = |room| pool.configure(before + room, before + room, false).unwrap();
    for name in ["read_project_page", "read_project_warnings"] {
        let mut args = json!(identity);
        let page = name == "read_project_page";
        let query = json!({"offset":0,"limit":1000,"filter":{"entities":["'-tip"]}});
        if page {
            args["query"] = query.clone();
            args["query"]["units"] = json!(DisplayUnits::Si);
        }
        let raw = packet(args);
        let ingress = admit_raw(&jobs, raw.as_bytes()).unwrap().bytes();
        let source = if page {
            stored
                .read_with_model(
                    list.kinds.clone(),
                    revision,
                    Need::Search(1000),
                    &jobs,
                    |_, _| Ok(pool.reserved_total() - before),
                )
                .unwrap()
        } else {
            stored.price(&Need::Warnings).unwrap()
        };
        let read = || actor.call_with_reply(name, &raw);
        let (reply, measured) = measure(|| read().unwrap());
        let held = pool.reserved_total() - before;
        assert!(held - ingress > 4 << 20);
        assert!(measured.peak_priced <= source + held);
        assert!(measured.live_priced as u64 <= held);
        let expected = reply.value();
        assert_eq!(expected["identity"], json!(identity));
        if page {
            let query: Query = serde_json::from_value(query).unwrap();
            assert_eq!(
                expected["rows"],
                json!(table.table(&query, DisplayUnits::Si).unwrap().rows)
            );
            assert_eq!(expected["names"]["'-tip"]["kind"], "node");
            assert!(expected["places"]["'-tip"]["shown_metres"].is_array());
        } else {
            assert_eq!(expected["warnings_of_no_case"], json!([code]));
        }
        let encoded = expected.to_string();
        let buffer = allocation_envelope(encoded.len() as u64).unwrap();
        // Why: The first caller still owns its answer when a second caller asks for the same page.
        limit(held + source + held - 1);
        let reason = session.window(name, &raw).unwrap_err();
        assert!(reason.contains("project reply"), "{reason}");
        assert_eq!(pool.reserved_total(), before + held);
        limit(held + buffer - 1);
        let (refused, measured) = measure(|| reply.into_text(|_| 0));
        assert!(refused.unwrap_err().contains("project reply"));
        assert!(measured.peak_requested < 4096);
        assert_eq!(pool.reserved_total(), before);
        limit(source + held);
        let reply = read().unwrap();
        limit(held + buffer);
        let (sent, measured) = measure(|| reply.into_text(|_| 0));
        let (text, grant) = sent.unwrap();
        assert_eq!(text, encoded);
        assert!(measured.peak_priced <= buffer);
        assert_eq!(pool.reserved_total(), before + buffer);
        drop((text, grant));
        assert_eq!(pool.reserved_total(), before);
        limit(1 << 30);
    }
    drop((other, actor, stored, project, session));
    assert_eq!(pool.reserved_total(), 0);
}
