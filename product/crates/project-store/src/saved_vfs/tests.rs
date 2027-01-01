//! Distinguish the rows SQLite already has from reads it sends to the native file.
use super::*;
use crate::{
    Need, NewSolve, Project, Solver,
    atomic_save::tests::SYSTEM_SAVE,
    support::{
        below, complete,
        history::{Folder, cases, changed, free, kinds, table},
    },
};
use std::{fs, os::unix::fs::MetadataExt, path::Path};
use swbpipe_model_records::model::Model;
use swbpipe_results::reader::{Column, Direction, DisplayUnits, Filter, Query, Sort};

#[derive(Clone, Copy, Debug, Default, PartialEq)]
struct Reads {
    calls: usize,
    pages: usize,
}

thread_local! {
    static READS: Cell<Option<Reads>> = const { Cell::new(None) };
}

// Why: SQLite increments its miss count even when the guard refuses to forward the read.
pub(super) fn forwarded(rc: c_int, bytes: c_int) {
    let _ = READS.try_with(|counts| {
        if let Some(mut reads) = counts.get() {
            reads.calls = reads.calls.saturating_add(1);
            if rc == ffi::SQLITE_OK && bytes == 4096 {
                reads.pages = reads.pages.saturating_add(1);
            }
            counts.set(Some(reads));
        }
    });
}

const OLD: f64 = 1234567.25;
const NEW: f64 = 7654321.25;
const N: usize = 81920;

fn save(path: &Path, model: &Model, n: usize, value: f64) {
    let project = Project::new().unwrap();
    let state = project.record_state(model, &free()).unwrap();
    let mut row = kinds()
        .get("element_local_normal_stress_extreme")
        .unwrap()
        .example
        .clone();
    row.value = Some(value);
    row.source_result_refs.clear();
    row.component_body = None;
    let data: Vec<_> = (0..n).map(|i| {
        // Why: Adjacent IDs must live on distant result pages.
        let i = (i % (n / 2)) * 2 + i / (n / 2);
        row.id = format!("result:stress:pipe-RK-0000:midpoint-stress-distribution-shared-location-0000-station-{i:06}:plus");
        row.clone()
    }).collect();
    project
        .record_solve(
            NewSolve {
                state: &state,
                model,
                table: &table("one", &state, &data, false),
                mode: "sparse_interactive",
                solver: Solver::Person,
                build: "overwrite",
                cases: cases(),
            },
            &free(),
        )
        .unwrap();
    let _serial = SYSTEM_SAVE.lock().unwrap();
    project
        .save(
            path,
            &changed(model, if value == OLD { 3.5 } else { 6.5 }),
            &free(),
        )
        .unwrap();
}

#[derive(Clone, Copy, Debug)]
enum Reading {
    Search,
    Id(usize),
    Last,
}

