//! Both callers inspect real stored source records, including a draft that later became a file.
#![cfg(feature = "native-smoke")]
pub mod support;
use std::fs;
use support::*;
use swbpipe_model_records::model::Quantity;
use swbpipe_project_store::{
    CaseEnd, CaseOutcome, Entered, Evaluation, LibraryInput, LibraryOrigin, NewSolve, Outcome,
    Project, Reason, RowRead, Run, RunCase, RunRule, Solver, Source,
};
use swbpipe_results::reader::{Basis, Builder, Frame, Held, Identity, Kinds};

const READ: &str = "read_project_sources";

struct Folder(PathBuf);
impl Folder {
    fn new() -> Self {
        let mut bytes = [0; 16];
        getrandom::fill(&mut bytes).unwrap();
        let path = std::env::temp_dir().join(format!("sources-{:x}", u128::from_be_bytes(bytes)));
        fs::create_dir(&path).unwrap();
        Self(path)
    }
}

impl Drop for Folder {
    fn drop(&mut self) {
        fs::remove_dir_all(&self.0).unwrap();
    }
}

fn model(hash: &str) -> Model {
    let mut data = properties().records().clone();
    let section = data.records.iter_mut().find(|r| r.id == "section").unwrap();
    for field in ["outside_diameter", "wall_thickness"] {
        let entered = section
            .fields
            .get_mut(field)
            .unwrap()
            .entered
            .as_mut()
            .unwrap();
        entered.source.origin = Origin::Library {
            record: "Finch".into(),
            file: "stock.json".into(),
            version: "3".into(),
            content_sha256: hash.repeat(64),
        };
        entered.source.note = Some("Not part of a source request".into());
    }
    Model::from_records(data).unwrap()
}

fn quantity(value: f64) -> Quantity {
    Quantity {
        value,
        unit: "MPa".into(),
    }
}

fn saved(hash: &str) -> Source {
    Source::Saved {
        name: "Blue".into(),
        file: "limits.json".into(),
        version: "3".into(),
        content_sha256: hash.repeat(64),
    }
}

fn draft(from: bool) -> Source {
    Source::Draft {
        name: "Blue".into(),
        version: String::new(),
        content_sha256: "b".repeat(64),
        opened_from: from.then(|| ("limits.json".into(), "a".repeat(64))),
    }
}

fn record(project: &Project, m: &Model, solve: &str, source: Source, limit: f64) -> String {
    let (run, rows) = example_run(source, limit);
    store(project, m, solve, &run, &rows)
}

fn example_run(source: Source, limit: f64) -> (Run, Vec<Evaluation>) {
    let run = Run {
        source,
        pack_id: "blue".into(),
        pack: "Blue".into(),
        language_version: "1".into(),
        swbpipe_version: "test".into(),
        rules: vec![RunRule {
            id: "upper".into(),
            name: "Upper limit".into(),
            relation: Some("less_than_or_equal".into()),
        }],
        library: vec![
            LibraryInput {
                origin: None,
                input_id: "used".into(),
                value: quantity(90.),
                source: saved("c"),
            },
            LibraryInput {
                origin: None,
                input_id: "other".into(),
                value: quantity(90.),
                source: saved("d"),
            },
        ],
        cases: vec![RunCase {
            basis: "load_case".into(),
            id: "A".into(),
            name: "Trial".into(),
            warnings: vec![],
        }],
        warnings_of_no_case: vec![],
        rules_without_a_case: vec![],
    };
    let rows = (0..5)
        .map(|i| Evaluation {
            rule: 0,
            case: Some(0),
            places: vec![],
            readings: vec![],
            entered: if i == 0 {
                vec![Entered {
                    input_id: "used".into(),
                    read: quantity(90.),
                }]
            } else {
                vec![]
            },
            inputs_converted: false,
            result: Ok(Outcome {
                exceeds: 90. > limit,
                value: Some(quantity(90.)),
                limit: Some(quantity(limit)),
                value_in_limit_unit: Some(90.),
                ratio: Ok(90. / limit),
            }),
        })
        .collect();
    (run, rows)
}

