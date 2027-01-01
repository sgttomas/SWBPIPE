//! Private staging, full write, flush, file sync, exclusive placement and bounded folder sync.
mod new_file;
pub use new_file::NewFile;
pub(crate) use new_file::{Pinned, require_new};
use serde::Serialize;
#[cfg(unix)]
use std::os::unix::fs::{MetadataExt, OpenOptionsExt, PermissionsExt};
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
    Permissions,
    FileSync,
    Reopen,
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
        out.write_str("Could not save the file. ")?;
        match self.cause.kind() {
            // Why: Only macOS gives a code. Our own refusals already say what to do.
            _ if self.cause.raw_os_error().is_none() => write!(out, "{}", self.cause),
            io::ErrorKind::PermissionDenied => {
                write!(
                    out,
                    "macOS does not allow writing here. Choose another folder."
                )
            }
            io::ErrorKind::ReadOnlyFilesystem => {
                write!(out, "This disk is read-only. Choose another disk.")
            }
            io::ErrorKind::NotFound => {
                write!(
                    out,
                    "This folder is no longer there. Choose another folder."
                )
            }
            io::ErrorKind::StorageFull | io::ErrorKind::QuotaExceeded => {
                write!(
                    out,
                    "The disk is full. Free some space or choose another disk."
                )
            }
            _ => write!(out, "The file could not be written. {}", self.cause),
        }?;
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

#[cfg(target_os = "macos")]
fn check_access_list(file: &File) -> io::Result<()> {
    use std::os::fd::AsRawFd;

    let mut request = libc::attrlist {
        bitmapcount: libc::ATTR_BIT_MAP_COUNT,
        reserved: 0,
        commonattr: libc::ATTR_CMN_EXTENDED_SECURITY,
        volattr: 0,
        dirattr: 0,
        fileattr: 0,
        forkattr: 0,
    };
    // Why: Darwin reports the required length and the ACL reference even when the payload does not fit.
    #[repr(C)]
    struct Header {
        length: u32,
        acl: libc::attrreference_t,
    }
    let mut header = Header {
        length: 0,
        acl: libc::attrreference_t {
            attr_dataoffset: 0,
            attr_length: 0,
        },
    };
    let size = size_of::<Header>();
    // Why: Both structures are live for the call. The kernel receives exactly the writable header size.
    let status = unsafe {
        libc::fgetattrlist(
            file.as_raw_fd(),
            std::ptr::from_mut(&mut request).cast(),
            std::ptr::from_mut(&mut header).cast(),
            size,
            0,
        )
    };
    if status != 0 {
        return Err(io::Error::last_os_error());
    }
    if header.length as usize != size || header.acl.attr_length != 0 {
        return Err(io::Error::new(
            io::ErrorKind::PermissionDenied,
            "Cannot preserve this access control list. Choose a new file in a private folder.",
        ));
    }
    Ok(())
}

#[cfg(unix)]
fn replacement_permissions(
    prior: &fs::Metadata,
    owner: u32,
    group: u32,
) -> io::Result<fs::Permissions> {
    let access = prior.mode() & 0o666;
    // Why: A different group can give the old group access through the other-user bits.
    if prior.uid() != owner || (prior.gid() != group && access & 0o066 != 0) {
        return Err(io::Error::new(
            io::ErrorKind::PermissionDenied,
            "Cannot preserve the model's owner or group. Choose another file.",
        ));
    }
    Ok(fs::Permissions::from_mode(access))
}

