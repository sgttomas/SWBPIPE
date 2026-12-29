use super::*;
use crate::memory_pool::{MemoryPool, test_host::ScriptedHost};
use crate::{
    Bindings, Capabilities, CloseDecision, CloseKind, Desktop, Session, SolveJobRegistry,
    WorkingPack, blank, command_ingress, ingress,
};
use serde_json::Value;
use std::fs;
use std::path::PathBuf;
use std::sync::Arc;
use swbpipe_rules::rule_pack_lifecycle::sha256_hex;
use tauri::ipc::IpcResponse;

const COMMAND: &str = "inspect_rule_source";
const DEMO: &[u8] = include_bytes!("../../../../crates/rules/examples/invented_demo.json");

fn session(pool: Arc<MemoryPool>) -> Desktop {
    Session::open(
        Box::leak(Box::new(Capabilities::installed().unwrap())),
        blank(),
        WorkingPack::default(),
        Default::default(),
        SolveJobRegistry::new(pool).unwrap(),
        Bindings::default(),
    )
    .unwrap()
}

fn packet(args: Value) -> String {
    json!({"id":"file","request":"R","expected":{"model":1},"arguments":args}).to_string()
}

fn request_bytes() -> u64 {
    command_ingress::lease_bytes(
        ingress::prescan(packet(json!({})).as_bytes()).unwrap(),
        command_ingress::ArgsDecoding::Rebuilt { vec_expansion: 1 },
    )
    .unwrap()
}

struct Folder(PathBuf);
impl Folder {
    fn new() -> Self {
        let mut bytes = [0; 16];
        getrandom::fill(&mut bytes).unwrap();
        let dir =
            std::env::temp_dir().join(format!("rule-choice-{:x}", u128::from_be_bytes(bytes)));
        fs::create_dir(&dir).unwrap();
        Self(dir)
    }
}
impl Drop for Folder {
    fn drop(&mut self) {
        fs::remove_dir_all(&self.0).unwrap();
    }
}

fn document(version: Option<&str>) -> Vec<u8> {
    let mut doc =
        json!({"grammar_version":"1.1.0","metadata":{"name":"Blue Δ"},"check_definitions":[]});
    if let Some(v) = version {
        doc["metadata"]["rule_pack_version"] = json!(v);
    }
    pack_file::encode(&doc).unwrap()
}

#[test]
fn only_the_person_can_choose_and_late_or_cancelled_answers_never_publish_content() {
    let pool = MemoryPool::new(ScriptedHost::normal());
    let s = session(pool.clone());
    let request = packet(json!({}));
    let host = s.begin("trial", "R").unwrap();
    let before = s.window("read_pack", &request).unwrap();
    let model = s.current().1.stored().to_owned();
    let history = s.window("read_history", &request).unwrap();
    let dirty = s.unsaved();
    assert!(!host.tools().unwrap().contains_key(COMMAND));
    assert!(
        host.call(COMMAND, &request)
            .unwrap_err()
            .contains("unavailable")
    );
    for args in [
        json!({"path":"private/hidden"}),
        json!({"content":"{}"}),
        json!({"run":"R"}),
    ] {
        assert!(
            s.window_with_dialog(COMMAND, &packet(args), &|_| panic!("unexpected picker"))
                .is_err()
        );
    }
    let mut stale: Value = serde_json::from_str(&request).unwrap();
    stale["expected"]["model"] = json!(2);
    assert!(
        s.window_with_dialog(COMMAND, &stale.to_string(), &|_| panic!("stale"))
            .is_err()
    );
    let mut held = None;
    let cancelled = s
        .window_with_reply(
            COMMAND,
            &request,
            &|_| {
                assert_eq!(s.window("read_pack", &request).unwrap(), before);
                for other in [
                    COMMAND,
                    "open_library",
                    "open_project",
                    "save_project",
                    "open_model",
                    "save_model",
                ] {
                    assert!(
                        s.window_with_dialog(other, &request, &|_| panic!())
                            .unwrap_err()
                            .contains("already in progress")
                    );
                }
                Ok(None)
            },
            &mut held,
        )
        .unwrap();
    assert!(cancelled.is_null() && held.is_none());
    assert_eq!(pool.reserved_total(), 0);
    let error = s
        .window_with_dialog(COMMAND, &request, &|_| Err("private/folder/file".into()))
        .unwrap_err();
    assert!(!error.contains("private"));
    assert_eq!(pool.reserved_total(), 0);
    let cancelled = s
        .window_with_dialog("open_library", &request, &|_| Ok(None))
        .unwrap();
    assert!(cancelled.is_null());
    assert_eq!(s.current().1.stored(), model);
    assert_eq!(s.window("read_history", &request).unwrap(), history);
    assert_eq!(s.window("read_pack", &request).unwrap(), before);
    assert_eq!(s.unsaved(), dirty);
    let closed = s
        .window_with_dialog(COMMAND, &request, &|_| {
            assert_eq!(s.request_close(CloseKind::Window), CloseDecision::Proceed);
            Ok(Some("not-read.json".into()))
        })
        .unwrap_err();
    assert!(closed.contains("closing"));
    assert_eq!(pool.reserved_total(), 0);
}

