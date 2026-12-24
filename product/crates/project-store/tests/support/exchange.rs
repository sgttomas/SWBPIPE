//! Invented records of exchange and of rule outcomes, and the project that holds them.
use super::history::{changed, free, record, rows};
use std::collections::BTreeMap;
use swbpipe_model_records::model::Model;
use swbpipe_project_store::{
    Axes, Binding, Comparison, Entry, Export, Import, ImportedValue, Item, Loss, Match, Outcome,
    Project, Reading, Source, Verdict,
};

pub fn item(kind: &str, id: &str, end: Option<&str>) -> Item {
    Item {
        kind: kind.into(),
        id: id.into(),
        end: end.map(str::to_owned),
    }
}

pub fn units() -> BTreeMap<String, String> {
    BTreeMap::from([
        ("force".into(), "lbf".into()),
        ("length".into(), "in".into()),
    ])
}

pub fn axes(up: &str) -> Axes {
    Axes {
        up: up.into(),
        rows: [[1.0, 0.0, 0.0], [0.0, 0.0, -1.0], [0.0, 1.0, -0.0]],
    }
}

pub fn export(file: &str, up: &str) -> Entry {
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

pub fn import(file: &str) -> Entry {
    Entry::Import(Import {
        format: "invented results print".into(),
        file: file.into(),
        sha256: "b".repeat(64),
        unread: vec!["Section 4".into(), "Column Δ".into()],
    })
}

pub fn value(value: f64, case: &str, place: Option<&str>) -> ImportedValue {
    ImportedValue {
        value,
        unit: "lbf".into(),
        quantity: "member force".into(),
        component: "Fx".into(),
        axes: "global, vertical Z".into(),
        case: case.into(),
        item: "10-20".into(),
        place: place.map(str::to_owned),
    }
}

pub fn comparison(state: Match<String>, solve: Match<String>, export: Match<String>) -> Entry {
    let bind = |name: &str, to| Binding {
        name: name.into(),
        to,
    };
    Entry::Comparison(Comparison {
        import: "import-1".into(),
        state,
        solve,
        export,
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

pub fn outcome(source: Source, verdict: Verdict) -> Entry {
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

pub fn saved(content: &str) -> Source {
    Source::Saved {
        name: "Plant rules".into(),
        file: "plant.rules".into(),
        version: "3".into(),
        content_sha256: content.repeat(64),
    }
}

pub fn draft(content: &str, opened_from: Option<&str>) -> Source {
    Source::Draft {
        name: "Plant rules".into(),
        version: "3".into(),
        content_sha256: content.repeat(64),
        opened_from: opened_from.map(|file| (file.into(), "1".repeat(64))),
    }
}

pub fn found(with: &str) -> Match<String> {
    Match::Verified { with: with.into() }
}

pub fn chosen(with: &str, other: &str) -> Match<String> {
    Match::Chosen {
        with: with.into(),
        among: vec![other.into(), with.into()],
    }
}

/// Exports and solves of one state and of another, with matches settled in every way.
pub fn records(a: &str, b: &str) -> Vec<(String, Entry, String, Option<&'static str>)> {
    let mut records = vec![
        ("export-1".into(), export("line.mbf", "Z"), a.into(), None),
        ("export-2".into(), export("line.mbf", "Y"), b.into(), None),
        ("export-3".into(), export("again.mbf", "Y"), a.into(), None),
        ("import-1".into(), import("line.csv"), a.into(), None),
        ("import-2".into(), import("line.csv"), b.into(), None),
        (
            "compare".into(),
            comparison(found(a), chosen("one", "two"), found("export-1")),
            a.into(),
            Some("one"),
        ),
        // Why: The same state has another solve and another export, so neither can be assumed.
        (
            "person chose".into(),
            comparison(chosen(a, b), found("two"), chosen("export-3", "export-1")),
            a.into(),
            Some("two"),
        ),
        (
            "other state".into(),
            comparison(found(b), found("three"), found("export-2")),
            b.into(),
            Some("three"),
        ),
        (
            "unsettled".into(),
            comparison(
                found(a),
                Match::Ambiguous {
                    among: vec!["one".into(), "two".into()],
                },
                Match::Stale {
                    was: "export-1".into(),
                },
            ),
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

pub fn values(name: &str) -> Vec<ImportedValue> {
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

pub fn filled() -> (Project, Model, Model) {
    let first = Model::from_records(super::complete()).unwrap();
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
