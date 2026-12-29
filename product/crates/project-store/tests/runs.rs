//! A run of a rule pack comes back whole, and another outcome is another run.
pub mod support;
use rusqlite::{Connection, params};
use sha2::{Digest, Sha256};
use std::cell::Cell;
use support::{
    below::{cells, watch},
    exchange::{draft, import, saved},
    history::{Folder, Pool, changed, damage, every_row, free, record, rows},
    runs::{amount, evaluations, reason, run, selected},
};
use swbpipe_model_records::model::Model;
use swbpipe_project_store::{
    Entered, Evaluation, Project, ProjectError, Recorded, Run, RunRule, RunWarning, Source,
    Standing,
};

fn solved() -> (Project, Model, String) {
    let model = Model::from_records(support::complete()).unwrap();
    let project = Project::new().unwrap();
    record(&project, &model, "one", &rows(1.0));
    record(&project, &model, "two", &rows(2.0));
    let state = model.state_id();
    (project, model, state)
}

fn keep(project: &Project, run: &Run, all: &[Evaluation], state: &str) -> Recorded {
    project
        .record_run(run, || all.iter().cloned(), state, "one", &free())
        .unwrap()
}

fn check(project: &Project, name: &str, saved: bool) {
    let all = evaluations();
    let head = project.run(name, &free()).unwrap();
    assert_eq!(project.runs(&free()).unwrap(), [head.clone()]);
    assert_eq!((head.solve.as_str(), head.saved), ("one", saved));
    assert_eq!((head.within, head.exceeding, head.no_outcome), (2, 1, 2));
    // Why: Equal numbers can differ in the sign of zero. Their text cannot.
    assert_eq!(format!("{:?}", head.run), format!("{:?}", run()));
    let page = project.run_page(name, 0, 100, &free()).unwrap();
    assert_eq!(format!("{:?}", page.evaluations), format!("{all:?}"));
    let solve = every_row(&project.table("one").unwrap());
    let read: Vec<_> = page.rows.iter().map(|(at, row)| (*at, row)).collect();
    let expected = [0, 1, 3, 8].map(|at| (at, &solve[at as usize]));
    assert_eq!(read, expected);
    for (first, count, expected) in [
        (1, 2, 1..3),
        (4, 9, 4..5),
        (5, 1, 5..5),
        (u64::MAX, 2, 5..5),
    ] {
        let page = project.run_page(name, first, count, &free()).unwrap();
        assert_eq!(page.evaluations, all[expected]);
    }
    let page = project.run_at(name, &[4, 0, 4], &free()).unwrap();
    assert_eq!(page.evaluations, [4, 0, 4].map(|at: usize| all[at].clone()));
    assert_eq!(page.rows.keys().copied().collect::<Vec<_>>(), [0, 1, 3]);
    let refusal = project.run_at(name, &[0, 5], &free()).unwrap_err();
    assert!(matches!(refusal, ProjectError::Refused(_)), "{refusal}");
    let standing = |rule, case, exceeds, ratio, coded| Standing {
        rule,
        case,
        exceeds,
        ratio,
        coded,
    };
    assert_eq!(
        project
            .standings(name, "VALUE_IMPOSSIBLE", &free())
            .unwrap(),
        [
            standing(0, Some(0), Some(true), Some(1.0 + f64::EPSILON), false),
            standing(0, Some(1), Some(false), None, false),
            standing(1, Some(1), Some(false), None, false),
            standing(1, None, None, None, true),
            standing(1, Some(0), None, None, false),
        ]
    );
}

#[test]
fn a_run_comes_back_whole_before_and_after_saving_and_moving() {
    let folder = Folder::new();
    let (project, model, state) = solved();
    let kept = keep(&project, &run(), &evaluations(), &state);
    assert!(kept.new);
    check(&project, &kept.name, false);
    let path = folder.file("line.swbpipe");
    project.save(&path, &model, &free()).unwrap();
    check(&project, &kept.name, true);
    let moved = folder.file("sent.swbpipe");
    std::fs::rename(&path, &moved).unwrap();
    let opened = Project::open(&moved, &free()).unwrap();
    assert!(opened.missing.is_empty());
    check(&opened.project, &kept.name, true);
    let heads = opened.project.entries(&free()).unwrap();
    assert_eq!((heads.len(), heads[0].kind.as_str()), (1, "run"));
    assert!(heads[0].readable);
    let refusal = opened.project.entry(&kept.name, &free()).unwrap_err();
    assert!(refusal.to_string().contains("is a run"), "{refusal}");
}

