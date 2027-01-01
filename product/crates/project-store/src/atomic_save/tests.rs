//! Exercise the real write path with controlled failures at each filesystem operation.
#![cfg(test)]
use super::*;
use crate::{FileError, model_document_save::save_bytes, open};
use std::{
    os::unix::fs::{MetadataExt, PermissionsExt, symlink},
    sync::atomic::AtomicU64,
};
use swbpipe_model_records::model::Model;

// Why: The comparison and the held save both use the process-wide directory worker.
pub(crate) static SYSTEM_SAVE: std::sync::Mutex<()> = std::sync::Mutex::new(());
thread_local! {
    pub(super) static ON_CHOICE_CHECK: std::cell::Cell<Option<usize>> = const { std::cell::Cell::new(None) };
    pub(super) static BEFORE_PLACE: std::cell::Cell<Option<fn(&Path)>> = const { std::cell::Cell::new(None) };
    pub(super) static HOLD_NEXT_SYNC: std::cell::Cell<Option<mpsc::Sender<Job>>> = const { std::cell::Cell::new(None) };
}

const MODEL: &str = r#"{"schema_version":"1.0.0","project":{"id":"trial","kind":"project","fields":{},"source":{"origin":{"kind":"entered"},"author":"person","pending":false}},"records":[]}"#;

