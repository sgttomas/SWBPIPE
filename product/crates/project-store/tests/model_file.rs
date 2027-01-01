//! Compare every reopened record to the state held before the file was saved.
pub mod support;
use sha2::{Digest, Sha256};
use std::{
    fs,
    path::{Path, PathBuf},
    sync::Mutex,
};
use support::inventory;
use swbpipe_model_records::model::{Model, definition::MODEL};
use swbpipe_project_store::{Durability, FileError, open, save};

static SERIAL: Mutex<()> = Mutex::new(());

struct Folder(PathBuf);
impl Folder {
    fn new() -> Self {
        let mut random = [0; 16];
        getrandom::fill(&mut random).unwrap();
        let root =
            std::env::temp_dir().join(format!("File trial Δ-{:x}", u128::from_ne_bytes(random)));
        fs::create_dir(&root).unwrap();
        Self(root)
    }
}
impl Drop for Folder {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn occupied(model: &Model, path: &Path) {
    let original = fs::read(path).unwrap();
    let refused = save(path, model).unwrap_err();
    assert!(refused.to_string().contains("Save As"), "{refused}");
    let FileError::Write(error) = refused else {
        panic!("expected a save refusal")
    };
    assert_eq!(error.stage, swbpipe_project_store::Stage::Destination);
    assert_eq!(error.cause.kind(), std::io::ErrorKind::AlreadyExists);
    assert!(fs::read(path).unwrap() == original);
}

fn check_save(model: &Model, destination: &Path) -> Model {
    let original_bytes = model.stored().as_bytes();
    let state = model.state_id();
    let saved = save(destination, model).unwrap();
    assert!(!saved.replaced);
    assert_eq!(saved.durability, Durability::Synced);
    let actual = fs::read(destination).unwrap();
    assert_eq!(
        saved.file.name,
        destination.file_name().unwrap().to_str().unwrap()
    );
    assert_eq!(saved.file.bytes, original_bytes.len());
    assert_eq!(saved.file.sha256, format!("{:x}", Sha256::digest(&actual)));
    assert_eq!(saved.file.state, state);
    assert_eq!(saved.file.schema_version, MODEL.version);
    assert!(actual == original_bytes);
    let reopened = open(destination).unwrap();
    assert_eq!(reopened.file, saved.file);
    assert_eq!(reopened.model.records(), model.records());
    assert_eq!(reopened.model.state_id(), state);
    assert_eq!(reopened.model.stored(), model.stored());
    reopened.model
}

#[test]
fn every_kind_and_field_survives_under_the_chosen_name_and_identity() {
    let _lock = SERIAL.lock().unwrap();
    let dir = Folder::new();
    let path = dir.0.join("North line #93 — revised.json");
    let mut draft = support::complete();
    let fields = inventory(&draft).unwrap();
    println!(
        "Round trip of {} record kinds with {fields} fields",
        MODEL.records.len()
    );
    for (kind, definition) in &MODEL.records {
        let mut less = draft.clone();
        if kind != "project" {
            less.records.retain(|row| row.kind != *kind);
            assert_eq!(inventory(&less).unwrap_err(), format!("No {kind} record"));
        }
        for field in definition.fields.keys() {
            let mut less = draft.clone();
            for row in std::iter::once(&mut less.project).chain(&mut less.records) {
                if row.kind == *kind {
                    row.fields.remove(field);
                }
            }
            assert_eq!(
                inventory(&less).unwrap_err(),
                format!("Unfilled {kind}.{field}")
            );
        }
    }
    let new = draft.records.pop().unwrap();
    let mut old = new.clone();
    old.id = "node:00419".into();
    draft.records.push(old);
    let first = Model::from_records(draft.clone()).unwrap();
    draft.records.pop();
    draft.records.insert(0, new);
    let model = first.changed(draft).unwrap();
    assert!(model.get("node:00419").is_none());
    let after = check_save(&model, &path);
    assert_eq!(after.get("node:00739").unwrap().entered("number"), None);
    assert!(
        after.get("node:00739").unwrap().fields["number"]
            .offered
            .is_some()
    );
    assert_eq!(
        after
            .get("term")
            .unwrap()
            .quantity("factor")
            .unwrap()
            .value
            .to_bits(),
        1e80f64.to_bits()
    );
    let node = after.get("node").unwrap();
    for (key, value, unit) in [
        ("x", 9007199254740994.0, "mm"),
        ("y", -0.0, "in"),
        ("z", f64::MAX, "m"),
    ] {
        let actual = node.quantity(key).unwrap();
        assert_eq!(actual.unit, unit);
        assert_eq!(actual.value.to_bits(), value.to_bits());
    }
    let source = &after.get("pipe").unwrap();
    assert_eq!(source.kept[0].bytes, [0, 32, 65, 13, 10, 255]);
    assert!(
        source.fields["material"]
            .entered
            .as_ref()
            .unwrap()
            .source
            .pending
    );
    assert!(
        source.fields["section"]
            .entered
            .as_ref()
            .unwrap()
            .source
            .confirmation
            .is_some()
    );
    occupied(&first, &path);
    assert_eq!(fs::read_dir(dir.0.as_path()).unwrap().count(), 1);
    check_save(&first, &dir.0.join("earlier.json"));
    assert_eq!(fs::read(&path).unwrap(), model.stored().as_bytes());
    assert_eq!(fs::read_dir(dir.0.as_path()).unwrap().count(), 2);
}

#[test]
fn original_tokens_determine_integer_admission_and_file_hashes() {
    let _lock = SERIAL.lock().unwrap();
    let dir = Folder::new();
    let path = dir.0.join("my line");
    let error = open(&path).unwrap_err();
    assert!(matches!(error, FileError::Read(_)));
    assert!(error.to_string().contains("Could not read"));
    let valid = Model::from_records(support::complete()).unwrap();
    let source = valid.stored();
    assert!(source.contains("[0,32,65,13,10,255]"));
    for token in [
        "-1",
        "256",
        "255.00000000000000000001",
        "-0.000000000000000001",
        "1.000000000000000000001",
    ] {
        let invalid = source.replace("[0,32,65,13,10,255]", &format!("[0,32,65,13,10,{token}]"));
        let reason = Model::open(&invalid).unwrap_err();
        fs::write(&path, invalid).unwrap();
        let FileError::Invalid(found) = open(&path).unwrap_err() else {
            panic!("wrong diagnostic")
        };
        assert_eq!(found, reason);
    }
    let formatted = format!("  {source}\n");
    fs::write(&path, &formatted).unwrap();
    let input = open(&path).unwrap();
    assert_eq!(
        input.file.sha256,
        format!("{:x}", Sha256::digest(formatted.as_bytes()))
    );
    assert_ne!(input.file.sha256, valid.state_id());
    assert_eq!(input.file.state, valid.state_id());
    assert_eq!(input.model.stored(), source);
    occupied(&input.model, &path);
    check_save(&input.model, &dir.0.join("canonical.json"));
    assert_eq!(fs::read(&path).unwrap(), formatted.as_bytes());
}

#[test]
fn common_numeric_inputs_keep_the_earlier_bytes_and_hash_across_the_file() {
    use swbpipe_model_records::binary64::canonical_json_binary64_v1_text;
    let _lock = SERIAL.lock().unwrap();
    let dir = Folder::new();
    let vectors: serde_json::Value = serde_json::from_str(include_str!(
        "../../../../fixtures/canonical_hash/binary64_transport_vectors.json"
    ))
    .unwrap();
    let sample = r#"{"schema_version":"1.0.0","project":{"id":"model","kind":"project","fields":{},"source":{"origin":{"kind":"entered"},"author":"person","pending":false}},"records":[{"kind":"node","id":"n72","source":{"author":"person","pending":false,"origin":{"kind":"entered"}},"fields":{"x":{"entered":{"value":{"value":NUMBER,"unit":"m"},"source":{"author":"person","origin":{"kind":"entered"},"pending":false}}}}}]}"#;
    let mut checked = 0;
    for row in vectors["vectors"].as_array().unwrap() {
        let raw = sample.replace("NUMBER", row["decimal"].as_str().unwrap());
        let previous = canonical_json_binary64_v1_text(&raw).unwrap();
        let hash = format!("{:x}", Sha256::digest(previous.as_bytes()));
        let model = Model::open(&raw).unwrap();
        assert_eq!(model.stored(), previous);
        assert_eq!(model.state_id(), hash);
        let path = dir
            .0
            .join(format!("original numeric domains {checked}.json"));
        let saved = save(&path, &model).unwrap();
        assert!(!saved.replaced);
        assert_eq!(saved.file.sha256, hash);
        let after = open(&path).unwrap();
        assert_eq!(after.model.state_id(), hash);
        let value = after.model.get("n72").unwrap().quantity("x").unwrap();
        assert_eq!(
            format!("{:016x}", value.value.to_bits()),
            row["bits_hex"].as_str().unwrap()
        );
        checked += 1;
    }
    assert_eq!(checked, 26);
}

#[cfg(target_os = "macos")]
#[test]
fn cancellation_removes_staging_and_an_unreadable_parent_reports_uncertainty() {
    use std::{io, os::unix::fs::PermissionsExt};
    use swbpipe_project_store::{NewFile, Stage};

    let _lock = SERIAL.lock().unwrap();
    let dir = Folder::new();
    let old = dir.0.join("old.json");
    let new = dir.0.join("new.json");
    let original = Model::from_records(support::complete()).unwrap();
    check_save(&original, &old);
    let prior = fs::read(&old).unwrap();
    let model = support::history::changed(&original, 42.);
    let candidate = NewFile::choose(&new).unwrap();
    let aborted = candidate
        .publish(
            1024,
            |stream| -> io::Result<()> {
                stream.write_all(b"incomplete")?;
                Err(io::Error::new(io::ErrorKind::Interrupted, "cancelled"))
            },
            |_, _, _| -> io::Result<()> { panic!("cancelled data reached admission") },
        )
        .unwrap_err();
    assert_eq!(aborted.stage, Stage::Write);
    assert_eq!(aborted.cause.kind(), io::ErrorKind::Interrupted);
    assert!(aborted.cleanup.is_none());
    assert!(!new.exists());
    assert_eq!(fs::read_dir(&dir.0).unwrap().count(), 1);
    assert!(fs::read(&old).unwrap() == prior);

    // Why: Search and creation work in this private directory. A read handle for sync cannot open.
    let permissions = fs::metadata(&dir.0).unwrap().permissions();
    fs::set_permissions(&dir.0, fs::Permissions::from_mode(0o300)).unwrap();
    let answer = save(&new, &model);
    fs::set_permissions(&dir.0, permissions).unwrap();
    let saved = answer.unwrap();
    assert_eq!(saved.durability, Durability::Uncertain);
    assert!(!saved.replaced);
    assert_eq!(fs::read(&new).unwrap(), model.stored().as_bytes());
    assert_eq!(open(&new).unwrap().model.state_id(), model.state_id());
    assert!(fs::read(&old).unwrap() == prior);
    assert_eq!(fs::read_dir(&dir.0).unwrap().count(), 2);
}