#[test]
fn final_run_admission_covers_insert_and_duplicate_without_losing_pending_work() {
    let (project, model, state) = solved();
    let first = keep(&project, &run(), &evaluations(), &state);
    let pending = project.runs(&free()).unwrap();
    let second = Run {
        source: saved("7"),
        ..run()
    };
    let all: Vec<_> = (0..200).flat_map(|_| evaluations()).collect();
    // Why: A checkpoint measures the workspace again, after SQLite committed or rolled back.
    let retained = || {
        let pool = free();
        let _copy = project.checkpoint(&pool).unwrap();
        pool.now()
    };
    let before = retained();
    let passes = Cell::new(0);
    let write = |pool: &Pool, expected_passes, decision| {
        passes.set(0);
        project.record_run_if(
            &second,
            || {
                passes.set(passes.get() + 1);
                all.iter().cloned()
            },
            &state,
            "one",
            pool,
            || {
                assert_eq!(passes.get(), expected_passes);
                decision
            },
        )
    };
    let measured = free();
    let stop = || Err(String::from("stopped before commit"));
    assert!(matches!(
        write(&measured, 2, stop()),
        Err(ProjectError::Refused(reason)) if reason == "stopped before commit"
    ));
    assert_eq!(measured.now(), 0);
    assert_eq!(retained(), before);
    assert_eq!(project.runs(&free()).unwrap(), pending);
    check(&project, &first.name, false);

    let short = Pool::of(measured.most() - 1);
    let refused = project.record_run_if(
        &second,
        || all.iter().cloned(),
        &state,
        "one",
        &short,
        || panic!("a run without its write grant reached admission"),
    );
    assert!(matches!(refused, Err(ProjectError::Memory { .. })));
    assert_eq!(short.now(), 0);
    assert_eq!(retained(), before);
    let exact = Pool::of(measured.most());
    let added = write(&exact, 2, Ok(())).unwrap();
    assert!(added.new);
    let growth = retained() - before;
    assert!(growth > 0);
    assert_eq!(exact.now(), growth);

    let duplicate = free();
    assert!(matches!(
        write(&duplicate, 1, stop()),
        Err(ProjectError::Refused(reason)) if reason == "stopped before commit"
    ));
    let again = write(&duplicate, 1, Ok(())).unwrap();
    assert!(!again.new);
    assert_eq!(again.name, added.name);
    assert_eq!(duplicate.now(), 0);
    assert_eq!(exact.now(), growth);
    assert_eq!(retained(), before + growth);
    assert_eq!(project.runs(&free()).unwrap().len(), 2);
    let folder = Folder::new();
    let path = folder.file("runs.swbpipe");
    project.save(&path, &model, &free()).unwrap();
    assert_eq!(exact.now(), 0);
    let reopened = Project::open(&path, &free()).unwrap().project;
    assert_eq!(reopened.runs(&free()).unwrap().len(), 2);
    assert_eq!(reopened.run(&first.name, &free()).unwrap().run, run());
    assert_eq!(reopened.run(&added.name, &free()).unwrap().run, second);
    let last = all.len() - evaluations().len();
    let page = reopened
        .run_page(&added.name, last as u64, 10, &free())
        .unwrap();
    assert_eq!(page.evaluations, all[last..]);
    assert_eq!(keep(&reopened, &second, &all, &state), again);
}

#[test]
fn a_changed_iterator_or_damaged_duplicate_never_reaches_run_admission() {
    let (project, model, state) = solved();
    let passes = Cell::new(0);
    let changed = || {
        let mut all = evaluations();
        if passes.replace(passes.get() + 1) > 0 {
            all[0].inputs_converted ^= true;
        }
        all.into_iter()
    };
    let pool = free();
    let never = || panic!("an invalid run reached admission");
    let refused = project.record_run_if(&run(), changed, &state, "one", &pool, never);
    assert!(refused.unwrap_err().to_string().contains("changed while"));
    assert_eq!(pool.now(), 0);
    assert!(project.runs(&free()).unwrap().is_empty());

    let folder = Folder::new();
    let path = folder.file("broken.swbpipe");
    keep(&project, &run(), &evaluations(), &state);
    project.save(&path, &model, &free()).unwrap();
    drop(project);
    damage(
        &path,
        "UPDATE evaluation SET value = 91.0 WHERE ordinal = 0",
    );
    let opened = Project::open(&path, &free()).unwrap().project;
    let refusal = opened.record_run_if(
        &run(),
        || evaluations().into_iter(),
        &state,
        "one",
        &pool,
        never,
    );
    assert!(matches!(refusal, Err(ProjectError::Damaged(_))));
    assert_eq!(pool.now(), 0);
}

#[test]
fn held_grants_cover_nested_reads_of_the_selected_solve_and_run() {
    watch();
    let folder = Folder::new();
    let (project, model, state) = solved();
    let name = keep(&project, &run(), &evaluations(), &state).name;
    let later = changed(&model, 4.0);
    record(&project, &later, "three", &rows(3.0));
    let path = folder.file("line.swbpipe");
    project.save(&path, &later, &free()).unwrap();
    drop(project);
    let moved = folder.file("sent.swbpipe");
    std::fs::rename(path, &moved).unwrap();
    let project = Project::open(&moved, &free()).unwrap().project;

    let history = free();
    let states = project.history(&history).unwrap();
    project
        .with_solve_head("three", &history, |head| {
            assert_eq!(head, &states[1].solves[0]);
        })
        .unwrap();
    assert_eq!(history.now(), 0);
    // Why: The first page checks the run and solve under separate grants.
    project.run_page(&name, 0, 1, &free()).unwrap();
    let page = free();
    drop(cells());
    let expected = project.run_page(&name, 0, 1, &page).unwrap();
    let values = cells();
    assert!(!values.is_empty());
    assert_eq!(page.now(), 0);
    let both = history.most() + page.most();
    let pool = Pool::of(both);
    let result = project
        .with_solve_head("one", &pool, |head| {
            assert_eq!(pool.now(), history.most());
            assert_eq!(head, &states[0].solves[0]);
            assert_eq!(head.state, state);
            assert!(cells().is_empty());
            project
                .with_model(&head.state, &free(), |stored| {
                    assert_eq!(stored.stored(), model.stored());
                })
                .unwrap();
            let result = project
                .with_run_page(&name, 0, 1, &pool, |held| {
                    assert_eq!(cells(), values);
                    assert_eq!(held, expected);
                    std::thread::scope(|scope| {
                        scope.spawn(|| assert_eq!(pool.now(), both));
                    });
                    let table = project.table(&head.solve).unwrap();
                    assert_eq!(table.len() as u64, head.rows);
                    project
                        .with_run(&name, &free(), |run| {
                            assert_eq!(run.solve, head.solve);
                            assert_eq!(run.state, head.state);
                        })
                        .unwrap();
                    Err::<(), _>("reader stopped")
                })
                .unwrap();
            assert_eq!(pool.now(), history.most());
            result
        })
        .unwrap();
    assert_eq!(result, Err("reader stopped"));
    assert_eq!(pool.now(), 0);

    let short = Pool::of(both - 1);
    let refusal = project
        .with_solve_head("one", &short, |_| {
            project.with_run_page(&name, 0, 1, &short, |_| panic!("page read without grant"))
        })
        .unwrap();
    assert!(matches!(refusal, Err(ProjectError::Memory { .. })));
    assert!(cells().is_empty());
    assert_eq!(short.now(), 0);

    let stopped = std::panic::catch_unwind(|| {
        project.with_solve_head("one", &pool, |_| {
            project.with_run_page(&name, 0, 1, &pool, |_| panic!("reader panicked"))
        })
    });
    assert!(stopped.is_err());
    assert_eq!(pool.now(), 0);
}

