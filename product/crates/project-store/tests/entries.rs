//! Exchange records, imported numbers and rule outcomes come back exactly as they were made.
pub mod support;
use rusqlite::{Connection, params};
use std::collections::BTreeMap;
use support::history::{Folder, changed, free, record, rows};
use swbpipe_model_records::model::Model;
use swbpipe_project_store::{
    Axes, Binding, Comparison, Entry, Export, Import, ImportedValue, Item, Loss, Match, Outcome,
    Project, ProjectError, Reading, Source, Verdict,
};

fn item(kind: &str, id: &str, end: Option<&str>) -> Item {
    Item {
        kind: kind.into(),
        id: id.into(),
        end: end.map(str::to_owned),
    }
}

fn units() -> BTreeMap<String, String> {
    BTreeMap::from([
        ("force".into(), "lbf".into()),
        ("length".into(), "in".into()),
    ])
}

fn axes(up: &str) -> Axes {
    Axes {
        up: up.into(),
        rows: [[1.0, 0.0, 0.0], [0.0, 0.0, -1.0], [0.0, 1.0, -0.0]],
    }
}

fn export(file: &str, up: &str) -> Entry {
    Entry::Export(Export {
        format: "invented model batch".into(),
        file: file.into(),
        sha256: "a".repeat(64),
        options: BTreeMap::from([("vertical".into(), up.into())]),
        units: units(),
        axes: axes(up),
        // Why: Two loads that cancel leave no number in the file. Both still belong to its record.
        items: vec![
            ("10".into(), vec![item("node", "a", None)]),
            (
                "20".into(),
                vec![
                    item("point_load", "push", None),
                    item("point_load", "pull", None),
                ],
            ),
        ],
        losses: vec![Loss {
            items: vec![item("support", "gap", None)],
            what: "The file has no friction".into(),
        }],
    })
}

fn import(file: &str) -> Entry {
    Entry::Import(Import {
        format: "invented results print".into(),
        file: file.into(),
        sha256: "b".repeat(64),
        unread: vec!["Section 4".into(), "Column Δ".into()],
    })
}

fn value(value: f64, case: &str, place: Option<&str>) -> ImportedValue {
    ImportedValue {
        value,
        unit: "lbf".into(),
        quantity: "member force".into(),
        component: "Fx".into(),
        case: case.into(),
        item: "10-20".into(),
        place: place.map(str::to_owned),
    }
}

fn comparison(solve: Match<String>) -> Entry {
    let bind = |name: &str, to| Binding {
        name: name.into(),
        to,
    };
    Entry::Comparison(Comparison {
        import: "import-1".into(),
        state: Match::Verified {
            with: "from the file".into(),
        },
        solve,
        export: Match::Chosen {
            with: "export-2".into(),
            among: vec!["export-1".into(), "export-2".into()],
        },
        cases: vec![
            Binding {
                name: "OPE".into(),
                to: Match::Verified {
                    with: "SUS:1".into(),
                },
            },
            Binding {
                name: "HOT".into(),
                to: Match::None {},
            },
        ],
        items: vec![
            bind(
                "10-20 from",
                Match::Verified {
                    with: item("pipe", "p", Some("i")),
                },
            ),
            bind(
                "10-20 to",
                Match::Stale {
                    was: item("pipe", "p", Some("j")),
                },
            ),
            bind(
                "30",
                Match::Ambiguous {
                    among: vec![item("support", "s1", None), item("support", "s2", None)],
                },
            ),
        ],
        units: units(),
        axes: Some(axes("Z")),
    })
}

fn outcome(source: Source, verdict: Verdict) -> Entry {
    let reading = |value| Reading {
        value,
        unit: "MPa".into(),
    };
    Entry::Outcome(Outcome {
        source,
        rule: "sustained stress".into(),
        case: Some("SUS:1".into()),
        item: Some(item("pipe", "p", Some("i"))),
        reading: reading(90.0),
        limit: reading(if verdict == Verdict::Within {
            100.0
        } else {
            80.0
        }),
        verdict,
    })
}

fn saved(content: &str) -> Source {
    Source::Saved {
        name: "Plant rules".into(),
        file: "plant.rules".into(),
        version: "3".into(),
        content_sha256: content.repeat(64),
    }
}

fn draft(content: &str, opened_from: Option<&str>) -> Source {
    Source::Draft {
        name: "Plant rules".into(),
        version: "3".into(),
        content_sha256: content.repeat(64),
        opened_from: opened_from.map(|file| (file.into(), "1".repeat(64))),
    }
}