#[test]
fn saved_bytes_are_rechecked_each_time_without_changing_the_working_pack() {
    let pool = MemoryPool::new(ScriptedHost::normal());
    let s = session(pool.clone());
    let folder = Folder::new();
    let file = folder.0.join("limits.json");
    let raw = packet(json!({}));
    let pack = s.window("read_pack", &raw).unwrap();
    let history = s.window("read_history", &raw).unwrap();
    let opened = s.current().1.stored().to_owned();
    let choose = |lease: &mut Option<Lease>| {
        s.window_with_reply(COMMAND, &raw, &|_| Ok(Some(file.clone())), lease)
    };
    assert_eq!(choose(&mut None).unwrap_err(), REFUSED);
    let label = " 3  \n\t\"Δ ";
    let mut bytes = document(Some(label));
    let mut held = None;
    fs::write(&file, &bytes).unwrap();
    let first = choose(&mut held).unwrap();
    assert_eq!(
        first,
        json!({"source":"saved","file":"limits.json","name":"Blue Δ",
        "version":label,"content_sha256":sha256_hex(&bytes)})
    );
    let reserved = held.as_ref().unwrap().bytes();
    bytes.push(b' ');
    fs::write(&file, &bytes).unwrap();
    let mut second = None;
    let next = choose(&mut second).unwrap();
    assert_eq!(
        pool.reserved_total(),
        reserved + second.as_ref().unwrap().bytes()
    );
    assert_eq!(next["name"], first["name"]);
    assert_eq!(next["version"], first["version"]);
    assert_ne!(next["content_sha256"], first["content_sha256"]);
    assert_eq!(next["content_sha256"], sha256_hex(&bytes));
    assert_eq!(fs::read(&file).unwrap(), bytes);
    drop(second);
    assert_eq!(pool.reserved_total(), reserved);
    assert_eq!(
        first.body().unwrap().deserialize::<Value>().unwrap()["version"],
        label
    );
    drop(held);
    fs::write(&file, document(None)).unwrap();
    assert_eq!(choose(&mut None).unwrap()["version"], "");
    for corrupt in [
        b"{".as_slice(),
        b"not a pack",
        b"\xff",
        b"{}",
        &bytes[..bytes.len() - 2],
    ] {
        fs::write(&file, corrupt).unwrap();
        assert_eq!(choose(&mut None).unwrap_err(), REFUSED);
        assert_eq!(fs::read(&file).unwrap(), corrupt);
    }
    assert_eq!(s.current().1.stored(), opened);
    assert_eq!(s.window("read_pack", &raw).unwrap(), pack);
    assert_eq!(s.window("read_history", &raw).unwrap(), history);
    assert_eq!(pool.reserved_total(), 0);
}

