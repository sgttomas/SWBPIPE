use std::{fs, path::PathBuf};
use swbpipe_libraries::Library;
use swbpipe_model_records::model::Origin;

struct Folder(PathBuf);

impl Drop for Folder {
    fn drop(&mut self) {
        fs::remove_dir_all(&self.0).unwrap();
    }
}

const REJECTED: &str = r#"{"version":"rev 2","records":{
  "Birch":{"kind":"section","values":{"wall_thickness":{"value":8,"unit":"N","source":"Invented sketch"}}},
  "Elm":{"kind":"material","values":{"elastic_modulus":{"value":173,"unit":"GPa","source":""}}}
}}"#;

#[test]
fn snapshot_identity_survives_rejection_of_every_row_and_replacement_on_disk() {
    let dir = std::env::temp_dir().join(format!("swb-unshared-folder-{}", std::process::id()));
    fs::create_dir(&dir).unwrap();
    let folder = Folder(dir);
    let path = folder.0.join("Trees.json");
    fs::write(&path, REJECTED).unwrap();
    let first = Library::open(&path).unwrap();
    fs::write(&path, format!("{REJECTED}\n")).unwrap();
    let spaced = Library::open(&path).unwrap();

    let repair = REJECTED
        .replace("\"N\"", "\"mm\"")
        .replace("\"\"", "\"Invented sheet\"");
    let replacement = folder.0.join("replacement.json");
    fs::write(&replacement, repair).unwrap();
    fs::rename(replacement, &path).unwrap();
    let repaired = Library::open(&path).unwrap();
    fs::remove_file(&path).unwrap();

    for (snapshot, digest) in [
        (
            &first,
            "b4300da0d23774067ff1fcc431759fc21c83667e1ba77521edffa8b9c5a0bbf8",
        ),
        (
            &spaced,
            "8461d48ee23b9253ed408e541fd6ad19ae88549ab591cacf60f9d42afec745d6",
        ),
    ] {
        assert_eq!(snapshot.file(), "Trees.json");
        assert_eq!(snapshot.version(), "rev 2");
        assert_eq!(snapshot.content_sha256(), digest);
        assert!(snapshot.records().is_empty());
        assert_eq!(snapshot.unreadable().len(), 2);
        for name in ["Birch", "Elm"] {
            assert!(snapshot.unreadable().iter().any(|issue| issue.name == name));
            assert_eq!(snapshot.origin(name), None);
        }
    }
    let digest = "97bd4d3bd0b82c6457be3eed50f43cf15a8ee019ffb00bba477e57a413788a59";
    assert_eq!(repaired.file(), "Trees.json");
    assert_eq!(repaired.version(), "rev 2");
    assert_eq!(repaired.content_sha256(), digest);
    assert!(repaired.unreadable().is_empty());
    assert_eq!(repaired.records().len(), 2);
    for name in ["Birch", "Elm"] {
        assert_eq!(
            repaired.origin(name),
            Some(Origin::Library {
                file: "Trees.json".into(),
                version: "rev 2".into(),
                content_sha256: digest.into(),
                record: name.into(),
            })
        );
    }
}
