//! Choose an unused name. The post-close admission runs before exclusive placement.
use super::*;
use sha2::{Digest, Sha256};
use std::{
    cell::Cell,
    io::{Read, Seek},
};

const OCCUPIED: &str = "A file already uses this name. Use Save As and choose a new name.";

pub(super) fn occupied() -> io::Error {
    io::Error::new(io::ErrorKind::AlreadyExists, OCCUPIED)
}

pub(crate) fn require_new(found: bool) -> Result<(), crate::ProjectError> {
    if found {
        return Err(crate::ProjectError::Refused(OCCUPIED.into()));
    }
    Ok(())
}

#[derive(Debug)]
pub struct NewFile {
    destination: PathBuf,
    parent: File,
}

impl NewFile {
    /// Hold the chosen directory through admission, placement and directory sync.
    pub fn choose(destination: &Path) -> Result<Self, AtomicSaveError> {
        Self::select(destination).map_err(|e| failure(Stage::Destination, e))
    }

    /// Write at most `limit` bytes, then verify the closed, synced file and
    /// prepare the reply in `admit`. A refusal leaves the public name alone.
    /// On success the file exists even when directory durability is uncertain.
    /// Only this provider cleans up staging. Never remove the chosen path.
    pub fn publish<T, R>(
        self,
        limit: u64,
        fill: impl FnOnce(&mut dyn Write) -> io::Result<T>,
        admit: impl FnOnce(T, u64, &mut dyn Read) -> io::Result<R>,
    ) -> Result<(R, u64, Durability), AtomicSaveError> {
        self.publish_checked(limit, fill, |value, n, _, reader| admit(value, n, reader))
    }

    /// The same readback check, with the verified SHA-256 supplied for the receipt.
    pub fn publish_with_digest<T, R>(
        self,
        limit: u64,
        fill: impl FnOnce(&mut dyn Write) -> io::Result<T>,
        admit: impl FnOnce(T, u64, [u8; 32]) -> io::Result<R>,
    ) -> Result<(R, u64, Durability), AtomicSaveError> {
        self.publish_checked(limit, fill, |value, n, hash, _| admit(value, n, hash))
    }

    fn publish_checked<T, R>(
        self,
        limit: u64,
        fill: impl FnOnce(&mut dyn Write) -> io::Result<T>,
        admit: impl FnOnce(T, u64, [u8; 32], &mut dyn Read) -> io::Result<R>,
    ) -> Result<(R, u64, Durability), AtomicSaveError> {
        let path = self.destination.clone();
        let mut io = Pinned {
            choice: Some(self),
            ..Pinned::default()
        };
        let ready = Cell::new(None);
        let (_, durability, (receipt, bytes)) = place_admitting(
            &path,
            &mut io,
            |_, file, _| {
                let mut stream = Bounded {
                    file,
                    limit,
                    bytes: 0,
                    digest: Sha256::new(),
                    failed: false,
                };
                let value = fill(&mut stream)?;
                if stream.failed {
                    return Err(io::Error::other("The stream did not finish writing."));
                }
                ready.set(Some((value, stream.bytes, stream.digest.finalize())));
                Ok(())
            },
            |_, _, io| {
                let (value, bytes, expected) = ready.take().ok_or_else(changed)?;
                let reader = io.reader()?;
                if reader.metadata()?.len() != bytes {
                    return Err(changed());
                }
                // Why: Never follow a growing file beyond the prepaid write.
                let mut digest = Sha256::new();
                let mut buffer = [0u8; 8192];
                let mut remaining = bytes;
                while remaining > 0 {
                    let n = remaining.min(buffer.len() as u64) as usize;
                    reader.read_exact(&mut buffer[..n])?;
                    digest.update(&buffer[..n]);
                    remaining -= n as u64;
                }
                if digest.finalize() != expected || reader.read(&mut buffer[..1])? != 0 {
                    return Err(changed());
                }
                reader.rewind()?;
                Ok((
                    admit(value, bytes, expected.into(), &mut reader.take(bytes))?,
                    bytes,
                ))
            },
            &mut io::stderr(),
        )?;
        Ok((receipt, bytes, durability))
    }
}

struct Bounded<'a> {
    file: &'a mut File,
    limit: u64,
    bytes: u64,
    digest: Sha256,
    failed: bool,
}

