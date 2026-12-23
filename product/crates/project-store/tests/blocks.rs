//! Solves that share blocks of row names read back as if each had been stored alone.
pub mod support;
use rusqlite::Connection;
use serde_json::json;
use std::{collections::BTreeSet, fs, path::Path};
use support::history::{Folder, free, kinds, record, rows, table};
use swbpipe_model_records::model::Model;
use swbpipe_project_store::{NewSolve, Project, Solver};
use swbpipe_results::reader::{Basis, Held, Row};

const DISPLACEMENT: &str = "global_nodal_displacement_x";

fn named(entity: &str, count: usize) -> Vec<Row> {
    let kinds = kinds();
    let x = &kinds.get(DISPLACEMENT).unwrap().example;
    let y = &kinds.get("global_nodal_displacement_y").unwrap().example;
    (0..count)
        .map(|n| {
            let mut row = if n % 2 == 0 { x } else { y }.clone();
            row.entity_ref = entity.into();
            row.id = format!("result:{}:{entity}:{n}", row.kind);
            row
        })
        .collect()
}

// Why: One record has a single row, and one has more rows than a block may hold.
fn line() -> Vec<(String, usize)> {
    (0..120)
        .map(|n| {
            let count = match n {
                40 => 1,
                80 => 5000,
                _ => 6,
            };
            (format!("node:{n}"), count)
        })
        .collect()
}

fn results(records: &[(String, usize)], seed: f64) -> Vec<Row> {
    let mut all = Vec::new();
    for set in ["SUS:1", "Δ hot"] {
        for (entity, count) in records {
            // Why: One case with the long record is enough to pass a block's limit.
            let count = if set == "SUS:1" {
                *count
            } else {
                *count.min(&300)
            };
            for mut row in named(entity, count) {
                row.basis_ref = Some(Basis::new("load_case", set));
                row.value = Some(seed + all.len() as f64 / 7.0);
                all.push(row);
            }
        }
    }
    all
}

fn blocks(path: &Path, solve: &str) -> Vec<(i64, i64)> {
    let file = Connection::open(path).unwrap();
    file.prepare(
        "SELECT p.first, p.block FROM piece p JOIN solve s ON s.layout = p.layout
         WHERE s.name = ?1 ORDER BY p.first",
    )
    .unwrap()
    .query_map([solve], |row| Ok((row.get(0)?, row.get(1)?)))
    .unwrap()
    .map(Result::unwrap)
    .collect()
}

fn page(held: &Held, offset: usize, limit: usize, filter: serde_json::Value) -> String {
    let query = json!({"filter":filter,"sort":null,"offset":offset,"limit":limit,"locate":null});
    json!(held.page(&serde_json::from_value(query).unwrap())).to_string()
}

fn same(project: &Project, solved: &Held, starts: &[(i64, i64)]) {
    let name = &solved.identity().solve;
    project.verify(name, &free()).unwrap();
    let need = swbpipe_project_store::Need::Search(1000);
    let stored = project.table(name).unwrap();
    stored
        .read(kinds(), 3, need, &free(), |held| {
            assert_eq!(held.len(), solved.len());
            for offset in (0..=solved.len()).step_by(1000) {
                let whole = |held| page(held, offset, 1000, json!({}));
                assert_eq!(whole(held), whole(solved), "{name} from {offset}");
            }
            for &(first, block) in &starts[1.min(starts.len())..] {
                let first = usize::try_from(first).unwrap();
                for (before, count) in [(1, 2), (3, 40), (0, 1), (1, 1)] {
                    let across = |held| page(held, first.saturating_sub(before), count, json!({}));
                    assert_eq!(across(held), across(solved), "{name} at block {block}");
                }
            }
            for entity in ["node:0", "node:40", "node:80", "node:119", "added", "none"] {
                let one = |held| page(held, 0, 1000, json!({"entities":[entity]}));
                assert_eq!(one(held), one(solved), "{name} {entity}");
            }
            for set in ["SUS:1", "Δ hot", "none"] {
                let basis = Basis::new("load_case", set);
                let array = |held: &Held| json!(held.view_array(&basis, DISPLACEMENT)).to_string();
                assert_eq!(array(held), array(solved), "{name} {set}");
            }
            Ok(())
        })
        .unwrap();
}

