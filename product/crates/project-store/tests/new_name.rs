//! Ordinary saves must use a new name and leave the caller's work available on refusal.
pub mod support;
use std::{
    fs,
    io::{self, Write},
    os::unix::fs::MetadataExt,
};
use support::history::{Folder, changed, free};
use swbpipe_model_records::model::Model;
use swbpipe_project_store::{Durability, NewFile, Project};

// Why: Only one user-directory sync is admitted at once. A busy sync is tested separately.
static DIRECTORY: std::sync::Mutex<()> = std::sync::Mutex::new(());

#[test]
fn new_name_checked_stream_and_late_arrival() {
    let _serial = DIRECTORY.lock().unwrap();
    let files = Folder::new();
    let path = files.file("answer.csv");
    let selected = NewFile::choose(&path).unwrap();
    let fill = |out: &mut dyn Write| {
        out.write_all(b"one\n")?;
        assert!(!path.exists());
        out.write_all(b"two\n")?;
        Ok(2usize)
    };
    let mut other = None;
    let result = selected.publish(8, fill, |rows, n, reader| {
        assert_eq!((rows, n), (2, 8));
        let mut bytes = Vec::new();
        reader.read_to_end(&mut bytes)?;
        assert_eq!(bytes, b"one\ntwo\n");
        let mut claimed = fs::File::create_new(&path)?;
        claimed.write_all(b"claimed")?;
        other = Some(claimed.metadata()?.ino());
        Ok(rows)
    });
    let failure = result.unwrap_err();
    assert_eq!(failure.cause.kind(), io::ErrorKind::AlreadyExists);
    assert!(failure.to_string().contains("Use Save As"));
    assert_eq!(path.metadata().unwrap().ino(), other.unwrap());
    assert_eq!(fs::read(&path).unwrap(), b"claimed");
    assert_eq!(files.names(), ["answer.csv"]);
    assert_eq!(
        NewFile::choose(&path).unwrap_err().cause.kind(),
        io::ErrorKind::AlreadyExists
    );
    let next = files.file("new.csv");
    let written = NewFile::choose(&next)
        .unwrap()
        .publish(
            8,
            |out| out.write_all(b"one\ntwo\n"),
            |(), n, input| {
                assert!(!next.exists());
                let mut bytes = vec![];
                input.read_to_end(&mut bytes)?;
                assert_eq!(bytes, b"one\ntwo\n");
                Ok(n)
            },
        )
        .unwrap();
    assert_eq!(written, (8, 8, Durability::Synced));
    assert_eq!(fs::read(&next).unwrap(), b"one\ntwo\n");
    assert_eq!(next.metadata().unwrap().mode() & 0o777, 0o600);
}

#[test]
fn new_name_on_limit_or_refusal_leaves_no_public_file() {
    let files = Folder::new();
    let path = files.file("draft");
    for fail in 0..3 {
        let result = NewFile::choose(&path).unwrap().publish(
            3,
            |out| {
                out.write_all(b"abc")?;
                if fail == 0 {
                    let _ = out.write_all(b"d");
                }
                if fail == 1 {
                    return Err(io::Error::other("short input"));
                }
                Ok(())
            },
            |(), n, _| -> io::Result<()> {
                assert_eq!((fail, n), (2, 3));
                assert!(!path.exists());
                Err(io::Error::other("receipt denied"))
            },
        );
        assert!(result.is_err());
        assert!(files.names().is_empty());
    }
}

#[test]
fn new_name_project_and_model_keep_their_state() {
    let _serial = DIRECTORY.lock().unwrap();
    let files = Folder::new();
    let original = Model::from_records(support::complete()).unwrap();
    let next = changed(&original, 4.);
    let p = Project::new().unwrap();
    let first = files.file("first.swbpipe");
    assert!(!p.save(&first, &original, &free()).unwrap().replaced);
    let bytes = fs::read(&first).unwrap();
    let old = first.metadata().unwrap().ino();
    let before = p.history(&free()).unwrap();
    assert!(
        p.save(&first, &next, &free())
            .unwrap_err()
            .to_string()
            .contains("Use Save As")
    );
    assert!(
        p.save_model(&first, &next)
            .unwrap_err()
            .to_string()
            .contains("Use Save As")
    );
    assert_eq!(p.history(&free()).unwrap(), before);
    assert_eq!(first.metadata().unwrap().ino(), old);
    assert_eq!(fs::read(&first).unwrap(), bytes);
    let fresh = files.file("second.swbpipe");
    assert!(!p.save(&fresh, &next, &free()).unwrap().replaced);
    let opened = Project::open(&fresh, &free()).unwrap();
    assert_eq!(opened.model.stored(), next.stored());
    assert_eq!(
        opened
            .project
            .model(&original.state_id(), &free())
            .unwrap()
            .stored(),
        original.stored()
    );
    for direct in [false, true] {
        let name = files.file(if direct { "direct.json" } else { "model.json" });
        let write = |model| {
            if direct {
                swbpipe_project_store::save(&name, model).map_err(|e| e.to_string())
            } else {
                p.save_model(&name, model).map_err(|e| e.to_string())
            }
        };
        assert!(!write(&original).unwrap().replaced);
        let before = name.metadata().unwrap().ino();
        assert!(write(&next).unwrap_err().contains("Use Save As"));
        assert_eq!(name.metadata().unwrap().ino(), before);
        assert_eq!(fs::read(&name).unwrap(), original.stored().as_bytes());
    }
}

