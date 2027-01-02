//! The chosen leaf stays free until every byte and both receipts are ready.
use super::*;
use crate::{
    MemoryGrant,
    memory_pool::{MemoryPool, test_host::ScriptedHost},
};
use serde_json::json;
use std::{cell::Cell, fs, path::PathBuf};
use swbpipe_solve_process::counting::measure;

struct Folder(PathBuf);

impl Folder {
    fn new() -> Self {
        let mut bytes = [0; 16];
        getrandom::fill(&mut bytes).unwrap();
        let root =
            std::env::temp_dir().join(format!("staged-csv-{:x}", u128::from_ne_bytes(bytes)));
        fs::create_dir(&root).unwrap();
        Self(root)
    }
    fn target(&self) -> PathBuf {
        self.0.join("Selected Δ.csv")
    }
    fn entries(&self) -> usize {
        fs::read_dir(&self.0).unwrap().count()
    }
}

impl Drop for Folder {
    fn drop(&mut self) {
        fs::remove_dir_all(&self.0).unwrap();
    }
}

const FILE: &[u8] = b"Name,Reading\r\npipe,1.25\r\n";

fn note(name: &str, bytes: u64, durability: Durability) -> Value {
    json!({"outcome":"saved", "file_name":name, "rows":1, "byte_count":bytes, "durability":durability,
        "identity":{"state":"recorded", "solve":"A", "revision":4}, "run":"first"})
}

fn write(output: &mut dyn Write) -> Result<usize, String> {
    output.write_all(FILE).map_err(|error| error.to_string())?;
    Ok(1)
}

#[test]
fn no_public_partial_or_destination_cleanup_on_an_interrupted_stream() {
    let admission = SaveAdmission::default();
    for occupant in [false, true] {
        let folder = Folder::new();
        let path = folder.target();
        let result = save_staged(
            &admission,
            || Ok(Some(path.clone())),
            1,
            |out| {
                out.write_all(b"unfinished").unwrap();
                assert!(!path.exists());
                if occupant {
                    fs::write(&path, b"other application").unwrap();
                }
                Err("injected write failure".into())
            },
            |_, _, _| panic!("cannot admit a failed stream"),
        );
        assert!(result.is_err());
        assert_eq!(folder.entries(), usize::from(occupant));
        if occupant {
            assert_eq!(fs::read(&path).unwrap(), b"other application");
        }
    }
}

#[test]
fn a_late_occupant_wins_after_both_receipts_and_before_placement() {
    let folder = Folder::new();
    let path = folder.target();
    let pool = MemoryPool::new(ScriptedHost::normal());
    let grant = MemoryGrant::new(&pool);
    let admission = SaveAdmission::default();
    let count = Cell::new(0);
    let result = save_staged(
        &admission,
        || Ok(Some(path.clone())),
        1,
        write,
        |name, bytes, durability| {
            assert!(!path.exists());
            let reply = Reply::file(&grant, &note(name, bytes, durability))?;
            count.set(count.get() + 1);
            if durability == Durability::Uncertain {
                fs::write(&path, b"other application").unwrap();
            }
            Ok(reply)
        },
    );
    let reason = result.err().unwrap();
    assert!(reason.contains("new file name"), "{reason}");
    assert_eq!(count.get(), 2);
    assert_eq!(fs::read(&path).unwrap(), b"other application");
    assert_eq!(folder.entries(), 1);
    assert_eq!(pool.reserved_total(), 0);
}

#[test]
fn mismatched_counts_zero_bytes_and_unfunded_notes_never_reach_the_destination() {
    let folder = Folder::new();
    let path = folder.target();
    for fault in ["count", "empty", "note", "unreserved"] {
        let result = save_staged(
            &SaveAdmission::default(),
            || Ok(Some(path.clone())),
            1,
            |out| {
                if fault != "empty" {
                    write(out)?;
                }
                Ok(if fault == "count" { 0 } else { 1 })
            },
            |name, bytes, durability| {
                assert!(matches!(fault, "note" | "unreserved"));
                if fault == "unreserved" {
                    return Ok(note(name, bytes, durability).into());
                }
                Err("refused at admission".into())
            },
        );
        assert!(result.is_err(), "{fault}");
        assert_eq!(folder.entries(), 0, "{fault}");
    }
}

