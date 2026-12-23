//! A solve belongs to the state whose model it solved, and neither can change afterwards.
pub mod support;
use rusqlite::{Connection, types::Value};
use std::path::Path;
use support::history::{CONTEXT, Folder, cases, changed, free, kinds, record, rows, table};
use swbpipe_model_records::model::{Datum, Draft, Model, definition::MODEL};
use swbpipe_project_store::{
    Annotation, Need, NewSolve, Project, ProjectError, SolveHead, Solver, StateHead,
};

fn history(project: &Project) -> Vec<StateHead> {
    project.history(&free()).unwrap()
}

fn solves(project: &Project) -> Vec<SolveHead> {
    history(project)
        .into_iter()
        .flat_map(|state| state.solves)
        .collect()
}

fn offer(project: &Project, state: &str, model: &Model, name: &str) -> Result<(), ProjectError> {
    let table = table(name, &model.state_id(), &rows(1.0), true);
    let solve = NewSolve {
        state,
        model,
        table: &table,
        context: CONTEXT,
        mode: "sparse_interactive",
        solver: Solver::Assistant,
        build: "0.0.0",
        cases: cases(),
    };
    project.record_solve(solve, &free())
}

fn raw(path: &Path, table: &str) -> Vec<Vec<Value>> {
    let file = Connection::open(path).unwrap();
    let mut statement = file
        .prepare(&format!("SELECT * FROM {table} ORDER BY 1, 2"))
        .unwrap();
    let columns = statement.column_count();
    statement
        .query_map([], |row| (0..columns).map(|i| row.get(i)).collect())
        .unwrap()
        .map(Result::unwrap)
        .collect()
}

#[test]
fn each_solve_names_the_state_it_solved_after_later_edits_and_reopening() {
    let folder = Folder::new();
    let first = Model::from_records(support::complete()).unwrap();
    let project = Project::new().unwrap();
    record(&project, &first, "a", &rows(1.0));
    let path = folder.file("line.swbpipe");
    project.save(&path, &first, &free()).unwrap();
    let second = changed(&first, 2.5);
    record(&project, &second, "b", &rows(2.0));
    record(&project, &second, "c", &rows(3.0));
    let third = changed(&first, 3.5);
    project.save(&path, &third, &free()).unwrap();
    let opened = Project::open(&path, &free()).unwrap();
    assert_eq!(opened.model.stored(), third.stored());
    let list = history(&opened.project);
    let named: Vec<_> = list
        .iter()
        .map(|state| {
            let solves: Vec<_> = state.solves.iter().map(|s| s.solve.as_str()).collect();
            (state.state.clone(), solves)
        })
        .collect();
    assert_eq!(
        named,
        [
            (first.state_id(), vec!["a"]),
            (second.state_id(), vec!["b", "c"]),
            (third.state_id(), vec![]),
        ]
    );
    for (state, model) in list.iter().zip([&first, &second, &third]) {
        assert!(state.saved);
        let kept = opened.project.model(&state.state, &free()).unwrap();
        assert_eq!(kept.stored(), model.stored());
        assert_eq!(kept.records(), model.records());
    }
    let solve = &list[1].solves[0];
    assert_eq!(
        (solve.revision, solve.rows),
        (3, rows(1.0).len() as u64 + 1)
    );
    assert_eq!(solve.cases, cases());
    assert_eq!(opened.project.context("b", &free()).unwrap(), CONTEXT);
    let stored = opened.project.table("b").unwrap();
    let messages = stored.read(kinds(), 0, Need::Messages, &free(), |held| {
        Ok(held.context()?.into_owned())
    });
    assert_eq!(messages.unwrap(), CONTEXT);
}

fn vary(value: &Datum) -> Vec<Datum> {
    match value {
        Datum::Quantity(q) => [0.5, 1.5, 0.25]
            .into_iter()
            .map(|factor| {
                let mut q = q.clone();
                q.value = if q.value == 0. {
                    factor
                } else {
                    q.value * factor
                };
                Datum::Quantity(q)
            })
            .collect(),
        Datum::Text(text) => vec![Datum::Text(format!("{text} revised"))],
        Datum::Flag(flag) => vec![Datum::Flag(!flag)],
        Datum::List(items) => vec![Datum::List(items.iter().skip(1).cloned().collect())],
    }
}

