//! A solved table keeps one binary frame. Query results borrow their solve's identity.

mod frame;
mod kinds;
mod member;
mod query;
mod sign;
mod stored;
mod table;
mod warnings;

use serde::{Deserialize, Serialize};
use std::borrow::Cow;
use std::collections::BTreeMap;
use std::sync::Arc;
use stored::Cells;

pub use frame::{Builder, Frame};
pub use kinds::{Combination, Declaration, Kinds, Negative, Place, Section, StationSign, Unit};
pub use member::{MemberBasis, MemberSpan, StationSide};
pub use query::{Column, Direction, Filter, Page, Query, Sort, MAX_PAGE_ROWS};
pub use stored::{Counts, Rows, TextSize, Wanted};
pub use warnings::Warnings;
pub use table::{rounded, text_label, write_line, DisplayUnits, TablePage, TableRow, ViewArray, ViewEntry, CSV_ROWS_PER_CHUNK};

pub use crate::{Reference as Basis, ResultMetadata as Metadata};

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ComponentBody {
    pub component_ref: String,
    pub stiffness_scale: f64,
    pub section_role: String,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Row {
    pub id: String,
    pub kind: String,
    pub value: Option<f64>,
    pub unit: String,
    pub entity_ref: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub basis_ref: Option<Basis>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub source_result_refs: Vec<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub metadata: Option<Metadata>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub component_body: Option<ComponentBody>,
}

impl Row {
    fn check_scale(&self) -> Result<(), String> {
        if let Some(body) = &self.component_body {
            frame::finite(body.stiffness_scale)?;
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Identity {
    pub solve: String,
    pub state: String,
    pub revision: u64,
}

#[derive(Debug, Serialize)]
pub struct Published {
    pub ordinal: usize,
    pub row: Row,
}

#[derive(Debug, Serialize)]
pub struct Array<'a> {
    pub identity: &'a Identity,
    pub entries: Vec<Published>,
}

/// One declared quantity present in the held solve. Model-level readings have no case.
#[derive(Debug, Serialize)]
pub struct ViewQuantity<'a> {
    pub basis: Option<Basis>,
    pub kind: &'a str,
    pub quantity: &'a str,
    pub units: &'a BTreeMap<String, Unit>,
    pub place: Place,
    pub axes: &'a str,
    pub section: Section,
    pub sign: Cow<'a, str>,
    pub combine: Combination,
    pub count: usize,
}

#[derive(Debug)]
enum Table {
    Frame(Arc<Frame>),
    Stored(Arc<dyn Rows>),
}

#[derive(Debug)]
pub struct Held {
    identity: Identity,
    table: Table,
    kinds: Arc<Kinds>,
    member_fields: BTreeMap<usize, member::Stored>,
}

impl Held {
    pub fn new(
        identity: Identity,
        frame: impl Into<Arc<Frame>>,
        kinds: Arc<Kinds>,
    ) -> Result<Self, String> {
        Self::with_table(identity, Table::Frame(frame.into()), kinds)
    }

    /// Read rows another part keeps. Queries and refusals are those of a held table.
    pub fn stored(
        identity: Identity,
        rows: Arc<dyn Rows>,
        kinds: Arc<Kinds>,
    ) -> Result<Self, String> {
        Self::with_table(identity, Table::Stored(rows), kinds)
    }

    fn with_table(identity: Identity, table: Table, kinds: Arc<Kinds>) -> Result<Self, String> {
        if identity.solve.trim().is_empty() || identity.state.trim().is_empty() {
            return Err("Name the solve and the state it solved".into());
        }
        Ok(Self {
            identity,
            table,
            kinds,
            member_fields: BTreeMap::new(),
        })
    }

    /// The solve's status and messages, as the solve gave them. They can be long.
    pub fn context(&self) -> Result<Cow<'_, str>, String> {
        match &self.table {
            Table::Frame(frame) => frame.context().map(Cow::Borrowed),
            Table::Stored(rows) => rows.context().map(Cow::Owned),
        }
    }

    pub fn identity(&self) -> &Identity {
        &self.identity
    }

    pub fn len(&self) -> usize {
        match &self.table {
            Table::Frame(frame) => frame.count,
            Table::Stored(rows) => rows.count(),
        }
    }

    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }

    /// Measure the rows' text, so that memory can be asked for before a row is copied.
    pub fn text_size(&self) -> Result<TextSize, String> {
        let mut size = TextSize::default();
        match &self.table {
            Table::Frame(frame) => {
                for ordinal in 0..frame.count {
                    let body = frame.body(ordinal)?;
                    let body = body.map(|(component, role, _)| component.len() + role.len());
                    size.add((&**frame, ordinal), body)?;
                }
            }
            Table::Stored(rows) => {
                let everything = Wanted {
                    id: true,
                    value: false,
                    sources: true,
                };
                rows.visit(everything, &mut |_, row| {
                    row.check_scale()?;
                    let body = row.component_body.as_ref();
                    let body = body.map(|b| b.component_ref.len() + b.section_role.len());
                    size.add(row, body)
                })?;
            }
        }
        Ok(size)
    }

    /// Memory held for the table. Stored rows are read again for each query.
    pub fn bytes(&self) -> usize {
        let table = match &self.table {
            Table::Frame(frame) => frame.bytes().len(),
            Table::Stored(_) => 0,
        };
        table
            + self
                .member_fields
                .values()
                .map(member::Stored::bytes)
                .sum::<usize>()
    }

    pub fn kinds(&self) -> &Kinds {
        &self.kinds
    }

    /// List actual case and quantity choices without decoding or copying any result values.
    pub fn quantities(&self) -> Result<Vec<ViewQuantity<'_>>, String> {
        self.list_quantities(true)
    }

    /// List just the cases and combinations with their quantities, without scanning model inputs.
    pub fn case_quantities(&self) -> Result<Vec<ViewQuantity<'_>>, String> {
        self.list_quantities(false)
    }

    fn list_quantities(&self, include_model: bool) -> Result<Vec<ViewQuantity<'_>>, String> {
        match &self.table {
            Table::Frame(frame) => {
                let counts = frame.counts(include_model)?.into_iter();
                counts
                    .map(|((basis, kind), count)| self.quantity(basis, kind, count))
                    .collect()
            }
            Table::Stored(rows) => {
                let counts = rows.counts()?.iter();
                counts
                    .filter(|((basis, _), _)| include_model || basis.is_some())
                    .map(|((basis, kind), count)| {
                        let basis = basis.as_ref().map(|(ty, id)| (ty.as_str(), id.as_str()));
                        self.quantity(basis, kind, *count)
                    })
                    .collect()
            }
        }
    }

    fn quantity(
        &self,
        basis: Option<(&str, &str)>,
        kind: &str,
        count: usize,
    ) -> Result<ViewQuantity<'_>, String> {
        let declaration = self.kinds.get(kind)?;
        Ok(ViewQuantity {
            basis: basis.map(|(ty, id)| Basis {
                ref_type: ty.into(),
                ref_id: id.into(),
            }),
            kind: &declaration.kind,
            quantity: &declaration.label,
            units: &declaration.units,
            place: declaration.place,
            axes: &declaration.axes,
            section: declaration.section,
            sign: sign::group(basis.map(|(ty, _)| ty), declaration),
            combine: declaration.combine,
            count,
        })
    }

    /// Read the original keys for a displayed row without parsing quoted spreadsheet cells.
    pub fn record_refs(
        &self,
        ordinal: usize,
    ) -> Result<(Cow<'_, str>, Option<Cow<'_, str>>), String> {
        if ordinal >= self.len() {
            return Err(format!("Unknown result ordinal {ordinal}"));
        }
        Ok(match &self.table {
            Table::Frame(frame) => (
                frame.text(ordinal, frame::Field::Entity)?.into(),
                frame
                    .optional_text(ordinal, frame::Field::Set)?
                    .map(Cow::from),
            ),
            Table::Stored(rows) => {
                let row = rows.row(ordinal)?;
                (
                    row.entity_ref.into(),
                    row.basis_ref.map(|basis| basis.ref_id.into()),
                )
            }
        })
    }

    fn checked_row(&self, ordinal: usize) -> Result<(Row, &Declaration, &Unit), String> {
        let row = match &self.table {
            Table::Frame(frame) => frame.row(ordinal)?,
            Table::Stored(rows) => {
                let row = rows.row(ordinal)?;
                row.amount()?;
                row.check_scale()?;
                row
            }
        };
        let declaration = self.kinds.get(&row.kind)?;
        let unit = declaration.unit(&row.unit)?;
        Ok((row, declaration, unit))
    }

    fn published(&self, ordinal: usize) -> Result<Published, String> {
        let (row, _, _) = self.checked_row(ordinal)?;
        Ok(Published { ordinal, row })
    }

    fn project_array<T>(
        &self,
        basis: Option<&Basis>,
        kind: &str,
        project: impl Fn(Published, &Unit) -> Result<T, String>,
    ) -> Result<(&Declaration, Vec<T>), String> {
        let definition = self.kinds.get(kind)?;
        let ordinals = match (&self.table, basis) {
            (Table::Frame(frame), Some(basis)) => frame.group(basis, kind)?,
            (Table::Frame(frame), None) => frame.model_group(kind)?,
            (Table::Stored(rows), basis) => rows.group(basis, kind)?,
        };
        let mut entries = Vec::with_capacity(ordinals.len());
        for ordinal in ordinals {
            let (row, _, unit) = self.checked_row(ordinal)?;
            entries.push(project(Published { ordinal, row }, unit)?);
        }
        Ok((definition, entries))
    }

    pub fn array(&self, basis: &Basis, kind: &str) -> Result<Array<'_>, String> {
        let (_, entries) = self.project_array(Some(basis), kind, |source, _| Ok(source))?;
        Ok(Array {
            identity: &self.identity,
            entries,
        })
    }
}
