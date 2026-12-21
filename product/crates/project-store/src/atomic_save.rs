//! Same-folder temporary file, full write, flush, file sync, rename and bounded folder sync.
use serde::Serialize;
use std::{
    fmt,
    fs::{self, File, OpenOptions},
    io::{self, Write},
    path::{Path, PathBuf},
    sync::{
        atomic::{AtomicBool, Ordering},
        mpsc,
    },
    thread,
    time::Duration,
};

const DIRECTORY_SYNC_TIMEOUT: Duration = Duration::from_secs(2);
static SYNCING: AtomicBool = AtomicBool::new(false);

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Durability {
    Synced,
    Uncertain,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Stage {
    Destination,
    Create,
    Write,
    Flush,
    FileSync,
    Rename,
}

#[derive(Debug)]
pub struct AtomicSaveError {
    pub stage: Stage,
    pub cause: io::Error,
    pub cleanup: Option<io::Error>,
}

impl fmt::Display for AtomicSaveError {
    fn fmt(&self, out: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            out,
            "Could not save the model at {:?}. {}",
            self.stage, self.cause
        )?;
        if let Some(problem) = &self.cleanup {
            write!(out, " Temporary file cleanup failed. {problem}")?;
        }
        Ok(())
    }
}

fn failure(stage: Stage, cause: io::Error) -> AtomicSaveError {
    AtomicSaveError {
        stage,
        cause,
        cleanup: None,
    }
}

type Job = Box<dyn FnOnce() + Send>;
type Spawn = fn(Job) -> io::Result<()>;

fn launch(job: Job) -> io::Result<()> {
    #[cfg(test)]
    if let Some(held) = tests::HOLD_NEXT_SYNC.take() {
        held.send(job).unwrap();
        return Ok(());
    }
    thread::Builder::new().spawn(job).map(drop)
}

struct ActiveWorker(&'static AtomicBool);
impl Drop for ActiveWorker {
    fn drop(&mut self) {
        self.0.store(false, Ordering::Release);
    }
}

fn run_directory_sync_guarded(
    active: &'static AtomicBool,
    timeout: Duration,
    spawn: Spawn,
    operation: impl FnOnce() -> io::Result<()> + Send + 'static,
) -> io::Result<()> {
    if active.swap(true, Ordering::AcqRel) {
        return Err(io::ErrorKind::WouldBlock.into());
    }
    let guard = ActiveWorker(active);
    let (sender, receiver) = mpsc::channel();
    spawn(Box::new(move || {
        let result = operation();
        drop(guard);
        let _ = sender.send(result);
    }))?;
    match receiver.recv_timeout(timeout) {
        Ok(result) => result,
        Err(mpsc::RecvTimeoutError::Timeout) => Err(io::ErrorKind::TimedOut.into()),
        Err(mpsc::RecvTimeoutError::Disconnected) => Err(io::ErrorKind::BrokenPipe.into()),
    }
}

fn sync_parent_directory_bounded(parent: &Path) -> io::Result<()> {
    let owned_parent = parent.to_path_buf();
    run_directory_sync_guarded(&SYNCING, DIRECTORY_SYNC_TIMEOUT, launch, move || {
        File::open(owned_parent).and_then(|directory| directory.sync_all())
    })
}

pub(crate) trait AtomicSaveIo {
    fn inspect(&mut self, destination: &Path) -> io::Result<fs::Metadata> {
        fs::symlink_metadata(destination)
    }
    fn nonce(&mut self, bytes: &mut [u8]) -> Result<(), getrandom::Error> {
        getrandom::fill(bytes)
    }
    fn create(&mut self, temp: &Path) -> io::Result<File> {
        OpenOptions::new().write(true).create_new(true).open(temp)
    }
    fn write_all(&mut self, temp: &mut File, bytes: &[u8]) -> io::Result<()> {
        temp.write_all(bytes)
    }
    fn flush(&mut self, temp: &mut File) -> io::Result<()> {
        temp.flush()
    }
    fn sync_temp(&mut self, temp: &File) -> io::Result<()> {
        temp.sync_all()
    }
    fn rename(&mut self, source: &Path, destination: &Path) -> io::Result<()> {
        fs::rename(source, destination)
    }
    fn cleanup_temp(&mut self, temp_path: &Path) -> io::Result<()> {
        fs::remove_file(temp_path)
    }
    fn sync_parent(&mut self, parent: &Path) -> io::Result<()> {
        sync_parent_directory_bounded(parent)
    }
}

pub(crate) struct SystemAtomicSaveIo;
impl AtomicSaveIo for SystemAtomicSaveIo {}

fn validate_destination<'a>(
    destination: &'a Path,
    operations: &mut impl AtomicSaveIo,
) -> io::Result<(&'a Path, bool)> {
    let parent = destination.parent().ok_or(io::ErrorKind::InvalidInput)?;
    if !operations.inspect(parent)?.is_dir() {
        return Err(io::ErrorKind::NotADirectory.into());
    }
    let replaced = match operations.inspect(destination) {
        Ok(metadata) if metadata.is_file() => true,
        Ok(_) => return Err(io::Error::other("Choose a regular file.")),
        Err(error) if error.kind() == io::ErrorKind::NotFound => false,
        Err(error) => return Err(error),
    };
    Ok((parent, replaced))
}

fn create_temp(
    parent: &Path,
    destination: &Path,
    operations: &mut impl AtomicSaveIo,
) -> io::Result<(PathBuf, File)> {
    for _ in 0..128 {
        let mut token_bytes = <[u8; 16]>::default();
        operations
            .nonce(&mut token_bytes)
            .map_err(|e| io::Error::other(e.to_string()))?;
        let token = u128::from_be_bytes(token_bytes);
        let path = parent.join(format!(".swbpipe-{token:032x}.tmp"));
        if path == destination {
            continue;
        }
        match operations.create(&path) {
            Ok(file) => return Ok((path, file)),
            Err(error) if error.kind() == io::ErrorKind::AlreadyExists => continue,
            Err(error) => return Err(error),
        }
    }
    Err(io::ErrorKind::AlreadyExists.into())
}

pub(crate) fn write(
    destination: &Path,
    bytes: &[u8],
    operations: &mut impl AtomicSaveIo,
    log: &mut impl Write,
) -> Result<(bool, Durability), AtomicSaveError> {
    let (parent, replaced) = validate_destination(destination, operations)
        .map_err(|error| failure(Stage::Destination, error))?;
    let (path, mut file) = create_temp(parent, destination, operations)
        .map_err(|error| failure(Stage::Create, error))?;
    let result = operations
        .write_all(&mut file, bytes)
        .map_err(|error| failure(Stage::Write, error))
        .and_then(|_| {
            operations
                .flush(&mut file)
                .map_err(|error| failure(Stage::Flush, error))
        })
        .and_then(|_| {
            operations
                .sync_temp(&file)
                .map_err(|error| failure(Stage::FileSync, error))
        });
    drop(file);
    let result = result.and_then(|_| {
        operations
            .rename(&path, destination)
            .map_err(|error| failure(Stage::Rename, error))
    });
    if let Err(mut error) = result {
        error.cleanup = operations.cleanup_temp(&path).err();
        return Err(error);
    }
    // Why: The rename already committed the new file. A folder sync cannot undo it.
    let durability = match operations.sync_parent(parent) {
        Ok(()) => Durability::Synced,
        Err(error) => {
            let _ = writeln!(
                log,
                "Model saved. Directory sync incomplete ({:?}).",
                error.kind()
            );
            Durability::Uncertain
        }
    };
    Ok((replaced, durability))
}

#[cfg(test)]
mod tests;
