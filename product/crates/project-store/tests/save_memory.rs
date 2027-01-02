//! Copying new work into a project with history fits the grant before publishing the new file.
pub mod support;
use std::{
    alloc::{GlobalAlloc, Layout, System},
    cell::Cell,
    fs,
    sync::atomic::{AtomicUsize, Ordering::SeqCst},
};
use support::{
    below::{count_requests, sqlite_bytes},
    history::{Folder, Pool, every_row, free, record, rows, telling},
};
use swbpipe_model_records::model::Model;
use swbpipe_project_store::{
    Annotation, CaseEnd, CaseOutcome, Entry, Lease, Memory, NewSolve, Project, ProjectError, Solver,
};

// Why: A single test owns these process-wide counters and SQLite reports its requests separately.
struct Counted;
#[global_allocator]
static COUNTED: Counted = Counted;
static LIVE: AtomicUsize = AtomicUsize::new(0);
static HIGH: AtomicUsize = AtomicUsize::new(0);

// SAFETY: Both operations forward the layout and allocation unchanged.
unsafe impl GlobalAlloc for Counted {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        let at = unsafe { System.alloc(layout) };
        if !at.is_null() {
            HIGH.fetch_max(
                LIVE.fetch_add(layout.size(), SeqCst) + layout.size(),
                SeqCst,
            );
        }
        at
    }

    unsafe fn dealloc(&self, at: *mut u8, layout: Layout) {
        LIVE.fetch_sub(layout.size(), SeqCst);
        unsafe { System.dealloc(at, layout) }
    }
}

fn peak<T>(act: impl FnOnce() -> T) -> (T, u64) {
    let (sql, _) = sqlite_bytes();
    let rust = LIVE.load(SeqCst);
    HIGH.store(rust, SeqCst);
    let result = act();
    // Why: Adding the separate peaks also covers the case in which they coincide.
    let bytes = HIGH.load(SeqCst) - rust;
    (result, bytes as u64 + sqlite_bytes().1.saturating_sub(sql))
}

fn pending(project: &Project, model: &Model, name: &str, pool: &Pool) {
    let state = model.state_id();
    let table = telling("{}", name, &state, &[], false);
    let cases = (0..8)
        .map(|i| CaseOutcome {
            basis: "load_case".into(),
            id: format!("L{i}"),
            result: CaseEnd::NotSolved {
                reason: "Pipe\n".repeat(196608),
                places: vec!["span".into()],
            },
        })
        .collect();
    let solve = NewSolve {
        state: &state,
        model,
        table: &table,
        mode: "sparse_interactive",
        solver: Solver::Person,
        build: "0.0.0",
        cases,
    };
    project.record_solve(solve, pool).unwrap();
}

