use super::*;

#[test]
fn personally_chosen_library_preserves_the_readers_strings() {
    let pool = MemoryPool::new(ScriptedHost::normal());
    let desktop = session(pool.clone());
    let raw = packet(json!({}));
    let folder = Folder::new();
    let path = folder.0.join("stock.json");
    let mut previous = None;
    for (case, version, record, source, accepted) in [
        ("normal", Some("3"), "Finch", Some("Test"), "record"),
        ("same labels", Some("3"), "Finch", Some("Test "), "record"),
        ("version omitted", None, "Finch", Some("Test"), "refused"),
        ("empty version", Some(""), "Finch", Some("Test"), "refused"),
        (
            "blank version",
            Some("\u{85}"),
            "Finch",
            Some("Test"),
            "refused",
        ),
        (
            "blank record",
            Some("3"),
            "\u{85}",
            Some("Test"),
            "unreadable",
        ),
        (
            "padded record",
            Some("3"),
            "\u{85}Finch",
            Some("Test"),
            "unreadable",
        ),
        (
            "blank source",
            Some("3"),
            "Finch",
            Some("\u{85}"),
            "unreadable",
        ),
        ("missing source", Some("3"), "Finch", None, "unreadable"),
        (
            "FEFF",
            Some("\u{feff}"),
            "\u{feff}",
            Some("\u{feff}"),
            "record",
        ),
        (
            "mixed",
            Some("\u{85}3 "),
            "Finch",
            Some(" \u{85}\u{feff} "),
            "record",
        ),
        ("NUL version", Some("v\0"), "Finch", Some("Test"), "record"),
        ("NUL record", Some("3"), "Finch\0", Some("Test"), "record"),
        ("NUL source", Some("3"), "Finch", Some("\0"), "record"),
    ] {
        let mut quantity = json!({"value":0.25,"unit":"in"});
        if let Some(note) = source {
            quantity["source"] = json!(note);
        }
        let mut lib =
            json!({"records":{(record):{"kind":"section","values":{"wall_thickness":quantity}}}});
        if let Some(label) = version {
            lib["version"] = json!(label);
        }
        let bytes = serde_json::to_vec(&lib).unwrap();
        fs::write(&path, &bytes).unwrap();
        let answer = desktop.window_with_dialog("open_library", &raw, &|_| Ok(Some(path.clone())));
        let status = match &answer {
            Err(_) => "refused",
            Ok(value) if value["records"].as_array().unwrap().is_empty() => "unreadable",
            _ => "record",
        };
        eprintln!("library {case}: {status}");
        assert_eq!(status, accepted, "{case}");
        if let Ok(value) = answer {
            assert_eq!(value["version"], version.unwrap());
            assert_eq!(value["content_sha256"], sha256_hex(&bytes));
            if status == "record" {
                assert_eq!(value["records"][0]["name"], record);
                assert_eq!(value["records"][0]["values"][0]["source"], source.unwrap());
                let body = value
                    .clone()
                    .body()
                    .unwrap()
                    .deserialize::<Value>()
                    .unwrap();
                assert_eq!(body, value);
                if case == "same labels" {
                    assert_ne!(previous.unwrap(), value["content_sha256"]);
                }
                previous = Some(value["content_sha256"].clone());
            } else {
                assert_eq!(value["unreadable"].as_array().unwrap().len(), 1);
            }
        }
        assert_eq!(fs::read(&path).unwrap(), bytes);
        assert_eq!(pool.reserved_total(), 0);
    }
}

#[test]
fn pack_choice_accepts_only_recordable_identities() {
    let pool = MemoryPool::new(ScriptedHost::normal());
    let desktop = session(pool.clone());
    let raw = packet(json!({}));
    let folder = Folder::new();
    let file = folder.0.join("limits.json");
    for (name, label, accepted) in [
        ("Blue", None, true),
        ("Blue", Some(""), false),
        ("Blue", Some("\u{85}"), false),
        ("Blue", Some("\u{feff}"), true),
        ("Blue", Some("3\0"), false),
        ("Blue\0", Some("3"), false),
        ("\u{feff}", Some("3"), true),
        ("\u{85}", Some("3"), false),
    ] {
        let mut doc =
            json!({"grammar_version":"1.1.0","metadata":{"name":name},"check_definitions":[]});
        if let Some(v) = label {
            doc["metadata"]["rule_pack_version"] = json!(v);
        }
        let bytes = serde_json::to_vec(&json!({"swbpipe_rule_pack_v1":doc})).unwrap();
        fs::write(&file, &bytes).unwrap();
        let answer = desktop.window_with_dialog(COMMAND, &raw, &|_| Ok(Some(file.clone())));
        eprintln!(
            "IF-13 {name:?} {label:?}: reader {} receipt {}",
            pack_file::decode("limits.json", &bytes).is_ok(),
            answer.is_ok()
        );
        assert_eq!(answer.is_ok(), accepted);
        if let Ok(value) = answer {
            assert_eq!(value["name"], name);
            assert_eq!(value["version"], label.unwrap_or_default());
            assert_eq!(value["content_sha256"], sha256_hex(&bytes));
        }
        assert_eq!(pool.reserved_total(), 0);
    }
}
