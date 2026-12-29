//! The source list pages one solve. Reading its names alone cannot attest to an outcome.
pub mod support;
use support::{
    exchange::saved,
    history::{Folder, Pool, damage, free, record, rows},
    runs::{evaluations, run},
};
use swbpipe_model_records::model::Model;
use swbpipe_project_store::{Project, ProjectError, Run};

#[test]
fn source_pages_cross_the_save_boundary_without_reading_other_evaluations() {
    let folder = Folder::new();
    let project = Project::new().unwrap();
    let model = Model::from_records(support::complete()).unwrap();
    for solve in ["one", "two"] {
        record(&project, &model, solve, &rows(1.0));
    }
    let keep = |solve, content| {
        let input = Run {
            source: saved(content),
            ..run()
        };
        project
            .record_run(
                &input,
                || evaluations().into_iter(),
                &model.state_id(),
                solve,
                &free(),
            )
            .unwrap()
            .name
    };
    let first = keep("one", "a");
    let other = keep("two", "b");
    let path = folder.file("history.swbpipe");
    project.save(&path, &model, &free()).unwrap();
    let second = keep("one", "c");
    let third = keep("one", "d");
    assert_eq!(
        project.run_names("one", 0, 2, &free()).unwrap(),
        (vec![first.clone(), second.clone()], true)
    );
    assert_eq!(
        project.run_names("one", 1, 2, &free()).unwrap(),
        (vec![second, third], false)
    );
    assert_eq!(
        project.run_names("two", 0, 1, &free()).unwrap(),
        (vec![other.clone()], false)
    );
    assert_eq!(
        project.run_names("one", 3, 1, &free()).unwrap(),
        (vec![], false)
    );
    assert!(matches!(
        project.run_names("one", 0, 2, &Pool::of(0)),
        Err(ProjectError::Memory { .. })
    ));
    drop(project);

    damage(
        &path,
        "UPDATE evaluation SET value=17.0 WHERE entry=1 AND ordinal=0",
    );
    let opened = Project::open(&path, &free()).unwrap().project;
    assert_eq!(opened.runs(&free()).unwrap().len(), 2);
    assert!(matches!(
        opened.with_run(&first, &free(), |_| panic!("exposed damaged run")),
        Err(ProjectError::Damaged(_))
    ));
    let pool = free();
    opened
        .with_run(&other, &pool, |h| {
            assert!(pool.now() > 0);
            assert_eq!(h.name, other);
            assert_eq!(
                opened.run_page(&h.name, 0, 1, &pool).unwrap().evaluations,
                evaluations()[..1]
            );
        })
        .unwrap();
    assert_eq!(pool.now(), 0);
    assert!(matches!(
        opened.with_run(&other, &Pool::of(0), |_| panic!("unmetered read")),
        Err(ProjectError::Memory { .. })
    ));
}

#[test]
fn a_changed_association_or_identity_cannot_hide_a_run_even_off_the_requested_page() {
    let folder = Folder::new();
    let project = Project::new().unwrap();
    let model = Model::from_records(support::complete()).unwrap();
    let other = support::history::changed(&model, 4.);
    for (name, state) in [("one", &model), ("two", &other), ("three", &model)] {
        record(&project, state, name, &rows(1.0));
    }
    let mut names = Vec::new();
    for content in ["a", "b", "c"] {
        let input = Run {
            source: saved(content),
            ..run()
        };
        names.push(
            project
                .record_run(
                    &input,
                    || evaluations().into_iter(),
                    &model.state_id(),
                    "one",
                    &free(),
                )
                .unwrap()
                .name,
        );
    }
    let path = folder.file("source.swbpipe");
    project.save(&path, &model, &free()).unwrap();
    drop(project);
    let opened = Project::open(&path, &free()).unwrap().project;
    assert_eq!(
        opened.run_names("one", 0, 3, &free()).unwrap(),
        (names, false)
    );
    assert_eq!(
        opened.run_names("two", 0, 1, &free()).unwrap(),
        (vec![], false)
    );
    drop(opened);
    let copy = folder.file("altered.swbpipe");
    for change in [
        "UPDATE entry SET solve=2 WHERE id=2",
        "UPDATE entry SET solve=3 WHERE id=2",
        "UPDATE entry SET state=2 WHERE id=2",
        "UPDATE entry SET solve=NULL WHERE id=2",
        "UPDATE entry SET state=NULL WHERE id=2",
        "UPDATE entry SET solve=2, state=2 WHERE id=2",
        "UPDATE entry SET solve=99 WHERE id=2",
        "UPDATE entry SET kind='import' WHERE id=2",
        "UPDATE entry SET kind='unknown' WHERE id=2",
        "UPDATE entry SET name=lower(hex(zeroblob(32))) WHERE id=2",
        "UPDATE entry SET name='renamed' WHERE id=2",
        "UPDATE entry SET digest='wrong' WHERE id=2",
        "UPDATE entry SET recorded=hex(zeroblob(32768)) WHERE id=2",
        "UPDATE entry SET body='' WHERE id=2",
        "DELETE FROM entry WHERE id=2",
    ] {
        std::fs::copy(&path, &copy).unwrap();
        damage(&copy, change);
        let opened = Project::open(&copy, &free()).unwrap().project;
        for (solve, offset) in [("one", 0), ("one", 2), ("two", 0)] {
            let result = opened.run_names(solve, offset, 1, &free());
            assert!(
                matches!(result, Err(ProjectError::Damaged(_))),
                "{change}, {solve}, {offset}: {result:?}"
            );
        }
    }
    std::fs::copy(&path, &copy).unwrap();
    damage(&copy, "UPDATE entry SET id=9 WHERE id=2");
    assert!(matches!(
        Project::open(&copy, &free()),
        Err(ProjectError::Damaged(_))
    ));
}