#[test]
fn an_append_takes_the_memory_for_its_widest_row_before_publishing_the_new_file() {
    count_requests();
    annotations();
    old_and_new_annotations();
    scattered_labels();
    failed_batch();
    let folder = Folder::new();
    let source = folder.file("source.swbpipe");
    let model = Model::from_records(support::complete()).unwrap();
    let old = Project::new().unwrap();
    record(&old, &model, "first", &rows(1.0));
    old.save(&source, &model, &free()).unwrap();
    drop(old);
    let earlier = fs::read(&source).unwrap();
    let label = |name: &str| Annotation {
        name: name.into(),
        tags: vec!["chosen".into()],
        notes: "notes".into(),
    };
    let state = model.state_id();
    let mut grant = 0;
    // Why: Two pending solves of the same width must fit the grant for the first.
    for count in [1, 2] {
        let path = if count == 1 {
            folder.file("copy.swbpipe")
        } else {
            folder.file("two.swbpipe")
        };
        let project = Project::open(&source, &free()).unwrap().project;
        let reader = project.table("first").unwrap();
        let expected = every_row(&reader);
        let kept = free();
        for name in ["second", "third"].into_iter().take(count) {
            pending(&project, &model, name, &kept);
        }
        project
            .label_state(&state, &label("state label"), &kept)
            .unwrap();
        project
            .label_solve("second", &label("solve label"), &kept)
            .unwrap();
        let mut numbers = rows(2.0);
        numbers[0].value = Some(-0.0);
        record(&project, &model, "numbers", &numbers);
        let history = project.history(&free()).unwrap();
        let before = kept.now();
        let budget = if count == 1 {
            free()
        } else {
            for limit in [0, grant - 1] {
                let short = Pool::of(limit);
                let (refused, used) = peak(|| project.save(&path, &model, &short));
                assert!(
                    matches!(refused, Err(ProjectError::Memory { .. })),
                    "{refused:?}"
                );
                assert!(used < 512 * 1024, "loaded {used} before admission");
                assert_eq!(short.now(), 0);
                assert_eq!(kept.now(), before);
                assert_eq!(project.history(&free()).unwrap(), history);
                assert!(!path.exists());
                assert!(fs::read(&source).unwrap() == earlier);
                assert_eq!(folder.names(), ["copy.swbpipe", "source.swbpipe"]);
                assert_eq!(every_row(&reader), expected);
            }
            Pool::of(grant)
        };
        let (answer, used) = peak(|| project.save(&path, &model, &budget));
        assert!(!answer.unwrap().replaced);
        println!("{count} pending, took {}, used {used}", budget.most());
        assert!(used <= budget.most());
        if count == 1 {
            grant = budget.most();
        } else {
            assert_eq!(budget.most(), grant);
        }
        assert_eq!(budget.now(), 0);
        assert_eq!(kept.now(), 0);
        assert_eq!(every_row(&reader), expected);
        let reopened = Project::open(&path, &free()).unwrap().project;
        let saved = reopened.history(&free()).unwrap();
        assert_eq!(saved[0].label, label("state label"));
        assert_eq!(saved[0].solves.len(), count + 2);
        let copied = every_row(&reopened.table("numbers").unwrap());
        assert_eq!(copied[0].value.unwrap().to_bits(), (-0.0_f64).to_bits());
        for solve in &saved[0].solves {
            reopened.verify(&solve.solve, &free()).unwrap();
            let prior = history[0]
                .solves
                .iter()
                .find(|s| s.solve == solve.solve)
                .unwrap();
            assert_eq!(solve.label, prior.label);
            assert_eq!(solve.cases, prior.cases);
        }
        assert!(fs::read(&source).unwrap() == earlier);
        if count == 2 {
            // Why: The retained solves are already in the base file.
            let fresh = folder.file("retained.swbpipe");
            let base = fs::read(&path).unwrap();
            let answer = reopened.save(&fresh, &model, &Pool::of(grant - 1)).unwrap();
            assert!(!answer.replaced);
            assert!(fs::read(&path).unwrap() == base);
            let kept = Project::open(&fresh, &free()).unwrap().project;
            for solve in &saved[0].solves {
                kept.verify(&solve.solve, &free()).unwrap();
            }
        }
    }

    // Why: The SQLite counters belong to this process, so the other transfers share this test.
    for field in ["body", "component", "notes"] {
        let project = Project::open(&source, &free()).unwrap().project;
        let mut entry = support::exchange::import("invented");
        let mut value = support::exchange::value(-0.0, "case", None);
        let mut note = label("first");
        let wide = "x".repeat(10 * 1024 * 1024);
        match field {
            "body" => {
                let Entry::Import(import) = &mut entry else {
                    unreachable!()
                };
                import.unread.push(wide);
            }
            "component" => value.component = wide,
            _ => note.notes = wide,
        }
        project.label_solve("first", &note, &free()).unwrap();
        project
            .record_entry(
                "entry",
                &entry,
                Some(&state),
                None,
                std::slice::from_ref(&value),
                &free(),
            )
            .unwrap();
        // Why: Pricing must not fetch the text, even for the WITHOUT ROWID table.
        let path = folder.file(&format!("entry-{field}.swbpipe"));
        let short = Pool::of(20 * 1024 * 1024);
        let (refused, used) = peak(|| project.save(&path, &model, &short));
        assert!(matches!(refused, Err(ProjectError::Memory { .. })));
        assert!(used < 512 * 1024, "{field} loaded {used} before admission");
        assert_eq!(short.now(), 0);
        let budget = free();
        let (saved, used) = peak(|| project.save(&path, &model, &budget));
        assert!(!saved.unwrap().replaced);
        assert!(
            used <= budget.most(),
            "{field} held {used} of {}",
            budget.most()
        );
        assert_eq!(budget.now(), 0);
        let reopened = Project::open(&path, &free()).unwrap().project;
        let (stored, values) = reopened.entry("entry", &free()).unwrap();
        assert!(stored == entry && values == [value]);
        assert_eq!(values[0].value.to_bits(), (-0.0_f64).to_bits());
        let saved = reopened.history(&free()).unwrap();
        assert!(
            saved[0]
                .solves
                .iter()
                .any(|s| s.solve == "first" && s.label == note)
        );
    }
}

fn short_model() -> Model {
    let mut draft = support::complete();
    draft.project.fields.clear();
    draft.records.clear();
    Model::from_records(draft).unwrap()
}

fn note(bytes: usize) -> Annotation {
    Annotation {
        name: "label".into(),
        tags: vec!["tag".into()],
        notes: "x".repeat(bytes),
    }
}

