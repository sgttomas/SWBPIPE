//! Exercise the same public stream admission and bounded sync worker as file providers.
use super::*;

#[test]
fn new_name_unconfirmed_sync_is_a_placed_file() {
    let _serial = SYSTEM_SAVE.lock().unwrap();
    let files = Folder::new();
    let path = files.path();
    let selected = NewFile::choose(&path).unwrap();
    assert!(!SYNCING.swap(true, Ordering::AcqRel));
    let _busy = ActiveWorker(&SYNCING);
    let receipt = selected
        .publish(4, |out| out.write_all(b"done"), |(), count, _| Ok(count))
        .unwrap();
    assert_eq!(receipt, (4, 4, Durability::Uncertain));
    assert_eq!(fs::read(&path).unwrap(), b"done");
    assert_eq!(files.entries(), 1);
}

#[test]
fn new_name_public_model_late_claim_uses_exclusive_placement() {
    let _serial = SYSTEM_SAVE.lock().unwrap();
    struct Claim;
    impl AtomicSaveIo for Claim {
        fn rename(&mut self, source: &Path, destination: &Path, replace: bool) -> io::Result<()> {
            assert!(!replace);
            let mut other = File::create_new(destination)?;
            other.write_all(b"complete")?;
            SystemAtomicSaveIo.rename(source, destination, replace)
        }
    }
    let files = Folder::new();
    let path = files.path();
    let failed =
        save_bytes::<Model>(&path, MODEL.as_bytes(), &mut Claim, &mut Vec::new()).unwrap_err();
    assert!(
        matches!(failed,FileError::Write(ref e) if e.stage==Stage::Rename && e.cause.kind()==io::ErrorKind::AlreadyExists)
    );
    assert!(failed.to_string().contains("Use Save As"));
    assert_eq!(fs::read(path).unwrap(), b"complete");
    assert_eq!(files.entries(), 1);
}

#[test]
fn new_name_actual_publication_is_exclusive_after_the_last_check() {
    let _serial = SYSTEM_SAVE.lock().unwrap();
    let files = Folder::new();
    let path = files.path();
    BEFORE_PLACE.set(Some(|path| {
        File::create_new(path)
            .unwrap()
            .write_all(b"other writer")
            .unwrap();
    }));
    let err = NewFile::choose(&path)
        .unwrap()
        .publish(4, |w| w.write_all(b"ours"), |_, _, _| Ok(()))
        .unwrap_err();
    assert_eq!(err.stage, Stage::Rename);
    assert_eq!(err.cause.kind(), io::ErrorKind::AlreadyExists);
    assert!(err.cleanup.is_none());
    assert_eq!(fs::read(&path).unwrap(), b"other writer");
    assert_eq!(files.entries(), 1);
}

#[test]
fn new_name_private_stage_displacement_never_redirects_placement_or_cleanup() {
    for move_folder in [false, true] {
        let files = Folder::new();
        let path = files.path();
        let moved = files.0.join("moved");
        let mut foreign = PathBuf::new();
        let err = NewFile::choose(&path)
            .unwrap()
            .publish(
                4,
                |w| w.write_all(b"ours"),
                |_, _, _| {
                    let stage = fs::read_dir(&files.0)?.next().unwrap()?.path();
                    assert_eq!(stage.metadata()?.mode() & 0o777, 0o700);
                    foreign = stage.join("data");
                    if move_folder {
                        fs::rename(&stage, &moved)?;
                        fs::create_dir(&stage)?;
                    } else {
                        fs::rename(&foreign, &moved)?;
                    }
                    File::create_new(&foreign)?.write_all(b"not ours")?;
                    Ok(())
                },
            )
            .unwrap_err();
        assert_eq!(err.stage, Stage::Rename);
        assert!(err.cleanup.is_some());
        assert!(!path.exists());
        assert_eq!(fs::read(&foreign).unwrap(), b"not ours");
        if move_folder {
            assert_eq!(fs::read_dir(moved).unwrap().count(), 0);
        } else {
            assert_eq!(fs::read(moved).unwrap(), b"ours");
        }
    }
}

#[test]
fn new_name_retained_stage_reports_both_failures_and_keeps_an_unrelated_entry() {
    let files = Folder::new();
    let path = files.path();
    let mut extra = PathBuf::new();
    let err = NewFile::choose(&path)
        .unwrap()
        .publish(
            4,
            |out| {
                out.write_all(b"part")?;
                let dir = fs::read_dir(&files.0)?.next().unwrap()?.path();
                extra = dir.join("another");
                File::create_new(&extra)?.write_all(b"unrelated")?;
                Err::<(), _>(io::Error::other("stream stopped"))
            },
            |_, _, _| Ok(()),
        )
        .unwrap_err();
    assert_eq!(err.stage, Stage::Write);
    assert_eq!(err.cause.to_string(), "stream stopped");
    assert_eq!(
        err.cleanup.unwrap().kind(),
        io::ErrorKind::DirectoryNotEmpty
    );
    assert!(!path.exists());
    assert_eq!(fs::read(&extra).unwrap(), b"unrelated");
    assert_eq!(fs::read_dir(extra.parent().unwrap()).unwrap().count(), 1);
}