#[test]
fn exactly_two_prepared_replies_fit_before_a_single_direct_window_handoff() {
    let folder = Folder::new();
    let path = folder.target();
    let pool = MemoryPool::new(ScriptedHost::normal());
    let memory = MemoryGrant::new(&pool);
    let admission = SaveAdmission::default();
    let expected = |durability| {
        note(
            path.file_name().unwrap().to_str().unwrap(),
            FILE.len() as u64,
            durability,
        )
    };
    let (a, b) = crate::reply::price(&expected(Durability::Synced)).unwrap();
    let (c, d) = crate::reply::price(&expected(Durability::Uncertain)).unwrap();
    let cost = a + b + c + d;
    let save = || {
        save_staged(
            &admission,
            || Ok(Some(path.clone())),
            1,
            write,
            |name, bytes, status| {
                assert!(!path.exists());
                Reply::file(&memory, &note(name, bytes, status))
            },
        )
    };
    for limit in [a - 1, a + b - 1, a + b + c - 1, cost - 1] {
        pool.configure(limit, limit, false).unwrap();
        assert!(save().is_err());
        assert_eq!(folder.entries(), 0);
        assert_eq!(pool.reserved_total(), 0);
    }
    pool.configure(cost, cost, false).unwrap();
    let reply = save().unwrap();
    assert_eq!(fs::read(&path).unwrap(), FILE);
    assert_eq!(folder.entries(), 1);
    let (status, tree, wire) = match reply.value()["durability"].as_str().unwrap() {
        "synced" => (Durability::Synced, a, b),
        "uncertain" => (Durability::Uncertain, c, d),
        _ => panic!("unknown durability"),
    };
    assert_eq!(reply.value(), &expected(status));
    assert_eq!(pool.reserved_total(), tree + wire);
    pool.configure(0, 0, false).unwrap();
    let (sent, used) = measure(|| reply.into_text(|_| 0));
    let (encoded, lease) = sent.unwrap();
    assert_eq!(used.peak_requested, 0);
    assert_eq!(encoded, expected(status).to_string());
    assert_eq!(pool.reserved_total(), wire);
    drop((encoded, lease));
    assert_eq!(pool.reserved_total(), 0);
}

#[test]
fn only_the_reported_durability_receipt_survives_and_write_size_stays_bounded() {
    let pool = MemoryPool::new(ScriptedHost::normal());
    let memory = MemoryGrant::new(&pool);
    let make = |d| Reply::file(&memory, &note("chosen", 12, d)).unwrap();
    for status in [Durability::Synced, Durability::Uncertain] {
        let replies = Receipts {
            synced: make(Durability::Synced),
            uncertain: make(Durability::Uncertain),
        };
        let reply = replies.placed(status);
        assert_eq!(reply.value(), &note("chosen", 12, status));
        drop(reply);
        assert_eq!(pool.reserved_total(), 0);
    }
    let mut out = Vec::new();
    let mut stream = Chunked(&mut out);
    let bytes = vec![42; MAX_CHUNK_BYTES + 1];
    assert_eq!(stream.write(&bytes).unwrap(), MAX_CHUNK_BYTES);
    stream.write_all(&bytes[MAX_CHUNK_BYTES..]).unwrap();
    assert_eq!(out, bytes);
}

