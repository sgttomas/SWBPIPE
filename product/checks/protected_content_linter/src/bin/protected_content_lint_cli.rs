//! Check exactly the UTF-8 repository inputs supplied by the caller.
//! Each frame starts with an unsigned 64-bit big-endian byte length.
//! The caller checks the zero-based completion indices against its input
//! list and refuses any finding. Output never includes input text or paths.

use open_pipe_stress_protected_content_linter::repository_findings;
use std::env;
use std::io::{self, BufRead, Read, Write};
use std::process::ExitCode;

fn scan(mut input: impl BufRead, mut output: impl Write) -> io::Result<()> {
    let mut index = 0_u64;
    while !input.fill_buf()?.is_empty() {
        let mut header = [0; 8];
        input.read_exact(&mut header)?;
        let length = u64::from_be_bytes(header);
        let mut text = String::new();
        let mut frame = input.by_ref().take(length);
        frame.read_to_string(&mut text)?;
        if frame.limit() != 0 {
            return Err(io::ErrorKind::UnexpectedEof.into());
        }

        for (line, kind) in repository_findings(&text) {
            writeln!(output, "{index} {line} {kind}")?;
        }
        writeln!(output, "{index} checked")?;
        index += 1;
    }
    output.flush()
}

fn main() -> ExitCode {
    if !env::args_os().skip(1).eq(["--repository"]) {
        eprintln!("usage: protected_content_lint_cli --repository");
        return ExitCode::from(2);
    }
    if scan(io::stdin().lock(), io::stdout().lock()).is_err() {
        eprintln!("repository lint failed to read a UTF-8 frame or write results");
        return ExitCode::from(2);
    }
    ExitCode::SUCCESS
}
