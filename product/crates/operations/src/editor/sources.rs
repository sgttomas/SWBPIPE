//! Inputs supplied by the native host. A call selects a value without supplying its attribution.
use super::{parse, record, same_stored_value, Call, Change, Document, Editor, Values};
use open_pipe_stress_canonical_json::model::{Author, Datum, Draft, Entry, Model, Origin, Record};
use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

pub(super) enum Selection<'a> {
    Provided(&'a str, &'a str),
    Above(&'a str),
    Offer(&'a str),
}

#[derive(Clone)]
pub(super) struct Selected {
    pub kind: String,
    pub values: Values,
    pub origin: Origin,
}

pub(crate) trait RecordProvider: Send + Sync {
    fn select(&self, kind: &str, entry: &str) -> Result<(Values, Origin), String>;
}

/// Open record providers and the row order supplied by the layout table.
/// These are native inputs to a session, never parameters of a model edit.
#[derive(Default)]
pub struct Sources {
    providers: BTreeMap<String, Box<dyn RecordProvider>>,
    above: BTreeMap<String, String>,
}

impl Sources {
    pub(crate) fn add_provider(
        &mut self,
        key: &str,
        provider: impl RecordProvider + 'static,
    ) -> Result<(), String> {
        if key.is_empty() || key.trim() != key || self.providers.contains_key(key) {
            return Err(format!("Invalid or repeated provider key {key}"));
        }
        self.providers.insert(key.into(), Box::new(provider));
        Ok(())
    }

    /// Give the actual order of element rows, independent of the global record positions.
    pub fn layout(&mut self, rows: &[&str]) -> Result<(), String> {
        let mut seen = BTreeSet::new();
        for id in rows {
            if id.is_empty() || id.trim() != *id || !seen.insert(id) {
                return Err(format!("Invalid or repeated layout row {id}"));
            }
        }
        self.above = rows
            .windows(2)
            .map(|pair| (pair[1].into(), pair[0].into()))
            .collect();
        Ok(())
    }

    pub(super) fn select(
        &self,
        model: &Model,
        target: &str,
        selection: Selection<'_>,
    ) -> Result<Selected, String> {
        let row = model
            .get(target)
            .ok_or_else(|| format!("Unknown record {target}"))?;
        let (values, origin) = match selection {
            Selection::Provided(key, entry) => self
                .providers
                .get(key)
                .ok_or_else(|| format!("No open record provider {key}"))?
                .select(&row.kind, entry)?,
            Selection::Above(field) => self.carry(model, row, field)?,
            Selection::Offer(field) => {
                if super::inputs::offers_behaviour(&row.kind, field) {
                    super::inputs::behaviour_offer(model, row)?;
                }
                let offered = row
                    .fields
                    .get(field)
                    .and_then(|slot| slot.offered.as_ref())
                    .ok_or_else(|| format!("No offer for {target}.{field}"))?;
                let values = Values::from([(field.into(), offered.clone())]);
                if row.kind == "project" {
                    super::choices::setting(&values)?;
                }
                let proposal = format!("{}:{target}.{field}", model.state_id());
                (values, Origin::Proposed { proposal })
            }
        };
        Ok(Selected {
            kind: row.kind.clone(),
            values,
            origin,
        })
    }

    fn carry(&self, model: &Model, row: &Record, field: &str) -> Result<(Values, Origin), String> {
        let element = column_owner(row, field)?;
        let id = self
            .above
            .get(element)
            .ok_or_else(|| format!("No row above {element}"))?;
        let (value, origin) = column(model, row, field, id)?;
        Ok((Values::from([(field.into(), value.clone())]), origin))
    }
}

fn is_element(kind: &str) -> bool {
    kind == "pipe" || super::component::is_component(kind)
}

pub(super) fn can_carry(kind: &str, field: &str) -> bool {
    match kind {
        "operating_values" => [
            "temperature",
            "pressure",
            "contents_name",
            "contents_density",
        ]
        .contains(&field),
        _ => {
            is_element(kind)
                && [
                    "material",
                    "section",
                    "installation_temperature",
                    "insulation_thickness",
                    "insulation_density",
                    "lining_thickness",
                    "lining_density",
                    "coating_thickness",
                    "coating_density",
                    "exposed_to_wind",
                ]
                .contains(&field)
        }
    }
}

fn column_owner<'a>(row: &'a Record, field: &str) -> Result<&'a str, String> {
    if !can_carry(&row.kind, field) {
        return Err(format!("{}.{field} is not a carried column", row.id));
    }
    if is_element(&row.kind) {
        Ok(&row.id)
    } else {
        super::creation::required(row, "element")
    }
}

