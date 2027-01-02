mod names;
mod not_solved;
use super::*;
use std::{
    fs,
    path::PathBuf,
    sync::atomic::{AtomicUsize, Ordering},
};
use swbpipe_model_records::{
    binary64::engineering::Canonical,
    model::{Datum, Entry, Field, Quantity},
};
use swbpipe_project_store::{
    CaseEnd, CaseOutcome, Lease, Memory, Need, NewSolve, Project, ProjectError, Solver,
};
use swbpipe_report::{
    RecordedParts::{self, *},
    recorded_pdf,
};

#[derive(Debug)]
pub(super) struct Available;
impl Lease for Available {
    fn shrink_to(&mut self, _: u64) {}
}
impl Memory for Available {
    fn reserve(&self, _: &str, _: u64) -> Result<Box<dyn Lease>, String> {
        Ok(Box::new(Available))
    }
}

struct Trial(PathBuf);

impl Trial {
    fn new() -> Self {
        static NEXT: AtomicUsize = AtomicUsize::new(0);
        let path = fs::canonicalize(std::env::temp_dir())
            .unwrap()
            .join(format!(
                "report-test-{}-{}",
                std::process::id(),
                NEXT.fetch_add(1, Ordering::Relaxed)
            ));
        fs::create_dir(&path).unwrap();
        Self(path)
    }
    fn file(&self) -> PathBuf {
        self.0.join("trial.swbpipe")
    }
}

impl Drop for Trial {
    fn drop(&mut self) {
        fs::remove_dir_all(&self.0).unwrap();
    }
}

fn model(x: f64) -> Model {
    let person = Attribution {
        origin: Origin::Entered {},
        author: Author::Person,
        pending: false,
        confirmation: None,
        note: None,
    };
    let row = |kind: &str, id: &str| Record {
        kind: kind.into(),
        id: id.into(),
        fields: Default::default(),
        source: person.clone(),
        kept: vec![],
    };
    let mut node = row("node", "N1");
    node.fields.insert(
        "x".into(),
        Field {
            entered: Some(Entry {
                value: Datum::Quantity(Quantity {
                    value: x,
                    unit: "mm".into(),
                }),
                source: person.clone(),
            }),
            offered: None,
        },
    );
    Model::from_records(Draft {
        schema_version: MODEL.version.clone(),
        project: row("project", "P"),
        records: vec![
            node,
            row("case", "HOT"),
            row("case", "COLD"),
            row("case", "IDLE"),
        ],
    })
    .unwrap()
}

fn case(name: &str, codes: &[&str]) -> CaseOutcome {
    let result = if codes.is_empty() {
        CaseEnd::Solved {}
    } else {
        CaseEnd::SolvedWithWarning {
            warnings: codes.iter().map(|c| c.to_string()).collect(),
        }
    };
    CaseOutcome {
        basis: "load_case".into(),
        id: name.into(),
        result,
    }
}

fn record(
    project: &Project,
    model: &Model,
    name: &str,
    revision: u64,
    rows: Vec<Row>,
    diagnostics: &str,
    cases: Vec<CaseOutcome>,
) -> Identity {
    let state = project.record_state(model, &Available).unwrap();
    assert_eq!(state, Canonical::parse(model.stored()).unwrap().sha256());
    let id = Identity {
        solve: name.into(),
        state,
        revision,
    };
    let mut frame = Builder::with_context(rows.len(), usize::MAX, diagnostics.into()).unwrap();
    for row in rows {
        frame.push(row).unwrap();
    }
    let table = Held::new(
        id.clone(),
        Frame::open(frame.finish().unwrap()).unwrap(),
        kinds(),
    )
    .unwrap();
    project
        .record_solve(
            NewSolve {
                state: &id.state,
                model,
                table: &table,
                mode: "sparse_interactive",
                solver: Solver::Person,
                build: "recorded-build",
                cases,
            },
            &Available,
        )
        .unwrap();
    id
}

fn report(project: &Project, id: &Identity, parts: RecordedParts) -> Vec<u8> {
    recorded_pdf(project, id, kinds(), parts, &Available).unwrap()
}

