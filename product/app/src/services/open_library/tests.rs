//! Drive installed commands with only the native choice substituted.
use super::*;
use crate::command_ingress;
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
            assert!(matches!(prompt, Prompt::Open { loss, .. } if !loss.any()));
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
    let pool = MemoryPool::new(ScriptedHost::normal());
    let s = session(pool.clone());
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
            for other in [COMMAND, "open_model", "save_model", "open_project", "save_project"] {
                let reason = s
                    .window_with_dialog(other, &packet(), &|_| panic!("nested choice"))
                    .unwrap_err();
                assert!(reason.contains("already in progress"));
            }
            Ok(None)
        })
        .unwrap();
    assert!(cancelled.is_null());
    assert_eq!(pool.reserved_total(), 0);
    let error = s
        .window_with_dialog(COMMAND, &packet(), &|_| Err("hidden/folder/file".into()))
        .unwrap_err();
    assert!(!error.contains("hidden"));
    assert_eq!(pool.reserved_total(), 0);
    assert_eq!(s.current().1.stored(), before);
    assert_eq!(s.window("read_history", &packet()).unwrap(), history);
    assert!(host.tools().is_ok());
}

#[test]
fn closing_or_editing_during_the_choice_prevents_a_stale_read() {
    for close in [true, false] {
        let pool = MemoryPool::new(ScriptedHost::normal());
        let s = session(pool.clone());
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
        assert_eq!(pool.reserved_total(), 0);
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
    let pool = MemoryPool::new(ScriptedHost::normal());
    let session = session(pool.clone());
    let builder = mock_builder().manage(session);
    let app = builder
        .invoke_handler(main_webview_only(|invoke| {
            route(
                invoke,
                |_| panic!("unexpected save"),
                |_, dialog, loss| {
                    assert_eq!(dialog.title, "Open library");
                    assert_eq!(dialog.extension, "json");
                    assert!(!loss.any());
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
            // Why: The callback runs after serialization and before the resolver releases the grant.
            let (tx, rx) = std::sync::mpsc::channel();
            let observed = pool.clone();
            window.clone().on_message(
                tauri::webview::InvokeRequest {
                    cmd: COMMAND.into(),
                    callback: tauri::ipc::CallbackFn(0),
                    error: tauri::ipc::CallbackFn(1),
                    url: "tauri://localhost".parse().unwrap(),
                    body: InvokeBody::Raw(packet().into_bytes()),
                    headers: Default::default(),
                    invoke_key: tauri::test::INVOKE_KEY.into(),
                },
                Box::new(move |_, _, response, _, _| {
                    tx.send((observed.reserved_total(), response)).unwrap();
                }),
            );
            let (held, response) = rx.recv_timeout(std::time::Duration::from_secs(5)).unwrap();
            let tauri::ipc::InvokeResponse::Ok(body) = response else {
                panic!()
            };
            assert_eq!(body.deserialize::<Value>().unwrap(), data);
            assert!(held >= serde_json::to_vec(&data).unwrap().len() as u64);
            let deadline = std::time::Instant::now() + std::time::Duration::from_secs(5);
            while pool.reserved_total() != 0 {
                assert!(std::time::Instant::now() < deadline, "reply lease leaked");
                std::thread::yield_now();
            }
            for key in ["path", "content"] {
                let raw = example::request(json!({(key):"forbidden"}), 2).to_string();
                assert!(dispatch(&window, COMMAND, InvokeBody::Raw(raw.into_bytes())).is_err());
            }
        } else {
            assert_eq!(answer.unwrap_err(), "COMMAND-WEBVIEW-REFUSED");
        }
    }
}

mod memory;

#[test]
fn a_regular_file_is_read_once_and_special_files_are_refused() {
    struct Once<'a> {
        input: &'a [u8],
        reads: usize,
    }
    impl Read for Once<'_> {
        fn read(&mut self, output: &mut [u8]) -> std::io::Result<usize> {
            self.reads += 1;
            self.input.read(output)
        }
    }
    let mut input = Once {
        input: FILE.as_bytes(),
        reads: 0,
    };
    let pool = MemoryPool::new(ScriptedHost::normal());
    let mut grant = pool.acquire_interactive_capped(256).unwrap();
    let data = read(&mut input, "sample.json", FILE.len() as u64, &mut grant).unwrap();
    assert_eq!(input.reads, 2, "one read and the EOF check");
    assert_eq!(data["records"].as_array().unwrap().len(), 4);
    drop(data);
    drop(grant);

    let dir = Folder(std::env::temp_dir().join(format!("library-types-{}", std::process::id())));
    fs::create_dir(&dir.0).unwrap();
    let path = dir.0.join("Pipe.json");
    let s = session(pool.clone());
    let pick = |path: &Path| {
        let mut held = None;
        let result = s.window_with_reply(COMMAND, &packet(), &|_| Ok(Some(path.into())), &mut held);
        assert!(result.is_err());
        drop(held);
        assert_eq!(pool.reserved_total(), 0);
        result.err().unwrap()
    };
    assert!(pick(Path::new("stock\0.json")).contains("valid name"));
    assert!(pick(&dir.0).contains("regular file"));
    assert!(pick(&path).contains("Cannot open"));
    #[cfg(unix)]
    {
        assert!(
            std::process::Command::new("mkfifo")
                .arg(&path)
                .status()
                .unwrap()
                .success()
        );
        let (tx, rx) = std::sync::mpsc::channel();
        std::thread::spawn(move || {
            tx.send(s.window_with_dialog(COMMAND, &packet(), &|_| Ok(Some(path.clone()))))
                .unwrap();
        });
        let error = rx
            .recv_timeout(std::time::Duration::from_secs(5))
            .unwrap()
            .unwrap_err();
        assert!(error.contains("regular file"));
        assert_eq!(pool.reserved_total(), 0);
    }
}

#[test]
fn the_reply_holds_the_grant_through_serialization_but_releases_the_picker() {
    use tauri::ipc::IpcResponse;
    let pool = MemoryPool::new(ScriptedHost::normal());
    let s = session(pool.clone());
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/library-inspection.json");
    let pick = |grant: &mut Option<Lease>| {
        s.window_with_reply(COMMAND, &packet(), &|_| Ok(Some(path.clone())), grant)
            .unwrap()
    };
    for _ in 0..2 {
        let mut first = None;
        let answer = pick(&mut first);
        let reserved = first.as_ref().unwrap().bytes();
        assert_eq!(pool.reserved_total(), reserved);
        let mut second = None;
        let other = pick(&mut second);
        assert_eq!(pool.reserved_total(), 2 * reserved);
        drop(other);
        drop(second);
        assert_eq!(pool.reserved_total(), reserved);
        let body = answer.into_value().body().unwrap();
        assert_eq!(pool.reserved_total(), reserved);
        assert_eq!(
            body.deserialize::<Value>().unwrap()["file"],
            "library-inspection.json"
        );
        drop(first);
        assert_eq!(pool.reserved_total(), 0);
    }
}

#[test]
fn a_refusal_in_each_phase_releases_the_original_budget() {
    let pool = MemoryPool::new(ScriptedHost::normal());
    let s = session(pool.clone());
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/library-inspection.json");
    let cost = |raw: &str| {
        command_ingress::lease_bytes(
            ingress::prescan(raw.as_bytes()).unwrap(),
            command_ingress::ArgsDecoding::Rebuilt { vec_expansion: 1 },
        )
        .unwrap()
    };
    let request = cost(&packet());
    let working = prices::working(ingress::prescan(FILE.as_bytes()).unwrap()).unwrap();
    for cap in [
        request,
        request + ingress::allocation_envelope(FILE.len() as u64).unwrap(),
        request + working,
    ] {
        pool.configure(64 * 1024 * 1024, cap, false).unwrap();
        let mut held = None;
        let error = s
            .window_with_reply(COMMAND, &packet(), &|_| Ok(Some(path.clone())), &mut held)
            .err().unwrap();
        assert!(error.contains("Memory unavailable"), "{error}");
        assert_eq!(pool.reserved_total(), cap);
        drop(held);
        assert_eq!(pool.reserved_total(), 0);
    }
}

#[test]
fn inspection_preserves_invisible_labels_and_reports_native_whitespace_by_record() {
    let s = session(MemoryPool::new(ScriptedHost::normal()));
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/library-labels.json");
    let inspect =
        |path: &Path| s.window_with_dialog(COMMAND, &packet(), &|_| Ok(Some(path.into())));
    let reply = inspect(&path).unwrap();
    assert_eq!(reply["version"], "\u{feff}");
    assert_eq!(
        reply["content_sha256"],
        "11edbdd9c671a7c08c217fa991b8c0f58fed05883a42e0303485cdf0382596e0"
    );
    let rows = reply["records"].as_array().unwrap();
    assert_eq!(rows.len(), 2);
    assert_eq!(rows[0]["name"], "Robin");
    assert_eq!(rows[0]["family"], "expansion_joint");
    assert_eq!(rows[1]["name"], "\u{feff}");
    assert_eq!(rows[1]["family"], "variable_spring_hanger");
    assert_eq!(rows[1]["values"][0]["source"], "\u{feff}");
    let issues = reply["unreadable"].as_array().unwrap();
    let names: Vec<_> = issues.iter().map(|r| r["name"].as_str().unwrap()).collect();
    assert_eq!(
        names,
        ["Record 3", "\u{85}Pine", "Sora", "\u{feff}\u{feff}"]
    );
    assert!(
        issues[2]["reason"]
            .as_str()
            .unwrap()
            .contains("Missing source")
    );
    for bad in ["\u{85}", "\u{feff}", "\u{85}.\u{feff}", "\u{feff}..\u{85}"] {
        assert!(inspect(Path::new(bad)).unwrap_err().contains("valid name"));
    }
    let dir = Folder(std::env::temp_dir().join(format!("library-labels-{}", std::process::id())));
    fs::create_dir(&dir.0).unwrap();
    let file = dir.0.join("Trial.json");
    fs::write(&file, FILE.replace("Invented trial A", "\u{85}")).unwrap();
    assert!(inspect(&file).unwrap_err().contains("Supply a version"));
    assert_eq!(s.current().0, 2);
}

#[test]
fn nul_in_a_library_identity_cannot_escape_as_a_readable_origin() {
    let pool = MemoryPool::new(ScriptedHost::normal());
    let s = session(pool.clone());
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/library-identity.json");
    let choose = |path: &Path| {
        let result = s.window_with_dialog(COMMAND, &packet(), &|_| Ok(Some(path.into())));
        assert_eq!(pool.reserved_total(), 0);
        result
    };
    let before = s.current().1.stored().to_owned();
    let history = s.window("read_history", &packet()).unwrap();
    let reply = choose(&path).unwrap();
    assert_eq!(reply["file"], "library-identity.json");
    assert_eq!(reply["version"], "release 7");
    assert_eq!(
        reply["content_sha256"],
        "1fec808d58449781b6f85c598e86fcd960245329465219f4dbf5774b8c6fe3d7"
    );
    assert_eq!(reply["records"].as_array().unwrap().len(), 1);
    assert_eq!(reply["records"][0]["name"], "Finch");
    assert_eq!(
        reply["records"][0]["values"][0],
        json!({"field":"wall_thickness","value":0.25,"unit":"in","source":"Gauge\0E","dof":null})
    );
    assert_eq!(
        reply["unreadable"],
        json!([{"name":"Fi\0nch","reason":"A library record name cannot contain NUL"}])
    );
    assert!(!reply.to_string().contains("Other gauge"));
    assert!(
        s.window_with_dialog(COMMAND, &packet(), &|_| Ok(None))
            .unwrap()
            .is_null()
    );
    assert_eq!(pool.reserved_total(), 0);
    let dir =
        Folder(std::env::temp_dir().join(format!("swb-library-identity-{}", std::process::id())));
    fs::create_dir(&dir.0).unwrap();
    let literal = dir.0.join("Literal.json");
    fs::write(
        &literal,
        fs::read_to_string(&path)
            .unwrap()
            .replace(r"\u0000", r"\\u0000"),
    )
    .unwrap();
    let control = choose(&literal).unwrap();
    assert_eq!(
        control["content_sha256"],
        "decec8a4f269753b6e213aea7d028e6a751f7bb58a154eb518f609ed78d62f64"
    );
    assert_eq!(control["unreadable"], json!([]));
    let rows = control["records"].as_array().unwrap();
    assert_eq!(rows.len(), 2);
    for (name, note) in [("Finch", r"Gauge\u0000E"), (r"Fi\u0000nch", "Other gauge")] {
        let row = rows.iter().find(|r| r["name"] == name).unwrap();
        assert_eq!(row["values"][0]["source"], note);
    }
    let invalid = dir.0.join("Bad.json");
    fs::write(&invalid, FILE.replace("Invented trial A", r"A\u0000B")).unwrap();
    let error = choose(&invalid).unwrap_err();
    assert!(error.contains("Bad.json") && error.contains("version") && error.contains("NUL"));
    assert_eq!(s.current().1.stored(), before);
    assert_eq!(s.window("read_history", &packet()).unwrap(), history);
}

#[test]
fn library_diagnostic_captures() {
    let pool = MemoryPool::new(ScriptedHost::normal());
    let s = session(pool.clone());
    let dir = Folder(std::env::temp_dir().join(format!("swb-diagnostics-{}", std::process::id())));
    fs::create_dir(&dir.0).unwrap();
    let open = |file: &str, contents: &str| {
        let path = dir.0.join(file);
        fs::write(&path, contents).unwrap();
        let reply = s.window_with_dialog(COMMAND, &packet(), &|_| Ok(Some(path.clone())));
        assert_eq!(pool.reserved_total(), 0);
        reply
    };
    let mixed = r#"{"version":"Trial","records":{
        "Finch":{"kind":"section","values":{"wall_thickness":{"value":2,"unit":"m\u0000m","source":"Invented"}}},
        "Alder":{"kind":"component","family":"be\u0000nd"},
        "Osprey":{"kind":"section","values":{"wall_\u0000thickness":{"value":2,"unit":"mm","source":"Invented"}}},
        "Pine":{"kind":"component","family":"be\uFEFFnd"},
        "Cedar":{"kind":"component","family":"be\u0085nd"},
        "Elm":{"kind":"component","family":"be\\u0000nd"},
        "Ash":{"kind":"component","family":"invented"}
    }}"#;
    let duplicate = r#"{"version":"Trial","records":{
        "Fi\u0000nch":{},
        "Fi\u0000nch":{}
    }}"#;
    let reply = open("Mixed.json", mixed).unwrap();
    let error = open("DupNul.json", duplicate).unwrap_err();
    let literal = open("Literal.json", &duplicate.replace(r"\u0000", r"\\u0000")).unwrap_err();
    let capture = json!({"reply":reply,"error":error,"literal":literal});
    let panel: Value = serde_json::from_str(include_str!(
        "../../../tests/fixtures/library-diagnostics.json"
    ))
    .unwrap();
    assert_eq!(capture, panel);
}
