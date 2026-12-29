use serde_json::json;
use std::collections::BTreeSet;
use swbpipe_libraries::{Library, LibraryKind};
use swbpipe_model_records::{
    document_validator::{LIBRARY_KINDS, PROVENANCE_RECORD_FIELDS},
    model::{Model, Origin},
};

#[test]
fn historical_import_provenance_matches_the_record_validator() {
    // Why: P-34a's historical import required these seven fields. IF-11 quantities carry a source note.
    assert_eq!(
        PROVENANCE_RECORD_FIELDS,
        [
            "source_name",
            "source_location",
            "source_license",
            "contributor",
            "contributor_certification",
            "redistribution_status",
            "review_status",
        ]
    );
}

#[test]
fn library_vocabulary_matches_the_record_validator() {
    let bytes = br#"{"version":"trial","records":{
        "Alder":{"kind":"material","values":{"elastic_modulus":{"value":147,"unit":"GPa","source":"Invented A"}}},
        "Finch":{"kind":"section","values":{"wall_thickness":{"value":0.25,"unit":"in","source":"Invented B"}}},
        "Reed":{"kind":"component","family":"bend","values":{"radius":{"value":153,"unit":"mm","source":"Invented C"}}},
        "Sora":{"kind":"hanger","family":"variable_spring_hanger","values":{"cold_load":{"value":875,"unit":"N","source":"Invented D"}}},
        "Unknown":{"kind":"support","family":"variable_spring_hanger","values":{"cold_load":{"value":875,"unit":"N","source":"Invented E"}}}
    }}"#;
    let library = Library::read("Trial.json", bytes).unwrap();
    assert_eq!(library.unreadable().len(), 1);
    assert_eq!(library.unreadable()[0].name, "Unknown");
    assert_eq!(library.unreadable()[0].reason, "Missing or unknown library kind");
    assert!(library.origin("Unknown").is_none());
    assert_eq!(LibraryKind::from_token("support"), None);

    let mut kinds = BTreeSet::new();
    let person = json!({"author":"person","origin":{"kind":"entered"},"pending":false});
    for (name, record) in library.records() {
        let (kind, field) = match record.kind {
            LibraryKind::Material => ("material", "elastic_modulus"),
            LibraryKind::Section => ("section", "wall_thickness"),
            LibraryKind::Component => ("bend", "radius"),
            LibraryKind::Hanger => ("support", "cold_load"),
        };
        let token = record.kind.token();
        assert!(kinds.insert(token));
        assert_eq!(LibraryKind::from_token(token), Some(record.kind));
        let q = &record.values[field];
        let origin = library.origin(name).unwrap();
        assert_eq!(
            origin,
            Origin::Library {
                file: "Trial.json".into(),
                version: "trial".into(),
                record: name.clone(),
                content_sha256: open_pipe_stress_operation_applier::sha256_hex(
                    std::str::from_utf8(bytes).unwrap()
                ),
            }
        );
        let entry = json!({"value":{"value":q.value,"unit":q.unit},
            "source":{"author":"person","origin":origin,"pending":false,"note":q.source}});
        let document = json!({
            "schema_version":"1.0.0",
            "project":{"id":"project","kind":"project","source":person,"fields":{}},
            "records":[{"id":name,"kind":kind,"source":person,"fields":{(field):{"entered":entry}}}]
        });
        let model = Model::open(&document.to_string()).unwrap();
        let reopened = Model::open(model.stored()).unwrap();
        let row = reopened.get(name).unwrap();
        let source = &row.fields[field].entered.as_ref().unwrap().source;
        assert_eq!(source.origin, origin);
        assert_eq!(source.note.as_deref(), Some(q.source.as_str()));
        let value = row.quantity(field).unwrap();
        assert_eq!(value.value.to_bits(), q.value.to_bits());
        assert_eq!(value.unit, q.unit);
    }
    assert_eq!(kinds.len(), LIBRARY_KINDS.len());
    for kind in LIBRARY_KINDS {
        assert!(kinds.remove(kind), "{kind}");
        assert_eq!(
            LibraryKind::from_token(kind).map(LibraryKind::token),
            Some(kind)
        );
    }
    assert!(kinds.is_empty());
}
