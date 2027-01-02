//! A chooser can prepare the window's exact response before the file act.
use super::*;
use crate::services::{Dialog, Implementation, Prompt, Registration};
use std::sync::atomic::{AtomicUsize, Ordering};
use swbpipe_solve_process::counting::measure;

const NAME: &str = "save_result_table";
const RAW: &str = r#"{"id":"save","request":"R","expected":{"model":1},"arguments":{"solve":"one","revision":1,"selection":1}}"#;

fn receipt(durability: &str) -> Value {
    json!({"file_name":"Table Δ.csv","durability":durability,"outcome":"saved"})
}

fn trial() -> Capabilities {
    // Why: Counting the effect exposes any premature save while the real chooser handles the request.
    static TRIAL: Registration = Registration {
        module: "test::save_result_table",
        implementation: Implementation::ChooseSave(
            Dialog {
                title: "Save results",
                file: "table.csv",
                filter: "CSV",
                extension: "csv",
                unavailable: "Choose from the window",
            },
            |context, _| {
                let effects = context.state.get::<Arc<AtomicUsize>>().clone();
                Ok(Box::new(move |choose, memory| {
                    let Some(_) = choose()? else {
                        return Ok(Value::Null.into());
                    };
                    let synced = crate::Reply::file(memory, &receipt("synced"))?;
                    let uncertain = crate::Reply::file(memory, &receipt("uncertain"))?;
                    Ok(match effects.fetch_add(1, Ordering::SeqCst) {
                        0 => synced,
                        _ => uncertain,
                    })
                }))
            },
        ),
        integers: &[],
    };

    let mut list = Capabilities::installed().unwrap();
    assert!(list.implementations.insert(NAME, &TRIAL).is_some());
    list
}

#[test]
fn both_receipts_fit_before_the_effect_and_only_the_chosen_wire_survives() {
    let list = trial();
    let pool = MemoryPool::new(ScriptedHost::normal());
    let jobs = SolveJobRegistry::new(pool.clone()).unwrap();
    let session = Session::open(
        &list,
        blank(),
        crate::WorkingPack::default(),
        Default::default(),
        jobs.clone(),
        Bindings::new(),
    )
    .unwrap();
    let effects = session.state().services.get::<Arc<AtomicUsize>>().clone();
    let pick = |prompt| {
        assert!(matches!(prompt, Prompt::Save(_)));
        assert!(session.0.open.try_lock().is_ok());
        assert!(session.claim_picker().is_err());
        Ok(Some("Table Δ.csv".into()))
    };
    let save = || session.window_with_reply(NAME, RAW, &pick);
    let cancelled = session
        .window_with_reply(NAME, RAW, &|_| Ok(None))
        .unwrap();
    assert!(!cancelled.reserved());
    assert!(cancelled.value().is_null());
    let ingress = admit_raw(&jobs, RAW.as_bytes()).unwrap().bytes();
    let (a, b) = crate::reply::price(&receipt("synced")).unwrap();
    let (c, d) = crate::reply::price(&receipt("uncertain")).unwrap();
    let total = ingress + a + b + c + d;
    for budget in [ingress + a, ingress + a + b, total - d, total] {
        pool.configure(budget - 1, budget - 1, false).unwrap();
        assert!(save().err().unwrap().contains("project reply"));
        assert_eq!(effects.load(Ordering::SeqCst), 0);
        assert_eq!(pool.reserved_total(), 0);
    }
    for (index, (outcome, tree, wire)) in [("synced", a, b), ("uncertain", c, d)]
        .into_iter()
        .enumerate()
    {
        pool.configure(total, total, false).unwrap();
        let reply = save().unwrap();
        assert_eq!(effects.load(Ordering::SeqCst), index + 1);
        assert!(reply.reserved());
        assert_eq!(reply.value(), &receipt(outcome));
        assert_eq!(pool.reserved_total(), tree + wire);
        pool.configure(0, 0, false).unwrap();
        let (sent, allocations) = measure(|| reply.into_text(|_| 0));
        let (text, held) = sent.unwrap();
        assert_eq!(allocations.peak_requested, 0);
        assert_eq!(text, receipt(outcome).to_string());
        assert_eq!(pool.reserved_total(), wire);
        drop((text, held));
        assert_eq!(pool.reserved_total(), 0);
    }
    pool.configure(total, total, false).unwrap();
    let extra = crate::Reply::file(&crate::MemoryGrant::new(&pool), &receipt("synced")).unwrap();
    assert!(extra.into_text(|_| 1).is_err());
    assert_eq!(pool.reserved_total(), 0);
}

