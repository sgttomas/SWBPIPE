//! The open file can change during a query or in a caller's callback.
pub mod support;

use When::{Caller, Deny, Release, Reserve, Shrink};
use std::{
    cell::Cell,
    fs,
    path::{Path, PathBuf},
    sync::{Arc, OnceLock},
};
use support::{
    below::{cells, saved_reads, watch},
    exchange::import,
    history::{Folder, Pool, cases, changed, damage, free, kinds, record, rows, table},
    runs::{evaluations, run},
};
use swbpipe_model_records::model::Model;
use swbpipe_project_store::{
    Annotation, Lease, Memory, Need, NewSolve, Project, ProjectError, Solver,
};
use swbpipe_results::reader::{Filter, Query, Row};

fn relabel(path: &Path) {
    rusqlite::Connection::open(path)
        .unwrap()
        .execute_batch("INSERT INTO annotation VALUES ('solve:one','theirs','[]','','')")
        .unwrap();
}

#[derive(Clone, Copy, Debug)]
enum When {
    Reserve,
    Deny,
    Release,
    Shrink,
    Caller,
}

#[derive(Debug)]
struct Writer {
    path: PathBuf,
    bytes: Option<Vec<u8>>,
    written: OnceLock<Vec<u8>>,
}

impl Writer {
    fn write(&self) {
        match &self.bytes {
            Some(bytes) => fs::write(&self.path, bytes).unwrap(),
            None => relabel(&self.path),
        }
        self.written.set(fs::read(&self.path).unwrap()).unwrap();
        // Why: The store may already have verified the solve before the callback.
        cells();
        saved_reads();
    }
}

#[derive(Debug)]
struct OnReturn(Box<dyn Lease>, Arc<Writer>, When);

impl Lease for OnReturn {
    fn shrink_to(&mut self, bytes: u64) {
        self.0.shrink_to(bytes);
        if matches!(self.2, Shrink) {
            self.1.write();
        }
    }
}

impl Drop for OnReturn {
    fn drop(&mut self) {
        if matches!(self.2, Release) {
            self.1.write();
        }
    }
}

struct Grant {
    what: &'static str,
    visit: usize,
    when: When,
    seen: Cell<usize>,
    pool: Pool,
    writer: Arc<Writer>,
}

impl Memory for Grant {
    fn reserve(&self, what: &str, bytes: u64) -> Result<Box<dyn Lease>, String> {
        assert!(
            self.writer.written.get().is_none(),
            "later request for {what}"
        );
        if what == self.what {
            self.seen.set(self.seen.get() + 1);
        }
        if what != self.what || self.seen.get() != self.visit {
            return self.pool.reserve(what, bytes);
        }
        match self.when {
            Release | Shrink => {
                let lease = self.pool.reserve(what, bytes)?;
                Ok(Box::new(OnReturn(lease, self.writer.clone(), self.when)))
            }
            Reserve => {
                self.writer.write();
                self.pool.reserve(what, bytes)
            }
            Deny => {
                self.writer.write();
                Err("No memory available".into())
            }
            Caller => self.pool.reserve(what, bytes),
        }
    }
}

impl Grant {
    fn new(path: &Path, what: &'static str, visit: usize, when: When) -> Self {
        Self::writing(path, what, visit, when, Some(b"overwritten"))
    }

    fn writing(
        path: &Path,
        what: &'static str,
        visit: usize,
        when: When,
        bytes: Option<&[u8]>,
    ) -> Self {
        Self {
            what,
            visit,
            when,
            seen: Cell::new(0),
            pool: free(),
            writer: Arc::new(Writer {
                path: path.into(),
                bytes: bytes.map(<[u8]>::to_vec),
                written: OnceLock::new(),
            }),
        }
    }

    fn check<T>(&self, answer: Result<T, ProjectError>) {
        let writer = &self.writer;
        let trial = format!("{} #{} on {:?}", self.what, self.visit, self.when);
        let written = writer
            .written
            .get()
            .unwrap_or_else(|| panic!("missed {trial}"));
        let answer = answer.map(drop);
        assert!(
            matches!(answer, Err(ProjectError::Rewritten)),
            "{trial}: {answer:?}"
        );
        assert_eq!(self.pool.now(), 0, "{trial}");
        assert_eq!(cells().len(), 0, "{trial}");
        assert_eq!(saved_reads(), 0, "{trial}");
        assert_eq!(fs::read(&writer.path).unwrap(), *written, "{trial}");
    }
}

