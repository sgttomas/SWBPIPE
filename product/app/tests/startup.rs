//! Test the executable Cargo actually produced with and without the window driver.
use std::path::Path;
use std::process::Command;

#[test]
fn only_the_explicit_smoke_build_contains_the_hook_and_accepts_a_driver() {
    let test = Path::new(env!("CARGO_MANIFEST_DIR")).join("../checks/native_launch.mjs");
    let mode = if cfg!(feature = "native-smoke") {
        "native-smoke"
    } else {
        "default"
    };
    let result = Command::new("node")
        .arg(test)
        .arg(env!("CARGO_BIN_EXE_swbpipe-app"))
        .arg(mode)
        .status()
        .unwrap();
    assert!(result.success());
}