// Why: The larger grant to reopen the finished file cannot pay for an earlier journal.
struct Transfer<'a> {
    pool: &'a Pool,
    before_open: Cell<u64>,
}

impl Memory for Transfer<'_> {
    fn reserve(&self, what: &str, bytes: u64) -> Result<Box<dyn Lease>, String> {
        if what == "opening the project" {
            self.before_open.set(self.pool.most());
        }
        self.pool.reserve(what, bytes)
    }
}

fn transfer(project: &Project, path: &std::path::Path, model: &Model, budget: &Pool, kind: &str) {
    let before = budget.now();
    let memory = Transfer {
        pool: budget,
        before_open: Cell::new(0),
    };
    let (answer, used) = peak(|| project.save(path, model, &memory));
    assert!(!answer.unwrap().replaced);
    let grant = memory.before_open.get() - before;
    println!("{kind} peak {used} of {grant} for transfer");
    assert!(used <= grant);
    assert_eq!(budget.now(), 0);
}

fn annotations() {
    const MIB: usize = 1024 * 1024;
    let model = short_model();
    let state = model.state_id();
    for legacy in [false, true] {
        let folder = Folder::new();
        let path = folder.file("notes.swbpipe");
        let source = folder.file("legacy.json");
        let project = if legacy {
            swbpipe_project_store::save(&source, &model).unwrap();
            Project::open(&source, &free()).unwrap().project
        } else {
            Project::new().unwrap()
        };
        project.record_state(&model, &free()).unwrap();
        project
            .label_state(&state, &note(18 * MIB), &free())
            .unwrap();
        let short = Pool::of(12 * MIB as u64);
        let (refused, used) = peak(|| project.save(&path, &model, &short));
        assert!(matches!(refused, Err(ProjectError::Memory { .. })));
        assert!(used < 512 * 1024);
        assert_eq!(short.now(), 0);
        assert!(!path.exists());
        assert_eq!(source.exists(), legacy);
        transfer(&project, &path, &model, &free(), "fresh");
        if legacy {
            assert!(fs::read(&source).unwrap() == model.stored().as_bytes());
        }
        let earlier = fs::read(&path).unwrap();
        let next = folder.file("continued.swbpipe");
        let mut limit = 0;
        for attempt in 0..3 {
            let opened = Project::open(&path, &free()).unwrap().project;
            let shared = match attempt {
                0 => free(),
                1 => Pool::of(limit - 1),
                _ => Pool::of(limit),
            };
            opened.label_state(&state, &note(2), &shared).unwrap();
            let before = shared.now();

            match attempt {
                0 => {
                    transfer(
                        &opened,
                        &folder.file("copy.swbpipe"),
                        &model,
                        &shared,
                        "copy",
                    );
                    limit = shared.most();
                }
                1 => {
                    let old = fs::read(&path).unwrap();
                    let (answer, used) = peak(|| opened.save(&next, &model, &shared));
                    assert!(!next.exists());
                    assert!(matches!(answer, Err(ProjectError::Memory { .. })));
                    assert!(
                        used < 4 * 1024 * 1024,
                        "read the old note before admission: {used}"
                    );
                    assert_eq!(shared.now(), before);
                    assert!(fs::read(&path).unwrap() == old);
                    assert_eq!(opened.history(&free()).unwrap()[0].label, note(2));
                }
                _ => transfer(&opened, &next, &model, &shared, "continue"),
            }
        }
        assert!(fs::read(&path).unwrap() == earlier);
        assert_eq!(
            Project::open(&next, &free())
                .unwrap()
                .project
                .history(&free())
                .unwrap()[0]
                .label,
            note(2)
        );
    }

    let folder = Folder::new();
    let path = folder.file("pair.swbpipe");
    let project = Project::new().unwrap();
    record(&project, &model, "old", &rows(1.0));
    project
        .label_state(&state, &note(14 * MIB), &free())
        .unwrap();
    project
        .label_solve("old", &note(14 * MIB), &free())
        .unwrap();
    transfer(&project, &path, &model, &free(), "pair");
    project.label_solve("old", &note(1), &free()).unwrap();
    project
        .label_state(&state, &note(12 * MIB), &free())
        .unwrap();
    let earlier = fs::read(&path).unwrap();
    let next = folder.file("reuse.swbpipe");
    transfer(&project, &next, &model, &free(), "reuse");
    assert!(fs::read(&path).unwrap() == earlier);
    let path = next;
    let opened = Project::open(&path, &free()).unwrap().project;
    let history = opened.history(&free()).unwrap();
    assert!(history[0].label == note(12 * MIB));
    assert_eq!(history[0].solves[0].label, note(1));
    opened.verify("old", &free()).unwrap();
}

