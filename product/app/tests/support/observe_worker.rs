//! The file observer attaches to this test process before it becomes the worker.
#![deny(unsafe_code)]
use std::os::unix::process::CommandExt;
use std::path::PathBuf;
use std::process::Command;
use std::time::{Duration, Instant};

fn main() -> std::io::Result<()> {
    let mut args = std::env::args_os().skip(1);
    let folder = PathBuf::from(args.next().unwrap());
    let mut worker = Command::new(args.next().unwrap());
    worker.args(args);
    let signal = folder.join(std::process::id().to_string());
    std::fs::File::create_new(signal.with_extension("waiting"))?;
    let deadline = Instant::now() + Duration::from_secs(18);
    while !signal.with_extension("ready").try_exists()? {
        if Instant::now() >= deadline {
            return Err(std::io::ErrorKind::TimedOut.into());
        }
        std::thread::sleep(Duration::from_millis(20));
    }
    // Why: Preserve the actual parent's pid, the protocol pipes and the observer's target pid.
    Err(worker.exec())
}