#[test]
fn selecting_a_solve_preserves_history_errors_and_releases_the_grant() {
    let folder = Folder::new();
    let (project, model, _) = solved();
    let pool = free();
    let missing = project.with_solve_head("absent", &pool, |_| panic!("absent solve"));
    assert!(matches!(missing, Err(ProjectError::Refused(_))));
    assert_eq!(pool.now(), 0);
    let path = folder.file("line.swbpipe");
    project.save(&path, &model, &free()).unwrap();
    damage(&path, "UPDATE solve SET head = '{}' WHERE name = 'two'");
    let project = Project::open(&path, &free()).unwrap().project;
    let expected = project.history(&pool).unwrap_err();
    let error = project
        .with_solve_head("one", &pool, |_| panic!("damaged history"))
        .unwrap_err();
    assert!(matches!(error, ProjectError::Damaged(_)));
    assert_eq!(error.to_string(), expected.to_string());
    assert_eq!(pool.now(), 0);
}

#[test]
fn the_same_run_is_kept_once_and_any_other_outcome_is_another_run() {
    let folder = Folder::new();
    let (project, model, state) = solved();
    let first = keep(&project, &run(), &evaluations(), &state);
    let mut later = run();
    later.swbpipe_version = "9.0.0".into();
    let again = Recorded {
        name: first.name.clone(),
        new: false,
    };
    assert_eq!(keep(&project, &later, &evaluations(), &state), again);
    let path = folder.file("line.swbpipe");
    project.save(&path, &model, &free()).unwrap();
    assert_eq!(keep(&project, &later, &evaluations(), &state), again);
    let heads = project.runs(&free()).unwrap();
    assert_eq!(heads.len(), 1);
    assert_eq!(heads[0].run.swbpipe_version, "0.0.0");

    let mut names = vec![first.name];
    let mut another = |run: &Run, all: &[Evaluation], same_inputs: bool, what: &str| {
        let kept = keep(&project, run, all, &state);
        assert!(kept.new && !names.contains(&kept.name), "{what}");
        let given = project.run(&kept.name, &free()).unwrap().given;
        assert_eq!(given == heads[0].given, same_inputs, "{what}");
        names.push(kept.name);
    };
    type Act = fn(&mut Vec<Evaluation>);
    let outcomes: [(&str, Act); 15] = [
        ("exceeds", |all| {
            all[0].result.as_mut().unwrap().exceeds = false
        }),
        ("value", |all| {
            all[1].result.as_mut().unwrap().value = Some(amount(0.0, ""));
        }),
        ("unit", |all| {
            all[0].result.as_mut().unwrap().limit = Some(amount(13.0, "MPa"));
        }),
        ("converted number", |all| {
            all[0].result.as_mut().unwrap().value_in_limit_unit = None;
        }),
        ("ratio", |all| {
            all[0].result.as_mut().unwrap().ratio = Ok(1.0)
        }),
        ("no ratio", |all| {
            all[1].result.as_mut().unwrap().ratio = Err("OTHER".into());
        }),
        ("reason", |all| {
            all[4].result = Err(vec![reason("LIMIT_MISSING", "Other words.")]);
        }),
        ("reading", |all| all[0].readings[0].ordinal = 4),
        ("reading order", |all| all[0].readings.swap(0, 1)),
        ("entered", |all| all[4].entered[0].read.value = 7.6),
        ("entered unit", |all| {
            all[4].entered[0].read.unit = "in".into();
        }),
        ("place", |all| all[0].places[0].location = None),
        ("inputs converted", |all| all[1].inputs_converted = true),
        ("order", |all| all.swap(0, 1)),
        ("fewer", |all| drop(all.pop())),
    ];
    for (what, act) in outcomes {
        let mut all = evaluations();
        act(&mut all);
        another(&run(), &all, true, what);
    }
    type Change = fn(&mut Run);
    let changes: [(&str, bool, Change); 15] = [
        ("relation", true, |run| {
            run.rules[1].relation = Some("below".into())
        }),
        ("warning", true, |run| {
            run.cases[0].warnings.push(RunWarning {
                case: "SUS:1".into(),
                code: "NEW".into(),
            });
        }),
        ("warning of no case", true, |run| {
            run.warnings_of_no_case.clear()
        }),
        ("rule without a case", true, |run| {
            run.rules_without_a_case.push("Rule four".into());
        }),
        ("rule", true, |run| {
            run.rules.push(RunRule {
                id: "four".into(),
                name: "Rule four".into(),
                relation: None,
            });
        }),
        ("saved content", false, |run| run.source = saved("2")),
        ("draft", false, |run| run.source = draft("1", None)),
        ("draft of a file", false, |run| {
            run.source = draft("1", Some("plant.rules"));
        }),
        ("draft of another", false, |run| {
            run.source = draft("1", Some("other.rules"));
        }),
        ("library value", false, |run| {
            run.library[0].value.value = 0.0
        }),
        ("library source", false, |run| {
            run.library[0].source = saved("3")
        }),
        ("no library value", false, |run| run.library.clear()),
        ("pack", false, |run| run.pack = "Other".into()),
        ("pack id", false, |run| run.pack_id = "other".into()),
        ("language", false, |run| run.language_version = "3".into()),
    ];
    for (what, same, change) in changes {
        let mut run = run();
        change(&mut run);
        another(&run, &evaluations(), same, what);
    }
    let other = project.record_run(&run(), || evaluations().into_iter(), &state, "two", &free());
    let other = other.unwrap();
    assert!(other.new && !names.contains(&other.name));
    assert_eq!(project.runs(&free()).unwrap().len(), 32);
}

