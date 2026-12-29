//! Drive installed commands with only the native choice substituted.
use super::*;
use crate::memory_pool::{MemoryPool, test_host::ScriptedHost};
use crate::services::Prompt;
use crate::{
    Bindings, Capabilities, CloseDecision, CloseKind, Desktop, Session, SolveJobRegistry,
    WorkingPack, blank,
};
use std::fs;
use std::path::PathBuf;
use std::sync::Arc;

#[path = "../../../tests/support/example.rs"]
mod example;

const COMMAND: &str = "open_library";
const FILE: &str = include_str!("../../../tests/fixtures/library-inspection.json");

fn session(pool: Arc<MemoryPool>) -> Desktop {
    let list = Box::leak(Box::new(Capabilities::installed().unwrap()));
    let session = Session::open(
        list,
        example::properties(),
        WorkingPack::default(),
        Default::default(),
        SolveJobRegistry::new(pool).unwrap(),
        Bindings::default(),
    )
    .unwrap();
    session
        .window("apply_changes", &example::construction().to_string())
        .unwrap();
    session
}

fn packet() -> String {
    example::request(json!({}), 2).to_string()
}

struct Folder(PathBuf);

impl Drop for Folder {
    fn drop(&mut self) {
        fs::remove_dir_all(&self.0).unwrap();
    }
}

