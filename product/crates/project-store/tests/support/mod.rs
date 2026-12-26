//! Exercise the file on invented values chosen from the model definition.
pub mod below;
pub mod exchange;
pub mod history;
pub mod runs;
use std::collections::{BTreeMap, BTreeSet};
use swbpipe_model_records::model::definition::{Domain, Form, MODEL};
use swbpipe_model_records::model::*;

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

fn unit(domain: &Domain) -> &'static str {
    [
        "in", "m", "m^2", "m^3", "m^4", "kg", "kg/m", "kg/m^3", "N/m", "N*m/rad", "N", "N*m", "Pa",
        "rad", "degC", "1/K", "m/s", "m/s^2", "Hz", "s", "1",
    ]
    .into_iter()
    .find(|name| domain.accepts_unit(name))
    .unwrap_or_else(|| panic!("no example unit for {domain:?}"))
}

fn example(domain: &Domain) -> Datum {
    match domain.form {
        Form::Text | Form::FileName => text("Invented example"),
        Form::Flag => Datum::Flag(true),
        Form::Texts => list(&["A", "B"]),
        Form::RuleStatus => text("invented_non_engineering_example"),
        Form::Digest => text(&"b".repeat(64)),

        Form::Unit => text(unit(domain)),
        Form::Quantity => q(1., unit(domain)),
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

pub fn complete() -> Draft {
    let mut data = Draft {
        schema_version: MODEL.version.clone(),
        project: record("project", "project"),
        records: Vec::new(),
    };
    for (kind, definition) in &MODEL.records {
        let mut row = record(kind, kind);
        for (name, domain) in &definition.fields {
            let value = match (kind.as_str(), name.as_str()) {
                ("project", "up") => text("-Z"),
                ("node", "x") => q(9007199254740994., "mm"),
                ("node", "y") => q(-0., "in"),
                ("node", "z") => q(1.7976931348623157e308, "m"),
                ("term", "factor") => q(1e80, "1"),
                ("point_load" | "occasional_load", "distance" | "element") => continue,
                ("support", "family") => text("variable_spring_hanger"),
                ("expansion_joint", "hardware") => text("explicit_axial_rods_v1"),
                ("wind_span", "start_fraction") => q(0.1, "1"),
                ("wind_span", "end_fraction") => q(0.7, "1"),
                ("wind_load", "elements") => list(&["valve"]),
                ("wind_load", "uniform_pressure") | ("case", "modulus_basis_temperature") => {
                    continue;
                }
                ("support", "constant_load" | "snubber_response" | "snubber_stiffness") => continue,
                ("case", "resisted_loads") => list(&["seismic_load", "occasional_load"]),
                ("test_values", "reuse_pressure" | "reuse_contents" | "reuse_temperature") => {
                    continue;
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

    let pipe = data.records.iter_mut().find(|r| r.kind == "pipe").unwrap();
    pipe.kept.push(KeptAttribute {
        id: "kept-51".into(),
        kind: AttributeKind::Numbered,
        file: "invented.txt".into(),
        source_record: "row 713".into(),
        key: "WALL".into(),
        bytes: vec![0, 32, 65, 13, 10, 255],
    });
    let mut assistant = Attribution {
        author: Author::Assistant,
        origin: Origin::Library {
            file: "invented.json".into(),
            content_sha256: "a".repeat(64),
            version: "3".into(),
            record: "L438".into(),
        },
        note: Some("Proposed in trial Δ".into()),
        pending: true,
        confirmation: None,
    };
    pipe.fields
        .get_mut("material")
        .unwrap()
        .entered
        .as_mut()
        .unwrap()
        .source = assistant.clone();
    assistant.confirmation = Some(Confirmation {
        by: Author::Person,
        change: "confirm-57".into(),
    });
    assistant.pending = false;
    assistant.origin = Origin::Proposed {
        proposal: "selection-009".into(),
    };
    pipe.fields
        .get_mut("section")
        .unwrap()
        .entered
        .as_mut()
        .unwrap()
        .source = assistant;
    pipe.fields
        .get_mut("installation_temperature")
        .unwrap()
        .entered
        .as_mut()
        .unwrap()
        .source
        .origin = Origin::Carried {
        record: "previous-span".into(),
        field: "installation_temperature".into(),
    };
    pipe.fields
        .get_mut("insulation_density")
        .unwrap()
        .entered
        .as_mut()
        .unwrap()
        .source
        .origin = Origin::Library {
        file: "insulation.json".into(),
        content_sha256: "c".repeat(64),
        version: "7".into(),
        record: "row 2".into(),
    };
    pipe.source.origin = Origin::Imported {
        file: "invented.txt".into(),
        record: "row 713".into(),
    };
    let mut later = record("node", "node:00739");
    later.fields.insert(
        "number".into(),
        Field {
            entered: None,
            offered: Some(text("740")),
        },
    );
    data.records.push(later);
    // Why: Equal values can differ only in who gave them and what they noted.
    for (id, author, note) in [
        ("by person", Author::Person, Some("Read from the drawing")),
        (
            "by assistant",
            Author::Assistant,
            Some("Proposed in trial Δ"),
        ),
        ("without note", Author::Person, None),
    ] {
        let mut row = record("node", id);
        put(&mut row, "x", q(1.25, "m"));
        put(&mut row, "name", text("Same place"));
        for field in row.fields.values_mut() {
            let source = &mut field.entered.as_mut().unwrap().source;
            source.author = author;
            source.note = note.map(str::to_owned);
            if author == Author::Assistant {
                source.pending = true;
                source.origin = Origin::Proposed {
                    proposal: "selection-010".into(),
                };
            }
        }
        data.records.push(row);
    }
    data
}

/// Count the kinds and fields a model fills in, or name the first it does not.
pub fn inventory(data: &Draft) -> Result<usize, String> {
    let mut entered = BTreeMap::new();
    for row in std::iter::once(&data.project).chain(&data.records) {
        let fields = entered.entry(&row.kind).or_insert_with(BTreeSet::new);
        for (name, field) in &row.fields {
            if field.entered.is_some() {
                fields.insert(name);
            }
        }
    }
    let mut count = 0;
    for (kind, definition) in &MODEL.records {
        let values = entered
            .get(kind)
            .ok_or_else(|| format!("No {kind} record"))?;
        for field in definition.fields.keys() {
            if !values.contains(field) {
                return Err(format!("Unfilled {kind}.{field}"));
            }
            count += 1;
        }
    }
    Ok(count)
}
