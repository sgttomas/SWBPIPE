//! A stage can contain another valid model even when every write returned success.
use super::*;
use crate::{Project, ProjectError};

fn shorter(path: &Path) {
    let staged = fs::read(path).unwrap();
    fs::write(path, &staged[..staged.len() - 1]).unwrap();
}

fn different(path: &Path) {
    let staged = fs::read_to_string(path).unwrap();
    let other = Model::open(&staged.replace("trial", "other")).unwrap();
    assert_eq!(other.stored().len(), staged.len());
    assert_ne!(other.stored(), staged);
    fs::write(path, other.stored()).unwrap();
}

fn longer(path: &Path) {
    OpenOptions::new()
        .append(true)
        .open(path)
        .unwrap()
        .write_all(b" ")
        .unwrap();
}

fn refused(change: fn(&Path), from_project: bool) {
    let folder = Folder::new();
    let path = folder.path();
    let model = Model::open(MODEL).unwrap();
    let mut trial = Trial {
        damage: Some(change),
        ..Trial::default()
    };
    let result = if from_project {
        Project::new()
            .unwrap()
            .save_model_with(&path, &model, &mut trial)
    } else {
        save_bytes::<Model>(
            &path,
            model.stored().as_bytes(),
            &mut trial,
            &mut Vec::new(),
        )
        .map_err(ProjectError::File)
    };
    let ProjectError::File(FileError::Write(error)) = result.unwrap_err() else {
        panic!("expected a staged read failure")
    };
    assert_eq!(error.stage, Stage::Reopen);
    assert!(error.cleanup.is_none());
    assert!(
        trial
            .events
            .ends_with(&[Point::Sync, Point::Close, Point::Verify])
    );
    assert!(!trial.events.contains(&Point::Rename));
    assert!(!trial.events.contains(&Point::Directory));
    assert!(!path.exists());
    assert_eq!(folder.entries(), 0);
}

#[test]
fn standalone_short() {
    refused(shorter, false);
}
#[test]
fn standalone_different() {
    refused(different, false);
}
#[test]
fn standalone_long() {
    refused(longer, false);
}
#[test]
fn project_model_short() {
    refused(shorter, true);
}
#[test]
fn project_model_different() {
    refused(different, true);
}
#[test]
fn project_model_long() {
    refused(longer, true);
}

#[test]
fn public_model_saves_reject_incomplete_bytes_and_can_retry() {
    let _serial = SYSTEM_SAVE.lock().unwrap();
    let model = Model::open(MODEL).unwrap();
    for project in [None, Some(Project::new().unwrap())] {
        let folder = Folder::new();
        let path = folder.path();
        let save = || match &project {
            Some(p) => p.save_model(&path, &model),
            None => crate::save(&path, &model).map_err(ProjectError::File),
        };
        SHORT_MODEL_WRITE.set(true);
        assert!(
            matches!(save(), Err(ProjectError::File(FileError::Write(e))) if e.stage == Stage::Reopen)
        );
        assert_eq!(folder.entries(), 0);
        let saved = save().unwrap();
        assert_eq!(open(&path).unwrap().file, saved.file);
        assert_eq!(fs::read(&path).unwrap(), model.stored().as_bytes());
    }
}

#[test]
fn verification_refusal_preserves_a_claim_and_the_read_error() {
    let model = Model::open(MODEL).unwrap();
    let folder = Folder::new();
    let path = folder.path();
    let mut trial = Trial {
        fail: Some(Point::Verify),
        claim: Some(path.clone()),
        ..Trial::default()
    };
    let failed = Project::new()
        .unwrap()
        .save_model_with(&path, &model, &mut trial)
        .unwrap_err();
    let ProjectError::File(FileError::Write(e)) = failed else {
        panic!("{failed:?}")
    };
    assert_eq!(e.stage, Stage::Reopen);
    assert_eq!(e.cause.kind(), io::ErrorKind::PermissionDenied);
    assert!(e.cleanup.is_none());
    assert!(
        trial
            .events
            .ends_with(&[Point::Sync, Point::Close, Point::Verify])
    );
    assert_eq!(fs::read(path).unwrap(), b"other writer");
    assert_eq!(folder.entries(), 1);
}

#[test]
fn readback_checks_the_final_chunk_and_propagates_read_errors() {
    use std::io::Read;
    struct Failed;
    impl Read for Failed {
        fn read(&mut self, _: &mut [u8]) -> io::Result<usize> {
            Err(io::ErrorKind::BrokenPipe.into())
        }
    }
    let bytes = vec![b'x'; 20_001];
    verify_model(&bytes[..], &bytes).unwrap();
    let mut changed = bytes.clone();
    *changed.last_mut().unwrap() = b'y';
    let error = verify_model(&changed[..], &bytes).unwrap_err();
    assert_eq!(error.kind(), io::ErrorKind::InvalidData);
    for length in [8192, bytes.len()] {
        let error = verify_model(bytes[..length].chain(Failed), &bytes).unwrap_err();
        assert_eq!(error.kind(), io::ErrorKind::BrokenPipe);
    }
}
