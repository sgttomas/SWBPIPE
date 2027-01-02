//! Exchange records and imported numbers come back exactly as they were made.
pub mod support;
use miniz_oxide::{deflate::compress_to_vec_zlib, inflate::decompress_to_vec_zlib};
use rusqlite::{Connection, params};
use sha2::{Digest, Sha256};
use std::path::Path;
use support::{
    complete,
    exchange::{chosen, comparison, export, filled, found, import, records, value, values},
    history::{Folder, changed, damage, free, record, rows},
};
use swbpipe_model_records::model::{Model, Origin};
use swbpipe_project_store::{Entry, ImportedValue, Match, Project, ProjectError};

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
            .prepare("SELECT id, kind, name, state, recorded, digest, body FROM entry WHERE id > 9")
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
        .record_entry("import-new", &import("later.csv"), None, None, &[], &free())
        .unwrap();
    let path = folder.file("later.swbpipe");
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
        " .. ",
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
        for (kind, entry) in [
            ("export", Entry::Export(sent)),
            ("import", Entry::Import(read)),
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
    let odd = import("My rules: 3 (Δ).rules");
    project
        .record_entry("odd", &odd, state, None, &[], &free())
        .unwrap();
    // Why: The supplier of a name has the whole path. The model takes its last part and refuses the rest.
    let source = place.join("pipes.json");
    let mut draft = second.records().clone();
    let from = |file: &str| Origin::Library {
        file: file.into(),
        version: "1".into(),
        record: "pipe".into(),
        content_sha256: "a".repeat(64),
    };
    draft.records[0].source.origin = from(source.to_str().unwrap());
    let refusal = Model::from_records(draft.clone()).unwrap_err();
    assert!(refusal[0].message.contains("without a folder"));
    draft.records[0].source.origin = from(source.file_name().unwrap().to_str().unwrap());
    let second = Model::from_records(draft).unwrap();
    let path = place.join("line.swbpipe");
    project.save(&path, &second, &free()).unwrap();
    let opened = Project::open(&path, &free()).unwrap();
    let path = place.join("again.swbpipe");
    opened.project.save(&path, &opened.model, &free()).unwrap();
    let bytes = std::fs::read(&path).unwrap();
    let held = |text: &str| {
        bytes
            .windows(text.len())
            .any(|part| part == text.as_bytes())
    };
    // Why: The file keeps each model packed, so its text must be read out to be searched.
    let states = opened.project.history(&free()).unwrap();
    let texts: Vec<_> = states
        .iter()
        .map(|state| opened.project.model(&state.state, &free()).unwrap())
        .map(|model| model.stored().to_owned())
        .collect();
    assert!(texts.iter().any(|text| text.contains("pipes.json")));
    assert!(!texts.iter().any(|text| text.contains("Invented Person")));
    assert!(held("My rules: 3 (Δ).rules"));
    assert!(!held("Invented Person"));
    assert!(!held(folder.file("").to_str().unwrap()));
}

// Why: A development build before the rule could write such a state. This makes the rows it made.
fn put_folder_in_state(path: &Path, known: &str) -> String {
    let link = Connection::open(path).unwrap();
    let (id, recorded, packed): (i64, String, Vec<u8>) = link
        .query_row(
            "SELECT id, recorded, model FROM state WHERE hash = ?1",
            [known],
            |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?)),
        )
        .unwrap();
    let text = String::from_utf8(decompress_to_vec_zlib(&packed).unwrap()).unwrap();
    // Why: The new name is as long as the old one, so the state's sizes stay right.
    let text = text.replace("pipes.json", "Ann/p.json");
    let hash = format!("{:x}", Sha256::digest(&text));
    let digest = |id: Option<i64>, recorded: &str| {
        let mut all = id.map_or(vec![], |id| id.to_le_bytes().to_vec());
        for part in [&hash, recorded] {
            all.extend((part.len() as i64).to_le_bytes());
            all.extend(part.as_bytes());
        }
        format!("{:x}", Sha256::digest(&all))
    };
    let packed: String = compress_to_vec_zlib(text.as_bytes(), 6)
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect();
    let mut act = format!(
        "UPDATE state SET hash = '{hash}', model = x'{packed}', digest = '{}' WHERE id = {id};",
        digest(None, &recorded)
    );
    let saves: Vec<(i64, String)> = link
        .prepare("SELECT id, recorded FROM save WHERE state = ?1")
        .unwrap()
        .query_map([id], |row| Ok((row.get(0)?, row.get(1)?)))
        .unwrap()
        .map(Result::unwrap)
        .collect();
    for (save, recorded) in saves {
        act += &format!(
            "UPDATE save SET digest = '{}' WHERE id = {save};",
            digest(Some(save), &recorded)
        );
    }
    drop(link);
    damage(path, &act);
    hash
}

#[test]
fn no_route_records_a_folder_and_a_save_only_carries_an_earlier_state_as_it_was() {
    let folder = Folder::new();
    let named = |x: f64| {
        let mut draft = Model::from_records(complete()).unwrap().records().clone();
        draft.records[0].source.origin = Origin::Library {
            file: "pipes.json".into(),
            version: "1".into(),
            record: "pipe".into(),
            content_sha256: "a".repeat(64),
        };
        changed(&Model::from_records(draft).unwrap(), x)
    };
    let (first, second) = (named(1.0), named(2.0));
    let says = |refusal: ProjectError| {
        let ProjectError::Invalid(found) = refusal else {
            panic!("{refusal}")
        };
        assert!(found[0].message.contains("without a folder"));
    };
    // Why: Recording and saving take a model, and no model can be made with a folder.
    let text = first.stored().replace("pipes.json", "Ann/p.json");
    says(ProjectError::Invalid(Model::open(&text).unwrap_err()));
    let file = folder.file("line.json");
    std::fs::write(&file, &text).unwrap();
    assert!(Project::open(&file, &free()).is_err());
    std::fs::write(&file, first.stored()).unwrap();
    Project::open(&file, &free()).unwrap();

    let path = folder.file("open.swbpipe");
    let project = Project::new().unwrap();
    project.save(&path, &first, &free()).unwrap();
    put_folder_in_state(&path, &first.state_id());
    says(Project::open(&path, &free()).unwrap_err());

    let path = folder.file("earlier.swbpipe");
    let project = Project::new().unwrap();
    project
        .save(&folder.file("first.swbpipe"), &first, &free())
        .unwrap();
    project.save(&path, &second, &free()).unwrap();
    let old = put_folder_in_state(&path, &first.state_id());
    let copy = folder.file("copy.swbpipe");
    for next in [&copy, &folder.file("again.swbpipe")] {
        let opened = Project::open(&path, &free()).unwrap();
        assert_eq!(opened.model.stored(), second.stored());
        says(opened.project.model(&old, &free()).unwrap_err());
        opened.project.save(next, &named(3.0), &free()).unwrap();
        let after = Project::open(next, &free()).unwrap().project;
        says(after.model(&old, &free()).unwrap_err());
        let states = after.history(&free()).unwrap();
        let held = states.iter().filter(|state| state.state == old).count();
        assert_eq!((states.len(), held), (3, 1));
    }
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
