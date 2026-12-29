//! Invented libraries written independently of the reader and the model catalogue.
use serde_json::{Value, json};
use std::fs;
use std::path::PathBuf;
use swbpipe_libraries::{Library, LibraryKind, Record};
use swbpipe_model_records::model::{Model, Origin};
use swbpipe_units::Dimension;

struct Folder(PathBuf);

impl Folder {
    fn new(case: &str) -> Self {
        let path = std::env::temp_dir().join(format!("swb-library-{}-{case}", std::process::id()));
        fs::create_dir(&path).unwrap();
        Self(path)
    }
}

impl Drop for Folder {
    fn drop(&mut self) {
        fs::remove_dir_all(&self.0).unwrap();
    }
}

fn q(value: f64, unit: &str, source: &str) -> Value {
    json!({"value":value,"unit":unit,"source":format!("Invented {source}")})
}

fn examples() -> Value {
    json!({
        "version":"trial-7",
        "records":{
            "Larch":{"kind":"material","values":{
                "elastic_modulus":q(147.5,"GPa","coupon A"),
                "shear_modulus":q(56.25,"GPa","coupon B")}},
            "Reed":{"kind":"material","values":{"elastic_modulus":q(18500.0,"ksi","coupon C")}},
            "Finch":{"kind":"section","values":{
                "outside_diameter":q(138.5,"mm","sketch D"),
                "wall_thickness":q(0.25,"in","sketch D")}},
            "Osprey":{"kind":"section","values":{
                "outside_diameter":q(8.125,"in","sketch E"),
                "wall_thickness":q(7.75,"mm","gauge F")}},
            "Alder":{"kind":"component","family":"bend","values":{
                "radius":q(171.25,"mm","sketch G"),
                "flexibility_in_plane":q(1.375,"1","study H"),
                "flexibility_out_of_plane":q(1.625,"1","study J")}},
            "Willow":{"kind":"component","family":"valve","values":{
                "linear_stiffness":q(437.5,"lbf/in","trial K")}},
            "Plover":{"kind":"hanger","family":"variable_spring_hanger","values":{
                "cold_load":q(875.0,"N","trial L"),
                "travel_range":q(23.75,"mm","travel M"),
                "spring_stiffness":{"value":7100.0,"unit":"N/m","dof":"UY","source":"Invented spring M"},
                "variation_limit":q(0.1875,"1","limit N")}},
            "Sora":{"kind":"hanger","family":"constant_effort_support","values":{
                "constant_load":q(231.5,"lbf","trial P"),
                "movement_limit":q(1.375,"in","travel Q"),
                "working_load_minimum":q(201.0,"lbf","range R"),
                "working_load_maximum":q(240.0,"lbf","range S")}}
        }
    })
}

fn compare(name: &str, expected: &Value, actual: &Record) {
    assert_eq!(actual.kind.token(), expected["kind"], "{name}");
    assert_eq!(
        actual.family.as_deref(),
        expected["family"].as_str(),
        "{name}"
    );
    let fields = expected["values"].as_object().unwrap();
    assert_eq!(actual.values.len(), fields.len(), "{name}");
    for (field, value) in fields {
        let got = actual
            .values
            .get(field)
            .unwrap_or_else(|| panic!("{name}.{field}"));
        assert_eq!(
            got.value.to_bits(),
            value["value"].as_f64().unwrap().to_bits(),
            "{name}.{field}"
        );
        assert_eq!(got.unit, value["unit"], "{name}.{field}");
        assert_eq!(got.source, value["source"], "{name}.{field}");
        assert_eq!(got.dof.as_deref(), value["dof"].as_str(), "{name}.{field}");
    }
}