impl Write for Bounded<'_> {
    fn write(&mut self, data: &[u8]) -> io::Result<usize> {
        if self.failed || data.len() as u64 > self.limit - self.bytes {
            self.failed = true;
            return Err(io::Error::new(
                io::ErrorKind::FileTooLarge,
                "The file exceeds the allowed size.",
            ));
        }
        match self.file.write(data) {
            Ok(n) => {
                self.digest.update(&data[..n]);
                self.bytes += n as u64;
                self.failed |= n == 0 && !data.is_empty();
                Ok(n)
            }
            Err(e) => {
                self.failed |= e.kind() != io::ErrorKind::Interrupted;
                Err(e)
            }
        }
    }

    fn flush(&mut self) -> io::Result<()> {
        self.file.flush().inspect_err(|_| self.failed = true)
    }
}

fn changed() -> io::Error {
    io::Error::other(
        "The selected folder or staged file changed. Use Save As and choose a new name.",
    )
}

#[derive(Default)]
pub(crate) struct Pinned {
    choice: Option<NewFile>,
    folder: Option<(PathBuf, File)>,
    stage: Option<File>,
    synced: Option<fs::Metadata>,
}

impl Pinned {
    fn reader(&mut self) -> io::Result<&mut File> {
        self.stage.as_mut().ok_or_else(changed)
    }
}

#[cfg(not(target_os = "macos"))]
impl NewFile {
    fn select(_: &Path) -> io::Result<Self> {
        Err(io::Error::new(
            io::ErrorKind::Unsupported,
            "Exclusive placement is unavailable here.",
        ))
    }
}

#[cfg(not(target_os = "macos"))]
impl AtomicSaveIo for Pinned {
    fn pin(&mut self, path: &Path) -> io::Result<()> {
        NewFile::select(path).map(drop)
    }
}

#[cfg(target_os = "macos")]
mod mac {
    use super::*;
    use std::{
        ffi::CString,
        os::{
            fd::{AsRawFd, FromRawFd, IntoRawFd},
            unix::ffi::OsStrExt,
        },
    };

    fn name(path: &Path) -> io::Result<CString> {
        let leaf = path.file_name().ok_or_else(changed)?;
        Ok(CString::new(leaf.as_bytes())?)
    }

    fn directory(path: &Path) -> io::Result<File> {
        let parent = path.parent().ok_or_else(changed)?;
        // Why: A drop box can permit creation and search without permitting directory reads.
        // Why: A system alias higher in the path is allowed. The chosen directory must be real.
        File::options()
            .read(true)
            .custom_flags(libc::O_SEARCH | libc::O_NOFOLLOW)
            .open(parent)
    }

    fn same(a: &fs::Metadata, b: &fs::Metadata) -> bool {
        a.dev() == b.dev() && a.ino() == b.ino()
    }

    fn stamp(m: &fs::Metadata) -> (u64, i64, i64, i64, i64) {
        (
            m.len(),
            m.mtime(),
            m.mtime_nsec(),
            m.ctime(),
            m.ctime_nsec(),
        )
    }

    impl NewFile {
        pub(super) fn select(path: &Path) -> io::Result<Self> {
            // Why: A narrowed final component must still be the exact selected file name.
            if !path.is_absolute()
                || !path
                    .as_os_str()
                    .as_bytes()
                    .ends_with(name(path)?.as_bytes())
            {
                return Err(io::Error::new(
                    io::ErrorKind::InvalidInput,
                    "Choose a new file name in a folder.",
                ));
            }
            let parent = directory(path)?;
            let choice = Self {
                destination: path.to_owned(),
                parent,
            };
            choice.check()?;
            Ok(choice)
        }

        fn check(&self) -> io::Result<()> {
            #[cfg(test)]
            if let Some(remaining) = tests::ON_CHOICE_CHECK.take() {
                if remaining == 0 {
                    File::create_new(&self.destination)?.write_all(b"claimed")?;
                } else {
                    tests::ON_CHOICE_CHECK.set(Some(remaining - 1));
                }
            }
            if !same(
                &self.parent.metadata()?,
                &directory(&self.destination)?.metadata()?,
            ) {
                return Err(changed());
            }
            let leaf = name(&self.destination)?;
            let mut info = std::mem::MaybeUninit::<libc::stat>::uninit();
            // SAFETY: The held directory and single, terminated leaf remain live through this call.
            if unsafe {
                libc::fstatat(
                    self.parent.as_raw_fd(),
                    leaf.as_ptr(),
                    info.as_mut_ptr(),
                    libc::AT_SYMLINK_NOFOLLOW,
                )
            } == 0
            {
                return Err(occupied());
            }
            let err = io::Error::last_os_error();
            if err.kind() == io::ErrorKind::NotFound {
                Ok(())
            } else {
                Err(err)
            }
        }
    }

