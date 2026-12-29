//! VER-024. Compare each recorded source with an independently supplied identity.
pub mod support;
use sha2::{Digest, Sha256};
use std::{fs, path::Path};
use support::{
    history::{Folder, free, record, rows},
    runs::{amount, runs_of_like_named_packs},
};
use swbpipe_model_records::model::{Datum, Model, Origin};
use swbpipe_project_store::{
    Project, Source,
    references::{
        Choice::{self, Selected},
        Request, SourceCheck,
        Status::*,
        library_uses, stored_pack_version,
    },
};

fn digest(bytes: &[u8]) -> String {
    format!("{:x}", Sha256::digest(bytes))
}

fn insulation(file: &str, version: &str, record: &str, bytes: &[u8]) -> Origin {
    Origin::Library {
        file: file.into(),
        version: version.into(),
        content_sha256: digest(bytes),
        record: record.into(),
    }
}

fn applied(density: f64, origin: Origin) -> Model {
    let mut data = support::complete();
    let pipe = data.records.iter_mut().find(|r| r.id == "pipe").unwrap();
    let field = pipe.fields.get_mut("insulation_density").unwrap();
    let entry = field.entered.as_mut().unwrap();
    entry.source.origin = origin;
    entry.value = Datum::Quantity(amount(density, "kg/m^3"));
    Model::from_records(data).unwrap()
}

#[test]
fn a_moved_or_copied_project_keeps_the_library_value_of_each_state() {
    let original = Folder::new();
    let moved = Folder::new();
    let copy = Folder::new();
    let path = original.file("line.swbpipe");
    let project = Project::new().unwrap();
    let source = |bytes: &[u8]| insulation("stock.lib", "7", "A", bytes);
    let first = applied(12.0, source(b"A 12"));
    let next = applied(15.0, source(b"A 15"));
    project.record_state(&first, &free()).unwrap();
    project.save(&path, &next, &free()).unwrap();
    drop(project);
    let sent = moved.file("line.swbpipe");
    fs::rename(path, &sent).unwrap();
    fs::copy(&sent, copy.file("copy.swbpipe")).unwrap();

    for path in [sent, copy.file("copy.swbpipe")] {
        let before = fs::read(&path).unwrap();
        let opened = Project::open(&path, &free()).unwrap();
        assert_eq!(opened.model.stored(), next.stored());
        let project = &opened.project;
        let history = project.history(&free()).unwrap();
        assert_eq!(history.len(), 2);
        for (model, density, bytes, other) in [
            (&first, 12.0, b"A 12", b"A 15"),
            (&next, 15.0, b"A 15", b"A 12"),
        ] {
            project
                .with_model(&model.state_id(), &free(), |stored| {
                    let uses: Vec<_> = library_uses(stored).collect();
                    assert_eq!(uses.len(), 2);
                    let item = uses
                        .iter()
                        .find(|u| u.field == Some("insulation_density"))
                        .unwrap();
                    assert_eq!(item.record.id, "pipe");
                    assert_eq!(
                        item.record.quantity("insulation_density"),
                        Some(&amount(density, "kg/m^3"))
                    );
                    assert_eq!(item.source.origin, source(bytes));
                    assert_eq!(
                        item.check(Choice::Missing),
                        Missing(Request {
                            file: "stock.lib",
                            version: Some("7"),
                            content_sha256: &digest(bytes),
                        })
                    );
                    assert_eq!(item.check(Choice::Cancelled), Cancelled);
                    for wrong in [
                        source(other),
                        source(&[bytes.as_slice(), b"\n"].concat()),
                        insulation("renamed.lib", "7", "A", bytes),
                        insulation("stock.lib", "8", "A", bytes),
                        insulation("stock.lib", "7", "B", bytes),
                        Origin::Entered {},
                    ] {
                        assert_eq!(item.check(Selected(&wrong)), Different);
                    }
                    assert_eq!(item.check(Selected(&source(bytes))), Exact);
                    assert_eq!(stored.stored(), model.stored());
                })
                .unwrap();
        }
        assert_eq!(project.history(&free()).unwrap(), history);
        assert_eq!(fs::read(&path).unwrap(), before);
    }
}

#[test]
fn the_project_record_and_its_fields_have_separate_origins() {
    let mut data = support::complete();
    let from = |record| insulation("defaults.lib", "2", record, b"defaults");
    data.project.source.origin = from("project");
    let up = data.project.fields.get_mut("up").unwrap();
    up.entered.as_mut().unwrap().source.origin = from("axis");
    let model = Model::from_records(data).unwrap();
    let uses: Vec<_> = library_uses(&model).collect();
    assert_eq!(uses.len(), 4);
    for (field, row) in [(None, "project"), (Some("up"), "axis")] {
        let item = uses
            .iter()
            .find(|u| u.record.id == "project" && u.field == field)
            .unwrap();
        assert_eq!(item.check(Selected(&from(row))), Exact);
    }
    let material = uses.iter().find(|u| u.field == Some("material")).unwrap();
    assert!(material.source.pending);
}