#[test]
fn rows_added_or_removed_anywhere_read_back_as_solved_and_store_few_new_blocks() {
    let folder = Folder::new();
    let path = folder.file("line.swbpipe");
    let model = Model::from_records(support::complete()).unwrap();
    let state = model.state_id();
    let project = Project::new().unwrap();
    let with = |place: usize, count: usize| {
        let mut records = line();
        records.insert(place, ("added".into(), count));
        records
    };
    let mut less = line();
    less.remove(60);
    let mut long = line();
    long[80].1 += 1;
    let variants = [
        ("base", line()),
        ("first", with(0, 1)),
        ("middle", with(60, 6)),
        ("last", with(120, 6)),
        ("within", with(81, 300)),
        ("less", less),
        ("longer", long),
        ("one", vec![("node:0".into(), 1)]),
    ];
    let mut solved = Vec::new();
    for (n, (name, records)) in variants.iter().enumerate() {
        let rows = results(records, n as f64);
        record(&project, &model, name, &rows);
        solved.push(table(name, &state, &rows, true));
        // Why: Half the solves find their blocks in the file and half in memory.
        if n == 3 {
            project.save(&path, &model, &free()).unwrap();
        }
    }
    for held in &solved {
        same(&project, held, &[]);
    }
    project.save(&path, &model, &free()).unwrap();
    let opened = Project::open(&path, &free()).unwrap().project;
    let base: BTreeSet<_> = blocks(&path, "base").iter().map(|b| b.1).collect();
    assert!(base.len() > 20);
    for (held, (name, _)) in solved.iter().zip(&variants) {
        let starts = blocks(&path, name);
        same(&opened, held, &starts);
        let own: BTreeSet<_> = starts.iter().map(|b| b.1).collect();
        let new = own.difference(&base).count();
        let shared = own.intersection(&base).count();
        if *name != "base" && *name != "one" {
            assert!((1..=4).contains(&new), "{name} stored {new} new blocks");
            assert!(shared > 20, "{name} shares {shared} blocks");
        }
    }
}

#[test]
fn a_solve_with_no_rows_reads_back_with_no_rows() {
    let folder = Folder::new();
    let path = folder.file("line.swbpipe");
    let model = Model::from_records(support::complete()).unwrap();
    let state = model.state_id();
    let project = Project::new().unwrap();
    project.record_state(&model, &free()).unwrap();
    let empty = table("none", &state, &[], false);
    let solve = NewSolve {
        state: &state,
        model: &model,
        table: &empty,
        context: "{}",
        mode: "sparse_interactive",
        solver: Solver::Person,
        build: "0.0.0",
        cases: vec![],
    };
    project.record_solve(solve, &free()).unwrap();
    record(&project, &model, "some", &rows(1.0));
    same(&project, &empty, &[]);
    project.save(&path, &model, &free()).unwrap();
    let opened = Project::open(&path, &free()).unwrap().project;
    assert!(opened.table("none").unwrap().is_empty());
    same(&opened, &empty, &[]);
    same(&opened, &table("some", &state, &rows(1.0), true), &[]);
}

// Why: The rules go back as they were, so only the damage itself can be noticed.
fn damage(path: &Path, act: &str) {
    let file = Connection::open(path).unwrap();
    file.pragma_update(None, "foreign_keys", false).unwrap();
    let rules: Vec<(String, String)> = file
        .prepare("SELECT name, sql FROM sqlite_schema WHERE type = 'trigger'")
        .unwrap()
        .query_map([], |row| Ok((row.get(0)?, row.get(1)?)))
        .unwrap()
        .map(Result::unwrap)
        .collect();
    for (name, _) in &rules {
        file.execute_batch(&format!("DROP TRIGGER {name}")).unwrap();
    }
    assert!(file.execute(act, []).unwrap() > 0, "{act}");
    for (_, sql) in &rules {
        file.execute_batch(sql).unwrap();
    }
}