#[test]
fn quantities_borrow_the_entered_field_with_its_schema_dimension() {
    let mut data = examples();
    let rows = &mut data["records"];
    rows["Larch"]["values"]["datum_temperature"] = q(20., "C", "datum");
    rows["Finch"]["values"]["mill_tolerance"] = q(0.1, "1", "fraction");
    rows["Osprey"]["values"]["mill_tolerance"] = q(1., "mm", "length");
    rows["Alder"]["values"]["component_weight"] = q(3., "kg", "mass");
    rows["Willow"]["values"]["component_weight"] = q(24., "N", "force");
    rows["Alder"]["values"]["entered_weight"] = q(2., "kg/m", "linear mass");
    rows["Willow"]["values"]["entered_weight"] = q(12., "N/m", "linear force");
    let library = Library::read("trial.json", data.to_string().as_bytes()).unwrap();
    assert!(
        library.unreadable().is_empty(),
        "{:?}",
        library.unreadable()
    );
    for (name, field, expected) in [
        ("Larch", "datum_temperature", Dimension::Temperature),
        ("Finch", "mill_tolerance", Dimension::Dimensionless),
        ("Osprey", "mill_tolerance", Dimension::Length),
        ("Alder", "component_weight", Dimension::Mass),
        ("Willow", "component_weight", Dimension::Force),
        ("Alder", "entered_weight", Dimension::MassPerLength),
        ("Willow", "entered_weight", Dimension::ForcePerLength),
        ("Plover", "spring_stiffness", Dimension::LinearStiffness),
    ] {
        let record = &library.records()[name];
        let (value, dimension) = record.quantity(field).unwrap();
        assert!(std::ptr::eq(value, &record.values[field]));
        assert_eq!(dimension, expected, "{name}.{field}");
    }
}

#[test]
fn a_constructed_record_cannot_borrow_a_dimension_from_an_unrelated_schema() {
    let mut record = Record {
        kind: LibraryKind::Component,
        family: Some("bend".into()),
        values: serde_json::from_value(json!({"radius":q(1., "mm", "bend")})).unwrap(),
    };
    assert!(record.quantity("radius").is_some());
    assert!(record.quantity("Radius").is_none());
    for family in [None, Some("missing"), Some("section"), Some("valve")] {
        record.family = family.map(str::to_owned);
        assert!(record.quantity("radius").is_none());
    }
    record.family = Some("bend".into());
    record.values.get_mut("radius").unwrap().unit = "invented".into();
    assert!(record.quantity("radius").is_none());
    record.kind = LibraryKind::Hanger;
    record.values = serde_json::from_value(json!({"cold_load":q(20., "N", "trial")})).unwrap();
    assert!(record.quantity("cold_load").is_none());
}

#[test]
fn reads_two_records_of_every_kind_with_sources_on_the_individual_quantities() {
    let folder = Folder::new("kinds");
    let path = folder.0.join("Examples.json");
    let definition = examples();
    let records = definition["records"].as_object().unwrap();
    for (token, kind) in [
        ("material", LibraryKind::Material),
        ("section", LibraryKind::Section),
        ("component", LibraryKind::Component),
        ("hanger", LibraryKind::Hanger),
    ] {
        assert_eq!(
            records.values().filter(|r| r["kind"] == token).count(),
            2,
            "{token}"
        );
        assert_eq!(LibraryKind::from_token(token), Some(kind), "{token}");
    }
    fs::write(&path, definition.to_string()).unwrap();
    let opened = Library::open(&path).unwrap();
    assert_eq!(opened.unreadable(), []);
    assert_eq!(opened.records().len(), records.len());
    for (name, expected) in records {
        compare(
            name,
            expected,
            opened
                .records()
                .get(name)
                .unwrap_or_else(|| panic!("{name}")),
        );
    }
}