struct Folder(PathBuf);
impl Folder {
    fn new() -> Self {
        static SERIAL: AtomicU64 = AtomicU64::new(0);
        let serial = SERIAL.fetch_add(1, Ordering::Relaxed);
        let path = std::env::temp_dir().join(format!("model-{}-{serial}", std::process::id()));
        fs::create_dir(&path).unwrap();
        Self(path)
    }
    fn path(&self) -> PathBuf {
        self.0.join("My beam Δ.json")
    }
    fn entries(&self) -> usize {
        fs::read_dir(&self.0).unwrap().count()
    }
}
impl Drop for Folder {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

#[cfg(feature = "compare-translations")]
#[test]
fn a_comparison_reopens_the_actual_file_and_cannot_store_results_or_replace_an_input_on_error() {
    use crate::comparison;
    use serde_json::json;
    use swbpipe_model_records::binary64::engineering::Canonical;

    let _serial = SYSTEM_SAVE.lock().unwrap();
    let folder = Folder::new();
    let model = json!({
        "schema_version": "0.9.0", "document_kind": "openpipestress.product_preview.model",
        "project": {"id": "invented"},
        "analysis_status": {"mechanics": "ready_for_preview_diagnostics", "rule_check": "not_performed_user_rule_inputs_missing",
                            "professional_acceptance": "not_provided"},
        "nodes": [{"id":"point","position":{"x":-0.0,"y":1.0,"z":0.0}}],
        "supports": [], "pipe_segments": [], "load_cases": []
    });
    let with_materials = json!({"model":model,"materials":[]});
    for (file, input) in [
        (folder.path(), json!({"model":model})),
        (folder.0.join("Materials.json"), with_materials.clone()),
    ] {
        let bytes = Canonical::parse(&input.to_string()).unwrap();
        SHORT_MODEL_WRITE.set(true);
        let error = comparison::save(&file, &input).unwrap_err();
        assert!(matches!(error, FileError::Write(e) if e.stage == Stage::Reopen));
        assert!(!file.exists());
        let receipt = comparison::save(&file, &input).unwrap();
        assert!(!receipt.replaced);
        let (identity, read) = comparison::open(&file).unwrap();
        assert_eq!(identity, receipt.file);
        assert_eq!(identity.schema_version, "0.9.0");
        assert_eq!(identity.sha256, bytes.sha256());
        assert_eq!(identity.state, bytes.sha256());
        assert_eq!(fs::read(&file).unwrap(), bytes.text().as_bytes());
        assert_eq!(read.get("materials"), input.get("materials"));
        assert_eq!(read["model"]["nodes"][0]["position"]["y"].as_u64(), Some(1));
        assert!(open(&file).is_err());
        for (bad, reason) in [
            (json!(null), "Expected a model request"),
            (
                json!({"model":model, "results":[]}),
                "Only model inputs belong in the file",
            ),
            (json!({"model":model, "materials":[{}]}), "missing field"),
            (json!({"model":{}}), "missing field"),
        ] {
            let failed = comparison::save(&file, &bad).unwrap_err().to_string();
            assert!(failed.contains(reason), "{failed}");
            assert_eq!(fs::read(&file).unwrap(), bytes.text().as_bytes());
        }
    }
    let previous = fs::read(folder.path()).unwrap();
    let error = comparison::save(&folder.path(), &with_materials).unwrap_err();
    assert!(
        error
            .to_string()
            .contains("Use Save As and choose a new name"),
        "{error}"
    );
    assert_eq!(fs::read(folder.path()).unwrap(), previous);
    for (i, damaged) in ["{", r#"{"model":{},"model":{}}"#, MODEL]
        .into_iter()
        .enumerate()
    {
        let file = folder.0.join(format!("Damaged-{i}.json"));
        fs::write(&file, damaged).unwrap();
        assert!(comparison::open(&file).is_err());
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Point {
    Inspect,
    Entropy,
    Create,
    Write,
    Flush,
    Permissions,
    Sync,
    Close,
    Verify,
    Rename,
    Directory,
}

#[derive(Default)]
struct Trial {
    events: Vec<Point>,
    fail: Option<Point>,
    cleanup_failure: bool,
    claim: Option<PathBuf>,
    damage: Option<fn(&Path)>,
    folder_sync: Option<fn() -> io::Result<()>>,
}

impl Trial {
    fn at(&mut self, point: Point) -> io::Result<()> {
        self.events.push(point);
        if self.fail == Some(point) {
            if let Some(path) = self.claim.take() {
                File::create_new(path)
                    .unwrap()
                    .write_all(b"other writer")
                    .unwrap();
            }
            return Err(io::ErrorKind::PermissionDenied.into());
        }
        Ok(())
    }
}

impl AtomicSaveIo for Trial {
    fn inspect(&mut self, path: &Path) -> io::Result<fs::Metadata> {
        if self.events.is_empty() {
            self.events.push(Point::Inspect);
        } else {
            self.at(Point::Inspect)?;
        }
        SystemAtomicSaveIo.inspect(path)
    }
    fn nonce(&mut self, bytes: &mut [u8]) -> Result<(), getrandom::Error> {
        self.at(Point::Entropy)
            .map_err(|_| getrandom::Error::UNSUPPORTED)?;
        bytes.fill(0);
        Ok(())
    }
    fn create(&mut self, path: &Path) -> io::Result<File> {
        self.at(Point::Create)?;
        SystemAtomicSaveIo.create(path)
    }
    fn write_all(&mut self, target: &mut File, bytes: &[u8]) -> io::Result<()> {
        assert_eq!(target.metadata()?.mode() & 0o077, 0);
        let (start, end) = bytes.split_at(bytes.len() / 2);
        target.write_all(start)?;
        self.at(Point::Write)?;
        SystemAtomicSaveIo.write_all(target, end)
    }
    fn filled(&mut self, path: &Path) -> io::Result<()> {
        if !self.events.contains(&Point::Write) {
            self.at(Point::Write)?;
        }
        if let Some(damage) = self.damage {
            damage(path);
        }
        Ok(())
    }
    fn flush(&mut self, target: &mut File) -> io::Result<()> {
        self.at(Point::Flush)?;
        SystemAtomicSaveIo.flush(target)
    }
    fn permissions(&mut self, target: &File, prior: Option<&fs::Metadata>) -> io::Result<()> {
        self.at(Point::Permissions)?;
        SystemAtomicSaveIo.permissions(target, prior)
    }
    fn sync_temp(&mut self, target: &File) -> io::Result<()> {
        self.at(Point::Sync)?;
        SystemAtomicSaveIo.sync_temp(target)
    }
    fn close(&mut self, file: File) -> io::Result<()> {
        drop(file);
        self.at(Point::Close)
    }
    fn model_reader(&mut self, path: &Path) -> io::Result<impl io::Read> {
        self.at(Point::Verify)?;
        File::open(path)
    }
    fn rename(&mut self, source: &Path, destination: &Path, replace: bool) -> io::Result<()> {
        assert_eq!(source.parent(), destination.parent());
        assert_ne!(source, destination);
        self.at(Point::Rename)?;
        SystemAtomicSaveIo.rename(source, destination, replace)
    }
    fn cleanup_temp(&mut self, path: &Path) -> io::Result<()> {
        if self.cleanup_failure {
            return Err(io::ErrorKind::PermissionDenied.into());
        }
        SystemAtomicSaveIo.cleanup_temp(path)
    }
    fn sync_parent(&mut self, _: &Path) -> io::Result<()> {
        self.at(Point::Directory)?;
        self.folder_sync.map_or(Ok(()), |sync| sync())
    }
}

mod model_readback;

thread_local! {
    pub(super) static SHORT_MODEL_WRITE: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

fn input() -> Vec<u8> {
    Model::open(MODEL).unwrap().stored().as_bytes().to_vec()
}

#[test]
fn new_files_are_private_and_refusing_an_occupied_name_preserves_every_access_bit() {
    let _serial = SYSTEM_SAVE.lock().unwrap();
    let folder = Folder::new();
    let path = folder.path();
    let model = Model::open(MODEL).unwrap();
    let mode = || fs::metadata(&path).unwrap().mode() & 0o777;
    assert!(!crate::save(&path, &model).unwrap().replaced);
    assert_eq!(mode(), 0o600);
    for access in [0o640, 0o600, 0o660, 0o644] {
        fs::set_permissions(&path, fs::Permissions::from_mode(access)).unwrap();
        let before = fs::metadata(&path).unwrap();
        let saved = open(&path).unwrap();
        let err = crate::save(&path, &model).unwrap_err();
        assert!(err.to_string().contains("Use Save As"));
        assert_eq!(mode(), access);
        assert_eq!(fs::metadata(&path).unwrap().ino(), before.ino());
        assert_eq!(open(&path).unwrap().file, saved.file);
    }
    assert_eq!(folder.entries(), 1);
}

#[test]
fn a_read_only_file_cannot_be_replaced_in_a_writable_folder() {
    let folder = Folder::new();
    let path = folder.path();
    fs::write(&path, b"earlier file").unwrap();
    fs::set_permissions(&path, fs::Permissions::from_mode(0o444)).unwrap();
    let before = fs::metadata(&path).unwrap();
    let mut trial = Trial::default();
    let err = write(&path, &input(), &mut trial, &mut Vec::new()).unwrap_err();
    assert_eq!(err.stage, Stage::Destination);
    assert_eq!(err.cause.kind(), io::ErrorKind::PermissionDenied);
    assert_eq!(trial.events, [Point::Inspect, Point::Inspect]);
    let after = fs::metadata(&path).unwrap();
    assert_eq!(before.ino(), after.ino());
    assert_eq!(before.mode(), after.mode());
    assert_eq!(fs::read(&path).unwrap(), b"earlier file");
    assert_eq!(folder.entries(), 1);
}

#[test]
fn a_replacement_cannot_transfer_read_or_write_access_to_another_owner_or_group() {
    let folder = Folder::new();
    let path = folder.path();
    fs::write(&path, b"original").unwrap();
    for access in [0o600, 0o640, 0o604, 0o660] {
        fs::set_permissions(&path, fs::Permissions::from_mode(access)).unwrap();
        let prior = fs::metadata(&path).unwrap();
        let owner = prior.uid();
        let group = prior.gid();
        assert!(replacement_permissions(&prior, owner ^ 1, group).is_err());
        assert_eq!(
            replacement_permissions(&prior, owner, group ^ 1).is_ok(),
            access == 0o600
        );
        assert_eq!(
            replacement_permissions(&prior, owner, group)
                .unwrap()
                .mode(),
            access
        );
    }
}

#[cfg(target_os = "macos")]
fn chmod(path: &Path, arguments: &[&str]) {
    let result = std::process::Command::new("/bin/chmod")
        .args(arguments)
        .arg(path)
        .output()
        .unwrap();
    assert!(result.status.success(), "{result:?}");
}

#[cfg(target_os = "macos")]
#[test]
fn replacing_a_model_cannot_erase_an_access_list() {
    for rule in [
        "group:everyone deny read",
        "group:staff allow read",
        "group:everyone deny readsecurity",
    ] {
        let folder = Folder::new();
        let path = folder.path();
        fs::write(&path, b"earlier file").unwrap();
        let inode = fs::metadata(&path).unwrap().ino();
        chmod(&path, &["+a", rule]);
        let mut trial = Trial::default();
        let result = write(&path, &input(), &mut trial, &mut Vec::new());
        let listing = std::process::Command::new("/bin/ls")
            .arg("-le")
            .arg(&path)
            .output()
            .unwrap();
        chmod(&path, &["-N"]);
        let error = result.unwrap_err();
        assert_eq!(error.stage, Stage::Destination);
        assert_eq!(error.cause.kind(), io::ErrorKind::PermissionDenied);
        assert_eq!(trial.events, [Point::Inspect, Point::Inspect]);
        assert_eq!(fs::metadata(&path).unwrap().ino(), inode);
        assert_eq!(fs::read(&path).unwrap(), b"earlier file");
        if !rule.ends_with("readsecurity") {
            assert!(String::from_utf8(listing.stdout).unwrap().contains(rule));
        }
        assert_eq!(folder.entries(), 1);
    }
}

#[cfg(target_os = "macos")]
#[test]
fn a_temporary_file_with_inherited_access_receives_no_bytes() {
    let folder = Folder::new();
    chmod(&folder.0, &["+a", "group:everyone allow read,file_inherit"]);
    let mut trial = Trial::default();
    let error = write(&folder.path(), &input(), &mut trial, &mut Vec::new()).unwrap_err();
    assert_eq!(error.stage, Stage::Permissions);
    assert_eq!(error.cause.kind(), io::ErrorKind::PermissionDenied);
    assert!(!trial.events.contains(&Point::Write));
    assert!(error.cleanup.is_none());
    assert_eq!(folder.entries(), 0);
}

#[test]
fn the_old_inode_or_absence_survives_each_failure_and_sync_always_precedes_rename() {
    use Point::*;
    let steps = [
        Inspect,
        Inspect,
        Entropy,
        Create,
        Write,
        Flush,
        Permissions,
        Sync,
        Close,
        Verify,
        Rename,
        Directory,
    ];
    let model = input();
    for replace in [false, true] {
        for (at, stage) in [
            (1, Stage::Destination),
            (2, Stage::Create),
            (3, Stage::Create),
            (4, Stage::Write),
            (5, Stage::Flush),
            (6, Stage::Permissions),
            (7, Stage::FileSync),
            (8, Stage::Flush),
            (9, Stage::Reopen),
            (10, Stage::Rename),
            (11, Stage::Rename),
        ] {
            let dir = Folder::new();
            let path = dir.path();
            let prior = replace.then(|| {
                fs::write(&path, b"the earlier contents").unwrap();
                fs::metadata(&path).unwrap().ino()
            });
            let mut trial = Trial {
                fail: (steps[at] != Directory).then_some(steps[at]),
                ..Trial::default()
            };
            let mut log = Vec::new();
            let result = save_bytes::<Model>(&path, &model, &mut trial, &mut log);
            if let Some(inode) = prior {
                let FileError::Write(error) = result.unwrap_err() else {
                    panic!("expected a write failure")
                };
                assert_eq!(error.stage, Stage::Destination);
                if at != 1 {
                    assert_eq!(error.cause.kind(), io::ErrorKind::AlreadyExists);
                }
                assert_eq!(trial.events, &steps[..2]);
                assert_eq!(fs::metadata(&path).unwrap().ino(), inode);
                assert_eq!(fs::read(&path).unwrap(), b"the earlier contents");
                assert_eq!(dir.entries(), 1);
                continue;
            }
            let mut expected = steps[..=at].to_vec();
            if matches!(steps[at], Write | Flush | Permissions | Sync) {
                expected.push(Close);
            }
            assert_eq!(trial.events, expected);
            assert!(log.is_empty());
            if steps[at] != Directory {
                let refusal = result.unwrap_err();
                assert!(refusal.to_string().contains("Could not save"));
                let FileError::Write(error) = refusal else {
                    panic!("expected a write failure")
                };
                assert_eq!(error.stage, stage);
                assert!(error.cleanup.is_none());
                assert!(!path.exists());
                assert_eq!(dir.entries(), 0);
            } else {
                let saved = result.unwrap();
                assert_eq!(saved.durability, Durability::Synced);
                assert!(!saved.replaced);
                assert_eq!(fs::read(&path).unwrap(), model);
                assert_eq!(open(&path).unwrap().file, saved.file);
                assert_eq!(dir.entries(), 1);
            }
        }
    }
}

#[test]
fn a_cleanup_failure_preserves_the_primary_failure_and_the_destination() {
    let dir = Folder::new();
    let mut trial = Trial {
        fail: Some(Point::Sync),
        cleanup_failure: true,
        ..Trial::default()
    };
    let err = save_bytes::<Model>(&dir.path(), &input(), &mut trial, &mut Vec::new()).unwrap_err();
    assert!(err.to_string().contains("Temporary file cleanup failed"));
    let FileError::Write(error) = err else {
        panic!("expected a write failure")
    };
    assert_eq!(error.stage, Stage::FileSync);
    assert_eq!(
        error.cleanup.unwrap().kind(),
        io::ErrorKind::PermissionDenied
    );
    assert!(!dir.path().exists());
    assert_eq!(dir.entries(), 1);
}

#[test]
fn a_temporary_path_cannot_be_the_chosen_name_or_an_unrelated_existing_file() {
    let dir = Folder::new();
    let temp = dir.0.join(".swbpipe-00000000000000000000000000000000.tmp");
    for path in [&temp, &dir.path()] {
        let mut trial = Trial::default();
        let err = write(path, &input(), &mut trial, &mut Vec::new()).unwrap_err();
        assert_eq!(err.stage, Stage::Create);
        assert_eq!(err.cause.kind(), io::ErrorKind::AlreadyExists);
        assert_eq!(
            trial
                .events
                .iter()
                .filter(|p| **p == Point::Entropy)
                .count(),
            128
        );
        assert!(!path.exists());
        fs::write(&temp, b"unrelated").unwrap();
    }
    assert_eq!(fs::read(&temp).unwrap(), b"unrelated");
}

#[test]
fn a_destination_is_a_regular_file_in_a_real_folder() {
    let dir = Folder::new();
    let own = dir.path();
    fs::write(&own, b"existing").unwrap();
    let link = dir.0.join("link");
    let linked_folder = dir.0.join("linked-folder");
    symlink(&own, &link).unwrap();
    symlink(&dir.0, &linked_folder).unwrap();
    let error = write(&link, &input(), &mut SystemAtomicSaveIo, &mut Vec::new()).unwrap_err();
    assert_eq!(error.cause.to_string(), "Choose a regular file.");
    for path in [
        PathBuf::from("/"),
        dir.0.clone(),
        link,
        linked_folder.join("beam.json"),
        own.join("child"),
        dir.0.join("absent/beam.json"),
    ] {
        let err = write(&path, &input(), &mut SystemAtomicSaveIo, &mut Vec::new()).unwrap_err();
        assert_eq!(err.stage, Stage::Destination);
    }
    assert_eq!(fs::read(&own).unwrap(), b"existing");
    assert_eq!(dir.entries(), 3);
}

#[test]
fn a_short_diagnostic_sink_reports_failure_including_during_cleanup() {
    struct Reject(&'static str);
    impl fmt::Write for Reject {
        fn write_str(&mut self, part: &str) -> fmt::Result {
            if part.contains(self.0) {
                Err(fmt::Error)
            } else {
                Ok(())
            }
        }
    }
    let mut failure = failure(Stage::FileSync, io::Error::other("cannot sync"));
    failure.cleanup = Some(io::Error::other("cannot remove"));
    for phrase in ["Could not save", "Temporary file"] {
        assert!(fmt::write(&mut Reject(phrase), format_args!("{failure}")).is_err());
    }
    let invalid = FileError::Invalid(Model::open("{}").unwrap_err());
    assert!(fmt::write(&mut Reject(""), format_args!("{invalid}")).is_err());
}

#[test]
fn the_system_save_returns_before_its_held_directory_worker_is_released() {
    let _serial = SYSTEM_SAVE.lock().unwrap();
    let dir = Folder::new();
    let path = dir.path();
    let earlier = dir.0.join("original");
    fs::write(&earlier, b"previous").unwrap();
    let (hold, worker) = mpsc::channel();
    let (respond, response) = mpsc::channel();
    let target = path.clone();
    let writer = thread::spawn(move || {
        // Why: Holding only this save lets the real worker guard and timeout control the outcome.
        HOLD_NEXT_SYNC.set(Some(hold));
        let mut log = Vec::new();
        let start = std::time::Instant::now();
        let saved = save_bytes::<Model>(&target, &input(), &mut Pinned::default(), &mut log);
        respond.send((saved, log, start.elapsed())).unwrap();
    });
    let bound = Duration::from_secs(5);
    let sync = worker
        .recv_timeout(bound)
        .expect("the system save never scheduled the directory sync");
    let returned = response.recv_timeout(bound);
    let held = SYNCING.load(Ordering::Acquire);
    let bytes = fs::read(&path);
    sync();
    writer.join().unwrap();
    let (saved, log, elapsed) = returned.expect("the save waited for directory sync to finish");
    assert!(held && !SYNCING.load(Ordering::Acquire));
    assert!(elapsed >= DIRECTORY_SYNC_TIMEOUT && elapsed < bound);
    let saved = saved.unwrap();
    assert!(!saved.replaced);
    assert_eq!(fs::read(earlier).unwrap(), b"previous");
    assert_eq!(saved.durability, Durability::Uncertain);
    assert_eq!(log, b"File saved. Directory sync incomplete (TimedOut).\n");
    assert_eq!(bytes.unwrap(), input());
    assert_eq!(open(&path).unwrap().file, saved.file);
    assert_eq!(
        crate::save(&dir.0.join("retry"), &Model::open(MODEL).unwrap())
            .unwrap()
            .durability,
        Durability::Synced
    );
}

#[test]
fn failed_and_stalled_folder_sync_are_logged_after_a_successful_rename() {
    fn stalled() -> io::Result<()> {
        static ACTIVE: AtomicBool = AtomicBool::new(false);
        let (release, wait) = mpsc::channel();
        let (finished, done) = mpsc::channel();
        let result =
            run_directory_sync_guarded(&ACTIVE, Duration::from_millis(40), launch, move || {
                wait.recv().unwrap();
                finished.send(()).unwrap();
                Ok(())
            });
        assert_eq!(
            run_directory_sync_guarded(&ACTIVE, Duration::from_secs(1), launch, || panic!(
                "no second worker"
            ))
            .unwrap_err()
            .kind(),
            io::ErrorKind::WouldBlock
        );
        release.send(()).unwrap();
        done.recv_timeout(Duration::from_secs(2)).unwrap();
        result
    }
    for (fail, folder_sync, kind) in [
        (Some(Point::Directory), None, "PermissionDenied"),
        (None, Some(stalled as fn() -> io::Result<()>), "TimedOut"),
    ] {
        let dir = Folder::new();
        let mut log = Vec::new();
        let mut io = Trial {
            fail,
            folder_sync,
            ..Trial::default()
        };
        let before = std::time::Instant::now();
        let outcome = save_bytes::<Model>(&dir.path(), &input(), &mut io, &mut log).unwrap();
        assert!(before.elapsed() < Duration::from_secs(5));
        assert_eq!(outcome.durability, Durability::Uncertain);
        assert_eq!(open(&dir.path()).unwrap().file, outcome.file);
        assert_eq!(fs::read(dir.path()).unwrap(), input());
        assert_eq!(io.events.last(), Some(&Point::Directory));
        assert_eq!(
            String::from_utf8(log).unwrap(),
            format!("File saved. Directory sync incomplete ({kind}).\n")
        );
    }
}

#[test]
fn a_failed_worker_start_or_disconnect_releases_the_guard() {
    static ACTIVE: AtomicBool = AtomicBool::new(false);
    let timeout = Duration::from_secs(2);
    for (spawn, kind) in [
        (
            (|_: Job| Err(io::ErrorKind::PermissionDenied.into())) as Spawn,
            io::ErrorKind::PermissionDenied,
        ),
        ((|_: Job| Ok(())) as Spawn, io::ErrorKind::BrokenPipe),
    ] {
        assert_eq!(
            run_directory_sync_guarded(&ACTIVE, timeout, spawn, || Ok(()))
                .unwrap_err()
                .kind(),
            kind
        );
        assert!(!ACTIVE.load(Ordering::Acquire));
    }
    run_directory_sync_guarded(&ACTIVE, timeout, launch, || Ok(())).unwrap();
    assert!(!ACTIVE.load(Ordering::Acquire));
    assert_eq!(DIRECTORY_SYNC_TIMEOUT, Duration::from_secs(2));
}

#[test]
fn every_model_refusal_precedes_path_inspection_and_matches_open() {
    let original = input();
    let valid = std::str::from_utf8(&original).unwrap();
    for data in [
        vec![255],
        b"{".to_vec(),
        b"[]".to_vec(),
        b"{}".to_vec(),
        valid.replace("1.0.0", "99.0.0").into_bytes(),
        valid.replace("trial", "").into_bytes(),
        valid
            .replace("\"records\":[]", "\"records\":[],\"results\":[]")
            .into_bytes(),
        valid
            .replace("\"records\":[]", "\"records\":[],\"records\":[]")
            .into_bytes(),
    ] {
        assert_ne!(data, original);
        for existing in [false, true] {
            let dir = Folder::new();
            let file = dir.0.join("invalid.json");
            fs::write(&file, &data).unwrap();
            let refused = open(&file).unwrap_err();
            if let Ok(text) = std::str::from_utf8(&data) {
                let FileError::Invalid(notes) = &refused else {
                    panic!("wrong refusal")
                };
                assert_eq!(*notes, Model::open(text).unwrap_err());
                assert!(!notes.is_empty());
            } else {
                assert!(matches!(refused, FileError::Encoding(_)));
            }
            let path = dir.path();
            if existing {
                fs::write(&path, b"before").unwrap();
            }
            let mut trial = Trial::default();
            let error = save_bytes::<Model>(&path, &data, &mut trial, &mut Vec::new()).unwrap_err();
            assert_eq!(error.to_string(), refused.to_string());
            assert!(!trial.events.contains(&Point::Inspect));
            assert_eq!(fs::read(&path).ok(), existing.then(|| b"before".to_vec()));
            let retry = dir.0.join("fixed.json");
            let saved =
                save_bytes::<Model>(&retry, &original, &mut trial, &mut Vec::new()).unwrap();
            assert_eq!(open(&retry).unwrap().file, saved.file);
            assert_eq!(fs::read(&path).ok(), existing.then(|| b"before".to_vec()));
        }
    }
}

mod new_name;

mod projects {
    use super::*;
    use crate::{Lease, Memory, Project, ProjectError, Store, changed_file::Origin};
    use sha2::{Digest, Sha256};

    #[derive(Debug)]
    pub(super) struct Free;
    impl Lease for Free {
        fn shrink_to(&mut self, _: u64) {}
    }
    impl Memory for Free {
        fn reserve(&self, _: &str, _: u64) -> Result<Box<dyn Lease>, String> {
            Ok(Box::new(Free))
        }
    }

    type Fault = (Option<Point>, Option<fn(&Path)>);

    #[test]
    fn save_as_keeps_a_file_that_arrives_after_the_last_check() {
        #[derive(Default)]
        struct Arrive(Option<u64>);
        impl AtomicSaveIo for Arrive {
            fn sync_temp(&mut self, file: &File) -> io::Result<()> {
                assert_eq!(file.metadata()?.mode() & 0o777, 0o600);
                SystemAtomicSaveIo.sync_temp(file)
            }
            fn rename(
                &mut self,
                source: &Path,
                destination: &Path,
                replace: bool,
            ) -> io::Result<()> {
                assert!(!replace);
                assert_eq!(source.metadata()?.mode() & 0o777, 0o600);
                let mut other = File::create_new(destination)?;
                other.write_all(b"another complete document")?;
                self.0 = Some(other.metadata()?.ino());
                SystemAtomicSaveIo.rename(source, destination, replace)
            }
        }

        let model = Model::open(MODEL).unwrap();
        for whole_project in [true, false] {
            let dir = Folder::new();
            let path = dir.path();
            let project = Project::new().unwrap();
            let mut late = Arrive::default();
            let result = if whole_project {
                project
                    .save_with(&path, &model, &Free, &mut late, &mut Vec::new())
                    .map(drop)
            } else {
                project.save_model_with(&path, &model, &mut late).map(drop)
            };
            let Err(ProjectError::File(FileError::Write(error))) = result else {
                panic!("expected a save conflict, got {result:?}");
            };
            assert_eq!(error.stage, Stage::Rename);
            assert_eq!(error.cause.kind(), io::ErrorKind::AlreadyExists);
            assert_eq!(path.metadata().unwrap().ino(), late.0.unwrap());
            assert_eq!(fs::read(&path).unwrap(), b"another complete document");
            assert_eq!(dir.entries(), 1);
            assert!(states(&project).is_empty());
            let retry = dir.0.join("another name");
            project.save(&retry, &model, &Free).unwrap();
            assert_eq!(
                Project::open(&retry, &Free).unwrap().model.stored(),
                model.stored()
            );
        }
    }

    #[test]
    fn an_occupied_name_during_permission_checks_cannot_turn_save_as_into_replace() {
        struct BrieflyOccupied {
            path: PathBuf,
            occupant: Option<u64>,
            created: Option<u32>,
            synced: Option<u32>,
        }
        impl AtomicSaveIo for BrieflyOccupied {
            fn inspect(&mut self, path: &Path) -> io::Result<fs::Metadata> {
                if path == self.path {
                    let file = File::create_new(path)?;
                    file.set_permissions(fs::Permissions::from_mode(0o644))?;
                    self.occupant = Some(file.metadata()?.ino());
                }
                SystemAtomicSaveIo.inspect(path)
            }
            fn create(&mut self, path: &Path) -> io::Result<File> {
                let temp = SystemAtomicSaveIo.create(path)?;
                self.created = Some(temp.metadata()?.mode() & 0o777);
                Ok(temp)
            }
            fn filled(&mut self, _: &Path) -> io::Result<()> {
                fs::remove_file(&self.path)
            }
            fn sync_temp(&mut self, file: &File) -> io::Result<()> {
                self.synced = Some(file.metadata()?.mode() & 0o777);
                SystemAtomicSaveIo.sync_temp(file)
            }
        }

        let model = Model::open(MODEL).unwrap();
        let mut observed = Vec::new();
        for whole_project in [true, false] {
            let dir = Folder::new();
            let path = dir.path();
            let project = Project::new().unwrap();
            let mut trial = BrieflyOccupied {
                path: path.clone(),
                occupant: None,
                created: None,
                synced: None,
            };
            let result = if whole_project {
                project
                    .save_with(&path, &model, &Free, &mut trial, &mut Vec::new())
                    .map(drop)
            } else {
                project.save_model_with(&path, &model, &mut trial).map(drop)
            };
            assert!(result.unwrap_err().to_string().contains("changed"));
            let occupant = trial.occupant.unwrap();
            observed.push((trial.created, trial.synced));
            if trial.created.is_none() {
                let before = path.metadata().unwrap();
                assert_eq!(before.ino(), occupant);
                assert_eq!(before.mode() & 0o777, 0o644);
                assert_eq!(dir.entries(), 1);
                fs::remove_file(&path).unwrap();
            }
            assert_eq!(dir.entries(), 0);
            assert!(states(&project).is_empty());
        }
        assert_eq!(
            observed,
            [(None, None); 2],
            "temporary modes at creation and sync for project and model"
        );
    }

    #[test]
    fn a_model_save_never_overwrites_a_change_after_the_choice() {
        let model = Model::open(MODEL).unwrap();
        let project = Project::new().unwrap();
        for before in [None, Some("first"), Some("remove")] {
            let dir = Folder::new();
            let target = dir.0.join("selected");
            if let Some(contents) = before {
                fs::write(&target, contents).unwrap();
            }
            let mut trial = Trial {
                damage: Some(|temp| {
                    let target = temp.parent().unwrap().join("selected");
                    File::create_new(target)
                        .unwrap()
                        .write_all(b"changed by another program")
                        .unwrap();
                }),
                ..Default::default()
            };
            let error = project
                .save_model_with(&target, &model, &mut trial)
                .unwrap_err();
            assert!(error.to_string().contains("Use Save As"), "{error}");
            assert_eq!(trial.events.is_empty(), before.is_some());
            assert!(!trial.events.contains(&Point::Rename));
            assert_eq!(
                fs::read_to_string(target).unwrap(),
                before.unwrap_or("changed by another program")
            );
        }
    }

    fn cut(path: &Path) {
        let file = OpenOptions::new().write(true).open(path).unwrap();
        let bytes = file.metadata().unwrap().len();
        file.set_len(bytes / 2).unwrap();
    }

    fn other_model(path: &Path) {
        let link = rusqlite::Connection::open(path).unwrap();
        link.execute_batch("DROP TRIGGER save_DELETE; DELETE FROM save;")
            .unwrap();
    }

    fn states(project: &Project) -> Vec<(String, bool)> {
        let history = project.history(&Free).unwrap();
        history.into_iter().map(|s| (s.state, s.saved)).collect()
    }

    #[test]
    fn a_failed_project_save_leaves_the_place_and_the_history_as_they_were() {
        use Point::*;
        let model = Model::open(MODEL).unwrap();
        let faults: [Fault; 9] = [
            (Some(Entropy), None),
            (Some(Create), None),
            (Some(Flush), None),
            (Some(Permissions), None),
            (Some(Sync), None),
            (Some(Rename), None),
            (None, Some(cut)),
            (None, Some(other_model)),
            (None, None),
        ];
        for replace in [false, true] {
            for (fail, damage) in faults {
                let dir = Folder::new();
                let path = dir.path();
                let prior = replace.then(|| {
                    fs::write(&path, b"the earlier contents").unwrap();
                    fs::metadata(&path).unwrap().ino()
                });
                let mut trial = Trial {
                    fail,
                    damage,
                    ..Trial::default()
                };
                let project = Project::new().unwrap();
                let mut log = Vec::new();
                let answer = project.save_with(&path, &model, &Free, &mut trial, &mut log);
                let synced = trial.events.iter().position(|p| *p == Sync);
                let renamed = trial.events.iter().position(|p| *p == Rename);
                if !replace && fail.is_none() && damage.is_none() {
                    let saved = answer.unwrap();
                    assert!(synced.unwrap() < renamed.unwrap());
                    assert_eq!(
                        (saved.replaced, saved.durability),
                        (replace, Durability::Synced)
                    );
                    let bytes = fs::read(&path).unwrap();
                    let hash = format!("{:x}", Sha256::digest(&bytes));
                    assert_eq!(saved.file.sha256, Some(hash));
                    assert_eq!(states(&project), [(model.state_id(), true)]);
                    assert_eq!(dir.entries(), 1);
                    continue;
                }
                let refusal = answer.unwrap_err();
                assert!(!refusal.to_string().is_empty());
                if replace {
                    assert!(refusal.to_string().contains("Use Save As"));
                    assert!(trial.events.is_empty());
                } else if damage.is_some() {
                    assert!(matches!(refusal, ProjectError::Damaged(_)), "{refusal}");
                    assert!(renamed.is_none());
                }
                match prior {
                    Some(inode) => {
                        assert_eq!(fs::read(&path).unwrap(), b"the earlier contents");
                        assert_eq!(fs::metadata(&path).unwrap().ino(), inode);
                    }
                    None => assert!(!path.exists()),
                }
                assert_eq!(dir.entries(), usize::from(replace));
                assert!(states(&project).is_empty());
                // Why: The same project must still save once the fault has gone.
                let again = project.save_with(
                    &dir.0.join("retry"),
                    &model,
                    &Free,
                    &mut Trial::default(),
                    &mut Vec::new(),
                );
                again.unwrap();
                assert_eq!(states(&project), [(model.state_id(), true)]);
            }
        }
    }

    // Why: SQLite opens the file by name after its identity was noted, so the name can move between.
    #[test]
    fn a_file_replaced_while_it_is_being_opened_is_refused() {
        let model = Model::open(MODEL).unwrap();
        let dir = Folder::new();
        let path = dir.path();
        let other = dir.0.join("other");
        let as_project = |at: &Path| {
            Project::new().unwrap().save(at, &model, &Free).unwrap();
        };
        let as_model = |at: &Path| {
            crate::save(at, &model).unwrap();
        };
        let project = |origin| Store::attached_to::<Model>(origin, &Free).map(drop);
        let model_file = |origin| Project::from_model_file(origin).map(drop);
        type Way<'a> = (
            &'a dyn Fn(&Path),
            &'a dyn Fn(Origin) -> Result<(), ProjectError>,
        );
        let ways: [Way<'_>; 2] = [(&as_project, &project), (&as_model, &model_file)];
        for (write, open) in ways {
            write(&path);
            write(&other);
            open(Origin::open(&path).unwrap()).unwrap();
            let origin = Origin::open(&path).unwrap();
            fs::rename(&other, &path).unwrap();
            let refusal = open(origin).unwrap_err().to_string();
            assert!(refusal.contains("while it was being opened"), "{refusal}");
            fs::remove_file(&path).unwrap();
        }
    }

    #[test]
    fn a_project_save_reports_an_incomplete_folder_sync_as_uncertain_and_not_as_a_failure() {
        let model = Model::open(MODEL).unwrap();
        for (fail, folder_sync, uncertain) in [
            (Some(Point::Directory), None, true),
            (
                None,
                Some((|| Err(io::ErrorKind::TimedOut.into())) as fn() -> io::Result<()>),
                true,
            ),
            (None, None, false),
        ] {
            let dir = Folder::new();
            let mut log = Vec::new();
            let mut io = Trial {
                fail,
                folder_sync,
                ..Trial::default()
            };
            let project = Project::new().unwrap();
            let saved = project
                .save_with(&dir.path(), &model, &Free, &mut io, &mut log)
                .unwrap();
            assert_eq!(saved.durability == Durability::Uncertain, uncertain);
            assert_eq!(log.is_empty(), !uncertain);
            let opened = Project::open(&dir.path(), &Free).unwrap();
            assert_eq!(opened.model.stored(), model.stored());
        }
    }
}
