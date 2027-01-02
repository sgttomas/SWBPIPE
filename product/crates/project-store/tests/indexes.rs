//! An index is a second copy of what the rows say, and it can be damaged by itself.
pub mod support;
use rusqlite::{Connection, params};
use serde_json::json;
use std::{collections::BTreeSet, fs, path::Path};
use support::history::{
    Folder, changed, damage, every_row, free, groups, kinds, record, rows, table,
};
use support::{
    exchange::value,
    runs::{evaluations, run},
};
use swbpipe_model_records::model::Model;
use swbpipe_project_store::{Entry, Import, Need, NewSolve, Project, ProjectError, Solver};
use swbpipe_results::reader::{Basis, Held};

struct Index {
    name: &'static str,
    table: &'static str,
    // Why: The first row loses its entry, and the two exchange theirs.
    rows: [&'static str; 2],
    column: &'static str,
    // Why: An extra entry leads to a row the file does not have.
    extra: &'static str,
}

const INDEXES: [Index; 10] = [
    Index {
        name: "sqlite_autoindex_state_1",
        table: "state",
        rows: ["id = 1", "id = 2"],
        column: "hash",
        extra: "SELECT 99, 'ghost', recorded, bytes, weight, model, digest",
    },
    Index {
        name: "sqlite_autoindex_solve_1",
        table: "solve",
        rows: ["id = 1", "id = 2"],
        column: "name",
        extra: "SELECT 99, 'ghost', state, layout, digest, head, bytes, context",
    },
    Index {
        name: "sqlite_autoindex_entry_1",
        table: "entry",
        rows: ["id = 1", "id = 2"],
        column: "name",
        extra: "SELECT 99, kind, 'ghost', state, solve, recorded, digest, body",
    },
    Index {
        name: "sqlite_autoindex_layout_1",
        table: "layout",
        rows: ["id = 1", "id = 2"],
        column: "digest",
        extra: "SELECT 99, 'ghost', rows, longest, keys, links",
    },
    Index {
        name: "sqlite_autoindex_block_1",
        table: "block",
        rows: ["id = 1", "id = 2"],
        column: "digest",
        extra: "SELECT 99999, 'ghost', rows",
    },
    Index {
        name: "label_hash",
        table: "label",
        rows: ["text = 'SUS:1'", "text = 'Δ hot'"],
        column: "hash",
        extra: "SELECT 99999, hash, 'ghost'",
    },
    Index {
        name: "slot_basis",
        table: "slot",
        rows: ["block = 1 AND place = 0", "block = 1 AND place = 1"],
        column: "shape",
        extra: "SELECT block, 9999, head, tail, entity, basis, shape, parts",
    },
    Index {
        name: "sqlite_autoindex_imported_1",
        table: "imported",
        rows: ["value = 1.0", "value = 2.0"],
        column: "ordinal",
        extra: "SELECT entry, 99, 3.0, unit, quantity, component, axes, load_case, item, place",
    },
    Index {
        name: "sqlite_autoindex_reason_1",
        table: "reason",
        rows: ["code = 'LIMIT_MISSING'", "code = 'VALUE_IMPOSSIBLE'"],
        column: "number",
        extra: "SELECT entry, 99, 'ghost', subject, message",
    },
    Index {
        name: "sqlite_autoindex_entered_1",
        table: "entered",
        rows: ["rowid = 1", "rowid = 2"],
        column: "number",
        extra: "SELECT entry, 99, input, 8.5, unit",
    },
];

const GHOSTS: [&str; 10] = [
    "id = 99",
    "id = 99",
    "id = 99",
    "id = 99",
    "id = 99999",
    "id = 99999",
    "place = 9999",
    "ordinal = 99",
    "number = 99",
    "number = 99",
];

// Why: The rows are changed with the index in place, then changed back without it.
fn plant(path: &Path, index: &Index, there: &str, back: &str) {
    damage(path, there);
    let open = || {
        let link = Connection::open(path).unwrap();
        link.execute_batch("PRAGMA foreign_keys = OFF; PRAGMA writable_schema = ON")
            .unwrap();
        link
    };
    let link = open();
    let text = |name: &str| -> Option<String> {
        let sql = "SELECT sql FROM sqlite_schema WHERE name = ?1";
        link.query_row(sql, [name], |row| row.get(0)).unwrap()
    };
    let (own, table) = (text(index.name), text(index.table).unwrap());
    let root: i64 = link
        .query_row(
            "SELECT rootpage FROM sqlite_schema WHERE name = ?1",
            [index.name],
            |row| row.get(0),
        )
        .unwrap();
    let plain = [
        " UNIQUE",
        ", PRIMARY KEY(entry, ordinal)",
        ", PRIMARY KEY(entry, number)",
    ]
    .into_iter()
    .fold(table.replace(",\n  PRIMARY", ", PRIMARY"), |sql, key| {
        sql.replace(key, "")
    });
    let set = "UPDATE sqlite_schema SET sql = ?1 WHERE name = ?2";
    link.execute("DELETE FROM sqlite_schema WHERE name = ?1", [index.name])
        .unwrap();
    link.execute(set, [plain.as_str(), index.table]).unwrap();
    drop(link);
    damage(path, back);
    let link = open();
    link.execute(set, [table.as_str(), index.table]).unwrap();
    link.execute(
        "INSERT INTO sqlite_schema VALUES ('index', ?1, ?2, ?3, ?4)",
        params![index.name, index.table, root, own],
    )
    .unwrap();
    drop(link);
    let told: Vec<String> = Connection::open(path)
        .unwrap()
        .prepare("PRAGMA integrity_check")
        .unwrap()
        .query_map([], |row| row.get(0))
        .unwrap()
        .map(Result::unwrap)
        .collect();
    assert!(
        told.iter().any(|line| line.contains(index.name)),
        "{told:?}"
    );
}

// Why: SQL cannot make one row's entry twice, so an entry of a removed row is turned into it.
fn plant_twice(path: &Path) {
    let index = &INDEXES[5];
    assert_eq!(index.name, "label_hash");
    let there = "INSERT INTO label SELECT -5, hash, 'ghost' FROM label WHERE text = 'SUS:1';";
    plant(path, index, there, "DELETE FROM label WHERE id = -5;");
    let (id, hash): (i64, i64) = Connection::open(path)
        .unwrap()
        .query_row(
            "SELECT id, hash FROM label NOT INDEXED WHERE text = 'SUS:1'",
            [],
            |row| Ok((row.get(0)?, row.get(1)?)),
        )
        .unwrap();
    let mut entry = hash.to_be_bytes().to_vec();
    entry.push(-5_i8 as u8);
    let mut bytes = fs::read(path).unwrap();
    let mut places = (0..bytes.len() - 9).filter(|&at| bytes[at..at + 9] == entry[..]);
    let at = places.next().unwrap();
    assert!(places.next().is_none());
    bytes[at + 8] = i8::try_from(id).unwrap() as u8;
    fs::write(path, bytes).unwrap();
}

fn once_each(path: &Path) {
    let link = Connection::open(path).unwrap();
    for index in &INDEXES[..5] {
        let sql = format!(
            "SELECT count(*) - count(DISTINCT {}) FROM {} NOT INDEXED",
            index.column, index.table
        );
        let twice: i64 = link.query_row(&sql, [], |row| row.get(0)).unwrap();
        assert_eq!(twice, 0, "{} holds a record twice", index.table);
    }
}

const SOLVES: [&str; 3] = ["one", "two", "three"];
const ENTRIES: [&str; 3] = ["first", "second", "third"];

const CASES: [(&str, &str); 2] = [("load_case", "SUS:1"), ("load_case", "Δ hot")];

fn arrays(held: &Held) -> Result<String, String> {
    let mut all = String::new();
    for (ty, set) in CASES {
        for kind in kinds().declarations() {
            let array = held.view_array(&Basis::new(ty, set), &kind.kind)?;
            all += &json!(array).to_string();
        }
    }
    Ok(all)
}

// Why: Each reading stands alone, so a refusal of one cannot hide what another gives.
fn readings(path: &Path, states: &[String]) -> Vec<(String, Result<String, ProjectError>)> {
    let opened = match Project::open(path, &free()) {
        Ok(opened) => opened,
        Err(refusal) => return vec![("opening".into(), Err(refusal))],
    };
    let project = opened.project;
    let mut all = vec![
        (
            "the history".into(),
            project.history(&free()).map(|h| json!(h).to_string()),
        ),
        (
            "the records".into(),
            project.entries(&free()).map(|e| json!(e).to_string()),
        ),
    ];
    for state in states {
        let model = project.model(state, &free());
        let model = model.map(|model| model.stored().to_owned());
        all.push((format!("the model {}", &state[..4]), model));
    }
    for name in SOLVES {
        let read = project.table(name).and_then(|stored| {
            stored.read(kinds(), 3, groups(&CASES), &free(), |held| arrays(held))
        });
        all.push((format!("the arrays of {name}"), read));
        let quantities = project.table(name).and_then(|stored| {
            stored.read(kinds(), 3, Need::Quantities, &free(), |held| {
                Ok(json!(held.quantities()?).to_string())
            })
        });
        all.push((format!("the quantities of {name}"), quantities));
        let rows = project.table(name).and_then(|stored| {
            stored.read(kinds(), 3, Need::Rows(1), &free(), |_| Ok(()))?;
            Ok(format!("{:?}", every_row(&stored)))
        });
        all.push((format!("the rows of {name}"), rows));
        let context = project.context(name, &free());
        all.push((format!("the messages of {name}"), context));
    }
    for name in ENTRIES {
        let read = project.entry(name, &free()).map(|e| format!("{e:?}"));
        all.push((format!("the record {name}"), read));
    }
    let page = project.runs(&free()).and_then(|runs| {
        let page = project.run_page(&runs[0].name, 0, 100, &free())?;
        Ok(format!("{runs:?} {page:?}"))
    });
    all.push(("the run".into(), page));
    all
}

#[test]
fn no_reading_leaves_out_or_exchanges_what_a_damaged_index_lost() {
    let folder = Folder::new();
    let path = folder.file("line.swbpipe");
    let model = Model::from_records(support::complete()).unwrap();
    let edited = changed(&model, 44.0);
    let project = Project::new().unwrap();
    record(&project, &model, "one", &rows(1.0));
    let mut other = rows(2.0);
    other[41].id = "only in two".into();
    record(&project, &edited, "two", &other);
    record(&project, &model, "three", &rows(3.0));
    for name in ENTRIES {
        let numbers: Vec<_> = match name {
            "first" => [1.0, 2.0].map(|n| value(n, "OPE", None)).into(),
            _ => vec![],
        };
        let entry = Entry::Import(Import {
            format: "invented".into(),
            file: name.into(),
            sha256: "a".repeat(64),
            unread: vec![],
        });
        let state = model.state_id();
        project
            .record_entry(name, &entry, Some(&state), None, &numbers, &free())
            .unwrap();
    }
    let kept = project.record_run(
        &run(),
        || evaluations().into_iter(),
        &model.state_id(),
        "one",
        &free(),
    );
    assert!(kept.unwrap().new);
    project.save(&path, &model, &free()).unwrap();
    let states = [model.state_id(), edited.state_id()];
    let sound = readings(&path, &states);
    assert!(sound.iter().all(|(_, read)| read.is_ok()));
    let named: BTreeSet<String> = Connection::open(&path)
        .unwrap()
        .prepare("SELECT name FROM sqlite_schema WHERE type = 'index'")
        .unwrap()
        .query_map([], |row| row.get(0))
        .unwrap()
        .map(Result::unwrap)
        .collect();
    let tried: BTreeSet<_> = INDEXES.iter().map(|i| i.name.to_owned()).collect();
    assert_eq!(named, tried, "an index has no trial");
    let broken = folder.file("broken.swbpipe");
    for (index, ghost) in INDEXES.iter().zip(GHOSTS) {
        let Index {
            name,
            table: of,
            rows: [first, second],
            column,
            extra,
        } = index;
        let exchange = format!(
            "CREATE TABLE kept AS SELECT (SELECT {column} FROM {of} WHERE {first}) a,
               (SELECT {column} FROM {of} WHERE {second}) b;
             UPDATE {of} SET {column} = -1 WHERE {first};
             UPDATE {of} SET {column} = (SELECT a FROM kept) WHERE {second};
             UPDATE {of} SET {column} = (SELECT b FROM kept) WHERE {first};
             DROP TABLE kept;"
        );
        for (loss, there, back) in [
            (
                "lost",
                format!(
                    "CREATE TABLE kept AS SELECT * FROM {of} WHERE {first};
                     DELETE FROM {of} WHERE {first};"
                ),
                format!("INSERT INTO {of} SELECT * FROM kept; DROP TABLE kept;"),
            ),
            (
                "extra",
                format!("INSERT INTO {of} {extra} FROM {of} WHERE {first};"),
                format!("DELETE FROM {of} WHERE {ghost};"),
            ),
            ("exchanged", exchange.clone(), exchange),
            ("second", String::new(), String::new()),
        ] {
            fs::copy(&path, &broken).unwrap();
            match (loss, *name) {
                ("second", "label_hash") => plant_twice(&broken),
                ("second", _) => continue,
                _ => plant(&broken, index, &there, &back),
            }
            let mut refused = Vec::new();
            for ((what, read), (_, whole)) in readings(&broken, &states).into_iter().zip(&sound) {
                match read {
                    Ok(read) => assert_eq!(
                        &read,
                        whole.as_ref().unwrap(),
                        "{name}, {loss} entry: {what} is not what the rows say"
                    ),
                    Err(refusal @ ProjectError::Damaged(_)) => {
                        assert!(!refusal.to_string().is_empty());
                        refused.push(what);
                    }
                    Err(other) => panic!("{name}, {loss} entry: {what} gave {other}"),
                }
            }
            println!("{name}, {loss} entry: refused {refused:?}");
            // Why: A new solve must not take the place or the names of another.
            let Ok(opened) = Project::open(&broken, &free()) else {
                continue;
            };
            let again = opened.project;
            let state = model.state_id();
            let mut wider = rows(1.0);
            wider.push(wider[0].clone());
            for (new, given) in [
                ("wider", wider),
                ("one", rows(1.0)),
                ("fresh", rows(1.0)),
                ("ghost", rows(5.0)),
            ] {
                let solved = table(new, &state, &given, true);
                let solve = NewSolve {
                    state: &state,
                    model: &model,
                    table: &solved,
                    mode: "sparse_interactive",
                    solver: Solver::Person,
                    build: "0.0.0",
                    cases: vec![],
                };
                let answer = again.record_solve(solve, &free());
                assert!(
                    new != "one" || answer.is_err(),
                    "{name}, {loss}: recorded twice"
                );
                if answer.is_ok() {
                    let stored = again.table(new).unwrap();
                    let read =
                        stored.read(kinds(), 3, groups(&CASES), &free(), |held| arrays(held));
                    assert_eq!(
                        read.unwrap(),
                        arrays(&solved).unwrap(),
                        "{name}, {loss}: {new}"
                    );
                }
            }
            // Why: A save must not turn a damaged index into damaged rows.
            let place = folder.file(&format!("saved-{name}-{loss}.swbpipe"));
            if again.save(&place, &model, &free()).is_ok() {
                once_each(&place);
            }
        }
    }
}