fn one_field_changed(original: &Draft, kind: &str) -> Option<(String, Model)> {
    let count = original.records.len() + 1;
    for index in 0..count {
        let row = |draft: &Draft| {
            if index == 0 {
                draft.project.clone()
            } else {
                draft.records[index - 1].clone()
            }
        };
        let source = row(original);
        if source.kind != kind {
            continue;
        }
        for (name, field) in &source.fields {
            let Some(entry) = &field.entered else {
                continue;
            };
            for value in vary(&entry.value) {
                let mut draft = original.clone();
                let target = if index == 0 {
                    &mut draft.project
                } else {
                    &mut draft.records[index - 1]
                };
                let entered = target.fields.get_mut(name).unwrap().entered.as_mut();
                entered.unwrap().value = value;
                if let Ok(model) = Model::from_records(draft) {
                    return Some((name.clone(), model));
                }
            }
        }
    }
    None
}

#[test]
fn a_solve_of_a_model_that_differs_in_one_field_of_any_kind_is_refused() {
    let original = support::complete();
    let model = Model::from_records(original.clone()).unwrap();
    let project = Project::new().unwrap();
    record(&project, &model, "kept", &rows(1.0));
    let state = model.state_id();
    let before = history(&project);
    let mut varied = 0;
    for kind in MODEL.records.keys() {
        let (field, other) = one_field_changed(&original, kind)
            .unwrap_or_else(|| panic!("No allowed change to a {kind}"));
        assert_ne!(other.state_id(), state, "{kind}.{field}");
        match offer(&project, &state, &other, "stray") {
            Err(ProjectError::Mismatch {
                solved,
                state: named,
            }) => {
                assert_eq!((solved, named), (other.state_id(), state.clone()));
            }
            answer => panic!("{kind}.{field} gave {answer:?}"),
        }
        assert_eq!(history(&project), before, "{kind}.{field}");
        varied += 1;
    }
    assert_eq!(varied, MODEL.records.len());
    // Why: The same offer with the state's own model shows the refusals had only that cause.
    offer(&project, &state, &model, "stray").unwrap();
    assert_eq!(solves(&project).len(), 2);
}

#[test]
fn a_solve_needs_a_known_state_and_a_table_of_the_model_it_names() {
    let model = Model::from_records(support::complete()).unwrap();
    let project = Project::new().unwrap();
    let state = model.state_id();
    let refusal = offer(&project, &state, &model, "early").unwrap_err();
    assert!(matches!(refusal, ProjectError::Refused(_)));
    project.record_state(&model, &free()).unwrap();
    let other = changed(&model, 6.0);
    let table = table("mixed", &other.state_id(), &rows(1.0), false);
    let mixed = NewSolve {
        state: &state,
        model: &model,
        table: &table,
        context: CONTEXT,
        mode: "sparse_interactive",
        solver: Solver::Person,
        build: "0.0.0",
        cases: vec![],
    };
    assert!(matches!(
        project.record_solve(mixed, &free()),
        Err(ProjectError::Mismatch { .. })
    ));
    assert!(solves(&project).is_empty());
}

