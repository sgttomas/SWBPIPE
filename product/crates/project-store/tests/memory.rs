//! Each act takes the memory it needs before it loads anything, and holds no more than it took.
pub mod support;
use rusqlite::{Connection, ffi};
use sha2::{Digest, Sha256};
use std::{
    alloc::{GlobalAlloc, Layout, System},
    any::Any,
    cell::RefCell,
    path::Path,
    sync::{
        Mutex, MutexGuard, PoisonError,
        atomic::{AtomicUsize, Ordering},
    },
};
use support::{
    below::{cells, count_requests, forget_connections, pages_fetched, sqlite_bytes, watch},
    history::{
        CONTEXT, Folder, Pool, cases, changed, damage, every_row, free, groups, kinds, record,
        rows, table, telling,
    },
    runs::{evaluations, reason, run},
};
use swbpipe_model_records::model::Model;
use swbpipe_project_store::{
    Annotation, Entry, Evaluation, Import, ImportedValue, Need, NewSolve, Project, ProjectError,
    Run, Solver,
};
use swbpipe_results::reader::{Basis, Column, ComponentBody, Direction, Filter, Query, Row, Sort};

struct Counted;
static NOW: AtomicUsize = AtomicUsize::new(0);
static MOST: AtomicUsize = AtomicUsize::new(0);

// SAFETY: Every call goes to the system allocator with the arguments it was given.
unsafe impl GlobalAlloc for Counted {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        let now = NOW.fetch_add(layout.size(), Ordering::SeqCst) + layout.size();
        MOST.fetch_max(now, Ordering::SeqCst);
        let result = unsafe { System.alloc(layout) };
        if !result.is_null() {
            support::below::live_change(layout.size(), 0);
        }
        result
    }
    unsafe fn dealloc(&self, at: *mut u8, layout: Layout) {
        NOW.fetch_sub(layout.size(), Ordering::SeqCst);
        unsafe { System.dealloc(at, layout) }
        support::below::live_change(0, layout.size());
    }
}

#[global_allocator]
static COUNTED: Counted = Counted;

// Why: The counters belong to the process, so one measurement runs at a time.
static ALONE: Mutex<()> = Mutex::new(());

fn alone() -> MutexGuard<'static, ()> {
    count_requests();
    ALONE.lock().unwrap_or_else(PoisonError::into_inner)
}

fn peak<T>(act: impl FnOnce() -> T) -> (T, u64) {
    let (sqlite, _) = sqlite_bytes();
    let rust = NOW.load(Ordering::SeqCst);
    MOST.store(rust, Ordering::SeqCst);
    let answer = act();
    let rust = MOST.load(Ordering::SeqCst) - rust;
    let (_, most) = sqlite_bytes();
    (answer, rust as u64 + most.saturating_sub(sqlite))
}

fn metered<T>(name: &str, act: impl Fn(&Pool) -> Result<T, ProjectError>) {
    prepared(name, || (), |(), pool| act(pool));
}

fn prepared<P, T>(
    name: &str,
    before: impl Fn() -> P,
    act: impl Fn(&P, &Pool) -> Result<T, ProjectError>,
) {
    let pool = free();
    let ready = before();
    let (answer, measured) = peak(|| act(&ready, &pool));
    answer.unwrap();
    let taken = pool.most();
    println!("{name} took {taken}, held {measured}");
    assert!(taken > 0, "{name} asked for nothing");
    assert!(measured <= taken, "{name} held {measured} of {taken}");
    act(&before(), &Pool::of(taken)).unwrap();
    let ready = before();
    let short = Pool::of(taken - 1);
    let (refused, _) = peak(|| act(&ready, &short).map(drop));
    assert!(
        matches!(refused, Err(ProjectError::Memory { .. })),
        "{name}"
    );
    let (refused, held) = peak(|| act(&ready, &Pool::of(0)).map(drop));
    assert!(
        matches!(refused, Err(ProjectError::Memory { .. })),
        "{name}"
    );
    assert!(
        held < 512 * 1024,
        "{name} loaded {held} bytes before asking"
    );
    assert_eq!(short.now(), 0, "{name} kept memory after a refusal");
}

fn many() -> Vec<Row> {
    let few = rows(1.0);
    let mut all = Vec::new();
    for copy in 0..60 {
        for row in &few {
            let mut row = row.clone();
            row.id = format!("{copy}:{}", row.id);
            row.value = row.value.map(|v| v * 0.5);
            all.push(row);
        }
    }
    all
}

fn query(sort: Option<Column>, limit: usize) -> Query {
    Query {
        filter: Filter::default(),
        sort: sort.map(|column| Sort {
            column,
            direction: Direction::Ascending,
        }),
        offset: 0,
        limit,
        locate: None,
    }
}

#[test]
fn sqlite_is_measured_by_what_it_asks_for() {
    let _alone = alone();
    let (before, _) = sqlite_bytes();
    // Why: The system may answer the request with this larger block.
    drop(vec![1_u8; 14_000_000]);
    // SAFETY: The block is not used and is given back once.
    let added = unsafe {
        let block = ffi::sqlite3_malloc(8_100_000);
        let added = sqlite_bytes().0 - before;
        ffi::sqlite3_free(block);
        added
    };
    assert_eq!(added, 8_100_000);
}

#[test]
fn an_older_solve_never_copies_an_oversized_state_hash() {
    let _alone = alone();
    watch();
    let folder = Folder::new();
    let path = folder.file("healthy.swbpipe");
    let broken = folder.file("broken.swbpipe");
    let first = Model::from_records(support::complete()).unwrap();
    let latest = changed(&first, 44.0);
    {
        let project = Project::new().unwrap();
        record(&project, &first, "older", &rows(1.0)[..1]);
        project
            .save(&folder.file("before.swbpipe"), &first, &free())
            .unwrap();
        project.save(&path, &latest, &free()).unwrap();
    }
    std::fs::copy(&path, &broken).unwrap();
    damage(
        &broken,
        "UPDATE state SET hash = CAST(zeroblob(10000000) AS TEXT) WHERE id = 1",
    );
    let open = |path: &Path| {
        cells();
        let opened = Project::open(path, &free()).unwrap();
        assert_eq!(opened.model.stored(), latest.stored());
        assert!(cells().is_empty());
        opened.project
    };
    let pool = free();
    open(&path).verify("older", &pool).unwrap();
    let price = pool.most();
    assert_eq!(cells().len(), 2);
    assert!(price > FIXED);
    let old_time = folder.file("old-time.swbpipe");
    std::fs::copy(&path, &old_time).unwrap();
    // Why: The time belongs to the history. A solve with its original model is still verifiable.
    damage(
        &old_time,
        "UPDATE state SET recorded = CAST(zeroblob(10000000) AS TEXT) WHERE id = 1",
    );
    for file in [&path, &broken, &old_time] {
        let bad_history = file != &path;
        let bad_hash = file == &broken;
        for visited in [false, true] {
            let ready = || {
                let project = open(file);
                if visited {
                    let history = project.history(&free());
                    if bad_history {
                        assert!(matches!(history, Err(ProjectError::Damaged(_))));
                    } else {
                        assert_eq!(history.unwrap().len(), 2);
                    }
                    assert!(cells().is_empty());
                }
                project
            };
            let project = ready();
            // Why: Looking up the table has no grant and must not copy unbounded state text.
            let (table, held) = support::below::live_peak(|| project.table("older"));
            println!("Table {file:?}, visited {visited}, held {held}");
            assert!(cells().is_empty());
            assert!(held < 512 * 1024, "table held {held}");
            if bad_hash {
                assert!(
                    matches!(table, Err(ProjectError::Damaged(reason)) if reason.contains("older"))
                );
            } else {
                assert_eq!(table.unwrap().len(), 2);
            }
            for limit in [price, price - 1, FIXED, FIXED - 1, 0] {
                let project = ready();
                let pool = Pool::of(limit);
                let (result, held) = support::below::live_peak(|| project.verify("older", &pool));
                let taken = pool.most();
                println!("Verify limit {limit}, took {taken}, held {held}");
                assert_eq!(pool.now(), 0);
                if taken == 0 {
                    assert!(held < 512 * 1024, "verify held {held} before the grant");
                } else {
                    assert!(held <= taken, "verify held {held} of {taken}");
                }
                if limit < price {
                    assert!(matches!(result, Err(ProjectError::Memory { .. })));
                    assert_eq!(
                        taken,
                        if bad_history && limit >= FIXED {
                            FIXED
                        } else {
                            0
                        }
                    );
                } else {
                    assert_eq!(taken, price);
                    if !bad_hash {
                        result.unwrap();
                        assert_eq!(cells().len(), 2);
                        continue;
                    }
                    assert!(
                        matches!(result, Err(ProjectError::Damaged(reason)) if reason.contains("older"))
                    );
                }
                assert!(cells().is_empty());
            }
        }
    }
}

#[test]
fn reading_an_older_model_takes_the_cache_before_measuring_the_row() {
    let _alone = alone();
    watch();
    let folder = Folder::new();
    let path = folder.file("models.swbpipe");
    let earlier = Model::from_records(support::complete()).unwrap();
    let latest = changed(&earlier, 44.0);
    let state = earlier.state_id();
    {
        let project = Project::new().unwrap();
        project
            .save(&folder.file("before.swbpipe"), &earlier, &free())
            .unwrap();
        project.save(&path, &latest, &free()).unwrap();
    }
    let sound = folder.file("sound.swbpipe");
    std::fs::copy(&path, &sound).unwrap();
    let read = |limit| {
        let opened = Project::open(&path, &free()).unwrap();
        assert_eq!(opened.model.stored(), latest.stored());
        let pool = Pool::of(limit);
        cells();
        let (answer, held) = support::below::live_peak(|| opened.project.model(&state, &pool));
        let taken = pool.most();
        println!("Earlier model limit {limit}, took {taken}, held {held}");
        assert!(cells().is_empty());
        assert_eq!(pool.now(), 0);
        if taken == 0 {
            assert!(held < 512 * 1024, "model held {held} before its grant");
        } else {
            assert!(held <= taken, "model held {held} of {taken}");
        }
        (answer, taken)
    };
    let (model, price) = read(u64::MAX);
    assert_eq!(model.unwrap().stored(), earlier.stored());
    assert!(price > FIXED);
    // Why: A damaged history time leaves the earlier model intact.
    for fields in [
        &["recorded"][..],
        &["bytes"],
        &["weight"],
        &["recorded", "bytes"],
    ] {
        std::fs::copy(&sound, &path).unwrap();
        for field in fields {
            damage(
                &path,
                &format!(
                    "UPDATE state SET {field} = CAST(zeroblob(10000000) AS TEXT) WHERE id = 1"
                ),
            );
        }
        for limit in [0, FIXED - 1] {
            let (refused, taken) = read(limit);
            assert!(matches!(refused, Err(ProjectError::Memory { .. })));
            assert_eq!(taken, 0);
        }
        if fields == ["recorded"] {
            assert!(matches!(
                read(price - 1).0,
                Err(ProjectError::Memory { .. })
            ));
            let (valid, taken) = read(price);
            assert_eq!(valid.unwrap().stored(), earlier.stored());
            assert_eq!(taken, price);
        } else {
            for limit in [FIXED, u64::MAX] {
                let (refused, taken) = read(limit);
                assert!(matches!(refused, Err(ProjectError::Database(_))));
                assert_eq!(taken, FIXED);
            }
        }
    }
}