/// Every record of the trial, with the state and solve it names.
fn records(a: &str, b: &str) -> Vec<(String, Entry, String, Option<&'static str>)> {
    let chosen = Match::Chosen {
        with: "one".into(),
        among: vec!["one".into(), "two".into()],
    };
    let mut records = vec![
        ("export-1".into(), export("line.mbf", "Z"), a.into(), None),
        ("export-2".into(), export("line.mbf", "Y"), b.into(), None),
        ("import-1".into(), import("line.csv"), a.into(), None),
        ("import-2".into(), import("line.csv"), b.into(), None),
        ("compare".into(), comparison(chosen), a.into(), Some("one")),
        (
            "unsettled".into(),
            comparison(Match::Ambiguous {
                among: vec!["one".into(), "two".into()],
            }),
            a.into(),
            None,
        ),
    ];
    // Why: All five carry the same name and version. Only their content and origin differ.
    for (i, (source, verdict)) in [
        (saved("1"), Verdict::Within),
        (draft("2", Some("plant.rules")), Verdict::Exceeding),
        (saved("2"), Verdict::Exceeding),
        (draft("2", Some("other.rules")), Verdict::Exceeding),
        (draft("3", None), Verdict::Exceeding),
    ]
    .into_iter()
    .enumerate()
    {
        let entry = outcome(source, verdict);
        records.push((format!("outcome-{i}"), entry, a.into(), Some("one")));
    }
    records
}

fn values(name: &str) -> Vec<ImportedValue> {
    match name {
        "import-1" => vec![
            value(10.0, "OPE", Some("i")),
            value(20.0, "OPE", Some("j")),
            value(-0.0, "HOT", None),
        ],
        "import-2" => vec![
            value(10.0, "OPE", Some("i")),
            value(-10.0, "OPE", Some("j")),
        ],
        _ => vec![],
    }
}

fn filled() -> (Project, Model, Model) {
    let first = Model::from_records(support::complete()).unwrap();
    let second = changed(&first, 4.0);
    let project = Project::new().unwrap();
    record(&project, &first, "one", &rows(1.0));
    record(&project, &first, "two", &rows(2.0));
    record(&project, &second, "three", &rows(3.0));
    for (name, entry, state, solve) in records(&first.state_id(), &second.state_id()) {
        project
            .record_entry(&name, &entry, Some(&state), solve, &values(&name), &free())
            .unwrap();
    }
    (project, first, second)
}

fn check(project: &Project, first: &Model, second: &Model, saved: bool) {
    let heads = project.entries(&free()).unwrap();
    let expected = records(&first.state_id(), &second.state_id());
    assert_eq!(heads.len(), expected.len());
    for (head, (name, entry, state, solve)) in heads.iter().zip(&expected) {
        assert_eq!(&head.name, name);
        assert_eq!(head.state.as_ref(), Some(state));
        assert_eq!(head.solve.as_deref(), *solve);
        assert_eq!((head.saved, head.readable), (saved, true));
        let (kept, numbers) = project.entry(name, &free()).unwrap();
        assert_eq!(&kept, entry, "{name}");
        let bits = |v: &[ImportedValue]| v.iter().map(|v| v.value.to_bits()).collect::<Vec<_>>();
        assert_eq!(bits(&numbers), bits(&values(name)));
        assert_eq!(numbers, values(name));
    }
}

#[test]
fn bindings_losses_sources_and_imported_numbers_survive_saving_and_moving() {
    let folder = Folder::new();
    let (project, first, second) = filled();
    check(&project, &first, &second, false);
    let path = folder.file("line.swbpipe");
    project.save(&path, &second, &free()).unwrap();
    check(&project, &first, &second, true);
    let moved = folder.file("sent.swbpipe");
    std::fs::rename(&path, &moved).unwrap();
    let opened = Project::open(&moved, &free()).unwrap();
    check(&opened.project, &first, &second, true);
}

