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
        origin: Origin::Entered {},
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
        Form::Text | Form::FileName => text("Invented example"),
        Form::Flag => Datum::Flag(true),
        Form::Texts => list(&["A", "B"]),
        Form::RuleStatus => text("invented_non_engineering_example"),
        Form::Digest => text(&"b".repeat(64)),
        Form::Unit => text(
            catalog_definitions()
                .find(|unit| domain.accepts_unit(unit.symbol))
                .unwrap()
                .symbol,
        ),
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
                ("point_load" | "occasional_load", "distance" | "element") => continue,
                ("support", "family") => text("variable_spring_hanger"),
                ("expansion_joint", "hardware") => text("explicit_axial_rods_v1"),
                ("wind_span", "start_fraction") => q(0.1, "1"),
                ("wind_span", "end_fraction") => q(0.7, "1"),
                ("wind_load", "elements") => list(&["valve"]),
                ("wind_load", "uniform_pressure") | ("case", "modulus_basis_temperature") => {
                    continue
                }
                ("support", "constant_load" | "snubber_response" | "snubber_stiffness") => continue,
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
    for (kind, id) in [
        ("point_load", "interior"),
        ("occasional_load", "other-load"),
    ] {
        let mut interior = record(kind, id);
        put(&mut interior, "element", text("pipe"));
        put(&mut interior, "distance", q(7., "m"));
        data.records.push(interior);
    }
    let mut constant = record("support", "constant");
    put(&mut constant, "family", text("constant_effort_support"));
    put(&mut constant, "constant_load", q(42., "N"));
    data.records.push(constant);
    let mut snubber = record("support", "snubber");
    put(&mut snubber, "family", text("snubber"));
    put(&mut snubber, "snubber_response", text("elastic"));
    put(&mut snubber, "snubber_stiffness", q(1.3e6, "N/m"));
    data.records.push(snubber);
    let mut flat = record("wind_load", "uniform");
    put(&mut flat, "uniform_pressure", q(240., "Pa"));
    data.records.push(flat);
    let mut other = record("case", "other");
    put(&mut other, "modulus_basis_temperature", q(165., "degC"));
    data.records.push(other);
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
    let cleared = model.changed(empty).unwrap();
    assert_eq!(cleared.stored(), missing.stored());
    let restored = cleared.changed_text(model.stored()).unwrap();
    assert_eq!(restored.stored(), model.stored());
    let identities = |state: &Model| {
        all(state.records())
            .map(|r| (r.kind.clone(), r.id.clone()))
            .collect::<Vec<_>>()
    };
    assert_eq!(identities(&model), identities(&cleared));
    assert_eq!(identities(&restored), identities(&model));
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
        Origin::Entered {},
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
            content_sha256: "a".repeat(64),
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
        let source_origin = match origin {
            Origin::Imported { .. } => continue,
            Origin::Entered {} => Origin::EnteredByAssistant {},
            origin => origin,
        };
        for decision in [
            None,
            Some(Confirmation {
                by: Author::Person,
                change: "c:72".into(),
            }),
        ] {
            let source = Attribution {
                origin: source_origin.clone(),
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
                    Offer::AuditLength => q(3.5, "mm"),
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
        ("project", "near_node_distance"),
        ("project", "short_element_length"),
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
fn family_specific_inputs_never_define_an_imported_support_or_override_a_guide() {
    for family in ["anchor", "guide", "undefined"] {
        let mut row = record("support", "held");
        for (name, token) in [
            ("family", family),
            ("source_name", "as received"),
            ("source_symbol", "S-1"),
            ("source_reference", "file reference"),
            ("name", "label"),
            ("number", "3"),
            ("notes", "file note"),
            ("source_frame", "origin"),
            ("node", "p"),
        ] {
            put(&mut row, name, text(token));
        }
        put(&mut row, "restraints", list(&[]));
        put(&mut row, "tags", list(&["tag"]));
        let data = draft(vec![
            row,
            record("import_frame", "origin"),
            record("node", "p"),
        ]);
        round_trip(&data);
        for (key, datum) in [
            ("constant_load", q(1., "N")),
            ("cold_load", q(1., "N")),
            ("hot_load", q(1., "N")),
            ("installed_load", q(1., "N")),
            ("snubber_response", text("elastic")),
            ("snubber_stiffness", q(123., "N/m")),
        ] {
            let mut invalid = data.clone();
            put(&mut invalid.records[0], key, datum);
            let code = if family == "undefined" {
                "MODEL-UNDEFINED"
            } else {
                "MODEL-SUPPORT"
            };
            let issue = refuses(invalid, code, &format!("support[held].{key}"));
            assert!(issue.message.contains(family));
        }
    }
    for (field, datum) in [
        ("gap", q(1., "mm")),
        ("spring_stiffness", q(20., "N/m")),
        ("friction_coefficient", q(0.3, "1")),
        ("direction_x", q(1., "1")),
    ] {
        let mut row = record("support", "import");
        put(&mut row, "family", text("undefined"));
        put(&mut row, field, datum);
        refuses(
            draft(vec![row]),
            "MODEL-UNDEFINED",
            &format!("support[import].{field}"),
        );
    }
}

#[test]
fn malformed_support_tokens_do_not_suggest_a_second_family_conflict() {
    for bad in ["family", "hanger_type"] {
        let mut support = record("support", "support:K18");
        put(&mut support, "family", text("spring_hanger"));
        put(&mut support, "hanger_type", text("spring_hanger"));
        put(&mut support, "restraints", list(&["UZ"]));
        put(&mut support, bad, text("\u{feff}"));
        let data = draft(vec![support]);
        let path = format!("support[support:K18].{bad}");
        let issue = refuses(data.clone(), "MODEL-VALUE", &path);
        assert_eq!(issue.affected_refs, ["support:K18"]);
        assert!(issue.is_blocking());
        assert_eq!(Model::from_records(data).unwrap_err(), [issue]);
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
        serde_json::from_str(include_str!("fixtures/preview-model.schema.json")).unwrap();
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

#[test]
fn source_shape_confirmation_and_values_are_independent() {
    let mut row = record("node", "n");
    put(&mut row, "x", q(3.5, "in"));
    put(&mut row, "y", q(3.5, "in"));
    for (name, note) in [("x", "reading 1"), ("y", "reading 2")] {
        row.fields
            .get_mut(name)
            .unwrap()
            .entered
            .as_mut()
            .unwrap()
            .source
            .note = Some(note.into());
    }
    let proper = round_trip(&draft(vec![row.clone()]));
    assert_ne!(
        proper.get("n").unwrap().fields["x"],
        proper.get("n").unwrap().fields["y"]
    );
    for source in [
        Attribution {
            origin: Origin::EnteredByAssistant {},
            ..person()
        },
        Attribution {
            author: Author::Assistant,
            pending: true,
            ..person()
        },
        Attribution {
            author: Author::Assistant,
            pending: true,
            origin: Origin::Imported {
                file: "f".into(),
                record: "r".into(),
            },
            ..person()
        },
        Attribution {
            origin: Origin::Library {
                file: "lib".into(),
                version: "2".into(),
                record: "a".into(),
                content_sha256: "invalid".into(),
            },
            ..person()
        },
        Attribution {
            pending: true,
            ..person()
        },
        Attribution {
            author: Author::Assistant,
            ..person()
        },
        Attribution {
            note: Some(" ".into()),
            ..person()
        },
        Attribution {
            origin: Origin::Imported {
                file: "".into(),
                record: "one".into(),
            },
            ..person()
        },
        Attribution {
            origin: Origin::Imported {
                file: "pipe".into(),
                record: " ".into(),
            },
            ..person()
        },
        Attribution {
            origin: Origin::Proposed {
                proposal: "".into(),
            },
            ..person()
        },
        Attribution {
            origin: Origin::Carried {
                record: "".into(),
                field: "mass".into(),
            },
            ..person()
        },
        Attribution {
            origin: Origin::Carried {
                record: "n".into(),
                field: "".into(),
            },
            ..person()
        },
        Attribution {
            origin: Origin::Library {
                content_sha256: "a".repeat(64),
                file: "".into(),
                version: "1".into(),
                record: "r".into(),
            },
            ..person()
        },
        Attribution {
            origin: Origin::Library {
                content_sha256: "a".repeat(64),
                file: "t".into(),
                version: "".into(),
                record: "r".into(),
            },
            ..person()
        },
        Attribution {
            origin: Origin::Library {
                content_sha256: "a".repeat(64),
                file: "t".into(),
                version: "3".into(),
                record: "".into(),
            },
            ..person()
        },
        Attribution {
            author: Author::Assistant,
            origin: Origin::EnteredByAssistant {},
            confirmation: Some(Confirmation {
                by: Author::Assistant,
                change: "c".into(),
            }),
            ..person()
        },
        Attribution {
            author: Author::Assistant,
            origin: Origin::EnteredByAssistant {},
            confirmation: Some(Confirmation {
                by: Author::Person,
                change: "".into(),
            }),
            ..person()
        },
        Attribution {
            author: Author::Assistant,
            origin: Origin::EnteredByAssistant {},
            pending: true,
            confirmation: Some(Confirmation {
                by: Author::Person,
                change: "c".into(),
            }),
            ..person()
        },
    ] {
        let mut bad = row.clone();
        bad.source = source.clone();
        let issue = refuses(draft(vec![bad]), "MODEL-SOURCE", "node[n].source");
        assert!(issue.message.contains("record attribution"));
        let mut bad = row.clone();
        bad.fields
            .get_mut("x")
            .unwrap()
            .entered
            .as_mut()
            .unwrap()
            .source = source;
        let issue = refuses(draft(vec![bad]), "MODEL-SOURCE", "node[n].x");
        assert!(issue.message.contains("entered-value attribution"));
    }
}

fn kept(id: &str, kind: AttributeKind) -> KeptAttribute {
    KeptAttribute {
        id: id.into(),
        kind,
        file: "layout:A".into(),
        source_record: "row:217".into(),
        key: "WALL".into(),
        bytes: b"\tWALL   6.500 mm \r\n\0\xff".to_vec(),
    }
}

#[test]
fn kept_source_bytes_stay_at_their_own_record_and_cannot_be_overwritten() {
    for kind in ["pipe", "line", "valve", "support", "unclassified"] {
        let mut row = record(kind, "id");
        row.kept = vec![
            kept("first", AttributeKind::FreeText),
            kept("second", AttributeKind::Numbered),
        ];
        row.kept[1].key = "ATTRIBUTE17".into();
        row.kept[1].bytes = b"ATTRIBUTE17\t  6.500 \n".to_vec();
        let input = draft(vec![row.clone()]);
        let model = round_trip(&input);
        let retained = model.get("id").unwrap();
        assert_eq!(retained.kept, row.kept);
        assert!(retained.quantity("wall_thickness").is_none());
        assert_eq!(
            model.changed_text(model.stored()).unwrap().state_id(),
            model.state_id()
        );
        model.changed(draft(Vec::new())).unwrap();
        for part in ["file", "key", "source", "bytes", "item"] {
            let mut altered = input.clone();
            let kept = &mut altered.records[0].kept;
            match part {
                "file" => kept[0].file.push('b'),
                "key" => kept[0].key.push('1'),
                "source" => kept[0].source_record.push('2'),
                "bytes" => kept[0].bytes[1] ^= 1,
                _ => {
                    kept.remove(0);
                }
            };
            let wire = serde_json::to_string(&altered).unwrap();
            let issue = model.changed(altered).unwrap_err();
            assert_eq!(issue, model.changed_text(&wire).unwrap_err());
            assert_eq!(issue[0].code, "MODEL-KEPT");
            assert_eq!(issue[0].path, format!("{kind}[id].kept"));
            assert!(issue[0].message.contains("read-only"));
        }
        let raw = model.stored();
        for token in [
            "255.0000000000000000001",
            "-0.00000000000000000001",
            "256",
            "-1",
        ] {
            let bad = raw.replace(",255]", &format!(",{token}]"));
            assert_ne!(bad, raw);
            assert_eq!(Model::open(&bad).unwrap_err()[0].code, "MODEL-TEXT");
        }
    }
    for part in ["file", "key", "source_record", "bytes", "owner"] {
        let mut item = kept("attr", AttributeKind::Numbered);
        let mut owner = "line";
        match part {
            "file" => item.file.clear(),
            "key" => item.key.clear(),
            "source_record" => item.source_record.clear(),
            "bytes" => item.bytes.clear(),
            _ => owner = "node",
        }
        let mut row = record(owner, "ref");
        row.kept.push(item);
        let issue = refuses(
            draft(vec![row]),
            "MODEL-KEPT",
            &format!("{owner}[ref].kept"),
        );
        assert!(issue.message.contains("Invalid original attribute attr"));
    }
}

// Why: A project can be sent to others, and a folder often names a person.
#[test]
fn no_record_can_hold_the_folder_of_a_file() {
    let library = |file: &str| Origin::Library {
        file: file.into(),
        version: "1".into(),
        record: "r".into(),
        content_sha256: "a".repeat(64),
    };
    let imported = |file: &str| Origin::Imported {
        file: file.into(),
        record: "row 1".into(),
    };
    let make = |origin: Option<Origin>, own: &str, attribute: &str| {
        let mut line = record("line", "l");
        let mut item = kept("attr", AttributeKind::Numbered);
        item.file = attribute.into();
        line.kept.push(item);
        let mut frame = record("import_frame", "f");
        put(&mut frame, "file", text(own));
        if let Some(origin) = origin {
            line.source.origin = origin.clone();
            let entry = frame.fields.get_mut("file").unwrap().entered.as_mut();
            entry.unwrap().source.origin = origin;
        }
        draft(vec![line, frame])
    };
    // Why: The check of the schema for tools reads the same names, so the two cannot drift apart.
    let names: BTreeMap<String, Vec<String>> =
        serde_json::from_str(include_str!("fixtures/file_names.json")).unwrap();
    let good = "line.pcf";
    for name in &names["accepted"] {
        for origin in [None, Some(library(name)), Some(imported(name))] {
            round_trip(&make(origin, name, name));
        }
    }
    let said = |data: Draft| -> Vec<_> {
        let found = Model::from_records(data).unwrap_err();
        let told = |one: DocumentDiagnostic| (one.path, one.message);
        found.into_iter().map(told).collect()
    };
    let row = |path: &str, message: &str| {
        let why = "Its file must be a name without a folder";
        (path.to_owned(), format!("{path} {message}. {why}"))
    };
    for bad in &names["refused"] {
        for origin in [library(bad), imported(bad)] {
            let expected = [
                row("line[l].source", "Invalid record attribution"),
                row("import_frame[f].file", "Invalid entered-value attribution"),
            ];
            assert_eq!(said(make(Some(origin), good, good)), expected, "{bad:?}");
        }
        let expected = [row("line[l].kept", "Invalid original attribute attr")];
        assert_eq!(said(make(None, good, bad)), expected, "{bad:?}");
        refuses(make(None, bad, good), "MODEL-VALUE", "import_frame[f].file");
    }
}

#[test]
fn a_clean_slot_check_cannot_admit_an_earlier_model_or_incomplete_document() {
    use open_pipe_stress_canonical_json::document_validator::validation_report;
    let good = round_trip(&draft(vec![record("node", "n")]));
    let current: serde_json::Value = serde_json::from_str(good.stored()).unwrap();
    assert_eq!(validation_report(&current)["blocking"], false);
    let mixed = json!({"records": [], "nodes": [{"id":" padded "}]});
    let errors = validate_model_document(&mixed);
    assert_eq!(errors.len(), 1);
    assert_eq!(errors[0].code, "MODEL-SHAPE");
    let deep = format!("{}0{}", "[".repeat(160), "]".repeat(160));
    let rejected = Model::open(&deep).unwrap_err();
    assert_eq!(rejected.len(), 1);
    assert_eq!(rejected[0].code, "MODEL-SHAPE");
    let mut incomplete = current.clone();
    incomplete.as_object_mut().unwrap().remove("records");
    incomplete.as_object_mut().unwrap().remove("schema_version");
    let mut padded = current;
    padded.as_object_mut().unwrap().remove("records");
    padded["project"]["id"] = json!(" p1 ");
    let earlier: serde_json::Value = serde_json::from_str(include_str!(
        "../../../../fixtures/model_document/invented_every_slot_model.json"
    ))
    .unwrap();
    for raw in [
        json!({}),
        json!([]),
        json!(false),
        json!(null),
        incomplete,
        padded,
        earlier,
    ] {
        let wire = raw.to_string();
        let issues = Model::open(&wire).unwrap_err();
        assert_eq!(issues[0].code, "MODEL-SHAPE");
        assert_eq!(good.changed_text(&wire).unwrap_err(), issues);
        assert_eq!(validate_model_document(&raw), issues);
        let report = validation_report(&raw);
        assert_eq!(report["blocking"], true);
        assert_eq!(report["diagnostics"], json!(issues));
    }
}

#[test]
fn losing_the_record_array_cannot_turn_a_current_model_into_a_clean_historical_report() {
    let base = round_trip(&draft(vec![record("node", "x")]));
    let mut raw: serde_json::Value = serde_json::from_str(base.stored()).unwrap();
    raw.as_object_mut().unwrap().remove("records");
    let wire = raw.to_string();
    let finding = Model::open(&wire).unwrap_err();
    assert_eq!(finding[0].code, "MODEL-SHAPE");
    assert!(finding[0].is_blocking());
    assert_eq!(base.changed_text(&wire).unwrap_err(), finding);
    let report = open_pipe_stress_canonical_json::document_validator::validation_report(&raw);
    assert_eq!(report["blocking"], true);
    assert_eq!(report["diagnostics"][0]["code"], "MODEL-SHAPE");
    assert!(validate_model_document(&raw)[0].is_blocking());
}

#[test]
fn closed_records_need_unique_ids_known_fields_and_real_references() {
    let base = draft(vec![]);
    let model = open(&base);
    let malformed = r#"{"records":[],"project":{"tags":42}}"#;
    let shape = Model::open(malformed).unwrap_err();
    assert_eq!(shape.len(), 1);
    assert_eq!(shape[0].code, "MODEL-SHAPE");
    assert_eq!(shape[0].path, "");
    assert!(shape[0].affected_refs.is_empty());
    for text in ["{", "[]0", "{\"x\":1,\"x\":2}"] {
        assert_eq!(Model::open(text).unwrap_err()[0].code, "MODEL-TEXT");
    }
    for value in [
        json!(false),
        json!([]),
        json!({}),
        json!({"records":[]}),
        json!({"records":[{"kept":[{"other":[255]}]}]}),
    ] {
        assert_eq!(
            Model::open(&value.to_string()).unwrap_err()[0].code,
            "MODEL-SHAPE"
        );
    }
    let mut version = base.clone();
    version.schema_version = "unrecognised".into();
    assert!(refuses(version, "MODEL-VERSION", "schema_version")
        .message
        .contains("Expected model version"));
    let mut swapped = base.clone();
    swapped.project.id = "new".into();
    let rejected = model.changed(swapped).unwrap_err();
    assert_eq!(rejected[0].code, "MODEL-IDENTITY");
    assert_eq!(rejected[0].path, "project[new].id");
    assert!(rejected[0].message.contains("Project identity changed"));
    for label in ["", "node ", " project:A", "project:A"] {
        let path = format!("node[{label}].id");
        assert!(
            refuses(draft(vec![record("node", label)]), "MODEL-IDENTITY", &path)
                .message
                .contains("identity")
        );
    }
    let bad = record("other", "s");
    assert!(refuses(draft(vec![bad]), "MODEL-KIND", "other[s].kind")
        .message
        .contains("Unrecognized"));
    assert!(refuses(
        draft(vec![record("project", "s")]),
        "MODEL-PROJECT",
        "project[s].kind"
    )
    .message
    .contains("single project"));
    let mut fields = record("support", "s");
    fields.fields.insert(
        "family".into(),
        Field {
            entered: None,
            offered: None,
        },
    );
    assert!(refuses(
        draft(vec![fields.clone()]),
        "MODEL-EMPTY",
        "support[s].family"
    )
    .message
    .contains("unanswered"));
    fields.fields.clear();
    for (key, token, code) in [
        ("missing", text("none"), "MODEL-FIELD"),
        ("node", text("absent"), "MODEL-VALUE"),
        ("node", text("s"), "MODEL-VALUE"),
        ("tags", list(&["", "a"]), "MODEL-VALUE"),
        ("tags", list(&["a", "a"]), "MODEL-VALUE"),
        ("restraints", list(&["UX", "UX"]), "MODEL-VALUE"),
        ("restraints", list(&["AA"]), "MODEL-VALUE"),
    ] {
        let mut invalid = fields.clone();
        put(&mut invalid, key, token);
        let issue = refuses(draft(vec![invalid]), code, &format!("support[s].{key}"));
        assert!(issue.message.contains(if code == "MODEL-FIELD" {
            "Undeclared field"
        } else {
            "Expected"
        }));
    }
    for (name, val) in [
        ("confirmation", json!(null)),
        ("unexpected", json!(true)),
        ("note", json!(null)),
    ] {
        let mut raw = serde_json::to_value(&base).unwrap();
        raw["project"]["source"][name] = val;
        assert_eq!(validate_model_document(&raw)[0].code, "MODEL-SHAPE");
        assert_eq!(
            model.changed_text(&raw.to_string()).unwrap_err()[0].code,
            "MODEL-SHAPE"
        );
    }
}

#[test]
fn labels_never_resolve_a_reference_and_a_reference_cannot_change_kind() {
    let mut n = record("node", "n");
    put(&mut n, "name", text("label"));
    let mut pipe = record("pipe", "A");
    for target in ["label", "absent", "A"] {
        put(&mut pipe, "from_node", text(target));
        refuses(
            draft(vec![n.clone(), pipe.clone()]),
            "MODEL-VALUE",
            "pipe[A].from_node",
        );
    }
    put(&mut pipe, "from_node", text("n"));
    let mut line = record("line", "line");
    put(&mut line, "elements", list(&["A"]));
    let mut d = draft(vec![line, n, pipe]);
    let model = round_trip(&d);
    d.records.reverse();
    let reversed = model.changed(d.clone()).unwrap();
    assert_eq!(
        reversed.get("line").unwrap().list("elements").unwrap(),
        ["A"]
    );
    for ids in [list(&["A", "A"]), list(&["n"]), list(&["missing"])] {
        put(&mut d.records[2], "elements", ids);
        refuses(d.clone(), "MODEL-VALUE", "line[line].elements");
    }
}

#[test]
fn pressure_and_orientation_keep_independent_choices_without_filling_a_case() {
    let mut data = draft(vec![record("import_frame", "basis"), record("node", "N")]);
    put(
        &mut data.project,
        "pressure_treatment",
        text("exact_pressure_v3"),
    );
    put(
        &mut data.project,
        "invented_values_statement",
        text("All values in this example are invented."),
    );
    put(&mut data.project, "near_node_distance", q(7.5, "mm"));
    put(&mut data.project, "short_element_length", q(0.2, "in"));
    put(&mut data.records[1], "x", q(1.2, "m"));
    put(&mut data.records[0], "source_up", text("-Y"));
    put(&mut data.records[0], "transformed", Datum::Flag(true));
    assert!(round_trip(&data).records().project.entered("up").is_none());
    for axis in ["+X", "-X", "+Y", "-Y", "+Z", "-Z"] {
        put(&mut data.project, "up", text(axis));
        let m = round_trip(&data);
        assert_eq!(m.records().project.text("up"), Some(axis));
        assert_eq!(m.get("basis").unwrap().text("source_up"), Some("-Y"));
        assert_eq!(m.get("N").unwrap().quantity("x").unwrap().value, 1.2);
    }
    data.records.push(record("case", "B"));
    let missing = round_trip(&data);
    assert_eq!(missing.get("B").unwrap().list("pressure_regions"), None);
    put(&mut data.records[2], "pressure_regions", list(&[]));
    let none = round_trip(&data);
    assert!(none
        .get("B")
        .unwrap()
        .list("pressure_regions")
        .unwrap()
        .is_empty());
    assert_eq!(none.records().project, missing.records().project);
    assert_ne!(none.state_id(), missing.state_id());
    put(&mut data.project, "up", text("Z"));
    refuses(data, "MODEL-VALUE", "project[project:A].up");
}

#[test]
fn a_case_can_hold_any_load_and_offers_never_expand_a_set() {
    let kinds = [
        "point_load",
        "weight_load",
        "temperature_load",
        "pressure_load",
        "wind_load",
        "seismic_load",
        "occasional_load",
        "distributed_load",
        "imposed_motion",
    ];
    let mut data = draft(kinds.iter().map(|kind| record(kind, kind)).collect());
    let mut case = record("case", "my-case");
    put(&mut case, "category", text("unusual category"));
    put(&mut case, "loads", list(&kinds));
    put(&mut case, "snubbers_active", Datum::Flag(true));
    let mut extra = record("point_load", "extra");
    put(&mut extra, "occasional", Datum::Flag(true));
    data.records.push(extra);
    for ids in [list(&["seismic_load"]), list(&["occasional_load"])] {
        case.fields.insert(
            "resisted_loads".into(),
            Field {
                entered: None,
                offered: Some(ids),
            },
        );
        data.records.push(case.clone());
        let m = round_trip(&data);
        let kept = m.get("my-case").unwrap();
        assert_eq!(kept.list("loads").unwrap(), kinds);
        assert_eq!(kept.list("resisted_loads"), None);
        data.records.pop();
    }
    let mut entered = case.clone();
    put(&mut entered, "resisted_loads", list(&["point_load"]));
    data.records.push(entered);
    round_trip(&data);
    let bad = data.records.last_mut().unwrap();
    put(bad, "resisted_loads", list(&["extra"]));
    assert!(refuses(
        data.clone(),
        "MODEL-SNUBBER",
        "case[my-case].resisted_loads"
    )
    .message
    .contains("belong"));
    for id in ["point_load", "missing"] {
        data.records.last_mut().unwrap().fields.insert(
            "resisted_loads".into(),
            Field {
                entered: None,
                offered: Some(list(&[id])),
            },
        );
        refuses(data.clone(), "MODEL-OFFER", "case[my-case].resisted_loads");
    }
    let bad = data.records.last_mut().unwrap();
    put(bad, "loads", list(&["extra"]));
    bad.fields.insert(
        "resisted_loads".into(),
        Field {
            entered: None,
            offered: Some(list(&["extra"])),
        },
    );
    round_trip(&data);
}

#[test]
fn no_default_material_or_factor_and_no_silent_restraining_of_imports() {
    for (kind, key, value) in [
        ("material", "elastic_modulus", q(1.0, "Pa")),
        ("section", "outside_diameter", q(2., "in")),
        ("bend", "flexibility_in_plane", q(0.9, "1")),
        ("intensification", "out_of_plane", q(1.1, "1")),
        ("term", "factor", q(2., "1")),
        ("term", "factor", q(1., "K")),
        ("case", "category", text("custom")),
        ("support_choice", "behaviour", text("locked")),
    ] {
        let mut row = record(kind, "x");
        row.fields.insert(
            key.to_string(),
            Field {
                offered: Some(value),
                entered: None,
            },
        );
        let issue = refuses(draft(vec![row]), "MODEL-OFFER", &format!("{kind}[x].{key}"));
        assert!(issue.message.contains("offered value"));
    }
    let mut s = record("support", "u");
    put(&mut s, "family", text("undefined"));
    put(&mut s, "source_name", text("file support"));
    put(&mut s, "source_symbol", text("cross"));
    round_trip(&draft(vec![s.clone()]));
    put(&mut s, "restraints", list(&["UZ"]));
    let issue = refuses(draft(vec![s]), "MODEL-UNDEFINED", "support[u].restraints");
    assert!(issue.message.contains("undefined support"));
    for (kind, field) in [
        ("material", "elastic_modulus"),
        ("section", "wall_thickness"),
        ("section", "outside_diameter"),
        ("bend", "flexibility_in_plane"),
        ("bend", "flexibility_out_of_plane"),
        ("intensification", "in_plane"),
        ("intensification", "out_of_plane"),
    ] {
        let t = &MODEL.records[kind].fields[field];
        assert_eq!(MODEL.types[t].offer, None);
    }
}

#[test]
fn hydrostatic_inputs_do_not_require_or_inherit_an_operating_condition() {
    let mut hydro = record("case", "test");
    put(&mut hydro, "hydrostatic", Datum::Flag(true));
    let mut test = record("test_values", "hydro");
    put(&mut test, "element", text("P"));
    put(&mut test, "case", text("test"));
    let mut data = draft(vec![test, hydro, record("pipe", "P"), record("pipe", "Q")]);
    assert!(round_trip(&data)
        .get("hydro")
        .unwrap()
        .entered("contents_density")
        .is_none());
    let inputs = [
        ("pressure", "reuse_pressure", q(2., "MPa"), q(1., "MPa")),
        (
            "temperature",
            "reuse_temperature",
            q(80., "degF"),
            q(250., "degF"),
        ),
        (
            "contents_density",
            "reuse_contents",
            q(900., "kg/m^3"),
            q(720., "kg/m^3"),
        ),
    ];
    let mut operating = record("operating_values", "hot");
    put(&mut operating, "condition", text("A"));
    put(&mut operating, "element", text("P"));
    for (field, _, cold, hot) in &inputs {
        put(&mut data.records[0], field, cold.clone());
        put(&mut operating, field, hot.clone());
    }
    round_trip(&data);
    data.records
        .extend([record("condition", "A"), operating.clone()]);
    let mut second = operating.clone();
    second.id = "other".into();
    put(&mut second, "element", text("Q"));
    put(&mut second, "pressure", q(100., "Pa"));
    data.records.push(second);
    round_trip(&data);
    let mut named = data.clone();
    let test = &mut named.records[0];
    test.fields.remove("contents_density");
    put(test, "contents_name", text("independent fill"));
    put(test, "reuse_contents", text("hot"));
    let problem = refuses(
        named.clone(),
        "MODEL-REUSE",
        "test_values[hydro].reuse_contents",
    );
    assert!(problem.message.contains("contents"));
    named.records[0].fields.remove("reuse_contents");
    named.records[0].fields.remove("pressure");
    put(&mut named.records[0], "reuse_pressure", text("hot"));
    round_trip(&named);
    for (field, reuse, _, _) in &inputs {
        let mut single = data.clone();
        put(&mut single.records[0], reuse, text("hot"));
        let path = format!("test_values[hydro].{reuse}");
        assert!(refuses(single.clone(), "MODEL-REUSE", &path)
            .message
            .contains(field));
        single.records[0].fields.remove(*field);
        let saved = round_trip(&single);
        let chosen = saved.get("hydro").unwrap();
        assert_eq!(chosen.text(reuse), Some("hot"));
        assert_eq!(chosen.entered(field), None);
        for (other, link, cold, _) in &inputs {
            if other != field {
                assert_eq!(chosen.entered(other), Some(cold));
                assert_eq!(chosen.text(link), None);
            }
        }
        put(&mut single.records[0], reuse, text("other"));
        refuses(single, "MODEL-REUSE", &path);
    }
    let mut repeated = operating;
    repeated.id = "duplicate".into();
    data.records.push(repeated);
    assert!(refuses(
        data,
        "MODEL-ASSIGNMENT",
        "operating_values[duplicate].element"
    )
    .message
    .contains("A and P"));
}

#[test]
fn bare_weights_and_bend_planes_remain_user_choices() {
    let mut bend = record("bend", "b");
    put(&mut bend, "imported_weight", q(5., "kg/m"));
    put(&mut bend, "section_weight", q(42.0, "N/m"));
    put(&mut bend, "conversion_gravity", q(9.81, "m/s^2"));
    put(&mut bend, "conversion_basis", text("mass_per_length"));
    put(&mut bend, "flexibility_in_plane", q(1.5, "1"));
    put(&mut bend, "flexibility_out_of_plane", q(2.75, "1"));
    assert!(round_trip(&draft(vec![bend.clone()]))
        .get("b")
        .unwrap()
        .text("bare_basis")
        .is_none());
    for choice in ["imported", "from_section"] {
        put(&mut bend, "bare_basis", text(choice));
        put(
            &mut bend,
            "conversion_basis",
            text(if choice == "imported" {
                "mass_per_length"
            } else {
                "force_per_length"
            }),
        );
        let m = round_trip(&draft(vec![bend.clone()]));
        let read = m.get("b").unwrap();
        assert_eq!(read.text("bare_basis"), Some(choice));
        assert_eq!(read.quantity("imported_weight").unwrap().unit, "kg/m");
        assert_eq!(read.quantity("section_weight").unwrap().unit, "N/m");
        assert_ne!(
            read.quantity("flexibility_in_plane"),
            read.quantity("flexibility_out_of_plane")
        );
    }
}

#[test]
fn only_kept_octets_take_the_byte_bounds() {
    for payload in [
        r#"{"other":[{"kept":[{"bytes":[1.5]}]}]}"#,
        r#"{"records":[{"other":[{"bytes":[1.5]}]}]}"#,
        r#"{"records":[{"kept":[{"other":[1.5]}]}]}"#,
    ] {
        assert_eq!(Model::open(payload).unwrap_err()[0].code, "MODEL-SHAPE");
    }
    assert_eq!(
        Model::open(r#"{"records":[{"kept":[{"bytes":[1.5]}]}]}"#).unwrap_err()[0].code,
        "MODEL-TEXT"
    );
}

#[test]
fn source_identity_and_confirmation_do_not_depend_on_notes_or_a_library_name_alone() {
    let mut states = BTreeSet::new();
    for digest in ["0".repeat(64), "1".repeat(64)] {
        let mut item = record("material", "m");
        put(&mut item, "elastic_modulus", q(2.0, "Pa"));
        let entry = item
            .fields
            .get_mut("elastic_modulus")
            .unwrap()
            .entered
            .as_mut()
            .unwrap();
        entry.source = Attribution {
            author: Author::Assistant,
            pending: true,
            note: None,
            confirmation: None,
            origin: Origin::Library {
                file: "both".into(),
                version: "same".into(),
                content_sha256: digest,
                record: "sample".into(),
            },
        };
        let mut data = draft(vec![item]);
        let previous = round_trip(&data);
        let current = &mut data.records[0]
            .fields
            .get_mut("elastic_modulus")
            .unwrap()
            .entered
            .as_mut()
            .unwrap()
            .source;
        current.pending = false;
        current.confirmation = Some(Confirmation {
            by: Author::Person,
            change: "c".into(),
        });
        let confirmed = previous.changed(data.clone()).unwrap();
        assert_eq!(confirmed.state_id(), round_trip(&data).state_id());
        let source = |m: &Model| {
            m.get("m").unwrap().fields["elastic_modulus"]
                .entered
                .as_ref()
                .unwrap()
                .source
                .clone()
        };
        assert_eq!(source(&previous).origin, source(&confirmed).origin);
        assert!(source(&previous).pending);
        assert!(!source(&confirmed).pending);
        assert!(states.insert(confirmed.state_id()));
        assert!(states.insert(previous.state_id()));
    }
}

#[test]
fn a_dependency_can_be_stored_for_correction_without_choosing_a_category_or_factor() {
    let mut a = record("case", "A");
    let mut b = record("case", "B");
    put(&mut a, "omit_lifted_in", text("B"));
    put(&mut b, "omit_lifted_in", text("A"));
    let mut first = record("term", "item");
    put(&mut first, "combination", text("difference"));
    put(&mut first, "operand", text("difference"));
    let mut group = record("combination", "difference");
    put(&mut group, "method", text("algebraic"));
    let open = round_trip(&draft(vec![a, b, group, first]));
    assert_eq!(open.get("A").unwrap().text("omit_lifted_in"), Some("B"));
    assert_eq!(open.get("B").unwrap().text("omit_lifted_in"), Some("A"));
    assert_eq!(open.get("item").unwrap().quantity("factor"), None);
    assert_eq!(open.get("difference").unwrap().text("category"), None);
    assert_eq!(open.get("B").unwrap().text("category"), None);
    assert!(open.straight_static_input().is_err());
    for value in [
        9007199254740991.,
        9007199254740992.,
        9007199254740994.,
        -0.0,
        -1.0e80,
        1.0e80,
    ] {
        let mut state = open.records().clone();
        put(&mut state.records[3], "factor", q(value, "1"));
        let read = round_trip(&state);
        assert_eq!(
            read.get("item")
                .unwrap()
                .quantity("factor")
                .unwrap()
                .value
                .to_bits(),
            value.to_bits()
        );
    }
}

#[test]
fn a_file_can_give_ends_and_labels_without_implying_dimensions_or_support_laws() {
    let mut row = record("unclassified", "component");
    put(&mut row, "ends", list(&["C", "A", "B"]));
    let file = Origin::Imported {
        file: "invented".into(),
        record: "row:35".into(),
    };
    row.source.origin = file.clone();
    let mut data = draft(vec![row]);
    for (key, category) in [
        ("A", "nozzle"),
        ("B", "equipment"),
        ("C", "closed"),
        ("join", "branch_open"),
    ] {
        let mut end = record("end", key);
        put(&mut end, "nominal_size", text("2 1/2"));
        put(&mut end, "nominal_system", text("inch"));
        put(&mut end, "kind", text(category));
        put(&mut end, "x", q(82., "in"));
        data.records.push(end);
    }
    let mut branch = record("olet", "branch");
    put(&mut branch, "open_connection", Datum::Flag(true));
    put(&mut branch, "ends", list(&["join"]));
    data.records.push(branch);
    let mut unassigned = record("support", "mark");
    put(&mut unassigned, "family", text("undefined"));
    put(&mut unassigned, "source_name", text("stand"));
    put(&mut unassigned, "source_symbol", text("S-20"));
    data.records.push(unassigned);
    let model = round_trip(&data);
    let component = model.get("component").unwrap();
    assert_eq!(component.list("ends").unwrap(), ["C", "A", "B"]);
    assert_eq!(component.source.origin, file);
    assert!(component.entered("section").is_none());
    assert!(component.entered("material").is_none());
    assert!(model.get("mark").unwrap().list("restraints").is_none());
    assert!(model.get("branch").unwrap().text("run_node").is_none());
}

#[test]
fn one_weight_selection_and_one_test_support_choice_apply_only_where_entered() {
    assert!(!MODEL.records["section"].fields.contains_key("bare_basis"));
    let mut pipe = record("pipe", "P");
    put(&mut pipe, "imported_weight", q(5.0, "kg/m"));
    put(&mut pipe, "section_weight", q(5.0 * 9.81, "N/m"));
    put(&mut pipe, "conversion_gravity", q(9.81, "m/s^2"));
    put(&mut pipe, "conversion_basis", text("force_per_length"));
    let mut data = draft(vec![pipe, record("support", "A")]);
    for (id, behaviour) in [
        ("operating", "as_designed"),
        ("test", "locked"),
        ("off", "left_out"),
    ] {
        let mut case = record("case", id);
        put(&mut case, "friction_active", Datum::Flag(true));
        let mut row = record("support_choice", &format!("choice-{id}"));
        put(&mut row, "case", text(id));
        put(&mut row, "support", text("A"));
        put(&mut row, "behaviour", text(behaviour));
        put(&mut row, "friction_override", Datum::Flag(false));
        if id == "test" {
            put(&mut case, "hydrostatic", Datum::Flag(true));
        }
        data.records.extend([case, row]);
    }
    let held = round_trip(&data);
    let read = held.get("P").unwrap();
    assert!(read.text("bare_basis").is_none());
    assert_eq!(
        read.quantity("imported_weight").unwrap().value
            * read.quantity("conversion_gravity").unwrap().value,
        read.quantity("section_weight").unwrap().value
    );
    for (id, behaviour) in [
        ("operating", "as_designed"),
        ("test", "locked"),
        ("off", "left_out"),
    ] {
        let row = held.get(&format!("choice-{id}")).unwrap();
        assert_eq!(row.text("behaviour"), Some(behaviour));
        assert_eq!(row.entered("friction_override"), Some(&Datum::Flag(false)));
        assert_eq!(
            held.get(id).unwrap().entered("friction_active"),
            Some(&Datum::Flag(true))
        );
    }
    let mut duplicate = data.records[3].clone();
    duplicate.id = "another".into();
    data.records.push(duplicate);
    refuses(data, "MODEL-ASSIGNMENT", "support_choice[another].support");
}

#[test]
fn mill_tolerance_keeps_the_chosen_length_or_fraction_without_conversion() {
    for (amount, unit) in [(1.25, "mm"), (0.05, "in"), (0.001, "m"), (0.125, "1")] {
        let mut section = record("section", "S");
        put(&mut section, "mill_tolerance", q(amount, unit));
        let model = round_trip(&draft(vec![section]));
        let saved = model.get("S").unwrap();
        assert_eq!(saved.entered("mill_tolerance"), Some(&q(amount, unit)));
        assert_eq!(saved.entered("corrosion_allowance"), None);
    }
    let mut section = record("section", "S");
    put(&mut section, "mill_tolerance", q(12., "N"));
    refuses(
        draft(vec![section]),
        "MODEL-VALUE",
        "section[S].mill_tolerance",
    );
}

#[test]
fn eccentric_weight_force_and_reducer_offset_have_separate_locations() {
    let mut reducer = record("reducer", "R");
    let mut valve = record("valve", "V");
    let mut action = record("point_load", "point");
    let mut occasional = record("occasional_load", "event");
    for (axis, amount, unit) in [("x", 3., "mm"), ("y", -0.25, "in"), ("z", 0.062, "m")] {
        put(
            &mut reducer,
            &format!("eccentric_offset_{axis}"),
            q(amount, unit),
        );
        put(
            &mut valve,
            &format!("centre_of_gravity_{axis}"),
            q(-amount, unit),
        );
        put(
            &mut action,
            &format!("eccentricity_{axis}"),
            q(2. * amount, unit),
        );
        put(
            &mut occasional,
            &format!("eccentricity_{axis}"),
            q(3. * amount, unit),
        );
    }
    put(&mut valve, "component_weight", q(250., "N"));
    for load in [&mut action, &mut occasional] {
        put(load, "element", text("pipe"));
        put(load, "distance", q(7., "m"));
        put(load, "force_y", q(1., "kN"));
    }
    let mut data = draft(vec![
        record("pipe", "pipe"),
        reducer,
        valve,
        action,
        occasional,
    ]);
    let state = round_trip(&data);
    assert_eq!(
        state.get("V").unwrap().entered("centre_of_gravity_y"),
        Some(&q(0.25, "in"))
    );
    assert_eq!(
        state.get("event").unwrap().entered("eccentricity_y"),
        Some(&q(-0.75, "in"))
    );
    assert_eq!(state.get("R").unwrap().entered("offset_x"), None);
    data.records.push(record("node", "n"));
    put(&mut data.records[4], "node", text("n"));
    refuses(data, "MODEL-LOAD-LOCATION", "occasional_load[event].node");
}

#[test]
fn a_point_can_be_attached_to_a_station_or_node_and_never_both() {
    let mut data = draft(vec![
        record("node", "root"),
        record("pipe", "run"),
        record("point_load", "F"),
    ]);
    let load = &mut data.records[2];
    put(load, "element", text("run"));
    put(load, "distance", q(7.0, "m"));
    put(load, "force_y", q(1000., "N"));
    let model = round_trip(&data);
    let action = model.get("F").unwrap();
    assert_eq!(action.text("element"), Some("run"));
    assert_eq!(action.quantity("distance").unwrap().value, 7.);
    put(&mut data.records[2], "node", text("root"));
    let issue = refuses(data.clone(), "MODEL-LOAD-LOCATION", "point_load[F].node");
    assert!(issue.message.contains("one location"));
    for missing in ["distance", "element"] {
        let mut partial = data.clone();
        partial.records[2].fields.remove(missing);
        refuses(partial, "MODEL-LOAD-LOCATION", "point_load[F].node");
    }
}

#[test]
fn library_stiffnesses_keep_their_units_reference_and_actual_source_separately() {
    let mut valve = record("valve", "V");
    put(&mut valve, "stiffness_scale", q(1.0e5, "1"));
    put(&mut valve, "linear_stiffness", q(1300., "N/m"));
    put(&mut valve, "rotational_stiffness", q(800., "N*m/rad"));
    put(
        &mut valve,
        "modifier_source",
        text("invented dimension sheet"),
    );
    let applied = Attribution {
        origin: Origin::Library {
            file: "components".into(),
            version: "7".into(),
            content_sha256: "6".repeat(64),
            record: "component:2".into(),
        },
        author: Author::Assistant,
        pending: true,
        confirmation: None,
        note: Some("trial selection".into()),
    };
    for field in valve.fields.values_mut() {
        field.entered.as_mut().unwrap().source = applied.clone();
    }
    let model = round_trip(&draft(vec![valve.clone()]));
    let supplied = model.get("V").unwrap();
    assert_eq!(
        supplied.text("modifier_source"),
        Some("invented dimension sheet")
    );
    assert_eq!(supplied.entered("geometry_source"), None);
    assert_eq!(supplied.quantity("linear_stiffness").unwrap().value, 1300.);
    assert_eq!(
        supplied.quantity("rotational_stiffness").unwrap().unit,
        "N*m/rad"
    );
    assert_eq!(
        supplied.fields["modifier_source"]
            .entered
            .as_ref()
            .unwrap()
            .source,
        applied
    );
    put(&mut valve, "rotational_stiffness", q(800., "N/m"));
    refuses(
        draft(vec![valve]),
        "MODEL-VALUE",
        "valve[V].rotational_stiffness",
    );
}

#[test]
fn display_units_and_rule_pack_references_keep_their_own_vocabulary() {
    let mut data = draft(vec![record("rule_pack_ref", "rules")]);
    put(&mut data.project, "display_length", text("Pa"));
    refuses(
        data.clone(),
        "MODEL-VALUE",
        "project[project:A].display_length",
    );
    put(&mut data.project, "display_length", text("mm"));
    put(&mut data.records[0], "checksum", text("unknown"));
    refuses(data.clone(), "MODEL-VALUE", "rule_pack_ref[rules].checksum");
    put(&mut data.records[0], "checksum", text(&"a".repeat(64)));
    put(&mut data.records[0], "redistribution_status", text("typo"));
    refuses(
        data.clone(),
        "MODEL-VALUE",
        "rule_pack_ref[rules].redistribution_status",
    );
    put(
        &mut data.records[0],
        "redistribution_status",
        text("unknown"),
    );
    round_trip(&data);
}
#[test]
fn edits_cannot_introduce_original_attributes_by_copying_or_replacing_a_record() {
    let mut old = record("pipe", "original");
    old.kept.push(kept("a", AttributeKind::FreeText));
    let initial = round_trip(&draft(vec![old.clone()]));
    let mut replacement = old.clone();
    replacement.id = "copy".into();
    replacement.kept[0].id = "b".into();
    for rows in [
        vec![old.clone(), replacement.clone()],
        vec![replacement.clone()],
    ] {
        let data = draft(rows);
        let error = initial.changed(data.clone()).unwrap_err();
        assert_eq!(error[0].path, "pipe[copy].kept");
        assert_eq!(error[0].code, "MODEL-KEPT");
        assert_eq!(
            initial
                .changed_text(&serde_json::to_string(&data).unwrap())
                .unwrap_err(),
            error
        );
    }
    replacement.kept.clear();
    let edited = initial
        .changed(draft(vec![old.clone(), replacement]))
        .unwrap();
    assert_eq!(edited.get("original").unwrap().kept, old.kept);
    assert!(edited.get("copy").unwrap().kept.is_empty());
    let no_records = initial.changed(draft(vec![])).unwrap();
    assert!(no_records.changed(draft(vec![old])).is_err());
}

#[test]
fn line_membership_cannot_disagree_between_the_line_and_the_element() {
    let mut pipe = record("pipe", "P");
    put(&mut pipe, "line", text("L"));
    let line = record("line", "L");
    let other = record("line", "second");
    let mut data = draft(vec![pipe, line, other]);
    round_trip(&data);
    put(&mut data.records[1], "elements", list(&[]));
    refuses(data.clone(), "MODEL-LINE", "pipe[P].line");
    put(&mut data.records[1], "elements", list(&["P"]));
    round_trip(&data);
    put(&mut data.records[2], "elements", list(&["P"]));
    let conflict = refuses(data.clone(), "MODEL-LINE", "line[second].elements");
    assert!(conflict.message.contains("P") && conflict.message.contains("L"));
    data.records[1].fields.clear();
    refuses(data.clone(), "MODEL-LINE", "pipe[P].line");
    data.records.reverse();
    refuses(data.clone(), "MODEL-LINE", "pipe[P].line");
    put(&mut data.records[2], "line", text("second"));
    round_trip(&data);
}

#[test]
fn a_named_open_branch_end_cannot_be_recorded_as_joined() {
    let mut end = record("end", "end");
    put(&mut end, "kind", text("branch_open"));
    let mut outlet = record("olet", "O");
    put(&mut outlet, "open_connection", Datum::Flag(false));
    let mut data = draft(vec![outlet, end]);
    round_trip(&data);
    put(&mut data.records[0], "ends", list(&["end"]));
    refuses(data.clone(), "MODEL-CONNECTION", "olet[O].open_connection");
    put(&mut data.records[1], "kind", text("connected"));
    round_trip(&data);
    put(&mut data.records[0], "ends", list(&["gone"]));
    refuses(data, "MODEL-VALUE", "olet[O].ends");
}

#[test]
fn the_selected_weight_determines_the_dimension_of_the_source_for_conversion() {
    let mut incomplete = record("pipe", "missing");
    put(&mut incomplete, "bare_basis", text("imported"));
    put(&mut incomplete, "conversion_basis", text("mass_per_length"));
    put(&mut incomplete, "entered_weight", q(30., "N/m"));
    let held = round_trip(&draft(vec![incomplete]));
    assert!(held
        .get("missing")
        .unwrap()
        .quantity("imported_weight")
        .is_none());
    for (choice, field) in [
        ("imported", "imported_weight"),
        ("from_section", "section_weight"),
        ("entered", "entered_weight"),
    ] {
        for (unit, source, other) in [
            ("kg/m", "mass_per_length", "force_per_length"),
            ("N/m", "force_per_length", "mass_per_length"),
        ] {
            let mut pipe = record("pipe", "P");
            put(&mut pipe, "bare_basis", text(choice));
            put(&mut pipe, field, q(3., unit));
            round_trip(&draft(vec![pipe.clone()]));
            put(&mut pipe, "conversion_basis", text(source));
            round_trip(&draft(vec![pipe.clone()]));
            put(&mut pipe, "conversion_basis", text(other));
            let issue = refuses(
                draft(vec![pipe]),
                "MODEL-WEIGHT",
                "pipe[P].conversion_basis",
            );
            assert!(issue.message.contains(unit) && issue.message.contains(field));
        }
    }
}

#[test]
fn a_historical_origin_remains_traceable_after_its_source_is_gone() {
    let mut pipe = record("pipe", "P");
    put(&mut pipe, "name", text("new line"));
    let previous = record("pipe", "earlier");
    for origin in [
        Origin::Carried {
            record: "earlier".into(),
            field: "name".into(),
        },
        Origin::Proposed {
            proposal: "chosen-at-entry".into(),
        },
    ] {
        pipe.fields
            .get_mut("name")
            .unwrap()
            .entered
            .as_mut()
            .unwrap()
            .source
            .origin = origin.clone();
        let data = draft(vec![previous.clone(), pipe.clone()]);
        let start = round_trip(&data);
        let edited = start.changed(draft(vec![pipe.clone()])).unwrap();
        let closed = Model::open(edited.stored()).unwrap();
        assert!(closed.get("earlier").is_none());
        assert_eq!(
            closed.get("P").unwrap().fields["name"]
                .entered
                .as_ref()
                .unwrap()
                .source
                .origin,
            origin
        );
    }
}
#[test]
fn condition_selection_applies_to_the_named_quantity_only() {
    let mut cold = record("operating_values", "cold-pipe");
    put(&mut cold, "condition", text("cold"));
    put(&mut cold, "element", text("P"));
    put(&mut cold, "temperature", q(2.5, "degC"));
    put(&mut cold, "pressure", q(1., "MPa"));
    let mut hot = record("operating_values", "hot-pipe");
    put(&mut hot, "condition", text("hot"));
    put(&mut hot, "element", text("P"));
    put(&mut hot, "pressure", q(1.8, "MPa"));
    put(&mut hot, "temperature", q(156., "degC"));
    let mut pressure = record("pressure_load", "test-pressure");
    put(&mut pressure, "elements", list(&["P"]));
    put(&mut pressure, "pressure", q(2., "MPa"));
    let mut selected = record("case", "service");
    put(&mut selected, "loads", list(&["test-pressure"]));
    put(&mut selected, "temperature_condition", text("cold"));
    let mut data = draft(vec![
        selected,
        record("condition", "hot"),
        record("condition", "cold"),
        record("pipe", "P"),
        cold,
        hot,
        pressure,
    ]);
    let base = round_trip(&data);
    assert!(base
        .get("service")
        .unwrap()
        .text("pressure_condition")
        .is_none());
    assert!(base
        .get("service")
        .unwrap()
        .text("contents_condition")
        .is_none());
    put(&mut data.records[0], "pressure_condition", text("hot"));
    put(&mut data.records[0], "contents_condition", text("cold"));
    let next = round_trip(&data);
    let case = next.get("service").unwrap();
    assert_eq!(case.text("temperature_condition"), Some("cold"));
    assert_eq!(case.text("pressure_condition"), Some("hot"));
    assert_eq!(case.text("contents_condition"), Some("cold"));
    assert_eq!(
        next.get("test-pressure").unwrap().entered("pressure"),
        Some(&q(2., "MPa"))
    );
    assert_eq!(
        next.get("hot-pipe").unwrap().entered("pressure"),
        Some(&q(1.8, "MPa"))
    );
    put(&mut data.records[0], "condition", text("hot"));
    refuses(data, "MODEL-FIELD", "case[service].condition");
}

#[test]
fn an_untied_joint_cannot_claim_an_active_rod() {
    let mut joint = record("expansion_joint", "joint");
    put(&mut joint, "hardware", text("untied"));
    let mut data = draft(vec![joint, record("tie_rod", "rod")]);
    round_trip(&data);
    put(&mut data.records[0], "rods", list(&[]));
    round_trip(&data);
    put(&mut data.records[0], "rods", list(&["rod"]));
    let issue = refuses(data.clone(), "MODEL-RODS", "expansion_joint[joint].rods");
    assert!(issue.message.contains("untied"));
    put(
        &mut data.records[0],
        "hardware",
        text("explicit_axial_rods_v1"),
    );
    round_trip(&data);
}

#[test]
fn wind_exposure_distinguishes_whole_partial_empty_and_unanswered() {
    let mut load = record("wind_load", "wind");
    put(&mut load, "elements", list(&["whole"]));
    let mut portion = record("pipe", "partial");
    put(&mut portion, "added_weight", q(16., "N/m"));
    put(&mut portion, "added_weight_axis", text("-Y"));
    let mut case = record("case", "case");
    put(&mut case, "use_added_weight", Datum::Flag(true));
    put(&mut case, "use_wind_exposure", Datum::Flag(false));
    put(&mut case, "loads", list(&["wind"]));
    let mut data = draft(vec![load, record("pipe", "whole"), portion, case]);
    let absent = round_trip(&data);
    assert!(absent.get("wind").unwrap().list("spans").is_none());
    put(&mut data.records[0], "spans", list(&[]));
    let none = round_trip(&data);
    assert_ne!(none.state_id(), absent.state_id());
    for (id, a, b) in [("a", 0.1, 0.4), ("b", 0.6, 0.875)] {
        let mut span = record("wind_span", id);
        put(&mut span, "element", text("partial"));
        put(&mut span, "start_fraction", q(a, "1"));
        put(&mut span, "end_fraction", q(b, "1"));
        data.records.push(span);
    }
    put(&mut data.records[0], "spans", list(&["a", "b"]));
    let stored = round_trip(&data);
    assert_eq!(
        stored.get("wind").unwrap().list("spans").unwrap(),
        ["a", "b"]
    );
    assert_eq!(
        stored.get("wind").unwrap().list("elements").unwrap(),
        ["whole"]
    );
    assert_eq!(
        stored.get("a").unwrap().entered("start_fraction"),
        Some(&q(0.1, "1"))
    );
    assert_eq!(
        stored.get("b").unwrap().entered("end_fraction"),
        Some(&q(0.875, "1"))
    );
    put(&mut data.records[0], "spans", list(&["whole"]));
    refuses(data, "MODEL-VALUE", "wind_load[wind].spans");
}
#[test]
fn a_case_selects_material_points_by_one_shared_basis_or_an_interpolation_temperature() {
    let mut case = record("case", "C");
    put(&mut case, "modulus_basis", text("hot"));
    let mut items = vec![case, record("material_basis", "hot")];
    for (material, id, e, unit) in [
        ("steel", "point1", 180., "GPa"),
        ("second", "point2", 80., "GPa"),
    ] {
        let mut point = record("material_point", id);
        put(&mut point, "basis", text("hot"));
        put(&mut point, "material", text(material));
        put(&mut point, "temperature", q(175., "degC"));
        put(&mut point, "elastic_modulus", q(e, unit));
        items.extend([record("material", material), point]);
    }
    let mut data = draft(items);
    let original = round_trip(&data);
    assert_eq!(
        original.get("C").unwrap().text("modulus_basis"),
        Some("hot")
    );
    let mut duplicate = data.records[3].clone();
    duplicate.id = "another".into();
    let mut repeated = data.clone();
    repeated.records.push(duplicate);
    refuses(
        repeated,
        "MODEL-ASSIGNMENT",
        "material_point[another].material",
    );
    let mut bad = data.clone();
    put(&mut bad.records[0], "modulus_basis", text("point1"));
    refuses(bad, "MODEL-VALUE", "case[C].modulus_basis");
    put(
        &mut data.records[0],
        "modulus_basis_temperature",
        q(210., "degF"),
    );
    let issue = refuses(
        data.clone(),
        "MODEL-MODULUS",
        "case[C].modulus_basis_temperature",
    );
    assert!(issue.message.contains("named basis"));
    data.records[0].fields.remove("modulus_basis");
    let interpolated = round_trip(&data);
    let choice = interpolated.get("C").unwrap();
    assert!(choice.text("modulus_basis").is_none());
    assert_eq!(
        choice.entered("modulus_basis_temperature"),
        Some(&q(210., "degF"))
    );
    assert!(choice.text("temperature_condition").is_none());
}

#[test]
fn a_uniform_wind_is_explicit_and_separate_from_a_profile() {
    let mut load = record("wind_load", "W");
    put(&mut load, "uniform_pressure", q(355., "Pa"));
    put(&mut load, "shape_factor", q(0.8, "1"));
    let mut data = draft(vec![load, record("wind_profile", "profile")]);
    let flat = round_trip(&data);
    assert!(flat.get("W").unwrap().text("profile").is_none());
    put(&mut data.records[0], "profile", text("profile"));
    let issue = refuses(data.clone(), "MODEL-WIND", "wind_load[W].uniform_pressure");
    assert!(issue.message.contains("profile"));
    data.records[0].fields.remove("uniform_pressure");
    let variable = round_trip(&data);
    assert_eq!(variable.get("W").unwrap().text("profile"), Some("profile"));
    assert_eq!(
        variable.get("W").unwrap().entered("shape_factor"),
        Some(&q(0.8, "1"))
    );
}

#[test]
fn an_arc_wide_pair_requires_a_bend_without_a_distance_or_an_overlapping_pair() {
    let mut pair = record("intensification", "pair");
    put(&mut pair, "element", text("arc"));
    put(&mut pair, "place", text("whole_bend"));
    put(&mut pair, "in_plane", q(2., "1"));
    put(&mut pair, "out_of_plane", q(3., "1"));
    let data = draft(vec![record("bend", "arc"), pair.clone()]);
    let original = round_trip(&data);
    let code = "MODEL-INTENSIFICATION";
    let mut pipe = data.clone();
    pipe.records[0].kind = "pipe".into();
    assert!(original.changed(pipe.clone()).is_err());
    refuses(pipe, code, "intensification[pair].element");
    let mut station = data.clone();
    put(&mut station.records[1], "distance", q(1., "m"));
    refuses(station, code, "intensification[pair].distance");
    for place in ["whole_bend", "start", "end", "along"] {
        let mut conflict = data.clone();
        let mut other = pair.clone();
        other.id = "other".into();
        put(&mut other, "place", text(place));
        if place == "along" {
            put(&mut other, "distance", q(0.2, "m"));
        }
        conflict.records.push(other);
        refuses(conflict.clone(), code, "intensification[other].place");
        conflict.records.reverse();
        refuses(conflict, code, "intensification[pair].place");
    }
}

#[test]
fn a_tee_keeps_distinct_factors_for_the_header_and_the_branch() {
    let mut data = draft(vec![record("tee", "tee")]);
    for (id, k) in [("header", 1.4), ("branch", 2.15)] {
        let mut factor = record("intensification", id);
        put(&mut factor, "element", text("tee"));
        put(&mut factor, "place", text(id));
        put(&mut factor, "in_plane", q(k, "1"));
        put(&mut factor, "out_of_plane", q(k + 0.25, "1"));
        data.records.push(factor)
    }
    round_trip(&data);
}

#[test]
fn literals_use_the_field_domain_and_live_references_still_need_a_matching_record() {
    let domain = |kind: &str, field: &str| &MODEL.types[&MODEL.records[kind].fields[field]];
    let x = domain("node", "x");
    assert!(x.accepts_literal(&q(-0.0, "mm")));
    assert!(!x.accepts_literal(&q(1., "Pa")));
    assert!(!x.accepts_literal(&text("1.0")));
    let node = domain("support", "node");
    let members = domain("line", "elements");
    assert!(node.accepts_literal(&text("N")));
    assert!(members.accepts_literal(&list(&["one", "two"])));
    assert!(!members.accepts_literal(&list(&["one", "one"])));
    for invalid in ["", " ", " N", "N "] {
        assert!(!node.accepts_literal(&text(invalid)));
        assert!(!members.accepts_literal(&list(&["one", invalid])));
    }
    let mut support = record("support", "S");
    put(&mut support, "node", text("N"));
    for extra in [vec![], vec![record("line", "N")]] {
        let mut data = draft(extra);
        data.records.push(support.clone());
        refuses(data, "MODEL-VALUE", "support[S].node");
    }
    round_trip(&draft(vec![support, record("node", "N")]));
}

#[test]
fn objects_cannot_be_replaced_by_positional_arrays() {
    let mut n = record("node", "A");
    put(&mut n, "x", q(1.0, "m"));
    put(&mut n, "tags", list(&["a", "b"]));
    let mut s = record("support", "S");
    s.kept.push(kept("a", AttributeKind::Numbered));
    let good = round_trip(&draft(vec![n, s]));
    let mut raw: serde_json::Value = serde_json::from_str(good.stored()).unwrap();
    raw["project"]["kept"] = json!([]);
    raw["records"][0]["kept"] = json!([]);
    assert_eq!(
        Model::open(&raw.to_string()).unwrap().stored(),
        good.stored()
    );
    let node = &raw["records"][0];
    let source = &node["source"];
    let x = &node["fields"]["x"];
    let file = &raw["records"][1]["kept"][0];
    for (path, replacement) in [
        ("", json!(["1.0.0", raw["project"], raw["records"]])),
        ("/project", json!(["project:A", "project", source, {}, []])),
        (
            "/records/0",
            json!(["A", "node", source, node["fields"], []]),
        ),
        (
            "/records/0/source",
            json!([source["origin"], "person", false]),
        ),
        ("/records/0/fields/x", json!([x["entered"]])),
        (
            "/records/0/fields/x/entered",
            json!([x["entered"]["value"], source]),
        ),
        ("/records/0/fields/x/entered/value", json!([1, "m"])),
        (
            "/records/1/kept/0",
            json!([
                "a",
                "numbered",
                "layout:A",
                "row:217",
                "WALL",
                file["bytes"]
            ]),
        ),
    ] {
        let mut changed = raw.clone();
        *changed.pointer_mut(path).unwrap() = replacement;
        let wire = changed.to_string();
        let errors = Model::open(&wire).unwrap_err();
        assert_eq!(errors[0].code, "MODEL-SHAPE", "{path}");
        assert_eq!(good.changed_text(&wire).unwrap_err(), errors);
        assert_eq!(validate_model_document(&changed), errors);
    }
}

fn split_states() -> (Draft, Draft) {
    let mut pipe = record("pipe", "old");
    put(&mut pipe, "from_node", text("a"));
    put(&mut pipe, "to_node", text("b"));
    pipe.kept = vec![
        kept("wall", AttributeKind::Numbered),
        kept("wall:", AttributeKind::FreeText),
    ];
    let mut before = draft(vec![
        pipe.clone(),
        record("node", "a"),
        record("node", "b"),
        record("line", "tail:wall"),
    ]);
    for (key, value) in [("x", 4.), ("y", 2.), ("z", -1.)] {
        put(&mut before.records[1], key, q(0., "m"));
        put(&mut before.records[2], key, q(value, "m"));
    }
    let mut after = before.clone();
    put(&mut after.records[0], "to_node", text("join"));
    let mut join = record("node", "join");
    for (key, value) in [("x", 1000.), ("y", 500.), ("z", -250.)] {
        put(&mut join, key, q(value, "mm"));
    }
    after.records.push(join);
    pipe.kept.clear();
    pipe.id = "tail".into();
    put(&mut pipe, "from_node", text("join"));
    after.records.push(pipe);
    (before, after)
}

#[test]
fn every_way_to_make_a_state_gives_the_same_text_identity_and_refusal() {
    let (before, after) = split_states();
    let previous = open(&before);
    let split = |data: Draft| previous.changed_after_pipe_split(data, "old", "tail");
    let mut moved = before.clone();
    put(&mut moved.records[1], "x", q(-0., "m"));
    let written = serde_json::to_string(&moved).unwrap();
    let finished = split(after.clone()).unwrap();
    for (made, data, at_once) in [
        (Model::open(&written), &moved, true),
        (Model::from_records(moved.clone()), &moved, true),
        (previous.changed(moved.clone()), &moved, false),
        (previous.changed_text(&written), &moved, true),
        (split(after.clone()), finished.records(), false),
    ] {
        let state = made.unwrap();
        assert_eq!(state.is_written(), at_once);
        let unread = state.clone();
        let expected = round_trip(data);
        assert_eq!(state.stored(), expected.stored());
        assert_eq!(state.state_id(), expected.state_id());
        assert_eq!(unread.stored(), expected.stored());
        assert_eq!(unread.records(), expected.records());
    }
    let mut wrong = after;
    put(&mut wrong.records[1], "x", q(f64::INFINITY, "m"));
    let refused = Model::from_records(wrong.clone()).unwrap_err();
    assert_eq!(previous.changed(wrong.clone()).unwrap_err(), refused);
    assert_eq!(split(wrong.clone()).unwrap_err(), refused);
    put(&mut wrong.records[1], "x", q(0., "furlong"));
    let refused = Model::from_records(wrong.clone()).unwrap_err();
    let text = serde_json::to_string(&wrong).unwrap();
    assert_eq!(Model::open(&text).unwrap_err(), refused);
    assert_eq!(previous.changed(wrong.clone()).unwrap_err(), refused);
    assert_eq!(previous.changed_text(&text).unwrap_err(), refused);
    assert_eq!(split(wrong).unwrap_err(), refused);
}

#[test]
fn a_split_derives_opaque_originals_only_from_the_existing_pipe() {
    let (before, after) = split_states();
    let previous = open(&before);
    let original = &before.records[0].kept;
    let split = previous
        .changed_after_pipe_split(after.clone(), "old", "tail")
        .unwrap();
    let fresh = split.get("tail").unwrap();
    assert_eq!(&split.get("old").unwrap().kept, original);
    assert_eq!(fresh.kept.len(), 2);
    assert_eq!(fresh.kept[0].id, "tail:wall:");
    assert_eq!(fresh.kept[1].id, "tail:wall::");
    for (a, b) in fresh.kept.iter().zip(original) {
        let mut exact = a.clone();
        exact.id.clone_from(&b.id);
        assert_eq!(exact, *b);
    }
    assert_eq!(split.records().identities().len(), 11);
    assert_eq!(round_trip(split.records()).stored(), split.stored());
    assert_eq!(previous.records(), &before);
    for problem in [
        previous.changed(split.records().clone()).unwrap_err(),
        previous.changed_text(split.stored()).unwrap_err(),
        previous
            .changed_after_pipe_split(split.records().clone(), "old", "tail")
            .unwrap_err(),
    ] {
        assert_eq!(problem[0].code, "MODEL-KEPT");
        assert_eq!(problem[0].path, "pipe[tail].kept");
    }
    let mut forged = after;
    forged.records[0].kept[0].bytes[0] ^= 1;
    assert_eq!(
        previous
            .changed_after_pipe_split(forged, "old", "tail")
            .unwrap_err()[0]
            .path,
        "pipe[old].kept"
    );
}

#[test]
fn changing_a_pipe_is_not_authority_to_assign_its_file_information_elsewhere() {
    let (before, after) = split_states();
    let refuse = |src: &Draft, dst: &Draft, first: &str, second: &str| {
        let model = open(src);
        let issue = model
            .changed_after_pipe_split(dst.clone(), first, second)
            .unwrap_err();
        assert_eq!(issue[0].code, "MODEL-SPLIT");
        assert!(issue[0].is_blocking());
        assert_eq!(issue[0].path, format!("pipe[{first}]"));
        assert_eq!(issue[0].affected_refs, [first, second]);
        assert!(issue[0].message.contains(first));
        assert!(issue[0].message.contains(second));
        assert_eq!(model.records(), src);
    };
    refuse(&before, &after, "missing", "tail");
    refuse(&before, &after, "old", "missing");
    let mut no_old = after.clone();
    no_old.records.remove(0);
    refuse(&before, &no_old, "old", "tail");
    for key in ["from_node", "to_node"] {
        let mut unanswered = before.clone();
        unanswered.records[0].fields.remove(key);
        refuse(&unanswered, &after, "old", "tail");
    }
    let mut unopened = after.clone();
    unopened.records[0].fields.remove("to_node");
    refuse(&before, &unopened, "old", "tail");
    for i in [0, 5] {
        let mut other = after.clone();
        other.records[i].kind = "bend".into();
        refuse(&before, &other, "old", "tail");
    }
    let mut other = before.clone();
    other.records[0].kind = "bend".into();
    refuse(&other, &after, "old", "tail");
    let mut looped = before.clone();
    put(&mut looped.records[0], "to_node", text("a"));
    let mut loop_tail = after.clone();
    put(&mut loop_tail.records[5], "to_node", text("a"));
    refuse(&looped, &loop_tail, "old", "tail");
    for row in [record("pipe", "tail"), record("node", "join")] {
        let mut taken = before.clone();
        taken.records.push(row);
        refuse(&taken, &after, "old", "tail");
    }
    for (i, key, value) in [
        (0, "from_node", text("b")),
        (5, "from_node", text("a")),
        (5, "to_node", text("a")),
        (1, "x", q(1., "m")),
        (2, "y", q(1., "m")),
    ] {
        let mut changed = after.clone();
        put(&mut changed.records[i], key, value);
        refuse(&before, &changed, "old", "tail");
    }
}

#[test]
fn a_new_join_cannot_transfer_imported_bytes_to_an_off_line_pipe() {
    let (before, after) = split_states();
    let refuse = |src: &Draft, dst: Draft| {
        let original = open(src);
        assert!(original.changed(dst.clone()).is_ok());
        let problem = original
            .changed_after_pipe_split(dst, "old", "tail")
            .unwrap_err();
        assert_eq!(problem[0].code, "MODEL-SPLIT");
        assert!(problem[0].message.contains("original chord"));
        assert_eq!(original.records(), src);
    };
    for (axis, v) in [
        ("x", 0.),
        ("x", 4.),
        ("x", -0.01),
        ("x", 4.01),
        ("x", 1.5),
        ("y", 0.5001),
        ("z", 0.25),
    ] {
        let mut off = after.clone();
        put(&mut off.records[4], axis, q(v, "m"));
        refuse(&before, off);
    }
    for i in [1, 2, 4] {
        let mut incomplete = before.clone();
        let mut off = after.clone();
        if i != 4 {
            incomplete.records[i].fields.remove("y");
        }
        off.records[i].fields.remove("y");
        refuse(&incomplete, off);
    }
    let mut underflow = after.clone();
    put(&mut underflow.records[4], "y", q(f64::from_bits(1), "mm"));
    refuse(&before, underflow);
    let mut base = before.clone();
    let mut split = after.clone();
    for value in [&mut base, &mut split] {
        put(&mut value.records[1], "x", q(3., "ft"));
        put(&mut value.records[2], "x", q(3., "ft"));
        put(&mut value.records[1], "z", q(-6., "m"));
        put(&mut value.records[2], "z", q(-2., "m"));
    }
    put(&mut split.records[4], "x", q(0.9144, "m"));
    put(&mut split.records[4], "z", q(-5., "m"));
    let line = open(&base)
        .changed_after_pipe_split(split.clone(), "old", "tail")
        .unwrap();
    assert_eq!(line.get("tail").unwrap().kept.len(), 2);
    put(&mut split.records[4], "x", q(0.9144 + 1e-12, "m"));
    refuse(&base, split);
}

#[test]
fn the_split_must_be_strictly_interior_even_on_a_translated_axis_aligned_pipe() {
    let (mut before, mut after) = split_states();
    for data in [&mut before, &mut after] {
        for i in [1, 2] {
            put(&mut data.records[i], "y", q(512., "m"));
            put(&mut data.records[i], "z", q(0., "m"));
        }
    }
    put(&mut after.records[4], "z", q(0., "m"));
    let at_limit = 512. + 64. * f64::EPSILON * 512.;
    put(&mut after.records[4], "y", q(at_limit, "m"));
    let original = open(&before);
    assert!(original
        .changed_after_pipe_split(after.clone(), "old", "tail")
        .is_ok());
    for (key, value, unit) in [
        ("x", 0., "mm"),
        ("x", 4000., "mm"),
        ("x", 5000., "mm"),
        ("x", -1., "mm"),
        ("y", f64::from_bits(at_limit.to_bits() + 1), "m"),
        ("z", f64::from_bits(1), "mm"),
    ] {
        let mut candidate = after.clone();
        put(&mut candidate.records[4], key, q(value, unit));
        let error = original
            .changed_after_pipe_split(candidate, "old", "tail")
            .unwrap_err();
        assert_eq!(error[0].code, "MODEL-SPLIT");
    }
}

#[test]
fn a_rounded_fraction_on_a_long_coordinate_cannot_reassign_an_off_line_join() {
    for (along, rise) in [("x", "z"), ("y", "x"), ("z", "y")] {
        let (mut before, mut after) = split_states();
        for draft in [&mut before, &mut after] {
            for i in [1, 2] {
                for axis in ["x", "y", "z"] {
                    put(&mut draft.records[i], axis, q(0., "m"));
                }
            }
            put(&mut draft.records[1], along, q(50., "m"));
            put(&mut draft.records[2], along, q(50.2, "m"));
            put(&mut draft.records[2], rise, q(0.002, "m"));
        }
        let m = open(&before);
        for axis in ["x", "y", "z"] {
            put(&mut after.records[4], axis, q(0., "m"));
        }
        for fraction in [0.1, 0.25, 0.75] {
            put(
                &mut after.records[4],
                along,
                q(50. + (50.2 - 50.) * fraction, "m"),
            );
            put(&mut after.records[4], rise, q(0.002 * fraction, "m"));
            assert!(m
                .changed_after_pipe_split(after.clone(), "old", "tail")
                .is_ok());
            put(
                &mut after.records[4],
                rise,
                q(0.002 * fraction + 1e-10, "m"),
            );
            assert_eq!(
                m.changed_after_pipe_split(after.clone(), "old", "tail")
                    .unwrap_err()[0]
                    .code,
                "MODEL-SPLIT"
            );
        }
    }
}

#[test]
fn projected_coordinate_uncertainty_decreases_with_a_shallower_slope() {
    let (mut before, mut after) = split_states();
    for d in [&mut before, &mut after] {
        for (i, x, z) in [(1, 500., 0.), (2, 516., 1.)] {
            put(&mut d.records[i], "x", q(x, "m"));
            put(&mut d.records[i], "z", q(z, "m"));
        }
    }
    put(&mut after.records[4], "x", q(504., "m"));
    put(&mut after.records[4], "z", q(0.25, "m"));
    let original = open(&before);
    let legitimate = original
        .changed_after_pipe_split(after.clone(), "old", "tail")
        .unwrap();
    assert_eq!(legitimate.get("tail").unwrap().kept.len(), 2);
    put(&mut after.records[4], "z", q(0.25 + 1e-11, "m"));
    let issue = original
        .changed_after_pipe_split(after, "old", "tail")
        .unwrap_err();
    assert_eq!(issue[0].code, "MODEL-SPLIT");
}

#[test]
fn a_different_spelling_of_either_endpoint_cannot_authorize_an_attribute_transfer() {
    for (a, b, join) in [
        ((0., "m"), (3., "ft"), (0.9144, "m")),
        ((0., "m"), (1., "ft"), (12., "in")),
        ((0., "m"), (700., "mm"), (0.7, "m")),
        ((12., "in"), (2., "ft"), (1., "ft")),
        ((0.9144, "m"), (6., "ft"), (3., "ft")),
    ] {
        let (mut before, mut after) = split_states();
        for data in [&mut before, &mut after] {
            for (i, (v, u)) in [(1, a), (2, b)] {
                put(&mut data.records[i], "x", q(v, u));
                put(&mut data.records[i], "y", q(0., "m"));
                put(&mut data.records[i], "z", q(0., "m"));
            }
        }
        let original = open(&before);
        put(&mut after.records[4], "x", q(join.0, join.1));
        put(&mut after.records[4], "y", q(-0., "in"));
        put(&mut after.records[4], "z", q(0., "mm"));
        let issue = original
            .changed_after_pipe_split(after.clone(), "old", "tail")
            .unwrap_err();
        assert_eq!(issue[0].code, "MODEL-SPLIT");
        assert_eq!(original.records(), &before);
        let step = if a.0 == 0. { -1e-7 } else { 1e-7 };
        put(&mut after.records[4], "x", q(join.0 + step, join.1));
        assert!(original
            .changed_after_pipe_split(after, "old", "tail")
            .is_ok());
    }
}

#[test]
fn conversion_roundoff_is_relative_and_requires_two_finite_measurements() {
    for v in [f64::NAN, f64::INFINITY, f64::NEG_INFINITY] {
        assert!(!same_after_conversion(v, 0.));
        assert!(!same_after_conversion(1., v));
    }
    for magnitude in [0.03125_f64, 1., 512.] {
        let nearby = f64::from_bits(magnitude.to_bits() + 4);
        let different = f64::from_bits(magnitude.to_bits() + 5);
        assert!(same_after_conversion(magnitude, nearby));
        assert!(same_after_conversion(-nearby, -magnitude));
        assert!(!same_after_conversion(magnitude, different));
    }
    assert!(same_after_conversion(0., -0.));
}

#[test]
fn a_reader_learns_what_a_pressure_is_measured_from_whether_or_not_one_is_entered() {
    for kind in ["operating_values", "test_values", "pressure_load"] {
        let mut row = record(kind, "R");
        assert_eq!(row.pressure_basis("pressure"), Some(PressureBasis::Gauge));
        put(&mut row, "pressure", q(-0.7, "bar"));
        assert_eq!(row.pressure_basis("pressure"), Some(PressureBasis::Gauge));
    }
    let mut region = record("pressure_region", "R");
    let of = |row: &Record| row.pressure_basis("pressure");
    put(&mut region, "pressure", q(1., "bar"));
    assert_eq!(of(&region), Some(PressureBasis::NotStated));
    put(&mut region, "pressure_basis", text("absolute"));
    assert_eq!(of(&region), Some(PressureBasis::Absolute));
    put(&mut region, "pressure_basis", text("gauge"));
    assert_eq!(of(&region), Some(PressureBasis::Gauge));
    for (kind, field) in [
        ("wind_level", "pressure"),
        ("wind_load", "uniform_pressure"),
    ] {
        assert_eq!(
            record(kind, "R").pressure_basis(field),
            Some(PressureBasis::NotApplicable)
        );
    }
    for (kind, field) in [
        ("material", "elastic_modulus"),
        ("pressure_region", "pressure_basis"),
        ("test_values", "reuse_pressure"),
        ("test_values", "absent"),
        ("absent", "pressure"),
    ] {
        assert_eq!(
            record(kind, "R").pressure_basis(field),
            None,
            "{kind}.{field}"
        );
    }
}
