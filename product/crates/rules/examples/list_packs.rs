//! List rule packs and candidates for review at the current commit.

#[path = "list_packs/population.rs"]
mod population;

use population::{Finding, inspect};
use serde_json::json;
use std::error::Error;
use std::io::{self, BufRead, BufReader, Read, Write};
use std::process::{Command, Stdio};

type Result<T> = std::result::Result<T, Box<dyn Error>>;

fn git() -> Command {
    let mut command = Command::new("git");
    command.current_dir(env!("CARGO_MANIFEST_DIR"));
    command
}

fn output(arguments: &[&str]) -> Result<Vec<u8>> {
    let result = git().args(arguments).output()?;
    if !result.status.success() {
        return Err(String::from_utf8_lossy(&result.stderr).into_owned().into());
    }
    Ok(result.stdout)
}

fn main() -> Result<()> {
    let revision = String::from_utf8(output(&["rev-parse", "--verify", "HEAD"])?)?;
    let head = revision.trim();
    let tree = output(&["ls-tree", "-rz", "--full-tree", head])?;
    // Why: Read the exact tracked bytes, including links as blobs, without following paths into the working tree.
    let mut git = git()
        .args(["cat-file", "--batch"])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()?;
    let mut input = git.stdin.take().unwrap();
    let mut reader = BufReader::new(git.stdout.take().unwrap());
    let mut out = io::stdout().lock();
    let (mut files, mut packs, mut candidates) = (0, 0, 0);
    let mut bytes = Vec::new();
    let scan = (|| -> Result<()> {
        for entry in tree.split(|b| *b == 0).filter(|entry| !entry.is_empty()) {
            let (info, path) = std::str::from_utf8(entry)?
                .split_once('\t')
                .ok_or("Missing tracked path")?;
            let mut fields = info.split_ascii_whitespace();
            if fields.nth(1) != Some("blob") {
                return Err(format!("Cannot examine {path:?} as a file").into());
            }
            let id = fields.next().ok_or("Missing object ID")?;
            writeln!(input, "{id}")?;
            let mut header = String::new();
            reader.read_line(&mut header)?;
            let length = header
                .trim_end()
                .strip_prefix(&format!("{id} blob "))
                .ok_or("Missing Git blob")?
                .parse()?;
            bytes.resize(length, 0);
            reader.read_exact(&mut bytes)?;
            let mut newline = [0];
            reader.read_exact(&mut newline)?;
            if newline != [b'\n'] {
                return Err("Invalid Git blob boundary".into());
            }
            files += 1;
            let name = path.rsplit('/').next().unwrap();
            if let Some(finding) = inspect(name, &bytes) {
                match finding {
                    Finding::Pack => packs += 1,
                    Finding::Candidate { .. } => candidates += 1,
                }
                writeln!(out, "{}", json!({"path": path, "finding": finding}))?;
            }
        }
        Ok(())
    })();
    drop(input);
    drop(reader);
    let status = git.wait()?;
    scan?;
    if !status.success() || files == 0 {
        return Err("Incomplete Git population".into());
    }
    writeln!(
        out,
        "{}",
        json!({"head":head, "files":files, "packs":packs, "candidates":candidates})
    )?;
    Ok(())
}
