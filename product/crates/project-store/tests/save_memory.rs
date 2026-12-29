//! Copying new work into a project with history fits the grant before replacing the file.
pub mod support;
use std::{
    alloc::{GlobalAlloc, Layout, System},
    fs,
    sync::atomic::{AtomicUsize, Ordering::SeqCst},
};
use support::{
    below::{count_requests, sqlite_bytes},
    history::{Folder, Pool, every_row, free, record, rows, telling},
};
use swbpipe_model_records::model::Model;
use swbpipe_project_store::{
    Annotation, CaseEnd, CaseOutcome, Entry, NewSolve, Project, ProjectError, Solver,
};

// One test in this process. SQLite reports its own requests separately.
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
    // A conservative comparison even if the peaks occur at different times.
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
fn an_append_takes_the_memory_for_its_widest_row_before_replacing_the_chosen_file() {
    count_requests();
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
    // The first append establishes the exact grant on another path. Replacing
    // the source with two equally wide pending solves must fit the same grant.
    for count in [1, 2] {
        let path = if count == 1 {
            folder.file("copy.swbpipe")
        } else {
            source.clone()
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
                assert_eq!(fs::read(&path).unwrap(), earlier);
                assert_eq!(folder.names(), ["copy.swbpipe", "source.swbpipe"]);
                assert_eq!(every_row(&reader), expected);
            }
            Pool::of(grant)
        };
        let (answer, used) = peak(|| project.save(&path, &model, &budget));
        assert_eq!(answer.unwrap().replaced, count == 2);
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
        if count == 1 {
            assert_eq!(fs::read(&source).unwrap(), earlier);
        } else {
            // The retained solves are already in the base file.
            reopened.save(&path, &model, &Pool::of(grant - 1)).unwrap();
        }
    }

    // SQLite's counters belong to this process. Keep the other transfers in the same test.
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
        // Enough for the fixed save work. Pricing must not fetch the text,
        // including the notes in the WITHOUT ROWID table.
        let path = folder.file("entry.swbpipe");
        let short = Pool::of(20 * 1024 * 1024);
        let (refused, used) = peak(|| project.save(&path, &model, &short));
        assert!(matches!(refused, Err(ProjectError::Memory { .. })));
        assert!(used < 512 * 1024, "{field} loaded {used} before admission");
        assert_eq!(short.now(), 0);
        let budget = free();
        let (saved, used) = peak(|| project.save(&path, &model, &budget));
        saved.unwrap();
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