fn project(values: &[Row]) -> (Project, Model) {
    watch();
    saved_reads();
    let model = Model::from_records(support::complete()).unwrap();
    let project = Project::new().unwrap();
    record(&project, &model, "one", values);
    (project, model)
}

fn saved(path: &Path) -> (Project, Model) {
    let (source, model) = project(&rows(1.));
    source.save(path, &model, &free()).unwrap();
    (source, model)
}

fn with_run(seed: &Path) -> (String, String) {
    let mut values = rows(1.);
    values[0].source_result_refs = (0..2000).map(|n| format!("unique-source-{n}")).collect();
    let (source, model) = project(&values);
    source
        .record_entry("import", &import("one.txt"), None, None, &[], &free())
        .unwrap();
    let produce = || evaluations().into_iter();
    let name = source
        .record_run(&run(), produce, &model.state_id(), "one", &free())
        .unwrap()
        .name;
    source.save(seed, &changed(&model, 4.), &free()).unwrap();
    (name, model.state_id())
}

#[test]
fn another_valid_project_written_in_place_stops_reading_recording_and_saving() {
    let folder = Folder::new();
    let path = folder.file("open.swbpipe");
    let destination = folder.file("elsewhere.swbpipe");
    let seed = folder.file("first.swbpipe");
    let (project, model) = saved(&seed);
    let updated = folder.file("second.swbpipe");
    record(&project, &model, "two", &rows(2.));
    project.save(&updated, &model, &free()).unwrap();
    let theirs = fs::read(updated).unwrap();
    assert_ne!(fs::metadata(&seed).unwrap().len(), theirs.len() as u64);
    let state = model.state_id();
    let different = changed(&model, 5.);
    let label = Annotation {
        name: "ours".into(),
        ..Annotation::default()
    };
    let attempt = |what, visit, action: &dyn Fn(&Project, &Grant) -> Result<(), ProjectError>| {
        fs::copy(&seed, &path).unwrap();
        let current = Project::open(&path, &free()).unwrap().project;
        let grant = Grant::writing(&path, what, visit, Reserve, Some(&theirs));
        grant.check(action(&current, &grant));
        assert!(!destination.exists());
    };
    for n in 1..=2 {
        attempt("the history", n, &|p, g| {
            p.with_history(g, |_| panic!("offered history"))
        });
        attempt("the exchange records", n, &|p, g| p.entries(g).map(drop));
        attempt("a label", n, &|p, g| p.label_solve("one", &label, g));
    }
    attempt("a model", 1, &|p, g| {
        p.with_model(&state, g, |_| panic!("offered model"))
    });
    attempt("a model state", 1, &|p, g| {
        p.record_state(&different, g).map(drop)
    });
    attempt("the solve's messages", 1, &|p, g| {
        p.context("one", g).map(drop)
    });
    attempt("recording an entry", 1, &|p, g| {
        p.record_entry("incoming", &import("observations.txt"), None, None, &[], g)
    });
    attempt("copying the project", 1, &|p, g| p.checkpoint(g).map(drop));
    attempt("resuming the project", 1, &|p, g| {
        p.checkpoint(&free())?.resume(g).map(drop)
    });
    attempt("recording the solve", 1, &|p, g| {
        record_third(p, &model, g, || panic!("admitted solve"))
    });
    for what in [
        "saving the project",
        "a model state",
        "copying the new project records",
    ] {
        attempt(what, 1, &|p, g| {
            p.save(&destination, &different, g).map(drop)
        });
    }
}