fn check_selection(project: &Project, id: &Identity, original: &Model, expected_code: &str) {
    let history = project.history(&Available).unwrap();
    let state = history
        .iter()
        .find(|state| state.state == id.state)
        .unwrap();
    let selected = state.solves.iter().find(|s| s.solve == id.solve).unwrap();
    assert!(state.saved && selected.saved);
    assert_eq!(selected.revision, id.revision);
    assert_eq!(selected.state, state.state);
    assert_eq!(
        selected.state,
        Canonical::parse(original.stored()).unwrap().sha256()
    );
    assert_eq!(
        project.model(&state.state, &Available).unwrap().stored(),
        original.stored()
    );
    let results = report(project, id, Results(Units::Stored));
    let all = report(project, id, ResultsAndWarnings(Units::Stored));
    let warnings = report(project, id, Warnings);
    let result_pages = extracted(&results, id);
    assert!(!result_pages.join(" ").contains(expected_code));
    let combined = identified(&all, id);
    assert_eq!(&combined[..result_pages.len()], result_pages);
    let warning_pages = identified(&warnings, id);
    assert_eq!(warning_pages.len(), 1);
    assert_eq!(combined.len(), result_pages.len() + 1);
    let expected = format!("1 load_case HOT {expected_code}");
    for page in [&warning_pages[0], combined.last().unwrap()] {
        assert!(page.contains("SWBPIPE / Warnings"));
        assert!(!page.contains("Quantity") && !page.contains("recorded-build"));
        assert_eq!(warning_rows(page), expected);
    }
    project
        .table(&id.solve)
        .unwrap()
        .read(
            kinds(),
            selected.revision,
            Need::Rows(1),
            &Available,
            |reader| {
                assert_eq!(reader.identity(), id);
                assert!(results_match(&results, reader));
                Ok(())
            },
        )
        .unwrap();
}

fn warning_rows(page: &str) -> &str {
    page.split_once("Warning code ")
        .unwrap()
        .1
        .split_once(" Text key:")
        .unwrap()
        .0
}

#[test]
fn reopens_original_and_repeat_solves_after_a_coordinate_change() {
    let trial = Trial::new();
    let first = model(1.);
    let changed = model(2.);
    let project = Project::new().unwrap();
    let add = |model: &Model, name: &str, revision: u64, scale: f64, code: &str| {
        let context = format!(
            r#"{{"diagnostics":[{{"code":"{code}","severity":"warning","affected_refs":["d2"]}}]}}"#
        );
        record(
            &project,
            model,
            name,
            revision,
            displacement_rows(4, scale),
            &context,
            vec![case("HOT", &[code]), case("COLD", &[])],
        )
    };
    let a = add(&first, "solve-A", 11, -1., "OLD_ONLY");
    project.save(&trial.file(), &changed, &Available).unwrap();
    let first_file = fs::read(trial.file()).unwrap();
    {
        let opened = Project::open(&trial.file(), &Available).unwrap();
        assert_eq!(opened.model.state_id(), changed.state_id());
        check_selection(&opened.project, &a, &first, "OLD_ONLY");
    }
    let b = add(&changed, "solve-B", 12, 2., "SECOND_ONLY");
    let c = add(&changed, "solve-C", 12, 3., "THIRD_ONLY");
    assert_eq!(b.state, c.state);
    assert_ne!(a.state, b.state);
    assert_eq!(fs::read(trial.file()).unwrap(), first_file);
    assert!(matches!(
        project.save(&trial.file(), &changed, &Available),
        Err(ProjectError::Refused(reason))
            if reason == "A file already uses this name. Use Save As and choose a new name."
    ));
    assert_eq!(fs::read(trial.file()).unwrap(), first_file);
    let next = trial.0.join("repeat.swbpipe");
    assert!(!project.save(&next, &changed, &Available).unwrap().replaced);
    drop(project);
    let original = fs::read(&next).unwrap();
    let opened = Project::open(&next, &Available).unwrap();
    assert_eq!(opened.model.state_id(), changed.state_id());
    for (id, model, code) in [
        (&a, &first, "OLD_ONLY"),
        (&b, &changed, "SECOND_ONLY"),
        (&c, &changed, "THIRD_ONLY"),
    ] {
        check_selection(&opened.project, id, model, code);
    }
    for wrong in [
        Identity {
            state: b.state.clone(),
            ..a.clone()
        },
        Identity {
            state: a.state.clone(),
            ..b.clone()
        },
        Identity {
            revision: 12,
            ..a.clone()
        },
        Identity {
            solve: "absent".into(),
            ..b.clone()
        },
    ] {
        for parts in [
            Results(Units::Stored),
            Warnings,
            ResultsAndWarnings(Units::Si),
        ] {
            let reason =
                recorded_pdf(&opened.project, &wrong, kinds(), parts, &Available).unwrap_err();
            if wrong.solve == "absent" {
                assert_eq!(reason.to_string(), "The history has no solve absent.");
            }
            assert!(matches!(reason, ProjectError::Refused(_)), "{reason}");
        }
    }
    assert_eq!(fs::read(&next).unwrap(), original);
    assert_eq!(fs::read(trial.file()).unwrap(), first_file);
    let earlier = Project::open(&trial.file(), &Available).unwrap();
    let history = earlier.project.history(&Available).unwrap();
    let solves: Vec<_> = history
        .iter()
        .flat_map(|state| &state.solves)
        .map(|solve| solve.solve.as_str())
        .collect();
    assert_eq!(solves, [a.solve.as_str()]);
    check_selection(&earlier.project, &a, &first, "OLD_ONLY");
}

