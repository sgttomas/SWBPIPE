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
