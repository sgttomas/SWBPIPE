//! Identify the installed Codex selected by the person. Hold the file through
//! launch; an atomic installer update must never run different bytes under the
//! identity that the person saw. The release records compatibility, not trust
//! in executable files installed on the person's machine.
use crate::memory_pool::{Lease, LeasePurpose};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::{
    fs::{self, File, Metadata, OpenOptions},
    io::{Read, Seek, SeekFrom},
    os::unix::fs::{MetadataExt, OpenOptionsExt},
    path::{Path, PathBuf},
    process::{Command, Stdio},
    sync::Arc,
    time::{Duration, Instant},
};

pub(super) const STARTUP_BYTES: u64 = 4 * 1024 * 1024;
const CHECKS: &str = include_str!("../../resources/agent-runtime-checks/codex.json");
const CONTROLS: &str = "swbpipe-codex-embedded-private-stdio-v1";
const VERSION_LIMIT: u64 = 128;
const VERSION_TIMEOUT: Duration = Duration::from_secs(5);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Error {
    Admission,
    InvalidPath,
    Missing,
    InvalidFile,
    NotExecutable,
    UnsupportedFormat,
    InterpreterRequired,
    Changed,
    IdentityUnavailable,
    InvalidRecord,
    Probe,
    Timeout,
    KnownBad,
}
impl Error {
    pub(crate) fn code(self) -> &'static str {
        match self {
            Self::Admission => "supplier_admission",
            Self::InvalidPath => "supplier_path_invalid",
            Self::Missing => "supplier_path_missing",
            Self::InvalidFile => "supplier_file_invalid",
            Self::NotExecutable => "supplier_not_executable",
            Self::UnsupportedFormat => "supplier_format_unsupported",
            Self::InterpreterRequired => "supplier_interpreter_required",
            Self::Changed => "supplier_selection_changed",
            Self::IdentityUnavailable => "supplier_identity_unavailable",
            Self::InvalidRecord => "supplier_release_record_invalid",
            Self::Probe => "supplier_version_unavailable",
            Self::Timeout => "supplier_version_timeout",
            Self::KnownBad => "supplier_version_incompatible",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) enum Standing {
    Checked,
    KnownBad,
    Unchecked,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub(crate) struct Identity {
    pub version: String,
    pub sha256: String,
    pub target: String,
    pub standing: Standing,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Release {
    schema: String,
    harness: String,
    controls: std::collections::BTreeMap<String, serde_json::Value>,
    entries: Vec<Entry>,
    bad_versions: Vec<String>,
}
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Entry {
    target: String,
    version: String,
    sha256: String,
    status: Check,
    launch_controls: String,
}
#[derive(Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
enum Check {
    Checked,
    Identified,
}

fn classify(record: &str, target: &str, version: &str, digest: &str) -> Result<Standing, Error> {
    let release: Release = serde_json::from_str(record).map_err(|_| Error::InvalidRecord)?;
    if release.schema != "swbpipe-runtime-checks/1"
        || release.harness != "codex"
        || release.entries.iter().any(|entry| {
            !release
                .controls
                .get(&entry.launch_controls)
                .is_some_and(|v| v.is_object())
        })
    {
        return Err(Error::InvalidRecord);
    }
    if release.bad_versions.iter().any(|bad| bad == version) {
        return Ok(Standing::KnownBad);
    }
    let checked = release.entries.iter().any(|entry| {
        entry.status == Check::Checked
            && entry.target == target
            && entry.version == version
            && entry.sha256 == digest
            && entry.launch_controls == CONTROLS
    });
    Ok(if checked {
        Standing::Checked
    } else {
        Standing::Unchecked
    })
}

/// ctime covers in-place edits even if an installer restores mtime and size.
/// The open fd prevents inode reuse during this selection.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Stamp {
    device: u64,
    inode: u64,
    size: u64,
    mode: u32,
    changed: (i64, i64),
    modified: (i64, i64),
}
impl Stamp {
    fn from(m: &Metadata) -> Self {
        Self {
            device: m.dev(),
            inode: m.ino(),
            size: m.len(),
            mode: m.mode(),
            changed: (m.ctime(), m.ctime_nsec()),
            modified: (m.mtime(), m.mtime_nsec()),
        }
    }
}

fn absolute(path: &Path) -> bool {
    path.is_absolute()
        && path
            .to_str()
            .is_some_and(|s| s.len() <= 4096 && !s.chars().any(char::is_control))
}

pub(crate) fn inspect(path: &Path, backing: Arc<Lease>) -> Result<Identity, Error> {
    Ok(SelectedSupplier::open(path, backing)?.identity)
}

pub(crate) struct SelectedSupplier {
    selected: PathBuf,
    resolved: PathBuf,
    file: File,
    stamp: Stamp,
    identity: Identity,
    _backing: Arc<Lease>,
}

impl SelectedSupplier {
    pub(crate) fn open(path: &Path, backing: Arc<Lease>) -> Result<Self, Error> {
        Self::open_with(path, backing, read_version)
    }
    #[cfg(test)]
    pub(crate) fn for_launch_test(path: &Path, backing: Arc<Lease>) -> Result<Self, Error> {
        Self::open_with(path, backing, |_, _| Ok("0.0.0-test".to_owned()))
    }

    fn open_with(
        path: &Path,
        backing: Arc<Lease>,
        version_of: impl FnOnce(&Path, &Path) -> Result<String, Error>,
    ) -> Result<Self, Error> {
        if backing.bytes() < STARTUP_BYTES || backing.purpose() != LeasePurpose::Ingress {
            return Err(Error::Admission);
        }
        if !absolute(path) {
            return Err(Error::InvalidPath);
        }
        let resolved = fs::canonicalize(path).map_err(|err| match err.kind() {
            std::io::ErrorKind::NotFound => Error::Missing,
            _ => Error::InvalidPath,
        })?;
        if !absolute(&resolved) {
            return Err(Error::InvalidPath);
        }
        let mut file = OpenOptions::new()
            .read(true)
            .custom_flags(libc::O_NOFOLLOW | libc::O_NONBLOCK | libc::O_CLOEXEC)
            .open(&resolved)
            .map_err(|_| Error::InvalidFile)?;
        let m = file.metadata().map_err(|_| Error::InvalidFile)?;
        if !m.is_file() {
            return Err(Error::InvalidFile);
        }
        if m.mode() & 0o111 == 0 || m.mode() & 0o6000 != 0 {
            return Err(Error::NotExecutable);
        }
        let target = executable_target(&mut file)?.to_owned();
        let stamp = Stamp::from(&m);
        let sha256 = hash(&mut file, stamp.size)?;
        let mut selected = Self {
            selected: path.to_owned(),
            resolved,
            file,
            stamp,
            identity: Identity {
                version: String::new(),
                sha256,
                target,
                standing: Standing::Unchecked,
            },
            _backing: backing,
        };
        let alias = selected.launch_path()?;
        let version = version_of(&selected.resolved, &alias)?;
        selected.recheck()?;
        selected.identity.standing = classify(CHECKS, &selected.identity.target, &version, &selected.identity.sha256)?;
        selected.identity.version = version;
        Ok(selected)
    }

    pub(crate) fn identity(&self) -> &Identity {
        &self.identity
    }
    pub(crate) fn executable(&self) -> &Path {
        &self.resolved
    }

    /// Darwin's volume/inode name selects the held executable directly. There
    /// is no second pathname lookup of the user's replaceable installation link
    /// at exec time. Refuse filesystems that do not expose a matching volume ID.
    pub(crate) fn launch_path(&self) -> Result<PathBuf, Error> {
        self.recheck()?;
        let alias = PathBuf::from(format!("/.vol/{}/{}", self.stamp.device, self.stamp.inode));
        let meta = fs::metadata(&alias).map_err(|_| Error::IdentityUnavailable)?;
        if Stamp::from(&meta) != self.stamp {
            return Err(Error::Changed);
        }
        Ok(alias)
    }

    pub(crate) fn recheck(&self) -> Result<(), Error> {
        same_file(&self.selected, &self.resolved, &self.file, &self.stamp)
    }

    /// Keeps the identified file open, with its recorded identity, after its
    /// status is shown, and gives back the startup reservation.
    pub(crate) fn hold(self) -> Identified {
        Identified {
            selected: self.selected,
            resolved: self.resolved,
            file: self.file,
            stamp: self.stamp,
            identity: self.identity,
        }
    }
}

/// An installation identified when its status was shown, held open until Start.
/// Start launches this file: it is not opened, hashed or version-probed again.
/// It is held for one run of the application; after a restart the installation
/// is identified again when it is shown.
pub(crate) struct Identified {
    selected: PathBuf,
    resolved: PathBuf,
    file: File,
    stamp: Stamp,
    identity: Identity,
}

impl Identified {
    pub(crate) fn identity(&self) -> &Identity {
        &self.identity
    }
    /// The chosen path still names this file, and the file is unchanged.
    pub(crate) fn recheck(&self) -> Result<(), Error> {
        same_file(&self.selected, &self.resolved, &self.file, &self.stamp)
    }
    /// The held file, checked again and given a startup reservation, for one Start.
    /// The descriptor is duplicated, so a Start that fails keeps the holding.
    pub(crate) fn for_start(&self, backing: Arc<Lease>) -> Result<SelectedSupplier, Error> {
        if backing.bytes() < STARTUP_BYTES || backing.purpose() != LeasePurpose::Ingress {
            return Err(Error::Admission);
        }
        self.recheck()?;
        let selected = SelectedSupplier {
            selected: self.selected.clone(),
            resolved: self.resolved.clone(),
            file: self.file.try_clone().map_err(|_| Error::Changed)?,
            stamp: self.stamp,
            identity: self.identity.clone(),
            _backing: backing,
        };
        selected.recheck()?;
        Ok(selected)
    }
}

/// The chosen path still resolves to the file held open, and its recorded
/// identity (volume, inode, size, mode, change and modification times) stands.
fn same_file(selected: &Path, resolved: &Path, file: &File, stamp: &Stamp) -> Result<(), Error> {
    let path = fs::canonicalize(selected).map_err(|_| Error::Changed)?;
    let m = fs::symlink_metadata(&path).map_err(|_| Error::Changed)?;
    if path != resolved
        || Stamp::from(&m) != *stamp
        || Stamp::from(&file.metadata().map_err(|_| Error::Changed)?) != *stamp
    {
        return Err(Error::Changed);
    }
    Ok(())
}

fn hash(file: &mut File, bytes: u64) -> Result<String, Error> {
    file.seek(SeekFrom::Start(0)).map_err(|_| Error::InvalidFile)?;
    let mut sha = Sha256::new();
    let mut buf = [0u8; 64 * 1024];
    let mut source = file.take(bytes);
    while source.limit() != 0 {
        let n = source.read(&mut buf).map_err(|_| Error::InvalidFile)?;
        if n == 0 {
            return Err(Error::Changed);
        }
        sha.update(&buf[..n]);
    }
    Ok(format!("{:x}", sha.finalize()))
}

fn cpu_target(cpu: u32) -> Option<&'static str> {
    match cpu {
        0x0100_000c => Some("aarch64-apple-darwin"),
        0x0100_0007 => Some("x86_64-apple-darwin"),
        _ => None,
    }
}

/// A named installation may be a thin or universal macOS executable. The
/// kernel also checks whether this host can actually run it in the version probe.
fn executable_target(file: &mut File) -> Result<&'static str, Error> {
    let mut hdr = [0u8; 16];
    file.read_exact(&mut hdr[..2]).map_err(|_| Error::UnsupportedFormat)?;
    if hdr[..2] == *b"#!" {
        return Err(Error::InterpreterRequired);
    }
    file.read_exact(&mut hdr[2..]).map_err(|_| Error::UnsupportedFormat)?;
    if hdr[..4] == [0xcf, 0xfa, 0xed, 0xfe] && u32::from_le_bytes(hdr[12..16].try_into().unwrap()) == 2 {
        return cpu_target(u32::from_le_bytes(hdr[4..8].try_into().unwrap())).ok_or(Error::UnsupportedFormat);
    }
    let width = match hdr[..4] {
        [0xca, 0xfe, 0xba, 0xbe] => 20,
        [0xca, 0xfe, 0xba, 0xbf] => 32,
        _ => return Err(Error::UnsupportedFormat),
    };
    let count = u32::from_be_bytes(hdr[4..8].try_into().unwrap());
    if count == 0 || count > 64 {
        return Err(Error::UnsupportedFormat);
    }
    file.seek(SeekFrom::Start(8)).map_err(|_| Error::InvalidFile)?;
    let native = cpu_target(if std::env::consts::ARCH == "aarch64" {
        0x0100_000c
    } else {
        0x0100_0007
    });
    let mut candidate = None;
    let mut entry = [0u8; 32];
    for _ in 0..count {
        file.read_exact(&mut entry[..width])
            .map_err(|_| Error::UnsupportedFormat)?;
        if let Some(target) = cpu_target(u32::from_be_bytes(entry[..4].try_into().unwrap())) {
            if Some(target) == native {
                return Ok(target);
            }
            candidate = Some(target);
        }
    }
    candidate.ok_or(Error::UnsupportedFormat)
}