#[test]
fn an_unrelated_large_run_and_exchange_records_do_not_require_a_larger_page_grant() {
    use std::time::Instant;
    use support::exchange::{export, import, value};
    let folder = Folder::new();
    let project = Project::new().unwrap();
    let model = Model::from_records(support::complete()).unwrap();
    for solve in ["one", "two"] {
        record(&project, &model, solve, &rows(1.0));
    }
    let keep = |input: &Run, solve| {
        project
            .record_run(
                input,
                || evaluations().into_iter(),
                &model.state_id(),
                solve,
                &free(),
            )
            .unwrap()
            .name
    };
    let name = keep(&run(), "one");
    let small_path = folder.file("small.swbpipe");
    project.save(&small_path, &model, &free()).unwrap();
    let small_project = Project::open(&small_path, &free()).unwrap().project;
    let pool = free();
    let start = Instant::now();
    assert_eq!(
        small_project.run_names("one", 0, 1, &pool).unwrap(),
        (vec![name.clone()], false)
    );
    let small = start.elapsed();
    let mut large = run();
    large.pack = "x".repeat(2 * 1024 * 1024);
    keep(&large, "two");
    let mut large_import = import("results.txt");
    let swbpipe_project_store::Entry::Import(entry) = &mut large_import else {
        unreachable!()
    };
    entry.unread.push("y".repeat(1024 * 1024));
    project
        .record_entry(
            &"f".repeat(64),
            &large_import,
            None,
            None,
            &[value(7., "A", None)],
            &free(),
        )
        .unwrap();
    project
        .record_entry(
            "export",
            &export("model.json", "+Z"),
            Some(&model.state_id()),
            Some("one"),
            &[],
            &free(),
        )
        .unwrap();
    let path = folder.file("large.swbpipe");
    project.save(&path, &model, &free()).unwrap();
    drop(project);
    let before = std::fs::read(&path).unwrap();
    let project = Project::open(&path, &free()).unwrap().project;
    let bounded = Pool::of(pool.most());
    let start = Instant::now();
    assert_eq!(
        project.run_names("one", 0, 1, &bounded).unwrap(),
        (vec![name], false)
    );
    eprintln!(
        "lookup small {small:?}, with unrelated 2 MiB head and 1 MiB import {:?}, peak grant {} bytes",
        start.elapsed(),
        bounded.most()
    );
    assert_eq!(bounded.now(), 0);
    assert_eq!(std::fs::read(&path).unwrap(), before);
    assert_eq!(folder.names(), ["large.swbpipe", "small.swbpipe"]);
}

#[test]
fn an_exchange_record_cannot_own_an_evaluation() {
    let folder = Folder::new();
    let model = Model::from_records(support::complete()).unwrap();
    let project = Project::new().unwrap();
    record(&project, &model, "one", &rows(1.0));
    let state = model.state_id();
    let name = project
        .record_run(&run(), || evaluations().into_iter(), &state, "one", &free())
        .unwrap()
        .name;
    let import = support::exchange::import("trial.txt");
    let add_import = |p: &Project, key: &str| {
        p.record_entry(key, &import, Some(&state), Some("one"), &[], &free())
    };
    assert!(matches!(
        add_import(&project, &name),
        Err(ProjectError::Fixed(_))
    ));
    add_import(&project, "saved").unwrap();
    let empty = project
        .record_run(&run(), std::iter::empty, &state, "one", &free())
        .unwrap()
        .name;
    let path = folder.file("original.swbpipe");
    project.save(&path, &model, &free()).unwrap();
    drop(project);

    let original = Project::open(&path, &free()).unwrap().project;
    add_import(&original, "overlay").unwrap();
    assert_eq!(
        original.run_names("one", 0, 2, &free()).unwrap(),
        (vec![name.clone(), empty], false)
    );
    for key in ["saved", "overlay"] {
        assert_eq!(original.entry(key, &free()).unwrap().0, import);
    }
    drop(original);

    let copy = folder.file("altered.swbpipe");
    for body in [
        r#"{"format":"x"}"#.to_owned(),
        serde_json::to_string(&import).unwrap(),
    ] {
        std::fs::copy(&path, &copy).unwrap();
        damage(
            &copy,
            &format!("UPDATE entry SET kind='import', body='{body}' WHERE id=1"),
        );
        let before = std::fs::read(&copy).unwrap();
        let opened = Project::open(&copy, &free()).unwrap().project;
        assert!(matches!(
            opened.entry(&name, &free()),
            Err(ProjectError::Damaged(_))
        ));
        assert_eq!(opened.entry("saved", &free()).unwrap().0, import);
        let result = opened.run_names("one", 0, 1, &free());
        assert!(
            matches!(result, Err(ProjectError::Damaged(_))),
            "{result:?}"
        );
        assert_eq!(std::fs::read(&copy).unwrap(), before);
    }

    std::fs::copy(&path, &copy).unwrap();
    damage(&copy, "UPDATE entry SET kind='import' WHERE id=3");
    let opened = Project::open(&copy, &free()).unwrap().project;
    assert!(matches!(
        opened.run_names("one", 0, 1, &free()),
        Err(ProjectError::Damaged(_))
    ));
}