#[test]
fn a_run_that_does_not_fit_is_refused_and_leaves_nothing() {
    let (project, model, state) = solved();
    let moved = changed(&model, 4.0);
    let elsewhere = project.record_state(&moved, &free()).unwrap();
    let rows = project.table("one").unwrap().len() as u64;
    let refused = |run: &Run, all: Vec<Evaluation>, state: &str, solve: &str, what: &str| {
        let answer = project.record_run(run, || all.iter().cloned(), state, solve, &free());
        let refusal = answer.expect_err(what);
        assert!(
            matches!(refusal, ProjectError::Refused(_)),
            "{what}: {refusal}"
        );
        refusal.to_string()
    };
    refused(&run(), evaluations(), "no state", "one", "unknown state");
    refused(&run(), evaluations(), &elsewhere, "one", "other state");
    refused(&run(), evaluations(), &state, "no solve", "unknown solve");
    type Act = fn(&mut Evaluation, u64);
    let acts: [(&str, Act); 9] = [
        ("rule", |one, _| one.rule = 2),
        ("case", |one, _| one.case = Some(2)),
        ("no reason", |one, _| one.result = Err(vec![])),
        ("row", |one, rows| one.readings[0].ordinal = rows),
        ("entered", |one, _| one.entered[0].read.value = f64::NAN),
        ("value", |one, _| {
            one.result.as_mut().unwrap().value = Some(amount(f64::INFINITY, "MPa"));
        }),
        ("limit", |one, _| {
            one.result.as_mut().unwrap().limit = Some(amount(f64::NAN, "MPa"));
        }),
        ("converted", |one, _| {
            one.result.as_mut().unwrap().value_in_limit_unit = Some(f64::NAN);
        }),
        ("ratio", |one, _| {
            one.result.as_mut().unwrap().ratio = Ok(f64::NEG_INFINITY);
        }),
    ];
    for (what, act) in acts {
        let mut all = evaluations();
        act(&mut all[0], rows);
        refused(&run(), all, &state, "one", what);
    }
    let mut endless = run();
    endless.library[0].value.value = f64::NAN;
    refused(&endless, evaluations(), &state, "one", "library value");
    for file in ["/Users/person/plant.rules", "work\\plant.rules", ".."] {
        let mut named = saved("1");
        if let Source::Saved { file: name, .. } = &mut named {
            *name = file.into();
        }
        for source in [named, draft("1", Some(file))] {
            let mut pack = run();
            pack.source = source.clone();
            let mut library = run();
            library.library[0].source = source;
            for run in [pack, library] {
                let refusal = refused(&run, evaluations(), &state, "one", file);
                assert!(refusal.contains("without its folder"), "{refusal}");
            }
        }
    }
    // Why: The evaluations are read twice. Others the second time must not lie under the first name.
    type Second = fn(&mut Vec<Evaluation>);
    let seconds: [Second; 5] = [
        |all| all[0].inputs_converted ^= true,
        |all| all[4].result = Err(vec![reason("LONG", &"x".repeat(1 << 24))]),
        |all| all.push(all[0].clone()),
        |all| drop(all.pop()),
        |all| all[3].places = vec![all[0].places[0].clone(); 1000],
    ];
    for second in seconds {
        let passes = Cell::new(0);
        let fickle = || {
            let mut all = evaluations();
            if passes.replace(passes.get() + 1) > 0 {
                second(&mut all);
            }
            all.into_iter()
        };
        let answer = project.record_run(&run(), fickle, &state, "one", &free());
        let refusal = answer.unwrap_err().to_string();
        assert!(refusal.contains("changed while"), "{refusal}");
    }
    assert!(project.runs(&free()).unwrap().is_empty());
    assert!(project.entries(&free()).unwrap().is_empty());
    let kept = keep(&project, &run(), &evaluations(), &state);
    check(&project, &kept.name, false);
}