pub(crate) trait AtomicSaveIo {
    fn pin(&mut self, _: &Path) -> io::Result<()> {
        Ok(())
    }
    fn create_stage(&mut self, path: &Path) -> io::Result<(PathBuf, File)> {
        Ok((path.to_owned(), self.create(path)?))
    }
    fn remove_folder(&mut self) -> io::Result<()> {
        Ok(())
    }
    fn created(&mut self, _: &File) -> io::Result<()> {
        Ok(())
    }
    fn close(&mut self, file: File) -> io::Result<()> {
        drop(file);
        Ok(())
    }
    fn inspect(&mut self, destination: &Path) -> io::Result<fs::Metadata> {
        fs::symlink_metadata(destination)
    }
    fn nonce(&mut self, bytes: &mut [u8]) -> Result<(), getrandom::Error> {
        getrandom::fill(bytes)
    }
    fn create(&mut self, temp: &Path) -> io::Result<File> {
        let mut options = OpenOptions::new();
        // Why: The first byte of a private model must already be private.
        #[cfg(unix)]
        options.mode(0o600);
        options.write(true).create_new(true).open(temp)
    }
    fn write_all(&mut self, temp: &mut File, bytes: &[u8]) -> io::Result<()> {
        #[cfg(test)]
        if tests::SHORT_MODEL_WRITE.take() {
            return temp.write_all(&bytes[..bytes.len() / 2]);
        }
        temp.write_all(bytes)
    }
    fn model_reader(&mut self, path: &Path) -> io::Result<impl io::Read> {
        File::open(path)
    }
    fn filled(&mut self, _: &Path) -> io::Result<()> {
        Ok(())
    }
    fn flush(&mut self, temp: &mut File) -> io::Result<()> {
        temp.flush()
    }
    fn permissions(&mut self, temp: &File, prior: Option<&fs::Metadata>) -> io::Result<()> {
        let Some(prior) = prior else { return Ok(()) };
        #[cfg(unix)]
        {
            let new = temp.metadata()?;
            temp.set_permissions(replacement_permissions(prior, new.uid(), new.gid())?)
        }
        #[cfg(not(unix))]
        temp.set_permissions(prior.permissions())
    }
    fn sync_temp(&mut self, temp: &File) -> io::Result<()> {
        temp.sync_all()
    }
    fn rename(&mut self, source: &Path, destination: &Path, replace: bool) -> io::Result<()> {
        if replace {
            Err(new_file::occupied())
        } else {
            place_new(source, destination)
        }
    }
    fn cleanup_temp(&mut self, temp_path: &Path) -> io::Result<()> {
        fs::remove_file(temp_path)
    }
    fn sync_parent(&mut self, parent: &Path) -> io::Result<()> {
        sync_parent_directory_bounded(parent)
    }
}

// Why: A new name can become occupied even after the final check.
#[cfg(target_os = "macos")]
pub(super) fn place_new(source: &Path, destination: &Path) -> io::Result<()> {
    use std::{ffi::CString, os::unix::ffi::OsStrExt};
    let from = CString::new(source.as_os_str().as_bytes())?;
    let to = CString::new(destination.as_os_str().as_bytes())?;
    // Why: Both terminated paths stay live until the exclusive rename returns.
    if unsafe { libc::renamex_np(from.as_ptr(), to.as_ptr(), libc::RENAME_EXCL) } == 0 {
        return Ok(());
    }
    let error = io::Error::last_os_error();
    if error.kind() == io::ErrorKind::AlreadyExists {
        return Err(io::Error::new(
            error.kind(),
            "Another file appeared here. Use Save As and choose a new name.",
        ));
    }
    Err(error)
}

#[cfg(not(target_os = "macos"))]
pub(super) fn place_new(source: &Path, destination: &Path) -> io::Result<()> {
    fs::hard_link(source, destination)?;
    // Why: The new name is already committed even if the extra link cannot be removed.
    if let Err(error) = fs::remove_file(source) {
        let _ = writeln!(
            io::stderr(),
            "File saved. Temporary link cleanup failed ({:?}).",
            error.kind()
        );
    }
    Ok(())
}

#[cfg(test)]
pub(crate) struct SystemAtomicSaveIo;
#[cfg(test)]
impl AtomicSaveIo for SystemAtomicSaveIo {}