#[test]
fn each_act_holds_no_more_than_it_took_and_loads_nothing_when_refused() {
    let _alone = alone();
    let folder = Folder::new();
    let kinds = kinds();
    let model = Model::from_records(support::complete()).unwrap();
    let all = many();
    // Why: A message can be larger than all the rows of the solve that gave it.
    let long: String = (0..400_000_u64)
        .map(|n| format!("{} ", n * 7919 % 100_003))
        .collect();
    let solved = telling(&long, "run", &model.state_id(), &all, true);
    let next = table("next", &model.state_id(), &all, true);
    let solve = |table| NewSolve {
        state: "",
        model: &model,
        table,
        mode: "sparse_interactive",
        solver: Solver::Person,
        build: "0.0.0",
        cases: cases(),
    };
    let state = model.state_id();
    let path = folder.file("line.swbpipe");
    {
        let project = Project::new().unwrap();
        project.record_state(&model, &free()).unwrap();
        let first = NewSolve {
            state: &state,
            ..solve(&solved)
        };
        project.record_solve(first, &free()).unwrap();
        project.save(&path, &model, &free()).unwrap();
    }
    metered("opening", |pool| Project::open(&path, pool));
    let old = folder.file("line.json");
    swbpipe_project_store::save(&old, &model).unwrap();
    metered("opening a model file", |pool| Project::open(&old, pool));
    let project = Project::open(&path, &free()).unwrap().project;
    metered("the history", |pool| project.history(pool));
    metered("the messages", |pool| project.context("run", pool));
    metered("a state's model", |pool| project.model(&state, pool));
    metered("checking a solve", |pool| project.verify("run", pool));
    let unread = || Project::open(&path, &free()).unwrap().project;
    prepared("a first page, with the check", unread, |project, pool| {
        let stored = project.table("run")?;
        stored.read(kinds.clone(), 0, Need::Rows(1000), pool, |held| {
            held.page(&query(None, 1000)).map(|page| page.rows.len())
        })
    });
    let stored = project.table("run").unwrap();
    metered("a member's field", |pool| stored.spans(all.len(), pool));
    for (name, need, sort, limit) in [
        ("a page", Need::Rows(1000), None, 1000),
        ("a small page", Need::Rows(1), None, 1),
        (
            "a page by value",
            Need::Search(1000),
            Some(Column::Value),
            1000,
        ),
        ("a page by name", Need::Search(1000), Some(Column::Id), 1000),
        (
            "a page by entity",
            Need::Search(10),
            Some(Column::Entity),
            10,
        ),
    ] {
        let query = query(sort, limit);
        metered(name, |pool| {
            stored.read(kinds.clone(), 0, need.clone(), pool, |held| {
                held.page(&query).map(|page| page.rows.len())
            })
        });
    }
    metered("an array", |pool| {
        let basis = Basis::new("load_case", "SUS:1");
        let need = Need::Group {
            basis: Some(basis.clone()),
            kind: "global_nodal_displacement_x".into(),
        };
        stored.read(kinds.clone(), 0, need, pool, |held| {
            held.view_array(&basis, "global_nodal_displacement_x")
                .map(|array| array.entries.len())
        })
    });
    metered("the quantities of a solve", |pool| {
        stored.read(kinds.clone(), 0, Need::Quantities, pool, |held| {
            held.quantities().map(|quantities| quantities.len())
        })
    });
    // Why: The member field recorded beside these rows belongs to a case as well.
    let in_a_case = 1 + all.iter().filter(|row| row.basis_ref.is_some()).count();
    let price = |need| stored.price(&need).unwrap();
    let every_kind = |case: &str| {
        let basis = Some(Basis::new("load_case", case));
        let groups = kinds
            .declarations()
            .map(|one| (basis.clone(), one.kind.clone()));
        price(Need::Evaluation(groups.collect()))
    };
    let each = price(Need::Rows(2)) - price(Need::Rows(1));
    let in_it = all
        .iter()
        .filter(|row| row.basis_ref == Some(Basis::new("load_case", "SUS:1")));
    let in_it = 1 + in_it.count() as u64;
    // Why: The fixed part of a price would hide a group that was left out of it.
    assert_eq!(every_kind("SUS:1"), every_kind("none:") + in_it * each);
    metered("every array of a solve at once", |pool| {
        let cases = [
            ("load_case", "SUS:1"),
            ("load_case", "Δ hot"),
            ("combination", "SUS:1"),
        ];
        stored.read(kinds.clone(), 0, groups(&cases), pool, |held| {
            let mut arrays = Vec::new();
            for (ty, id) in cases {
                for kind in kinds.declarations() {
                    arrays.push(held.array(&Basis::new(ty, id), &kind.kind)?.entries);
                }
            }
            assert_eq!(arrays.iter().map(Vec::len).sum::<usize>(), in_a_case);
            Ok(arrays.len())
        })
    });
    metered("the messages and the rows they name", |pool| {
        stored.read(kinds.clone(), 0, Need::Messages, pool, |held| {
            let messages = held.context()?.into_owned();
            let page = held.page(&query(Some(Column::Id), 1000))?;
            Ok((messages.len(), page.rows.len()))
        })
    });
    let unasked = stored.read(kinds.clone(), 0, Need::Search(1000), &free(), |held| {
        held.context().map(|messages| messages.len())
    });
    assert!(unasked.unwrap_err().to_string().contains("did not ask"));
    let fresh = || Project::open(&path, &free()).unwrap().project;
    prepared("recording a solve", fresh, |project, pool| {
        let next = NewSolve {
            state: &state,
            ..solve(&next)
        };
        project.record_solve(next, pool)
    });
    let edited = changed(&model, 44.0);
    let new_state = edited.state_id();
    let revised = table("revised", &new_state, &all, true);
    prepared("a solve and its new state", fresh, |project, pool| {
        let revised = NewSolve {
            state: &new_state,
            model: &edited,
            ..solve(&revised)
        };
        project.record_solved_state(revised, pool)
    });
    prepared("recording a state", fresh, |project, pool| {
        project.record_state(&edited, pool)
    });
    // Why: Each loan trial must reach memory admission at a fresh destination.
    let attempt = std::cell::Cell::new(0);
    let next_file = || {
        let n = attempt.get();
        attempt.set(n + 1);
        folder.file(&format!("attempt-{n}.swbpipe"))
    };
    prepared("saving an edit", fresh, |project, pool| {
        project.save(&next_file(), &edited, pool)
    });
    prepared(
        "saving a new solve",
        || {
            let project = fresh();
            let next = NewSolve {
                state: &state,
                ..solve(&next)
            };
            project.record_solve(next, &free()).unwrap();
            project
        },
        |project, pool| project.save(&next_file(), &model, pool),
    );
}

#[test]
fn unsaved_work_keeps_its_memory_until_it_is_saved() {
    let _alone = alone();
    let folder = Folder::new();
    let model = Model::from_records(support::complete()).unwrap();
    let project = Project::new().unwrap();
    let pool = free();
    let state = project.record_state(&model, &pool).unwrap();
    let table = table("run", &state, &many(), true);
    let solve = NewSolve {
        state: &state,
        model: &model,
        table: &table,
        mode: "sparse_interactive",
        solver: Solver::Person,
        build: "0.0.0",
        cases: cases(),
    };
    project.record_solve(solve, &pool).unwrap();
    let kept = pool.now();
    assert!(kept > 1_000_000 && kept < pool.most(), "{kept}");
    project
        .save(&folder.file("line.swbpipe"), &model, &pool)
        .unwrap();
    assert_eq!(pool.now(), 0);
}

#[test]
fn each_act_on_a_run_holds_no_more_than_it_took() {
    let _alone = alone();
    let folder = Folder::new();
    let model = Model::from_records(support::complete()).unwrap();
    let state = model.state_id();
    let all = many();
    let long = "Δx".repeat(300_000);
    let project = Project::new().unwrap();
    record(&project, &model, "one", &all);
    let path = folder.file("line.swbpipe");
    project.save(&path, &model, &free()).unwrap();
    // Why: Many short texts, a few long ones and none at all each press on another part of the price.
    let forms = evaluations();
    let some = |n: usize| {
        let mut one = forms[n % forms.len()].clone();
        for place in &mut one.places {
            place.entity = format!("pipe:{n}");
        }
        for entered in &mut one.entered {
            entered.read.value = n as f64;
        }
        for reading in &mut one.readings {
            reading.ordinal = (n % all.len()) as u64;
        }
        one
    };
    let bare = |n: usize| Evaluation {
        readings: vec![],
        ..forms[2 + n % 2].clone()
    };
    let wordy = |n: usize| {
        let mut one = forms[4].clone();
        one.result = Err(vec![reason("LONG", &format!("{n} {long}"))]);
        one.places[0].entity = format!("{n}{long}");
        one.entered[0].input_id = format!("{long}{n}");
        one
    };
    let mut heavy = run();
    heavy.rules_without_a_case = vec![long.clone(); 2];
    let few = run();
    type Make<'a> = &'a dyn Fn(usize) -> Evaluation;
    let sizes: [(&str, &Run, usize, Make); 4] = [
        ("many texts", &few, 200, &some),
        ("no texts", &few, 200, &bare),
        ("long texts", &few, 4, &wordy),
        ("a heavy head", &heavy, 3, &bare),
    ];
    for (what, run, count, make) in sizes {
        let fresh = || Project::open(&path, &free()).unwrap().project;
        let keep = |project: &Project, pool: &Pool| {
            project.record_run(run, || (0..count).map(make), &state, "one", pool)
        };
        prepared(&format!("recording {what}"), fresh, keep);
        let project = fresh();
        let name = keep(&project, &free()).unwrap().name;
        let kept = folder.file(&format!("kept-{what}.swbpipe"));
        project.save(&kept, &model, &free()).unwrap();
        let fresh = || Project::open(&kept, &free()).unwrap().project;
        prepared(&format!("recording {what} again"), fresh, keep);
        prepared(&format!("checking {what}"), fresh, |project, pool| {
            project.standings(&name, "LONG", pool)
        });
        let project = fresh();
        let last = [count as u64 - 1, 0];
        project.run_at(&name, &last, &free()).unwrap();
        metered(&format!("listing {what}"), |pool| project.runs(pool));
        metered(&format!("the head of {what}"), |pool| {
            project.run(&name, pool)
        });
        metered(&format!("the outcomes of {what}"), |pool| {
            project.standings(&name, "LONG", pool)
        });
        metered(&format!("a page of {what}"), |pool| {
            project.run_page(&name, 0, 1000, pool)
        });
        metered(&format!("two of {what}"), |pool| {
            project.run_at(&name, &last, pool)
        });
    }
}

#[test]
fn a_large_run_is_priced_by_its_evaluations() {
    let _alone = alone();
    let folder = Folder::new();
    let model = Model::from_records(support::complete()).unwrap();
    let state = model.state_id();
    let project = Project::new().unwrap();
    record(&project, &model, "one", &rows(1.0));
    let path = folder.file("line.swbpipe");
    // Why: Below some megabytes the fixed part of a price would hide a wrong share for each one.
    let forms = evaluations();
    let made = |n: usize| {
        let mut one = forms[0].clone();
        one.places[0].entity = format!("pipe:{n}");
        one.entered[1].read.value = n as f64;
        one
    };
    let held = |what: &str, act: &mut dyn FnMut(&Pool)| {
        let pool = free();
        let ((), held) = peak(|| act(&pool));
        println!("{what} took {}, held {held}", pool.most());
        assert!(held > 8_000_000, "{what} held only {held}");
        assert!(held <= pool.most(), "{what} held {held} of {}", pool.most());
    };
    let mut name = String::new();
    held("a large run", &mut |pool| {
        let kept = project.record_run(&run(), || (0..40_000).map(made), &state, "one", pool);
        name = kept.unwrap().name;
    });
    project.save(&path, &model, &free()).unwrap();
    let project = Project::open(&path, &free()).unwrap().project;
    held("a large page", &mut |pool| {
        let page = project.run_page(&name, 0, 10_000, pool).unwrap();
        assert_eq!(page.evaluations.len(), 10_000);
    });
}