#[test]
fn labels_change_and_records_do_not_through_the_store_or_sqlite() {
    let folder = Folder::new();
    let path = folder.file("line.swbpipe");
    let model = Model::from_records(support::complete()).unwrap();
    let project = Project::new().unwrap();
    record(&project, &model, "a", &rows(1.0));
    project.save(&path, &model, &free()).unwrap();
    let tables = [
        "state", "save", "label", "shape", "layout", "block", "piece", "slot", "part", "solve",
        "result", "span",
    ];
    let before = tables.map(|table| raw(&path, table));
    assert!(before.iter().all(|rows| !rows.is_empty()));

    assert!(matches!(
        offer(&project, &model.state_id(), &model, "a"),
        Err(ProjectError::Fixed(_))
    ));
    let label = |name: &str| Annotation {
        name: name.into(),
        tags: vec!["issued".into(), "Δ".into()],
        notes: "As sent on Monday".into(),
    };
    project
        .label_state(&model.state_id(), &label("Rev 0"), &free())
        .unwrap();
    project
        .label_solve("a", &label("First run"), &free())
        .unwrap();
    assert!(project.label_solve("b", &label("x"), &free()).is_err());
    assert!(project.label_state("none", &label("x"), &free()).is_err());
    let list = history(&project);
    assert_eq!(list[0].label, label("Rev 0"));
    assert_eq!(list[0].solves[0].label, label("First run"));

    let next = changed(&model, 8.0);
    record(&project, &next, "b", &rows(5.0));
    project.save(&path, &next, &free()).unwrap();
    project
        .label_solve("a", &label("Superseded"), &free())
        .unwrap();
    project.save(&path, &next, &free()).unwrap();
    for (table, before) in tables.iter().zip(&before) {
        let after = raw(&path, table);
        for row in before {
            assert!(after.contains(row), "{table} changed {row:?}");
        }
    }
    let opened = Project::open(&path, &free()).unwrap().project;
    assert_eq!(history(&opened)[0].solves[0].label, label("Superseded"));
    assert_eq!(history(&opened)[0].label, label("Rev 0"));

    let file = Connection::open(&path).unwrap();
    for table in tables.iter().chain(&["entry", "imported"]) {
        for act in [
            format!("UPDATE {table} SET rowid = rowid"),
            format!("DELETE FROM {table}"),
            format!("INSERT OR REPLACE INTO {table} SELECT * FROM {table} LIMIT 1"),
        ] {
            let act = if act.contains("rowid") {
                let column: String = file
                    .query_row(
                        &format!("SELECT name FROM pragma_table_info('{table}')"),
                        [],
                        |r| r.get(0),
                    )
                    .unwrap();
                format!("UPDATE {table} SET {column} = {column}")
            } else {
                act
            };
            let empty = raw(&path, table).is_empty();
            let answer = file.execute(&act, []);
            match answer {
                Ok(0) if empty => {}
                Err(error) => assert!(error.to_string().contains("PROJECT-HISTORY-FIXED")),
                other => panic!("{act} gave {other:?}"),
            }
        }
    }
}

#[test]
fn returning_to_an_earlier_model_records_each_save_and_no_second_copy() {
    let folder = Folder::new();
    let path = folder.file("line.swbpipe");
    let first = Model::from_records(support::complete()).unwrap();
    let second = changed(&first, 2.5);
    let solved = changed(&first, 3.5);
    let project = Project::new().unwrap();
    project.save(&path, &first, &free()).unwrap();
    record(&project, &solved, "aside", &rows(1.0));
    project.save(&path, &second, &free()).unwrap();
    project.save(&path, &first, &free()).unwrap();
    let opened = Project::open(&path, &free()).unwrap();
    assert_eq!(opened.model.stored(), first.stored());
    let saves: Vec<_> = history(&opened.project)
        .into_iter()
        .map(|state| (state.state, state.saves.len()))
        .collect();
    assert_eq!(
        saves,
        [
            (first.state_id(), 2),
            (solved.state_id(), 0),
            (second.state_id(), 1)
        ]
    );
    let order: Vec<_> = raw(&path, "save")
        .iter()
        .map(|row| row[1].clone())
        .collect();
    assert_eq!(order, [1, 3, 1].map(Value::Integer));
}

#[test]
fn a_model_is_stored_once_however_many_solves_name_it() {
    let folder = Folder::new();
    let path = folder.file("line.swbpipe");
    let model = Model::from_records(support::complete()).unwrap();
    let project = Project::new().unwrap();
    for name in ["a", "b", "c"] {
        record(&project, &model, name, &rows(1.0));
    }
    project.save(&path, &model, &free()).unwrap();
    project.save(&path, &model, &free()).unwrap();
    assert_eq!(raw(&path, "state").len(), 1);
    assert_eq!(raw(&path, "solve").len(), 3);
    assert_eq!(raw(&path, "layout").len(), 1);
    assert_eq!(
        kinds().declarations().len() * 3,
        raw(&path, "slot").len() - 1
    );
}