#[test]
fn the_window_receives_the_prepared_object_once() {
    use crate::command_webview::{dispatch_with, main_webview_only};
    use crate::native_dispatch_tests::dispatch;
    use tauri::ipc::InvokeBody;
    use tauri::test::{mock_builder, mock_context, noop_assets};

    let list = Box::leak(Box::new(trial()));
    let jobs = SolveJobRegistry::new(MemoryPool::new(ScriptedHost::normal())).unwrap();
    let session = Session::open(
        list,
        blank(),
        crate::WorkingPack::default(),
        Default::default(),
        jobs,
        Bindings::new(),
    )
    .unwrap();
    let app = mock_builder()
        .plugin(tauri_plugin_dialog::init())
        .manage(session)
        .invoke_handler(main_webview_only(|invoke| {
            dispatch_with(invoke, |_| {
                Some(tauri_plugin_dialog::FilePath::Path("Table Δ.csv".into()))
            })
        }))
        .build(mock_context(noop_assets()))
        .unwrap();
    let window = tauri::WebviewWindowBuilder::new(&app, "main", Default::default())
        .build()
        .unwrap();
    for status in ["synced", "uncertain"] {
        let response = dispatch(&window, NAME, InvokeBody::Raw(RAW.as_bytes().to_vec())).unwrap();
        assert_eq!(response, receipt(status));
    }
}

#[path = "../../../tests/support/rule_pack.rs"]
mod sample;