fn store(project: &Project, m: &Model, solve: &str, run: &Run, rows: &[Evaluation]) -> String {
    let memory = jobs();
    let state = m.state_id();
    let kinds = Arc::new(Kinds::discover(&root().join("../crates/results/kinds")).unwrap());
    let has_reading = rows.iter().any(|row| !row.readings.is_empty());
    let mut builder =
        Builder::with_context(usize::from(has_reading), usize::MAX, "{}".into()).unwrap();
    if has_reading {
        let mut row = kinds.declarations().next().unwrap().example.clone();
        row.basis_ref = Some(Basis::new("load_case", "A"));
        builder.push(row).unwrap();
    }
    let table = Held::new(
        Identity {
            solve: solve.into(),
            state: state.clone(),
            revision: 7,
        },
        Frame::open(builder.finish().unwrap()).unwrap(),
        kinds,
    )
    .unwrap();
    if project.table(solve).is_err() {
        project
            .record_solved_state(
                NewSolve {
                    state: &state,
                    model: m,
                    table: &table,
                    mode: "invented",
                    solver: Solver::Person,
                    build: "test",
                    cases: vec![CaseOutcome {
                        basis: "load_case".into(),
                        id: "A".into(),
                        result: CaseEnd::Solved {},
                    }],
                },
                &memory,
            )
            .unwrap();
    }
    project
        .record_run(run, || rows.iter().cloned(), &state, solve, &memory)
        .unwrap()
        .name
}

fn open(session: &Session<'_, ()>, file: &Path) {
    let packet = request(json!({}), session.current().0);
    session
        .native_smoke_document("open_project", &packet.to_string(), &|_| {
            Ok(Some(file.into()))
        })
        .unwrap();
}

