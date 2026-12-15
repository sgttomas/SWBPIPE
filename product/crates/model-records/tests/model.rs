//! Authored model states, observed through their public typed and text boundaries.
use open_pipe_stress_canonical_json::document_validator::{
    validate_model_document, DocumentDiagnostic,
};
use open_pipe_stress_canonical_json::model::definition::{Domain, Form, Offer, MODEL};
use open_pipe_stress_canonical_json::model::*;
use open_pipe_stress_units::catalog_definitions;
use serde_json::json;
use std::collections::{BTreeMap, BTreeSet};

fn person() -> Attribution {
    Attribution {
        origin: Origin::Entered,
        author: Author::Person,
        pending: false,
        confirmation: None,
        note: None,
    }
}

fn record(kind: &str, id: &str) -> Record {
    Record {
        id: id.to_string(),
        kind: kind.to_string(),
        source: person(),
        fields: BTreeMap::new(),
        kept: vec![],
    }
}

fn draft(records: Vec<Record>) -> Draft {
    Draft {
        schema_version: "1.0.0".into(),
        project: record("project", "project:A"),
        records,
    }
}

fn put(record: &mut Record, field: &str, value: Datum) {
    record.fields.insert(
        field.into(),
        Field {
            entered: Some(Entry {
                value,
                source: person(),
            }),
            offered: None,
        },
    );
}

fn text(value: &str) -> Datum {
    Datum::Text(value.into())
}
fn list(values: &[&str]) -> Datum {
    Datum::List(values.iter().map(|s| s.to_string()).collect())
}
fn q(value: f64, unit: &str) -> Datum {
    Datum::Quantity(Quantity {
        value,
        unit: unit.to_owned(),
    })
}

fn open(data: &Draft) -> Model {
    Model::open(&serde_json::to_string(data).unwrap()).unwrap()
}

fn round_trip(data: &Draft) -> Model {
    let live = Model::from_records(data.clone()).unwrap();
    let read = Model::open(live.stored()).unwrap();
    assert_eq!(read.records(), data);
    assert_eq!(live.state_id(), read.state_id());
    assert_eq!(live.stored(), read.stored());
    read
}

fn refuses(data: Draft, code: &str, path: &str) -> DocumentDiagnostic {
    let before = Model::from_records(draft(vec![])).unwrap();
    let typed = Model::from_records(data.clone()).unwrap_err();
    assert_eq!(before.changed(data.clone()).unwrap_err(), typed);
    let wire = serde_json::to_string(&data).unwrap();
    assert_eq!(Model::open(&wire).unwrap_err(), typed);
    assert_eq!(
        validate_model_document(&serde_json::from_str(&wire).unwrap()),
        typed
    );
    typed
        .iter()
        .find(|issue| issue.code == code && issue.path == path)
        .unwrap_or_else(|| panic!("{code} on {path} missing from {typed:?}"))
        .clone()
}

fn example(domain: &Domain) -> Datum {
    match domain.form {
        Form::Text => text("Invented example"),
        Form::Flag => Datum::Flag(true),
        Form::Texts => list(&["A", "B"]),
        Form::Quantity => {
            let unit = catalog_definitions()
                .find(|unit| {
                    domain.of[0] == unit.dimension.as_str()
                        || (domain.of[0] == "stress" && unit.symbol == "Pa")
                })
                .unwrap();
            q(1., unit.symbol)
        }
        Form::Choice => text(&domain.of[0]),
        Form::Set => Datum::List(domain.of.clone()),
        Form::Reference => text(&domain.of[0]),
        Form::References => {
            if domain.of[0] == "*" {
                list(&["node", "bend"])
            } else {
                Datum::List(domain.of.clone())
            }
        }
    }
}

fn full() -> Draft {
    let mut data = draft(vec![]);
    data.project.id = "project".into();
    for (kind, definition) in &MODEL.records {
        let mut row = record(kind, kind);
        for (name, domain) in &definition.fields {
            let value = match (kind.as_str(), name.as_str()) {
                ("support", "family") => text("variable_spring_hanger"),
                ("case", "resisted_loads") => list(&["seismic_load", "occasional_load"]),
                ("test_values", "reuse_pressure" | "reuse_contents" | "reuse_temperature") => {
                    continue
                }
                ("case", "omit_lifted_in") => text("other"),
                _ => example(&MODEL.types[domain]),
            };
            put(&mut row, name, value);
        }
        if kind == "project" {
            data.project = row;
        } else {
            data.records.push(row);
        }
    }
    data.records.push(record("case", "other"));
    let mut second = record("test_values", "reused");
    for (name, id) in [
        ("case", "other"),
        ("element", "pipe"),
        ("reuse_pressure", "operating_values"),
        ("reuse_temperature", "operating_values"),
        ("reuse_contents", "operating_values"),
    ] {
        put(&mut second, name, text(id));
    }
    data.records.push(second);
    data
}