#[test]
fn verification_checks_the_file_even_on_a_repeat_read() {
    let folder = Folder::new();
    let path = folder.file("active.swbpipe");
    let (source, _) = saved(&path);
    relabel(&path);
    cells();
    assert!(matches!(
        source.verify("one", &free()),
        Err(ProjectError::Rewritten)
    ));
    assert!(cells().is_empty());
    let reopened = Project::open(&path, &free()).unwrap().project;
    reopened.verify("one", &free()).unwrap();
    assert_eq!(cells().len(), rows(1.).len() + 1);
    assert!(saved_reads() > 0);
    let g = Grant::new(&path, "checking a solve", 1, Reserve);
    g.check(reopened.verify("one", &g));
}

#[test]
fn no_page_model_or_quantities_reach_the_reader_after_a_rewrite() {
    let folder = Folder::new();
    let seed = folder.file("first.swbpipe");
    saved(&seed);
    let data = rows(1.);
    let query = Query {
        filter: Filter::default(),
        sort: None,
        offset: 30,
        limit: 1,
        locate: None,
    };
    for (what, n) in [
        ("checking a solve", 1),
        ("reading results", 1),
        ("reading results", 2),
        ("a model", 1),
        ("a member's field", 1),
        ("the quantities of a solve", 1),
        ("the quantities of a solve", 2),
        ("the solve's identity", 1),
        ("the solve's messages", 1),
    ] {
        for truncate in [false, true] {
            // Why: SQLite holds a read lock during the first quantity grant.
            if !truncate && (what, n) == ("the quantities of a solve", 1) {
                continue;
            }
            let path = folder.file("open.swbpipe");
            fs::copy(&seed, &path).unwrap();
            let project = Project::open(&path, &free()).unwrap().project;
            let table = project.table("one").unwrap();
            let read = |memory: &dyn Memory| {
                table.read(kinds(), 3, Need::Rows(1), memory, |held| {
                    assert_eq!(held.page(&query)?.rows[0].row, data[30]);
                    Ok(())
                })
            };
            if what != "checking a solve" {
                cells();
                read(&free()).unwrap();
                assert_eq!(cells().len(), data.len() + 2);
            }
            let bytes = truncate.then_some(b"overwritten".as_slice());
            let g = Grant::writing(&path, what, n, Reserve, bytes);
            let answer = match what {
                "a member's field" => table.spans(data.len(), &g).map(drop),
                "the solve's identity" => table.recorded_identity(&g).map(drop),
                "the solve's messages" => project.context("one", &g).map(drop),
                "the quantities of a solve" => table.read(kinds(), 3, Need::Quantities, &g, |_| {
                    panic!("offered quantities")
                }),
                "a model" => table.read_with_model(kinds(), 3, Need::Rows(1), &g, |_, _| {
                    panic!("offered model")
                }),
                _ => table.read(kinds(), 3, Need::Rows(1), &g, |_| panic!("offered page")),
            };
            g.check(answer);
            assert!(matches!(read(&free()), Err(ProjectError::Rewritten)));
            assert!(cells().is_empty());
        }
    }
}

#[test]
fn a_run_page_stops_on_grant_denial_or_release_even_after_a_successful_read() {
    let folder = Folder::new();
    let seed = folder.file("run.swbpipe");
    let (name, _) = with_run(&seed);
    let control = Project::open(&seed, &free()).unwrap().project;
    saved_reads();
    let original = control.run_at(&name, &[0, 0], &free()).unwrap();
    assert_eq!(original.evaluations.len(), 2);
    assert_eq!(original.rows.len(), 2);
    assert!(saved_reads() > 0);
    let short = Pool::of(0);
    assert!(matches!(
        control.run_page(&name, 0, 1, &short),
        Err(ProjectError::Memory { .. })
    ));
    assert_eq!(short.now(), 0);

    let path = folder.file("active.swbpipe");
    for what in ["checking a solve", "evaluations of a run"] {
        fs::copy(&seed, &path).unwrap();
        let project = Project::open(&path, &free()).unwrap().project;
        let g = Grant::writing(&path, what, 1, Reserve, None);
        g.check(project.run_page(&name, 0, 1, &g));
    }
    for at in [false, true] {
        let trial = |what, n, when, warm, edit: Option<&str>| {
            fs::copy(&seed, &path).unwrap();
            if let Some(sql) = edit {
                damage(&path, sql);
            }
            let project = Project::open(&path, &free()).unwrap().project;
            if warm {
                project.run_page(&name, 0, 1, &free()).unwrap();
            }
            let g = Grant::new(&path, what, n, when);
            let answer = if at {
                project.run_at(&name, &[0, 0], &g)
            } else {
                project.run_page(&name, 0, 1, &g)
            };
            g.check(answer);
        };
        for when in [Reserve, Deny, Release] {
            for n in 1..=3 {
                trial("checking a run", n, when, false, None);
            }
            for n in 1..=2 {
                for warm in [false, true] {
                    trial("evaluations of a run", n, when, warm, None);
                }
            }
            trial("checking a solve", 1, when, false, None);
            trial(
                "checking a solve",
                1,
                when,
                false,
                Some("UPDATE state SET recorded=printf('%1000s','x') WHERE id=1"),
            );
            trial(
                "checking a solve",
                2,
                when,
                false,
                Some("UPDATE layout SET links=0"),
            );
        }
    }
}

