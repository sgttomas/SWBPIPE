//! A saved label and a later label must describe the same version of the open project.
pub mod support;
use std::{fs, os::unix::fs::MetadataExt, path::Path};
use support::{
    below::{after_row, saved_reads, watch},
    history::{Folder, free},
};
use swbpipe_model_records::model::Model;
use swbpipe_project_store::{Annotation, Project, ProjectError, StateHead};

fn labels(history: &[StateHead]) -> (String, String) {
    assert_eq!(history.len(), 2);
    (
        history[0].label.name.clone(),
        history[1].label.notes[16384..].to_owned(),
    )
}

fn seed(file: &Path, tag: &str) -> Vec<u8> {
    const MODEL: &str = r#"{"schema_version":"1.0.0","project":{"id":"trial","kind":"project","fields":{},"source":{"origin":{"kind":"entered"},"author":"person","pending":false}},"records":[]}"#;
    let model = Model::open(MODEL).unwrap();
    let later = Model::open(&MODEL.replace("trial", "later")).unwrap();
    let project = Project::new().unwrap();
    let first = project.record_state(&model, &free()).unwrap();
    let last = project.record_state(&later, &free()).unwrap();
    project
        .label_state(
            &first,
            &Annotation {
                name: tag.to_owned(),
                ..Default::default()
            },
            &free(),
        )
        .unwrap();
    // Why: The second label's ending and digest occupy a later SQLite page.
    project
        .label_state(
            &last,
            &Annotation {
                notes: "p".repeat(16384) + tag,
                ..Default::default()
            },
            &free(),
        )
        .unwrap();
    project.save(file, &later, &free()).unwrap();
    let checked = Project::open(file, &free()).unwrap();
    assert_eq!(checked.model.stored(), later.stored());
    assert_eq!(
        checked.project.model(&first, &free()).unwrap().stored(),
        model.stored()
    );
    assert_eq!(
        labels(&checked.project.history(&free()).unwrap()),
        (tag.to_owned(), tag.to_owned())
    );
    fs::read(file).unwrap()
}

#[test]
fn rewritten_history_cannot_reach_a_caller() {
    watch();
    saved_reads();
    let f = Folder::new();
    let a = seed(&f.file("first"), "OLD");
    let b = seed(&f.file("second"), "NEW");
    let mut failures = Vec::new();
    for nth in [1, 2] {
        for warm in [false, true] {
            for moved in [false, true] {
                for borrowed in [false, true] {
                    let dir = Folder::new();
                    let path = dir.file("source");
                    fs::write(&path, &a).unwrap();
                    let inode = path.metadata().unwrap().ino();
                    let project = Project::open(&path, &free()).unwrap().project;
                    if warm {
                        assert_eq!(
                            project.with_history(&free(), labels).unwrap(),
                            ("OLD".into(), "OLD".into())
                        );
                    }
                    let target = if moved {
                        let other = dir.file("moved");
                        fs::rename(&path, &other).unwrap();
                        fs::write(&path, b"another occupant").unwrap();
                        other
                    } else {
                        path.clone()
                    };
                    let file = target.clone();
                    let replacement = b.clone();
                    after_row("FROM saved.annotation WHERE", nth, move || {
                        let _ = fs::write(file, replacement);
                        saved_reads();
                    });
                    let memory = free();
                    let mut delivered = None;
                    let result = if borrowed {
                        project.with_history(&memory, |h| delivered = Some(labels(h)))
                    } else {
                        project
                            .history(&memory)
                            .map(|h| delivered = Some(labels(&h)))
                    };
                    let later = saved_reads();
                    assert_eq!(memory.now(), 0);
                    assert_eq!(target.metadata().unwrap().ino(), inode);
                    assert!(fs::read(&target).unwrap() == b);
                    if moved {
                        assert_eq!(fs::read(&path).unwrap(), b"another occupant");
                    }
                    assert!(matches!(
                        project.history(&free()),
                        Err(ProjectError::Rewritten)
                    ));
                    if !matches!(result, Err(ProjectError::Rewritten))
                        || delivered.is_some()
                        || later != 0
                    {
                        failures.push((nth, warm, moved, borrowed, result, delivered, later));
                    }
                }
            }
        }
    }
    assert!(failures.is_empty(), "{failures:?}");
}