#[test]
fn new_name_claimed_before_staging_never_starts_a_stream() {
    let files = Folder::new();
    let path = files.file("later.pdf");
    let selected = NewFile::choose(&path).unwrap();
    let mut other = fs::File::create_new(&path).unwrap();
    other.write_all(b"already here").unwrap();
    let failure = selected
        .publish(
            10,
            |_| -> io::Result<()> { panic!("stream started") },
            |_, _, _| Ok(()),
        )
        .unwrap_err();
    assert_eq!(failure.cause.kind(), io::ErrorKind::AlreadyExists);
    assert!(failure.to_string().contains("Use Save As"));
    assert_eq!(
        path.metadata().unwrap().ino(),
        other.metadata().unwrap().ino()
    );
    assert_eq!(fs::read(&path).unwrap(), b"already here");
    assert_eq!(files.names(), ["later.pdf"]);
}

#[test]
fn new_name_moved_parent_is_not_a_new_choice() {
    let files = Folder::new();
    let dir = files.file("chosen");
    let moved = files.file("elsewhere");
    fs::create_dir(&dir).unwrap();
    let path = dir.join("table.csv");
    let selected = NewFile::choose(&path).unwrap();
    let error = selected
        .publish(
            9,
            |writer| writer.write_all(b"staged"),
            |_, _, _| {
                fs::rename(&dir, &moved)?;
                fs::create_dir(&dir)?;
                Ok(())
            },
        )
        .unwrap_err();
    assert!(error.cleanup.is_none());
    assert!(error.to_string().contains("folder"));
    for directory in [dir, moved] {
        assert_eq!(fs::read_dir(directory).unwrap().count(), 0);
    }
}

#[test]
fn new_name_pending_project_remains_available_when_the_name_is_claimed() {
    let _serial = DIRECTORY.lock().unwrap();
    struct Claim<'a>(&'a std::path::Path, std::cell::Cell<Option<u64>>);
    impl swbpipe_project_store::Memory for Claim<'_> {
        fn reserve(
            &self,
            what: &str,
            bytes: u64,
        ) -> Result<Box<dyn swbpipe_project_store::Lease>, String> {
            if what == "saving the project" && self.1.get().is_none() {
                let mut f = fs::File::create_new(self.0).unwrap();
                f.write_all(b"someone else's choice").unwrap();
                self.1.set(Some(f.metadata().unwrap().ino()));
            }
            free().reserve(what, bytes)
        }
    }
    let files = Folder::new();
    let path = files.file("other.swbpipe");
    let project = Project::new().unwrap();
    let model = Model::from_records(support::complete()).unwrap();
    let pending = project.record_state(&model, &free()).unwrap();
    let draft = changed(&model, 9.);
    let before = project.history(&free()).unwrap();
    let claim = Claim(&path, std::cell::Cell::new(None));
    let error = project.save(&path, &draft, &claim).unwrap_err();
    assert!(error.to_string().contains("Use Save As"), "{error}");
    assert_eq!(path.metadata().unwrap().ino(), claim.1.get().unwrap());
    assert_eq!(fs::read(&path).unwrap(), b"someone else's choice");
    assert_eq!(project.history(&free()).unwrap(), before);
    let next = files.file("new.swbpipe");
    assert!(!project.save(&next, &draft, &free()).unwrap().replaced);
    let reopened = Project::open(&next, &free()).unwrap();
    assert_eq!(reopened.model.stored(), draft.stored());
    assert_eq!(
        reopened.project.model(&pending, &free()).unwrap().stored(),
        model.stored()
    );
}
#[test]
fn new_name_search_only_parent_keeps_the_save_but_cannot_confirm_sync() {
    let _serial = DIRECTORY.lock().unwrap();
    use std::os::unix::fs::DirBuilderExt;
    let files = Folder::new();
    let dir = files.file("drop-box");
    fs::DirBuilder::new().mode(0o300).create(&dir).unwrap();
    let path = dir.join("new.swbpipe");
    let original = Model::from_records(support::complete()).unwrap();
    let project = Project::new().unwrap();
    let receipt = project.save(&path, &original, &free()).unwrap();
    assert!(!receipt.replaced);
    assert_eq!(receipt.durability, Durability::Uncertain);
    drop(project);
    let reopened = Project::open(&path, &free()).unwrap();
    assert_eq!(reopened.model.stored(), original.stored());
    drop(reopened);
    // Why: Recursive cleanup cannot list this test's search-only folder.
    fs::remove_file(path).unwrap();
    fs::remove_dir(dir).unwrap();
}