fn record_third(
    p: &Project,
    model: &Model,
    g: &dyn Memory,
    admit: impl FnOnce() -> Result<(), String>,
) -> Result<(), ProjectError> {
    let state = model.state_id();
    let frame = table("third", &state, &rows(3.), true);
    let solve = NewSolve {
        state: &state,
        model,
        table: &frame,
        mode: "sparse_interactive",
        solver: Solver::Person,
        build: "0.0.0",
        cases: cases(),
    };
    p.record_solved_state_if(solve, g, admit)
}

#[test]
fn a_solve_cannot_commit_over_a_rewrite_in_final_admission() {
    let folder = Folder::new();
    let path = folder.file("active.swbpipe");
    let (project, model) = saved(&path);
    let before = project.history(&free()).unwrap();
    let bytes = fs::read(&path).unwrap();
    let modified = fs::metadata(&path).unwrap().modified().unwrap();
    let grant = Grant::new(&path, "recording the solve", 1, Caller);
    grant.check(record_third(&project, &changed(&model, 5.), &grant, || {
        grant.writer.write();
        Ok(())
    }));
    // Why: Restoring the exact original exposes any additions left in the open workspace.
    fs::write(&path, bytes).unwrap();
    fs::File::options()
        .write(true)
        .open(&path)
        .unwrap()
        .set_modified(modified)
        .unwrap();
    assert_eq!(project.history(&free()).unwrap(), before);
}

#[test]
fn returning_memory_before_saving_cannot_hide_a_rewrite() {
    let folder = Folder::new();
    let path = folder.file("active.swbpipe");
    let seed = folder.file("first.swbpipe");
    let destination = folder.file("elsewhere.swbpipe");
    let (_, model) = saved(&seed);
    for (what, when) in [
        ("a model state", Shrink),
        ("copying the new project records", Release),
        ("opening the project", Reserve),
    ] {
        fs::copy(&seed, &path).unwrap();
        let project = Project::open(&path, &free()).unwrap().project;
        let grant = Grant::new(&path, what, 1, when);
        grant.check(project.save(&destination, &changed(&model, 5.), &grant));
        assert!(!destination.exists());
    }
}

#[test]
fn a_snapshot_cannot_resume_if_releasing_its_old_grant_rewrites_the_source() {
    let folder = Folder::new();
    let path = folder.file("active.swbpipe");
    let (project, _) = saved(&path);
    let g = Grant::new(&path, "copying the project", 1, Release);
    let checkpoint = project.checkpoint(&g).unwrap();
    g.check(checkpoint.resume(&free()));
}

#[test]
fn a_run_cannot_continue_after_its_evaluations_change_the_source() {
    let folder = Folder::new();
    for pass in [1, 2] {
        let path = folder.file(&format!("active-{pass}.swbpipe"));
        let (project, model) = saved(&path);
        let g = Grant::new(&path, "recording a run", 1, Caller);
        let called = Cell::new(0);
        let produce = || {
            called.set(called.get() + 1);
            if called.get() == pass {
                g.writer.write();
            }
            evaluations().into_iter()
        };
        g.check(project.record_run(&run(), produce, &model.state_id(), "one", &g));
    }
}