// Why: Each of these once held more than it had asked for, or read before it asked.
#[test]
fn nothing_of_a_run_is_read_or_copied_before_its_memory_is_taken() {
    let _alone = alone();
    watch();
    let folder = Folder::new();
    let model = Model::from_records(support::complete()).unwrap();
    let state = model.state_id();
    let project = Project::new().unwrap();
    record(&project, &model, "one", &rows(1.0));
    let all = evaluations();
    let keep = |pool: &Pool| {
        let kept = project.record_run(&run(), || all.iter().cloned(), &state, "one", pool);
        kept.unwrap().name
    };
    let name = keep(&free());
    let path = folder.file("line.swbpipe");
    project.save(&path, &model, &free()).unwrap();
    let project = Project::open(&path, &free()).unwrap().project;
    project.run_page(&name, 0, 5, &free()).unwrap();
    let long = "z".repeat(15_000_000);
    let within = |what: &str, act: &dyn Fn(&Pool)| {
        let pool = free();
        let ((), held) = peak(|| act(&pool));
        assert!(held <= pool.most(), "{what} held {held} of {}", pool.most());
    };
    within("looking for a long code", &|pool| {
        let standings = project.standings(&name, &long, pool).unwrap();
        assert!(standings.iter().all(|one| !one.coded));
    });
    let stored = project.table("one").unwrap();
    let absent = Basis::new("load_case", long.clone());
    let needs = [
        Need::Evaluation(vec![(
            Some(absent.clone()),
            "global_nodal_displacement_x".into(),
        )]),
        Need::Group {
            basis: Some(absent.clone()),
            kind: long.clone(),
        },
    ];
    for need in needs {
        // Why: The need is the caller's own. A copy made during the act would be counted as the store's.
        let need = RefCell::new(Some(need));
        within("a group that is not there", &|pool| {
            let kinds = kinds();
            let need = need.borrow_mut().take().unwrap();
            let read = stored.read(kinds, 0, need, pool, |held| {
                Ok(held.array(&absent, "global_nodal_displacement_x").is_ok())
            });
            read.unwrap();
        });
    }
    let refused = Pool::of(0);
    drop(cells());
    // Why: A person must learn that memory was short, and not that the run is damaged.
    let grown = |limit: u64| match project.run_page(&name, 0, 5, &Pool::of(limit)) {
        Ok(_) => true,
        Err(refusal @ ProjectError::Memory { .. }) => {
            let said = refusal.to_string();
            assert!(said.contains("not enough memory for") && !said.contains("damaged"));
            false
        }
        Err(other) => panic!("{other}"),
    };
    let unread = || Project::open(&path, &free()).unwrap().project;
    for limit in (0..40).map(|step| step * 500_000) {
        match unread().run_page(&name, 0, 5, &Pool::of(limit)) {
            Ok(_) | Err(ProjectError::Memory { .. }) => {}
            Err(other) => panic!("a first page at {limit}: {other}"),
        }
    }
    let (mut least, mut enough) = (0, 1 << 30);
    while enough - least > 1 {
        let middle = (least + enough) / 2;
        drop(cells());
        match grown(middle) {
            true => enough = middle,
            false => {
                least = middle;
                assert!(
                    cells().is_empty(),
                    "refused at {middle} after reading a value"
                );
            }
        }
    }
    assert!(project.run_page(&name, 0, 5, &refused).is_err());
    assert!(cells().is_empty());
    assert!(grown(enough));
    // Why: Each value once. One of the three outcomes and one of the four results have none.
    let read = cells()
        .iter()
        .filter(|cell| cell.class == support::below::REAL)
        .count();
    assert_eq!(read, 2 + 3 + 4);
    let import = Entry::Import(Import {
        format: "invented".into(),
        file: "line.csv".into(),
        sha256: "b".repeat(64),
        unread: vec![],
    });
    let number = |unit: &str| ImportedValue {
        value: 1.0,
        unit: unit.into(),
        quantity: "force".into(),
        component: "x".into(),
        axes: "global".into(),
        case: "one".into(),
        item: "1".into(),
        place: None,
    };
    for (name, unit) in [("short", "N"), ("long", &*long), ("another", "N")] {
        let kept = project.record_entry(name, &import, None, None, &[number(unit)], &free());
        kept.unwrap();
    }
    let note = |notes: &str| Annotation {
        notes: notes.into(),
        ..Annotation::default()
    };
    let path = folder.file("entries.swbpipe");
    project.save(&path, &model, &free()).unwrap();
    let project = Project::open(&path, &free()).unwrap().project;
    for name in ["short", "another"] {
        within("a short record beside a long one", &|pool| {
            project.entry(name, pool).unwrap();
        });
    }
    project.label_solve("one", &note(&long), &free()).unwrap();
    within("a short label beside a long one", &|pool| {
        project.label_state(&state, &note("other"), pool).unwrap();
    });
    let mut named = rows(2.0);
    named[3].entity_ref = "h".repeat(15_000_000);
    record(&project, &model, "one long name", &named);
    let stored = project.table("one long name").unwrap();
    project.verify("one long name", &free()).unwrap();
    let ask = |need: Need| stored.read(kinds(), 0, need, &free(), |_| Ok(()));
    ask(Need::Rows(1)).unwrap();
    let absent = Basis::new("load_case", "z".repeat(12_000_000));
    let need = Need::Evaluation(vec![(Some(absent), named[1].kind.clone())]);
    let need = RefCell::new(Some(need));
    // Why: The rest of the act asks for much more. Only a refusal shows what measuring held.
    let pool = Pool::of(4_718_592);
    let need = need.borrow_mut().take().unwrap();
    let (refused, held) = peak(|| stored.read(kinds(), 0, need, &pool, |_| Ok(())).map(drop));
    assert!(refused.is_err());
    assert!(held <= 4_718_592, "measuring a long name held {held}");
    let broken = folder.file("broken.swbpipe");
    std::fs::copy(&path, &broken).unwrap();
    damage(
        &broken,
        "UPDATE imported SET entry = 1 WHERE octet_length(unit) > 9",
    );
    let opened = Project::open(&broken, &free()).unwrap().project;
    within("a list with a long number that is not a run's", &|pool| {
        assert!(opened.runs(pool).is_err());
    });
    for act in [
        "UPDATE reason SET message = printf('%.*c', 15000000, 'a') WHERE number = 0",
        "UPDATE reason SET code = printf('%.*c', 15000000, 'a') WHERE number = 0",
        "UPDATE entered SET unit = printf('%.*c', 15000000, 'a') WHERE number = 0",
        "UPDATE label SET text = printf('%.*c', 15000000, 'a')
         WHERE id = (SELECT max(name) FROM detail)",
    ] {
        std::fs::copy(&path, &broken).unwrap();
        damage(&broken, act);
        let opened = Project::open(&broken, &free()).unwrap().project;
        within(act, &|pool| {
            assert!(opened.standings(&name, "", pool).is_err(), "{act}");
        });
    }
}

type Plant = fn(&Project, usize) -> Box<dyn Any>;

fn nothing(_: &Project, _: usize) -> Box<dyn Any> {
    Box::new(())
}

fn arrays(project: &Project, solves: usize) -> Box<dyn Any> {
    let read = |n| {
        let table = project.table(&format!("run {n}")).unwrap();
        let rows = every_row(&table);
        rows.iter().map(|row| row.value).collect::<Vec<_>>()
    };
    Box::new((0..solves).map(read).collect::<Vec<_>>())
}

fn notes(_: &Project, solves: usize) -> Box<dyn Any> {
    Box::new((0..solves).map(|n| (n, n as f64)).collect::<Vec<_>>())
}

fn retained(path: &Path, solves: usize, plant: Plant) -> (u64, u64) {
    forget_connections();
    drop(cells());
    let before = NOW.load(Ordering::SeqCst);
    let opened = Project::open(path, &free()).unwrap();
    let table = opened.project.table("run 0").unwrap();
    let page = table
        .read(kinds(), 0, Need::Rows(50), &free(), |held| {
            held.page(&query(None, 50)).map(|page| page.rows)
        })
        .unwrap();
    let planted = plant(&opened.project, solves);
    // Why: What the trial itself noted about the cells is not the store's.
    drop(cells());
    let kept = NOW.load(Ordering::SeqCst) - before;
    let pages = pages_fetched(1);
    drop((planted, page, table, opened));
    (kept as u64, pages)
}

fn middle(mut runs: Vec<u64>) -> (u64, u64) {
    runs.sort_unstable();
    (runs[runs.len() / 2], runs[runs.len() - 1] - runs[0])
}

#[test]
fn opening_a_project_does_not_scan_the_solve_name_index() {
    let _alone = alone();
    watch();
    let folder = Folder::new();
    let model = Model::from_records(support::complete()).unwrap();
    let project = Project::new().unwrap();
    let mut made = 0;
    let pages = [1, 16, 256, 1024].map(|count| {
        for n in made..count {
            // Why: Short names can hide a scan of the entire index in a few pages.
            record(&project, &model, &format!("run {n:0209}"), &[]);
        }
        made = count;
        let path = folder.file(&format!("{count}.swbpipe"));
        project.save(&path, &model, &free()).unwrap();
        let reads = (0..5).map(|_| {
            forget_connections();
            let opened = Project::open(&path, &free()).unwrap();
            assert_eq!(opened.solves, count);
            let pages = pages_fetched(1);
            drop(opened);
            pages
        });
        middle(reads.collect())
    });
    println!("Open pages (median, spread) for 1, 16, 256, 1024 solves: {pages:?}");
    assert!(pages[2].0 <= pages[1].0 + 12, "{pages:?}");
    assert!(pages[3].0 <= pages[2].0 + 12, "{pages:?}");
}

#[test]
fn memory_and_pages_read_do_not_grow_with_the_number_of_solves() {
    let _alone = alone();
    watch();
    kinds();
    let folder = Folder::new();
    let model = Model::from_records(support::complete()).unwrap();
    let few = rows(1.0);
    // Why: Rows named alike share their names. A new name for each solve makes every table grow.
    let series = [1, 16, 256];
    let paths = series.map(|solves| {
        let project = Project::new().unwrap();
        for n in 0..solves {
            let mut rows = few.clone();
            rows[40].value = Some(n as f64);
            rows[41].id = format!("only in {n}");
            rows[41].entity_ref = format!("place {n}");
            record(&project, &model, &format!("run {n}"), &rows);
        }
        let path = folder.file(&format!("{solves:03}.swbpipe"));
        project.save(&path, &model, &free()).unwrap();
        path
    });
    let measure = |plant: Plant| {
        let points: Vec<_> = paths
            .iter()
            .zip(series)
            .map(|(path, solves)| {
                let runs: Vec<_> = (0..5).map(|_| retained(path, solves, plant)).collect();
                let heap = middle(runs.iter().map(|run| run.0).collect());
                let pages = middle(runs.iter().map(|run| run.1).collect());
                (heap, pages.0)
            })
            .collect();
        println!("(median heap, spread), pages at {series:?} {points:?}");
        points
    };
    let grew = |points: &[((u64, u64), u64)]| points[2].0.0 > points[1].0.0 + points[1].0.1;
    let store = measure(nothing);
    assert!(!grew(&store), "{store:?}");
    // Why: A table of sixteen times the solves adds at most a level to each search tree.
    assert!(store[2].1 <= store[1].1 + 12, "{store:?}");
    assert!(
        grew(&measure(notes)),
        "a small note about each solve went unnoticed"
    );
    let whole = measure(arrays);
    assert!(grew(&whole), "every value of every solve went unnoticed");
    assert!(
        whole[2].1 > whole[1].1 + 12,
        "reading every solve went unnoticed"
    );
}

