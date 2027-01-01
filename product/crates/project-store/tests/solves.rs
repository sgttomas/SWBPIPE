//! A solve belongs to the state whose model it solved, and neither can change afterwards.
pub mod support;
use rusqlite::{Connection, types::Value};
use std::path::Path;
use support::history::{
    CONTEXT, Folder, cases, changed, damage, every_row, free, groups, kinds, record, rows, table,
    telling,
};
use support::{
    exchange::filled,
    runs::{evaluations, run},
};
use swbpipe_model_records::model::{Datum, Draft, Model, definition::MODEL};
use swbpipe_project_store::{
    Annotation, Need, NewSolve, Project, ProjectError, SolveHead, Solver, StateHead,
};
use swbpipe_results::reader::{Basis, Builder, Frame, Held, Identity};

#[test]
fn case_outcomes_accept_only_the_fields_of_their_kind_in_any_order() {
    use swbpipe_project_store::CaseEnd;
    let read = |text: &str| serde_json::from_str::<CaseEnd>(text);
    for (text, expected) in [
        (r#"{"end":"solved"}"#, CaseEnd::Solved {}),
        (
            r#"{"warnings":["Δ",""],"end":"solved_with_warning"}"#,
            CaseEnd::SolvedWithWarning {
                warnings: vec!["Δ".into(), String::new()],
            },
        ),
        (
            r#"{"places":["node:4"],"reason":"free","end":"not_solved"}"#,
            CaseEnd::NotSolved {
                reason: "free".into(),
                places: vec!["node:4".into()],
            },
        ),
    ] {
        assert_eq!(read(text).unwrap(), expected);
        let stored = serde_json::to_string(&expected).unwrap();
        assert_eq!(read(&stored).unwrap(), expected);
    }
    for bad in [
        r#"["solved"]"#,
        r#"{}"#,
        r#"{"end":"unknown"}"#,
        r#"{"end":"solved","end":"solved"}"#,
        r#"{"end":"solved","extra":false}"#,
        r#"{"end":"solved","warnings":[]}"#,
        r#"{"end":"solved_with_warning"}"#,
        r#"{"end":"solved_with_warning","warnings":null}"#,
        r#"{"warnings":[],"warnings":[],"end":"solved_with_warning"}"#,
        r#"{"end":"not_solved","reason":"free"}"#,
        r#"{"places":[1],"reason":"free","end":"not_solved"}"#,
        r#"{"places":[],"reason":"free","end":"not_solved","warnings":[]}"#,
    ] {
        assert!(read(bad).is_err(), "{bad}");
    }
}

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
    let path = support::history::save_next(&project, &path, "third.swbpipe", &third);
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
fn a_refused_solve_leaves_neither_its_state_nor_its_rows_in_the_next_save() {
    let folder = Folder::new();
    let path = folder.file("line.swbpipe");
    let model = Model::from_records(support::complete()).unwrap();
    let project = Project::new().unwrap();
    record(&project, &model, "kept", &[]);
    record(&project, &model, "damaged", &rows(1.0));
    project.save(&path, &model, &free()).unwrap();
    drop(project);

    // Why: The store discovers the damage only when writing a solve that reuses these names.
    damage(
        &path,
        "UPDATE label SET text = 'wrong node' WHERE text = 'node:0'",
    );
    let project = Project::open(&path, &free()).unwrap().project;
    let before = history(&project);
    let prior = every_row(&project.table("kept").unwrap());
    assert!(!prior.is_empty());
    let edited = changed(&model, 7.0);
    let state = edited.state_id();
    let offered = table("next", &state, &rows(2.0), true);
    let solve = NewSolve {
        state: &state,
        model: &edited,
        table: &offered,
        mode: "sparse_interactive",
        solver: Solver::Person,
        build: "trial",
        cases: cases(),
    };
    let pool = free();
    let refused = project.record_solved_state(solve, &pool);
    assert!(
        matches!(refused, Err(ProjectError::Damaged(_))),
        "{refused:?}"
    );
    assert_eq!(pool.now(), 0);
    assert_eq!(history(&project), before);
    assert!(project.model(&state, &free()).is_err());
    assert!(project.table("next").is_err());

    let copy = folder.file("copy.swbpipe");
    project.save(&copy, &model, &free()).unwrap();
    for table in ["state", "solve", "result", "span"] {
        assert_eq!(raw(&copy, table), raw(&path, table), "{table}");
    }
    let reopened = Project::open(&copy, &free()).unwrap();
    assert_eq!(reopened.model.stored(), model.stored());
    assert_eq!(every_row(&reopened.project.table("kept").unwrap()), prior);
}

#[test]
fn labels_change_and_records_do_not_through_the_store_or_sqlite() {
    let folder = Folder::new();
    let path = folder.file("line.swbpipe");
    let model = Model::from_records(support::complete()).unwrap();
    let project = Project::new().unwrap();
    record(&project, &model, "a", &rows(1.0));
    let all = evaluations();
    let state = model.state_id();
    let kept = project.record_run(&run(), || all.iter().cloned(), &state, "a", &free());
    assert!(kept.unwrap().new);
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
    let path = support::history::save_next(&project, &path, "next.swbpipe", &next);
    project
        .label_solve("a", &label("Superseded"), &free())
        .unwrap();
    let path = support::history::save_next(&project, &path, "labelled.swbpipe", &next);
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
    let runs = ["entry", "evaluation", "detail", "reason", "entered"];
    assert!(runs.iter().all(|table| !raw(&path, table).is_empty()));
    for table in tables.iter().chain(&runs).chain(&["imported"]) {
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
    let path = support::history::save_next(&project, &path, "second.swbpipe", &second);
    let path = support::history::save_next(&project, &path, "returned.swbpipe", &first);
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
    let path = support::history::save_next(&project, &path, "later.swbpipe", &model);
    assert_eq!(raw(&path, "state").len(), 1);
    assert_eq!(raw(&path, "solve").len(), 3);
    assert_eq!(raw(&path, "layout").len(), 1);
    assert_eq!(
        kinds().declarations().len() * 3,
        raw(&path, "slot").len() - 1
    );
}

#[test]
fn a_solve_is_recorded_with_the_messages_of_its_own_table() {
    let folder = Folder::new();
    let model = Model::from_records(support::complete()).unwrap();
    let project = Project::new().unwrap();
    let state = project.record_state(&model, &free()).unwrap();
    let offer = |table: &Held| {
        let solve = NewSolve {
            state: &state,
            model: &model,
            table,
            mode: "",
            solver: Solver::Person,
            build: "0.0.0",
            cases: vec![],
        };
        project.record_solve(solve, &free())
    };
    let warned = r#"{"status":{},"diagnostics":[{"code":"HOT_REVIEW"}]}"#;
    offer(&telling(warned, "warned", &state, &rows(1.0), true)).unwrap();
    let identity = Identity {
        solve: "silent".into(),
        state: state.clone(),
        revision: 3,
    };
    let empty = Frame::open(Builder::new(0).unwrap().finish().unwrap()).unwrap();
    let silent = Held::new(identity, empty, kinds()).unwrap();
    let refusal = offer(&silent).unwrap_err();
    assert!(matches!(refusal, ProjectError::Refused(_)), "{refusal}");
    assert_eq!(solves(&project).len(), 1);
    let path = folder.file("line.swbpipe");
    project.save(&path, &model, &free()).unwrap();
    let opened = Project::open(&path, &free()).unwrap().project;
    assert_eq!(opened.context("warned", &free()).unwrap(), warned);
}

#[test]
fn an_evaluation_reads_the_groups_it_named_and_no_other() {
    let model = Model::from_records(support::complete()).unwrap();
    let project = Project::new().unwrap();
    record(&project, &model, "one", &rows(1.0));
    let stored = project.table("one").unwrap();
    let all = every_row(&stored);
    let cases = [("load_case", "Δ hot"), ("combination", "SUS:1")];
    let need = groups(&cases);
    let shown = |need: &Need, basis: &Basis, kind: &str| {
        stored.read(kinds(), 0, need.clone(), &free(), |held| {
            let array = held.array(basis, kind)?;
            Ok(array
                .entries
                .iter()
                .map(|one| one.ordinal)
                .collect::<Vec<_>>())
        })
    };
    let first = kinds().declarations().next().unwrap().kind.clone();
    let mut found = 0;
    for (ty, id) in cases {
        let basis = Basis::new(ty, id);
        for kind in kinds().declarations() {
            let expected = all
                .iter()
                .enumerate()
                .filter(|(_, row)| row.kind == kind.kind && row.basis_ref.as_ref() == Some(&basis));
            let expected: Vec<_> = expected.map(|(at, _)| at).collect();
            found += expected.len();
            assert_eq!(shown(&need, &basis, &kind.kind).unwrap(), expected);
        }
    }
    assert!(found > 50);
    let messages = stored.read(kinds(), 0, need.clone(), &free(), |held| {
        held.context().map(|text| text.into_owned())
    });
    assert_eq!(messages.unwrap(), CONTEXT);
    let hot = Basis::new("load_case", "Δ hot");
    let one = |basis: Option<Basis>| Need::Group {
        basis,
        kind: first.clone(),
    };
    for (need, basis, kind) in [
        (need.clone(), Basis::new("load_case", "SUS:1"), &*first),
        (Need::Evaluation(vec![]), hot.clone(), &*first),
        (Need::Messages, hot.clone(), &*first),
        (Need::Search(1000), hot.clone(), &*first),
        (Need::Rows(1000), hot.clone(), &*first),
        (one(None), hot.clone(), &*first),
        (
            one(Some(hot.clone())),
            Basis::new("combination", "Δ hot"),
            &*first,
        ),
        (
            one(Some(hot.clone())),
            hot.clone(),
            "global_nodal_displacement_y",
        ),
    ] {
        let refusal = shown(&need, &basis, kind).unwrap_err().to_string();
        assert!(refusal.contains("did not ask"), "{need:?}: {refusal}");
    }
    // Why: A rule can name a quantity the solve does not have. That is no reason to refuse it.
    let absent = (Some(Basis::new("load_case", "absent")), first.clone());
    let named = (Some(hot.clone()), first.clone());
    let price = |groups: &[&(Option<Basis>, String)]| {
        let groups = groups.iter().map(|one| (*one).clone()).collect();
        stored.price(&Need::Evaluation(groups)).unwrap()
    };
    assert_eq!(price(&[&named, &absent]), price(&[&named]));
    let empty = Need::Evaluation(vec![absent.clone()]);
    assert_eq!(shown(&empty, &absent.0.unwrap(), &first).unwrap(), [0; 0]);
}

// Why: A table with long texts has row ids, and REPLACE can take a row's place by its id alone.
#[test]
fn no_row_is_replaced_by_its_row_id() {
    let folder = Folder::new();
    let path = folder.file("line.swbpipe");
    let (project, model, _) = filled();
    let all = evaluations();
    let state = model.state_id();
    let kept = project.record_run(&run(), || all.iter().cloned(), &state, "one", &free());
    assert!(kept.unwrap().new);
    project.save(&path, &model, &free()).unwrap();
    let file = Connection::open(&path).unwrap();
    for (table, key, rest) in [
        ("reason", "number", "entry, code, subject, message"),
        ("entered", "number", "entry, input, value, unit"),
        (
            "imported",
            "ordinal",
            "entry, value, unit, quantity, component, axes, load_case, item, place",
        ),
    ] {
        let act = format!(
            "INSERT OR REPLACE INTO {table}(rowid, {key}, {rest})
             SELECT rowid, 99, {rest} FROM {table} WHERE rowid = 1"
        );
        let refusal = file.execute(&act, []).expect_err(table).to_string();
        assert!(refusal.contains("PROJECT-HISTORY-FIXED"), "{refusal}");
    }
}