const OLD: &[u8] = b"Plant rules 3: limit 100";
const EDIT: &[u8] = b"Plant rules 3: limit 80";

fn pack(file: &str, bytes: &[u8]) -> Source {
    Source::Saved {
        name: "Plant rules".into(),
        file: file.into(),
        version: "3".into(),
        content_sha256: digest(bytes),
    }
}

fn selected_pack(path: &Path) -> Source {
    let file = path.file_name().unwrap().to_str().unwrap();
    pack(file, &fs::read(path).unwrap())
}

fn draft(file: Option<&str>) -> Source {
    Source::Draft {
        name: "Plant rules".into(),
        version: "3".into(),
        content_sha256: digest(EDIT),
        opened_from: file.map(|name| (name.into(), digest(OLD))),
    }
}

#[test]
fn only_absence_can_produce_an_unlabelled_saved_or_working_pack() {
    for blank in ["", " ", "\t\n", "\u{85}", "3\0x"] {
        assert!(stored_pack_version(Some(blank)).is_err());
    }
    assert_eq!(stored_pack_version(Some("\u{feff}")).unwrap(), "\u{feff}");
    assert_eq!(stored_pack_version(Some(" 3 ")).unwrap(), " 3 ");

    let folder = Folder::new();
    let path = folder.file("line.swbpipe");
    let model = Model::from_records(support::complete()).unwrap();
    let project = Project::new().unwrap();
    record(&project, &model, "one", &rows(1.0));
    let bytes = b"Plant rules: limit 100";
    let source = |version| Source::Saved {
        name: "Plant rules".into(),
        file: "plant.rules".into(),
        version: stored_pack_version(version).unwrap().into(),
        content_sha256: digest(bytes),
    };
    let working = Source::Draft {
        name: "Plant rules".into(),
        version: stored_pack_version(None).unwrap().into(),
        content_sha256: digest(b"working limit 80"),
        opened_from: Some(("plant.rules".into(), digest(bytes))),
    };
    let mut names = Vec::new();
    let sources = [source(None), working];
    for ((mut run, all), origin) in runs_of_like_named_packs().into_iter().zip(&sources) {
        run.source = origin.clone();
        let kept = project
            .record_run(
                &run,
                || all.iter().cloned(),
                &model.state_id(),
                "one",
                &free(),
            )
            .unwrap();
        names.push(kept.name);
    }
    project.save(&path, &model, &free()).unwrap();
    drop(project);
    let opened = Project::open(&path, &free()).unwrap();
    let read = |i: usize| opened.project.run(&names[i], &free()).unwrap().run.source;
    let saved = read(0);
    let draft = read(1);
    assert_eq!(saved, sources[0]);
    assert_eq!(draft, sources[1]);
    assert_eq!(saved.version_label(), None);
    assert_eq!(draft.version_label(), None);
    // Why: Older files can contain malformed labels that must stay distinct from an absent label.
    let mut malformed = saved.clone();
    if let Source::Saved { version, .. } = &mut malformed {
        *version = "\u{85}".into();
    }
    assert_eq!(malformed.version_label(), Some("\u{85}"));
    assert!(stored_pack_version(malformed.version_label()).is_err());
    assert_eq!(
        malformed.check_file(Selected(&saved)),
        SourceCheck::Saved(Different)
    );
    let wanted = Request {
        file: "plant.rules",
        version: None,
        content_sha256: &digest(bytes),
    };
    assert_eq!(
        saved.check_file(Choice::Missing),
        SourceCheck::Saved(Missing(wanted))
    );
    assert_eq!(
        saved.check_file(Selected(&source(None))),
        SourceCheck::Saved(Exact)
    );
    assert_eq!(
        draft.check_file(Selected(&source(None))),
        SourceCheck::Draft {
            opened_from: Some(Exact)
        }
    );
    assert_eq!(
        saved.check_file(Selected(&source(Some("Plant rules")))),
        SourceCheck::Saved(Different)
    );
}