#[test]
fn short_growing_or_oversized_files_are_refused_before_decode() {
    let pool = MemoryPool::new(ScriptedHost::normal());
    for n in [DEMO.len() - 1, DEMO.len() + 1] {
        let mut grant = pool.acquire_interactive_capped(128).unwrap();
        assert_eq!(
            read(&mut &DEMO[..], "Demo.json", n as u64, &mut grant).unwrap_err(),
            CHANGED
        );
    }
    let mut bytes = DEMO;
    let mut grant = pool.acquire_interactive_capped(128).unwrap();
    assert_eq!(
        read(&mut bytes, "Demo.json", u64::MAX, &mut grant).unwrap_err(),
        LARGE
    );
    assert_eq!(bytes.len(), DEMO.len());
    assert_eq!(grant.bytes(), 128);
}

#[test]
fn one_capped_grant_covers_the_exact_buffer_decode_receipt_and_wire() {
    let pool = MemoryPool::new(ScriptedHost::normal());
    let s = session(pool.clone());
    let folder = Folder::new();
    let path = folder.0.join("demo.json");
    fs::write(&path, DEMO).unwrap();
    let request = request_bytes();
    let buffer = buffer_bytes(DEMO.len() as u64).unwrap();
    let cost = decode_cost("demo.json", DEMO).unwrap();
    let (object, wire) = receipt_cost([
        "demo.json",
        "Invented planar movement",
        "1",
        &sha256_hex(DEMO),
    ])
    .unwrap();
    let budget = 64 * 1024 * 1024;
    let raw = packet(json!({}));
    for (cap, expected) in [
        (request + buffer - 1, request),
        (request + cost.peak - 1, request + buffer),
        (request + cost.peak + object - 1, request + cost.peak),
    ] {
        pool.configure(budget, cap, false).unwrap();
        let mut held = None;
        let err = s
            .window_with_reply(
                COMMAND,
                &raw,
                &|_| {
                    assert_eq!(pool.reserved_total(), request);
                    pool.configure(budget, budget, false).unwrap();
                    Ok(Some(path.clone()))
                },
                &mut held,
            )
            .unwrap_err();
        assert_eq!(err, MEMORY);
        assert_eq!(pool.reserved_total(), expected);
        drop(held);
        assert_eq!(pool.reserved_total(), 0);
    }
    let cap = request + cost.peak + object;
    pool.configure(budget, cap, false).unwrap();
    let mut held = None;
    let reply = s
        .window_with_reply(COMMAND, &raw, &|_| Ok(Some(path.clone())), &mut held)
        .unwrap();
    assert_eq!(pool.reserved_total(), request + object + wire);
    assert_eq!(reply["content_sha256"], sha256_hex(DEMO));
    assert!(wire >= serde_json::to_vec(&reply).unwrap().len() as u64);
    eprintln!(
        "request={request} buffer={buffer} peak={} object={object} wire={wire} final={}",
        cost.peak,
        pool.reserved_total()
    );
    drop(reply);
    drop(held);
    assert_eq!(pool.reserved_total(), 0);
}

