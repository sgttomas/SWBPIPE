use std::process::Command;

#[test]
fn pressure_sum_stops_on_the_first_failure_and_rounds_only_after_exhaustion() {
    let status = Command::new("python3")
        .args(["-B", "verification/pressure.py", "--wrapper-only"])
        .status()
        .expect("run the pressure wrapper and instrumented disposable copy");
    assert!(status.success());
}
