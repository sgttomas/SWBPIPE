//! Stream to the project store's private stage and admit either possible receipt before placement.
use crate::{Reply, services::Choice};
use serde_json::Value;
use std::io::{self, Write};
use std::sync::atomic::{AtomicBool, Ordering};
use swbpipe_project_store::{AtomicSaveError, Durability, NewFile, Stage};

#[derive(Default)]
pub(crate) struct SaveAdmission(AtomicBool);

struct Permit<'a>(&'a AtomicBool);

impl SaveAdmission {
    fn admit(&self) -> Result<Permit<'_>, String> {
        self.0
            .compare_exchange(false, true, Ordering::AcqRel, Ordering::Acquire)
            .map(|_| Permit(&self.0))
            .map_err(|_| "A result save is already in progress".into())
    }
}

impl Drop for Permit<'_> {
    fn drop(&mut self) {
        self.0.store(false, Ordering::Release);
    }
}

pub(super) const MAX_CHUNK_BYTES: usize = 4 << 20;
// Why: The window checks the byte count as a safe integer before it can report success.
const MAX_EXACT_BYTES: u64 = (1 << 53) - 1;

struct Chunked<'a>(&'a mut dyn Write);

impl Write for Chunked<'_> {
    fn write(&mut self, bytes: &[u8]) -> io::Result<usize> {
        self.0.write(&bytes[..bytes.len().min(MAX_CHUNK_BYTES)])
    }

    fn flush(&mut self) -> io::Result<()> {
        self.0.flush()
    }
}

fn refusal(error: AtomicSaveError) -> String {
    // Why: An exhausted private stage name does not mean the chosen name is occupied.
    if matches!(error.stage, Stage::Destination | Stage::Rename)
        && error.cause.kind() == io::ErrorKind::AlreadyExists
        && error.cleanup.is_none()
    {
        return "Choose a new file name. The existing file is unchanged.".into();
    }
    if matches!(error.stage, Stage::Destination | Stage::Create)
        && error.cause.kind() == io::ErrorKind::NotFound
        && error.cleanup.is_none()
    {
        return "Local result save did not complete. CREATE_NEW_FAILED (cleanup not_needed)".into();
    }
    error.to_string()
}

struct Receipts {
    synced: Reply,
    uncertain: Reply,
}

impl Receipts {
    fn placed(self, status: Durability) -> Reply {
        match status {
            Durability::Synced => self.synced,
            Durability::Uncertain => self.uncertain,
        }
    }
}

pub(crate) fn save_staged(
    admission: &SaveAdmission,
    choose: impl FnOnce() -> Choice,
    rows: usize,
    fill: impl FnOnce(&mut dyn Write) -> Result<usize, String>,
    receipt: impl Fn(&str, u64, Durability) -> Result<Reply, String>,
) -> Result<Reply, String> {
    let _permit = admission.admit()?;
    let Some(path) = choose()? else {
        return Ok(Value::Null.into());
    };
    if !path.is_absolute() {
        return Err("Use Save As to choose a new CSV file.".into());
    }
    let name = path
        .file_name()
        .and_then(|s| s.to_str())
        .filter(|s| !s.trim().is_empty())
        .ok_or("Choose a new file name for the CSV.")?;
    let target = NewFile::choose(&path).map_err(refusal)?;
    let (replies, _, durability) = target
        .publish(
            MAX_EXACT_BYTES,
            |writer| {
                let count = fill(&mut Chunked(writer)).map_err(io::Error::other)?;
                if count != rows {
                    return Err(io::Error::other(
                        "The CSV row count does not match the selection.",
                    ));
                }
                Ok(())
            },
            |(), bytes, _| {
                if bytes == 0 {
                    return Err(io::Error::other("The CSV is empty."));
                }
                let prepare = |status| {
                    let reply = receipt(name, bytes, status).map_err(io::Error::other)?;
                    let body = reply.value();
                    let expected = match status {
                        Durability::Synced => "synced",
                        Durability::Uncertain => "uncertain",
                    };
                    if !reply.prepared_for_window()
                        || body["outcome"] != "saved"
                        || body["file_name"] != name
                        || body["rows"] != rows
                        || body["byte_count"] != bytes
                        || body["durability"] != expected
                    {
                        return Err(io::Error::other("The CSV receipt was not admitted."));
                    }
                    Ok(reply)
                };
                Ok(Receipts {
                    synced: prepare(Durability::Synced)?,
                    uncertain: prepare(Durability::Uncertain)?,
                })
            },
        )
        .map_err(refusal)?;
    Ok(replies.placed(durability))
}

#[cfg(test)]
#[path = "staged_csv_tests.rs"]
mod tests;