#[test]
fn lists_the_defective_record_then_reads_the_repair_without_changing_the_open_model() {
    let source = json!({"origin":{"kind":"entered"},"author":"person","pending":false});
    let model = Model::open(
        &json!({
            "schema_version":"1.0.0",
            "project":{"id":"project:A","kind":"project","source":source,"fields":{}},
            "records":[{"id":"section:A","kind":"section","source":source,"fields":{
                "wall_thickness":{"entered":{"value":{"value":8,"unit":"mm"},"source":source}}
            }}]
        })
        .to_string(),
    )
    .unwrap();
    let before = model.stored().to_owned();
    let folder = Folder::new("repair");
    let path = folder.0.join("My sections.json");
    let mut definition = examples();
    definition["records"]["Osprey"]["values"]["wall_thickness"]["unit"] = json!("N");
    fs::write(&path, definition.to_string()).unwrap();
    let partial = Library::open(&path).unwrap();
    assert_eq!(model.stored(), before);
    assert_eq!(partial.unreadable().len(), 1);
    assert_eq!(partial.unreadable()[0].name, "Osprey");
    assert!(partial.unreadable()[0].reason.contains("wall_thickness"));
    assert!(!partial.records().contains_key("Osprey"));
    assert!(partial.origin("Osprey").is_none());
    assert_eq!(partial.records().len(), 7);
    definition["records"]["Osprey"]["values"]["wall_thickness"]["unit"] = json!("mm");
    fs::write(&path, definition.to_string()).unwrap();
    let repaired = Library::open(&path).unwrap();
    assert_eq!(model.stored(), before);
    assert_eq!(repaired.unreadable(), []);
    compare(
        "Osprey",
        &definition["records"]["Osprey"],
        &repaired.records()["Osprey"],
    );
    fs::write(&path, br#"{"version":"#).unwrap();
    assert_eq!(Library::open(&path).unwrap_err().name, "My sections.json");
    assert_eq!(model.stored(), before);
}

#[test]
fn identity_follows_the_exact_opened_bytes_and_leaf_name_even_when_labels_match() {
    let folder = Folder::new("identity");
    let path = folder.0.join("Examples.json");
    let text = r#"{"version":"trial-7","records":{"Larch":{"kind":"material","values":{"elastic_modulus":{"value":147.5,"unit":"GPa","source":"Invented coupon A"}}}}}"#;
    fs::write(&path, text).unwrap();
    let first = Library::open(&path).unwrap();
    fs::write(&path, text.replace("147.5", "148.5")).unwrap();
    let second = Library::open(&path).unwrap();
    fs::write(&path, format!("{text}\n")).unwrap();
    let spaced = Library::open(&path).unwrap();
    fs::create_dir(folder.0.join("elsewhere")).unwrap();
    let other = folder.0.join("elsewhere/Examples.json");
    fs::rename(&path, &other).unwrap();
    assert_eq!(
        Library::open(&other).unwrap().origin("Larch"),
        spaced.origin("Larch")
    );
    fs::remove_file(&other).unwrap();
    assert_eq!(Library::open(&path).unwrap_err().name, "Examples.json");
    for (opened, magnitude, digest) in [
        (
            first,
            147.5,
            "e11260c71caccafda16d214d3788781bcfe7e1c44f668fb763a193a8f5227140",
        ),
        (
            second,
            148.5,
            "c66ee8e53aa48ea5e9a9adaca9d8323971f21a325de40ac749ceb5a1f17fc818",
        ),
        (
            spaced,
            147.5,
            "8ee2d7540c35442a00277fc61470a1db4ab3bde5bfec93317ec6ad2e718c395e",
        ),
    ] {
        assert_eq!(
            opened.records()["Larch"].values["elastic_modulus"].value,
            magnitude
        );
        assert_eq!(
            opened.origin("Larch"),
            Some(Origin::Library {
                file: "Examples.json".into(),
                version: "trial-7".into(),
                content_sha256: digest.into(),
                record: "Larch".into()
            })
        );
    }
}

#[test]
fn rejects_the_entire_named_record_for_each_bad_field() {
    for (name, pointer, replacement) in [
        ("Larch", "/kind", json!("unknown")),
        ("Reed", "/values/elastic_modulus/unit", json!("mm")),
        ("Alder", "/family", json!("material")),
        ("Alder", "/values/radius/source", json!("  ")),
        (
            "Alder",
            "/values/radius",
            json!({"source":"Invented","value":1}),
        ),
        (
            "Willow",
            "/values/linear_stiffness",
            json!([2, "N/m", "Invented"]),
        ),
        ("Plover", "/family", json!("bend")),
        ("Plover", "/values/variation_limit/unit", json!("N")),
        ("Plover", "/values/variation_limit/value", json!(-0.1)),
        ("Sora", "/values/working_load_minimum/unit", json!("N")),
        ("Sora", "/values/working_load_maximum/value", json!(200.0)),
    ] {
        let mut definition = examples();
        *definition["records"][name].pointer_mut(pointer).unwrap() = replacement;
        let library = Library::read("examples.json", definition.to_string().as_bytes()).unwrap();
        assert_eq!(library.unreadable().len(), 1, "{name}{pointer}");
        assert_eq!(library.unreadable()[0].name, name, "{pointer}");
        assert!(library.origin(name).is_none(), "{name}{pointer}");
        assert_eq!(library.records().len(), 7, "{name}{pointer}");
    }
}

#[test]
fn lists_every_unreadable_name_and_keeps_raw_numbers_until_checked() {
    let library = Library::read("mixed.json", br#"{
        "version":"mixed",
        "records":{
            "Under":{"kind":"section","values":{"wall_thickness":{"value":1e-999,"unit":"mm","source":"Invented A"}}},
            "Over":{"kind":"section","values":{"wall_thickness":{"value":1e999,"unit":"mm","source":"Invented B"}}},
            "Repeated":{"kind":"section","values":{"wall_thickness":{"value":2,"unit":"mm","unit":"in","source":"Invented C"}}},
            "Unrecognised":{"kind":"hanger","family":"variable_spring_hanger","values":{"other":{"value":2,"unit":"in","source":"Invented D"}}},
            "No note":{"kind":"material","values":{"density":{"value":2,"unit":"kg/m^3"}}},
            "Rounded":{"kind":"section","values":{"wall_thickness":{"value":9007199254740995,"unit":"mm","source":"Invented E"}}}
        }
    }"#).unwrap();
    assert_eq!(
        library
            .unreadable()
            .iter()
            .map(|item| item.name.as_str())
            .collect::<Vec<_>>(),
        ["Under", "Over", "Repeated", "Unrecognised", "No note"]
    );
    assert_eq!(library.records().len(), 1);
    assert_eq!(
        library.records()["Rounded"].values["wall_thickness"].value,
        9_007_199_254_740_996.0
    );
}

#[test]
fn refuses_ambiguous_files_and_never_uses_a_path_as_an_origin() {
    for input in [
        &b"\xff"[..],
        br#"["v",{}]"#,
        br#"{"version":"v","records":[]}"#,
        br#"{"version":"v","records":{}}"#,
        br#"{"version":" ","records":{"One":{}}}"#,
        br#"{"version":"v","records":{"One":{},"One":{}}}"#,
        br#"{"version":"a","version":"b","records":{"One":{}}}"#,
        br#"{"version":"v","records":{"One":{}},"extra":true}"#,
    ] {
        assert_eq!(
            Library::read("file.json", input).unwrap_err().name,
            "file.json"
        );
    }
    for path in ["folder/file.json", r"folder\file.json", "..", ""] {
        assert!(Library::read(path, examples().to_string().as_bytes()).is_err());
    }
}

#[test]
fn checks_hardware_as_supplied_without_filtering_for_a_selection() {
    let hardware = json!({
        "kind":"hanger",
        "family":"variable_spring_hanger",
        "values":{
            "installed_load":q(89.5,"N","setup"),
            "cold_load":q(88.0,"N","cold"),
            "hot_load":q(90.0,"N","hot"),
            "working_load_minimum":q(71.0,"N","lower"),
            "working_load_maximum":q(99.0,"N","upper"),
            "spring_stiffness":{"value":17.25,"unit":"lbf/in","dof":"UZ","source":"Invented spring"},
            "travel_range":q(1.5,"in","travel"),
            "movement_limit":q(23.0,"mm","stop"),
            "variation_limit":q(0.2,"1","criterion")
        }
    });
    let read = |row: &Value| {
        let file = json!({"version":"test","records":{"Birch":row}});
        Library::read("Hardware.json", file.to_string().as_bytes()).unwrap()
    };
    let complete = read(&hardware);
    compare("Birch", &hardware, &complete.records()["Birch"]);
    let mut partial = hardware.clone();
    for key in [
        "working_load_minimum",
        "working_load_maximum",
        "travel_range",
        "spring_stiffness",
    ] {
        partial["values"].as_object_mut().unwrap().remove(key);
    }
    let opened = read(&partial);
    compare("Birch", &partial, &opened.records()["Birch"]);

    let rejected = |row: &Value, defect: &str| {
        let result = read(row);
        assert!(result.records().is_empty(), "{defect}");
        assert_eq!(result.unreadable().len(), 1, "{defect}");
        assert_eq!(result.unreadable()[0].name, "Birch", "{defect}");
    };
    for field in ["working_load_minimum", "working_load_maximum"] {
        let mut row = hardware.clone();
        row["values"].as_object_mut().unwrap().remove(field);
        rejected(&row, field);
    }
    for field in ["working_load_minimum", "travel_range", "spring_stiffness"] {
        let mut row = hardware.clone();
        row["values"][field]["value"] = json!(0);
        rejected(&row, field);
    }
    let mut row = hardware.clone();
    row["values"]["working_load_minimum"]["value"] = json!(9007199254740992_u64);
    row["values"]["working_load_maximum"]["value"] = json!(9007199254740993_u64);
    rejected(&row, "range collapses at binary64 precision");
    let mut row = hardware.clone();
    row["values"]["travel_range"]["unit"] = json!("N");
    rejected(&row, "travel is a length");
    let mut row = hardware.clone();
    row["source_reference"] = json!("Invented old record source");
    rejected(&row, "unrecognized record metadata");
    let mut row = hardware;
    row["values"]["spring_stiffness"]["extra"] = json!("UX");
    rejected(&row, "unrecognized quantity metadata");
}

#[test]
fn preserves_the_supplied_rate_and_axis_together_or_rejects_the_record() {
    let read = |row: &Value| {
        let input = json!({"version":"test","records":{"Plover":row}});
        Library::read("Rates.json", input.to_string().as_bytes()).unwrap()
    };
    let mut row = examples()["records"]["Plover"].clone();
    for axis in ["UX", "UY", "UZ"] {
        row["values"]["spring_stiffness"]["dof"] = json!(axis);
        let library = read(&row);
        assert_eq!(library.unreadable(), []);
        compare("Plover", &row, &library.records()["Plover"]);
    }
    let reject = |bad: &Value| {
        let library = read(bad);
        assert!(library.records().is_empty(), "{bad}");
        assert_eq!(library.unreadable().len(), 1);
        assert_eq!(library.unreadable()[0].name, "Plover");
        assert!(library.origin("Plover").is_none());
    };
    for missing in ["dof", "value", "unit", "source"] {
        let mut bad = row.clone();
        bad["values"]["spring_stiffness"]
            .as_object_mut()
            .unwrap()
            .remove(missing);
        reject(&bad);
    }
    for axis in [json!("RX"), json!(""), json!("ux"), json!(1), Value::Null] {
        let mut bad = row.clone();
        bad["values"]["spring_stiffness"]["dof"] = axis;
        reject(&bad);
    }
    let mut bad = row.clone();
    bad["values"]["spring_stiffness"]["unit"] = json!("N");
    reject(&bad);
    let mut bad = row;
    bad["values"]["cold_load"]["dof"] = json!("UX");
    reject(&bad);
}

const MIXED: &[u8] = br#"{"version":"A\\u0000B","records":{
  "Finch":{"kind":"section","values":{"wall_thickness":{"value":0.25,"unit":"in","source":"Gauge\u0000E"}}},
  "Fi\u0000nch":{"kind":"section","values":{"wall_thickness":{"value":0.375,"unit":"in","source":"Other gauge"}}}
}}"#;

