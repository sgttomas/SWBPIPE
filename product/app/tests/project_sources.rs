//! Both callers inspect real stored source records, including a draft that later became a file.
#![cfg(feature = "native-smoke")]
pub mod support;
use std::fs;
use support::*;
use swbpipe_model_records::model::Quantity;
use swbpipe_project_store::{
    CaseEnd, CaseOutcome, Entered, Evaluation, LibraryInput, NewSolve, Outcome, Project, Run,
    RunCase, RunRule, Solver, Source,
};
use swbpipe_results::reader::{Builder, Frame, Held, Identity, Kinds};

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
    let memory = jobs();
    let state = m.state_id();
    let table = Held::new(
        Identity {
            solve: solve.into(),
            state: state.clone(),
            revision: 7,
        },
        Frame::open(
            Builder::with_context(0, usize::MAX, "{}".into())
                .unwrap()
                .finish()
                .unwrap(),
        )
        .unwrap(),
        Arc::new(Kinds::discover(&root().join("../crates/results/kinds")).unwrap()),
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
                input_id: "used".into(),
                value: quantity(90.),
                source: saved("c"),
            },
            LibraryInput {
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
    let evaluate = || {
        (0..5).map(|i| Evaluation {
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
    };
    project
        .record_run(&run, evaluate, &state, solve, &memory)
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
                    json!([{"input_id":"used","source":saved("c")}])
                } else {
                    json!([])
                }
            );
        }
    }
    let mut wrong = runs(0);
    wrong["revision"] = json!(8);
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