fn validate_destination<'a>(
    destination: &'a Path,
    operations: &mut impl AtomicSaveIo,
) -> io::Result<(&'a Path, Option<fs::Metadata>)> {
    let parent = destination.parent().ok_or(io::ErrorKind::InvalidInput)?;
    if !operations.inspect(parent)?.is_dir() {
        return Err(io::ErrorKind::NotADirectory.into());
    }
    let prior = match operations.inspect(destination) {
        Ok(metadata) if metadata.is_file() => {
            #[cfg(unix)]
            let read_only = metadata.mode() & 0o200 == 0;
            #[cfg(not(unix))]
            let read_only = metadata.permissions().readonly();
            if read_only {
                return Err(io::Error::new(
                    io::ErrorKind::PermissionDenied,
                    "The selected file is read-only. Choose another file.",
                ));
            }
            #[cfg(target_os = "macos")]
            {
                let existing = File::options()
                    .read(true)
                    .custom_flags(libc::O_NOFOLLOW | libc::O_NONBLOCK)
                    .open(destination)?;
                let opened = existing.metadata()?;
                if (opened.dev(), opened.ino()) != (metadata.dev(), metadata.ino()) {
                    return Err(io::Error::other(
                        "The selected file changed. Choose it again.",
                    ));
                }
                check_access_list(&existing)?;
            }
            Some(metadata)
        }
        Ok(_) => return Err(io::Error::other("Choose a regular file.")),
        Err(error) if error.kind() == io::ErrorKind::NotFound => None,
        Err(error) => return Err(error),
    };
    Ok((parent, prior))
}

fn create_temp(
    parent: &Path,
    destination: &Path,
    operations: &mut impl AtomicSaveIo,
) -> Result<(PathBuf, File), AtomicSaveError> {
    for _ in 0..128 {
        let mut token_bytes = <[u8; 16]>::default();
        operations
            .nonce(&mut token_bytes)
            .map_err(|e| failure(Stage::Create, io::Error::other(e.to_string())))?;
        let token = u128::from_be_bytes(token_bytes);
        let path = parent.join(format!(".swbpipe-{token:032x}.tmp"));
        if path
            .as_os_str()
            .eq_ignore_ascii_case(destination.as_os_str())
        {
            continue;
        }
        operations
            .pin(destination)
            .map_err(|e| failure(Stage::Destination, e))?;
        match operations.create_stage(&path) {
            Ok(stage) => return Ok(stage),
            Err(error) if error.kind() == io::ErrorKind::AlreadyExists => continue,
            Err(cause) => {
                return Err(AtomicSaveError {
                    stage: Stage::Create,
                    cause,
                    cleanup: operations.remove_folder().err(),
                });
            }
        }
    }
    Err(failure(Stage::Create, io::ErrorKind::AlreadyExists.into()))
}

pub(crate) fn write(
    destination: &Path,
    bytes: &[u8],
    operations: &mut impl AtomicSaveIo,
    log: &mut impl Write,
) -> Result<(bool, Durability), AtomicSaveError> {
    write_model(destination, bytes, operations, |_, _| Ok(()), log)
        .map(|(replaced, durability, ())| (replaced, durability))
}

// Why: The open checks validated these exact bytes. A different valid model must also fail.
pub(crate) fn write_model<T>(
    destination: &Path,
    bytes: &[u8],
    operations: &mut impl AtomicSaveIo,
    confirm: impl FnOnce(&Path, Option<&fs::Metadata>) -> io::Result<T>,
    log: &mut impl Write,
) -> Result<(bool, Durability, T), AtomicSaveError> {
    place_admitting(
        destination,
        operations,
        |io, file, _| io.write_all(file, bytes),
        |path, prior, io| {
            verify_model(io.model_reader(path)?, bytes)?;
            confirm(path, prior)
        },
        log,
    )
}

fn verify_model(mut reader: impl io::Read, expected: &[u8]) -> io::Result<()> {
    let mismatch = || {
        io::Error::new(
            io::ErrorKind::InvalidData,
            "The staged file differs from the model.",
        )
    };
    let mut buffer = [0; 8192];
    for chunk in expected.chunks(buffer.len()) {
        let actual = &mut buffer[..chunk.len()];
        reader.read_exact(actual)?;
        if actual != chunk {
            return Err(mismatch());
        }
    }
    if reader.read(&mut buffer[..1])? != 0 {
        return Err(mismatch());
    }
    Ok(())
}