// Why: Each of these once held more than it had asked for.
#[test]
fn unusually_long_text_is_priced_before_it_is_copied() {
    let _alone = alone();
    let folder = Folder::new();
    let model = Model::from_records(support::complete()).unwrap();
    let state = model.state_id();
    // Why: Shorter text could hide inside the fixed part of what an act asks for.
    let long = "Δx".repeat(2_700_000);
    let mut wide = rows(1.0);
    for (n, row) in wide.iter_mut().enumerate() {
        row.id = format!("{}:{}:x", &long[..9000], n % 3);
    }
    let wide: Vec<_> = (0..12).flat_map(|_| wide.clone()).collect();
    let path = folder.file("line.swbpipe");
    let project = Project::new().unwrap();
    record(&project, &model, "plain", &rows(1.0));
    record(&project, &model, "wide", &wide);
    let mut named = rows(2.0);
    named[3].entity_ref = long.clone();
    record(&project, &model, "one long name", &named);
    project.save(&path, &model, &free()).unwrap();
    let fresh = || Project::open(&path, &free()).unwrap().project;
    let project = fresh();
    metered("checking a solve beside a long name", |pool| {
        project.verify("plain", pool)
    });
    let stored = project.table("wide").unwrap();
    stored
        .read(kinds(), 0, Need::Rows(1), &free(), |_| Ok(()))
        .unwrap();
    let told = telling(&long, "told", &state, &rows(1.0), true);
    let solve = NewSolve {
        state: &state,
        model: &model,
        table: &told,
        mode: "",
        solver: Solver::Person,
        build: "0.0.0",
        cases: vec![],
    };
    project.record_solve(solve, &free()).unwrap();
    let told = project.table("told").unwrap();
    // Why: Few and short rows. Only the messages can account for what is held.
    for need in [Need::Messages, Need::Evaluation(vec![])] {
        metered(&format!("long messages alone, {need:?}"), |pool| {
            told.read(kinds(), 0, need.clone(), pool, |held| {
                held.context().map(|messages| messages.len())
            })
        });
    }
    metered("ordering long names", |pool| {
        stored.read(kinds(), 0, Need::Search(1), pool, |held| {
            held.page(&query(Some(Column::Id), 1))
                .map(|page| page.total)
        })
    });
    let label = Annotation {
        name: "n".into(),
        tags: vec!["t".into()],
        notes: long.clone(),
    };
    prepared("a long note", fresh, |project, pool| {
        project.label_state(&state, &label, pool)
    });
    let mut distinct = rows(1.0);
    for (n, row) in distinct.iter_mut().enumerate() {
        row.entity_ref = format!("{n} {}", &long[..9000]);
    }
    record(&project, &model, "distinct", &distinct);
    let mut linked = rows(1.0);
    for row in &mut linked {
        row.source_result_refs = (0..80).map(|n| format!("source {n}")).collect();
    }
    let linked: Vec<_> = (0..8).flat_map(|_| linked.clone()).collect();
    record(&project, &model, "linked", &linked);
    for name in ["distinct", "linked"] {
        let stored = project.table(name).unwrap();
        for column in [Column::Entity, Column::Value] {
            metered(&format!("ordering the {name} rows"), |pool| {
                stored.read(kinds(), 0, Need::Search(10), pool, |held| {
                    held.page(&query(Some(column), 10)).map(|page| page.total)
                })
            });
        }
    }
    let mut repeated = rows(1.0);
    for row in &mut repeated[..20] {
        row.source_result_refs = vec!["the same source".into(); 20_000];
    }
    let mut spread = rows(1.0);
    for row in &mut spread {
        row.source_result_refs = vec!["the same source".into(); 600];
    }
    for rows in [&repeated, &spread] {
        let solved = table("repeated links", &state, rows, true);
        prepared("recording repeated links", fresh, |project, pool| {
            let solve = NewSolve {
                state: &state,
                model: &model,
                table: &solved,
                mode: "sparse_interactive",
                solver: Solver::Person,
                build: "0.0.0",
                cases: vec![],
            };
            project.record_solve(solve, pool)
        });
        let project = fresh();
        record(&project, &model, "repeated links", rows);
        metered("checking repeated links", |pool| {
            project.verify("repeated links", pool)
        });
        let stored = project.table("repeated links").unwrap();
        metered("a page of repeated links", |pool| {
            stored.read(kinds(), 0, Need::Rows(1000), pool, |held| {
                held.page(&query(None, 1000)).map(|page| page.rows.len())
            })
        });
    }
    let solved = table("many links", &state, &linked, true);
    prepared("recording many links", fresh, |project, pool| {
        let solve = NewSolve {
            state: &state,
            model: &model,
            table: &solved,
            mode: "sparse_interactive",
            solver: Solver::Person,
            build: "0.0.0",
            cases: vec![],
        };
        project.record_solve(solve, pool)
    });
    let value = |case: &str, place: &str| ImportedValue {
        value: 1.0,
        unit: "N".into(),
        quantity: "force".into(),
        component: "x".into(),
        axes: "global".into(),
        case: case.into(),
        item: "10".into(),
        place: Some(place.into()),
    };
    let import_of = |unread: &str| {
        Entry::Import(Import {
            format: "invented".into(),
            file: "x".into(),
            sha256: "a".repeat(64),
            unread: vec![unread.into()],
        })
    };
    let import = import_of(&long);
    for values in [[value(&long, "i")], [value("OPE", &long)]] {
        prepared("importing long text", fresh, |project, pool| {
            project.record_entry("import", &import, Some(&state), None, &values, pool)
        });
    }
    let project = fresh();
    for n in 0..300 {
        let values = [value(&long[..3000], "i")];
        let name = format!("import {n}");
        project
            .record_entry(
                &name,
                &import_of(&long[..3000]),
                Some(&state),
                None,
                &values,
                &free(),
            )
            .unwrap();
    }
    let many = folder.file("many.swbpipe");
    project.save(&many, &model, &free()).unwrap();
    let project = Project::open(&many, &free()).unwrap().project;
    metered("listing the records", |pool| project.entries(pool));
    metered("reading a record", |pool| project.entry("import 7", pool));
    let solved = telling(&long, "next", &state, &wide, true);
    let ends = || {
        let mut ends = cases();
        ends[0].id = long.clone();
        ends
    };
    // Why: A copy made during the act would be counted as the store's.
    let recorded = || (fresh(), RefCell::new(vec![ends(), ends()]));
    prepared(
        "a solve with long messages",
        recorded,
        |(project, ends), pool| {
            let solve = NewSolve {
                state: &state,
                model: &model,
                table: &solved,
                mode: "sparse_interactive",
                solver: Solver::Person,
                build: "0.0.0",
                cases: ends.borrow_mut().pop().unwrap(),
            };
            project.record_solve(solve, pool)
        },
    );
    let project = fresh();
    let solve = NewSolve {
        state: &state,
        model: &model,
        table: &table("ends", &state, &rows(3.0), true),
        mode: "sparse_interactive",
        solver: Solver::Person,
        build: "0.0.0",
        cases: ends(),
    };
    project.record_solve(solve, &free()).unwrap();
    metered("checking a solve with a long case name", |pool| {
        project.verify("ends", pool)
    });
}

#[test]
fn unsaved_records_and_labels_keep_only_the_memory_they_added() {
    let _alone = alone();
    let folder = Folder::new();
    let model = Model::from_records(support::complete()).unwrap();
    let pool = free();
    let project = Project::new().unwrap();
    let state = project.record_state(&model, &pool).unwrap();
    let label = |name: String| Annotation {
        name,
        tags: vec![],
        notes: String::new(),
    };
    let act = |n: usize| {
        let import = Entry::Import(Import {
            format: "invented".into(),
            file: format!("file {n}"),
            sha256: "a".repeat(64),
            unread: vec!["Something the reader could not read".into()],
        });
        project
            .record_entry(
                &format!("import {n}"),
                &import,
                Some(&state),
                None,
                &[],
                &pool,
            )
            .unwrap();
    };
    act(0);
    let (sqlite, _) = sqlite_bytes();
    let held = pool.now();
    (1..=2000).for_each(act);
    let added = sqlite_bytes().0 - sqlite;
    let kept = pool.now() - held;
    println!("2000 records added {added} and keep {kept}");
    assert!(kept >= added && kept < added * 2, "{kept} of {added}");
    project
        .label_state(&state, &label("name 0000".into()), &pool)
        .unwrap();
    let held = pool.now();
    for n in 1..=500 {
        let label = label(format!("name {n:04}"));
        project.label_state(&state, &label, &pool).unwrap();
    }
    assert_eq!(pool.now(), held, "a new name for one state took more room");
    let nowhere = folder.file("missing").join("line.swbpipe");
    let edited = changed(&model, 44.0);
    project.save(&nowhere, &edited, &pool).unwrap_err();
    assert_eq!(pool.now(), held, "a failed save kept memory");
    // Why: Pages left by the failed save would let this record in without asking.
    let (sqlite, _) = sqlite_bytes();
    project.record_state(&edited, &pool).unwrap();
    let added = sqlite_bytes().0.saturating_sub(sqlite);
    assert!(added > 0 && pool.now() >= held + added, "{added} unasked");
    let held = pool.now();
    // Why: SQLite's own tables for its pages grow too, so many pages are needed to notice them.
    let (sqlite, _) = sqlite_bytes();
    for megabytes in 1..=4 {
        let long = Annotation {
            name: "long".into(),
            tags: vec![],
            notes: "n".repeat(megabytes << 20),
        };
        project.label_state(&state, &long, &pool).unwrap();
        let added = sqlite_bytes().0 - sqlite;
        assert!(pool.now() >= held + added, "{megabytes} MB, {added} added");
    }
    let solve = |name: &str, project: &Project, rows: &[Row]| {
        let solve = NewSolve {
            state: &state,
            model: &model,
            table: &table(name, &state, rows, true),
            mode: "sparse_interactive",
            solver: Solver::Person,
            build: "0.0.0",
            cases: cases(),
        };
        project.record_solve(solve, &pool)
    };
    solve("run", &project, &many()).unwrap();
    let fresh = Project::new().unwrap();
    fresh.record_state(&model, &pool).unwrap();
    let held = pool.now();
    let (sqlite, _) = sqlite_bytes();
    solve("run", &fresh, &many()).unwrap();
    let added = sqlite_bytes().0 - sqlite;
    println!("a solve added {added} and keeps {}", pool.now() - held);
    assert!(pool.now() >= held + added, "a solve added {added}");
    drop(fresh);
    let path = folder.file("line.swbpipe");
    project.save(&path, &edited, &pool).unwrap();
    assert_eq!(pool.now(), 0);
    // Why: The damage shows only once part of the new solve has been written.
    damage(
        &path,
        "UPDATE block SET rows = rows + 1 WHERE id = (SELECT max(id) / 2 FROM block)",
    );
    let project = Project::open(&path, &pool).unwrap().project;
    // Why: Reading fills SQLite's page cache, which has a fixed size. A sound solve fills it first.
    project.verify("run", &pool).unwrap_err();
    solve("small", &project, &rows(9.0)).unwrap();
    let held = pool.now();
    let (sqlite, _) = sqlite_bytes();
    let mut wider = many();
    wider.extend(rows(5.0));
    solve("wider", &project, &wider).unwrap_err();
    let once = sqlite_bytes().0.saturating_sub(sqlite);
    for _ in 0..5 {
        solve("wider", &project, &wider).unwrap_err();
    }
    let left = sqlite_bytes().0.saturating_sub(sqlite);
    println!("a failed solve leaves {once}, and six leave {left}");
    assert!(
        once < ALLOWANCE && left <= once + 4096,
        "{left} left behind"
    );
    assert_eq!(pool.now(), held);
}

// Why: What a check asks for comes from counts in the file, which can be damaged themselves.
#[test]
fn a_damaged_count_never_lets_a_check_hold_more_than_it_took() {
    const EXTRA: i64 = 120_000;
    let _alone = alone();
    let folder = Folder::new();
    let model = Model::from_records(support::complete()).unwrap();
    let project = Project::new().unwrap();
    record(&project, &model, "run", &rows(1.0));
    let path = folder.file("line.swbpipe");
    project.save(&path, &model, &free()).unwrap();
    let mut link = Connection::open(&path).unwrap();
    link.execute_batch("PRAGMA foreign_keys = OFF; PRAGMA synchronous = OFF")
        .unwrap();
    let first: i64 = link
        .query_row("SELECT max(id) + 1 FROM label", [], |row| row.get(0))
        .unwrap();
    let act = link.transaction().unwrap();
    {
        let mut add = act
            .prepare("INSERT INTO label VALUES (?1, ?2, ?3)")
            .unwrap();
        for n in 0..EXTRA {
            let text = format!("n{n}");
            let mark = Sha256::digest(&text);
            let hash = i64::from_be_bytes(mark[..8].try_into().unwrap());
            add.execute((first + n, hash, text)).unwrap();
        }
    }
    act.commit().unwrap();
    drop(link);
    let slots = format!(
        "INSERT INTO slot SELECT 1, id - {first} + (SELECT rows FROM block WHERE id = 1),
         id, id, id, NULL, 1, 0 FROM label WHERE id >= {first};"
    );
    let grown = format!("{slots} UPDATE block SET rows = rows + {EXTRA} WHERE id = 1;");
    let links = format!(
        "DELETE FROM part WHERE block = 1 AND place = 0;
         INSERT INTO part SELECT 1, 0, id - {first} + 1, id, NULL, NULL FROM label WHERE id >= {first};
         UPDATE slot SET parts = {EXTRA} WHERE block = 1 AND place = 0;"
    );
    for (name, sql) in [
        ("rows", &grown),
        ("rows of a block", &slots),
        ("links", &links),
    ] {
        let damaged = folder.file("damaged.swbpipe");
        std::fs::copy(&path, &damaged).unwrap();
        damage(&damaged, sql);
        let project = Project::open(&damaged, &free()).unwrap().project;
        let pool = free();
        let (answer, held) = peak(|| project.verify("run", &pool));
        println!("{name} took {}, held {held}", pool.most());
        let refusal = answer.unwrap_err();
        assert!(matches!(refusal, ProjectError::Damaged(_)), "{refusal}");
        assert!(refusal.to_string().contains("Solve run"), "{refusal}");
        assert!(held <= pool.most(), "{name} held {held} of {}", pool.most());
    }
}

