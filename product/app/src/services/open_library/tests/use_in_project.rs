//! Public command paths with a scripted native file choice.
use super::*;
use crate::memory_pool::ledger_probe;
use std::sync::mpsc;
use std::time::Duration;

const OPEN: &str = "open_library_for_use";
const READ: &str = "read_open_library";
const RELEASE: &str = "release_library";

fn folder(case: &str) -> Folder {
    let folder =
        Folder(std::env::temp_dir().join(format!("swb-library-{case}-{}", std::process::id())));
    fs::create_dir(&folder.0).unwrap();
    folder
}

fn choice(s: &Desktop, command: &str, path: &Path) -> Answer {
    s.window_with_dialog(command, &packet(), &|_| Ok(Some(path.into())))
}

fn read_at(revision: u64, query: Value) -> String {
    example::request(json!({"query":query}), revision).to_string()
}

fn release(instance: &Value) -> String {
    example::request(json!({"instance":instance}), 2).to_string()
}

fn contents(instance: &Value) -> Value {
    json!({"instance":instance,"offset":0})
}

fn joined(s: &Desktop, mut query: Value) -> Value {
    let mut result = String::new();
    loop {
        let raw = read_at(2, query.clone());
        let page = s.window(READ, &raw).unwrap();
        assert_eq!(page["instance"], query["instance"]);
        assert_eq!(page["offset"], result.len());
        assert!(serde_json::to_vec(&page).unwrap().len() < 64 * 1024 / 3);
        result.push_str(page["text"].as_str().unwrap());
        if page["next"].is_null() {
            break;
        }
        assert_eq!(page["next"], result.len());
        query["offset"] = page["next"].clone();
    }
    serde_json::from_str(&result).unwrap()
}

