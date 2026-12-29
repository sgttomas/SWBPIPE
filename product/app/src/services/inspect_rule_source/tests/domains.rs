use super::*;
use swbpipe_libraries::Library;
use swbpipe_model_records::model::Origin;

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
        ("NUL version", Some("v\0"), "Finch", Some("Test"), "refused"),
        (
            "NUL record",
            Some("3"),
            "Finch\0",
            Some("Test"),
            "unreadable",
        ),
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
        assert_eq!(status, accepted, "{case}");
        if case == "NUL version" {
            let failure = Library::read("stock.json", &bytes).unwrap_err();
            assert_eq!(failure.name, "stock.json");
            assert_eq!(failure.reason, "The library version cannot contain NUL");
            assert_eq!(
                answer.as_ref().unwrap_err(),
                "Cannot read stock.json. The library version cannot contain NUL"
            );
        }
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
                let library = Library::read("stock.json", &bytes).unwrap();
                assert!(library.records().is_empty() && library.origin(record).is_none());
                if case == "NUL record" {
                    assert_eq!(
                        value["unreadable"][0],
                        json!({"name":record,"reason":"A library record name cannot contain NUL"})
                    );
                    assert!(library.origin("Finch").is_none());
                }
            }
        }
        assert_eq!(fs::read(&path).unwrap(), bytes);
        assert_eq!(pool.reserved_total(), 0);
    }
}

#[test]
fn a_mixed_choice_keeps_only_the_valid_origin_bound_to_the_entire_file() {
    let pool = MemoryPool::new(ScriptedHost::normal());
    let desktop = session(pool.clone());
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/library-identity.json");
    let bytes = fs::read(&path).unwrap();
    let digest = sha256_hex(&bytes);
    let library = Library::read("library-identity.json", &bytes).unwrap();
    assert_eq!(library.records().len(), 1);
    assert_eq!(library.unreadable()[0].name, "Fi\0nch");
    assert!(library.origin("Fi\0nch").is_none());
    assert_eq!(
        library.origin("Finch"),
        Some(Origin::Library {
            file: "library-identity.json".into(),
            version: "release 7".into(),
            record: "Finch".into(),
            content_sha256: digest.clone()
        })
    );
    let reply = desktop
        .window_with_dialog("open_library", &packet(json!({})), &|_| {
            Ok(Some(path.clone()))
        })
        .unwrap();
    let wire = reply.body().unwrap().deserialize::<Value>().unwrap();
    assert_eq!(wire["content_sha256"], digest);
    assert_eq!(wire["unreadable"][0]["name"], "Fi\0nch");
    assert_eq!(wire["records"].as_array().unwrap().len(), 1);
    assert_eq!(wire["records"][0]["name"], "Finch");
    assert_eq!(wire["records"][0]["values"][0]["source"], "Gauge\0E");
    assert_eq!(fs::read(path).unwrap(), bytes);
    assert_eq!(pool.reserved_total(), 0);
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
        assert_eq!(pack_file::decode("limits.json", &bytes).is_ok(), accepted);
        assert_eq!(answer.is_ok(), accepted);
        if let Ok(value) = answer {
            assert_eq!(value["name"], name);
            assert_eq!(value["version"], label.unwrap_or_default());
            assert_eq!(value["content_sha256"], sha256_hex(&bytes));
        }
        assert_eq!(pool.reserved_total(), 0);
    }
}

#[test]
fn a_pack_local_id_and_a_recorded_check_id_have_different_nul_rules() {
    let pool = MemoryPool::new(ScriptedHost::normal());
    let desktop = session(pool.clone());
    let folder = Folder::new();
    let path = folder.0.join("limits.json");
    let inspect =
        || desktop.window_with_dialog(COMMAND, &packet(json!({})), &|_| Ok(Some(path.clone())));
    let mut file: Value = serde_json::from_slice(DEMO).unwrap();
    file["swbpipe_rule_pack_v1"]["metadata"]["rule_pack_id"] = json!("pack\0id");
    let bytes = serde_json::to_vec(&file).unwrap();
    fs::write(&path, &bytes).unwrap();
    assert_eq!(inspect().unwrap()["content_sha256"], sha256_hex(&bytes));
    file["swbpipe_rule_pack_v1"]["check_definitions"][0]["check_id"] = json!("bad\0check");
    let bytes = serde_json::to_vec(&file).unwrap();
    fs::write(&path, &bytes).unwrap();
    let problem = pack_file::decode("limits.json", &bytes).unwrap_err();
    assert_eq!(
        problem.entries,
        [r#"check_definitions[0].check_id "bad\0check" (remove NUL)"#]
    );
    assert_eq!(inspect().unwrap_err(), REFUSED);
    assert_eq!(fs::read(path).unwrap(), bytes);
    assert_eq!(pool.reserved_total(), 0);
}
