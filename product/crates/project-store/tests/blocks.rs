//! Solves that share blocks of row names read back as if each had been stored alone.
pub mod support;
use rusqlite::Connection;
use serde_json::json;
use std::{
    collections::BTreeSet,
    fs,
    path::Path,
    sync::atomic::{AtomicUsize, Ordering},
};
use support::history::{
    Folder, damage, every_row, free, groups, kinds, record, rows, table, telling,
};
use swbpipe_model_records::model::Model;
use swbpipe_project_store::{Lease, Memory, NewSolve, Project, Solver};
use swbpipe_results::reader::{Basis, ComponentBody, Held, Row};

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
    let need = groups(&[
        ("load_case", "SUS:1"),
        ("load_case", "Δ hot"),
        ("load_case", "none"),
        ("combination", "SUS:1"),
    ]);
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
            assert!(held.quantities().unwrap_err().contains("did not ask"));
            for quantity in solved.quantities().unwrap() {
                let view = |held: &Held| match &quantity.basis {
                    Some(basis) => json!(held.view_array(basis, quantity.kind)),
                    None => json!(held.model_view_array(quantity.kind)),
                };
                let entries = view(held)["Ok"]["entries"].as_array().unwrap().len();
                assert_eq!(entries, quantity.count, "{name} {}", quantity.kind);
                assert_eq!(view(held).to_string(), view(solved).to_string(), "{name}");
            }
            Ok(())
        })
        .unwrap();
    let need = swbpipe_project_store::Need::Quantities;
    let counted = |held: &Held| Ok(json!(held.quantities()).to_string());
    let read = stored.read(kinds(), 3, need, &free(), |held| counted(held));
    assert_eq!(read.unwrap(), counted(solved).unwrap(), "{name}");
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
    let path = support::history::save_next(&project, &path, "all.swbpipe", &model);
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

fn answers(path: &Path) -> Result<Vec<String>, String> {
    let opened = Project::open(path, &free()).map_err(|error| error.to_string())?;
    let stored = opened
        .project
        .table("run")
        .map_err(|error| error.to_string())?;
    let need = groups(&[("load_case", "SUS:1")]);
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
            "UPDATE slot SET basis = 999999 WHERE basis IS NULL",
            "UPDATE slot SET basis = 999999 WHERE block = 1 AND place = 0",
            "UPDATE slot SET shape = 999999 WHERE block = 1 AND place = 0",
            "UPDATE slot SET entity = -1 WHERE block = 1 AND place = 0",
            "UPDATE slot SET place = -1 WHERE block = 4 AND place = 0",
            "UPDATE slot SET shape = 0, basis = NULL WHERE block = 1 AND place = 0",
            "DELETE FROM shape WHERE id = (SELECT max(id) FROM shape)",
            "UPDATE part SET scale = scale + 0.5 WHERE scale IS NOT NULL",
            "UPDATE result SET ordinal = -1 WHERE ordinal = 0",
            "INSERT INTO result SELECT solve, max(ordinal) + 1, 1.5 FROM result",
            "UPDATE solve SET context = X'00'",
            "UPDATE solve SET bytes = bytes + 1",
            "UPDATE layout SET longest = 1",
            "UPDATE layout SET keys = 1",
            "UPDATE layout SET rows = rows - 1",
            "UPDATE label SET hash = hash + 1 WHERE text = 'node:7'",
            "UPDATE span SET place = 1 - place + 9",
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
        assert!(refusal.contains("Solve run"), "{act} gave {refusal}");
    }
    fs::copy(&path, &broken).unwrap();
    let file = Connection::open(&broken).unwrap();
    file.execute_batch(
        "DROP TRIGGER result_UPDATE; DROP TRIGGER part_UPDATE; DROP TRIGGER span_UPDATE",
    )
    .unwrap();
    for column in ["result SET value", "part SET scale", "span SET first"] {
        for number in ["1e999", "-1e999", "1"] {
            let refusal = file.execute(&format!("UPDATE {column} = {number}"), []);
            assert!(refusal.is_err(), "{column} took {number}");
        }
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
        assert!(refusal.contains("Solve run"), "{act} gave {refusal}");
    }
}

fn told(project: &Project, model: &Model, name: &str, rows: &[Row], context: &str, build: &str) {
    let state = project.record_state(model, &free()).unwrap();
    let solve = NewSolve {
        state: &state,
        model,
        table: &telling(context, name, &state, rows, true),
        mode: "sparse_interactive",
        solver: Solver::Person,
        build,
        cases: vec![],
    };
    project.record_solve(solve, &free()).unwrap();
}