const VERSION_PROFILE: &str = r#"(version 1)
(deny default)
(deny process-fork)
(allow sysctl-read)
(allow process-info* (target self))
(allow file-read* file-map-executable (subpath "/System/Library") (subpath "/usr/lib"))
(allow file-read* file-map-executable process-exec (literal (param "EXEC")))
(allow file-read-metadata (path-ancestors (param "EXEC")))
(allow file-read-data (literal "/"))
(allow file-read* (literal "/dev/null") (literal "/dev/urandom") (literal "/dev/random"))
(allow file-write-data (literal "/dev/null"))
"#;

fn read_version(canonical: &Path, alias: &Path) -> Result<String, Error> {
    let mut child = Command::new("/usr/bin/sandbox-exec")
        .arg("-D")
        .arg(format!("EXEC={}", canonical.display()))
        .args(["-p", VERSION_PROFILE])
        .arg(alias)
        .arg("--version")
        .current_dir("/var/empty")
        .env_clear()
        .env("HOME", "/var/empty")
        .env("CODEX_HOME", "/var/empty/swbpipe-codex-version")
        .env("LANG", "C")
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .map_err(|_| Error::Probe)?;
    let until = Instant::now() + VERSION_TIMEOUT;
    loop {
        match child.try_wait() {
            Ok(Some(status)) if status.success() => break,
            Ok(Some(_)) => return Err(Error::Probe),
            Ok(None) if Instant::now() < until => std::thread::sleep(Duration::from_millis(10)),
            result => {
                let _ = child.kill();
                let _ = child.wait();
                return Err(if result.is_err() { Error::Probe } else { Error::Timeout });
            }
        }
    }
    let mut output = Vec::new();
    child
        .stdout
        .take()
        .ok_or(Error::Probe)?
        .take(VERSION_LIMIT + 1)
        .read_to_end(&mut output)
        .map_err(|_| Error::Probe)?;
    parse_version(&output)
}

fn parse_version(output: &[u8]) -> Result<String, Error> {
    if output.len() > VERSION_LIMIT as usize {
        return Err(Error::Probe);
    }
    let line = std::str::from_utf8(output)
        .map_err(|_| Error::Probe)?
        .trim_end_matches(['\r', '\n']);
    let v = line.strip_prefix("codex-cli ").ok_or(Error::Probe)?;
    if !v.starts_with(|c: char| c.is_ascii_digit())
        || !v
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'.' | b'+' | b'-'))
    {
        return Err(Error::Probe);
    }
    Ok(v.to_owned())
}

#[cfg(test)]
mod tests;