#[test]
fn existing_csv_services_keep_their_choices_and_receipts() {
    use swbpipe_results::reader::{Basis, Builder};
    let list = Capabilities::installed().unwrap();
    let mut rows = Builder::with_context(2, usize::MAX, r#"{"diagnostics":[]}"#.into()).unwrap();
    for (name, value) in [("root", 0.), ("tip", 2.)] {
        let mut row = list.kinds.get(sample::KIND).unwrap().example.clone();
        row.id = format!("reading-{name}");
        row.entity_ref = name.into();
        row.value = Some(value);
        row.basis_ref = Some(Basis::new("load_case", "case"));
        rows.push(row).unwrap();
    }
    let pool = MemoryPool::new(ScriptedHost::normal());
    let jobs = SolveJobRegistry::new(pool.clone())
        .unwrap()
        .process(Arc::new(reply::Answer(rows.finish().unwrap())));
    let session = build_with(&list, jobs.clone(), crate::WorkingPack::default());
    let events = session.subscribe();
    let id = solve(&session);
    assert_eq!(outcome(&session, &events, &id)["state"], "completed");
    let write = &list.operations.operation("write_rule_pack").unwrap().name;
    let edit = json!({"id":"write","request":"R","expected":{"pack":1},
        "arguments":{"target":"rule_pack","values":{"text":sample::pack().to_string()}}});
    session.window(write, &edit.to_string()).unwrap();
    let ask = |name, query| {
        session
            .window(
                name,
                &packet(json!({"solve":id,"revision":2,"query":query})),
            )
            .unwrap()
    };
    let rules = ask("evaluate_rules", json!({"limit":100}));
    let results = session
        .window(
            "prepare_result_table",
            &packet(json!({
                "solve":id,"revision":2,"query":{"offset":0,"limit":8},"units":"stored"
            })),
        )
        .unwrap();
    for (name, args, count) in [
        (
            NAME,
            json!({"solve":id,"revision":2,"selection":results["selection"]}),
            2,
        ),
        (
            "save_rule_outcomes",
            json!({"solve":id,"revision":2,"evaluated_pack":rules["pack"]["sha256"],"query":{}}),
            4,
        ),
    ] {
        let raw = packet(args);
        let before = jobs.pool().reserved_total();
        let cancel = session
            .window_with_reply(name, &raw, &|_| Ok(None))
            .unwrap();
        assert!(cancel.value().is_null() && !cancel.reserved());
        let state = || {
            (
                session.current().0,
                session.current().1.stored().to_owned(),
                session.unsaved(),
            )
        };
        let initial = state();
        let nonce = getrandom::u64().unwrap();
        let leaf = format!("{name}-old-{nonce:x}.csv");
        let path = std::env::temp_dir().join(&leaf);
        let save = || session.window_with_reply(name, &raw, &|_| Ok(Some(path.clone())));
        let response = save().unwrap();
        let bytes = std::fs::read(&path).unwrap();
        let refused = save();
        let kept = std::fs::read(&path).unwrap();
        assert_eq!(state(), initial);
        assert!(response.reserved());
        let body = response.value();
        assert_eq!(body["outcome"], "saved");
        assert_eq!(body["identity"]["solve"], id);
        assert_eq!(body["file_name"], leaf);
        assert_eq!(body["byte_count"], bytes.len());
        assert_eq!(body["rows"], count);
        assert!(refused.err().unwrap().contains("unchanged"));
        assert_eq!(kept, bytes);
        assert!(matches!(
            body["durability"].as_str(),
            Some("synced" | "uncertain")
        ));
        let (tree, wire) = crate::reply::price(body).unwrap();
        assert_eq!(jobs.pool().reserved_total(), before + tree + wire);
        let mut other = body.clone();
        other["durability"] = json!(if body["durability"] == "synced" {
            "uncertain"
        } else {
            "synced"
        });
        let (other_tree, other_wire) = crate::reply::price(&other).unwrap();
        let expected = body.to_string();
        let (sent, allocated) = measure(|| response.into_text(|_| 0));
        let (text, grant) = sent.unwrap();
        assert_eq!(text, expected);
        assert_eq!(allocated.peak_requested, 0);
        assert_eq!(jobs.pool().reserved_total(), before + wire);
        drop((text, grant));
        assert_eq!(jobs.pool().reserved_total(), before);

        // Why: A missing byte for either receipt must refuse the selected file before it appears.
        let retry_path = path.with_file_name(format!("{name}-new-{nonce:x}.csv"));
        let retry_save =
            || session.window_with_reply(name, &raw, &|_| Ok(Some(retry_path.clone())));
        let ingress = admit_raw(&jobs, raw.as_bytes()).unwrap().bytes();
        let needed = before + ingress + tree + wire + other_tree + other_wire;
        pool.configure(needed - 1, needed - 1, false).unwrap();
        let reason = retry_save().err().unwrap();
        assert!(reason.contains("project reply"), "{reason}");
        assert!(!retry_path.exists());
        assert_eq!(std::fs::read(&path).unwrap(), bytes);
        assert_eq!(state(), initial);
        assert_eq!(pool.reserved_total(), before);
        pool.configure(needed, needed, false).unwrap();
        let retry = retry_save().unwrap();
        assert_eq!(retry.value()["identity"], results["identity"]);
        assert_eq!(std::fs::read(&path).unwrap(), bytes);
        assert_eq!(std::fs::read(&retry_path).unwrap(), bytes);
        assert_eq!(state(), initial);
        std::fs::remove_file(&path).unwrap();
        std::fs::remove_file(&retry_path).unwrap();
        drop(retry);
        assert_eq!(pool.reserved_total(), before);
        pool.configure(1 << 30, 1 << 30, false).unwrap();

        // Why: Write and search permit placement while opening the folder for sync fails.
        use std::os::unix::fs::{DirBuilderExt, PermissionsExt};
        let folder = path.with_extension("drop-box");
        std::fs::DirBuilder::new()
            .mode(0o300)
            .create(&folder)
            .unwrap();
        let uncertain = folder.join(&leaf);
        let placed = session.window_with_reply(name, &raw, &|_| Ok(Some(uncertain.clone())));
        std::fs::set_permissions(&folder, std::fs::Permissions::from_mode(0o700)).unwrap();
        let reply = placed.unwrap();
        assert_eq!(reply.value()["durability"], "uncertain");
        assert_eq!(reply.value()["identity"], results["identity"]);
        assert!(reply.reserved());
        assert_eq!(std::fs::read(&uncertain).unwrap(), bytes);
        assert_eq!(std::fs::read_dir(&folder).unwrap().count(), 1);
        assert_eq!(state(), initial);
        std::fs::remove_file(&uncertain).unwrap();
        std::fs::remove_dir(&folder).unwrap();
        drop(reply);
        assert_eq!(pool.reserved_total(), before);
    }
}