fn old_and_new_annotations() {
    const MIB: usize = 1024 * 1024;
    let folder = Folder::new();
    let path = folder.file("labels.swbpipe");
    let model = short_model();
    let state = model.state_id();
    let project = Project::new().unwrap();
    record(&project, &model, "wide", &rows(1.0));
    project
        .label_solve("wide", &note(25 * MIB), &free())
        .unwrap();
    transfer(&project, &path, &model, &free(), "wide solve label");
    // Why: Saving a new state label searches past a different solve label already in the file.
    for size in [2, 10 * MIB] {
        let project = Project::open(&path, &free()).unwrap().project;
        project.label_state(&state, &note(size), &free()).unwrap();
        let copy = folder.file(&format!("other-{size}.swbpipe"));
        transfer(&project, &copy, &model, &free(), "new state label");
        let opened = Project::open(&copy, &free()).unwrap().project;
        let history = opened.history(&free()).unwrap();
        assert!(history[0].label == note(size));
        assert!(history[0].solves[0].label == note(25 * MIB));
        opened.verify("wide", &free()).unwrap();
    }
}

fn scattered_labels() {
    use rusqlite::Connection;
    use sha2::{Digest, Sha256};
    let folder = Folder::new();
    let path = folder.file("index.swbpipe");
    let model = short_model();
    Project::new()
        .unwrap()
        .save(&path, &model, &free())
        .unwrap();
    // Why: Seed the index directly so the trial needs no large solved table in memory.
    {
        let mut file = Connection::open(&path).unwrap();
        let tx = file.transaction().unwrap();
        let mut add = tx
            .prepare("INSERT INTO label(id,hash,text) VALUES (?1,?2,?3)")
            .unwrap();
        for i in 1..=760_000 {
            let text = format!("old{i}");
            let hash = i64::from_be_bytes(Sha256::digest(text.as_bytes())[..8].try_into().unwrap());
            add.execute((i, hash, text)).unwrap();
        }
        drop(add);
        tx.commit().unwrap();
    }
    let project = Project::open(&path, &free()).unwrap().project;
    let row = rows(1.0).remove(0);
    let many: Vec<_> = (0..60_000)
        .map(|i| {
            let mut row = row.clone();
            row.id = format!("new{i}");
            row.entity_ref = format!("point{i}");
            row
        })
        .collect();
    record(&project, &model, "new", &many);
    drop(many);
    let earlier = fs::read(&path).unwrap();
    let next = folder.file("scattered.swbpipe");
    transfer(&project, &next, &model, &free(), "scattered");
    assert!(fs::read(&path).unwrap() == earlier);
    let path = next;
    let reopened = Project::open(&path, &free()).unwrap().project;
    reopened.verify("new", &free()).unwrap();
    assert_eq!(reopened.table("new").unwrap().len(), 60_001);
}

fn failed_batch() {
    let folder = Folder::new();
    let path = folder.file("rollback.swbpipe");
    let model = Model::from_records(support::complete()).unwrap();
    let edited = support::history::changed(&model, 42.);
    Project::new()
        .unwrap()
        .save(&path, &model, &free())
        .unwrap();
    // Why: A late refusal follows already committed batches of new labels and shapes on the private file.
    rusqlite::Connection::open(&path)
        .unwrap()
        .execute_batch(
            "CREATE TRIGGER stop_new BEFORE INSERT ON solve
         BEGIN SELECT RAISE(ABORT, 'trial refusal'); END;",
        )
        .unwrap();
    let project = Project::open(&path, &free()).unwrap().project;
    let old = fs::read(&path).unwrap();
    record(&project, &model, "pending", &rows(2.0));
    let before = project.history(&free()).unwrap();
    let next = folder.file("uncommitted.swbpipe");
    let short = Pool::of(10 * 1024 * 1024);
    assert!(matches!(
        project.save(&next, &edited, &short),
        Err(ProjectError::Memory { .. })
    ));
    assert_eq!(short.now(), 0);
    assert!(!next.exists());
    assert!(fs::read(&path).unwrap() == old);
    assert_eq!(project.history(&free()).unwrap(), before);
    let pool = free();
    for _ in 0..2 {
        let failure = project.save(&next, &edited, &pool).unwrap_err();
        assert!(failure.to_string().contains("trial refusal"), "{failure}");
        assert_eq!(pool.now(), 0);
        assert_eq!(fs::read(&path).unwrap(), old);
        assert_eq!(folder.names(), ["rollback.swbpipe"]);
        assert_eq!(project.history(&free()).unwrap(), before);
        project.verify("pending", &free()).unwrap();
    }
}
