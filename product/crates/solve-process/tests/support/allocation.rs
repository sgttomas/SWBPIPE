//! A panic inside a global allocator can abort the entire test binary during unwinding.
#![cfg(test)]
use std::process::Command;

pub(crate) fn run(name: &str, exercise: fn()) {
    const CHILD: &str = "SWBPIPE_ALLOCATOR_TRIAL";
    if std::env::var(CHILD).as_deref() == Ok(name) {
        exercise();
        println!("Completed allocator check {name}");
    } else {
        let output = Command::new(std::env::current_exe().unwrap())
            .args(["--exact", name, "--nocapture", "--test-threads=1"])
            .env_clear()
            .env(CHILD, name)
            .output()
            .unwrap();
        let stdout = String::from_utf8_lossy(&output.stdout);
        assert!(
            output.status.success()
                && stdout.contains(&format!("Completed allocator check {name}"))
                && stdout.contains("test result: ok. 1 passed"),
            "{name} must complete in the allocator process. {}\n{stdout}\n{}",
            output.status,
            String::from_utf8_lossy(&output.stderr)
        );
    }
}