#[test]
fn a_run_altered_or_lost_in_the_file_is_refused_by_name_and_the_rest_still_opens() {
    let folder = Folder::new();
    let (project, model, state) = solved();
    let first = keep(&project, &run(), &evaluations(), &state).name;
    let mut other = run();
    other.source = saved("7");
    let second = keep(&project, &other, &evaluations(), &state).name;
    let path = folder.file("line.swbpipe");
    project.save(&path, &model, &free()).unwrap();
    let broken = folder.file("broken.swbpipe");
    for act in [
        "UPDATE evaluation SET exceeds = 0 WHERE entry = 1 AND ordinal = 0",
        "UPDATE evaluation SET exceeds = -1 WHERE entry = 1 AND ordinal = 3",
        "UPDATE evaluation SET exceeds = 0 WHERE entry = 1 AND ordinal = 3",
        "UPDATE evaluation SET load_case = -1 WHERE entry = 1 AND ordinal = 3",
        "UPDATE evaluation SET load_case = 0 WHERE entry = 1 AND ordinal = 3",
        "UPDATE evaluation SET exceeds = NULL WHERE entry = 1 AND ordinal = 1",
        "UPDATE evaluation SET value = 91.0 WHERE entry = 1 AND ordinal = 0",
        "UPDATE evaluation SET value = 0.0 WHERE entry = 1 AND ordinal = 1",
        "UPDATE evaluation SET bound = 14.0 WHERE entry = 1 AND ordinal = 0",
        "UPDATE evaluation SET bound_unit = value_unit WHERE entry = 1 AND ordinal = 0",
        "UPDATE evaluation SET value_in_bound_unit = NULL WHERE entry = 1",
        "UPDATE evaluation SET ratio = 1.0 WHERE entry = 1 AND ordinal = 0",
        "UPDATE evaluation SET no_ratio = value_unit WHERE entry = 1 AND ordinal = 1",
        "UPDATE evaluation SET rule = 1 WHERE entry = 1 AND ordinal = 0",
        "UPDATE evaluation SET load_case = NULL WHERE entry = 1 AND ordinal = 0",
        "UPDATE evaluation SET inputs_converted = 0 WHERE entry = 1",
        "UPDATE evaluation SET no_ratio = 99999 WHERE entry = 1 AND ordinal = 1",
        "DELETE FROM evaluation WHERE entry = 1 AND ordinal = 4",
        "DELETE FROM evaluation WHERE entry = 1 AND ordinal = 2",
        "INSERT INTO evaluation SELECT entry, 5, rule, load_case, exceeds, value, value_unit, bound,
         bound_unit, value_in_bound_unit, ratio, no_ratio, inputs_converted FROM evaluation
         WHERE entry = 1 AND ordinal = 4",
        "UPDATE detail SET at = at + 1 WHERE entry = 1 AND part = 2",
        "UPDATE detail SET at = 0 WHERE entry = 1 AND part = 3",
        "UPDATE detail SET at = 99 WHERE entry = 1 AND part = 4",
        "UPDATE detail SET name = at, at = name WHERE entry = 1 AND part = 1 AND at IS NOT NULL",
        "UPDATE detail SET number = 7 WHERE entry = 1 AND part = 2 AND number = 2",
        "DELETE FROM detail WHERE entry = 1 AND ordinal = 0 AND part = 2 AND number = 2",
        "DELETE FROM detail WHERE entry = 1 AND part = 3",
        "INSERT INTO detail VALUES (1, 9, 2, 0, 1, 1)",
        "UPDATE detail SET part = 5 WHERE entry = 1 AND part = 4",
        "UPDATE detail SET name = 99999 WHERE entry = 1 AND part = 3",
        "UPDATE detail SET name = 1 WHERE entry = 1 AND part = 4",
        "UPDATE detail SET name = NULL WHERE entry = 1 AND part = 2",
        "UPDATE reason SET message = 'It is positive.' WHERE entry = 1 AND number = 1",
        "UPDATE reason SET code = subject, subject = code WHERE entry = 1",
        "DELETE FROM reason WHERE entry = 1 AND number = 1",
        "INSERT INTO reason VALUES (1, 2, 'more', '', '')",
        "UPDATE entered SET value = 8.5 WHERE entry = 1 AND value = 7.5",
        "UPDATE entered SET unit = 'in' WHERE entry = 1",
        "DELETE FROM entered WHERE entry = 1 AND number = 0",
        "UPDATE entry SET solve = 2 WHERE id = 1",
        "UPDATE entry SET recorded = 'then' WHERE id = 1",
        "UPDATE entry SET body = replace(body, '\"within\":2', '\"within\":3') WHERE id = 1",
        "UPDATE entry SET body = replace(body, 'Rule one', 'Rule 1') WHERE id = 1",
    ] {
        std::fs::copy(&path, &broken).unwrap();
        damage(&broken, act);
        let opened = Project::open(&broken, &free()).unwrap().project;
        let refusals = [
            opened.run(&first, &free()).map(drop),
            opened.run_page(&first, 0, 1, &free()).map(drop),
            opened.run_at(&first, &[4], &free()).map(drop),
            opened.standings(&first, "", &free()).map(drop),
        ];
        for refusal in refusals {
            let refusal = refusal.expect_err(act);
            assert!(matches!(refusal, ProjectError::Damaged(_)), "{act}: {refusal}");
            assert!(refusal.to_string().contains(&first), "{act}: {refusal}");
        }
        let answer = opened.record_run(&run(), || evaluations().into_iter(), &state, "one", &free());
        assert!(matches!(answer, Err(ProjectError::Damaged(_))), "{act}");
        assert_eq!(opened.run(&second, &free()).unwrap().count(), 5, "{act}");
        assert_eq!(opened.run_page(&second, 0, 9, &free()).unwrap().evaluations, evaluations());
    }
}

#[test]
fn a_run_reads_its_results_from_a_solve_that_is_still_the_one_recorded() {
    let folder = Folder::new();
    let (project, model, state) = solved();
    let name = keep(&project, &run(), &evaluations(), &state).name;
    let path = folder.file("line.swbpipe");
    project.save(&path, &model, &free()).unwrap();
    damage(
        &path,
        "UPDATE result SET value = 5.0 WHERE solve = 1 AND ordinal = 3",
    );
    let opened = Project::open(&path, &free()).unwrap().project;
    let pool = free();
    let error = opened
        .with_run_page(&name, 0, 5, &pool, |_| panic!("altered result"))
        .unwrap_err();
    assert!(matches!(error, ProjectError::Damaged(_)), "{error}");
    assert_eq!(pool.now(), 0);
    let refusal = opened
        .run_page(&name, 0, 5, &free())
        .unwrap_err()
        .to_string();
    assert!(refusal.contains("Solve one"), "{refusal}");
    // Why: An evaluation that read no result says all it has without the solve.
    let page = opened.run_page(&name, 1, 1, &free()).unwrap();
    assert_eq!(page.evaluations, evaluations()[1..2]);
}

