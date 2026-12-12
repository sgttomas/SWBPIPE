//! The test-only hook, in the earlier application's form: once the page has loaded, evaluate the
//! script named by `SWBPIPE_NATIVE_SMOKE_DRIVER` in the window's own webview, hand it the JSON of
//! `SWBPIPE_NATIVE_SMOKE_PLAN`, and write the report it returns to `SWBPIPE_NATIVE_SMOKE_REPORT`.

use std::fs;
use std::io::Write;
use std::sync::atomic::{AtomicBool, Ordering};

use tauri::webview::PageLoadEvent;
use tauri::{AppHandle, Builder, Wry};

static STARTED: AtomicBool = AtomicBool::new(false);

pub fn attach(builder: Builder<Wry>) -> Builder<Wry> {
    builder.on_page_load(|webview, payload| {
        if payload.event() != PageLoadEvent::Finished || STARTED.swap(true, Ordering::SeqCst) {
            return;
        }
        let Ok(driver) = std::env::var("SWBPIPE_NATIVE_SMOKE_DRIVER") else {
            eprintln!("[real-window] SWBPIPE_NATIVE_SMOKE_DRIVER unset; no driver started");
            return;
        };
        match fs::read_to_string(&driver) {
            Ok(script) => {
                if let Err(error) = webview.eval(&script) {
                    eprintln!("[real-window] driver eval failed: {error}");
                }
            }
            Err(error) => eprintln!("[real-window] {driver}: {error}"),
        }
    })
}

#[tauri::command]
pub fn native_smoke_plan() -> Result<serde_json::Value, String> {
    let text = std::env::var("SWBPIPE_NATIVE_SMOKE_PLAN").map_err(|_| "SWBPIPE_NATIVE_SMOKE_PLAN unset".to_owned())?;
    serde_json::from_str(&text).map_err(|error| error.to_string())
}

#[tauri::command]
pub fn native_smoke_finish(app: AppHandle, report: serde_json::Value, hold: Option<bool>) -> Result<(), String> {
    let path = std::env::var("SWBPIPE_NATIVE_SMOKE_REPORT").map_err(|_| "SWBPIPE_NATIVE_SMOKE_REPORT unset".to_owned())?;
    let text = serde_json::to_string_pretty(&report).map_err(|error| error.to_string())?;
    let partial = format!("{path}.partial");
    let mut file = fs::File::create(&partial).map_err(|error| format!("{partial}: {error}"))?;
    file.write_all(text.as_bytes()).map_err(|error| error.to_string())?;
    // Why: a report written just before a forced kill must already be on disk when the runner reads it.
    file.sync_all().map_err(|error| error.to_string())?;
    fs::rename(&partial, &path).map_err(|error| format!("{path}: {error}"))?;
    if hold != Some(true) {
        app.exit(0);
    }
    Ok(())
}
