//! A rewrite before the page copy must not supply any pages to Save As.
pub mod support;

use std::{cell::Cell, fs, io::Write, os::unix::fs::MetadataExt, path::Path, rc::Rc};
use support::{
    below::{after_row, forget_connections, pages_fetched, saved_reads, watch},
    history::{Folder, free},
};
use swbpipe_model_records::model::Model;
use swbpipe_project_store::{Annotation, Project, ProjectError};

const NOTE: usize = 2 * 1024 * 1024;

fn labels(project: &Project) -> (String, String) {
    let history = project.history(&free()).unwrap();
    assert_eq!(history.len(), 4);
    (
        history[0].label.name.clone(),
        history[2].label.notes[NOTE..].to_owned(),
    )
}

fn seed(path: &Path, models: &[Model], tag: &str, current: usize) -> Vec<u8> {
    let project = Project::new().unwrap();
    for (i, model) in models.iter().enumerate() {
        let state = project.record_state(model, &free()).unwrap();
        let label = if i == 0 || i == 3 {
            Annotation {
                name: tag.into(),
                ..Default::default()
            }
        } else {
            // Why: These labels span the cache and force a second backup step at the default page size.
            Annotation {
                name: "spacer".into(),
                notes: "p".repeat(NOTE) + tag,
                ..Default::default()
            }
        };
        project.label_state(&state, &label, &free()).unwrap();
    }
    project.save(path, &models[current], &free()).unwrap();
    drop(project);
    let opened = Project::open(path, &free()).unwrap();
    assert_eq!(opened.model.stored(), models[current].stored());
    assert_eq!(labels(&opened.project), (tag.into(), tag.into()));
    for model in models {
        assert_eq!(
            opened
                .project
                .model(&model.state_id(), &free())
                .unwrap()
                .stored(),
            model.stored()
        );
    }
    fs::read(path).unwrap()
}

#[derive(Clone, Copy, Debug)]
enum When {
    Price,
    Copy,
    Occupied,
    Copied,
    Reopen,
    Stable,
}

#[test]
fn save_as_stops_before_copying_a_rewritten_source() {
    watch();
    saved_reads();
    const MODEL: &str = r#"{"schema_version":"1.0.0","project":{"id":"trial","kind":"project","fields":{},"source":{"origin":{"kind":"entered"},"author":"person","pending":false}},"records":[]}"#;
    let mut models: Vec<_> = (0..4)
        .map(|i| Model::open(&MODEL.replace("trial", &format!("trial{i:03}"))).unwrap())
        .collect();
    models.sort_by_key(Model::state_id);
    let seeds = Folder::new();
    let a = seed(&seeds.file("first"), &models, "OLD", 0);
    let b = seed(&seeds.file("second"), &models, "NEW", 3);
    assert_ne!(a, b);
    let mut failures = Vec::new();
    for moved in [false, true] {
        let mut before_copy = None;
        for when in [
            When::Price,
            When::Copy,
            When::Occupied,
            When::Copied,
            When::Reopen,
            When::Stable,
        ] {
            let folder = Folder::new();
            let path = folder.file("source");
            let destination = folder.file("destination");
            fs::write(&path, &a).unwrap();
            let inode = path.metadata().unwrap().ino();
            forget_connections();
            let held = free();
            let opened = Project::open(&path, &held).unwrap();
            let origin = if moved {
                let other = folder.file("moved");
                fs::rename(&path, &other).unwrap();
                fs::write(&path, b"unrelated new occupant").unwrap();
                other
            } else {
                path.clone()
            };
            let project = &opened.project;
            assert_eq!(
                project
                    .model(&models[0].state_id(), &free())
                    .unwrap()
                    .stored(),
                models[0].stored()
            );
            project
                .label_state(
                    &models[1].state_id(),
                    &Annotation {
                        name: "local".into(),
                        ..Default::default()
                    },
                    &held,
                )
                .unwrap();
            let retained = held.now();
            let mut names = folder.names();
            let claim = Rc::new(Cell::new(None));
            let sql = match when {
                When::Price => "FROM saved.annotation",
                When::Copy | When::Occupied => "PRAGMA journal_mode",
                When::Copied => "SELECT ifnull(max(id), 0) + 1 FROM target.save",
                When::Reopen => "SELECT model FROM saved.state",
                When::Stable => {
                    let saved = project.save(&destination, &opened.model, &free()).unwrap();
                    assert!(!saved.replaced);
                    let check = Project::open(&destination, &free()).unwrap();
                    assert_eq!(check.model.stored(), models[0].stored());
                    assert_eq!(labels(&check.project), ("OLD".into(), "OLD".into()));
                    assert_eq!(
                        check.project.history(&free()).unwrap()[1].label.name,
                        "local"
                    );
                    assert!(fs::read(&origin).unwrap() == a);
                    if moved {
                        assert_eq!(fs::read(&path).unwrap(), b"unrelated new occupant");
                    }
                    continue;
                }
            };
            let file = origin.clone();
            let replacement = b.clone();
            let taken = claim.clone();
            let chosen = destination.clone();
            after_row(sql, 1, move || {
                // Why: An occupied name at entry would bypass the copy boundary entirely.
                if matches!(when, When::Occupied)
                    && let Ok(mut other) = fs::File::create_new(chosen)
                    && other.write_all(b"already here").is_ok()
                    && let Ok(info) = other.metadata()
                {
                    taken.set(Some(info.ino()));
                }
                let _ = fs::write(file, replacement);
                saved_reads();
            });
            let memory = free();
            let result = project.save(&destination, &opened.model, &memory);
            let later = saved_reads();
            assert!(
                matches!(result, Err(ProjectError::Rewritten)),
                "{when:?} {result:?}"
            );
            assert_eq!(memory.now(), 0);
            assert_eq!(held.now(), retained);
            if matches!(when, When::Occupied) {
                let id = claim
                    .get()
                    .expect("missed the concurrent destination claim");
                names.push("destination".to_owned());
                names.sort();
                assert_eq!(destination.metadata().unwrap().ino(), id);
                assert_eq!(fs::read(&destination).unwrap(), b"already here");
            }
            assert_eq!(folder.names(), names);
            assert_eq!(origin.metadata().unwrap().ino(), inode);
            assert!(fs::read(&origin).unwrap() == b);
            if moved {
                assert_eq!(fs::read(&path).unwrap(), b"unrelated new occupant");
            }
            // Why: The failed save retains the open source connection. Backup page reads issue no SELECT.
            let pages = pages_fetched(1);
            if matches!(when, When::Price) {
                before_copy = Some(pages);
            }
            if later != 0
                || (matches!(when, When::Copy | When::Occupied) && Some(pages) != before_copy)
            {
                failures.push((moved, when, later, pages, before_copy));
            }
            assert!(matches!(
                project.history(&free()),
                Err(ProjectError::Rewritten)
            ));
            drop(opened);
            assert_eq!(held.now(), 0);
        }
    }
    assert!(failures.is_empty(), "{failures:?}");
}