fn answers(path: &Path) -> Result<Vec<String>, String> {
    let opened = Project::open(path, &free()).map_err(|error| error.to_string())?;
    let stored = opened
        .project
        .table("run")
        .map_err(|error| error.to_string())?;
    let need = swbpipe_project_store::Need::Search(1000);
    let read = |see: &dyn Fn(&Held) -> Result<String, String>| {
        stored
            .read(kinds(), 3, need.clone(), &free(), |held| see(held))
            .map_err(|error| error.to_string())
    };
    let pages = read(&|held| {
        let mut all = String::new();
        for offset in (0..held.len()).step_by(1000) {
            let query = json!({"filter":{},"sort":null,"offset":offset,"limit":1000,"locate":null});
            all += &json!(held.page(&serde_json::from_value(query).unwrap())?).to_string();
        }
        Ok(all)
    })?;
    let array = read(&|held| {
        let array = held.view_array(&Basis::new("load_case", "SUS:1"), DISPLACEMENT)?;
        Ok(json!(array).to_string())
    })?;
    Ok(vec![pages, array])
}

#[test]
fn a_missing_or_broken_block_is_refused_by_name_and_never_shows_fewer_rows() {
    let folder = Folder::new();
    let path = folder.file("line.swbpipe");
    let model = Model::from_records(support::complete()).unwrap();
    let project = Project::new().unwrap();
    let mut all = results(&line()[..60], 1.0);
    all.extend(rows(3.0));
    record(&project, &model, "run", &all);
    project.save(&path, &model, &free()).unwrap();
    let sound = answers(&path).unwrap();
    let count: usize = blocks(&path, "run").len();
    assert!(count > 6);
    let mut acts = Vec::new();
    for which in ["min", "max"] {
        for (name, key) in [("piece", "first"), ("block", "id"), ("slot", "block")] {
            acts.push(format!(
                "DELETE FROM {name} WHERE {key} = (SELECT {which}({key}) FROM {name})"
            ));
        }
        acts.push(format!(
            "DELETE FROM slot WHERE block = 3 AND place = (SELECT {which}(place) FROM slot WHERE block = 3)"
        ));
        acts.push(format!(
            "DELETE FROM label WHERE id = (SELECT {which}(id) FROM label)"
        ));
    }
    acts.extend(
        [
            "DELETE FROM piece WHERE block = 4",
            "DELETE FROM block WHERE id = 4",
            "DELETE FROM slot WHERE block = 4 AND place = 2",
            "DELETE FROM part WHERE number = 2",
            "DELETE FROM shape WHERE id = 1",
            "DELETE FROM label WHERE text = 'SUS:1'",
            "UPDATE block SET rows = rows - 1 WHERE id = 4",
            "UPDATE block SET rows = rows + 1 WHERE id = (SELECT max(id) FROM block)",
            "UPDATE slot SET place = place + 9000 WHERE block = 4 AND place = 2",
            "UPDATE slot SET block = 5, place = place + 9000 WHERE block = 4 AND place = 2",
            "UPDATE piece SET first = first + 1 WHERE block = 4",
            "UPDATE piece SET block = 9000 WHERE block = 4",
            "UPDATE slot SET head = 900000 WHERE block = 4 AND place = 2",
            "UPDATE slot SET parts = parts + 1 WHERE block = 4 AND place = 2",
            "DELETE FROM result WHERE ordinal = 5",
        ]
        .map(String::from),
    );
    let broken = folder.file("broken.swbpipe");
    for act in &acts {
        fs::copy(&path, &broken).unwrap();
        damage(&broken, act);
        let refusal = match answers(&broken) {
            Err(refusal) => refusal,
            Ok(read) => panic!(
                "{act} was read, {}",
                if read == sound { "whole" } else { "changed" }
            ),
        };
        assert!(refusal.contains("damaged"), "{act} gave {refusal}");
        assert!(
            refusal.contains("run") || refusal.contains("records"),
            "{act} gave {refusal}"
        );
    }
    // Why: Names altered without a loss are found by the digests, as altered numbers are.
    for act in [
        "UPDATE label SET text = text || 'x' WHERE text = 'node:7'",
        "UPDATE slot SET shape = shape + 1 WHERE block = 4 AND place = 2",
        "UPDATE block SET digest = 'x' WHERE id = 4",
        "UPDATE result SET value = value + 1.0 WHERE ordinal = 5",
    ] {
        fs::copy(&path, &broken).unwrap();
        damage(&broken, act);
        let opened = Project::open(&broken, &free()).unwrap().project;
        let refusal = opened.verify("run", &free()).unwrap_err().to_string();
        assert!(refusal.contains("solve run"), "{act} gave {refusal}");
    }
}
