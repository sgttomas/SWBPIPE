//! Observe application messages in the fixture's private test installation.
use serde_json::{Value, json};
use std::{fs::OpenOptions, io::Write, path::PathBuf, sync::Mutex};

static SERIAL: Mutex<()> = Mutex::new(());

pub fn record(message: Value) {
    let _lock = SERIAL.lock().unwrap();
    let path = PathBuf::from(std::env::var_os("SWBPIPE_NATIVE_SMOKE_REPORT").unwrap())
        .with_file_name("transfers.jsonl");
    let mut stream = OpenOptions::new()
        .create(true)
        .append(true)
        .open(path)
        .unwrap();
    writeln!(stream, "{message}").unwrap();
}

pub fn window<R: tauri::Runtime>(
    invocation: &tauri::ipc::Invoke<R>,
    reply: &Result<crate::Reply, String>,
) {
    let input = match invocation.message.payload() {
        tauri::ipc::InvokeBody::Raw(raw) => serde_json::from_slice::<Value>(raw).unwrap(),
        tauri::ipc::InvokeBody::Json(value) => value.clone(),
    };
    record(
        json!({"layer":"window","command":invocation.message.command(),"input":input,"reply":reply}),
    );
}

pub fn tool(name: &str, input: &str, reply: &Result<crate::Reply, String>) {
    let arguments = serde_json::from_str::<Value>(input).unwrap();
    record(json!({"layer":"assistant","command":name,"input":arguments,"reply":reply}));
}
