//! Invented engineering records and native clients. The worker executable is the actual app.
pub use serde_json::{Value, json};
pub use std::path::{Path, PathBuf};
use std::process::Command;
pub use std::sync::Arc;
pub use swbpipe_app::{
    Assistant, Bindings, Capabilities, CloseDecision, CloseKind, Layer, Session, SolveJobRegistry,
    Work,
};
pub use swbpipe_model_records::model::{Author, Model, Origin};
use swbpipe_solve_process::{WORKER_FLAG, WorkerLauncher};

pub fn root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
}

pub fn operations() -> &'static open_pipe_stress_operation_applier::editor::Catalogue {
    use open_pipe_stress_operation_applier::editor::Catalogue;
    static LIST: std::sync::LazyLock<Catalogue> = std::sync::LazyLock::new(|| {
        Catalogue::discover(&root().join("../crates/operations/declarations")).unwrap()
    });
    &LIST
}

pub fn catalogue() -> Capabilities {
    Capabilities::discover(
        &root().join("../crates/operations/declarations"),
        &root().join("services"),
        &root().join("../crates/results/kinds"),
    )
    .unwrap()
}

pub struct Executable;
impl WorkerLauncher for Executable {
    fn command(&self) -> std::io::Result<Command> {
        let app = env!("CARGO_BIN_EXE_swbpipe-app");
        let mut cmd = match std::env::var_os("SWBPIPE_TEST_OBSERVE_WORKERS") {
            Some(folder) => {
                let mut launch = Command::new(Path::new(&folder).join("observe-worker"));
                launch.arg(folder).arg(app);
                launch
            }
            None => Command::new(app),
        };
        cmd.arg(WORKER_FLAG).env_clear();
        Ok(cmd)
    }
}

pub fn jobs() -> SolveJobRegistry {
    SolveJobRegistry::native()
        .unwrap()
        .process(Arc::new(Executable))
}

pub fn start(list: &Capabilities, model: Model) -> Session<'_, ()> {
    Session::open(
        list,
        model,
        (),
        Default::default(),
        jobs(),
        Bindings::default(),
    )
    .unwrap()
}

use swbpipe_app::blank;
mod example;
mod solve_wait;
pub use example::*;
pub use solve_wait::wait_for_job;

pub fn command<D: open_pipe_stress_operation_applier::editor::Document + serde::Serialize>(
    session: &Session<'_, D>,
    who: Option<&Assistant<'_, D>>,
    name: &str,
    input: &Value,
) -> Result<Value, String> {
    let wire = input.to_string();
    match who {
        Some(actor) => actor.call(name, &wire),
        None => session.window(name, &wire),
    }
}

pub fn apply<D: open_pipe_stress_operation_applier::editor::Document + serde::Serialize>(
    session: &Session<'_, D>,
    who: Option<&Assistant<'_, D>>,
    step: Value,
    revision: u64,
) -> Result<Value, String> {
    command(
        session,
        who,
        step["operation"].as_str().unwrap(),
        &request(step["arguments"].clone(), revision),
    )
}

pub fn change_force(y: f64) -> Value {
    json!({"operation":"update_load","id":"edit-force","arguments":{"target":"pull","values":{"force_y":q(y,"N")}}})
}