fn all(data: &Draft) -> impl Iterator<Item = &Record> {
    std::iter::once(&data.project).chain(&data.records)
}

fn all_mut(data: &mut Draft) -> impl Iterator<Item = &mut Record> {
    std::iter::once(&mut data.project).chain(&mut data.records)
}

#[test]
fn every_field_survives_and_each_entered_value_can_be_missing() {
    let data = full();
    let model = round_trip(&data);
    assert_eq!(model.get("project"), Some(&data.project));
    assert_eq!(model.get("absent"), None);
    assert!(validate_model_document(&serde_json::from_str(model.stored()).unwrap()).is_empty());
    let mut seen = BTreeSet::new();
    let mut empty = data.clone();
    for row in all_mut(&mut empty) {
        assert_eq!(model.get(&row.id), Some(&*row));
        seen.extend(row.fields.keys().map(|key| (row.kind.clone(), key.clone())));
        row.fields.clear();
    }
    for (kind, layout) in &MODEL.records {
        for field in layout.fields.keys() {
            assert!(
                seen.remove(&(kind.clone(), field.clone())),
                "{kind}.{field} was never filled"
            );
        }
    }
    assert!(seen.is_empty());
    let missing = round_trip(&empty);
    assert!(all(missing.records()).all(|r| r.fields.is_empty()));
    assert_ne!(missing.state_id(), model.state_id());
    let mut renamed = data.clone();
    for row in all_mut(&mut renamed) {
        for (key, value) in [
            ("number", text("revised-2")),
            ("name", text("revised")),
            ("tags", list(&["revised"])),
        ] {
            if row.fields.contains_key(key) {
                put(row, key, value);
            }
        }
    }
    let changed = model.changed(renamed.clone()).unwrap();
    assert_ne!(model.state_id(), changed.state_id());
    assert_eq!(changed.records(), round_trip(&renamed).records());
    for row in all(changed.records()) {
        let before = model.get(&row.id).unwrap();
        assert_eq!(row.kind, before.kind);
        for (key, field) in &row.fields {
            if ["number", "name", "tags"].contains(&key.as_str()) {
                assert_ne!(field, &before.fields[key]);
            } else {
                assert_eq!(field, &before.fields[key]);
            }
        }
    }
}

#[test]
fn every_origin_and_the_mark_belong_to_each_value_and_record() {
    for origin in [
        Origin::Entered,
        Origin::Carried {
            record: "preceding".into(),
            field: "section".into(),
        },
        Origin::Imported {
            file: "pipe.pcf".into(),
            record: "source:1".into(),
        },
        Origin::Proposed {
            proposal: "case:proposal".into(),
        },
        Origin::Library {
            file: "library".into(),
            version: "2".into(),
            record: "catalogue:1".into(),
        },
    ] {
        let mut data = full();
        for row in all_mut(&mut data) {
            row.source.origin = origin.clone();
            for (name, field) in &mut row.fields {
                let source = &mut field.entered.as_mut().unwrap().source;
                source.origin = origin.clone();
                source.note = Some(format!("{} {name} test note", row.id));
            }
        }
        round_trip(&data);
        for decision in [
            None,
            Some(Confirmation {
                by: Author::Person,
                change: "c:72".into(),
            }),
        ] {
            let source = Attribution {
                origin: origin.clone(),
                author: Author::Assistant,
                pending: decision.is_none(),
                confirmation: decision,
                note: None,
            };
            for row in all_mut(&mut data) {
                row.source = source.clone();
                for field in row.fields.values_mut() {
                    field.entered.as_mut().unwrap().source = source.clone();
                }
            }
            round_trip(&data);
        }
    }
}

#[test]
fn all_quantity_fields_require_a_finite_value_and_an_explicit_applicable_unit() {
    let data = full();
    let mut invalid = data.clone();
    let mut paths = BTreeSet::new();
    for row in all_mut(&mut invalid) {
        for (name, field) in &mut row.fields {
            if let Datum::Quantity(q) = &mut field.entered.as_mut().unwrap().value {
                q.unit.clear();
                paths.insert(format!("{}[{}].{name}", row.kind, row.id));
            }
        }
    }
    assert!(paths.len() > 200);
    let failures = Model::from_records(invalid).unwrap_err();
    assert_eq!(
        failures
            .iter()
            .map(|issue| issue.path.clone())
            .collect::<BTreeSet<_>>(),
        paths
    );
    let mut data = draft(vec![record("node", "n")]);
    put(&mut data.records[0], "x", q(10., "mm"));
    put(&mut data.records[0], "y", q(-0.0, "in"));
    put(&mut data.records[0], "z", q(1., "ft"));
    let read = round_trip(&data);
    let node = read.get("n").unwrap();
    assert!(node.quantity("y").unwrap().value.is_sign_negative());
    assert_eq!(node.quantity("x").unwrap().unit, "mm");
    assert_eq!(node.quantity("z").unwrap().unit, "ft");
    assert!(node.quantity("absent").is_none());
    for invalid in [q(1., "K"), text("18 mm")] {
        put(&mut data.records[0], "x", invalid);
        refuses(data.clone(), "MODEL-VALUE", "node[n].x");
    }
    for invalid in [f64::INFINITY, f64::NEG_INFINITY, f64::NAN] {
        put(&mut data.records[0], "x", q(invalid, "mm"));
        assert_eq!(
            Model::from_records(data.clone()).unwrap_err()[0].path,
            "node[n].x"
        );
    }
}