#[test]
fn warnings_follow_result_ids_unrepresented_cases_and_combinations_without_recorded_outcomes() {
    let project = Project::new().unwrap();
    let mut rows = displacement_rows(3, 1.);
    rows[2].basis_ref = Some(Basis::new("combination", "SUM"));
    let context = r#"{"diagnostics":[
        {"code":"HIGH","severity":"warning","affected_refs":["d2","d3"]},
        {"code":"HIGH","severity":"warning","affected_refs":["HOT"]},
        {"code":"OPERATING_CONDITION_VALUES_NOT_USED","severity":"warning","affected_refs":["condition","IDLE"]},
        {"code":"NOTE","severity":"info","affected_refs":["COLD"]},
        {"code":"GENERAL","severity":"warning"}
    ]}"#;
    let id = record(&project, &model(3.), "mixed", 1, rows, context, vec![]);
    let pdf = report(&project, &id, Warnings);
    let text = identified(&pdf, &id);
    assert_eq!(text.len(), 1);
    let expected = "1 combination SUM HIGH 2 load_case HOT HIGH 3 load_case IDLE OPERATING_CONDITION_VALUES_NOT_USED 4 No case named GENERAL";
    assert_eq!(warning_rows(&text[0]), expected);
    for (good, bad) in [("HOT", "ICE"), ("HIGH", "NONE"), ("GENERAL", "ALTERED")] {
        assert_ne!(
            warning_rows(&identified(&changed(&pdf, good, bad), &id)[0]),
            expected
        );
    }
}

#[test]
fn refuses_contradictory_or_unreadable_warning_records_without_affecting_results() {
    let project = Project::new().unwrap();
    let model = model(4.);
    let warning =
        r#"{"diagnostics":[{"code":"ONLY","severity":"warning","affected_refs":["HOT"]}]}"#;
    for (name, context, cases) in [
        (
            "missing",
            r#"{"diagnostics":[]}"#,
            vec![case("HOT", &["ONLY"])],
        ),
        (
            "wrong",
            warning,
            vec![case("COLD", &["ONLY"]), case("HOT", &[])],
        ),
        ("unexpected", warning, vec![case("HOT", &[])]),
        (
            "duplicate",
            warning,
            vec![case("HOT", &["ONLY"]), case("HOT", &["ONLY"])],
        ),
        ("unreadable", "{}", vec![]),
        (
            "blank",
            r#"{"diagnostics":[{"code":" ","severity":"warning"}]}"#,
            vec![],
        ),
    ] {
        let id = record(
            &project,
            &model,
            name,
            2,
            displacement_rows(2, 1.),
            context,
            cases,
        );
        for parts in [Warnings, ResultsAndWarnings(Units::Stored)] {
            assert!(
                recorded_pdf(&project, &id, kinds(), parts, &Available).is_err(),
                "{name}"
            );
        }
        assert!(
            extracted(&report(&project, &id, Results(Units::Si)), &id)[0]
                .contains("Nodal displacement X")
        );
    }
}