#[test]
fn never_follow_an_occupied_link_or_a_replaced_parent() {
    let root = Folder::new();
    let parent = root.0.join("selected");
    let moved = root.0.join("moved");
    fs::create_dir(&parent).unwrap();
    let path = parent.join("report.csv");
    let original = root.0.join("original.csv");
    fs::write(&original, b"untouched").unwrap();
    std::os::unix::fs::symlink(&original, &path).unwrap();
    let admission = SaveAdmission::default();
    let refuse = |target| {
        save_staged(
            &admission,
            || Ok(Some(target)),
            1,
            |_| panic!("a refused destination was opened"),
            |_, _, _| unreachable!(),
        )
    };
    assert!(refuse(path.clone()).is_err());
    assert_eq!(fs::read(&original).unwrap(), b"untouched");
    assert_eq!(fs::read_link(&path).unwrap(), original);
    fs::remove_file(&path).unwrap();
    assert!(refuse(PathBuf::from("relative.csv")).is_err());
    let pool = MemoryPool::new(ScriptedHost::normal());
    let grant = MemoryGrant::new(&pool);
    let result = save_staged(
        &admission,
        || Ok(Some(path.clone())),
        1,
        write,
        |name, bytes, status| {
            if status == Durability::Uncertain {
                fs::rename(&parent, &moved).unwrap();
                fs::create_dir(&parent).unwrap();
                fs::write(&path, b"other application").unwrap();
            }
            Reply::file(&grant, &note(name, bytes, status))
        },
    );
    assert!(result.is_err());
    assert_eq!(fs::read(&path).unwrap(), b"other application");
    assert_eq!(fs::read_dir(&moved).unwrap().count(), 0);
    assert_eq!(pool.reserved_total(), 0);
}

#[test]
fn refused_final_admission_leaves_a_new_claimant_untouched() {
    let dir = Folder::new();
    let target = dir.target();
    let result = save_staged(
        &SaveAdmission::default(),
        || Ok(Some(target.clone())),
        1,
        write,
        |_, _, _| {
            assert!(!target.exists());
            fs::write(&target, b"unrelated bytes").unwrap();
            Err("injected receipt refusal".into())
        },
    );
    assert!(result.is_err());
    assert_eq!(fs::read(&target).unwrap(), b"unrelated bytes");
    assert_eq!(dir.entries(), 1);
}

#[test]
fn a_failed_stage_directory_cleanup_reports_the_failure_without_deleting_a_foreign_file() {
    let root = Folder::new();
    let path = root.target();
    let result = save_staged(
        &SaveAdmission::default(),
        || Ok(Some(path.clone())),
        1,
        |out| {
            out.write_all(b"partial").unwrap();
            let stage = fs::read_dir(&root.0)
                .unwrap()
                .next()
                .unwrap()
                .unwrap()
                .path();
            fs::write(stage.join("unrelated"), b"other application").unwrap();
            Err("interrupted at row".into())
        },
        |_, _, _| panic!("interrupted stream reached admission"),
    );
    let reason = result.err().unwrap();
    assert!(reason.contains("interrupted at row"), "{reason}");
    assert!(reason.contains("Temporary file cleanup failed"), "{reason}");
    assert!(!path.exists());
    assert_eq!(root.entries(), 1);
    let stage = fs::read_dir(&root.0)
        .unwrap()
        .next()
        .unwrap()
        .unwrap()
        .path();
    assert_eq!(fs::read_dir(&stage).unwrap().count(), 1);
    assert_eq!(
        fs::read(stage.join("unrelated")).unwrap(),
        b"other application"
    );
}

#[test]
fn a_reserved_but_mismatched_receipt_cannot_publish_the_stage() {
    let folder = Folder::new();
    let pool = MemoryPool::new(ScriptedHost::normal());
    let memory = MemoryGrant::new(&pool);
    for field in ["outcome", "file_name", "rows", "byte_count", "durability"] {
        let result = save_staged(
            &SaveAdmission::default(),
            || Ok(Some(folder.target())),
            1,
            write,
            |name, bytes, durability| {
                let mut record = note(name, bytes, durability);
                if durability == Durability::Uncertain {
                    record[field] = Value::Null;
                }
                Reply::file(&memory, &record)
            },
        );
        assert!(result.err().unwrap().contains("receipt"), "{field}");
        assert_eq!(folder.entries(), 0);
        assert_eq!(pool.reserved_total(), 0);
    }
}