#[test]
fn offered_values_are_never_read_as_answers() {
    let mut data = full();
    let mut offers = BTreeSet::new();
    for row in all_mut(&mut data) {
        for (name, field) in &mut row.fields {
            let domain = &MODEL.types[&MODEL.records[&row.kind].fields[name]];
            if let Some(offer) = domain.offer {
                let default = match offer {
                    Offer::NextNumber => text("015"),
                    Offer::ProposedCategory => text("sustained"),
                    Offer::AsDesigned => text("as_designed"),
                    Offer::ProposedFactor => q(-1., "1"),
                    Offer::OccasionalLoads => list(&["seismic_load", "occasional_load"]),
                };
                field.offered = Some(default);
                field.entered = None;
                offers.insert((row.id.clone(), name.clone()));
            }
        }
    }
    for (id, key) in [
        ("node", "number"),
        ("case", "resisted_loads"),
        ("support_choice", "behaviour"),
        ("term", "factor"),
        ("combination", "category"),
    ] {
        assert!(offers.contains(&(id.into(), key.into())));
    }
    let before = round_trip(&data);
    for (id, name) in &offers {
        let row = before.get(id).unwrap();
        assert!(row.entered(name).is_none());
        assert!(row.fields[name].offered.is_some());
    }
    for row in all_mut(&mut data) {
        for field in row.fields.values_mut() {
            if let Some(default) = &field.offered {
                field.entered = Some(Entry {
                    value: default.clone(),
                    source: person(),
                });
            }
        }
    }
    let after = round_trip(&data);
    for (id, name) in &offers {
        let row = after.get(id).unwrap();
        assert_eq!(row.entered(name), row.fields[name].offered.as_ref());
    }
}

#[test]
fn invalid_family_assignments_never_become_restraints() {
    let rigid = [
        "guide",
        "anchor",
        "rest",
        "line_stop",
        "gap",
        "friction",
        "snubber",
    ];
    let valid_types = [
        "variable_spring_hanger",
        "spring_hanger",
        "constant_effort_support",
    ];
    let schema: serde_json::Value =
        serde_json::from_str(open_pipe_stress_canonical_json::records::MODEL_SCHEMA).unwrap();
    assert_eq!(
        schema["$defs"]["SpringHanger"]["properties"]["hanger_type"]["enum"],
        json!(valid_types)
    );
    assert_eq!(MODEL.types["hanger_type"].of, valid_types);
    for axes in [list(&["UZ"]), list(&["UX", "UY", "UZ", "RX", "RY", "RZ"])] {
        let mut item = record("support", "S1");
        put(&mut item, "restraints", axes);
        for family in rigid {
            put(&mut item, "family", text(family));
            open(&draft(vec![item.clone()]));
            for kind in valid_types {
                let mut copy = item.clone();
                put(&mut copy, "hanger_type", text(kind));
                let issue = refuses(draft(vec![copy]), "MODEL-HANGER", "support[S1].hanger_type");
                assert_eq!(issue.affected_refs, ["S1"]);
            }
        }
        for invalid in ["", " ", "\u{feff}", "invented", "variable_spring_hanger "] {
            let mut copy = item.clone();
            put(&mut copy, "hanger_type", text(invalid));
            let issue = refuses(draft(vec![copy]), "MODEL-VALUE", "support[S1].hanger_type");
            assert_eq!(issue.affected_refs, ["S1"]);
        }
        for kind in valid_types {
            put(&mut item, "family", text(kind));
            put(&mut item, "hanger_type", text(kind));
            round_trip(&draft(vec![item.clone()]));
        }
        put(&mut item, "family", text("constant_effort_support"));
        put(&mut item, "hanger_type", text("spring_hanger"));
        refuses(
            draft(vec![item.clone()]),
            "MODEL-HANGER",
            "support[S1].hanger_type",
        );
        put(&mut item, "family", text("variable_spring_hanger"));
        round_trip(&draft(vec![item]));
    }
}