#[test]
fn nul_in_a_supplied_leaf_is_refused_before_reading_the_bytes() {
    for name in ["stock\0.json", "\0stock", "stock\0"] {
        let error = Library::read(name, MIXED).unwrap_err();
        assert!(error.name.is_empty() && error.reason.contains("NUL"));
        assert_eq!(Library::read(name, b"not JSON").unwrap_err(), error);
    }
}

#[test]
fn nul_in_a_version_refuses_the_file_without_reinterpreting_literal_text() {
    let mut document = examples();
    document["version"] = json!("A\0B");
    let failure = Library::read("trial.json", document.to_string().as_bytes()).unwrap_err();
    assert_eq!(failure.name, "trial.json");
    assert!(failure.reason.contains("version") && failure.reason.contains("NUL"));
    for label in [r"A\u0000B", "\u{feff}", "A\u{85}B"] {
        document["version"] = json!(label);
        let library = Library::read("trial.json", document.to_string().as_bytes()).unwrap();
        let Some(Origin::Library { version, .. }) = library.origin("Finch") else {
            panic!()
        };
        assert_eq!(version, label);
    }
}

#[test]
fn nul_in_a_key_excludes_only_that_record_and_preserves_the_note_for_both_authors() {
    use swbpipe_model_records::model::Author;
    let library = Library::read("trial.json", MIXED).unwrap();
    assert!(library.origin("Fi\0nch").is_none());
    assert_eq!(library.unreadable().len(), 1);
    assert_eq!(library.unreadable()[0].name, "Fi\0nch");
    assert!(library.unreadable()[0].reason.contains("NUL"));
    assert_eq!(library.records().len(), 1);
    let origin = library.origin("Finch").unwrap();
    assert_eq!(
        origin,
        Origin::Library {
            file: "trial.json".into(),
            record: "Finch".into(),
            version: r"A\u0000B".into(),
            content_sha256: "cfd10f8544a4e0aed81b4088728409993692311b77902738d134e8f83179739e"
                .into(),
        }
    );
    let q = &library.records()["Finch"].values["wall_thickness"];
    assert_eq!(q.source, "Gauge\0E");
    let source = json!({"origin":{"kind":"entered"},"author":"person","pending":false});
    for author in [Author::Person, Author::Assistant] {
        let pending = author == Author::Assistant;
        let entered = json!({"value":{"value":q.value,"unit":q.unit},
            "source":{"origin":origin,"note":q.source,"author":author,"pending":pending}});
        let model = Model::open(
            &json!({
                "schema_version":"1.0.0",
                "project":{"id":"project:A","kind":"project","source":source,"fields":{}},
                "records":[{"id":"section:A","kind":"section","source":source,"fields":{
                    "wall_thickness":{"entered":entered}
                }}]
            })
            .to_string(),
        )
        .unwrap();
        let reopened = Model::open(model.stored()).unwrap();
        let record = &reopened.records().records[0];
        let saved = &record.fields["wall_thickness"]
            .entered
            .as_ref()
            .unwrap()
            .source;
        assert_eq!(saved.origin, origin);
        assert_eq!(saved.note.as_deref(), Some("Gauge\0E"));
        assert_eq!((saved.author, saved.pending), (author, pending));
        let value = record.quantity("wall_thickness").unwrap();
        assert_eq!(value.value.to_bits(), 0.25_f64.to_bits());
        assert_eq!(value.unit, "in");
    }
}