fn one(path: &Path, sql: &str) -> i64 {
    let file = Connection::open(path).unwrap();
    file.query_row(sql, [], |row| row.get(0)).unwrap()
}

// Why: Every name and number stays in the file, so only what joins them can be wrong.
#[test]
fn a_solve_whose_sound_parts_are_joined_differently_is_refused_by_name() {
    let folder = Folder::new();
    let path = folder.file("line.swbpipe");
    let model = Model::from_records(support::complete()).unwrap();
    let other = support::history::changed(&model, 9.0);
    let project = Project::new().unwrap();
    let mut first = results(&line()[..60], 1.0);
    first.extend(rows(3.0));
    let mut second = first.clone();
    second[7].entity_ref = "node:elsewhere".into();
    second
        .iter_mut()
        .for_each(|row| row.value = row.value.map(|v| v * 0.5));
    told(&project, &model, "run", &first, r#"{"status":"one"}"#, "1");
    told(
        &project,
        &other,
        "next",
        &second,
        r#"{"status":"two"}"#,
        "2",
    );
    project.save(&path, &model, &free()).unwrap();
    for name in ["run", "next"] {
        let opened = Project::open(&path, &free()).unwrap().project;
        opened.verify(name, &free()).unwrap();
    }

    // Why: Two blocks of one size leave the structure of the table whole when they change places.
    let pair = "SELECT %s(a.first) FROM piece a JOIN block x ON x.id = a.block
        WHERE a.layout = 1 AND x.rows = (SELECT y.rows FROM piece b JOIN block y ON y.id = b.block
        WHERE b.layout = 1 GROUP BY y.rows HAVING count(DISTINCT b.block) > 1 LIMIT 1)";
    let [low, high] = ["min", "max"].map(|end| one(&path, &pair.replace("%s", end)));
    assert!(low < high);
    let swap = |table: &str, columns: &[&str], key: &str, a: i64, b: i64| {
        let set: Vec<_> = columns
            .iter()
            .map(|c| {
                format!(
                    "{c} = (SELECT t.{c} FROM temp.kept t WHERE t.{key} = {a} + {b} - {table}.{key})"
                )
            })
            .collect();
        format!(
            "CREATE TEMP TABLE kept AS SELECT * FROM {table} WHERE {key} IN ({a}, {b});
             UPDATE {table} SET {} WHERE {key} IN ({a}, {b}); DROP TABLE temp.kept;",
            set.join(", ")
        )
    };
    let named = ["head", "tail", "entity", "basis", "shape", "parts"];
    let rows_of_a_block = |columns: &[&str]| {
        let act = swap("slot", columns, "place", 1, 2);
        act.replace("WHERE place", "WHERE block = 4 AND place")
    };
    let repeat = "UPDATE slot SET (head, tail, entity, basis, shape, parts) =
        (SELECT head, tail, entity, basis, shape, parts FROM slot WHERE block = 4 AND place = 1)
        WHERE block = 4 AND place = 2";
    let label = |text: &str| {
        one(
            &path,
            &format!("SELECT id FROM label WHERE text = '{text}'"),
        )
    };
    let (a, b) = (label("node:3"), label("node:5"));
    let alone = [
        ("two rows change names", rows_of_a_block(&named)),
        ("two rows change records", rows_of_a_block(&["tail"])),
        ("two rows change kinds", rows_of_a_block(&["shape"])),
        ("two blocks change places", {
            let act = swap("piece", &["block"], "first", low, high);
            act.replace("WHERE first IN", "WHERE layout = 1 AND first IN")
        }),
        ("one row repeats and another is lost", repeat.into()),
        ("two numbers change rows", {
            let act = swap("result", &["value"], "ordinal", 30, 31);
            act.replace("WHERE ordinal IN", "WHERE solve = 1 AND ordinal IN")
        }),
        (
            "it takes the other's row names",
            "UPDATE solve SET layout = 2 WHERE id = 1".into(),
        ),
        (
            "it takes the other's state",
            "UPDATE solve SET state = 2 WHERE id = 1".into(),
        ),
    ];
    let both = [
        ("messages", swap("solve", &["bytes", "context"], "id", 1, 2)),
        ("row names", swap("solve", &["layout"], "id", 1, 2)),
        ("states", swap("solve", &["state"], "id", 1, 2)),
        ("outcomes", swap("solve", &["head"], "id", 1, 2)),
        ("digests", swap("solve", &["digest"], "id", 1, 2)),
        (
            "numbers",
            "UPDATE result SET solve = solve + 10; UPDATE result SET solve = 13 - solve".into(),
        ),
        (
            "member fields",
            "UPDATE span SET first = first + (solve = 1) * 0.5".into(),
        ),
        ("texts", swap("label", &["text"], "id", a, b)),
        ("texts and numbers", swap("label", &["hash", "text"], "id", a, b)),
        ("layouts", swap("layout", &["digest"], "id", 1, 2).replace("UPDATE layout SET digest",
            "UPDATE layout SET digest = digest || 'x' WHERE id IN (1, 2); UPDATE layout SET digest")),
    ];
    let broken = folder.file("broken.swbpipe");
    let refuses = |what: &str, act: &str, name: &str| {
        fs::copy(&path, &broken).unwrap();
        damage(&broken, act);
        let answer = Project::open(&broken, &free()).map(|opened| {
            opened
                .project
                .verify(name, &free())
                .map_err(|e| e.to_string())
        });
        let refusal = answer.unwrap().expect_err(what);
        assert!(refusal.contains(name), "{what} gave {refusal}");
    };
    for (what, act) in &alone {
        refuses(what, act, "run");
    }
    for (what, act) in &both {
        let names: &[&str] = if *what == "member fields" {
            &["run"]
        } else {
            &["run", "next"]
        };
        for name in names {
            refuses(what, act, name);
        }
    }
}

#[test]
fn a_solve_is_refused_when_its_states_model_is_another_ones() {
    let folder = Folder::new();
    let path = folder.file("line.swbpipe");
    let model = Model::from_records(support::complete()).unwrap();
    let project = Project::new().unwrap();
    record(&project, &model, "run", &rows(1.0));
    record(
        &project,
        &support::history::changed(&model, 9.0),
        "next",
        &rows(2.0),
    );
    project.save(&path, &model, &free()).unwrap();
    for act in [
        "UPDATE state SET (bytes, weight, model) =
            (SELECT bytes, weight, model FROM state WHERE id = 2) WHERE id = 1",
        "UPDATE state SET hash = CASE id WHEN 1 THEN 'x' ELSE hash END",
        "UPDATE state SET weight = weight - 1 WHERE id = 1",
    ] {
        let broken = folder.file("broken.swbpipe");
        fs::copy(&path, &broken).unwrap();
        damage(&broken, act);
        // Why: The open model is this state too, so its own check may refuse the file first.
        let refusal = match Project::open(&broken, &free()) {
            Err(refusal) => refusal.to_string(),
            Ok(opened) => {
                let refusal = opened
                    .project
                    .verify("run", &free())
                    .unwrap_err()
                    .to_string();
                assert!(refusal.contains("Solve run"), "{act} gave {refusal}");
                refusal
            }
        };
        assert!(refusal.contains("damaged"), "{act} gave {refusal}");
        let opened = Project::open(&path, &free()).unwrap().project;
        opened.verify("run", &free()).unwrap();
    }
    let path = support::history::save_next(
        &project,
        &path,
        "next.swbpipe",
        &support::history::changed(&model, 9.0),
    );
    damage(
        &path,
        "UPDATE state SET (bytes, weight, model) =
            (SELECT bytes, weight, model FROM state WHERE id = 2) WHERE id = 1",
    );
    let opened = Project::open(&path, &free()).unwrap().project;
    let refusal = opened.verify("run", &free()).unwrap_err().to_string();
    assert!(refusal.contains("Solve run"), "{refusal}");
    opened.verify("next", &free()).unwrap();
}

#[test]
fn a_name_damaged_in_the_file_never_becomes_the_name_of_a_new_solve() {
    let folder = Folder::new();
    let path = folder.file("line.swbpipe");
    let model = Model::from_records(support::complete()).unwrap();
    let project = Project::new().unwrap();
    let given = results(&line()[..60], 1.0);
    record(&project, &model, "run", &given);
    project.save(&path, &model, &free()).unwrap();
    let broken = folder.file("broken.swbpipe");
    let mut wider = given.clone();
    wider.extend(named("added", 3));
    for act in [
        "UPDATE label SET text = 'wrong node' WHERE text = 'node:0'",
        "UPDATE slot SET entity = entity + 1 WHERE block = 1 AND place = 0",
        "UPDATE shape SET unit = 'ft' WHERE id = 1",
        "UPDATE block SET rows = rows + 1 WHERE id = 1",
        "UPDATE block SET rows = rows - 1 WHERE id = 1",
        "UPDATE block SET rows = -1 WHERE id = 1",
    ] {
        for rows in [&given, &wider] {
            fs::copy(&path, &broken).unwrap();
            damage(&broken, act);
            let opened = Project::open(&broken, &free()).unwrap().project;
            let state = opened.record_state(&model, &free()).unwrap();
            let solve = NewSolve {
                state: &state,
                model: &model,
                table: &table("fresh", &state, rows, true),
                mode: "sparse_interactive",
                solver: Solver::Person,
                build: "0.0.0",
                cases: vec![],
            };
            let refusal = opened.record_solve(solve, &free()).expect_err(act);
            assert!(refusal.to_string().contains("damaged"), "{refusal}");
            assert!(opened.table("fresh").is_err());
        }
    }
    // Why: A name added after opening is numbered past every name the file had.
    let opened = Project::open(&path, &free()).unwrap().project;
    record(&opened, &model, "fresh", &wider);
    let read = every_row(&opened.table("fresh").unwrap());
    assert_eq!(read[..wider.len()], wider[..]);
    opened.verify("run", &free()).unwrap();
}

struct Asked(AtomicUsize);

impl Memory for Asked {
    fn reserve(&self, what: &str, bytes: u64) -> Result<Box<dyn Lease>, String> {
        if what == "checking a solve" {
            self.0.fetch_add(1, Ordering::SeqCst);
        }
        free().reserve(what, bytes)
    }
}

// Why: A check that has to ask again was given too low a count of the solve's names.
#[test]
fn a_check_asks_once_for_all_the_names_a_sound_solve_can_have() {
    let folder = Folder::new();
    let path = folder.file("line.swbpipe");
    let model = Model::from_records(support::complete()).unwrap();
    let project = Project::new().unwrap();
    let mut row = rows(1.0)[12].clone();
    row.id = "head:x:y".into();
    row.entity_ref = "entity".into();
    row.basis_ref = Some(Basis::new("load_case", "case"));
    let body = |component: &str, role: &str| {
        Some(ComponentBody {
            component_ref: component.into(),
            section_role: role.into(),
            stiffness_scale: 1.0,
        })
    };
    let kinds_of_row = [
        (vec![], None),
        (vec![], body("", "")),
        (vec![], body("part", "role")),
        (vec![String::new()], None),
        (vec!["one".into(), "two".into()], body("part", "role")),
    ];
    for (n, (sources, body)) in kinds_of_row.into_iter().enumerate() {
        row.source_result_refs = sources;
        row.component_body = body;
        let state = project.record_state(&model, &free()).unwrap();
        for name in [format!("{n}"), format!("{n} again")] {
            let solve = NewSolve {
                state: &state,
                model: &model,
                table: &table(&name, &state, std::slice::from_ref(&row), false),
                mode: "sparse_interactive",
                solver: Solver::Person,
                build: "0.0.0",
                cases: vec![],
            };
            project.record_solve(solve, &free()).unwrap();
            project.verify(&name, &free()).unwrap();
        }
    }
    project.save(&path, &model, &free()).unwrap();
    let opened = Project::open(&path, &free()).unwrap().project;
    for n in 0..5 {
        let asked = Asked(AtomicUsize::new(0));
        opened.verify(&format!("{n}"), &asked).unwrap();
        assert_eq!(asked.0.load(Ordering::SeqCst), 1, "solve {n}");
    }
}

#[test]
fn a_solve_altered_between_two_openings_gives_no_page_and_names_itself() {
    let folder = Folder::new();
    let path = folder.file("line.swbpipe");
    let model = Model::from_records(support::complete()).unwrap();
    let project = Project::new().unwrap();
    record(&project, &model, "run", &rows(1.0));
    record(&project, &model, "other", &rows(2.0));
    project.save(&path, &model, &free()).unwrap();
    assert!(!every_row(&project.table("run").unwrap()).is_empty());
    drop(project);
    damage(
        &path,
        "UPDATE result SET value = value * 1.0000001 WHERE solve = 1 AND ordinal = 150",
    );
    let opened = Project::open(&path, &free()).unwrap().project;
    let stored = opened.table("run").unwrap();
    for need in [
        swbpipe_project_store::Need::Rows(1),
        swbpipe_project_store::Need::Search(1000),
        swbpipe_project_store::Need::Messages,
        swbpipe_project_store::Need::Warnings,
        swbpipe_project_store::Need::Group {
            basis: Some(Basis::new("load_case", "SUS:1")),
            kind: DISPLACEMENT.into(),
        },
    ] {
        let mut asked = false;
        let refusal = stored.read(kinds(), 0, need, &free(), |_| {
            asked = true;
            Ok(())
        });
        let refusal = refusal.unwrap_err().to_string();
        assert_eq!(refusal.matches("Solve run").count(), 1, "{refusal}");
        assert!(!asked, "an altered solve was lent");
    }
    assert!(stored.spans(0, &free()).is_err());
    assert!(opened.context("run", &free()).is_err());
    assert!(!every_row(&opened.table("other").unwrap()).is_empty());
}