#[test]
fn a_name_longer_than_any_the_project_can_hold_is_refused_without_being_copied() {
    let _alone = alone();
    let model = Model::from_records(support::complete()).unwrap();
    let state = model.state_id();
    let project = Project::new().unwrap();
    record(&project, &model, "run", &rows(1.0));
    let import = |unread: Vec<String>| {
        Entry::Import(Import {
            format: "invented".into(),
            file: "x".into(),
            sha256: "a".repeat(64),
            unread,
        })
    };
    let import = import(vec![]);
    let most = "n".repeat(1024);
    record(&project, &model, &most, &rows(2.0));
    project
        .record_entry(&most, &import, Some(&state), None, &[], &free())
        .unwrap();
    project.verify(&most, &free()).unwrap();
    assert!(project.entry(&most, &free()).is_ok());
    let label = Annotation::default();
    for long in ["n".repeat(1025), "n".repeat(6_000_000)] {
        let solved = table(&long, &state, &rows(3.0), false);
        let none = Pool::of(0);
        let refused = |act: &str, answer: (Result<(), ProjectError>, u64)| {
            let refusal = answer.0.unwrap_err();
            assert!(matches!(refusal, ProjectError::Refused(_)), "{act}");
            assert!(refusal.to_string().len() < 300, "{act} repeats the name");
            assert!(answer.1 < 64 * 1024, "{act} held {}", answer.1);
        };
        refused("a table", peak(|| project.table(&long).map(drop)));
        refused("a check", peak(|| project.verify(&long, &none)));
        refused(
            "the messages",
            peak(|| project.context(&long, &none).map(drop)),
        );
        refused(
            "a solve's label",
            peak(|| project.label_solve(&long, &label, &none)),
        );
        refused(
            "a state's label",
            peak(|| project.label_state(&long, &label, &none)),
        );
        refused("a model", peak(|| project.model(&long, &none).map(drop)));
        refused("a record", peak(|| project.entry(&long, &none).map(drop)));
        refused(
            "a new record",
            peak(|| project.record_entry(&long, &import, None, None, &[], &none)),
        );
        let solve = NewSolve {
            state: &state,
            model: &model,
            table: &solved,
            mode: "sparse_interactive",
            solver: Solver::Person,
            build: "0.0.0",
            cases: vec![],
        };
        refused("a new solve", peak(|| project.record_solve(solve, &none)));
    }
}

// Why: What SQLite keeps for its statements and lists of pages, whatever the project holds.
const ALLOWANCE: u64 = 128 * 1024;

// Why: Every act asks for this beside its own price. In a small project it could hide a shortfall.
const FIXED: u64 = 4 * 1024 * 1024 + 512 * 1024;

struct Chance(u64);

