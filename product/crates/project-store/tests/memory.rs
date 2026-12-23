//! Each act takes the memory it needs before it loads anything, and holds no more than it took.
pub mod support;
use std::{
    alloc::{GlobalAlloc, Layout, System},
    any::Any,
    path::Path,
    sync::{
        Mutex, PoisonError,
        atomic::{AtomicUsize, Ordering},
    },
};
use support::{
    below::{cells, forget_connections, pages_fetched, sqlite_bytes, watch},
    history::{CONTEXT, Folder, Pool, cases, changed, free, kinds, record, rows, table},
};
use swbpipe_model_records::model::Model;
use swbpipe_project_store::{Need, NewSolve, Project, ProjectError, Solver};
use swbpipe_results::reader::{Basis, Column, Direction, Filter, Query, Row, Sort};

struct Counted;
static NOW: AtomicUsize = AtomicUsize::new(0);
static MOST: AtomicUsize = AtomicUsize::new(0);

// SAFETY: Every call goes to the system allocator with the arguments it was given.
unsafe impl GlobalAlloc for Counted {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        let now = NOW.fetch_add(layout.size(), Ordering::SeqCst) + layout.size();
        MOST.fetch_max(now, Ordering::SeqCst);
        unsafe { System.alloc(layout) }
    }
    unsafe fn dealloc(&self, at: *mut u8, layout: Layout) {
        NOW.fetch_sub(layout.size(), Ordering::SeqCst);
        unsafe { System.dealloc(at, layout) }
    }
}

#[global_allocator]
static COUNTED: Counted = Counted;

// Why: The counters belong to the process, so one measurement runs at a time.
static ALONE: Mutex<()> = Mutex::new(());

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
fn each_act_holds_no_more_than_it_took_and_loads_nothing_when_refused() {
    let _alone = ALONE.lock().unwrap_or_else(PoisonError::into_inner);
    let folder = Folder::new();
    let kinds = kinds();
    let model = Model::from_records(support::complete()).unwrap();
    let all = many();
    let solved = table("run", &model.state_id(), &all, true);
    let next = table("next", &model.state_id(), &all, true);
    let solve = |table| NewSolve {
        state: "",
        model: &model,
        table,
        context: CONTEXT,
        mode: "sparse_interactive",
        solver: Solver::Person,
        build: "0.0.0",
        cases: cases(),
    };
    let state = model.state_id();
    // Why: A message can be larger than all the rows of the solve that gave it.
    let long: String = (0..400_000_u64)
        .map(|n| format!("{} ", n * 7919 % 100_003))
        .collect();
    let path = folder.file("line.swbpipe");
    {
        let project = Project::new().unwrap();
        project.record_state(&model, &free()).unwrap();
        let first = NewSolve {
            state: &state,
            context: &long,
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
    let stored = project.table("run").unwrap();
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
            basis: basis.clone(),
            kind: "global_nodal_displacement_x".into(),
        };
        stored.read(kinds.clone(), 0, need, pool, |held| {
            held.view_array(&basis, "global_nodal_displacement_x")
                .map(|array| array.entries.len())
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
    prepared("recording a state", fresh, |project, pool| {
        project.record_state(&edited, pool)
    });
    prepared("saving an edit", fresh, |project, pool| {
        project.save(&folder.file("edit.swbpipe"), &edited, pool)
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
        |project, pool| project.save(&folder.file("next.swbpipe"), &model, pool),
    );
}

#[test]
fn unsaved_work_keeps_its_memory_until_it_is_saved() {
    let _alone = ALONE.lock().unwrap_or_else(PoisonError::into_inner);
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
        context: CONTEXT,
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

type Plant = fn(&Project, usize) -> Box<dyn Any>;

fn nothing(_: &Project, _: usize) -> Box<dyn Any> {
    Box::new(())
}

fn arrays(project: &Project, solves: usize) -> Box<dyn Any> {
    let read = |n| {
        let table = project.table(&format!("run {n}")).unwrap();
        (0..table.len())
            .map(|i| swbpipe_results::reader::Rows::row(&table, i).unwrap().value)
            .collect::<Vec<_>>()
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
fn memory_and_pages_read_do_not_grow_with_the_number_of_solves() {
    let _alone = ALONE.lock().unwrap_or_else(PoisonError::into_inner);
    watch();
    kinds();
    let folder = Folder::new();
    let model = Model::from_records(support::complete()).unwrap();
    let few = rows(1.0);
    let series = [1, 8, 64];
    let paths = series.map(|solves| {
        let project = Project::new().unwrap();
        for n in 0..solves {
            let mut rows = few.clone();
            rows[40].value = Some(n as f64);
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
    // Why: A table of eight times the solves adds at most a level to each search tree.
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