#[test]
fn a_stream_exceeding_its_byte_limit_cannot_be_admitted() {
    let folder = Folder::new();
    let result = NewFile::choose(&folder.target()).unwrap().publish(
        3,
        |out| {
            let mut stream = Chunked(out);
            stream.write_all(b"one")?;
            let error = stream.write(b"more").unwrap_err();
            assert_eq!(error.kind(), io::ErrorKind::FileTooLarge);
            Ok(())
        },
        |_, _, _| -> std::io::Result<()> { panic!("an oversize stream reached admission") },
    );
    assert!(result.is_err());
    assert_eq!(folder.entries(), 0);
}

#[test]
fn only_public_collisions_advise_renaming_and_cleanup_failures_stay_visible() {
    let taken = "Choose a new file name. The existing file is unchanged.";
    for stage in [
        Stage::Destination,
        Stage::Create,
        Stage::Write,
        Stage::Flush,
        Stage::Permissions,
        Stage::FileSync,
        Stage::Reopen,
        Stage::Rename,
    ] {
        for cleanup_failed in [false, true] {
            let error = AtomicSaveError {
                stage,
                cause: io::Error::new(io::ErrorKind::AlreadyExists, "original collision"),
                cleanup: cleanup_failed.then(|| io::Error::other("private cleanup fault")),
            };
            let expected = if matches!(stage, Stage::Destination | Stage::Rename) && !cleanup_failed
            {
                taken.to_owned()
            } else {
                error.to_string()
            };
            assert_eq!(
                refusal(error),
                expected,
                "{stage:?}, cleanup failure {cleanup_failed}"
            );
        }
    }
}

#[test]
fn a_claim_at_placement_preserves_both_files_and_reports_failed_cleanup() {
    let root = Folder::new();
    let path = root.target();
    let pool = MemoryPool::new(ScriptedHost::normal());
    let memory = MemoryGrant::new(&pool);
    let unrelated = std::cell::OnceCell::new();
    let result = save_staged(
        &SaveAdmission::default(),
        || Ok(Some(path.clone())),
        1,
        write,
        |name, bytes, status| {
            let reply = Reply::file(&memory, &note(name, bytes, status))?;
            if status == Durability::Uncertain {
                let stage = fs::read_dir(&root.0)
                    .unwrap()
                    .next()
                    .unwrap()
                    .unwrap()
                    .path();
                let other = stage.join("unrelated");
                fs::write(&other, b"keep this file").unwrap();
                unrelated.set(other).unwrap();
                fs::write(&path, b"another writer").unwrap();
            }
            Ok(reply)
        },
    );
    let reason = result.err().unwrap();
    assert!(reason.contains("Use Save As"), "{reason}");
    assert!(reason.contains("Temporary file cleanup failed"), "{reason}");
    let other = unrelated.get().unwrap();
    assert_eq!(fs::read(other).unwrap(), b"keep this file");
    assert_eq!(fs::read_dir(other.parent().unwrap()).unwrap().count(), 1);
    assert_eq!(fs::read(&path).unwrap(), b"another writer");
    assert_eq!(pool.reserved_total(), 0);
}

#[test]
fn a_reserved_value_without_a_prepared_window_reply_cannot_publish() {
    let folder = Folder::new();
    let pool = MemoryPool::new(ScriptedHost::normal());
    let memory = MemoryGrant::new(&pool);
    let result = save_staged(
        &SaveAdmission::default(),
        || Ok(Some(folder.target())),
        1,
        write,
        |name, bytes, status| {
            let crate::Reservation(mut lease) = memory.reserve(0)?;
            let value = crate::reply::project(&mut lease, &note(name, bytes, status))?;
            Ok(Reply::project(value, lease))
        },
    );
    assert!(result.err().unwrap().contains("receipt"));
    assert_eq!(folder.entries(), 0);
    assert_eq!(pool.reserved_total(), 0);
}