#[test]
fn an_identical_digest_does_not_override_the_pack_name_file_version_or_draft_status() {
    let saved = pack("plant.rules", EDIT);
    let mut renamed = saved.clone();
    let mut later = saved.clone();
    if let Source::Saved { name, .. } = &mut renamed {
        *name = "Other".into();
    }
    if let Source::Saved { version, .. } = &mut later {
        *version = "4".into();
    }
    for other in [
        renamed,
        later,
        pack("other.rules", EDIT),
        pack("plant.rules", b"Plant rules 3: limit 80\n"),
        draft(Some("plant.rules")),
    ] {
        assert_eq!(
            saved.check_file(Selected(&other)),
            SourceCheck::Saved(Different)
        );
    }
    let base = draft(Some("plant.rules"));
    for other in [
        pack("other.rules", OLD),
        pack("plant.rules", b"Plant rules 3: limit 100\n"),
        base.clone(),
    ] {
        assert_eq!(
            base.check_file(Selected(&other)),
            SourceCheck::Draft {
                opened_from: Some(Different)
            }
        );
    }
}

#[test]
fn a_replacement_file_cannot_relabel_a_run_or_turn_a_draft_into_a_saved_source() {
    let original = Folder::new();
    let offline = Folder::new();
    let path = original.file("line.swbpipe");
    let file = original.file("plant.rules");
    fs::write(&file, OLD).unwrap();
    let model = Model::from_records(support::complete()).unwrap();
    let project = Project::new().unwrap();
    record(&project, &model, "one", &rows(1.0));
    let old = digest(OLD);
    let edit = digest(EDIT);
    let missing = |file, version, content_sha256| {
        Missing(Request {
            file,
            version,
            content_sha256,
        })
    };
    let saved = SourceCheck::Saved;
    let base = |status| SourceCheck::Draft {
        opened_from: Some(status),
    };
    let never = SourceCheck::Draft { opened_from: None };
    let file_name = "plant.rules";
    let version = Some("3");
    let sources = [
        (
            pack(file_name, OLD),
            100.0,
            [
                saved(missing(file_name, version, &old)),
                saved(Cancelled),
                saved(Different),
                saved(Exact),
            ],
        ),
        (
            draft(Some(file_name)),
            80.0,
            [
                base(missing(file_name, None, &old)),
                base(Cancelled),
                base(Different),
                base(Exact),
            ],
        ),
        (
            pack(file_name, EDIT),
            80.0,
            [
                saved(missing(file_name, version, &edit)),
                saved(Cancelled),
                saved(Exact),
                saved(Different),
            ],
        ),
        (
            draft(Some("other.rules")),
            80.0,
            [
                base(missing("other.rules", None, &old)),
                base(Cancelled),
                base(Different),
                base(Different),
            ],
        ),
        (draft(None), 80.0, [never; 4]),
    ];
    let mut recorded = Vec::new();
    for ((mut run, all), (source, limit, checks)) in
        runs_of_like_named_packs().into_iter().zip(sources)
    {
        run.source = source;
        let kept = project
            .record_run(
                &run,
                || all.iter().cloned(),
                &model.state_id(),
                "one",
                &free(),
            )
            .unwrap();
        assert!(kept.new);
        recorded.push((kept.name, run, all, limit, checks));
    }
    project.save(&path, &model, &free()).unwrap();
    drop(project);
    let moved = offline.file("sent.swbpipe");
    fs::rename(path, &moved).unwrap();
    let elsewhere = Folder::new();
    let control = elsewhere.file("plant.rules");
    fs::rename(&file, &control).unwrap();
    let before = fs::read(&moved).unwrap();
    let opened = Project::open(&moved, &free()).unwrap();
    assert!(opened.missing.is_empty());
    let project = &opened.project;
    let history = project.history(&free()).unwrap();
    let heads = project.runs(&free()).unwrap();
    assert_eq!(heads.len(), 5);
    fs::write(&file, EDIT).unwrap();
    let replacement = selected_pack(&file);
    let correct = selected_pack(&control);
    let choices = [
        Choice::Missing,
        Choice::Cancelled,
        Selected(&replacement),
        Selected(&correct),
    ];
    for (name, expected, all, limit, checks) in recorded {
        let head = project.run(&name, &free()).unwrap();
        assert_eq!(head.run, expected);
        assert_eq!(
            choices.map(|choice| head.run.source.check_file(choice)),
            checks
        );
        let input = &head.run.library[0];
        assert_eq!(
            input.source.check_file(Selected(&replacement)),
            SourceCheck::Draft {
                opened_from: Some(Different)
            }
        );
        let page = project.run_page(&name, 0, 100, &free()).unwrap();
        assert_eq!(page.evaluations, all);
        let outcome = page.evaluations[0].result.as_ref().unwrap();
        assert_eq!(outcome.value, Some(amount(90.0, "MPa")));
        assert_eq!(outcome.limit, Some(amount(limit, "MPa")));
        assert_eq!(outcome.exceeds, 90.0 > limit);
    }
    assert_eq!(project.history(&free()).unwrap(), history);
    assert_eq!(project.runs(&free()).unwrap(), heads);
    assert_eq!(fs::read(&moved).unwrap(), before);
}