fn column<'m>(
    model: &'m Model,
    row: &Record,
    field: &str,
    id: &str,
) -> Result<(&'m Datum, Origin), String> {
    let from = if is_element(&row.kind) {
        model.get(id).filter(|source| is_element(&source.kind))
    } else {
        let condition = super::creation::required(row, "condition")?;
        model.records().records.iter().find(|other| {
            other.kind == "operating_values"
                && other.text("condition") == Some(condition)
                && other.text("element") == Some(id)
        })
    }
    .ok_or_else(|| format!("No matching row on {id}"))?;
    let value = from
        .entered(field)
        .ok_or_else(|| format!("No entered value in {}.{field}", from.id))?;
    let origin = Origin::Carried {
        record: from.id.clone(),
        field: field.into(),
    };
    Ok((value, origin))
}

pub(super) fn at_start(
    model: &Model,
    row: &Record,
    field: &str,
    author: Author,
) -> Result<Entry, String> {
    let element = column_owner(row, field)?;
    let owner = if is_element(&row.kind) {
        row
    } else {
        model
            .get(element)
            .ok_or_else(|| format!("Unknown element {element}"))?
    };
    let start = super::creation::required(owner, "from_node")?;
    // Why: A joint and its underlying pipe form one row, even while the joint is being created.
    let replaced: BTreeSet<_> = model
        .records()
        .records
        .iter()
        .chain([owner])
        .filter_map(|record| record.text("replaces_span"))
        .collect();
    let neighbours = model
        .records()
        .records
        .iter()
        .filter(|r| r.id != element && is_element(&r.kind))
        .filter(|r| !replaced.contains(r.id.as_str()));
    let ends = |r: &&Record| r.text("to_node") == Some(start);
    let mut candidates = neighbours.clone().filter(ends).collect::<Vec<_>>();
    if candidates.is_empty() {
        candidates.extend(neighbours.filter(|r| {
            ["from_node", "branch_node", "run_node"]
                .iter()
                .any(|key| r.text(key) == Some(start))
        }));
    }
    let (first, others) = candidates
        .split_first()
        .ok_or_else(|| format!("No preceding row at {start}"))?;
    let (value, origin) = column(model, row, field, &first.id)?;
    for other in others {
        let (alternative, _) = column(model, row, field, &other.id)?;
        if !same_stored_value(value, alternative) {
            return Err(format!("The elements at {start} disagree on {field}"));
        }
    }
    let mut source = super::source(author);
    source.origin = origin;
    Ok(Entry {
        value: value.clone(),
        source,
    })
}

pub(super) fn attribute(
    before: &Model,
    data: &mut Draft,
    target: &str,
    entries: &mut BTreeMap<String, Entry>,
    origin: Origin,
) {
    let original = before.get(target);
    let row = record(data, target).unwrap();
    if original.is_none() {
        row.source.origin = origin.clone();
    }
    for (key, next) in entries {
        if original
            .and_then(|old| old.entered(key))
            .is_some_and(|v| same_stored_value(v, &next.value))
        {
            continue;
        }
        next.source.origin = origin.clone();
        row.fields.get_mut(key).unwrap().entered = Some(next.clone());
    }
}

impl<D: Document> Editor<'_, D> {
    /// Supply native selections. Clones share immutable inputs and stage their own model edits.
    pub fn with_sources(mut self, sources: Sources) -> Self {
        self.sources = Arc::new(sources);
        self
    }

    /// Check the same decoded input without installing the imported record.
    pub fn check_import_record(
        &self,
        author: Author,
        request: &str,
        file: &str,
        source_record: &str,
        creation: &str,
    ) -> Result<Change, String> {
        self.prepare_import(author, request, file, source_record, creation)
            .map(|(_, change, _, _)| change)
    }

    /// The personal import provider supplies a decoded row through a declared creation.
    /// This method does no file I/O and is absent from operation discovery.
    pub fn import_record(
        &mut self,
        author: Author,
        request: &str,
        file: &str,
        source_record: &str,
        creation: &str,
    ) -> Result<Change, String> {
        let (staged, change, _, _) =
            self.prepare_import(author, request, file, source_record, creation)?;
        *self = staged;
        Ok(change)
    }

    pub(super) fn prepare_import(
        &self,
        author: Author,
        request: &str,
        file: &str,
        source_record: &str,
        creation: &str,
    ) -> Result<(Self, Change, Call, Origin), String> {
        if author != Author::Person {
            return Err("Only the person imports records".into());
        }
        let call: Call = parse(creation)?;
        if [request, file, source_record, &call.id]
            .iter()
            .any(|value| value.trim().is_empty())
        {
            return Err("Identify the original file, row, request and change".into());
        }
        if self.model.get(call.arguments.target()).is_some() {
            return Err("An import cannot overwrite an existing record".into());
        }
        let mut staged = self.clone();
        let origin = Origin::Imported {
            file: file.into(),
            record: source_record.into(),
        };
        let (change, _) = staged.step(author, request, &call, Some(origin.clone()), None)?;
        staged.model.stored();
        Ok((staged, change, call, origin))
    }
}