#[test]
fn opening_and_copying_recheck_their_leases_before_returning_the_project() {
    let folder = Folder::new();
    for what in ["opening the project", "a model"] {
        let path = folder.file(&format!("release-{what}.swbpipe"));
        saved(&path);
        let g = Grant::new(&path, what, 1, Release);
        g.check(Project::open(&path, &g));
    }
    for what in ["copying the project", "resuming the project", "a model"] {
        let path = folder.file(&format!("shrink-{what}.swbpipe"));
        let (source, _) = saved(&path);
        let g = Grant::new(&path, what, 1, Shrink);
        match what {
            "copying the project" => g.check(source.checkpoint(&g)),
            "resuming the project" => g.check(source.checkpoint(&free()).unwrap().resume(&g)),
            _ => g.check(source.table("one").unwrap().read_with_model(
                kinds(),
                3,
                Need::Rows(1),
                &g,
                |_, _| -> Result<(), String> { panic!("offered model") },
            )),
        }
    }
}

#[test]
fn exchange_and_rule_records_stop_at_the_request_that_changed_the_file() {
    let folder = Folder::new();
    let path = folder.file("active.swbpipe");
    let seed = folder.file("first.swbpipe");
    let (name, state) = with_run(&seed);
    let mut other = run();
    other.pack_id = "different".into();
    for (what, visits) in [
        ("an exchange record", 2),
        ("the runs of rule packs", 2),
        ("a run", 2),
        ("the outcomes of a run", 1),
        ("recording a run", 3),
    ] {
        for visit in 1..=visits {
            fs::copy(&seed, &path).unwrap();
            let project = Project::open(&path, &free()).unwrap().project;
            let g = Grant::new(&path, what, visit, Reserve);
            match what {
                "an exchange record" => g.check(project.entry("import", &g)),
                "the runs of rule packs" => g.check(project.runs(&g)),
                "a run" => g.check(project.run(&name, &g)),
                "the outcomes of a run" => g.check(project.standings(&name, "unknown", &g)),
                _ => {
                    let produce = || evaluations().into_iter();
                    g.check(project.record_run(&other, produce, &state, "one", &g));
                }
            }
        }
    }
}

#[test]
fn a_rewrite_inside_a_query_blocks_the_page_and_its_total() {
    use std::os::unix::fs::MetadataExt;
    use swbpipe_results::reader::{Column, Direction, DisplayUnits, Sort};

    let folder = Folder::new();
    let seed = folder.file("original.swbpipe");
    let path = folder.file("active.swbpipe");
    let other = folder.file("other.swbpipe");
    // Why: A search should stop between blocks even if it would return no rows.
    let mut data = vec![rows(1.)[30].clone(); 8192];
    for (i, row) in data.iter_mut().enumerate() {
        row.id = format!("result:{i:06}");
        row.value = Some(1234567.25);
    }
    let (original, model) = project(&data);
    original.save(&seed, &model, &free()).unwrap();
    for row in &mut data {
        row.value = Some(7654321.25);
    }
    project(&data).0.save(&other, &model, &free()).unwrap();
    let replacement = fs::read(other).unwrap();
    assert!(fs::read(&seed).unwrap() != replacement);
    let slot = "FROM saved.slot WHERE block = ?1 AND place = ?2";
    let value = "SELECT value FROM saved.result ";
    let last = data.len() + 1; // Why: Recording adds a member field after the supplied rows.
    for (sql, nth, sorted, search) in [
        (slot, 2, true, false),
        (value, 2, false, false),
        (value, 1, false, true),
        (value, last, false, true),
    ] {
        fs::copy(&seed, &path).unwrap();
        let before = fs::metadata(&path).unwrap();
        let project = Project::open(&path, &free()).unwrap().project;
        let table = project.table("one").unwrap();
        let query = Query {
            filter: Filter {
                text: if search {
                    "7654321.25".into()
                } else {
                    String::new()
                },
                ..Default::default()
            },
            sort: sorted.then_some(Sort {
                column: Column::Id,
                direction: Direction::Ascending,
            }),
            // Why: No later row lookup can catch a mixed search total past the end.
            offset: if search { last } else { 0 },
            limit: 2,
            locate: Some(0),
        };
        let need = if sorted || search {
            Need::Search(2)
        } else {
            Need::Rows(2)
        };
        table
            .read(kinds(), 3, need.clone(), &free(), |held| {
                let page = held.table(&query, DisplayUnits::Stored)?;
                assert_eq!(page.total, if search { 0 } else { last });
                Ok(())
            })
            .unwrap();
        cells();
        let pool = free();
        let mut observed = None;
        let answer = table.read_with_model(kinds(), 3, need, &pool, |held, _| {
            let file = path.clone();
            let bytes = replacement.clone();
            support::below::after_row(sql, nth, move || {
                // Why: A failed write must be detected without panicking inside the SQLite callback.
                let _ = fs::write(file, bytes);
            });
            observed = Some(
                held.table(&query, DisplayUnits::Stored)
                    .map(|page| page.total),
            );
            Ok(())
        });
        assert_eq!(fs::metadata(&path).unwrap().ino(), before.ino());
        assert!(fs::read(&path).unwrap() == replacement);
        assert_eq!(observed, Some(Err(ProjectError::Rewritten.to_string())));
        assert!(matches!(answer, Err(ProjectError::Rewritten)));
        assert_eq!(pool.now(), 0);
        if search && nth == 1 {
            assert!(cells().len() < last);
        }
        saved_reads();
        assert!(matches!(
            table.recorded_identity(&free()),
            Err(ProjectError::Rewritten)
        ));
        assert_eq!(saved_reads(), 0);
    }
}