#[test]
fn new_name_real_parent_below_an_alias_still_rejects_a_link_as_the_parent() {
    let _serial = DIRECTORY.lock().unwrap();
    use std::os::unix::fs::symlink;
    let files = Folder::new();
    let root = files.file("real");
    fs::create_dir(&root).unwrap();
    let child = root.join("dir");
    fs::create_dir(&child).unwrap();
    let alias = files.file("alias");
    symlink(&root, &alias).unwrap();
    assert!(NewFile::choose(&alias.join("refuse")).is_err());
    let path = alias.join("dir/document");
    let ((), count, durability) = NewFile::choose(&path)
        .unwrap()
        .publish(2, |file| file.write_all(b"ok"), |_, _, _| Ok(()))
        .unwrap();
    assert_eq!((count, durability), (2, Durability::Synced));
    assert_eq!(fs::read(child.join("document")).unwrap(), b"ok");
}

#[test]
fn new_name_digest_covers_every_chunk_before_final_admission() {
    let _serial = DIRECTORY.lock().unwrap();
    use sha2::{Digest, Sha256};
    let files = Folder::new();
    let path = files.file("answer");
    let bytes = [5u8; 16387];
    let expected: [u8; 32] = Sha256::digest(bytes).into();
    let (receipt, n, _) = NewFile::choose(&path)
        .unwrap()
        .publish_with_digest(
            bytes.len() as u64,
            |out| {
                for chunk in bytes.chunks(301) {
                    out.write_all(chunk)?;
                }
                Ok(7)
            },
            |count, n, digest| {
                assert_eq!(count, 7);
                assert_eq!(n, bytes.len() as u64);
                assert_eq!(digest, expected);
                assert!(!path.exists());
                Ok(digest)
            },
        )
        .unwrap();
    assert_eq!(n, bytes.len() as u64);
    assert_eq!(receipt, expected);
    assert_eq!(fs::read(path).unwrap(), bytes);
}

#[test]
fn new_name_same_length_damage_stops_before_admission() {
    let files = Folder::new();
    let path = files.file("answer");
    let err = NewFile::choose(&path)
        .unwrap()
        .publish_with_digest(
            4,
            |out| {
                out.write_all(b"test")?;
                let folder = fs::read_dir(&files.0)?.next().unwrap()?.path();
                fs::write(folder.join("data"), b"lost")
            },
            |_, _, _| -> io::Result<()> { panic!("accepted a damaged stage") },
        )
        .unwrap_err();
    assert_eq!(err.stage, swbpipe_project_store::Stage::Reopen);
    assert!(err.cleanup.is_none());
    assert!(files.names().is_empty());
}

#[test]
fn a_returned_project_gives_a_receipt_for_each_fresh_save_and_keeps_the_previous_files() {
    use sha2::{Digest, Sha256};

    let _serial = DIRECTORY.lock().unwrap();
    let folder = Folder::new();
    let first = Model::from_records(support::complete()).unwrap();
    let edited = changed(&first, 42.);
    let mut project = Project::new().unwrap();
    let mut previous = Vec::new();
    for (i, model) in [&first, &edited, &first].into_iter().enumerate() {
        let path = folder.file(&format!("Line Δ {i}.swbpipe"));
        let receipt = project.save(&path, model, &free()).unwrap();
        let bytes = fs::read(&path).unwrap();
        assert!(!receipt.replaced);
        assert_eq!(receipt.durability, Durability::Synced);
        assert_eq!(receipt.file.bytes, bytes.len() as u64);
        assert_eq!(receipt.file.state, model.state_id());
        assert_eq!(
            receipt.file.sha256,
            Some(format!("{:x}", Sha256::digest(&bytes)))
        );
        assert_eq!(receipt.file.name, format!("Line Δ {i}.swbpipe"));
        let opened = Project::open(&path, &free()).unwrap();
        assert_eq!(opened.model.stored(), model.stored());
        let history = opened.project.history(&free()).unwrap();
        assert_eq!(history.len(), (i + 1).min(2));
        assert_eq!(history.iter().map(|s| s.saves.len()).sum::<usize>(), i + 1);
        assert_eq!(history, project.history(&free()).unwrap());
        project = opened.project;
        previous.push((path, bytes));
        for (file, expected) in &previous {
            assert!(fs::read(file).unwrap() == *expected);
        }
        assert_eq!(folder.names().len(), i + 1);
    }
}