#[test]
fn main_window_resolver_keeps_the_response_grant_until_after_serialization() {
    use crate::command_webview::{main_webview_only, route};
    use crate::native_dispatch_tests::dispatch;
    use tauri::{
        WebviewWindowBuilder,
        ipc::{InvokeBody, InvokeResponse},
        test::{mock_builder, mock_context, noop_assets},
    };
    let pool = MemoryPool::new(ScriptedHost::normal());
    let app = mock_builder()
        .manage(session(pool.clone()))
        .invoke_handler(main_webview_only(|invoke| {
            route(
                invoke,
                |_| panic!("save"),
                |_, dialog, loss| {
                    assert!(!loss.any());
                    assert_eq!(dialog.title, "Choose the recorded rule pack");
                    Ok(Some(
                        Path::new(env!("CARGO_MANIFEST_DIR"))
                            .join("../crates/rules/examples/invented_demo.json"),
                    ))
                },
            )
        }))
        .build(mock_context(noop_assets()))
        .unwrap();
    let other = WebviewWindowBuilder::new(&app, "report", Default::default())
        .build()
        .unwrap();
    let raw = packet(json!({}));
    assert_eq!(
        dispatch(&other, COMMAND, InvokeBody::Raw(raw.clone().into_bytes())).unwrap_err(),
        "COMMAND-WEBVIEW-REFUSED"
    );
    let window = WebviewWindowBuilder::new(&app, "main", Default::default())
        .build()
        .unwrap();
    let (tx, rx) = std::sync::mpsc::channel();
    let observed = pool.clone();
    window.on_message(
        tauri::webview::InvokeRequest {
            cmd: COMMAND.into(),
            callback: tauri::ipc::CallbackFn(0),
            error: tauri::ipc::CallbackFn(1),
            url: "tauri://localhost".parse().unwrap(),
            body: InvokeBody::Raw(raw.into_bytes()),
            headers: Default::default(),
            invoke_key: tauri::test::INVOKE_KEY.into(),
        },
        Box::new(move |_, _, response, _, _| {
            tx.send((observed.reserved_total(), response)).unwrap()
        }),
    );
    let limit = std::time::Duration::from_secs(5);
    let (held, response) = rx.recv_timeout(limit).unwrap();
    let InvokeResponse::Ok(body) = response else {
        panic!("inspection refused");
    };
    let digest = sha256_hex(DEMO);
    assert_eq!(
        body.deserialize::<Value>().unwrap(),
        json!({"source":"saved","file":"invented_demo.json",
        "name":"Invented planar movement","version":"1","content_sha256":digest})
    );
    let (object, wire) = receipt_cost([
        "invented_demo.json",
        "Invented planar movement",
        "1",
        &digest,
    ])
    .unwrap();
    assert_eq!(held, request_bytes() + object + wire);
    eprintln!("main resolver retained {held} bytes after serialization");
    let start = std::time::Instant::now();
    while pool.reserved_total() != 0 {
        assert!(start.elapsed() < limit);
        std::thread::yield_now();
    }
}

#[test]
fn personal_inspection_follows_if13_depth_instead_of_generic_ingress() {
    let mut doc: Value = serde_json::from_slice(DEMO).unwrap();
    let root = &mut doc["swbpipe_rule_pack_v1"];
    let mut expression =
        json!({"node":"literal","quantity":{"value":90.0,"dimension":"stress","unit_ref":"MPa"}});
    let level = |item| json!({"node":"aggregate","function":"min","operands":[item]});
    for _ in 0..63 {
        expression = level(expression);
    }
    root["formula_declarations"][0]["declaration_payload"]["expression_ast"] = expression;
    let deep = pack_file::encode(root).unwrap();
    assert!(ingress::prescan(&deep).is_err());
    let pool = MemoryPool::new(ScriptedHost::normal());
    let s = session(pool.clone());
    let folder = Folder::new();
    let path = folder.0.join("deep.json");
    let pick = || s.window_with_dialog(COMMAND, &packet(json!({})), &|_| Ok(Some(path.clone())));
    fs::write(&path, &deep).unwrap();
    assert_eq!(pick().unwrap()["content_sha256"], sha256_hex(&deep));
    let formula = &mut root["formula_declarations"][0]["declaration_payload"]["expression_ast"];
    *formula = level(formula.take());
    fs::write(&path, serde_json::to_vec(&doc).unwrap()).unwrap();
    assert_eq!(pick().unwrap_err(), REFUSED);
    assert_eq!(pool.reserved_total(), 0);
}

mod domains;
mod memory;
