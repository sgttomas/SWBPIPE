use super::*;
use std::collections::BTreeMap;
use swbpipe_model_records::model::definition::{Domain, Form};
use swbpipe_units::{Dimension, canonical_unit};

fn text(s: &str) -> Datum {
    Datum::Text(s.into())
}

fn sample(kind: &str, name: &str, domain: &Domain) -> Datum {
    match (kind, name) {
        ("support", "family") => return text("variable_spring_hanger"),
        ("support", "snubber_response") => return text("elastic"),
        ("expansion_joint", "hardware") => return text("explicit_axial_rods_v1"),
        ("wind_load", "elements") => return Datum::List(vec!["valve".into()]),
        ("case", "omit_lifted_in") => return text("warm"),
        ("case", "resisted_loads") => {
            return Datum::List(vec!["seismic_load".into(), "occasional_load".into()]);
        }
        _ => {}
    }
    match domain.form {
        Form::Text => text("A12"),
        Form::FileName => text("grid.txt"),
        Form::Flag => Datum::Flag(true),
        Form::Texts => Datum::List(vec!["red".into(), "blue".into()]),
        Form::RuleStatus => text("invented_non_engineering_example"),
        Form::Digest => text(&"a3".repeat(32)),
        Form::Choice | Form::Reference => text(&domain.of[0]),
        Form::References if domain.of[0] == "*" => Datum::List(vec!["node".into(), "pipe".into()]),
        Form::Set | Form::References => Datum::List(domain.of.clone()),
        Form::Unit | Form::Quantity => {
            let dimension = Dimension::from_schema_value(&domain.of[0]).unwrap();
            let unit = canonical_unit(dimension).unwrap().definition().symbol;
            if domain.form == Form::Unit {
                return text(unit);
            }
            let value = match (kind, name) {
                ("wind_span", "start_fraction") => 0.25,
                ("wind_span", "end_fraction") => 0.75,
                _ => 2.,
            };
            Datum::Quantity(Quantity {
                value,
                unit: unit.into(),
            })
        }
    }
}

pub(super) fn complete() -> Model {
    let person = model(1.).records().project.source.clone();
    let mut rows = BTreeMap::new();
    let mut put = |kind: &str, id: &str, name: &str, value: Datum| {
        let row = rows.entry(id.to_owned()).or_insert_with(|| Record {
            kind: kind.into(),
            id: id.into(),
            fields: Default::default(),
            source: person.clone(),
            kept: vec![],
        });
        let mut source = person.clone();
        source.note = match (id, name) {
            ("node", "x") => Some("Grid A".into()),
            ("node", "y") => Some("Grid B".into()),
            ("flat", "uniform_pressure") => Some("Sheet C".into()),
            _ => None,
        };
        row.fields.insert(
            name.into(),
            Field {
                entered: Some(Entry { value, source }),
                offered: None,
            },
        );
    };

    // Why: Kind names resolve references, but mutually exclusive inputs need separate records of the same kind.
    for (kind, layout) in &MODEL.records {
        for (name, ty) in &layout.fields {
            let id = match (kind.as_str(), name.as_str()) {
                ("point_load", "element" | "distance") => "point_station",
                ("occasional_load", "element" | "distance") => "occasional_station",
                ("support", "constant_load") => "constant",
                ("support", "snubber_response" | "snubber_stiffness") => "snubber",
                ("wind_load", "uniform_pressure") => "flat",
                ("case", "modulus_basis_temperature") => "warm",
                ("test_values", "reuse_pressure" | "reuse_contents" | "reuse_temperature") => {
                    "reused"
                }
                _ => kind.as_str(),
            };
            put(kind, id, name, sample(kind, name, &MODEL.types[ty]));
        }
    }
    put(
        "support",
        "constant",
        "family",
        text("constant_effort_support"),
    );
    put("support", "snubber", "family", text("snubber"));
    put("test_values", "reused", "case", text("warm"));
    put("test_values", "reused", "element", text("pipe"));

    Model::from_records(Draft {
        schema_version: MODEL.version.clone(),
        project: rows.remove("project").unwrap(),
        records: rows.into_values().collect(),
    })
    .unwrap()
}

pub(super) fn missing(model: &Model) -> Vec<String> {
    let draft = model.records();
    let mut gaps = vec![];
    for (kind, layout) in &MODEL.records {
        let rows = std::iter::once(&draft.project)
            .chain(&draft.records)
            .filter(|r| &r.kind == kind);
        if rows.clone().next().is_none() {
            gaps.push(kind.clone());
        }
        for name in layout.fields.keys() {
            if !rows.clone().any(|r| r.entered(name).is_some()) {
                gaps.push(format!("{kind}.{name}"));
            }
        }
    }
    gaps
}

#[test]
fn names_absent_kinds_and_fields_even_when_a_value_is_offered() {
    let mut draft = model(1.).records().clone();
    let node = draft.records.iter_mut().find(|r| r.kind == "node").unwrap();
    node.fields.insert(
        "number".into(),
        Field {
            entered: None,
            offered: Some(text("12")),
        },
    );
    let gaps = missing(&Model::from_records(draft).unwrap());
    for expected in [
        "pipe",
        "support",
        "support.family",
        "node.number",
        "node.y",
        "project.up",
    ] {
        assert!(
            gaps.iter().any(|s| s == expected),
            "missing diagnostic for {expected}"
        );
    }
    for present in ["project", "node", "node.x", "case"] {
        assert!(
            !gaps.iter().any(|s| s == present),
            "unexpected gap for {present}"
        );
    }
}