    fn open_at(parent: &File, path: &Path, flags: i32) -> io::Result<File> {
        let leaf = name(path)?;
        // SAFETY: openat receives a live descriptor, a single terminated leaf and a promoted mode.
        let fd = unsafe {
            libc::openat(
                parent.as_raw_fd(),
                leaf.as_ptr(),
                flags | libc::O_CLOEXEC | libc::O_NOFOLLOW | libc::O_NONBLOCK,
                0o600 as libc::c_int,
            )
        };
        if fd < 0 {
            return Err(io::Error::last_os_error());
        }
        // SAFETY: A successful openat returns one newly owned descriptor.
        Ok(unsafe { File::from_raw_fd(fd) })
    }

    impl Pinned {
        fn choice(&self) -> io::Result<&NewFile> {
            self.choice.as_ref().ok_or_else(changed)
        }

        fn folder(&self) -> io::Result<&(PathBuf, File)> {
            self.folder.as_ref().ok_or_else(changed)
        }

        fn verify_folder(&self) -> io::Result<()> {
            let (path, folder) = self.folder()?;
            let current = open_at(
                &self.choice()?.parent,
                path,
                libc::O_DIRECTORY | libc::O_RDONLY,
            )?;
            if !same(&folder.metadata()?, &current.metadata()?) {
                return Err(changed());
            }
            Ok(())
        }

        fn owned(&self, path: &Path) -> io::Result<fs::Metadata> {
            let (folder_path, folder) = self.folder()?;
            if path != folder_path.join("data") {
                return Err(changed());
            }
            let held = self.stage.as_ref().ok_or_else(changed)?.metadata()?;
            let current = open_at(folder, path, libc::O_RDONLY)?.metadata()?;
            if !same(&held, &current)
                || !held.is_file()
                || held.nlink() != 1
                || held.mode() & 0o077 != 0
            {
                return Err(changed());
            }
            Ok(held)
        }
    }

    impl AtomicSaveIo for Pinned {
        fn pin(&mut self, path: &Path) -> io::Result<()> {
            match self.choice.as_ref() {
                Some(choice) if choice.destination == path => choice.check(),
                Some(_) => Err(changed()),
                None => {
                    self.choice = Some(NewFile::select(path)?);
                    Ok(())
                }
            }
        }

        fn inspect(&mut self, path: &Path) -> io::Result<fs::Metadata> {
            let metadata = fs::symlink_metadata(path)?;
            if path == self.choice()?.destination {
                return Err(occupied());
            }
            Ok(metadata)
        }

        fn create_stage(&mut self, path: &Path) -> io::Result<(PathBuf, File)> {
            let choice = self.choice()?;
            let leaf = name(path)?;
            // Why: A sibling with the same random name must never become our workspace.
            // SAFETY: The directory and single terminated leaf live through mkdirat.
            if unsafe { libc::mkdirat(choice.parent.as_raw_fd(), leaf.as_ptr(), 0o700) } != 0 {
                return Err(io::Error::last_os_error());
            }
            let folder = open_at(&choice.parent, path, libc::O_DIRECTORY | libc::O_RDONLY)
                .map_err(|e| {
                    io::Error::other(format!(
                        "Could not hold the private folder. It may remain. {e}"
                    ))
                })?;
            self.folder = Some((path.to_owned(), folder));
            let (_, folder) = self.folder()?;
            let meta = folder.metadata()?;
            // SAFETY: geteuid takes no arguments and transfers no resources.
            if meta.uid() != unsafe { libc::geteuid() } || meta.mode() & 0o077 != 0 {
                return Err(changed());
            }
            check_access_list(folder)?;
            let data = path.join("data");
            // Why: Retry only mkdir collisions. Never adopt a file inside a new folder.
            let file = open_at(folder, &data, libc::O_WRONLY | libc::O_CREAT | libc::O_EXCL)
                .map_err(|e| {
                    if e.kind() == io::ErrorKind::AlreadyExists {
                        changed()
                    } else {
                        e
                    }
                })?;
            Ok((data, file))
        }

        fn remove_folder(&mut self) -> io::Result<()> {
            let Some((path, _)) = &self.folder else {
                return Ok(());
            };
            self.verify_folder()?;
            let leaf = name(path)?;
            let parent = self.choice()?.parent.as_raw_fd();
            // SAFETY: Only the generated, empty directory may be removed. Never recurse.
            if unsafe { libc::unlinkat(parent, leaf.as_ptr(), libc::AT_REMOVEDIR) } != 0 {
                return Err(io::Error::last_os_error());
            }
            self.folder = None;
            Ok(())
        }