#[test]
fn a_second_choice_reads_fresh_bytes_and_no_open_changes_the_model_or_history() {
    let pool = MemoryPool::new(ScriptedHost::normal());
    let s = session(pool.clone());
    let host = s.begin("session", "R").unwrap();
    let before = s.current().1.stored().to_owned();
    let history = s.window("read_history", &packet()).unwrap();
    assert!(!history["steps"].as_array().unwrap().is_empty());
    let unsaved = s.unsaved();
    let events = s.subscribe();
    let dir =
        Folder(std::env::temp_dir().join(format!("swb-library-location-{}", std::process::id())));
    fs::create_dir(&dir.0).unwrap();
    let path = dir.0.join("Trial.json");
    let open = || {
        let result = s.window_with_dialog(COMMAND, &packet(), &|prompt| {
            assert!(matches!(prompt, Prompt::Open { unsaved: false, .. }));
            Ok(Some(path.clone()))
        });
        assert_eq!(s.current().0, 2);
        assert_eq!(s.current().1.stored(), before);
        assert_eq!(s.window("read_history", &packet()).unwrap(), history);
        assert_eq!(s.unsaved(), unsaved);
        assert!(events.try_recv().is_err());
        assert!(host.tools().is_ok());
        assert_eq!(pool.reserved_total(), 0);
        assert!(!format!("{result:?}").contains("swb-library-location"));
        result
    };
    fs::write(&path, FILE).unwrap();
    let first = open().unwrap();
    assert_eq!(first["file"], "Trial.json");
    assert_eq!(first["version"], "Invented trial A");
    assert_eq!(
        first["content_sha256"],
        "3a135fcd17c8c0185a189c11f1aeda2d35e3cb1e6a7b8253589ab91abd266121"
    );
    assert_eq!(first["unreadable"], json!([]));
    let rows = first["records"].as_array().unwrap();
    assert_eq!(rows.len(), 4);
    for (i, kind) in ["material", "section", "component", "hanger"]
        .iter()
        .enumerate()
    {
        assert_eq!(rows[i]["kind"], *kind);
    }
    assert_eq!(rows[1]["values"][0]["source"], "Invented sketch D");
    assert_eq!(
        rows[1]["values"][1],
        json!({"field":"wall_thickness","value":0.25,"unit":"in","source":"Invented gauge E","dof":null})
    );
    assert_eq!(rows[3]["values"][0]["dof"], "UY");
    assert_eq!(rows[3]["values"][1]["value"], 0.1875);
    fs::write(&path, FILE.replace("0.25", "0.375")).unwrap();
    let replacement = open().unwrap();
    assert_ne!(first["content_sha256"], replacement["content_sha256"]);
    assert_eq!(first["version"], replacement["version"]);
    assert_eq!(replacement["records"][1]["values"][1]["value"], 0.375);
    assert_eq!(first["records"][1]["values"][1]["value"], 0.25);
    fs::write(&path, FILE.replace("\"in\"", "\"N\"")).unwrap();
    let partial = open().unwrap();
    assert_eq!(partial["records"].as_array().unwrap().len(), 3);
    assert_eq!(partial["unreadable"][0]["name"], "Finch");
    assert!(!partial.to_string().contains("Invented gauge E"));
    fs::write(&path, FILE).unwrap();
    assert_eq!(open().unwrap(), first);
    fs::write(&path, r#"{"version":"A","records":{"One":{},"Two":null}}"#).unwrap();
    let rejected = open().unwrap();
    assert_eq!(rejected["records"], json!([]));
    assert_eq!(rejected["unreadable"].as_array().unwrap().len(), 2);
    assert_eq!(rejected["file"], "Trial.json");
    assert_eq!(rejected["version"], "A");
    assert_eq!(rejected["content_sha256"].as_str().unwrap().len(), 64);
    for text in ["", "  ", "{", r#"{"version":"A","records":{}}"#] {
        fs::write(&path, text).unwrap();
        assert!(open().unwrap_err().contains("Trial.json"));
    }
    fs::remove_file(&path).unwrap();
    assert!(open().unwrap_err().contains("Trial.json"));
}

#[test]
fn only_a_current_personal_request_can_use_the_picker_and_cancel_without_an_edit() {
    let s = session(MemoryPool::new(ScriptedHost::normal()));
    let host = s.begin("session", "R").unwrap();
    let history = s.window("read_history", &packet()).unwrap();
    let before = s.current().1.stored().to_owned();
    assert_eq!(s.window_commands()[COMMAND]["layers"], json!(["window"]));
    assert!(!host.tools().unwrap().contains_key(COMMAND));
    assert!(
        host.call(COMMAND, &packet())
            .unwrap_err()
            .contains("unavailable")
    );
    assert!(s.window(COMMAND, &packet()).unwrap_err().contains("window"));
    for bad in [
        json!({"id":"test","request":"R","arguments":{}}),
        example::request(json!({}), 1),
        example::request(json!({"path":"unopened.json"}), 2),
        example::request(json!({"content":FILE}), 2),
        example::request(json!({"provider":"chosen"}), 2),
    ] {
        assert!(
            s.window_with_dialog(COMMAND, &bad.to_string(), &|_| panic!("Unexpected picker"))
                .is_err()
        );
    }
    let cancelled = s
        .window_with_dialog(COMMAND, &packet(), &|_| {
            assert_eq!(s.current().0, 2);
            for other in [COMMAND, "open_model", "save_model"] {
                let reason = s
                    .window_with_dialog(other, &packet(), &|_| panic!("nested choice"))
                    .unwrap_err();
                assert!(reason.contains("already in progress"));
            }
            Ok(None)
        })
        .unwrap();
    assert!(cancelled.is_null());
    let error = s
        .window_with_dialog(COMMAND, &packet(), &|_| Err("hidden/folder/file".into()))
        .unwrap_err();
    assert!(!error.contains("hidden"));
    assert_eq!(s.current().1.stored(), before);
    assert_eq!(s.window("read_history", &packet()).unwrap(), history);
    assert!(host.tools().is_ok());
}

#[test]
fn closing_or_editing_during_the_choice_prevents_a_stale_read() {
    for close in [true, false] {
        let s = session(MemoryPool::new(ScriptedHost::normal()));
        let refusal = s
            .window_with_dialog(COMMAND, &packet(), &|_| {
                if close {
                    let CloseDecision::Ask {
                        request_id,
                        attempt,
                        ..
                    } = s.request_close(CloseKind::Window)
                    else {
                        panic!()
                    };
                    assert_eq!(
                        s.resolve_close(request_id, attempt, true),
                        Some(CloseKind::Window)
                    );
                } else {
                    s.window("undo", &packet()).unwrap();
                }
                Ok(Some("no-file-should-be-read.json".into()))
            })
            .unwrap_err();
        assert!(
            refusal.contains(if close { "closing" } else { "revision" }),
            "{refusal}"
        );
    }
}

#[test]
fn uses_one_capped_grant_and_refuses_file_growth_short_reads_and_unavailable_memory() {
    let pool = MemoryPool::new(ScriptedHost::normal());
    let mut grant = pool.acquire_interactive_capped(256).unwrap();
    let size = FILE.len() as u64;
    for length in [size - 1, size + 1] {
        let mut input = FILE.as_bytes();
        assert!(
            read(&mut input, "sample.json", length, &mut grant)
                .unwrap_err()
                .contains("changed")
        );
    }
    drop(grant);
    assert_eq!(pool.reserved_total(), 0);
    for cap in [256, 256 + ingress::allocation_envelope(size).unwrap()] {
        pool.configure(1024 * 1024, cap, false).unwrap();
        let mut grant = pool.acquire_interactive_capped(256).unwrap();
        let mut input = FILE.as_bytes();
        assert!(
            read(&mut input, "sample.json", size, &mut grant)
                .unwrap_err()
                .contains("Memory unavailable")
        );
        assert_eq!(input.is_empty(), cap > 256);
        assert!(pool.reserved_total() <= cap);
    }
    assert_eq!(pool.reserved_total(), 0);
}

#[test]
fn the_picker_cannot_gain_a_second_budget_or_leave_a_reservation_after_refusal() {
    let pool = MemoryPool::new(ScriptedHost::normal());
    let s = session(pool.clone());
    let request = packet();
    let bytes = command_ingress::lease_bytes(
        ingress::prescan(request.as_bytes()).unwrap(),
        command_ingress::ArgsDecoding::Rebuilt { vec_expansion: 1 },
    )
    .unwrap();
    pool.configure(1024 * 1024, bytes, false).unwrap();
    let refused = s
        .window_with_dialog(COMMAND, &request, &|_| {
            assert_eq!(pool.reserved_total(), bytes);
            pool.configure(1024 * 1024, 1024 * 1024, false).unwrap();
            Ok(Some(
                Path::new(env!("CARGO_MANIFEST_DIR"))
                    .join("tests/fixtures/library-inspection.json"),
            ))
        })
        .unwrap_err();
    assert!(refused.contains("Memory unavailable"), "{refused}");
    assert_eq!(pool.reserved_total(), 0);
    assert_eq!(s.current().0, 2);
}

#[test]
fn main_webview_dispatch_returns_the_snapshot_only_to_the_person() {
    use crate::command_webview::{main_webview_only, route};
    use crate::native_dispatch_tests::dispatch;
    use tauri::WebviewWindowBuilder;
    use tauri::ipc::InvokeBody;
    use tauri::test::{mock_builder, mock_context, noop_assets};
    let session = session(MemoryPool::new(ScriptedHost::normal()));
    let builder = mock_builder().manage(session);
    let app = builder
        .invoke_handler(main_webview_only(|invoke| {
            route(
                invoke,
                |_| panic!("unexpected save"),
                |_, dialog, unsaved| {
                    assert_eq!(dialog.title, "Open library");
                    assert_eq!(dialog.extension, "json");
                    assert!(!unsaved);
                    Ok(Some(
                        Path::new(env!("CARGO_MANIFEST_DIR"))
                            .join("tests/fixtures/library-inspection.json"),
                    ))
                },
            )
        }))
        .build(mock_context(noop_assets()))
        .unwrap();
    for label in ["main", "report"] {
        let window = WebviewWindowBuilder::new(&app, label, Default::default())
            .build()
            .unwrap();
        let answer = dispatch(&window, COMMAND, InvokeBody::Raw(packet().into_bytes()));
        if label == "main" {
            let data = answer.unwrap();
            assert_eq!(data["file"], "library-inspection.json");
            assert_eq!(data["records"][3]["values"][0]["dof"], "UY");
            for key in ["path", "content"] {
                let raw = example::request(json!({(key):"forbidden"}), 2).to_string();
                assert!(dispatch(&window, COMMAND, InvokeBody::Raw(raw.into_bytes())).is_err());
            }
        } else {
            assert_eq!(answer.unwrap_err(), "COMMAND-WEBVIEW-REFUSED");
        }
    }
}