#[test]
fn independent_opens_survive_disk_changes_and_inspection_only_until_released() {
    let pool = MemoryPool::new(ScriptedHost::normal());
    let s = session(pool.clone());
    let before = s.current().1.stored().to_owned();
    let history = s.window("read_history", &packet()).unwrap();
    let unsaved = s.unsaved();
    let events = s.subscribe();
    let dir = folder("use");
    let path = dir.0.join("Stock.json");
    fs::write(&path, FILE).unwrap();
    let first = read_at(2, json!({}));
    let inspected = choice(&s, COMMAND, &path).unwrap();
    assert!(s.window(READ, &first).unwrap().is_null());
    let original = choice(&s, OPEN, &path).unwrap();
    let id = &original["instance"];
    let copy = choice(&s, OPEN, &path).unwrap();
    assert_ne!(copy["instance"], *id);
    let mut expected = inspected;
    expected["instance"] = id.clone();
    assert_eq!(expected, original);
    fs::write(&path, FILE.replace("0.25", "0.375")).unwrap();
    assert_eq!(
        choice(&s, COMMAND, &path).unwrap()["records"][1]["values"][1]["value"],
        0.375
    );
    let changed = choice(&s, OPEN, &path).unwrap();
    assert_ne!(changed["content_sha256"], original["content_sha256"]);
    assert_eq!(changed["version"], original["version"]);
    fs::write(&path, r#"{"version":"A","records":{"Bad":null}}"#).unwrap();
    let rejected = choice(&s, OPEN, &path).unwrap();
    assert_eq!(rejected["unreadable"][0]["name"], "Bad");
    assert!(rejected["instance"].is_null());
    fs::remove_file(&path).unwrap();
    assert!(choice(&s, OPEN, &path).unwrap_err().contains("Stock.json"));
    for command in [OPEN, COMMAND] {
        assert!(
            s.window_with_dialog(command, &packet(), &|_| Ok(None))
                .unwrap()
                .is_null()
        );
    }
    let mut found = std::collections::BTreeSet::new();
    let mut q = json!({});
    loop {
        let row = s.window(READ, &read_at(2, q)).unwrap();
        assert!(found.insert(row["instance"].as_str().unwrap().to_owned()));
        assert_eq!(row["records"], 4);
        if row["next"].is_null() {
            break;
        }
        q = json!({"after":row["next"]});
    }
    for response in [&original, &copy, &changed] {
        assert!(found.remove(response["instance"].as_str().unwrap()));
        assert_eq!(joined(&s, contents(&response["instance"])), *response);
    }
    assert!(found.is_empty());
    for (i, row) in original["records"].as_array().unwrap().iter().enumerate() {
        let by_name = json!({"instance":id,"record":row["name"],"offset":0});
        let by_number = json!({"instance":id,"ordinal":i,"offset":0});
        assert_eq!(joined(&s, by_name), *row);
        assert_eq!(joined(&s, by_number), *row);
    }
    for response in [&original, &changed, &copy] {
        let key = &response["instance"];
        let raw = release(key);
        assert!(s.window(READ, &read_at(2, contents(key))).is_ok());
        assert_eq!(s.window(RELEASE, &raw).unwrap(), json!({"released":true}));
        assert!(s.window(RELEASE, &raw).is_err());
        assert!(s.window(READ, &read_at(2, contents(key))).is_err());
        assert!(s.window(READ, &read_at(2, json!({"after":key}))).is_err());
    }
    assert!(s.window(READ, &first).unwrap().is_null());
    assert_eq!(s.current().1.stored(), before);
    assert_eq!(s.window("read_history", &packet()).unwrap(), history);
    assert_eq!(s.unsaved(), unsaved);
    assert!(events.try_recv().is_err());
    assert_eq!(pool.reserved_total(), 0);
}

#[test]
fn only_live_unambiguous_references_may_be_read_in_the_owning_project() {
    let s = session(MemoryPool::new(ScriptedHost::normal()));
    let other = session(MemoryPool::new(ScriptedHost::normal()));
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/library-identity.json");
    let opened = choice(&s, OPEN, &path).unwrap();
    let id = &opened["instance"];
    let foreign = choice(&other, OPEN, &path).unwrap();
    assert_eq!(opened["content_sha256"], foreign["content_sha256"]);
    let host = s.begin("scope", "R").unwrap();
    assert_eq!(
        host.call(READ, &read_at(2, contents(id))).unwrap(),
        s.window(READ, &read_at(2, contents(id))).unwrap()
    );
    for name in [OPEN, RELEASE, COMMAND] {
        assert!(!host.tools().unwrap().contains_key(name));
        assert!(
            host.call(name, &packet())
                .unwrap_err()
                .contains("unavailable")
        );
    }
    for query in [
        contents(&foreign["instance"]),
        contents(&opened["content_sha256"]),
        json!({"instance":id}),
        json!({"offset":0}),
        json!({"instance":id,"offset":1}),
        json!({"instance":id,"offset":0,"record":"Finch","ordinal":0}),
        json!({"instance":id,"offset":0,"record":"Fi\u{0}nch"}),
        json!({"instance":id,"offset":0,"record":"finch"}),
        json!({"instance":id,"offset":0,"ordinal":1}),
        json!({"instance":id,"offset":0,"quantity":2}),
        json!({"instance":id,"offset":0,"path":"Stock.json"}),
        json!({"after":id,"instance":id}),
    ] {
        let raw = read_at(2, query);
        assert!(host.call(READ, &raw).is_err(), "{raw}");
        assert!(s.window(READ, &raw).is_err());
    }
    let raw = read_at(2, contents(id));
    for bad in [
        raw.replace("\"offset\":0", "\"offset\":0.5"),
        raw.replace("\"offset\":0", "\"offset\":0,\"offset\":0"),
    ] {
        assert!(s.window(READ, &bad).is_err());
    }
    for bad in [
        example::request(json!({"path":"Stock.json"}), 2),
        example::request(json!({}), 1),
    ] {
        assert!(
            s.window_with_dialog(OPEN, &bad.to_string(), &|_| panic!("unexpected choice"))
                .is_err()
        );
    }
    let restored = Session::resume(
        s.checkpoint(),
        SolveJobRegistry::new(MemoryPool::new(ScriptedHost::normal())).unwrap(),
        Bindings::new(),
    )
    .unwrap();
    assert!(restored.window(READ, &raw).is_err());
    assert!(other.window(RELEASE, &release(id)).is_err());
}

#[test]
fn opening_even_an_identical_model_or_project_ends_all_library_access() {
    for kind in ["model", "project"] {
        let pool = MemoryPool::new(ScriptedHost::normal());
        let s = session(pool.clone());
        let dir = folder(kind);
        let file = dir.0.join("Saved.swbpipe");
        let path = dir.0.join("Stock.json");
        fs::write(&path, FILE).unwrap();
        choice(&s, &format!("save_{kind}"), &file).unwrap();
        let id = choice(&s, OPEN, &path).unwrap()["instance"].clone();
        let actor = s.begin("scope", "R").unwrap();
        let open = format!("open_{kind}");
        let before = s.current().1.state_id();
        assert!(choice(&s, &open, &path).is_err());
        assert!(
            s.window_with_dialog(&open, &packet(), &|_| Ok(None))
                .unwrap()
                .is_null()
        );
        assert!(actor.call(READ, &read_at(2, contents(&id))).is_ok());
        choice(&s, &open, &file).unwrap();
        assert_eq!(s.current().1.state_id(), before);
        assert!(actor.tools().is_err());
        let fresh = s.begin("scope", "R").unwrap();
        let raw = read_at(3, contents(&id));
        assert!(s.window(READ, &raw).is_err());
        assert!(fresh.call(READ, &raw).is_err());
        assert!(fresh.call(READ, &read_at(3, json!({}))).unwrap().is_null());
        drop((actor, fresh, s));
        assert_eq!(pool.reserved_total(), 0);
    }
}

#[test]
fn stop_and_a_late_edit_during_a_real_second_open_do_not_leak_the_candidate() {
    let pool = MemoryPool::new(ScriptedHost::normal());
    let s = session(pool.clone());
    let dir = folder("pending");
    let path = dir.0.join("Pending.json");
    fs::write(&path, FILE).unwrap();
    let id = choice(&s, OPEN, &path).unwrap()["instance"].clone();
    let held = pool.reserved_total();
    let actor = s.begin("scope", "R").unwrap();
    let (ready, waiting) = mpsc::sync_channel(0);
    let (resume, wait) = mpsc::channel();
    let worker = s.clone();
    let next = path.clone();
    let task = std::thread::spawn(move || {
        let mut paused = false;
        ledger_probe::set(move |_, _| {
            if !paused {
                paused = true;
                ready.send(()).unwrap();
                wait.recv_timeout(Duration::from_secs(15)).unwrap();
            }
        });
        choice(&worker, OPEN, &next)
    });
    waiting.recv_timeout(Duration::from_secs(15)).unwrap();
    for command in [OPEN, COMMAND, "open_model"] {
        assert!(
            s.window_with_dialog(command, &packet(), &|_| panic!("concurrent picker"))
                .unwrap_err()
                .contains("in progress")
        );
    }
    assert!(s.window(RELEASE, &release(&id)).is_err());
    let only = actor.call(READ, &read_at(2, json!({}))).unwrap();
    assert_eq!(only["instance"], id);
    assert!(only["next"].is_null());
    s.window("undo", &packet()).unwrap();
    s.window(
        "stop_request",
        &example::request(json!(actor.key()), 2).to_string(),
    )
    .unwrap();
    let renewed = s.begin("scope", "R").unwrap();
    assert_ne!(actor.key(), renewed.key());
    assert!(renewed.call(READ, &read_at(2, contents(&id))).is_err());
    let raw = read_at(3, contents(&id));
    assert!(actor.call(READ, &raw).is_err());
    assert!(renewed.call(READ, &raw).is_ok());
    resume.send(()).unwrap();
    assert!(task.join().unwrap().unwrap_err().contains("revision"));
    assert_eq!(pool.reserved_total(), held);
    assert!(s.window(RELEASE, &release(&id)).is_err());
    assert_eq!(renewed.call(READ, &read_at(3, json!({}))).unwrap(), only);
}

#[test]
fn original_command_and_contended_pool_limits_include_the_retained_snapshot() {
    use std::sync::atomic::{AtomicU64, Ordering};
    let pool = MemoryPool::new(ScriptedHost::normal());
    let s = session(pool.clone());
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/library-inspection.json");
    let id = choice(&s, OPEN, &path).unwrap()["instance"].clone();
    let held = pool.reserved_total();
    let peak = Arc::new(AtomicU64::new(0));
    let total = peak.clone();
    ledger_probe::set(move |ledger, _| {
        total.fetch_max(ledger.total_bytes(), Ordering::SeqCst);
    });
    let mut reply = None;
    let open = || Ok(Some(path.clone()));
    let other = s
        .window_with_reply(OPEN, &packet(), &|_| open(), &mut reply)
        .unwrap();
    ledger_probe::clear();
    let peak = peak.load(Ordering::SeqCst);
    let wire = reply.as_ref().unwrap().bytes();
    assert!(held > 0 && wire > 0 && peak >= held + wire);
    assert_eq!(pool.reserved_total(), 2 * held + wire);
    s.window(RELEASE, &release(&other["instance"])).unwrap();
    assert_eq!(pool.reserved_total(), held + wire);
    drop((other, reply));
    assert_eq!(pool.reserved_total(), held);
    let full = held + peak;
    pool.configure(full, peak - 1, false).unwrap();
    let refused = s.window_with_dialog(OPEN, &packet(), &|_| {
        pool.configure(full, peak, false).unwrap();
        open()
    });
    assert!(refused.unwrap_err().contains("Memory unavailable"));
    assert_eq!(pool.reserved_total(), held);
    let competing = pool.acquire_interactive_capped(1).unwrap();
    assert!(
        choice(&s, OPEN, &path)
            .unwrap_err()
            .contains("Memory unavailable")
    );
    assert_eq!(pool.reserved_total(), held + 1);
    drop(competing);
    let second = choice(&s, OPEN, &path).unwrap();
    assert_eq!(pool.reserved_total(), 2 * held);
    assert_eq!(joined(&s, contents(&id))["instance"], id);
    s.window(RELEASE, &release(&id)).unwrap();
    s.window(RELEASE, &release(&second["instance"])).unwrap();
    assert_eq!(pool.reserved_total(), 0);
}
