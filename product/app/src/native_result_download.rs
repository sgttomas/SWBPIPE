//! A native Save As choice can create one new CSV file. Cleanup checks file identity.
use serde::Serialize;
use std::{
    fs::{self, File, OpenOptions},
    io::{self, Write},
    path::Path,
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
    },
};
use tauri_plugin_dialog::{DialogExt, FileDialogBuilder, FilePath};

#[derive(Debug, Serialize)]
pub(super) struct SaveError {
    pub code: &'static str,
    pub stage: &'static str,
    pub message: &'static str,
    pub partial_file_name: Option<String>,
    pub cleanup: &'static str,
}
pub(super) fn failure(code: &'static str, stage: &'static str) -> SaveError {
    SaveError {
        code,
        stage,
        message: "Local result save did not complete.",
        partial_file_name: None,
        cleanup: "not_needed",
    }
}
#[derive(Default)]
pub(super) struct SaveAdmission(Arc<AtomicBool>);
#[derive(Debug)]
pub(super) struct SavePermit(Arc<AtomicBool>);
impl SaveAdmission {
    pub(super) fn admit(&self) -> Result<SavePermit, SaveError> {
        self.0
            .compare_exchange(false, true, Ordering::AcqRel, Ordering::Acquire)
            .map(|_| SavePermit(self.0.clone()))
            .map_err(|_| failure("SAVE_BUSY", "busy"))
    }
}
impl Drop for SavePermit {
    fn drop(&mut self) {
        self.0.store(false, Ordering::Release);
    }
}

pub(super) trait OwnedWrite: Write + Send {
    fn identity(&self) -> io::Result<(u64, u64)>;
}
fn identity(metadata: fs::Metadata) -> (u64, u64) {
    use std::os::unix::fs::MetadataExt;
    (metadata.dev(), metadata.ino())
}
impl OwnedWrite for File {
    fn identity(&self) -> io::Result<(u64, u64)> {
        self.metadata().map(identity)
    }
}
pub(super) trait SaveIo {
    fn open(&self, path: &Path) -> io::Result<Box<dyn OwnedWrite>>;
    fn path_identity(&self, path: &Path) -> io::Result<(u64, u64)> {
        fs::symlink_metadata(path).map(identity)
    }
    fn remove(&self, path: &Path) -> io::Result<()> {
        fs::remove_file(path)
    }
}
pub(super) struct HostIo;
impl SaveIo for HostIo {
    fn open(&self, path: &Path) -> io::Result<Box<dyn OwnedWrite>> {
        OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(path)
            .map(|f| Box::new(f) as Box<dyn OwnedWrite>)
    }
}
pub(super) fn cleanup(
    error: &mut SaveError,
    path: &Path,
    owned: Option<(u64, u64)>,
    io: &(impl SaveIo + ?Sized),
) {
    error.partial_file_name = path.file_name().and_then(|v| v.to_str()).map(str::to_owned);
    error.cleanup = match owned {
        Some(owned) if io.path_identity(path).ok() == Some(owned) => {
            if io.remove(path).is_ok() {
                "removed"
            } else {
                "failed"
            }
        }
        _ => "retained",
    };
}

pub(super) fn open_new(
    destination: &Path,
    io: &impl SaveIo,
) -> Result<Box<dyn OwnedWrite>, SaveError> {
    if !destination.is_absolute() || destination.file_name().is_none() {
        return Err(failure("INVALID_DESTINATION", "choose"));
    }
    io.open(destination).map_err(|error| {
        if error.kind() == io::ErrorKind::AlreadyExists {
            failure("FILE_EXISTS", "open")
        } else {
            failure("CREATE_NEW_FAILED", "open")
        }
    })
}

pub(crate) type Show<R> = fn(FileDialogBuilder<R>) -> Option<FilePath>;

pub(crate) fn choose<R: tauri::Runtime>(
    app: &tauri::AppHandle<R>,
    show: Show<R>,
) -> Result<Option<std::path::PathBuf>, String> {
    let title = "Save results as CSV";
    #[cfg(feature = "native-smoke")]
    if let Some(path) = crate::native_smoke::take_chosen_path(app, title) {
        return Ok(Some(path));
    }
    let dialog = app
        .dialog()
        .file()
        .set_title(title)
        .add_filter("CSV", &["csv"])
        .set_file_name("results.csv");
    show(dialog)
        .map(|file| file.into_path().map_err(|error| error.to_string()))
        .transpose()
}