pub(crate) fn place<I: AtomicSaveIo, T>(
    destination: &Path,
    operations: &mut I,
    fill: impl FnOnce(&mut I, &mut File, &Path) -> io::Result<()>,
    reopen: impl FnOnce(&Path, Option<&fs::Metadata>) -> io::Result<T>,
    log: &mut impl Write,
) -> Result<(bool, Durability, T), AtomicSaveError> {
    place_admitting(
        destination,
        operations,
        fill,
        |path, prior, _| reopen(path, prior),
        log,
    )
}

fn place_admitting<I: AtomicSaveIo, T>(
    destination: &Path,
    operations: &mut I,
    fill: impl FnOnce(&mut I, &mut File, &Path) -> io::Result<()>,
    reopen: impl FnOnce(&Path, Option<&fs::Metadata>, &mut I) -> io::Result<T>,
    log: &mut impl Write,
) -> Result<(bool, Durability, T), AtomicSaveError> {
    operations
        .pin(destination)
        .map_err(|error| failure(Stage::Destination, error))?;
    let (parent, prior) = validate_destination(destination, operations)
        .map_err(|error| failure(Stage::Destination, error))?;
    // Why: A file that appeared after choosing a new name must never supply permissions for our temporary file.
    if prior.is_some() {
        return Err(failure(
            Stage::Destination,
            io::Error::new(io::ErrorKind::AlreadyExists, crate::ProjectError::Changed),
        ));
    }
    let (path, mut file) = create_temp(parent, destination, operations)?;
    // Why: A folder can grant access to a newly created file even with mode 0600.
    #[cfg(target_os = "macos")]
    let private = check_access_list(&file).map_err(|error| failure(Stage::Permissions, error));
    #[cfg(not(target_os = "macos"))]
    let private = Ok(());
    let result = operations
        .created(&file)
        .map_err(|e| failure(Stage::Create, e))
        .and(private)
        // Why: A claim on the public name is distinct from a collision in private staging.
        .and_then(|_| {
            operations
                .pin(destination)
                .map_err(|e| failure(Stage::Destination, e))
        })
        .and_then(|_| {
            fill(operations, &mut file, &path)
                .and_then(|_| operations.filled(&path))
                .map_err(|error| failure(Stage::Write, error))
        })
        .and_then(|_| {
            operations
                .flush(&mut file)
                .map_err(|error| failure(Stage::Flush, error))
        })
        .and_then(|_| {
            operations
                .permissions(&file, prior.as_ref())
                .map_err(|error| failure(Stage::Permissions, error))
        })
        .and_then(|_| {
            operations
                .sync_temp(&file)
                .map_err(|error| failure(Stage::FileSync, error))
        });
    let closed = operations.close(file);
    let result = result
        .and_then(|_| closed.map_err(|error| failure(Stage::Flush, error)))
        .and_then(|_| {
            reopen(&path, prior.as_ref(), operations).map_err(|error| failure(Stage::Reopen, error))
        })
        .and_then(|reopened| {
            operations
                .rename(&path, destination, false)
                .map_err(|error| failure(Stage::Rename, error))?;
            Ok(reopened)
        });
    let reopened = match result {
        Ok(reopened) => reopened,
        Err(mut error) => {
            error.cleanup = operations
                .cleanup_temp(&path)
                .and_then(|_| operations.remove_folder())
                .err();
            return Err(error);
        }
    };
    if let Err(error) = operations.remove_folder() {
        let _ = writeln!(
            log,
            "File saved. Temporary folder cleanup failed ({:?}).",
            error.kind()
        );
    }
    // Why: The rename already committed the new file. A folder sync cannot undo it.
    let durability = match operations.sync_parent(parent) {
        Ok(()) => Durability::Synced,
        Err(error) => {
            let _ = writeln!(
                log,
                "File saved. Directory sync incomplete ({:?}).",
                error.kind()
            );
            Durability::Uncertain
        }
    };
    Ok((false, durability, reopened))
}

#[cfg(test)]
pub(crate) mod tests;
