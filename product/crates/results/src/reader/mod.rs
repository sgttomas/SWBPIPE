//! A solved table keeps one binary frame. Query results borrow their solve's identity.

mod frame;
mod kinds;
mod member;
mod query;
mod table;
mod warnings;

use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::sync::Arc;

pub use frame::{Builder, Frame};
pub use kinds::{Combination, Declaration, Kinds, Place, Section, StationSign, Unit};
pub use member::{MemberBasis, MemberSpan, StationSide};
pub use query::{Column, Direction, Filter, Page, Query, Sort, MAX_PAGE_ROWS};
pub use warnings::Warnings;
pub use table::{DisplayUnits, TablePage, TableRow, ViewArray, ViewEntry, CSV_ROWS_PER_CHUNK};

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
    pub sign: &'a str,
    pub combine: Combination,
    pub count: usize,
}

#[derive(Debug)]
pub struct Held {
    identity: Identity,
    frame: Arc<Frame>,
    kinds: Arc<Kinds>,
    member_fields: BTreeMap<usize, member::Stored>,
}

impl Held {
    pub fn new(
        identity: Identity,
        frame: impl Into<Arc<Frame>>,
        kinds: Arc<Kinds>,
    ) -> Result<Self, String> {
        if identity.solve.trim().is_empty() || identity.state.trim().is_empty() {
            return Err("Name the solve and the state it solved".into());
        }
        Ok(Self {
            identity,
            frame: frame.into(),
            kinds,
            member_fields: BTreeMap::new(),
        })
    }

    pub fn identity(&self) -> &Identity {
        &self.identity
    }

    pub fn len(&self) -> usize {
        self.frame.count
    }

    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }

    pub fn bytes(&self) -> usize {
        self.frame.bytes().len()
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
        self.frame
            .counts()?
            .into_iter()
            .map(|((basis, kind), count)| {
                let declaration = self.kinds.get(kind)?;
                Ok(ViewQuantity {
                    basis: basis.map(|(ty, id)| Basis {
                        ref_type: ty.into(),
                        ref_id: id.into(),
                    }),
                    kind,
                    quantity: &declaration.label,
                    units: &declaration.units,
                    place: declaration.place,
                    axes: &declaration.axes,
                    section: declaration.section,
                    sign: &declaration.sign,
                    combine: declaration.combine,
                    count,
                })
            })
            .collect()
    }

    /// Read the original keys for a displayed row without parsing quoted spreadsheet cells.
    pub fn record_refs(&self, ordinal: usize) -> Result<(&str, Option<&str>), String> {
        if ordinal >= self.len() {
            return Err(format!("Unknown result ordinal {ordinal}"));
        }
        Ok((
            self.frame.text(ordinal, frame::Field::Entity)?,
            self.frame.optional_text(ordinal, frame::Field::Set)?,
        ))
    }

    fn checked_row(&self, ordinal: usize) -> Result<(Row, &Declaration, &Unit), String> {
        let row = self.frame.row(ordinal)?;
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
        let ordinals = match basis {
            Some(basis) => self.frame.group(basis, kind)?,
            None => self.frame.model_group(kind)?,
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
