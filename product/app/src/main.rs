//! The worker entry runs before the desktop runtime starts.
#![deny(unsafe_code)]

fn main() -> tauri::Result<()> {
    if std::env::args_os().nth(1).as_deref()
        == Some(std::ffi::OsStr::new(swbpipe_app::SOLVE_WORKER_FLAG))
    {
        std::process::exit(swbpipe_app::run_solve_worker());
    }
    swbpipe_app::run()
}