#[test]
fn a_record_must_fit_what_the_project_holds_and_is_made_once() {
    let (project, first, second) = filled();
    let state = first.state_id();
    let refused = |name: &str, entry: Entry, state: Option<&str>, solve, numbers: &[_]| {
        let answer = project.record_entry(name, &entry, state, solve, numbers, &free());
        answer.unwrap_err()
    };
    let known = Some(state.as_str());
    let again = refused("export-1", export("x", "Z"), known, None, &[]);
    assert!(matches!(again, ProjectError::Fixed(_)));
    refused("new", export("x", "Z"), Some("no state"), None, &[]);
    refused("new", export("x", "Z"), known, Some("no solve"), &[]);
    refused(
        "new",
        export("x", "Z"),
        Some(&second.state_id()),
        Some("one"),
        &[],
    );
    refused(
        "new",
        export("x", "Z"),
        known,
        None,
        &[value(1.0, "OPE", None)],
    );
    refused(
        "new",
        import("x"),
        known,
        None,
        &[value(f64::NAN, "OPE", None)],
    );
    let Entry::Comparison(mut lost) = comparison(Match::None {}) else {
        unreachable!()
    };
    lost.import = "export-1".into();
    refused("new", Entry::Comparison(lost), known, None, &[]);
    check(&project, &first, &second, false);
}

/// A later SWBPIPE can add a kind of record. This one lists it, keeps it and does not guess at it.
#[test]
fn a_kind_from_a_later_version_is_listed_and_kept_through_every_save() {
    let folder = Folder::new();
    let (project, first, second) = filled();
    let path = folder.file("line.swbpipe");
    project.save(&path, &second, &free()).unwrap();
    drop(project);
    let body = r#"{"reviewed":"by a later version","number":-0.0}"#;
    {
        let later = Connection::open(&path).unwrap();
        let next: i64 = later
            .query_row("SELECT max(id) + 1 FROM entry", [], |row| row.get(0))
            .unwrap();
        later
            .execute(
                "INSERT INTO entry VALUES (?1, 'site_review', 'review', 1, NULL, 'later', 'x', ?2)",
                params![next, body],
            )
            .unwrap();
        later
            .execute(
                "INSERT INTO entry SELECT id + 1, kind, 'wider', state, solve, recorded, digest,
                 '{\"added_field\":1}' FROM entry WHERE kind = 'site_review'",
                [],
            )
            .unwrap();
        later
            .execute(
                "INSERT INTO entry SELECT id + 1, 'export', 'wide export', state, solve, recorded,
                 digest, body FROM entry WHERE name = 'wider'",
                [],
            )
            .unwrap();
        later
            .execute_batch("CREATE TABLE site_photo(id INTEGER, name TEXT); INSERT INTO site_photo VALUES (7, 'north');")
            .unwrap();
    }
    let read = |path: &std::path::Path| {
        let file = Connection::open(path).unwrap();
        let mut rows = file
            .prepare(
                "SELECT id, kind, name, state, recorded, digest, body FROM entry WHERE id > 11",
            )
            .unwrap();
        let rows: Vec<(i64, String, String, Option<i64>, String, String, String)> = rows
            .query_map([], |r| {
                Ok((
                    r.get(0)?,
                    r.get(1)?,
                    r.get(2)?,
                    r.get(3)?,
                    r.get(4)?,
                    r.get(5)?,
                    r.get(6)?,
                ))
            })
            .unwrap()
            .map(Result::unwrap)
            .collect();
        let photo: (i64, String) = file
            .query_row("SELECT * FROM site_photo", [], |r| {
                Ok((r.get(0)?, r.get(1)?))
            })
            .unwrap();
        (rows, photo)
    };
    let before = read(&path);
    assert_eq!(before.0.len(), 3);
    let opened = Project::open(&path, &free()).unwrap();
    let heads = opened.project.entries(&free()).unwrap();
    let unread: Vec<_> = heads
        .iter()
        .filter(|head| !head.readable)
        .map(|head| (head.kind.as_str(), head.name.as_str()))
        .collect();
    assert_eq!(
        unread,
        [
            ("site_review", "review"),
            ("site_review", "wider"),
            ("export", "wide export")
        ]
    );
    let refusal = opened.project.entry("review", &free()).unwrap_err();
    assert!(!refusal.to_string().is_empty());
    let third = changed(&first, 9.0);
    record(&opened.project, &third, "four", &rows(4.0));
    opened
        .project
        .record_entry(
            "outcome-new",
            &outcome(saved("4"), Verdict::Within),
            None,
            None,
            &[],
            &free(),
        )
        .unwrap();
    opened.project.save(&path, &third, &free()).unwrap();
    let other = folder.file("copy.swbpipe");
    opened.project.save(&other, &third, &free()).unwrap();
    for path in [&path, &other] {
        let after = read(path);
        assert_eq!(after.1, before.1);
        assert_eq!(after.0[..3], before.0[..]);
        assert_eq!(after.0.len(), 4);
    }
}
