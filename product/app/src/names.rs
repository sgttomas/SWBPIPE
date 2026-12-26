//! Resolve display names against the same immutable model as the reading.
use serde::Serialize;
use std::borrow::Cow;
use std::collections::BTreeMap;
use swbpipe_model_records::model::{
    Model, Record,
    definition::{Form, MODEL},
};
use swbpipe_results::reader::{Held, Row, TablePage};

#[derive(Serialize)]
struct Label<'a> {
    kind: &'a str,
    name: Option<&'a str>,
    #[serde(skip_serializing_if = "Option::is_none")]
    member: Option<&'a str>,
    #[serde(skip_serializing_if = "Option::is_none")]
    number: Option<&'a str>,
}

// Why: Record ids are unique across kinds. Different records may share the same name.
#[derive(Default, Serialize)]
pub(crate) struct Names<'a>(BTreeMap<Cow<'a, str>, Label<'a>>);

impl<'a> Names<'a> {
    fn include(&mut self, model: &'a Model, id: &str) {
        if self.0.contains_key(id) {
            return;
        }
        if let Some(record) = model.solved_record(id) {
            let key = if id == record.id {
                Cow::Borrowed(record.id.as_str())
            } else {
                Cow::Owned(id.to_owned())
            };
            self.0.insert(
                key,
                Label {
                    kind: &record.kind,
                    name: record.text("name"),
                    member: (id != record.id).then_some(&record.id),
                    number: record.text("number"),
                },
            );
        }
    }

    pub(crate) fn record(model: &'a Model, record: &Record) -> Self {
        let mut names = Self::default();
        names.include(model, &record.id);
        for (key, domain) in &MODEL.records[&record.kind].fields {
            match MODEL.types[domain].form {
                Form::Reference => {
                    if let Some(id) = record.text(key) {
                        names.include(model, id);
                    }
                }
                Form::References => {
                    for id in record.list(key).unwrap_or_default() {
                        names.include(model, id);
                    }
                }
                _ => {}
            }
        }
        // Why: Membership is stored on the cases. A load or region may be shared by several.
        if MODEL.types["load_set"].of.contains(&record.kind) || record.kind == "pressure_region" {
            for case in &model.records().records {
                if case.kind == "case"
                    && ["loads", "resisted_loads", "pressure_regions"]
                        .iter()
                        .any(|field| case.list(field).is_some_and(|ids| ids.contains(&record.id)))
                {
                    names.include(model, &case.id);
                }
            }
        }
        names
    }

    pub(crate) fn rows<'r>(model: &'a Model, rows: impl Iterator<Item = &'r Row>) -> Self {
        let mut names = Self::default();
        for row in rows {
            names.include(model, &row.entity_ref);
            if let Some(basis) = &row.basis_ref {
                names.include(model, &basis.ref_id);
            }
            if let Some(body) = &row.component_body {
                names.include(model, &body.component_ref);
            }
        }
        names
    }

    pub(crate) fn places<'r>(model: &'a Model, entities: impl Iterator<Item = &'r str>) -> Self {
        let mut names = Self::default();
        entities.for_each(|id| names.include(model, id));
        names
    }

    pub(crate) fn table(
        model: &'a Model,
        table: &Held,
        page: &TablePage<'_>,
    ) -> Result<Self, String> {
        let mut names = Self::default();
        for row in &page.rows {
            let (entity, basis) = table.record_refs(row.ordinal)?;
            names.include(model, &entity);
            if let Some(id) = basis {
                names.include(model, &id);
            }
        }
        Ok(names)
    }
}
