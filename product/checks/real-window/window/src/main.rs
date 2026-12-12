//! A window built only to check the real-window runner: a stored count, a button that adds one,
//! and the identity of the process showing them.

use std::fs;
use std::io::{ErrorKind, Write};
use std::path::PathBuf;

#[cfg(feature = "real-window")]
mod hook;

fn store() -> Result<PathBuf, String> {
    let home = std::env::var_os("HOME").ok_or("HOME is not set")?;
    Ok(PathBuf::from(home).join(".real-window-check").join("count"))
}

#[tauri::command]
fn load_count() -> Result<u64, String> {
    match fs::read_to_string(store()?) {
        Ok(text) => text.trim().parse().map_err(|error| format!("stored count: {error}")),
        Err(error) if error.kind() == ErrorKind::NotFound => Ok(0),
        Err(error) => Err(error.to_string()),
    }
}

#[tauri::command]
fn save_count(count: u64) -> Result<(), String> {
    let path = store()?;
    let folder = path.parent().ok_or("store has no folder")?;
    fs::create_dir_all(folder).map_err(|error| error.to_string())?;
    let partial = folder.join("count.partial");
    let mut file = fs::File::create(&partial).map_err(|error| error.to_string())?;
    file.write_all(count.to_string().as_bytes()).map_err(|error| error.to_string())?;
    // Why: a count must survive the process being killed straight after the click that changed it.
    file.sync_all().map_err(|error| error.to_string())?;
    fs::rename(&partial, &path).map_err(|error| error.to_string())
}

#[tauri::command]
fn process_id() -> u32 {
    std::process::id()
}

fn main() {
    let builder = tauri::Builder::default();
    #[cfg(not(feature = "real-window"))]
    let builder = builder.invoke_handler(tauri::generate_handler![load_count, save_count, process_id]);
    #[cfg(feature = "real-window")]
    let builder = hook::attach(builder.invoke_handler(tauri::generate_handler![
        load_count,
        save_count,
        process_id,
        hook::native_smoke_plan,
        hook::native_smoke_finish
    ]));
    if let Err(error) = builder.run(tauri::generate_context!()) {
        eprintln!("real-window check window: {error}");
        std::process::exit(1);
    }
}
