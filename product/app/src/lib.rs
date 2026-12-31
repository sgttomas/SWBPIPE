//! The application owns open documents and each solve's input revision.
mod command_ingress;
mod engineering;
mod host_memory;
mod ingress;
mod memory_pool;
mod solve_jobs;

mod names;
mod publication;
mod reply;
pub use reply::Reply;
pub use swbpipe_solve_process::WORKER_FLAG as SOLVE_WORKER_FLAG;

pub fn run_solve_worker() -> i32 {
    swbpipe_solve_process::run_solve_worker(publication::encode)
}
mod capabilities;
mod close_guard;
mod resources;
pub mod rule_gate;
mod self_weight;
mod solve_command;

pub use capabilities::{Argument, Capabilities, Handler, Layer, Service};
pub use close_guard::{CloseDecision, CloseKind, Work};
pub use memory_pool::{MemoryGrant, Reservation};
#[cfg(feature = "scripted-memory")]
pub use memory_pool::ScriptedMemory;
pub use solve_jobs::{SolveBytes, SolveJobRegistry, SolveJobStartReceipt, SolveJobStatusReport};
mod services;
mod session;
#[cfg(feature = "native-smoke")]
pub use session::DocumentChoice;
mod views;
mod wire;
pub use session::{Assistant, Binding, Bindings, Checkpoint, RequestKey, Session};

mod working_pack;
pub use working_pack::{OpenedPackFile, PackOpening, WorkingPack};

mod close_command;
#[cfg(target_os = "macos")]
mod quit_request;
mod command_webview;
#[cfg(feature = "native-smoke")]
mod native_smoke;

use std::sync::OnceLock;
use swbpipe_model_records::model::{
    Attribution, Author, Draft, Model, Origin, Record, definition::MODEL,
};
use tauri::{Emitter, Manager};

pub type Desktop = Session<'static, WorkingPack>;

pub fn blank() -> Model {
    let project = Record {
        id: "project".into(),
        kind: "project".into(),
        fields: Default::default(),
        kept: Vec::new(),
        source: Attribution {
            author: Author::Person,
            origin: Origin::Entered {},
            pending: false,
            confirmation: None,
            note: None,
        },
    };
    Model::from_records(Draft {
        schema_version: MODEL.version.clone(),
        project,
        records: vec![],
    })
    .unwrap()
}

fn desktop(
    catalogue: &'static OnceLock<Capabilities>,
    supplied: Result<Capabilities, String>,
    jobs: Result<SolveJobRegistry, String>,
    bindings: Bindings,
) -> Result<Desktop, String> {
    let list = supplied?;
    catalogue
        .set(list)
        .map_err(|_| "Application already started")?;
    #[cfg(feature = "native-smoke")]
    let initial = native_smoke::opening_model()?;
    #[cfg(not(feature = "native-smoke"))]
    let initial = blank();
    Session::open(
        catalogue.get().unwrap(),
        initial,
        WorkingPack::default(),
        Default::default(),
        jobs?,
        bindings,
    )
}

fn register<R: tauri::Runtime>(builder: tauri::Builder<R>) -> tauri::Builder<R> {
    builder.invoke_handler(command_webview::main_webview_only(
        command_webview::dispatch,
    ))
}

fn disconnect<R: tauri::Runtime>(app: &tauri::AppHandle<R>) {
    app.state::<Desktop>().disconnect();
}

fn attach<R: tauri::Runtime>(
    app: &tauri::AppHandle<R>,
    session: Desktop,
    host: impl FnOnce(Desktop),
) {
    let handle = app.clone();
    session.connect(move |event| {
        #[cfg(feature = "native-smoke")]
        let Some(event) = native_smoke::intercept(&handle, event) else {
            return;
        };
        let _ = handle.emit_to(command_webview::COMMAND_WEBVIEW, "session-change", event);
    });
    app.manage(close_command::Closing::default());
    app.manage(session.clone());
    host(session);
}

#[cfg(not(feature = "native-smoke"))]
use register as install_commands;

#[cfg(feature = "native-smoke")]
fn install_commands(builder: tauri::Builder<tauri::Wry>) -> tauri::Builder<tauri::Wry> {
    let driver: fn(tauri::ipc::Invoke<tauri::Wry>) -> bool = ::tauri::generate_handler![
        native_smoke::native_smoke_choose,
        native_smoke::native_smoke_question,
        native_smoke::native_smoke_press_quit,
        native_smoke::native_smoke_delivery,
        native_smoke::native_smoke_clear_choices,
        native_smoke::native_smoke_plan,
        native_smoke::native_smoke_supplied,
        native_smoke::native_smoke_log,
        native_smoke::native_smoke_pause,
        native_smoke::native_smoke_request_close,
        native_smoke::native_smoke_tool,
        native_smoke::native_smoke_finish
    ];
    native_smoke::install(builder)
        .invoke_handler(command_webview::main_webview_only(move |invoke| {
            if invoke.message.command().starts_with("native_smoke_") {
                driver(invoke)
            } else {
                command_webview::dispatch(invoke)
            }
        }))
}

// Why: The context macro omits the permission file from rustc's cache inputs.
const _: &str = include_str!("../tauri.conf.json");

fn context() -> tauri::Context<tauri::Wry> {
    ::tauri::generate_context!()
}

pub fn run() -> tauri::Result<()> {
    run_with_host(Bindings::new(), |_, _| ())
}

/// Bind host capabilities and give the assistant host the same open session used by the window,
/// with its one grant on the shared memory pool.
pub fn run_with_host(
    bindings: Bindings,
    host: impl FnOnce(Desktop, MemoryGrant) + Send + 'static,
) -> tauri::Result<()> {
    let context = context();
    let installed = Capabilities::from_context(&context);
    let builder = tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .setup(move |app| {
            static CATALOGUE: OnceLock<Capabilities> = OnceLock::new();
            let handle = app.handle().clone();
            let window = app
                .get_webview_window(command_webview::COMMAND_WEBVIEW)
                .unwrap();
            window.on_window_event(move |event| {
                if let tauri::WindowEvent::CloseRequested { api, .. } = event {
                    close_command::request_close(&handle, CloseKind::Window, || {
                        api.prevent_close()
                    });
                }
            });
            let jobs = SolveJobRegistry::native()?;
            let memory = MemoryGrant::new(jobs.pool());
            desktop(&CATALOGUE, installed, Ok(jobs), bindings)
                .map(|session| attach(app.handle(), session, |session| host(session, memory)))?;
            #[cfg(target_os = "macos")]
            quit_request::install(app.handle())?;
            Ok(())
        });
    let builder = install_commands(builder);
    #[cfg(feature = "native-smoke")]
    let context = {
        let mut context = context;
        native_smoke::keep_hidden_page_running(&mut context);
        context
    };
    builder.build(context).map(|application| {
        application.run(|app, event| {
            if let tauri::RunEvent::ExitRequested { ref api, .. } = event {
                close_command::request_close(app, CloseKind::Quit, || api.prevent_exit());
            }
            if let tauri::RunEvent::Exit = event {
                disconnect(app);
            }
        })
    })
}

#[cfg(test)]
extern crate swbpipe_model_records as open_pipe_stress_canonical_json;
mod native_dispatch_tests;
mod native_ledger_tests;
mod native_readings_tests;
mod native_replay_tests;

#[cfg(test)]
#[path = "../../crates/solve-process/tests/support/allocation.rs"]
mod allocation_trial;
