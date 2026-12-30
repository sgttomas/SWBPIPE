//! Read a solve whose rows another part keeps. The reader never asks for the whole table at once.
use super::{frame::Field, Basis, Row};
use std::{collections::BTreeMap, fmt::Debug};

/// The parts of a row that a search or an order compares.
///
/// Every other field of a visited row is always present.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Wanted {
    pub id: bool,
    pub value: bool,
    pub sources: bool,
}

/// The text of a table's rows, measured without copying a row.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct TextSize {
    /// All the text of the row that has most.
    pub longest: usize,
    /// At least the text an order by any one column compares.
    pub keys: usize,
    /// The source links and component bodies of all the rows.
    pub links: usize,
}

// Why: An order by a name the kinds declare compares text that is not in the row.
const DECLARED: usize = 128;
const LINK: usize = 24;

impl TextSize {
    pub(super) fn add<'a>(&mut self, row: impl Cells<'a>, body: Option<usize>) -> Result<(), String> {
        let mut whole = body.unwrap_or(0);
        let mut key = DECLARED;
        for field in [
            Field::Id,
            Field::Kind,
            Field::Unit,
            Field::Entity,
            Field::Component,
            Field::Axes,
            Field::Station,
            Field::Method,
            Field::Sign,
        ] {
            let text = row.text(field)?.len();
            whole += text;
            key = key.max(text);
        }
        let case = row.text(Field::BasisType)?.len() + row.text(Field::Set)?.len();
        // Why: A row can have any number of links, so they are counted without being listed.
        let mut sources = 0;
        row.each_source(&mut |source| {
            sources += source.len() + LINK;
            self.links += 1;
        })?;
        self.links += usize::from(body.is_some());
        self.longest = self.longest.max(whole + case + sources);
        self.keys += key.max(case + 1);
        Ok(())
    }
}

/// How many rows have each kind, under the type and id of their case or combination.
pub type Counts = BTreeMap<(Option<(String, String)>, String), usize>;

/// Rows of one solve kept outside the reader, numbered in publication order.
pub trait Rows: Debug + Send + Sync {
    fn count(&self) -> usize;

    /// The solve's status and diagnostics, as the solve gave them.
    fn context(&self) -> Result<String, String>;

    /// Read one row and no other value.
    fn row(&self, ordinal: usize) -> Result<Row, String>;

    /// Visit each row in publication order, reading a value only if it is wanted.
    fn visit(
        &self,
        wanted: Wanted,
        see: &mut dyn FnMut(usize, &Row) -> Result<(), String>,
    ) -> Result<(), String>;

    /// List the rows of one kind for a case or combination, or those that name neither.
    fn group(&self, basis: Option<&Basis>, kind: &str) -> Result<Vec<usize>, String>;

    /// Count the rows of each such group without reading a value.
    fn counts(&self) -> Result<&Counts, String>;
}

pub(super) trait Cells<'a>: Copy {
    fn optional_text(self, field: Field) -> Result<Option<&'a str>, String>;
    fn amount(self) -> Result<Option<f64>, String>;
    fn each_source(self, see: &mut dyn FnMut(&'a str)) -> Result<(), String>;

    fn sources(self) -> Result<Vec<&'a str>, String> {
        let mut all = Vec::new();
        self.each_source(&mut |source| all.push(source))?;
        Ok(all)
    }

    fn text(self, field: Field) -> Result<&'a str, String> {
        self.optional_text(field).map(Option::unwrap_or_default)
    }
}

impl<'a> Cells<'a> for &'a Row {
    fn optional_text(self, field: Field) -> Result<Option<&'a str>, String> {
        let basis = self.basis_ref.as_ref();
        let metadata = self.metadata.as_ref();
        Ok(match field {
            Field::Id => Some(&self.id),
            Field::Kind => Some(&self.kind),
            Field::Unit => Some(&self.unit),
            Field::Entity => Some(&self.entity_ref),
            Field::BasisType => basis.map(|b| b.ref_type.as_str()),
            Field::Set => basis.map(|b| b.ref_id.as_str()),
            Field::Component => metadata.map(|m| m.component.as_str()),
            Field::Axes => metadata.map(|m| m.coordinate_system.as_str()),
            Field::Station => metadata.map(|m| m.location.as_str()),
            Field::Method => metadata.map(|m| m.basis.as_str()),
            Field::Sign => metadata.map(|m| m.sign_convention.as_str()),
            Field::Sources | Field::Body => return Err("Not a text field".into()),
        })
    }

    fn amount(self) -> Result<Option<f64>, String> {
        self.value.map(super::frame::finite).transpose()
    }

    fn each_source(self, see: &mut dyn FnMut(&'a str)) -> Result<(), String> {
        self.source_result_refs.iter().for_each(|source| see(source));
        Ok(())
    }
}