fn write_run_digest(path: &std::path::Path) {
    let digest = {
        let file = Connection::open(path).unwrap();
        let sql = "SELECT e.kind, e.name, s.hash, r.name, e.recorded, e.body
                   FROM entry e JOIN state s ON s.id = e.state JOIN solve r ON r.id = e.solve";
        file.query_row(sql, [], |row| {
            let mut digest = Sha256::new();
            for column in 0..6 {
                let text: String = row.get(column)?;
                digest.update([1]);
                digest.update((text.len() as u64).to_le_bytes());
                digest.update(text);
            }
            Ok(format!("{:x}", digest.finalize()))
        })
        .unwrap()
    };
    damage(path, &format!("UPDATE entry SET digest = '{digest}'"));
}

fn check_listed_inputs(original: Run, change: impl FnOnce(&mut Run)) {
    let folder = Folder::new();
    let (project, model, state) = solved();
    let name = keep(&project, &original, &evaluations(), &state).name;
    let path = folder.file("line.swbpipe");
    project.save(&path, &model, &free()).unwrap();
    drop(project);
    watch();
    let opened = Project::open(&path, &free()).unwrap().project;
    drop(cells());
    let listed = opened.runs(&free()).unwrap();
    assert!(cells().is_empty());
    let head = opened.run(&name, &free()).unwrap();
    assert!(!cells().is_empty());
    assert_eq!(head.run, original);
    assert_eq!(listed, [head]);
    drop(opened);

    // Why: The entry digest can agree with the body even when its inputs disagree with given.
    let before = serde_json::to_string(&original).unwrap();
    let mut changed = original;
    change(&mut changed);
    let after = serde_json::to_string(&changed).unwrap();
    let act = format!("UPDATE entry SET body = replace(body, '{before}', '{after}')");
    damage(&path, &act);
    write_run_digest(&path);
    let opened = Project::open(&path, &free()).unwrap().project;
    assert!(opened.entries(&free()).unwrap()[0].readable);
    let damaged = |error: ProjectError| {
        assert!(matches!(error, ProjectError::Damaged(_)), "{error}");
        assert!(
            error.to_string().contains(&format!("Run {name}")),
            "{error}"
        );
    };
    damaged(opened.run(&name, &free()).unwrap_err());
    damaged(opened.runs(&free()).unwrap_err());
}

#[test]
fn listed_inputs_must_match_the_library_value_given() {
    check_listed_inputs(run(), |run| run.library[0].value.value = 42.0);
}

#[test]
fn listed_inputs_must_match_the_pack_given_even_without_a_library() {
    let mut original = run();
    original.library.clear();
    check_listed_inputs(original, |run| run.pack_id = "other".into());
}

#[test]
fn a_run_only_a_later_version_can_read_is_listed_and_kept() {
    let folder = Folder::new();
    let (project, model, state) = solved();
    let name = keep(&project, &run(), &evaluations(), &state).name;
    let path = folder.file("line.swbpipe");
    project.save(&path, &model, &free()).unwrap();
    let act = "UPDATE entry SET body = replace(body, '{\"run\":', '{\"added\":1,\"run\":')";
    damage(&path, act);
    // Why: With the digest of the earlier text it would be damage, and not another version's work.
    let refusal = Project::open(&path, &free()).unwrap().project.runs(&free());
    assert!(matches!(refusal, Err(ProjectError::Damaged(_))));
    write_run_digest(&path);
    let opened = Project::open(&path, &free()).unwrap().project;
    let heads = opened.entries(&free()).unwrap();
    assert_eq!((heads[0].name.as_str(), heads[0].readable), (&*name, false));
    assert!(opened.runs(&free()).unwrap().is_empty());
    let refusal = opened.run(&name, &free()).unwrap_err();
    assert!(
        refusal.to_string().contains("stays in the project"),
        "{refusal}"
    );
    opened.save(&path, &model, &free()).unwrap();
    let kept: bool = Connection::open(&path)
        .unwrap()
        .query_row(
            "SELECT instr(body, 'added') > 0 AND (SELECT count(*) FROM evaluation) = 5
             FROM entry WHERE name = ?1",
            params![name],
            |row| row.get(0),
        )
        .unwrap();
    assert!(kept);
}

#[test]
fn a_run_and_another_record_never_share_a_name() {
    let folder = Folder::new();
    let (elsewhere, _, state) = solved();
    let name = keep(&elsewhere, &run(), &evaluations(), &state).name;
    let taken = elsewhere.record_entry(&name, &import("line.csv"), None, None, &[], &free());
    assert!(matches!(taken, Err(ProjectError::Fixed(_))), "{taken:?}");
    let (project, model, _) = solved();
    project
        .record_entry(&name, &import("line.csv"), None, None, &[], &free())
        .unwrap();
    let path = folder.file("line.swbpipe");
    for _ in 0..2 {
        let answer =
            project.record_run(&run(), || evaluations().into_iter(), &state, "one", &free());
        assert!(matches!(answer, Err(ProjectError::Fixed(_))), "{answer:?}");
        project.save(&path, &model, &free()).unwrap();
    }
    assert_eq!(project.entries(&free()).unwrap().len(), 1);
}