impl Chance {
    fn below(&mut self, most: usize) -> usize {
        self.0 = self.0.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut mixed = self.0;
        mixed = (mixed ^ (mixed >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        mixed = (mixed ^ (mixed >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        ((mixed ^ (mixed >> 31)) % most as u64) as usize
    }

    fn text(&mut self) -> String {
        let n = self.below(1000);
        match self.below(8) {
            0 => String::new(),
            1 => ":".into(),
            2 => "node:7".into(),
            3 => format!("a:b:{}", n % 5),
            4 => format!("Δ {n}"),
            5 => "n".repeat(1024),
            _ => format!("result:{n}:x:y"),
        }
    }

    fn row(&mut self, examples: &[Row], n: usize) -> Row {
        let mut row = examples[self.below(examples.len())].clone();
        // Why: A solve has the most names for its size when no two of them are alike.
        let apart = self.below(2) == 0;
        let mut text = |what: &str| match apart {
            true => format!("{what}{n}:{what}:x"),
            false => self.text(),
        };
        (row.id, row.entity_ref) = (text("id"), text("entity"));
        let (basis, component, role) = (text("basis"), text("component"), text("role"));
        row.basis_ref = match self.below(4) {
            0 => None,
            1 => Some(Basis::new("combination", basis)),
            _ => Some(Basis::new("load_case", basis)),
        };
        row.source_result_refs = match self.below(2) {
            0 => vec![],
            _ => (0..self.below(4)).map(|_| self.text()).collect(),
        };
        let (component_ref, section_role) = match self.below(4) {
            0 => (String::new(), String::new()),
            1 => (component, String::new()),
            _ => (component, role),
        };
        row.component_body = (self.below(2) == 0).then(|| ComponentBody {
            component_ref,
            section_role,
            stiffness_scale: 1.0 / (1 + self.below(9)) as f64,
        });
        row.value = match self.below(6) {
            0 => None,
            1 => Some(-0.0),
            2 => Some(5e-324),
            _ => Some(self.below(1_000_000) as f64 / 7.0),
        };
        row
    }

    fn solve(&mut self, examples: &[Row]) -> Vec<Row> {
        let rows = match self.below(6) {
            0 => 1 + self.below(60),
            1 => 2 + self.below(4),
            _ => 1,
        };
        let mut rows: Vec<_> = (0..rows).map(|n| self.row(examples, n)).collect();
        if self.below(6) == 0 {
            // Why: Rows named alike share a block, and one row can be named many times.
            rows.extend(rows.clone());
        }
        rows
    }
}

#[test]
fn no_sound_solve_is_refused_and_none_holds_more_than_it_took() {
    let _alone = alone();
    let folder = Folder::new();
    let model = Model::from_records(support::complete()).unwrap();
    let state = model.state_id();
    let examples: Vec<_> = kinds().declarations().map(|k| k.example.clone()).collect();
    let mut chance = Chance(20_261_223);
    let mut tightest = u64::MAX;
    let mut within = |what: &str, pool: &Pool, held: u64| {
        let most = pool.most() - FIXED + ALLOWANCE;
        assert!(held <= most, "{what} held {held} of {most}");
        tightest = tightest.min(most - held);
    };
    let mut given: Vec<(String, Vec<Row>)> = Vec::new();
    let mut project = Project::new().unwrap();
    project.record_state(&model, &free()).unwrap();
    for round in 0..20 {
        for n in 0..40 {
            // Why: A solve recorded again under another name shares every one of its rows' names.
            let rows = match given.last() {
                Some((_, last)) if chance.below(5) == 0 => last.clone(),
                _ => chance.solve(&examples),
            };
            let start = format!("{round} {n} ");
            let name = match chance.below(6) {
                0 => format!("{start}{}", "n".repeat(1024 - start.len())),
                _ => start,
            };
            let context = if n % 3 == 0 { "" } else { CONTEXT };
            let solved = telling(context, &name, &state, &rows, false);
            let solve = NewSolve {
                state: &state,
                model: &model,
                table: &solved,
                mode: "",
                solver: Solver::Assistant,
                build: "0.0.0",
                cases: vec![],
            };
            let pool = free();
            let (answer, held) = peak(|| project.record_solve(solve, &pool));
            answer.unwrap_or_else(|refusal| panic!("{refusal} {rows:?}"));
            within("recording", &pool, held);
            given.push((name, rows));
        }
        let path = folder.file(&format!("round-{round}.swbpipe"));
        project.save(&path, &model, &free()).unwrap();
        project = Project::open(&path, &free()).unwrap().project;
        // Why: Earlier solves are read again after others came to share their names.
        let earlier = chance.below(given.len());
        let recent = given.len() - 40;
        for (name, rows) in given[recent..].iter().chain([&given[earlier]]) {
            let pool = free();
            let (answer, held) = peak(|| project.verify(name, &pool));
            answer.unwrap_or_else(|refusal| panic!("{refusal} {rows:?}"));
            within("checking", &pool, held);
            let pool = free();
            let stored = project.table(name).unwrap();
            let (answer, held) = peak(|| {
                stored.read(kinds(), 0, Need::Rows(1000), &pool, |held| {
                    held.page(&query(None, 1000)).map(|page| page.rows)
                })
            });
            within("reading", &pool, held);
            let read: Vec<_> = answer.unwrap().into_iter().map(|row| row.row).collect();
            assert_eq!(format!("{read:?}"), format!("{rows:?}"), "{name}");
            let solved = table(name, &state, rows, false);
            stored
                .read(kinds(), 3, Need::Quantities, &free(), |held| {
                    let counted = format!("{:?}", held.quantities());
                    assert_eq!(counted, format!("{:?}", solved.quantities()), "{name}");
                    Ok(())
                })
                .unwrap();
        }
    }
    println!("{} solves, {tightest} bytes to spare", given.len());
}

#[test]
fn listing_many_cases_or_long_ones_asks_for_what_it_holds() {
    let _alone = alone();
    let model = Model::from_records(support::complete()).unwrap();
    let examples: Vec<_> = kinds().declarations().map(|k| k.example.clone()).collect();
    let project = Project::new().unwrap();
    let solve = |name: &str, cases: usize, case: &dyn Fn(usize) -> String, each: usize| {
        let named = |n: usize| {
            let case = Basis::new("load_case", case(n));
            examples.iter().take(each).map(move |example| Row {
                id: format!("{n}"),
                basis_ref: Some(case.clone()),
                ..example.clone()
            })
        };
        let rows: Vec<_> = (0..cases).flat_map(named).collect();
        record(&project, &model, name, &rows);
        project.verify(name, &free()).unwrap();
        let stored = project.table(name).unwrap();
        let groups = cases * each.min(examples.len());
        metered(name, |pool| {
            stored.read(kinds(), 0, Need::Quantities, pool, |held| {
                let quantities = held.quantities()?;
                assert!(quantities.len() >= groups);
                Ok(quantities.len())
            })
        });
    };
    solve("many cases", 1000, &|n| format!("LC-{n:04}"), usize::MAX);
    // Why: The map holds most just as it grows, which the memory for the names would hide.
    let stored = project.table("many cases").unwrap();
    let mut limit = FIXED;
    let mut steps = 0;
    loop {
        let short = Pool::of(limit);
        let (read, held) = peak(|| {
            stored.read(kinds(), 0, Need::Quantities, &short, |held| {
                held.quantities().map(|quantities| quantities.len())
            })
        });
        if let Ok(found) = read {
            assert!(found > 57_344, "the map does not grow late");
            break;
        }
        let most = short.most().saturating_sub(FIXED) + ALLOWANCE;
        assert!(held <= most, "step {steps} held {held} of {most}");
        steps += 1;
        limit += if steps < 40 { 200_000 } else { 100_000_000 };
    }
    assert!(steps > 30, "{steps}");
    let long = "n".repeat(100_000);
    solve("long cases", 60, &|n| format!("{long}{n}"), 1);
}

#[test]
fn sign_order_stays_within_the_stored_grant_for_long_combination_statements() {
    use swbpipe_results::reader::{Builder, DisplayUnits, Frame, Held, Identity, Kinds};

    let _alone = alone();
    let path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../../fixtures/results/skew_along_direction_combinations_preview.json");
    let mut fixture: serde_json::Value =
        serde_json::from_slice(&std::fs::read(path).unwrap()).unwrap();
    let sample: Row = serde_json::from_value(fixture["envelope"]["results"][295].take()).unwrap();
    assert_eq!(sample.kind, "element_local_bending_moment_y");
    assert_eq!(
        sample.metadata.as_ref().unwrap().basis,
        "explicit_user_linear_combination"
    );
    let model = Model::from_records(support::complete()).unwrap();
    for (name, count) in [("shipped", 70_000), ("extension", 20_000)] {
        let mut row = sample.clone();
        let mut catalogue = kinds();
        if name == "extension" {
            let mut declaration = serde_json::to_value(catalogue.get(&row.kind).unwrap()).unwrap();
            row.kind = "trial_long_sign".into();
            declaration["kind"] = row.kind.clone().into();
            declaration["example"]["kind"] = row.kind.clone().into();
            declaration["sign"] = "A positive moment follows local Y. ".repeat(18).into();
            assert_eq!(declaration["sign"].as_str().unwrap().len(), 630);
            catalogue = Kinds::from_resources([declaration.to_string()])
                .unwrap()
                .into();
        }
        let project = Project::new().unwrap();
        let state = project.record_state(&model, &free()).unwrap();
        let mut frame = Builder::with_context(count, usize::MAX, CONTEXT.into()).unwrap();
        for i in 0..count {
            row.id = format!("moment:{i}");
            frame.push(row.clone()).unwrap();
        }
        let solved = Held::new(
            Identity {
                solve: name.into(),
                state: state.clone(),
                revision: 3,
            },
            Frame::open(frame.finish().unwrap()).unwrap(),
            catalogue.clone(),
        )
        .unwrap();
        assert_eq!(solved.text_size().unwrap().keys, count * 128);
        project
            .record_solve(
                NewSolve {
                    state: &state,
                    model: &model,
                    table: &solved,
                    mode: "sparse_interactive",
                    solver: Solver::Person,
                    build: "0.0.0",
                    cases: cases(),
                },
                &free(),
            )
            .unwrap();
        drop(solved);
        project.verify(name, &free()).unwrap();
        let stored = project.table(name).unwrap();
        let price = stored.price(&Need::Search(1)).unwrap();
        let pool = Pool::of(price);
        let sorted = query(Some(Column::SignConvention), 1);
        let before = NOW.load(Ordering::SeqCst);
        let (result, measured) = peak(|| {
            stored.read(catalogue.clone(), 3, Need::Search(1), &pool, |held| {
                let page = held.table(&sorted, DisplayUnits::Stored)?;
                assert_eq!(page.total, count);
                assert_eq!(page.rows[0].ordinal, 0);
                assert!(page.rows[0].sign.contains(&catalogue.get(&row.kind)?.sign));
                Ok(())
            })
        });
        let rust = MOST.load(Ordering::SeqCst) - before;
        result.unwrap();
        println!("{name} {count} rows took {price}, Rust peak {rust}, including SQLite {measured}");
        assert_eq!(pool.most(), price);
        assert!(measured <= price, "{name} held {measured} of {price}");
        assert_eq!(pool.now(), 0);
    }
}

#[test]
fn warning_codes_and_shared_references_are_covered_even_without_result_rows() {
    let _alone = alone();
    let model = Model::from_records(support::complete()).unwrap();
    let project = Project::new().unwrap();
    let state = project.record_state(&model, &free()).unwrap();
    let kinds = kinds();
    let bases = [Basis::new("load_case", "SUS:1")];
    let mut all = rows(1.);
    for row in &mut all {
        row.id = "shared".into();
    }
    let messages: Vec<_> = (0..5000)
        .map(|i| {
            serde_json::json!({
                "code":format!("WARNING_{i}"),"severity":"warning",
                "affected_refs":[format!("node-{i}"),"shared"]
            })
        })
        .collect();
    let shared = serde_json::json!({"diagnostics":messages}).to_string();
    // Why: A single warning can need more string slots than the fixed allowance covers.
    let crowded = serde_json::json!({"diagnostics":[{
        "code":"MANY_REFS","severity":"warning","affected_refs":vec![""; 262_145]
    }]})
    .to_string();
    for (name, data, context, count) in [
        ("zero", &[][..], &shared, 5000),
        ("many", all.as_slice(), &shared, 0),
        ("crowded", &[][..], &crowded, 1),
    ] {
        let table = telling(context, name, &state, data, false);
        project
            .record_solve(
                NewSolve {
                    state: &state,
                    model: &model,
                    table: &table,
                    mode: "sparse_interactive",
                    solver: Solver::Person,
                    build: "trial",
                    cases: cases(),
                },
                &free(),
            )
            .unwrap();
        let stored = project.table(name).unwrap();
        let ordinary = stored.price(&Need::Rows(1)).unwrap();
        let price = stored.price(&Need::Warnings).unwrap();
        assert!(price > ordinary);
        project.verify(name, &free()).unwrap();
        metered(name, |pool| {
            stored.read(kinds.clone(), 3, Need::Warnings, pool, |reader| {
                let codes = reader.warnings_of_no_case(&bases)?;
                assert_eq!(codes.len(), count);
                Ok(serde_json::json!({"identity":reader.identity(),"warnings_of_no_case":codes}))
            })
        });
        let asked = Pool::of(price - 1);
        assert!(matches!(
            stored.read(
                kinds.clone(),
                3,
                Need::Warnings,
                &asked,
                |_| -> Result<(), String> { panic!("read warnings without their grant") }
            ),
            Err(ProjectError::Memory { .. })
        ));
        assert_eq!(asked.now(), 0);
        assert_eq!(stored.price(&Need::Rows(1)).unwrap(), ordinary);
    }
}

#[test]
fn warning_classification_fits_the_messages_and_evaluation_grants() {
    use serde_json::json;

    let _alone = alone();
    watch();
    let model = Model::from_records(support::complete()).unwrap();
    let state = model.state_id();
    let folder = Folder::new();
    let kinds = kinds();
    let example = &kinds.get("displacement_magnitude").unwrap().example;
    let mut excess = Vec::new();
    let mut check = |name: &str, rows: &[Row], cases: &[Basis], context: String, count: usize| {
        let fresh = telling(&context, name, &state, rows, false);
        let before = NOW.load(Ordering::SeqCst);
        let (expected, high) = peak(|| fresh.warnings(cases).unwrap());
        let retained = NOW.load(Ordering::SeqCst) - before;
        println!("{name} frame retained {retained}, peak {high}");
        if let Some(first) = rows.first() {
            // Why: Raising the grant cannot fix a reader that still builds the product of cases and codes.
            let bytes: usize = expected
                .of(first.basis_ref.as_ref().unwrap())
                .map(str::len)
                .sum();
            assert!(
                high < (rows.len() * bytes) as u64,
                "{name} expanded all codes"
            );
        }
        let path = folder.file(name);
        let project = Project::new().unwrap();
        project.record_state(&model, &free()).unwrap();
        project
            .record_solve(
                NewSolve {
                    state: &state,
                    model: &model,
                    table: &fresh,
                    mode: "",
                    solver: Solver::Person,
                    build: "trial",
                    cases: vec![],
                },
                &free(),
            )
            .unwrap();
        project.save(&path, &model, &free()).unwrap();
        drop(project);
        let opened = Project::open(&path, &free()).unwrap();
        let stored = opened.project.table(name).unwrap();
        // Why: The integrity check is a separate act, paid for once before either reading.
        cells();
        stored
            .read(kinds.clone(), 3, Need::Rows(0), &free(), |_| Ok(()))
            .unwrap();
        assert_eq!(cells().len(), rows.len());
        let groups = rows
            .iter()
            .map(|row| (row.basis_ref.clone(), row.kind.clone()))
            .collect();
        for need in [Need::Messages, Need::Evaluation(groups)] {
            let what = if need == Need::Messages {
                "messages"
            } else {
                "evaluation"
            };
            let price = stored.price(&need).unwrap();
            let short = Pool::of(price - 1);
            assert!(matches!(
                stored.read(
                    kinds.clone(),
                    3,
                    need.clone(),
                    &short,
                    |_| -> Result<(), String> { panic!("read warnings without their grant") }
                ),
                Err(ProjectError::Memory { .. })
            ));
            assert_eq!(short.now(), 0);
            let pool = Pool::of(price);
            let (answer, measured) = peak(|| {
                stored.read(kinds.clone(), 3, need, &pool, |held| {
                    assert_eq!(held.identity(), fresh.identity());
                    held.warnings(cases)
                })
            });
            let warnings = answer.unwrap();
            assert_eq!(warnings, expected);
            assert!(cells().is_empty(), "classification fetched result values");
            assert_eq!(pool.most(), price);
            assert_eq!(pool.now(), 0);
            println!("{name} {what} took {price}, held {measured}");
            if measured > price {
                excess.push((name.to_owned(), what, measured - price));
            }
            assert_eq!(warnings.of_no_case.len(), usize::from(count == 0));
            if rows.is_empty() {
                for case in cases {
                    assert_eq!(warnings.of(case).count(), count);
                }
            } else {
                for row in rows {
                    assert_eq!(warnings.of(row.basis_ref.as_ref().unwrap()).count(), count);
                }
            }
        }
    };

    let shared = |n: usize, width: usize, codes: usize, padding: usize| {
        let id = format!("result{}", "y".repeat(padding));
        let cases: Vec<_> = (0..n)
            .map(|i| {
                let kind = if i % 2 == 0 {
                    "load_case"
                } else {
                    "combination"
                };
                Basis::new(kind, format!("{}{:04}", "x".repeat(padding), i))
            })
            .collect();
        let rows: Vec<_> = cases
            .iter()
            .map(|case| Row {
                id: id.clone(),
                basis_ref: Some(case.clone()),
                ..example.clone()
            })
            .collect();
        let diagnostics: Vec<_> = (0..codes)
            .map(|i| {
                json!({
                    "code": format!("{i:04}{}", "W".repeat(width-4)),
                    "severity": "warning", "affected_refs": [&id]
                })
            })
            .collect();
        (rows, cases, json!({"diagnostics":diagnostics}).to_string())
    };
    for (name, n, width, codes, padding) in [
        ("shared", 256, 16384, 1, 0),
        ("long-code", 256, 40960, 1, 0),
        ("many-codes", 256, 12, 768, 0),
        ("long-names", 64, 8192, 2, 1024),
    ] {
        let (rows, cases, context) = shared(n, width, codes, padding);
        check(name, &rows, &cases, context, codes);
    }

    let one_warning = |refs: Vec<String>| {
        json!({"diagnostics":[{
            "severity":"warning", "code":"MODEL", "affected_refs":refs
        }]})
        .to_string()
    };
    check(
        "repeated",
        &[],
        &[],
        one_warning(vec![String::new(); 262_145]),
        0,
    );
    check(
        "distinct",
        &[],
        &[],
        one_warning((0..262_145).map(|i| format!("{i:x}")).collect()),
        0,
    );
    let named: Vec<_> = (0..8192).map(|i| format!("{i:x}")).collect();
    let both: Vec<_> = named
        .iter()
        .flat_map(|id| ["load_case", "combination"].map(|ty| Basis::new(ty, id)))
        .collect();
    check("direct", &[], &both, one_warning(named), 1);
    let absent: Vec<_> = (0..4096)
        .map(|i| Basis::new("load_case", format!("{i}{}", "x".repeat(3072))))
        .collect();
    check(
        "unrelated",
        &[],
        &absent,
        one_warning(vec!["unknown".into()]),
        0,
    );
    let (rows, mut cases, context) = shared(16, 16_384, 1, 0);
    cases.extend(absent);
    cases.extend((0..4096).map(|_| Basis::new("load_case", "0000")));
    check("excess", &rows, &cases, context, 1);
    assert!(excess.is_empty(), "exceeded warning grants by {excess:?}");
}

#[test]
fn recording_repeated_blockers_stays_inside_its_grant() {
    use swbpipe_project_store::{CaseEnd, CaseOutcome};

    let _alone = alone();
    watch();
    let mut data = support::complete();
    let reason = "a\\b\"\n".repeat(16_384);
    let places = vec!["some".to_string(); 8193];
    let mut outcomes = Vec::new();
    for (kind, basis) in [("case", "load_case"), ("combination", "combination")] {
        let mut matching = data.records.iter().filter(|row| row.kind == kind);
        let template = matching.next().unwrap().clone();
        for i in 1 + matching.count()..24 {
            let mut row = template.clone();
            row.id = format!("{kind}-{i}");
            data.records.push(row);
        }
        for row in data.records.iter().filter(|row| row.kind == kind) {
            outcomes.push(CaseOutcome {
                basis: basis.into(),
                id: row.id.clone(),
                result: CaseEnd::NotSolved {
                    reason: reason.clone(),
                    places: places.clone(),
                },
            });
        }
    }
    let model = Model::from_records(data).unwrap();
    let state = model.state_id();
    let context = serde_json::json!({"diagnostics": [{
        "code":"BLOCK", "severity":"blocking", "message":reason, "affected_refs":places
    }]})
    .to_string();
    let blocked = telling(&context, "blocked", &state, &[], false);
    let record_blocked = |pool: &Pool, allowed: bool| {
        let project = Project::new().unwrap();
        record(&project, &model, "prior", &rows(1.0)[..1]);
        let prior = project.table("prior").unwrap();
        let before = project.history(&free()).unwrap();
        prior
            .read(kinds(), 3, Need::Rows(1), &free(), |reader| {
                let page = reader.page(&query(None, 1))?;
                // Why: The caller already holds the outcomes before the store starts using its grant.
                let solve = NewSolve {
                    state: &state,
                    model: &model,
                    table: &blocked,
                    mode: "sparse_interactive",
                    solver: Solver::Person,
                    build: "trial",
                    cases: outcomes.clone(),
                };
                cells();
                let (answer, live) =
                    support::below::live_peak(|| project.record_solve(solve, pool));
                assert!(cells().is_empty());
                if allowed {
                    answer.unwrap();
                    println!("Repeated blocker took {}, held {live}", pool.most());
                    assert!(live <= pool.most());
                    let history = project.history(&free()).unwrap();
                    assert_eq!(history[0].solves[1].cases, outcomes);
                    assert_eq!(history[0].solves[1].rows, 0);
                    assert_eq!(project.context("blocked", &free()).unwrap(), context);
                } else {
                    assert!(matches!(answer, Err(ProjectError::Memory { .. })));
                    assert!(live < 512 * 1024, "loaded {live} bytes before the grant");
                    assert_eq!(pool.now(), 0);
                    assert_eq!(project.history(&free()).unwrap(), before);
                    assert!(project.table("blocked").is_err());
                }
                assert_eq!(page.rows[0].row, reader.page(&query(None, 1))?.rows[0].row);
                Ok(())
            })
            .unwrap();
    };
    let measured = free();
    record_blocked(&measured, true);
    let taken = measured.most();
    assert_eq!(measured.now(), 0);
    record_blocked(&Pool::of(taken), true);
    record_blocked(&Pool::of(taken - 1), false);
    record_blocked(&Pool::of(0), false);
}

#[test]
fn borrowed_history_and_page_keep_their_grants_and_typed_refusals() {
    let _alone = alone();
    watch();
    let folder = Folder::new();
    let model = Model::from_records(support::complete()).unwrap();
    let state = model.state_id();
    let project = Project::new().unwrap();
    record(&project, &model, "one", &rows(1.0));
    let path = folder.file("line.swbpipe");
    project.save(&path, &model, &free()).unwrap();
    let project = Project::open(&path, &free()).unwrap().project;
    let table = project.table("one").unwrap();
    let kinds = kinds();
    let expected = project.history(&free()).unwrap();
    cells();

    // Why: Account separately for the first integrity check of every stored result.
    table
        .read(kinds.clone(), 0, Need::Rows(0), &free(), |_| Ok(()))
        .unwrap();
    assert_eq!(cells().len(), table.len());

    metered("borrowed history", |pool| {
        let result = project.with_history(pool, |states| {
            assert!(pool.now() > 0);
            assert_eq!(states, expected);
            assert_eq!(project.table("one").unwrap().len(), table.len());
        });
        assert!(cells().is_empty());
        assert_eq!(pool.now(), 0);
        result
    });
    metered("page with its model", |pool| {
        let result =
            table.read_with_model(kinds.clone(), 0, Need::Rows(3), pool, |held, source| {
                assert!(pool.now() > table.price(&Need::Rows(3)).unwrap());
                assert_eq!(source.state_id(), state);
                assert_eq!(held.page(&query(None, 3))?.rows.len(), 3);
                Ok(())
            });
        assert_eq!(cells().len(), if result.is_ok() { 3 } else { 0 });
        assert_eq!(pool.now(), 0);
        result
    });

    let pool = free();
    let refused = project.with_history(&pool, |_| Err::<(), _>("cancelled"));
    assert!(matches!(refused, Ok(Err("cancelled"))));
    assert_eq!(pool.now(), 0);
    let refused = table.read_with_model(kinds.clone(), 0, Need::Rows(3), &pool, |_, _| {
        Err::<(), _>("cancelled".into())
    });
    assert!(matches!(refused, Err(ProjectError::Refused(reason)) if reason == "cancelled"));
    assert_eq!(pool.now(), 0);
    assert!(cells().is_empty());

    // Why: A solve checked earlier must still reject a changed backing file.
    Connection::open(&path)
        .unwrap()
        .execute_batch("INSERT INTO annotation VALUES ('solve:one', 'theirs', '[]', '', '')")
        .unwrap();
    let history = project.with_history(&pool, |_| panic!("lent stale history"));
    assert!(matches!(history, Err(ProjectError::Rewritten)));
    let page: Result<(), _> = table.read_with_model(kinds, 0, Need::Rows(3), &pool, |_, _| {
        panic!("lent a stale page")
    });
    assert!(matches!(page, Err(ProjectError::Rewritten)));
    assert!(cells().is_empty());
    assert_eq!(pool.now(), 0);
}

fn check_history_grant(project: &Project, check: impl Fn(&swbpipe_project_store::StateHead)) {
    let read = |pool: &Pool| {
        cells();
        let (answer, held) = peak(|| project.history(pool));
        assert!(cells().is_empty());
        assert_eq!(pool.now(), 0);
        (answer, held)
    };
    let measured = free();
    let (history, held) = read(&measured);
    let taken = measured.most();
    println!("History took {taken}, held {held}");
    assert!(held <= taken, "history held {held} of {taken}");
    let history = history.unwrap();
    assert_eq!(history.len(), 1);
    check(&history[0]);
    for limit in [taken - 1, 0] {
        let (refused, held) = read(&Pool::of(limit));
        assert!(matches!(refused, Err(ProjectError::Memory { .. })));
        assert!(held < 512 * 1024, "loaded {held} bytes before the grant");
    }
    let (exact, held) = read(&Pool::of(taken));
    assert!(held <= taken);
    assert_eq!(exact.unwrap(), history);
}

#[test]
fn history_holds_the_places_and_warnings_of_each_case_inside_its_grant() {
    use swbpipe_project_store::{CaseEnd, CaseOutcome};
    let _alone = alone();
    watch();
    let model = Model::from_records(support::complete()).unwrap();
    let state = model.state_id();
    let project = Project::new().unwrap();
    record(&project, &model, "prior", &rows(1.0)[..1]);
    let prior = project.context("prior", &free()).unwrap();
    // Why: The growing list briefly holds both allocations alongside the input text.
    let mut places = vec![String::new(); 174_761];
    let outcomes: Vec<_> = model
        .records()
        .records
        .iter()
        .filter_map(|row| {
            let (basis, result) = match row.kind.as_str() {
                "case" => (
                    "load_case",
                    CaseEnd::NotSolved {
                        reason: "blocked".into(),
                        places: std::mem::take(&mut places),
                    },
                ),
                "combination" => (
                    "combination",
                    CaseEnd::SolvedWithWarning {
                        warnings: vec!["w".into(); 43_691],
                    },
                ),
                _ => return None,
            };
            Some(CaseOutcome {
                basis: basis.into(),
                id: row.id.clone(),
                result,
            })
        })
        .collect();
    let mut row = rows(1.0).remove(0);
    row.basis_ref = Some(Basis::new("combination", "combination"));
    let solved = table("next", &state, &[row], false);
    project
        .record_solve(
            NewSolve {
                state: &state,
                model: &model,
                table: &solved,
                mode: "sparse_interactive",
                solver: Solver::Person,
                build: "trial",
                cases: outcomes.clone(),
            },
            &free(),
        )
        .unwrap();
    project.verify("next", &free()).unwrap();
    let check = |project: &Project, saved| {
        check_history_grant(project, |head| {
            assert_eq!(head.state, state);
            assert_eq!(head.solves.len(), 2);
            assert_eq!(head.solves[0].cases, cases());
            assert_eq!(head.solves[1].cases, outcomes);
            assert_eq!(head.solves[1].rows, 1);
            assert_eq!(head.solves[1].saved, saved);
        });
    };
    check(&project, false);
    assert_eq!(project.context("prior", &free()).unwrap(), prior);
    assert!(cells().is_empty());
    let folder = Folder::new();
    let path = folder.file("cases.swbpipe");
    project.save(&path, &model, &free()).unwrap();
    let opened = Project::open(&path, &free()).unwrap().project;
    check(&opened, true);
    assert_eq!(opened.context("prior", &free()).unwrap(), prior);
    assert!(!cells().is_empty());
}

#[test]
fn history_holds_the_growing_list_of_tags_inside_its_grant() {
    let _alone = alone();
    watch();
    let model = Model::from_records(support::complete()).unwrap();
    let project = Project::new().unwrap();
    record(&project, &model, "prior", &rows(1.0)[..1]);
    let mut label = Annotation {
        name: "operating".into(),
        tags: vec![String::new(); 262_144],
        notes: "first run".into(),
    };
    label.tags.push("a".into());
    project.label_solve("prior", &label, &free()).unwrap();
    let check = |head: &swbpipe_project_store::StateHead| assert_eq!(head.solves[0].label, label);
    check_history_grant(&project, check);
    let folder = Folder::new();
    let path = folder.file("labels.swbpipe");
    project.save(&path, &model, &free()).unwrap();
    let opened = Project::open(&path, &free()).unwrap().project;
    check_history_grant(&opened, check);
}

#[test]
fn history_holds_one_case_full_of_places_inside_its_grant() {
    use swbpipe_project_store::{CaseEnd, CaseOutcome};

    let _alone = alone();
    watch();
    let folder = Folder::new();
    let path = folder.file("places.swbpipe");
    let model = Model::from_records(support::complete()).unwrap();
    let project = Project::new().unwrap();
    let state = project.record_state(&model, &free()).unwrap();
    // Why: Growing one list just past a power of two leaves no other list's allowance to borrow.
    let outcomes = vec![CaseOutcome {
        basis: "load_case".into(),
        id: "case".into(),
        result: CaseEnd::NotSolved {
            reason: "blocked".into(),
            places: vec![String::new(); 131_073],
        },
    }];
    let blocked = table("blocked", &state, &[], false);
    project
        .record_solve(
            NewSolve {
                state: &state,
                model: &model,
                table: &blocked,
                mode: "sparse_interactive",
                solver: Solver::Person,
                build: "trial",
                cases: outcomes.clone(),
            },
            &free(),
        )
        .unwrap();
    project.save(&path, &model, &free()).unwrap();
    let opened = Project::open(&path, &free()).unwrap().project;
    check_history_grant(&opened, |head| {
        assert_eq!(head.solves.len(), 1);
        assert_eq!(head.solves[0].cases, outcomes);
    });
}

#[test]
fn history_rejects_malformed_case_lists_inside_its_grant() {
    let _alone = alone();
    watch();
    let folder = Folder::new();
    let path = folder.file("history.swbpipe");
    let model = Model::from_records(support::complete()).unwrap();
    let project = Project::new().unwrap();
    record(&project, &model, "earlier", &rows(1.0)[..1]);
    project.save(&path, &model, &free()).unwrap();
    drop(project);

    // Why: The record is readable as JSON, but each place must be a string.
    let item = format!("{}0{}", "[".repeat(110), "]".repeat(110));
    let places = vec![item.as_str(); 4500].join(",");
    damage(
        &path,
        &format!(
            "UPDATE solve SET head = json_set(head, '$.cases[2].result.places', json('[{places}]'))"
        ),
    );
    let read = |limit| {
        let project = Project::open(&path, &free()).unwrap().project;
        let pool = Pool::of(limit);
        cells();
        let (answer, held) = support::below::live_peak(|| project.history(&pool));
        let taken = pool.most();
        println!("Case list limit {limit}, took {taken}, held {held}");
        assert!(cells().is_empty());
        assert_eq!(pool.now(), 0);
        if taken == 0 {
            assert!(held < 512 * 1024, "loaded {held} before the grant");
        } else {
            assert!(held <= taken, "history held {held} of {taken}");
        }
        (answer, taken)
    };
    let (answer, taken) = read(u64::MAX);
    assert!(matches!(answer, Err(ProjectError::Damaged(reason)) if reason.contains("earlier")));
    let (exact, reserved) = read(taken);
    assert_eq!(reserved, taken);
    assert!(matches!(exact, Err(ProjectError::Damaged(reason)) if reason.contains("earlier")));
    for limit in [taken - 1, 0] {
        assert!(matches!(read(limit).0, Err(ProjectError::Memory { .. })));
    }
}

#[test]
fn history_checks_damaged_fields_inside_its_grant() {
    let _alone = alone();
    watch();
    let folder = Folder::new();
    let path = folder.file("sound.swbpipe");
    let broken = folder.file("broken.swbpipe");
    let model = Model::from_records(support::complete()).unwrap();
    let project = Project::new().unwrap();
    let rows = rows(1.0);
    // Why: Each solve retains a copy of the same hash. Only the latest save is checked on open.
    for n in 0..16 {
        record(&project, &model, &format!("run{n}"), &rows[..1]);
    }
    let name = "s".repeat(swbpipe_project_store::NAME_BYTES);
    record(&project, &model, &name, &rows[..1]);
    let label = Annotation {
        name: "Δ".repeat(4096),
        tags: vec!["t".repeat(4096)],
        notes: "note".repeat(4096),
    };
    project.label_solve(&name, &label, &free()).unwrap();
    project
        .save(&folder.file("first.swbpipe"), &model, &free())
        .unwrap();
    project
        .save(&path, &changed(&model, 44.0), &free())
        .unwrap();
    let sound = Project::open(&path, &free()).unwrap().project;
    metered("healthy history", |pool| sound.history(pool));
    let healthy = free();
    let history = sound.history(&healthy).unwrap();
    assert_eq!(history[0].solves.last().unwrap().label, label);

    for (table, column) in [
        ("state", "recorded"),
        ("state", "hash"),
        ("state", "digest"),
        ("save", "digest"),
        ("save", "recorded"),
        ("annotation", "digest"),
        ("annotation", "target"),
        ("save", "state"),
        ("solve", "state"),
        ("solve", "layout"),
        ("layout", "rows"),
    ] {
        std::fs::copy(&path, &broken).unwrap();
        let filter = if table == "annotation" {
            ""
        } else {
            "WHERE id = 1"
        };
        // Why: Embedded zeros distinguish the byte size from SQLite's text length.
        damage(
            &broken,
            &format!("UPDATE {table} SET {column} = CAST(zeroblob(10000000) AS TEXT) {filter}"),
        );
        let project = Project::open(&broken, &free()).unwrap().project;
        let read = |limit| {
            let pool = Pool::of(limit);
            cells();
            let (answer, held) = peak(|| project.history(&pool));
            let taken = pool.most();
            println!("{table}.{column} limit {limit}, took {taken}, held {held}");
            assert!(cells().is_empty());
            assert_eq!(pool.now(), 0);
            (answer, taken, held)
        };
        let (answer, taken, held) = read(healthy.most());
        assert!(
            matches!(answer, Err(ProjectError::Damaged(_))),
            "{table}.{column}"
        );
        assert!(held <= taken, "{table}.{column} held {held} of {taken}");
        let (exact, _, held) = read(taken);
        assert!(matches!(exact, Err(ProjectError::Damaged(_))));
        assert!(held <= taken);
        for limit in [taken - 1, 0] {
            let (refused, _, held) = read(limit);
            assert!(matches!(refused, Err(ProjectError::Memory { .. })));
            assert!(held < 512 * 1024, "loaded {held} bytes before the grant");
        }
    }
}

#[test]
fn opening_checks_only_the_latest_save_inside_its_grant() {
    use rusqlite::types::Type;

    let _alone = alone();
    watch();
    let folder = Folder::new();
    let path = folder.file("sound.swbpipe");
    let broken = folder.file("broken.swbpipe");
    let first = Model::from_records(support::complete()).unwrap();
    let last = changed(&first, 44.0);
    {
        let project = Project::new().unwrap();
        project
            .save(&folder.file("before.swbpipe"), &first, &free())
            .unwrap();
        project.save(&path, &last, &free()).unwrap();
    }
    let open = |path: &Path, limit| {
        let pool = Pool::of(limit);
        cells();
        let (answer, held) = support::below::live_peak(|| Project::open(path, &pool));
        let taken = pool.most();
        println!("Open limit {limit}, took {taken}, held {held}");
        assert!(cells().is_empty());
        assert_eq!(pool.now(), 0);
        if taken == 0 {
            assert!(held < 512 * 1024, "loaded {held} before the grant");
        } else {
            assert!(held <= taken, "opening held {held} of {taken}");
        }
        (answer, taken)
    };
    let (opened, full) = open(&path, u64::MAX);
    assert_eq!(opened.unwrap().model.stored(), last.stored());
    assert_eq!(open(&path, full).0.unwrap().model.stored(), last.stored());
    for limit in [full - 1, 0] {
        assert!(matches!(
            open(&path, limit).0,
            Err(ProjectError::Memory { .. })
        ));
    }
    for (table, column, wrong_type) in [
        ("save", "recorded", None),
        ("save", "digest", None),
        ("state", "hash", None),
        ("save", "state", Some(Type::Text)),
        ("save", "state", Some(Type::Blob)),
        ("state", "bytes", Some(Type::Text)),
        ("state", "bytes", Some(Type::Blob)),
        ("state", "bytes", Some(Type::Real)),
        ("state", "weight", Some(Type::Text)),
        ("state", "weight", Some(Type::Blob)),
        ("state", "weight", Some(Type::Real)),
    ] {
        println!("Damaged {table}.{column} {wrong_type:?}");
        std::fs::copy(&path, &broken).unwrap();
        let value = match wrong_type {
            Some(Type::Blob) => "zeroblob(10000000)",
            Some(Type::Real) => "1.5",
            _ => "CAST(zeroblob(10000000) AS TEXT)",
        };
        damage(
            &broken,
            &format!("UPDATE {table} SET {column} = {value} WHERE id = 2"),
        );
        let check = |limit| {
            let (answer, taken) = open(&broken, limit);
            let refusal = answer.err().expect("opened a damaged latest save");
            if let Some(expected) = wrong_type {
                assert!(matches!(
                    refusal,
                    ProjectError::Database(rusqlite::Error::InvalidColumnType(_, name, kind))
                        if name == column && kind == expected
                ));
            } else {
                assert!(matches!(refusal, ProjectError::Damaged(_)));
                assert!(refusal.to_string().contains("save 2"));
            }
            taken
        };
        let fixed = check(full);
        assert!(fixed < full);
        assert_eq!(check(fixed), fixed);
        for limit in [fixed - 1, 0] {
            assert!(matches!(
                open(&broken, limit).0,
                Err(ProjectError::Memory { .. })
            ));
        }
    }
    // Why: The earlier save belongs to history. It must not prevent opening the latest model.
    std::fs::copy(&path, &broken).unwrap();
    damage(
        &broken,
        "UPDATE save SET recorded = CAST(zeroblob(10000000) AS TEXT) WHERE id = 1",
    );
    let opened = open(&broken, full).0.unwrap();
    assert_eq!(opened.model.stored(), last.stored());
    assert!(matches!(
        opened.project.history(&free()),
        Err(ProjectError::Damaged(_))
    ));
}

#[test]
fn recording_many_distinct_shapes_stays_within_the_grant() {
    let _alone = alone();
    let model = Model::from_records(support::complete()).unwrap();
    let state = model.state_id();
    let check = |all: &[Row]| {
        let solved = table("distinct", &state, all, false);
        let write = |project: &Project, pool: &Pool| {
            let solve = NewSolve {
                state: &state,
                model: &model,
                table: &solved,
                mode: "sparse_interactive",
                solver: Solver::Person,
                build: "0.0.0",
                cases: cases(),
            };
            project.record_solved_state(solve, pool)
        };
        prepared("distinct shapes", || Project::new().unwrap(), write);
        let project = Project::new().unwrap();
        write(&project, &free()).unwrap();
        project.verify("distinct", &free()).unwrap();
        assert_eq!(every_row(&project.table("distinct").unwrap()), all);
    };
    let mut row = rows(1.0).swap_remove(10);
    for width in [65, 257] {
        let mut all = Vec::new();
        for i in 0..1025 {
            row.id = i.to_string();
            let m = row.metadata.as_mut().unwrap();
            m.component = format!("{i:0width$}");
            m.coordinate_system = "y".repeat(129);
            m.location = "z".repeat(129);
            m.sign_convention = "s".repeat(65);
            all.push(row.clone());
        }
        all.push(all[0].clone());
        check(&all);
    }
    let mut large = Vec::new();
    for width in [32767, 32768, 32769, 32769, 32770, 32769] {
        row.metadata.as_mut().unwrap().basis = "x".repeat(width);
        large.push(row.clone());
    }
    check(&large);
}

#[test]
fn repeated_shapes_keep_the_order_and_digest_across_pages_and_reopening() {
    let _alone = alone();
    let folder = Folder::new();
    let path = folder.file("shapes.swbpipe");
    let model = Model::from_records(support::complete()).unwrap();
    let state = model.state_id();
    let project = Project::new().unwrap();
    let page = swbpipe_results::reader::MAX_PAGE_ROWS;
    let mut all = vec![rows(1.0).swap_remove(10); 2 * page + 3];
    for (i, row) in all.iter_mut().enumerate() {
        row.value = Some(i as f64);
        row.metadata.as_mut().unwrap().component = (i % 7).to_string();
    }
    // Why: A sign change displaces the borrowed shape between duplicates on this page and the short last page.
    let mut large = all[0].clone();
    large.metadata.as_mut().unwrap().basis = "x".repeat(32769);
    large.source_result_refs = vec!["a".into(), "b".into(), "a".into()];
    for i in [page - 1, page, page + 1, page + 2, 2 * page] {
        all[i] = large.clone();
    }
    all[page + 1].metadata.as_mut().unwrap().sign_convention = "positive along -X".into();
    let write = |name: &str, rows: &[Row], pool: &Pool, admit| {
        let solved = table(name, &state, rows, false);
        let solve = NewSolve {
            state: &state,
            model: &model,
            table: &solved,
            mode: "sparse_interactive",
            solver: Solver::Person,
            build: "0.0.0",
            cases: cases(),
        };
        project.record_solved_state_if(solve, pool, || admit)
    };
    let pool = free();
    let refused = write("first", &all, &pool, Err("cancelled".into()));
    assert!(matches!(refused, Err(ProjectError::Refused(reason)) if reason == "cancelled"));
    assert_eq!(pool.now(), 0);
    assert!(project.history(&free()).unwrap().is_empty());
    write("first", &all, &free(), Ok(())).unwrap();
    let mut next = all.clone();
    next[page].value = Some(-42.0);
    write("next", &next, &free(), Ok(())).unwrap();
    project.save(&path, &model, &free()).unwrap();
    drop(project);

    let reopened = Project::open(&path, &free()).unwrap().project;
    for (name, expected) in [("first", all), ("next", next)] {
        assert_eq!(every_row(&reopened.table(name).unwrap()), expected);
    }
    drop(reopened);
    damage(
        &path,
        "UPDATE block SET digest = printf('%064d', 0) WHERE id = 1",
    );
    let damaged = Project::open(&path, &free()).unwrap().project;
    let stored = damaged.table("next").unwrap();
    let refusal = stored.read(
        kinds(),
        3,
        Need::Rows(1),
        &free(),
        |_| -> Result<(), String> { panic!("a bad block digest reached the reader") },
    );
    assert!(refusal.unwrap_err().to_string().contains("Solve next"));
}