        fn created(&mut self, file: &File) -> io::Result<()> {
            self.stage = Some(file.try_clone()?);
            self.verify_folder()?;
            let path = self.folder()?.0.join("data");
            if !same(&file.metadata()?, &fs::symlink_metadata(path)?) {
                return Err(changed());
            }
            // SAFETY: The effective user ID takes no arguments and transfers no resources.
            let owner = unsafe { libc::geteuid() };
            let m = file.metadata()?;
            if m.uid() != owner || m.nlink() != 1 || m.mode() & 0o077 != 0 {
                return Err(io::Error::other(
                    "A private staging file is unavailable here.",
                ));
            }
            Ok(())
        }

        fn filled(&mut self, path: &Path) -> io::Result<()> {
            let held = self.owned(path)?;
            let reader = open_at(&self.folder()?.1, path, libc::O_RDONLY)?;
            if !same(&held, &reader.metadata()?) {
                return Err(changed());
            }
            self.stage = Some(reader);
            self.verify_folder()?;
            if !same(&held, &fs::symlink_metadata(path)?) {
                return Err(changed());
            }
            Ok(())
        }

        fn model_reader(&mut self, _: &Path) -> io::Result<impl Read> {
            // Why: filled retained the read handle for the same file before the writer closed.
            self.reader()
        }

        fn sync_temp(&mut self, file: &File) -> io::Result<()> {
            file.sync_all()?;
            self.synced = Some(file.metadata()?);
            Ok(())
        }

        fn close(&mut self, file: File) -> io::Result<()> {
            // SAFETY: The file transfers its descriptor to this one close. Never retry a failed close.
            if unsafe { libc::close(file.into_raw_fd()) } == 0 {
                Ok(())
            } else {
                Err(io::Error::last_os_error())
            }
        }

        fn rename(&mut self, source: &Path, destination: &Path, replace: bool) -> io::Result<()> {
            let choice = self.choice()?;
            if replace || choice.destination != destination {
                return Err(changed());
            }
            choice.check()?;
            self.verify_folder()?;
            let current = self.owned(source)?;
            check_access_list(self.stage.as_ref().ok_or_else(changed)?)?;
            let synced = self.synced.as_ref().ok_or_else(changed)?;
            if !same(&current, synced) || stamp(&current) != stamp(synced) {
                return Err(changed());
            }
            let from = name(source)?;
            let to = name(destination)?;
            let dir = choice.parent.as_raw_fd();
            let stage = self.folder()?.1.as_raw_fd();
            #[cfg(test)]
            if let Some(act) = tests::BEFORE_PLACE.take() {
                act(destination);
            }
            // SAFETY: Each terminated leaf is relative to its own held directory.
            if unsafe {
                libc::renameatx_np(stage, from.as_ptr(), dir, to.as_ptr(), libc::RENAME_EXCL)
            } == 0
            {
                return Ok(());
            }
            let error = io::Error::last_os_error();
            if error.kind() == io::ErrorKind::AlreadyExists {
                Err(occupied())
            } else {
                Err(error)
            }
        }

        fn cleanup_temp(&mut self, path: &Path) -> io::Result<()> {
            let current = self.owned(path)?;
            if self
                .synced
                .as_ref()
                .is_some_and(|synced| stamp(synced) != stamp(&current))
            {
                return Err(changed());
            }
            let leaf = name(path)?;
            let fd = self.folder()?.1.as_raw_fd();
            // SAFETY: Only the generated temporary leaf is used, relative to the held directory.
            if unsafe { libc::unlinkat(fd, leaf.as_ptr(), 0) } == 0 {
                Ok(())
            } else {
                Err(io::Error::last_os_error())
            }
        }

        fn sync_parent(&mut self, _: &Path) -> io::Result<()> {
            let parent = self.choice()?.parent.try_clone()?;
            run_directory_sync_guarded(&SYNCING, DIRECTORY_SYNC_TIMEOUT, launch, move || {
                // Why: Opening for sync can fail after a successful save into a drop box.
                // SAFETY: The held directory and the terminated dot name outlive this call.
                let fd = unsafe {
                    libc::openat(
                        parent.as_raw_fd(),
                        c".".as_ptr(),
                        libc::O_RDONLY | libc::O_DIRECTORY | libc::O_CLOEXEC,
                    )
                };
                if fd < 0 {
                    return Err(io::Error::last_os_error());
                }
                // SAFETY: A successful openat transfers one descriptor to File.
                unsafe { File::from_raw_fd(fd) }.sync_all()
            })
        }
    }
}
