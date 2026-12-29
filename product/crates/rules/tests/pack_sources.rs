//! DEL-08-02 VER-004. Identify the saved or draft pack that gave each outcome.

mod common;

use common::*;
use open_pipe_stress_canonical_json::binary64::engineering::Canonical;
use serde_json::{Value, json};
use std::fs;
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};
use swbpipe_rules::pack_file::{FileIdentity, Origin, Pack, Source, decode, encode};
use swbpipe_rules::rule_check_runner::{Amount, Standing};
use swbpipe_rules::rule_pack_lifecycle::sha256_hex;

struct Folder(PathBuf);

impl Drop for Folder {
    fn drop(&mut self) {
        fs::remove_dir_all(&self.0).unwrap();
    }
}

fn open(path: &Path) -> Pack {
    let name = path.file_name().unwrap().to_str().unwrap();
    decode(name, &fs::read(path).unwrap()).unwrap()
}

#[test]
fn changing_only_the_limit_preserves_the_source_of_each_outcome() {
    let stamp = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_nanos();
    let root = std::env::temp_dir().join(format!("pack-sources-{}-{stamp}", std::process::id()));
    fs::create_dir(&root).unwrap();
    let folder = Folder(root);
    let file = folder.0.join("limits.json");
    let copies = folder.0.join("copies");
    fs::create_dir(&copies).unwrap();
    let copy = copies.join("limits.json");
    let other = folder.0.join("other.json");

    let model = model(vec![case("case", "A", "Blue")]);
    let results = held(&model, &[stress("A", "pipe", 90.0)]);
    let check = |pack: &Pack, input: &Value, origin: Origin, limit: f64| {
        let expected = Source {
            origin,
            name: "Invented limits".into(),
            version: Some("1.2.3".into()),
            working_sha256: Canonical::parse(&input.to_string()).unwrap().sha256(),
        };
        assert_eq!(pack.source(), &expected);
        let run = pack.evaluate(&model, &results, &[]).unwrap();
        assert_eq!(run.source, expected);
        assert_eq!(run.evaluation.rule_pack, "Invented limits");
        assert_eq!(run.evaluation.evaluations.len(), 1);
        let found = outcome(&run.evaluation.evaluations[0]);
        let mpa = |value| {
            Some(Amount {
                value,
                unit: "MPa".into(),
            })
        };
        assert_eq!(found.value, mpa(90.0));
        assert_eq!(found.limit, mpa(limit));
        assert_eq!(
            found.standing,
            if 90.0 <= limit {
                Standing::Within
            } else {
                Standing::Exceeding
            }
        );
        run.source
    };

    let rule = stress_rule("upper", 100.0, &[On::Case("A")]);
    let mut original = pack("Invented limits", vec![of_every_pipe()], &[rule]);
    original["metadata"]["rule_pack_version"] = json!("1.2.3");
    let bytes = encode(&original).unwrap();
    fs::write(&file, &bytes).unwrap();
    fs::copy(&file, &copy).unwrap();
    let identity = |file: &str, bytes: &[u8]| FileIdentity {
        file: file.to_owned(),
        sha256: sha256_hex(bytes),
    };
    let original_file = identity("limits.json", &bytes);
    let saved = open(&file);
    let before = check(
        &saved,
        &original,
        Origin::Saved(original_file.clone()),
        100.0,
    );
    assert_eq!(before.content_sha256(), original_file.sha256);

    let mut edited = original.clone();
    edited["value_slots"][0]["supplied_value"]["value"] = json!(80.0);
    let draft = saved.edited(&edited).unwrap();
    let from_original = Origin::Draft {
        opened_from: Some(original_file),
    };
    let pending = check(&draft, &edited, from_original.clone(), 80.0);
    assert_eq!(pending.content_sha256(), pending.working_sha256);
    let new = Pack::draft(&edited).unwrap();
    check(&new, &edited, Origin::Draft { opened_from: None }, 80.0);
    assert_eq!(fs::read(&file).unwrap(), bytes);

    let changed = encode(draft.document()).unwrap();
    fs::write(&file, &changed).unwrap();
    let saved_again = Origin::Saved(identity("limits.json", &changed));
    let after = check(&open(&file), &edited, saved_again.clone(), 80.0);
    assert_ne!(before.working_sha256, after.working_sha256);
    assert_eq!(pending.working_sha256, after.working_sha256);
    assert_ne!(pending, after);
    assert_eq!(
        check(&open(&copy), &original, before.origin.clone(), 100.0),
        before
    );
    assert_eq!(
        check(&saved, &original, before.origin.clone(), 100.0),
        before
    );
    check(
        &draft.edited(&original).unwrap(),
        &original,
        from_original,
        100.0,
    );

    fs::copy(&file, &other).unwrap();
    let renamed = check(
        &open(&other),
        &edited,
        Origin::Saved(identity("other.json", &changed)),
        80.0,
    );
    assert_ne!(renamed, after);
    fs::copy(&file, &copy).unwrap();
    assert_eq!(check(&open(&copy), &edited, saved_again, 80.0), after);
}

#[test]
fn whitespace_changes_the_original_file_but_not_the_working_document() {
    let document = pack(
        "Sky",
        vec![of_every_pipe()],
        &[stress_rule("top", 100.0, &[On::Case("A")])],
    );
    let bytes = encode(&document).unwrap();
    let mut spaced = bytes.clone();
    spaced.push(b'\n');
    let read = |bytes: &[u8]| decode("sky.json", bytes).unwrap();
    let (one, two) = (read(&bytes), read(&spaced));
    assert_eq!(one.source().working_sha256, two.source().working_sha256);
    assert_ne!(one.source().content_sha256(), two.source().content_sha256());
    let original = one.edited(&document).unwrap();
    let other = two.edited(&document).unwrap();
    assert_eq!(
        original.source().content_sha256(),
        other.source().content_sha256()
    );
    assert_ne!(original.source(), other.source());
    assert_ne!(original.source(), one.source());
}
