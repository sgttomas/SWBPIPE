//! Exchange records, imported numbers and rule outcomes come back exactly as they were made.
pub mod support;
use rusqlite::{Connection, params};
use sha2::{Digest, Sha256};
use support::{
    exchange::{
        chosen, comparison, draft, export, filled, found, import, outcome, records, saved, value,
        values,
    },
    history::{Folder, changed, damage, free, record, rows},
};
use swbpipe_model_records::model::Model;
use swbpipe_project_store::{Entry, ImportedValue, Match, Project, ProjectError, Source, Verdict};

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
        // Why: Equal numbers can differ in the sign of zero. Their text cannot.
        assert_eq!(format!("{kept:?}"), format!("{entry:?}"), "{name}");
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
    let Entry::Comparison(mut lost) = comparison(found(&state), Match::None {}, Match::None {})
    else {
        unreachable!()
    };
    lost.import = "export-1".into();
    refused("new", Entry::Comparison(lost), known, None, &[]);
    refused("new", export("x", "Z"), None, None, &[]);
    let other = second.state_id();
    let settled = |s: &str, solve: &str| comparison(found(s), found(solve), found("export-1"));
    for (entry, state, solve) in [
        (settled(&other, "one"), known, Some("one")),
        (settled(&state, "two"), known, Some("one")),
        (settled(&state, "one"), known, None),
        (settled(&state, "one"), None, None),
        (settled(&other, "three"), known, Some("one")),
    ] {
        refused("new", entry, state, solve, &[]);
    }
    let uncertain = comparison(found(&state), Match::None {}, Match::None {});
    refused("new", uncertain, known, Some("one"), &[]);
    let unknown = comparison(found(&state), found("one"), found("import-1"));
    refused("new", unknown, known, Some("one"), &[]);
    let Match::Chosen { with, .. } = chosen("one", "two") else {
        unreachable!()
    };
    let unoffered = Match::Chosen {
        with,
        among: vec!["two".into()],
    };
    let unoffered = comparison(found(&state), unoffered, found("export-1"));
    refused("new", unoffered, known, Some("one"), &[]);
    for number in [f64::NAN, f64::INFINITY] {
        let Entry::Outcome(mut entry) = outcome(saved("1"), Verdict::Within) else {
            unreachable!()
        };
        entry.reading.value = number;
        refused("new", Entry::Outcome(entry), known, Some("one"), &[]);
        let Entry::Export(mut entry) = export("x", "Z") else {
            unreachable!()
        };
        entry.axes.rows[1][2] = number;
        refused("new", Entry::Export(entry), known, None, &[]);
    }
    check(&project, &first, &second, false);
}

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
        let [save, state, solve, entry]: [i64; 4] = later
            .query_row("SELECT save, state, solve, entry + 3 FROM total", [], |r| {
                Ok([r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?])
            })
            .unwrap();
        let counted = [save, state, solve, entry].map(i64::to_le_bytes).concat();
        later
            .execute(
                "UPDATE total SET entry = ?1, digest = ?2",
                params![entry, format!("{:x}", Sha256::digest(counted))],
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
                "SELECT id, kind, name, state, recorded, digest, body FROM entry WHERE id > 14",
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
    assert!(matches!(refusal, ProjectError::Refused(_)), "{refusal}");
    assert!(refusal.to_string().contains("stays in the project"));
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

// Why: A project can be sent to others, and a folder often names a person.
#[test]
fn a_record_names_a_file_without_its_folder_and_the_project_keeps_no_folder() {
    let folder = Folder::new();
    let place = folder.file("Invented Person");
    std::fs::create_dir(&place).unwrap();
    let (project, first, second) = filled();
    let known = first.state_id();
    let state = Some(known.as_str());
    for (n, file) in [
        "/Users/person/plant.rules",
        "work/plant.rules",
        "C:\\Work\\plant.rules",
        "plant.rules/",
        "..",
        " ",
    ]
    .into_iter()
    .enumerate()
    {
        let Entry::Export(mut sent) = export("x", "Z") else {
            unreachable!()
        };
        let Entry::Import(mut read) = import("x") else {
            unreachable!()
        };
        (sent.file, read.file) = (file.into(), file.into());
        let mut kept = saved("1");
        if let Source::Saved { file: name, .. } = &mut kept {
            *name = file.into();
        }
        for (kind, entry) in [
            ("export", Entry::Export(sent)),
            ("import", Entry::Import(read)),
            ("saved", outcome(kept, Verdict::Within)),
            ("draft", outcome(draft("1", Some(file)), Verdict::Within)),
        ] {
            let answer =
                project.record_entry(&format!("{kind} {n}"), &entry, state, None, &[], &free());
            let refusal = answer.expect_err(file).to_string();
            assert!(
                refusal.contains("without its folder"),
                "{kind} {file} gave {refusal}"
            );
        }
    }
    let odd = outcome(draft("1", Some("My rules: 3 (Δ).rules")), Verdict::Within);
    project
        .record_entry("odd", &odd, state, None, &[], &free())
        .unwrap();
    let path = place.join("line.swbpipe");
    project.save(&path, &second, &free()).unwrap();
    let opened = Project::open(&path, &free()).unwrap();
    opened.project.save(&path, &opened.model, &free()).unwrap();
    let bytes = std::fs::read(&path).unwrap();
    let held = |text: &str| {
        bytes
            .windows(text.len())
            .any(|part| part == text.as_bytes())
    };
    assert!(held("My rules: 3 (Δ).rules"));
    assert!(!held("Invented Person"));
    assert!(!held(folder.file("").to_str().unwrap()));
}

#[test]
fn an_association_swapped_lost_or_settled_in_the_file_is_refused_by_name() {
    let folder = Folder::new();
    let (project, first, second) = filled();
    let path = folder.file("line.swbpipe");
    project.save(&path, &second, &free()).unwrap();
    let body = |old: &str, new: &str| {
        format!(
            "UPDATE entry SET body = replace(body, '{old}', '{new}') WHERE instr(body, '{old}')"
        )
    };
    let (a, b) = (first.state_id(), second.state_id());
    let acts = [
        ("compare", body("export-1", "export-3")),
        (
            "person chose",
            body("\"with\":\"export-3\"", "\"with\":\"export-1\""),
        ),
        (
            "person chose",
            body("\"match\":\"chosen\"", "\"match\":\"verified\""),
        ),
        ("compare", body("SUS:1", "HOT")),
        ("compare", body("10-20 from", "10-20 to")),
        (
            "unsettled",
            body("\"match\":\"ambiguous\"", "\"match\":\"settled\""),
        ),
        (
            "unsettled",
            body("\"match\":\"stale\"", "\"match\":\"none\""),
        ),
        ("other state", body(&b, &a)),
        ("export-1", body("push", "pull")),
        ("export-1", body("\"length\":\"in\"", "\"length\":\"ft\"")),
        (
            "export-1",
            "UPDATE entry SET state = 3 - state WHERE kind = 'export'".into(),
        ),
        (
            "compare",
            "UPDATE entry SET solve = 2 WHERE name = 'compare'".into(),
        ),
        (
            "person chose",
            "UPDATE entry SET solve = NULL WHERE solve = 2".into(),
        ),
        (
            "import-1",
            "UPDATE imported SET load_case = 'HOT' WHERE load_case = 'OPE'".into(),
        ),
        (
            "import-1",
            "UPDATE imported SET value = 30 - value WHERE value IN (10.0, 20.0)".into(),
        ),
        ("import-1", "UPDATE imported SET unit = 'N'".into()),
        ("import-1", "DELETE FROM imported WHERE ordinal = 2".into()),
    ];
    let broken = folder.file("broken.swbpipe");
    for (name, act) in &acts {
        std::fs::copy(&path, &broken).unwrap();
        damage(&broken, act);
        let opened = Project::open(&broken, &free()).unwrap().project;
        let refusal = opened.entry(name, &free()).expect_err(act).to_string();
        assert!(refusal.contains(name), "{act} gave {refusal}");
    }
}