fn trial(folder: &Folder, mode: Reading, rewrite: bool) {
    let path = folder.file("active");
    fs::copy(folder.file("old"), &path).unwrap();
    fs::File::options()
        .write(true)
        .open(&path)
        .unwrap()
        .set_modified(std::time::UNIX_EPOCH)
        .unwrap();
    let before = path.metadata().unwrap();
    let opened = Project::open(&path, &free()).unwrap();
    let source = opened.project.table("one").unwrap();
    let sort = Sort {
        column: Column::Id,
        direction: Direction::Ascending,
    };
    let mut query = Query {
        offset: N,
        limit: 1,
        sort: Some(sort),
        filter: Filter::default(),
        locate: Some(N - 1),
    };
    // Why: Verify once before the race. A name-only sort evicts the final page of values.
    source
        .read(kinds(), 3, Need::Search(1), &free(), |held| {
            if matches!(mode, Reading::Last) {
                assert_eq!(held.page(&query)?.total, N);
            }
            Ok(())
        })
        .unwrap();
    let (sql, nth, need) = match mode {
        Reading::Search => {
            query.filter.text = "7654321.25".into();
            query.sort = None;
            ("SELECT value FROM saved.result ", 1, Need::Search(1))
        }
        Reading::Id(take) => {
            query.offset = 0;
            query.limit = take;
            ("FROM saved.slot ", N + take, Need::Search(take))
        }
        Reading::Last => {
            query.offset = N - 1;
            query.locate = None;
            query.sort = None;
            ("FROM saved.slot ", 1, Need::Rows(1))
        }
    };
    let replacement = folder.file("new");
    let bytes = fs::read(&replacement).unwrap();
    let file = path.clone();
    below::watch_rows(&opened.project.lock().link);
    below::cells();
    let pool = free();
    let mut received = None;
    let answer = source.read_with_model(kinds(), 3, need, &pool, |held, _| {
        below::after_row(sql, nth, move || {
            if rewrite {
                // Why: Check the write outside SQLite so a test failure cannot unwind across C.
                let _ = fs::write(file, bytes);
            }
            READS.set(Some(Reads::default()));
        });
        let page = held.table(&query, DisplayUnits::Stored);
        received = Some(page.map(|p| {
            (
                p.total,
                p.rows
                    .into_iter()
                    .map(|r| (r.ordinal, r.value))
                    .collect::<Vec<_>>(),
            )
        }));
        Ok(())
    });
    let reads = READS.take().expect("missed the requested SQLite boundary");
    let result = received.unwrap();
    assert_eq!(pool.now(), 0);
    assert_eq!(path.metadata().unwrap().ino(), before.ino());
    if rewrite {
        assert!(fs::read(&path).unwrap() == fs::read(replacement).unwrap());
        assert_eq!(reads, Reads::default(), "{mode:?}");
        assert_eq!(result.unwrap_err(), ProjectError::Rewritten.to_string());
        assert!(matches!(answer, Err(ProjectError::Rewritten)));
        assert!(matches!(
            source.recorded_identity(&free()),
            Err(ProjectError::Rewritten)
        ));
        assert!(below::cells().iter().all(|v| v.bits == OLD.to_bits()));
    } else {
        answer.unwrap();
        let expected = match mode {
            Reading::Search => (0, vec![]),
            Reading::Id(take) => (N, (0..take).map(|i| (i * N / 2, Some(OLD))).collect()),
            Reading::Last => (N, vec![(N - 1, Some(OLD))]),
        };
        assert_eq!(result.unwrap(), expected);
        assert!(reads.pages > 0, "{mode:?} did not need a native page");
    }
    println!("{mode:?} rewrite={rewrite} {reads:?}");
}

#[test]
fn a_completed_overwrite_stops_the_next_native_read_even_inside_a_block() {
    let folder = Folder::new();
    let model = Model::from_records(complete()).unwrap();
    save(&folder.file("old"), &model, N, OLD);
    save(&folder.file("new"), &model, N, NEW);
    let size = |name| folder.file(name).metadata().unwrap().len();
    assert_eq!(size("old"), size("new"));
    assert!(size("old") > 4 * crate::format::CACHE_BYTES);
    for mode in [
        Reading::Search,
        Reading::Id(1),
        Reading::Id(2),
        Reading::Last,
    ] {
        trial(&folder, mode, false);
        trial(&folder, mode, true);
    }
}