#[test]
fn reopened_sources_are_bound_to_the_requested_state_solve_run_and_page() {
    let folder = Folder::new();
    let file = folder.0.join("one.swbpipe");
    let other = folder.0.join("other.swbpipe");
    let first = model("1");
    let second = model("2");
    let p = Project::new().unwrap();
    let old = record(&p, &first, "first", saved("a"), 100.);
    let edit = record(&p, &first, "first", draft(true), 80.);
    let new = record(&p, &first, "first", saved("b"), 80.);
    let fresh = record(&p, &first, "first", draft(false), 80.);
    let foreign = record(&p, &second, "second", saved("f"), 100.);
    p.save(&file, &second, &jobs()).unwrap();
    drop(p);
    Project::new()
        .unwrap()
        .save(&other, &first, &jobs())
        .unwrap();
    let before = fs::read(&file).unwrap();
    fs::write(folder.0.join("limits.json"), "outside-source-canary").unwrap();
    let list = catalogue();
    let s = start(&list, properties());
    open(&s, &file);
    let rev = s.current().0;
    let actor = s.begin("trial", "R").unwrap();
    let read = |state: &str, query: Value| {
        let packet = request(json!({"state":state,"query":query}), rev);
        let answer = command(&s, None, READ, &packet).unwrap();
        assert_eq!(answer, command(&s, Some(&actor), READ, &packet).unwrap());
        assert_eq!(answer["state"], state);
        assert_eq!(answer["query"], query);
        assert_eq!(answer["project_revision"], rev);
        assert_eq!(answer["current"], false);
        let text = answer.to_string();
        for marker in [
            "outside-source-canary",
            "Not part of a source request",
            folder.0.to_str().unwrap(),
        ] {
            assert!(!text.contains(marker));
        }
        answer
    };
    let state = first.state_id();
    let library = |offset| json!({"kind":"library","offset":offset,"limit":1});
    for (m, hash) in [(&first, "1"), (&second, "2")] {
        for (i, field) in ["outside_diameter", "wall_thickness"]
            .into_iter()
            .enumerate()
        {
            let part = read(&m.state_id(), library(i));
            assert_eq!(
                part["rows"],
                json!([{"record":"section","record_kind":"section","field":field,
                "origin":{"kind":"library","record":"Finch","file":"stock.json","version":"3","content_sha256":hash.repeat(64)}}])
            );
            assert_eq!(part["more"], i == 0);
        }
    }
    let runs =
        |offset| json!({"kind":"runs","solve":"first","revision":7,"offset":offset,"limit":2});
    let checks = |run: &str, offset| json!({"kind":"evaluations","solve":"first","revision":7,"run":run,"offset":offset,"limit":4});
    for (i, (name, src, bound)) in [
        (&old, saved("a"), 100.),
        (&edit, draft(true), 80.),
        (&new, saved("b"), 80.),
        (&fresh, draft(false), 80.),
    ]
    .into_iter()
    .enumerate()
    {
        let found = read(&state, runs(i / 2 * 2));
        assert_eq!(found["more"], i < 2);
        let item = &found["rows"][i % 2];
        assert_eq!(item["run"], *name);
        assert_eq!(item["source"], json!(src));
        assert_eq!(item["count"], 5);
        for offset in [0, 4] {
            let page = read(&state, checks(name, offset));
            assert_eq!(page["source"], json!(src));
            assert_eq!(page["more"], offset == 0);
            assert_eq!(
                page["rows"].as_array().unwrap().len(),
                if offset == 0 { 4 } else { 1 }
            );
            let row = &page["rows"][0];
            assert_eq!(row["ordinal"], offset);
            assert_eq!(row["rule"], "upper");
            assert_eq!(row["case"], "A");
            assert_eq!(row["basis"], "load_case");
            assert_eq!(
                row["outcome"],
                if bound == 100. { "within" } else { "exceeding" }
            );
            assert_eq!(row["value"], q(90., "MPa"));
            assert_eq!(row["limit"], q(bound, "MPa"));
            assert_eq!(
                row["inputs"],
                if offset == 0 {
                    json!([{"input_id":"used","source":saved("c"),"value":q(90.,"MPa")}])
                } else {
                    json!([])
                }
            );
        }
    }
    let mut wrong = runs(0);
    wrong["revision"] = json!(8);
    let unopened = folder.0.join("limits.json");
    let mut path_as_solve = runs(0);
    path_as_solve["solve"] = json!(unopened);
    for query in [path_as_solve, checks(unopened.to_str().unwrap(), 0)] {
        let packet = request(json!({"state":state,"query":query}), rev);
        for who in [None, Some(&actor)] {
            assert_eq!(command(&s, who, READ, &packet).unwrap_err(), UNAVAILABLE);
        }
    }
    for mut args in [
        json!({"state":second.state_id(),"query":runs(0)}),
        json!({"state":state,"query":wrong}),
        json!({"state":state,"query":checks(&foreign,0)}),
        json!({"state":state,"query":{"kind":"library","offset":0,"limit":1,"path":"limits.json"}}),
        json!({"state":state,"query":{"kind":"library","offset":0,"limit":9}}),
        json!({"state":state,"query":{"kind":"library","offset":-1,"limit":1}}),
        json!({"state":state,"query":{"kind":"library","offset":0,"limit":0}}),
    ] {
        let packet = request(args.take(), rev);
        for who in [None, Some(&actor)] {
            assert!(command(&s, who, READ, &packet).is_err());
        }
    }
    let good = request(json!({"state":state,"query":library(0)}), rev);
    let mut stale = good.clone();
    stale["expected"]["model"] = json!(rev + 1);
    assert!(command(&s, None, READ, &stale).is_err());
    let mut spoof = good.clone();
    spoof["request"] = json!("not the active request");
    assert!(command(&s, Some(&actor), READ, &spoof).is_err());
    assert_eq!(s.current().1.stored(), second.stored());
    assert!(s.unsaved().is_empty());
    assert_eq!(fs::read(&file).unwrap(), before);
    open(&s, &other);
    assert!(command(&s, Some(&actor), READ, &good).is_err());
    assert!(command(&s, None, READ, &good).is_err());
    let old_job = request(json!({"state":state,"query":checks(&old,0)}), s.current().0);
    assert!(command(&s, None, READ, &old_job).is_err());
    let unsolved = request(good["arguments"].clone(), s.current().0);
    assert_eq!(
        command(&s, None, READ, &unsolved).unwrap()["rows"][0]["field"],
        "outside_diameter"
    );
    assert_eq!(s.request_close(CloseKind::Quit), CloseDecision::Proceed);
    assert!(command(&s, None, READ, &unsolved).is_err());
    assert_eq!(fs::read(&file).unwrap(), before);
}