#[test]
fn the_list_of_runs_shows_no_altered_head_and_hides_no_lost_one() {
    let folder = Folder::new();
    let (project, model, state) = solved();
    let mut names = Vec::new();
    for content in ["1", "2", "3"] {
        let run = Run {
            source: saved(content),
            ..run()
        };
        names.push(keep(&project, &run, &evaluations(), &state).name);
    }
    let path = folder.file("line.swbpipe");
    project.save(&path, &model, &free()).unwrap();
    let broken = folder.file("broken.swbpipe");
    for (act, said) in [
        (
            "UPDATE entry SET body = replace(body, '0.0.0', '9.9.9') WHERE id = 2",
            &*names[1],
        ),
        ("UPDATE entry SET name = 'renamed' WHERE id = 2", "renamed"),
        ("UPDATE entry SET solve = 2 WHERE id = 2", &names[1]),
        ("UPDATE entry SET body = '{broken' WHERE id = 2", &names[1]),
        (
            "UPDATE entry SET body = replace(body, '\"within\":2', '\"within\":\"x\"') WHERE id = 2",
            &names[1],
        ),
        ("DELETE FROM entry WHERE id = 2", "2 of its 3 entry records"),
    ] {
        std::fs::copy(&path, &broken).unwrap();
        damage(&broken, act);
        let opened = Project::open(&broken, &free()).unwrap().project;
        let refusal = opened.runs(&free()).expect_err(act).to_string();
        assert!(refusal.contains(said), "{act}: {refusal}");
        assert_eq!(opened.run(&names[2], &free()).unwrap().count(), 5, "{act}");
    }
}

#[test]
fn equal_library_values_keep_the_selected_field_after_copy_and_move() {
    let (project, model, state) = solved();
    let folder = Folder::new();
    let other = Folder::new();
    let mut input = selected("cold_load");
    let mut all = evaluations();
    all[0].entered.push(Entered {
        input_id: input.input_id.clone(),
        read: input.value.clone(),
    });
    let mut given = std::collections::HashSet::new();
    let mut expected = Vec::new();
    let mut remember = |input| {
        let run = Run {
            library: vec![input],
            ..run()
        };
        let first = keep(&project, &run, &all, &state);
        assert!(first.new);
        let head = project.run(&first.name, &free()).unwrap();
        assert!(given.insert(head.given));
        expected.push((first.name, run));
    };
    for field in ["cold_load", "hot_load", "installed_load"] {
        remember(selected(field));
    }
    input.origin.as_mut().unwrap().note.push('\0');
    remember(input.clone());
    input.origin = None;
    remember(input);
    let original = folder.file("store");
    let copied = other.file("copy");
    let moved = other.file("moved");
    project.save(&original, &model, &free()).unwrap();
    drop(project);
    std::fs::copy(&original, &copied).unwrap();
    std::fs::rename(&original, &moved).unwrap();
    for path in [copied, moved] {
        let p = Project::open(&path, &free()).unwrap().project;
        assert_eq!(p.runs(&free()).unwrap().len(), expected.len());
        for (name, run) in &expected {
            assert_eq!(&p.run(name, &free()).unwrap().run, run);
            assert_eq!(p.run_page(name, 0, 10, &free()).unwrap().evaluations, all);
            let again = keep(&p, run, &all, &state);
            assert!(!again.new);
            assert_eq!(&again.name, name);
        }
    }
}

#[test]
fn absent_origins_are_omitted_and_null_or_unrecognized_members_cannot_be_dropped() {
    let old = run();
    let bytes = serde_json::to_string(&old).unwrap();
    assert!(!bytes.contains("\"origin\""));
    assert_eq!(serde_json::from_str::<Run>(&bytes).unwrap(), old);
    let mut new = old;
    new.library = vec![selected("hot_load")];
    let wire = serde_json::to_value(&new).unwrap();
    assert!(wire["library"][0]["origin"].get("dof").is_none());
    for member in ["record", "field", "note", "dof", "other"] {
        let mut bad = wire.clone();
        bad["library"][0]["origin"][member] = serde_json::Value::Null;
        assert!(serde_json::from_value::<Run>(bad).is_err(), "{member}");
    }
    let mut bad = wire;
    bad["library"][0]["origin"] = serde_json::Value::Null;
    assert!(serde_json::from_value::<Run>(bad).is_err());
}

