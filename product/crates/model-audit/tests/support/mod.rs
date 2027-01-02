use swbpipe_model_records::model::{
    Attribution, Author, Datum, Draft, Entry, Field, Model, Origin, Quantity, Record,
};

pub fn person() -> Attribution {
    Attribution {
        origin: Origin::Entered {},
        author: Author::Person,
        pending: false,
        confirmation: None,
        note: None,
    }
}

pub fn row(kind: &str, id: &str) -> Record {
    Record {
        id: id.into(),
        kind: kind.into(),
        source: person(),
        fields: Default::default(),
        kept: Vec::new(),
    }
}

pub fn set(record: &mut Record, name: &str, value: Datum) {
    record.fields.insert(
        name.into(),
        Field {
            entered: Some(Entry {
                value,
                source: person(),
            }),
            offered: None,
        },
    );
}

pub fn text(r: &mut Record, field: &str, s: &str) {
    set(r, field, Datum::Text(s.into()));
}

pub fn list(r: &mut Record, field: &str, ids: &[&str]) {
    set(
        r,
        field,
        Datum::List(ids.iter().map(|id| (*id).into()).collect()),
    );
}

pub fn quantity(r: &mut Record, field: &str, value: f64, unit: &str) {
    set(
        r,
        field,
        Datum::Quantity(Quantity {
            value,
            unit: unit.into(),
        }),
    );
}

pub fn imported(file: &str, id: &str) -> Origin {
    Origin::Imported {
        file: file.into(),
        record: id.into(),
    }
}

pub fn component(kind: &str, id: &str, value: f64, unit: &str) -> Record {
    let mut r = row(kind, id);
    quantity(&mut r, "component_weight", value, unit);
    r.fields
        .get_mut("component_weight")
        .unwrap()
        .entered
        .as_mut()
        .unwrap()
        .source
        .origin = imported("Invented.pcf", id);
    r
}

pub fn model(records: Vec<Record>) -> Model {
    Model::from_records(Draft {
        schema_version: "1.0.0".into(),
        project: row("project", "test-project"),
        records,
    })
    .unwrap()
}