#[test]
fn warning_pages_keep_every_code_including_when_the_solve_has_no_result_rows() {
    let project = Project::new().unwrap();
    let model = model(6.);
    let codes: Vec<_> = (0..47).map(|i| format!("ADVISORY_{i:02}")).collect();
    let diagnostics = codes
        .iter()
        .map(|code| format!(r#"{{"severity":"warning","code":"{code}","affected_refs":["HOT"]}}"#))
        .collect::<Vec<_>>()
        .join(",");
    let id = record(
        &project,
        &model,
        "warnings",
        8,
        vec![],
        &format!(r#"{{"diagnostics":[{diagnostics}]}}"#),
        vec![case(
            "HOT",
            &codes.iter().map(String::as_str).collect::<Vec<_>>(),
        )],
    );
    let pdf = report(&project, &id, Warnings);
    let pages = identified(&pdf, &id);
    assert!(pages.len() > 1);
    let printed = pages
        .iter()
        .map(|page| warning_rows(page))
        .collect::<Vec<_>>()
        .join(" ");
    let expected = codes
        .iter()
        .enumerate()
        .map(|(i, code)| format!("{} load_case HOT {code}", i + 1))
        .collect::<Vec<_>>()
        .join(" ");
    assert_eq!(printed, expected);
    for parts in [Results(Units::Si), ResultsAndWarnings(Units::Si)] {
        let reason = recorded_pdf(&project, &id, kinds(), parts, &Available).unwrap_err();
        assert!(reason.to_string().contains("no result rows"), "{reason}");
    }
}

#[test]
fn a_quiet_solve_has_no_warning_rows_and_memory_refusals_are_returned() {
    let project = Project::new().unwrap();
    let id = record(
        &project,
        &model(7.),
        "quiet",
        3,
        displacement_rows(137, -1.),
        r#"{"diagnostics":[]}"#,
        vec![case("COLD", &[]), case("HOT", &[])],
    );
    let pdf = report(&project, &id, ResultsAndWarnings(Units::Stored));
    let pages = identified(&pdf, &id);
    let (last, results) = pages.split_last().unwrap();
    assert_eq!(warning_rows(last), "No warnings recorded.");
    assert!(results.len() > 1);
    assert!(
        results
            .iter()
            .all(|page| page.contains("SWBPIPE / Results"))
    );
    assert!(
        results
            .iter()
            .any(|p| p.contains("136 Node N137 - - -137.000 mm ID d137"))
    );
    struct Denied;
    impl Memory for Denied {
        fn reserve(&self, _: &str, _: u64) -> Result<Box<dyn Lease>, String> {
            Err("Trial memory limit".into())
        }
    }
    let reason = recorded_pdf(&project, &id, kinds(), Warnings, &Denied).unwrap_err();
    assert!(
        reason.to_string().contains("Trial memory limit"),
        "{reason}"
    );
}

#[test]
fn a_very_long_warning_repeats_its_case_key_on_each_continuation() {
    let project = Project::new().unwrap();
    let code = "NOTE".repeat(1500);
    let context = format!(
        r#"{{"diagnostics":[{{"severity":"warning","code":"{code}","affected_refs":["HOT"]}}]}}"#
    );
    let id = record(
        &project,
        &model(6.),
        "continued",
        9,
        vec![],
        &context,
        vec![case("HOT", &[&code])],
    );
    let pdf = report(&project, &id, Warnings);
    let pages = identified(&pdf, &id);
    assert!(pages.len() > 1);
    let mut recovered = String::new();
    for (i, page) in pages.iter().enumerate() {
        let data = warning_rows(page);
        assert!(data.contains("load_case HOT"));
        if i > 0 {
            assert!(data.contains("Warning for load_case HOT") && data.contains("(cont.)"));
        }
        for token in data.split_whitespace() {
            if token.starts_with("NOTE") {
                recovered.push_str(token.trim_end_matches("~+"));
            }
        }
    }
    assert_eq!(recovered, code);
}

#[test]
fn distinct_solve_spacing_survives_page_extraction() {
    let project = Project::new().unwrap();
    let solved = model(7.);
    let diagnostics =
        r#"{"diagnostics":[{"code":"HOT_NOTE","severity":"warning","affected_refs":["HOT"]}]}"#;
    for (solve, printed) in [
        ("run 1", "run 1"),
        ("run  1", "run ~{0020}1"),
        (" run 1 ", "~{0020}run 1~{0020}"),
        ("run ~{0020}1", "run ~~{0020}1"),
    ] {
        let rows = displacement_rows(2, 1.);
        let id = record(&project, &solved, solve, 3, rows, diagnostics, vec![]);
        let both = report(&project, &id, ResultsAndWarnings(Units::Stored));
        let docs = pages(&both);
        assert_eq!(docs.len(), 2);
        for page in docs {
            let page = words(&page);
            assert!(page.contains(&format!("Solve {printed} ")), "{page}");
            assert!(!page.contains("recorded-build"));
        }
    }
}

#[test]
fn prepared_bytes_stay_charged_across_replacement_and_interrupted_writes() {
    use std::io::{self, Write};
    use std::sync::Mutex;
    use swbpipe_report::prepare_recorded_pdf;

    #[derive(Default, Debug)]
    struct Charges {
        live: u64,
        peak: u64,
        calls: usize,
        stop: Option<usize>,
        deny: Option<&'static str>,
        limit: u64,
    }
    #[derive(Default)]
    struct Budget(Arc<Mutex<Charges>>);
    #[derive(Debug)]
    struct Grant(Arc<Mutex<Charges>>, u64);
    impl Drop for Grant {
        fn drop(&mut self) {
            self.0.lock().unwrap().live -= self.1;
        }
    }
    impl Lease for Grant {
        fn shrink_to(&mut self, n: u64) {
            self.0.lock().unwrap().live -= self.1 - n;
            self.1 = n;
        }
    }
    impl Memory for Budget {
        fn reserve(&self, what: &str, bytes: u64) -> Result<Box<dyn Lease>, String> {
            // Why: This limit is for the encoder. The independent store readings have their own grants.
            if !what.starts_with("PDF ") && what != "contiguous PDF" {
                return Available.reserve(what, bytes);
            }
            let mut c = self.0.lock().unwrap();
            c.calls += 1;
            if Some(c.calls) == c.stop || c.deny == Some(what) {
                return Err("Cancelled".into());
            }
            if bytes > c.limit - c.live {
                return Err("Budget exhausted".into());
            }
            c.live += bytes;
            c.peak = c.peak.max(c.live);
            Ok(Box::new(Grant(self.0.clone(), bytes)))
        }
    }
    let project = Project::new().unwrap();
    let id = record(
        &project,
        &model(5.),
        "held",
        1,
        displacement_rows(384, -1.),
        r#"{"diagnostics":[]}"#,
        vec![],
    );
    let expected = report(&project, &id, Results(Units::Stored));
    let budget = Budget::default();
    let prepare = || prepare_recorded_pdf(&project, &id, kinds(), Results(Units::Stored), &budget);
    let live = || budget.0.lock().unwrap().live;
    budget.0.lock().unwrap().limit = u64::MAX;
    let original = prepare().unwrap();
    let retained = live();
    let (peak, calls) = {
        let c = budget.0.lock().unwrap();
        (c.peak, c.calls)
    };
    assert!(peak > retained && retained >= original.byte_count() as u64);
    assert!(original.chunks().len() > 8);
    assert_eq!(original.byte_count(), expected.len());
    let trial = Trial::new();
    let path = trial.0.join("held.pdf");
    let mut file = fs::File::create_new(&path).unwrap();
    original.write_to(&mut file).unwrap();
    file.flush().unwrap();
    drop(file);
    let actual = fs::read(path).unwrap();
    assert_eq!(actual, expected);
    project
        .table(&id.solve)
        .unwrap()
        .read(kinds(), id.revision, Need::Rows(1), &Available, |reader| {
            assert!(results_match(&actual, reader));
            Ok(())
        })
        .unwrap();

    struct StopsAfter(usize);
    impl Write for StopsAfter {
        fn write(&mut self, buf: &[u8]) -> io::Result<usize> {
            if self.0 == 0 {
                return Err(io::Error::other("cancelled save"));
            }
            let n = buf.len().min(self.0).min(113);
            self.0 -= n;
            Ok(n)
        }
        fn flush(&mut self) -> io::Result<()> {
            Ok(())
        }
    }
    let mut dest = StopsAfter(original.byte_count() / 2);
    assert!(original.write_to(&mut dest).is_err());
    assert_eq!(dest.0, 0);
    assert_eq!(live(), retained);
    budget.0.lock().unwrap().limit = retained + peak - 1;
    assert!(
        matches!(prepare(), Err(ProjectError::Memory { reason, .. }) if reason == "Budget exhausted")
    );
    assert_eq!(live(), retained);
    budget.0.lock().unwrap().limit = retained + peak;
    let next = prepare().unwrap();
    assert_eq!(live(), 2 * retained);
    assert!(original.chunks().eq(next.chunks()));
    drop(original);
    assert_eq!(live(), retained);
    drop(next);
    assert_eq!(live(), 0);
    for what in [
        "PDF page",
        "PDF detail",
        "PDF cell",
        "PDF declaration",
        "PDF offsets",
        "PDF chunk directory",
        "PDF output",
        "contiguous PDF",
    ] {
        *budget.0.lock().unwrap() = Charges {
            limit: u64::MAX,
            deny: Some(what),
            ..Default::default()
        };
        let err =
            recorded_pdf(&project, &id, kinds(), Results(Units::Stored), &budget).unwrap_err();
        let ProjectError::Memory {
            what: name, bytes, ..
        } = err
        else {
            panic!("Expected to deny {what}, got {err:?}");
        };
        assert_eq!(name, what);
        match what {
            "PDF detail" => assert_eq!(bytes, 253),
            "PDF cell" => assert_eq!(bytes, 73),
            _ => {}
        }
        assert_eq!(live(), 0);
    }
    for stop in [1, calls / 2, calls] {
        *budget.0.lock().unwrap() = Charges {
            limit: peak,
            stop: Some(stop),
            ..Default::default()
        };
        assert!(
            matches!(prepare(), Err(ProjectError::Memory { reason, .. }) if reason == "Cancelled")
        );
        assert_eq!(budget.0.lock().unwrap().calls, stop);
        assert_eq!(live(), 0);
    }
}

mod cell_memory {
    use super::*;
    use std::{
        alloc::{GlobalAlloc, Layout, System},
        cell::Cell,
    };
    use swbpipe_report::prepare_recorded_pdf;

    #[derive(Clone, Copy, Default, Debug)]
    struct Sample {
        live: isize,
        peak: isize,
        above_output: isize,
        requested: u64,
        buffer_bytes: usize,
        target_size: Option<usize>,
        buffer: usize,
        output: usize,
        cancel: bool,
        releases: usize,
    }
    thread_local! {
        static SAMPLE: Cell<Option<Sample>> = const { Cell::new(None) };
    }

    fn observe(f: impl FnOnce(&mut Sample)) {
        let _ = SAMPLE.try_with(|slot| {
            if let Some(mut s) = slot.get() {
                f(&mut s);
                slot.set(Some(s));
            }
        });
    }

    #[global_allocator]
    static ALLOCATOR: Counted = Counted;
    struct Counted;

    // SAFETY: Allocation and deallocation forward the unchanged layout and pointer to System.
    unsafe impl GlobalAlloc for Counted {
        unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
            let ptr = unsafe { System.alloc(layout) };
            if !ptr.is_null() {
                observe(|s| {
                    s.live = s.live.wrapping_add(layout.size() as isize);
                    s.peak = s.peak.max(s.live);
                    if s.output > 0 {
                        s.above_output =
                            s.above_output.max(s.live.saturating_sub(s.output as isize));
                    }
                    if s.requested != 0
                        && s.buffer_bytes == 0
                        && s.target_size.is_none_or(|size| size == layout.size())
                    {
                        s.buffer_bytes = layout.size();
                        s.buffer = ptr as usize;
                    }
                });
            }
            ptr
        }
        unsafe fn dealloc(&self, ptr: *mut u8, layout: Layout) {
            observe(|s| {
                s.live = s.live.wrapping_sub(layout.size() as isize);
                if ptr as usize == s.buffer {
                    s.buffer = 0;
                }
            });
            unsafe { System.dealloc(ptr, layout) }
        }
    }

    struct Limit(Option<(&'static str, u64)>);
    #[derive(Debug)]
    struct Credit;
    impl Lease for Credit {
        fn shrink_to(&mut self, _: u64) {
            unreachable!()
        }
    }
    impl Drop for Credit {
        fn drop(&mut self) {
            observe(|s| {
                assert_eq!(s.buffer, 0);
                s.releases += 1;
            });
        }
    }
    impl Memory for Limit {
        fn reserve(&self, what: &str, bytes: u64) -> Result<Box<dyn Lease>, String> {
            if let Some((label, limit)) = self.0
                && what == label
            {
                if bytes > limit {
                    return Err("Cell budget exhausted".into());
                }
                observe(|s| {
                    assert_eq!(s.requested, 0);
                    s.requested = bytes;
                });
                return Ok(Box::new(Credit));
            }
            if what == "PDF output" {
                observe(|s| {
                    if s.releases == 0 {
                        if s.requested != 0 {
                            assert_ne!(s.buffer, 0, "{s:?}");
                        }
                        s.output += bytes as usize;
                    }
                });
                if SAMPLE
                    .get()
                    .is_some_and(|s| s.cancel && s.output > 128 * 1024)
                {
                    return Err("Interrupted".into());
                }
            }
            Available.reserve(what, bytes)
        }
    }

    #[test]
    fn tall_cells_reuse_one_line_until_the_last_continuation() {
        let p = Project::new().unwrap();
        let mut rows = displacement_rows(3, 1.);
        rows[0].value = None;
        rows[0].metadata = Some(Metadata {
            component: format!("{}{}", "ÿ".repeat(32), char::MAX),
            coordinate_system: "global".into(),
            location: format!("A{}", " ".repeat(65535)),
            basis: "".into(),
            sign_convention: "positive in X".into(),
        });
        rows[1].entity_ref = format!("{}{}", "ÿ".repeat(24), char::MAX);
        let code = format!("{}{}{}", "ÿ".repeat(54), char::MAX, " ".repeat(65536));
        let context = format!(
            r#"{{"diagnostics":[{{"severity":"warning","code":"{code}","affected_refs":["HOT"]}}]}}"#
        );
        let id = record(&p, &model(1.), "tall", 5, rows, &context, vec![]);
        for (parts, bytes) in [(Results(Units::Stored), 73), (Warnings, 117)] {
            check(&p, &id, parts, "PDF cell", bytes);
        }
    }

    #[test]
    fn result_details_hold_one_line_across_sources_ids_and_inline_group_text() {
        let p = Project::new().unwrap();
        let mut rows = displacement_rows(3, -1.);
        rows[0].id = format!("A{}", " ".repeat(65535));
        rows[1].source_result_refs = vec![
            format!("{}{}", "ÿ".repeat(122), char::MAX),
            format!("B{}", " ".repeat(65535)),
        ];
        rows[2].metadata = Some(Metadata {
            component: "UX".into(),
            coordinate_system: "global".into(),
            location: "mid".into(),
            basis: format!("C{}", " ".repeat(65535)),
            sign_convention: "positive in X".into(),
        });
        let id = record(
            &p,
            &model(1.),
            "details",
            5,
            rows,
            r#"{"diagnostics":[]}"#,
            vec![],
        );
        check(&p, &id, Results(Units::Stored), "PDF detail", 253);
    }

    #[test]
    fn large_body_reference_stays_bounded() {
        check_body(
            format!("A{}", " ".repeat(65535)),
            "reference_pipe_section".into(),
        );
    }

    #[test]
    fn large_body_section_stays_bounded() {
        check_body("elbow-E".into(), format!("B{}", " ".repeat(65535)));
    }

    fn check_body(component_ref: String, section_role: String) {
        let p = Project::new().unwrap();
        let mut rows = displacement_rows(1, -1.);
        rows[0].component_body = Some(swbpipe_results::reader::ComponentBody {
            component_ref,
            section_role,
            stiffness_scale: 0.25,
        });
        let id = record(&p, &model(1.), "body", 3, rows, "{}", vec![]);
        check(&p, &id, Results(Units::Stored), "PDF detail", 253);
        check(&p, &id, Results(Units::Stored), "PDF cell", 73);
    }

    #[test]
    fn long_warning_keys_and_result_descriptions_are_bounded() {
        let p = Project::new().unwrap();
        let mut rows = displacement_rows(32, 1.);
        let key = format!("HOT{}", " ".repeat(16384));
        for row in &mut rows {
            row.basis_ref = Some(Basis::new("load_case", &key));
        }
        let context =
            r#"{"diagnostics":[{"code":"HOT_NOTE","severity":"warning","affected_refs":["d1"]}]}"#;
        let id = record(&p, &model(1.), "long", 3, rows, context, vec![]);
        // Why: The model has three cases. The rows share one more typed key.
        let bytes = 4 * size_of::<Basis>();
        let warnings = check_index(&p, &id, Warnings, "PDF warning index", bytes).unwrap();
        assert_eq!(report(&p, &id, Warnings), warnings);

        let source = include_str!("../../../results/kinds/global_nodal_displacement_x.json");
        let sign = format!("+{} End", "S".repeat(65536));
        let declaration = source.replace("Positive along model X.", &sign);
        let kinds = Arc::new(Kinds::from_resources([declaration]).unwrap());
        let prepare = |pool: &dyn Memory| {
            prepare_recorded_pdf(&p, &id, kinds.clone(), Results(Units::Stored), pool)
        };
        let bytes = 3 * "Nodal displacement X".len() as u64 + 4 * sign.len() as u64;
        let limit = |n| Limit(Some(("PDF declaration", n)));
        let denied = prepare(&limit(bytes - 1));
        assert!(matches!(denied, Err(ProjectError::Memory {bytes: n,..}) if n == bytes));
        // Why: The projection reads a row before allocating the original sign string.
        SAMPLE.set(Some(Sample {
            target_size: Some(sign.len()),
            ..Default::default()
        }));
        let pdf = prepare(&limit(bytes)).unwrap();
        let measured = SAMPLE.take().unwrap();
        assert_eq!(measured.releases, 1);
        assert_eq!(measured.buffer_bytes, sign.len());
        assert!(measured.above_output < 2 * 1024 * 1024, "{measured:?}");
        assert!(pdf.chunks().eq(prepare(&Available).unwrap().chunks()));
    }

    #[test]
    fn long_reason_stays_bounded() {
        check_text("reason");
    }

    #[test]
    fn long_affected_reference_stays_bounded() {
        check_text("reference");
    }

    fn check_text(field: &str) {
        let long = format!("A{}", " ".repeat(65535));
        let p = Project::new().unwrap();
        let name = "Cold";
        let m = names::model_with_bases(&[("case", "COLD", Some(name))]);
        let answer = CaseOutcome {
            basis: "load_case".into(),
            id: "COLD".into(),
            result: CaseEnd::NotSolved {
                reason: if field == "reason" {
                    long.clone()
                } else {
                    "Blocked".into()
                },
                places: vec![if field == "reference" {
                    long.clone()
                } else {
                    "N1".into()
                }],
            },
        };
        let id = record(
            &p,
            &m,
            field,
            3,
            displacement_rows(1, -1.),
            "{}",
            vec![answer],
        );
        let prepare =
            || prepare_recorded_pdf(&p, &id, kinds(), Results(Units::Stored), &Limit(None));
        let warm = prepare().unwrap();
        SAMPLE.set(Some(Sample::default()));
        let pdf = prepare().unwrap();
        let measured = SAMPLE.take().unwrap();
        assert!(pdf.chunks().eq(warm.chunks()));
        assert!(pdf.byte_count() > 128 * 1024);
        assert!(measured.above_output <= 512 * 1024, "{field} {measured:?}");
        SAMPLE.set(Some(Sample {
            cancel: true,
            ..Default::default()
        }));
        let stopped = prepare();
        let cancelled = SAMPLE.take().unwrap();
        assert!(matches!(stopped,Err(ProjectError::Memory{reason,..}) if reason=="Interrupted"));
        assert!(cancelled.output > 128 * 1024);
        assert!(warm.chunks().eq(pdf.chunks()));
    }

    pub(super) fn check_index(
        p: &Project,
        id: &Identity,
        parts: RecordedParts,
        label: &'static str,
        bytes: usize,
    ) -> Result<Vec<u8>, ProjectError> {
        let bytes = bytes as u64;
        let prepare =
            |limit| prepare_recorded_pdf(p, id, kinds(), parts, &Limit(Some((label, limit))));
        if bytes > 0 {
            SAMPLE.set(Some(Sample::default()));
            let short = prepare(bytes - 1);
            let denied = SAMPLE.take().unwrap();
            assert_eq!(denied.buffer_bytes, 0);
            assert_eq!(denied.releases, 0);
            assert!(
                matches!(short, Err(ProjectError::Memory { what, bytes: n, reason })
                    if what == label && n == bytes && reason == "Cell budget exhausted")
            );
        }
        SAMPLE.set(Some(Sample::default()));
        let result = prepare(bytes);
        let measured = SAMPLE.take().unwrap();
        assert_eq!(measured.requested, bytes);
        assert_eq!(measured.buffer_bytes, bytes as usize);
        assert_eq!(measured.releases, usize::from(bytes != 0));
        let pdf = result?;
        if bytes != 0 {
            assert!(measured.output > 128 * 1024, "{measured:?}");
            SAMPLE.set(Some(Sample {
                cancel: true,
                ..Default::default()
            }));
            let stopped = prepare(bytes);
            let cancelled = SAMPLE.take().unwrap();
            assert!(
                matches!(stopped, Err(ProjectError::Memory { reason, .. }) if reason == "Interrupted")
            );
            assert_eq!(cancelled.requested, bytes);
            assert_eq!(cancelled.releases, 1);
        }
        Ok(pdf.chunks().flatten().copied().collect())
    }

    pub(super) fn check(
        p: &Project,
        id: &Identity,
        parts: RecordedParts,
        label: &'static str,
        bytes: u64,
    ) {
        let prepare = |pool: &dyn Memory| prepare_recorded_pdf(p, id, kinds(), parts, pool);
        let first = prepare(&Available).unwrap();
        SAMPLE.set(Some(Sample::default()));
        let pdf = prepare(&Limit(Some((label, bytes)))).unwrap();
        let measured = SAMPLE.take().unwrap();
        assert!(first.chunks().eq(pdf.chunks()));
        // Why: Keeping every wrapped cell used several megabytes beside the PDF. Allow room for the original reader batches.
        assert!(
            measured.peak as usize <= pdf.byte_count() + 512 * 1024,
            "{measured:?}"
        );
        // Why: A large final file can hide an early allocation of every line in a reference.
        assert!(measured.above_output <= 768 * 1024, "{measured:?}");
        assert_eq!(measured.requested, bytes);
        assert_eq!(measured.buffer_bytes, bytes as usize);
        // Why: The page directory can request further output after the cell workspace is released.
        let output: Vec<_> = pdf.chunks().flatten().copied().collect();
        let marker = b"endstream";
        let last = output
            .windows(marker.len())
            .rposition(|s| s == marker)
            .unwrap();
        assert!(last > 128 * 1024 && measured.output >= last + marker.len());
        assert_eq!(measured.releases, 1);
        SAMPLE.set(Some(Sample {
            cancel: true,
            ..Default::default()
        }));
        let stopped = prepare(&Limit(Some((label, bytes))));
        let cancelled = SAMPLE.take().unwrap();
        assert!(
            matches!(stopped, Err(ProjectError::Memory { reason, .. }) if reason == "Interrupted")
        );
        assert_eq!(cancelled.releases, 1);
        let short = prepare(&Limit(Some((label, bytes - 1))));
        assert!(matches!(
            short, Err(ProjectError::Memory { what, bytes: n, reason })
                if what == label && n == bytes && reason == "Cell budget exhausted"
        ));
    }
}