#[test]
fn only_one_saved_open_can_claim_a_watch_and_failures_release_it() {
    let folder = Folder::new();
    let file = folder.file("nested");
    fs::write(&file, b"not a project").unwrap();
    let origin = Origin::open(&file).unwrap();
    let failure = attach(&origin, |_| {
        assert!(matches!(
            attach(&origin, |_| panic!("nested attach")),
            Err(ProjectError::Refused(_))
        ));
        Err(ProjectError::Empty)
    });
    assert!(matches!(failure, Err(ProjectError::Empty)));
    assert_eq!(Arc::strong_count(&origin.watch), 1);

    let db = crate::format::workspace().unwrap();
    let moved = folder.file("moved");
    fs::rename(&file, &moved).unwrap();
    assert!(crate::format::attach_saved(&db, &origin, "saved").is_err());
    assert_eq!(Arc::strong_count(&origin.watch), 1);
    fs::rename(&moved, &file).unwrap();
    assert!(crate::format::attach_saved(&db, &origin, "saved").is_err());
    drop(db);
    assert_eq!(Arc::strong_count(&origin.watch), 1);
    assert!(OPENING.take().is_none());
    assert!(!BUSY.get());
}

#[test]
fn the_saved_handle_follows_the_file_across_threads_and_save_as() {
    let folder = Folder::new();
    let file = folder.file("project #1 ? Δ");
    let moved = folder.file("moved");
    let dest = folder.file("copy");
    let model = Model::from_records(complete()).unwrap();
    // SAFETY: A null name requests the current default without changing it.
    let default = unsafe { ffi::sqlite3_vfs_find(ptr::null()) };
    save(&file, &model, 2, OLD);
    let opened = Project::open(&file, &free()).unwrap();
    let weak = |project: &Project| Arc::downgrade(&project.lock().origin.as_ref().unwrap().watch);
    let original = weak(&opened.project);
    {
        let store = opened.project.lock();
        let mapped: i64 = store
            .link
            .pragma_query_value(Some("saved"), "mmap_size", |row| row.get(0))
            .unwrap();
        assert_eq!(mapped, 0);
        let writer = rusqlite::Connection::open(&file).unwrap();
        writer.busy_timeout(std::time::Duration::ZERO).unwrap();
        let mut stmt = store.link.prepare("SELECT * FROM saved.state").unwrap();
        let mut rows = stmt.query([]).unwrap();
        assert!(rows.next().unwrap().is_some());
        let busy = writer.execute_batch("BEGIN EXCLUSIVE").unwrap_err();
        assert_eq!(busy.sqlite_error_code(), Some(ffi::ErrorCode::DatabaseBusy));
        drop(rows);
        writer.execute_batch("BEGIN EXCLUSIVE; ROLLBACK").unwrap();
    }
    let snapshot = opened.project.checkpoint(&free()).unwrap();
    fs::rename(&file, &moved).unwrap();
    fs::write(&file, b"new occupant").unwrap();
    std::thread::spawn(move || {
        let resumed = snapshot.resume(&free()).unwrap();
        resumed.verify("one", &free()).unwrap();
    })
    .join()
    .unwrap();
    opened.project.verify("one", &free()).unwrap();
    {
        let _serial = SYSTEM_SAVE.lock().unwrap();
        opened.project.save(&dest, &opened.model, &free()).unwrap();
    }
    assert!(original.upgrade().is_none());
    assert_eq!(fs::read(file).unwrap(), b"new occupant");
    let current = weak(&opened.project);
    opened.project.verify("one", &free()).unwrap();
    drop(opened);
    assert!(current.upgrade().is_none());
    // SAFETY: Both pointers name registry entries and are only compared.
    assert_eq!(default, unsafe { ffi::sqlite3_vfs_find(ptr::null()) });
    // Why: Even identical bytes written over a moved file change its modification time.
    fs::File::options()
        .write(true)
        .open(&dest)
        .unwrap()
        .set_modified(std::time::UNIX_EPOCH)
        .unwrap();
    let bytes = fs::read(&dest).unwrap();
    let copy = Project::open(&dest, &free()).unwrap();
    copy.project.verify("one", &free()).unwrap();
    let changed = folder.file("last");
    fs::rename(&dest, &changed).unwrap();
    fs::write(&changed, bytes).unwrap();
    assert!(matches!(
        copy.project.verify("one", &free()),
        Err(ProjectError::Rewritten)
    ));
}
