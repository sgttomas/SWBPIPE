use std::io::Write;
use std::process::{Command, Output, Stdio};

fn run(args: &[&str], bytes: &[u8]) -> Output {
    let mut child = Command::new(env!(concat!(
        "CARGO_BIN_EXE_protected_content_lint_",
        "cli"
    )))
    .args(args)
    .stdin(Stdio::piped())
    .stdout(Stdio::piped())
    .stderr(Stdio::piped())
    .spawn()
    .expect("run lint CLI");
    child.stdin.take().unwrap().write_all(bytes).unwrap();
    child.wait_with_output().unwrap()
}

fn frame(bytes: &[u8]) -> Vec<u8> {
    let mut result = (bytes.len() as u64).to_be_bytes().to_vec();
    result.extend_from_slice(bytes);
    result
}

#[test]
fn cli_checks_only_supplied_frames_and_does_not_show_content() {
    let mut bytes = frame("invented UTF-8 ≠ ASCII\r\n".as_bytes());
    bytes.extend(frame(b""));
    bytes.extend(frame(
        concat!(
            "invented\nOPS_SYNTHETIC_",
            "PROTECTED_TABLE\nOPS_SYNTHETIC_",
            "PRIVATE_RULE_PAYLOAD\n",
            "This report is code comp",
            "liant."
        )
        .as_bytes(),
    ));
    bytes.extend(frame(b"0 checked\n"));
    let output = run(&["--repository"], &bytes);
    assert!(output.status.success());
    assert_eq!(output.stdout, b"0 checked\n1 checked\n2 2 protected-standards\n2 3 private-data\n2 4 compliance\n2 checked\n3 checked\n");
    assert!(output.stderr.is_empty());
}

#[test]
fn cli_has_no_file_selection_or_provenance_bypass() {
    for args in [
        &[][..],
        &["--repository", "literal\\backslash.txt"],
        &["--provenance-mode", "external", "selected.txt"],
    ] {
        let output = run(args, &[]);
        assert!(!output.status.success());
        assert!(output.stdout.is_empty());
        assert_eq!(
            output.stderr,
            b"usage: protected_content_lint_cli --repository\n"
        );
    }
}

#[test]
fn cli_refuses_unreadable_frames_without_acknowledging_them() {
    for broken in [
        vec![0; 7],
        u64::MAX.to_be_bytes().to_vec(),
        frame(b"invented")[..12].to_vec(),
        frame(b"invented\xff"),
    ] {
        let mut bytes = frame(b"safe");
        bytes.extend(broken);
        let output = run(&["--repository"], &bytes);
        assert!(!output.status.success());
        assert_eq!(output.stdout, b"0 checked\n");
        assert_eq!(
            output.stderr,
            b"repository lint failed to read a UTF-8 frame or write results\n"
        );
    }
}
