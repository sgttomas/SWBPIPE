//! Read a solve whose rows another part keeps. The reader never asks for the whole table at once.
use super::{frame::Field, Basis, Row};
use std::fmt::Debug;

/// The parts of a row that a search or an order compares.
///
/// Every other field of a visited row is always present.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Wanted {
    pub id: bool,
    pub value: bool,
    pub sources: bool,
}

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
}

/// The cells of one row, wherever its table is kept.
pub(super) trait Cells<'a>: Copy {
    fn optional_text(self, field: Field) -> Result<Option<&'a str>, String>;
    fn amount(self) -> Result<Option<f64>, String>;
    fn sources(self) -> Result<Vec<&'a str>, String>;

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
        Ok(self.value)
    }

    fn sources(self) -> Result<Vec<&'a str>, String> {
        Ok(self.source_result_refs.iter().map(String::as_str).collect())
    }
}