#[test]
fn a_rewrite_while_finding_a_solve_withholds_the_table() {
    let folder = Folder::new();
    let path = folder.file("active.swbpipe");
    saved(&path);
    let opened = Project::open(&path, &free()).unwrap();
    let file = path.clone();
    support::below::after_row("FROM saved.state WHERE id = ?1", 1, move || {
        let _ = fs::write(file, b"overwritten");
    });
    let answer = opened.project.table("one");
    assert_eq!(fs::read(path).unwrap(), b"overwritten");
    assert!(matches!(answer, Err(ProjectError::Rewritten)));
}

#[test]
fn a_rewrite_on_return_overrides_success_and_reader_errors() {
    let folder = Folder::new();
    for (what, visit) in [
        ("the solve's identity", 1),
        ("a member's field", 1),
        ("the solve's messages", 1),
        ("a model", 1),
        ("the quantities of a solve", 1),
        ("the quantities of a solve", 2),
        ("reading results", 2),
    ] {
        let path = folder.file(&format!("return-{what}-{visit}.swbpipe"));
        let (project, _) = saved(&path);
        let table = project.table("one").unwrap();
        let grant = Grant::new(&path, what, visit, Release);
        match what {
            "the solve's identity" => grant.check(table.recorded_identity(&grant)),
            "a member's field" => grant.check(table.spans(rows(1.).len(), &grant)),
            "the solve's messages" => grant.check(project.context("one", &grant)),
            "a model" => {
                grant.check(table.read_with_model(kinds(), 3, Need::Rows(1), &grant, |_, _| Ok(())))
            }
            _ => grant.check(table.read(kinds(), 3, Need::Quantities, &grant, |held| {
                assert!(!held.quantities()?.is_empty());
                Err::<(), _>("reader stopped".into())
            })),
        }
    }
}

#[test]
fn a_rewrite_during_a_failed_identity_read_takes_precedence() {
    let folder = Folder::new();
    let path = folder.file("active.swbpipe");
    saved(&path);
    damage(&path, "UPDATE solve SET head = '{}'");
    let opened = Project::open(&path, &free()).unwrap();
    let table = opened.project.table("one").unwrap();
    assert!(matches!(
        table.recorded_identity(&free()),
        Err(ProjectError::Damaged(_))
    ));
    let grant = Grant::new(&path, "the solve's identity", 1, Release);
    grant.check(table.recorded_identity(&grant));
}