#[test]
fn a_named_input_needs_one_consistent_source_and_matching_readings() {
    let (p, _, state) = solved();
    let mut r = Run {
        library: vec![selected("hot_load")],
        ..run()
    };
    let refuse = |input: &Run, all: &[Evaluation]| {
        let result = p.record_run(input, || all.iter().cloned(), &state, "one", &free());
        assert!(matches!(result, Err(ProjectError::Refused(_))), "{input:?}");
    };
    for (path, value) in [
        ("/input_id", " x"),
        ("/input_id", "a\0b"),
        ("/origin/field", ""),
        ("/origin/field", "x.y"),
        ("/origin/field", "0load"),
        ("/origin/field", "Cold_load"),
        ("/origin/field", "_load"),
        ("/origin/field", "a\0b"),
        ("/origin/note", "  "),
        ("/origin/record", "Other"),
        ("/source/name", "Other"),
        ("/source/file", "x\0"),
        ("/source/file", "a/b"),
        ("/source/version", " "),
        ("/source/version", "v\0"),
        ("/source/content_sha256", "abcd"),
        ("/source/content_sha256", &"G".repeat(64)),
        ("/value/unit", ""),
        ("/value/unit", "N\0"),
    ] {
        let mut bad = serde_json::to_value(&r).unwrap();
        *bad["library"][0].pointer_mut(path).unwrap() = value.into();
        refuse(&serde_json::from_value(bad).unwrap(), &[]);
    }
    let mut bad = r.clone();
    for record in ["", " padded", "x\0y"] {
        let Source::Saved { name, .. } = &mut bad.library[0].source else {
            unreachable!()
        };
        *name = record.into();
        bad.library[0].origin.as_mut().unwrap().record = record.into();
        refuse(&bad, &[]);
    }
    bad = r.clone();
    bad.library[0].source = draft("1", None);
    refuse(&bad, &[]);
    bad = r.clone();
    bad.library.push(selected("cold_load"));
    refuse(&bad, &[]);
    bad.library[1].input_id = "another".into();
    bad.library[1].origin = None;
    refuse(&bad, &[]);
    bad.library.reverse();
    refuse(&bad, &[]);
    for (field, axis) in [
        ("cold_load", Some("UY")),
        ("spring_stiffness", None),
        ("spring_stiffness", Some("RX")),
    ] {
        let mut bad = r.clone();
        let o = bad.library[0].origin.as_mut().unwrap();
        o.field = field.into();
        o.dof = axis.map(String::from);
        refuse(&bad, &[]);
    }
    let mut all = evaluations();
    r.library[0].value = amount(0., "1");
    r.library[0].origin.as_mut().unwrap().field = "variation_limit".into();
    for read in [amount(-0., "1"), amount(0., "N")] {
        all[0].entered = vec![Entered {
            input_id: r.library[0].input_id.clone(),
            read,
        }];
        refuse(&r, &all);
    }
    assert!(p.entries(&free()).unwrap().is_empty());
    all[0].entered[0].read = r.library[0].value.clone();
    for axis in ["UX", "UY", "UZ"] {
        let mut rate = selected("spring_stiffness");
        rate.input_id = "rate".into();
        rate.value = amount(7100., "N/m");
        rate.origin.as_mut().unwrap().dof = Some(axis.into());
        r.library.truncate(1);
        r.library.push(rate);
        let first = keep(&p, &r, &all, &state);
        assert!(first.new);
        assert_eq!(p.run(&first.name, &free()).unwrap().run, r);
    }
}

#[test]
fn listed_inputs_cannot_lose_the_selected_library_field() {
    let original = Run {
        library: vec![selected("cold_load")],
        ..run()
    };
    check_listed_inputs(original, |run| run.library[0].origin = None);
}

#[test]
fn changing_a_library_field_cannot_pass_as_the_run_that_was_recorded() {
    let (p, model, state) = solved();
    let folder = Folder::new();
    let input = Run {
        library: vec![selected("cold_load")],
        ..run()
    };
    let name = keep(&p, &input, &evaluations(), &state).name;
    let path = folder.file("original");
    p.save(&path, &model, &free()).unwrap();
    for (act, consistent) in [
        (
            "UPDATE entry SET body=replace(body,'cold_load','hot_load')",
            true,
        ),
        (
            r#"UPDATE entry SET body=replace(body,'"record":"Plover','"record":"Other')"#,
            false,
        ),
        (
            "UPDATE entry SET body=json_set(body,'$.run.library[0].source.file','a/b')",
            false,
        ),
    ] {
        let copy = folder.file("altered");
        std::fs::copy(&path, &copy).unwrap();
        damage(&copy, act);
        write_run_digest(&copy);
        let opened = Project::open(&copy, &free()).unwrap().project;
        assert_eq!(opened.entries(&free()).unwrap()[0].readable, consistent);
        for read in [
            opened.run(&name, &free()).map(drop),
            opened.run_page(&name, 0, 1, &free()).map(drop),
            opened.run_at(&name, &[0], &free()).map(drop),
            opened.standings(&name, "", &free()).map(drop),
        ] {
            assert!(
                matches!(read, Err(ProjectError::Damaged(_))),
                "{act}: {read:?}"
            );
        }
        assert!(matches!(
            opened.record_run(&input, || evaluations().into_iter(), &state, "one", &free()),
            Err(ProjectError::Damaged(_))
        ));
        let listed = opened.runs(&free());
        assert!(
            matches!(listed, Err(ProjectError::Damaged(_))),
            "{act}: {listed:?}"
        );
    }
}

#[test]
fn a_changed_library_reading_is_refused_before_reading_the_outcomes() {
    use support::below::{Cell, REAL};
    watch();
    for (field, value, act, stored) in [
        (
            "cold_load",
            amount(875., "N"),
            "UPDATE entered SET value=876.0",
            876.0_f64,
        ),
        (
            "cold_load",
            amount(875., "kN"),
            "UPDATE entered SET unit='N'",
            875.0,
        ),
        (
            "variation_limit",
            amount(0., "1"),
            "UPDATE entered SET value=-0.0",
            -0.0,
        ),
    ] {
        let (p, model, state) = solved();
        let mut input = selected(field);
        input.value = value.clone();
        let mut one = evaluations().remove(0);
        one.entered = vec![Entered {
            input_id: input.input_id.clone(),
            read: value,
        }];
        let run = Run {
            library: vec![input],
            ..run()
        };
        let name = keep(&p, &run, &[one], &state).name;
        let folder = Folder::new();
        let path = folder.file("reading");
        p.save(&path, &model, &free()).unwrap();
        drop(p);
        damage(&path, act);
        let opened = Project::open(&path, &free()).unwrap().project;
        drop(cells());
        assert!(
            matches!(opened.run(&name, &free()), Err(ProjectError::Damaged(_))),
            "{act}"
        );
        // Why: The final digest would also reject the edit, after reading every outcome.
        assert_eq!(
            cells(),
            [Cell {
                class: REAL,
                bits: stored.to_bits()
            }],
            "{act}"
        );
    }
}