const UNAVAILABLE: &str = "Cannot verify these sources in the selected project record.";
const TOO_LARGE: &str = "The recorded sources exceed the page size. Request fewer rows.";

fn runs(solve: &str, limit: usize) -> Value {
    json!({"kind":"runs","solve":solve,"revision":7,"offset":0,"limit":limit})
}

fn evaluations(solve: &str, name: &str, limit: usize) -> Value {
    json!({"kind":"evaluations","solve":solve,"revision":7,"offset":0,"limit":limit,"run":name})
}

type ReadPage<'a> = dyn Fn(Value) -> Result<Value, String> + 'a;

fn verify(file: &Path, model: &Model, check: impl FnOnce(&ReadPage<'_>)) {
    let before = fs::read(file).unwrap();
    let list = catalogue();
    let session = start(&list, properties());
    open(&session, file);
    let actor = session.begin("check", "R").unwrap();
    let revision = session.current().0;
    let state = model.state_id();
    check(&|query| {
        let packet = request(json!({"state":state,"query":query}), revision);
        let personal = command(&session, None, READ, &packet);
        assert_eq!(personal, command(&session, Some(&actor), READ, &packet));
        personal
    });
    assert_eq!(session.current().0, revision);
    assert!(session.unsaved().is_empty());
    assert_eq!(fs::read(file).unwrap(), before);
    assert_eq!(fs::read_dir(file.parent().unwrap()).unwrap().count(), 1);
}

fn reopen(project: Project, model: &Model, check: impl FnOnce(&ReadPage<'_>)) {
    let folder = Folder::new();
    let file = folder.0.join("trial.swbpipe");
    project.save(&file, model, &jobs()).unwrap();
    drop(project);
    verify(&file, model, check);
}

fn selected(input: &str, field: &str, value: f64, unit: &str) -> LibraryInput {
    let record = "Finch\u{200b}🪶";
    LibraryInput {
        input_id: input.into(),
        source: Source::Saved {
            name: record.into(),
            file: "birds.lib".into(),
            version: " v3\t".into(),
            content_sha256: "ab".repeat(32),
        },
        value: Quantity {
            value,
            unit: unit.into(),
        },
        origin: Some(LibraryOrigin {
            record: record.into(),
            field: field.into(),
            note: "  Δ\0note\n\\u0000🪶  ".into(),
            dof: (field == "spring_stiffness").then(|| "UY".into()),
        }),
    }
}

fn recorded_inputs(field: &str) -> (Run, Vec<Evaluation>) {
    let (mut run, mut rows) = example_run(saved("a"), 100.);
    run.library = vec![
        selected("unused", "cold_load", 875., "N"),
        selected("load", field, 875., "N"),
        selected("rate", "spring_stiffness", 7100.000000000001, "N/m"),
        selected("variation", "variation_limit", -0., "1"),
    ];
    let reading = |input: &LibraryInput| Entered {
        input_id: input.input_id.clone(),
        read: input.value.clone(),
    };
    rows[0].entered = vec![
        reading(&run.library[2]),
        reading(&run.library[1]),
        reading(&run.library[2]),
    ];
    rows[4].entered = vec![reading(&run.library[3])];
    (run, rows)
}

#[test]
fn each_evaluation_keeps_only_its_selected_fields_after_reopening_without_the_library() {
    let model = model("1");
    let project = Project::new().unwrap();
    let names = ["cold_load", "hot_load"].map(|field| {
        let (run, rows) = recorded_inputs(field);
        store(&project, &model, "one", &run, &rows)
    });
    assert_ne!(names[0], names[1]);
    reopen(project, &model, |read| {
        for (name, field) in names.iter().zip(["cold_load", "hot_load"]) {
            let mut query = evaluations("one", name, 4);
            let page = read(query.clone()).unwrap();
            let inputs = &page["rows"][0]["inputs"];
            assert_eq!(inputs[1]["origin"]["field"], field);
            assert_eq!(
                inputs,
                &json!([
                    selected("rate", "spring_stiffness", 7100.000000000001, "N/m"),
                    selected("load", field, 875., "N")
                ])
            );
            assert_eq!(page["rows"][1]["inputs"], json!([]));
            assert_eq!(page["more"], true);
            query["offset"] = json!(4);
            let last = read(query.clone()).unwrap();
            let zero = &last["rows"][0]["inputs"][0];
            assert_eq!(
                zero["value"]["value"].as_f64().unwrap().to_bits(),
                (-0_f64).to_bits()
            );
            assert_eq!(
                zero,
                &json!(selected("variation", "variation_limit", -0., "1"))
            );
            assert_eq!(last["more"], false);
            query["origin"] = json!({"field":"hot_load"});
            assert!(read(query).is_err());
        }
    });
}

#[test]
fn the_page_bound_includes_escaped_source_notes() {
    let model = model("1");
    let project = Project::new().unwrap();
    let (mut run, mut rows) = recorded_inputs("cold_load");
    rows[1].entered = rows[0].entered.clone();
    let names = [5000, 9000].map(|len| {
        run.library[1].origin.as_mut().unwrap().note = "\0".repeat(len);
        store(&project, &model, "one", &run, &rows)
    });
    reopen(project, &model, |read| {
        assert_eq!(
            read(evaluations("one", &names[0], 2)).unwrap_err(),
            TOO_LARGE
        );
        let page = read(evaluations("one", &names[0], 1)).unwrap();
        assert_eq!(
            page["rows"][0]["inputs"][1]["origin"]["note"]
                .as_str()
                .unwrap()
                .len(),
            5000
        );
        assert_eq!(
            read(evaluations("one", &names[1], 1)).unwrap_err(),
            TOO_LARGE
        );
    });
}

#[test]
fn a_damaged_association_cannot_silently_shorten_the_list() {
    let folder = Folder::new();
    let file = folder.0.join("trial.swbpipe");
    let project = Project::new().unwrap();
    let first = model("1");
    for hash in ["a", "b", "c"] {
        record(&project, &first, "one", saved(hash), 100.);
    }
    record(&project, &model("2"), "two", saved("d"), 80.);
    project.save(&file, &first, &jobs()).unwrap();
    drop(project);
    verify(&file, &first, |read| {
        assert_eq!(
            read(runs("one", 4)).unwrap()["rows"]
                .as_array()
                .unwrap()
                .len(),
            3
        );
    });
    let pristine = fs::read(&file).unwrap();
    for change in [
        "solve = 2",
        "state = 2",
        "solve = NULL",
        "state = NULL",
        r#"kind = 'import', body = '{"format":"x"}'"#,
    ] {
        fs::write(&file, &pristine).unwrap();
        // Why: A separate SQLite client can damage the closed fixture without changing the application writer.
        let status = std::process::Command::new("python3")
            .args([
                "-I",
                "-B",
                "-c",
                r#"import sqlite3, sys
with sqlite3.connect(sys.argv[1]) as db:
    db.execute("BEGIN")
    trigger, = db.execute("SELECT sql FROM sqlite_schema WHERE type='trigger' AND name='entry_UPDATE'").fetchone()
    db.execute("DROP TRIGGER entry_UPDATE")
    changed = db.execute("UPDATE entry SET " + sys.argv[2] + " WHERE id = 2")
    assert changed.rowcount == 1
    db.execute(trigger)"#,
            ])
            .arg(&file)
            .arg(change)
            .status()
            .unwrap();
        assert!(status.success());
        verify(&file, &first, |read| {
            assert_eq!(
                read(runs("one", 4)).err().as_deref(),
                Some(UNAVAILABLE),
                "{change}"
            );
        });
    }
}

#[test]
fn both_callers_refuse_incomplete_source_and_evaluation_identities() {
    let model = model("1");
    let project = Project::new().unwrap();
    let (sample, mut rows) = example_run(saved("a"), 100.);
    let mut cases = Vec::new();
    for (key, value) in [
        ("/source/name", ""),
        ("/source/name", "   "),
        ("/source/file", "limits\0.json"),
        ("/source/version", "   "),
        ("/source/version", "\u{85}"),
        ("/rules/0/id", ""),
        ("/cases/0/id", "   "),
        ("/cases/0/basis", "bogus"),
        ("/library/0/source/name", "   "),
        ("/library/0/input_id", ""),
    ] {
        let mut data = json!(sample);
        *data.pointer_mut(key).unwrap() = json!(value);
        let run: Run = serde_json::from_value(data).unwrap();
        rows[0].entered[0].input_id = run.library[0].input_id.clone();
        let solve = format!("bad-{}", cases.len());
        let name = store(&project, &model, &solve, &run, &rows);
        cases.push((solve, name, key));
    }
    reopen(project, &model, |read| {
        for (solve, name, key) in cases {
            for query in [runs(&solve, 4), evaluations(&solve, &name, 1)] {
                assert_eq!(read(query).err().as_deref(), Some(UNAVAILABLE), "{key}");
            }
        }
    });
}

#[test]
fn whole_record_origins_keep_the_record_identity_and_refuse_a_nul_in_the_leaf() {
    for file in ["stock.json", "stock\0.json"] {
        let mut data = properties().records().clone();
        data.records[0].source.origin = Origin::Library {
            record: "Finch".into(),
            file: file.into(),
            version: "3".into(),
            content_sha256: "a".repeat(64),
        };
        let model = Model::from_records(data).unwrap();
        reopen(Project::new().unwrap(), &model, |read| {
            let page = read(json!({"kind":"library","offset":0,"limit":4}));
            if file.contains('\0') {
                assert_eq!(page.err().as_deref(), Some(UNAVAILABLE));
            } else {
                let result = page.unwrap();
                assert_eq!(result["rows"][0]["field"], Value::Null);
                assert_eq!(result["rows"][0]["record"], "material");
                assert_eq!(result["rows"][0]["origin"]["record"], "Finch");
            }
        });
    }
}

#[test]
fn size_refusals_survive_both_nested_readers_and_smaller_pages_recover() {
    let model = model("1");
    let project = Project::new().unwrap();
    let named = |n| Source::Saved {
        name: "P".repeat(n),
        file: "trial.json".into(),
        version: "3".into(),
        content_sha256: "a".repeat(64),
    };
    record(&project, &model, "huge", named(50_000), 100.);
    for limit in [80., 90., 100., 110.] {
        record(&project, &model, "many", named(15_000), limit);
    }
    let mut examples = Vec::new();
    for count in [40, 129] {
        let (mut run, mut rows) = example_run(saved("b"), 80.);
        run.library = (0..count)
            .map(|i| LibraryInput {
                origin: None,
                input_id: format!("input-{i}"),
                value: quantity(90.),
                // Why: The 129-input case must fit the byte limit to isolate the input cap.
                source: named(if count == 129 { 1 } else { 200 }),
            })
            .collect();
        for row in &mut rows {
            row.entered = run
                .library
                .iter()
                .map(|input| Entered {
                    input_id: input.input_id.clone(),
                    read: input.value.clone(),
                })
                .collect();
        }
        examples.push(store(&project, &model, "inputs", &run, &rows));
    }
    reopen(project, &model, |read| {
        for query in [
            runs("huge", 1),
            runs("many", 4),
            evaluations("inputs", &examples[0], 4),
            evaluations("inputs", &examples[1], 1),
        ] {
            assert_eq!(
                read(query.clone()).err().as_deref(),
                Some(TOO_LARGE),
                "{query}"
            );
        }
        for query in [runs("many", 2), evaluations("inputs", &examples[0], 2)] {
            let page = read(query).unwrap();
            assert_eq!(page["rows"].as_array().unwrap().len(), 2);
            assert_eq!(page["more"], true);
        }
    });
}

#[test]
fn library_inputs_must_match_once_including_the_unit_and_sign_of_zero() {
    let model = model("1");
    let project = Project::new().unwrap();
    let mut names = Vec::new();
    for fault in ["duplicate", "amount", "unit", "zero"] {
        let (mut run, mut rows) = example_run(saved("a"), 100.);
        match fault {
            "duplicate" => run.library.push(run.library[0].clone()),
            "amount" => run.library[0].value.value = 89.,
            "unit" => run.library[0].value.unit = "Pa".into(),
            "zero" => {
                run.library[0].value.value = -0.;
                rows[0].entered[0].read.value = 0.;
            }
            _ => unreachable!(),
        }
        names.push((fault, store(&project, &model, fault, &run, &rows)));
    }
    reopen(project, &model, |read| {
        for (solve, name) in names {
            assert_eq!(
                read(evaluations(solve, &name, 1)).err().as_deref(),
                Some(UNAVAILABLE),
                "{solve}"
            );
        }
    });
}

fn missing_case(rule: &RunRule) -> Reason {
    let code = String::from("NO_CASE");
    let message = String::from("No case");
    Reason {
        code,
        subject: rule.id.clone(),
        message,
    }
}

#[test]
fn a_no_case_evaluation_and_non_library_readings_do_not_invent_sources_or_amounts() {
    let model = model("1");
    let project = Project::new().unwrap();
    let (mut run, mut rows) = example_run(saved("a"), 100.);
    let Source::Saved { version, .. } = &mut run.source else {
        unreachable!()
    };
    *version = "\u{feff}".into();
    rows[0].entered.push(Entered {
        input_id: "from-model".into(),
        read: quantity(20.),
    });
    rows[0].readings.push(RowRead {
        input_id: "from-table".into(),
        ordinal: 0,
    });
    rows[1].case = None;
    rows[1].result = Err(vec![missing_case(&run.rules[rows[1].rule])]);
    let name = store(&project, &model, "one", &run, &rows);
    reopen(project, &model, |read| {
        let page = read(evaluations("one", &name, 2)).unwrap();
        assert_eq!(page["source"]["version"], "\u{feff}");
        assert_eq!(
            page["rows"][0]["inputs"],
            json!([{"input_id":"used","source":saved("c"),"value":q(90.,"MPa")}])
        );
        assert_eq!(
            page["rows"][1],
            json!({"ordinal":1,"rule":"upper","case":null,"basis":null,
            "outcome":"no_outcome","value":null,"limit":null,"inputs":[]})
        );
    });
}

#[test]
fn source_reads_need_recorded_state_a_live_request_and_an_unchanged_project_file() {
    use std::io::Write;
    let folder = Folder::new();
    let file = folder.0.join("recorded.swbpipe");
    let plain = folder.0.join("plain.json");
    let model = model("1");
    swbpipe_project_store::save(&plain, &model).unwrap();
    Project::new()
        .unwrap()
        .save(&file, &model, &jobs())
        .unwrap();
    let list = catalogue();
    let session = start(&list, swbpipe_app::blank());
    let packet = |state| {
        request(
            json!({"state":state,"query":{"kind":"library","offset":0,"limit":4}}),
            session.current().0,
        )
    };
    let both = |state| {
        let actor = session.begin("test", "R").unwrap();
        let args = packet(state);
        let result = command(&session, None, READ, &args);
        assert_eq!(result, command(&session, Some(&actor), READ, &args));
        actor.end("Finished").unwrap();
        assert!(command(&session, Some(&actor), READ, &args).is_err());
        result
    };
    assert_eq!(
        both(session.current().1.state_id()).unwrap_err(),
        UNAVAILABLE
    );
    session
        .native_smoke_document(
            "open_model",
            &request(json!({}), session.current().0).to_string(),
            &|_| Ok(Some(plain.clone())),
        )
        .unwrap();
    assert_eq!(both(model.state_id()).unwrap_err(), UNAVAILABLE);
    open(&session, &file);
    let original = both(model.state_id()).unwrap();
    assert_eq!(original["rows"].as_array().unwrap().len(), 2);
    let mut edit = construction();
    edit["expected"]["model"] = session.current().0.into();
    command(&session, None, "apply_changes", &edit).unwrap();
    let (revision, edited) = session.current();
    assert_ne!(edited.state_id(), model.state_id());
    assert_eq!(both(edited.state_id()).unwrap_err(), UNAVAILABLE);
    let previous = both(model.state_id()).unwrap();
    assert_eq!(previous["rows"], original["rows"]);
    assert_eq!(previous["project_revision"], revision);
    assert_eq!(previous["current"], false);
    let unsaved = session.unsaved();
    fs::OpenOptions::new()
        .append(true)
        .open(&file)
        .unwrap()
        .write_all(b"x")
        .unwrap();
    let changed = fs::read(&file).unwrap();
    assert_eq!(both(model.state_id()).unwrap_err(), UNAVAILABLE);
    assert_eq!(fs::read(&file).unwrap(), changed);
    assert_eq!(session.current().1.stored(), edited.stored());
    assert_eq!(session.unsaved(), unsaved);
}
