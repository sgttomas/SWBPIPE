use super::frame::{Field, Frame};
use super::{Held, Identity, Published};
use open_pipe_stress_canonical_json::ecma_number_to_string;
use serde::{Deserialize, Serialize};
use std::cmp::Ordering;
use std::collections::HashMap;

pub const MAX_PAGE_ROWS: usize = 1000;
const MAX_KEYS: usize = 1000;

#[derive(Debug, Default, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Filter {
    pub text: String,
    pub family: Option<String>,
    pub frame: Option<String>,
    pub case: Option<String>,
    pub set: Option<String>,
    pub station: Option<String>,
    pub kinds: Vec<String>,
    pub entities: Vec<String>,
    pub ids: Vec<String>,
}

#[derive(Clone, Copy, Debug, Deserialize, Serialize, PartialEq)]
#[serde(rename_all = "snake_case")]
pub enum Column {
    Id,
    Kind,
    Unit,
    Value,
    SourceValue,
    Quantity,
    SiUnit,
    Entity,
    Family,
    Case,
    Set,
    Component,
    Frame,
    Station,
    Basis,
    Sign,
}

#[derive(Clone, Copy, Debug, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Direction {
    Ascending,
    Descending,
}

impl Direction {
    fn apply(self, order: Ordering) -> Ordering {
        match self {
            Self::Ascending => order,
            Self::Descending => order.reverse(),
        }
    }
}

#[derive(Clone, Copy, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Sort {
    pub column: Column,
    pub direction: Direction,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Query {
    #[serde(default)]
    pub filter: Filter,
    pub sort: Option<Sort>,
    pub offset: usize,
    pub limit: usize,
    pub locate: Option<usize>,
}

#[derive(Debug, Serialize)]
pub struct Page<'a, T = Published> {
    pub identity: &'a Identity,
    pub offset: usize,
    pub total: usize,
    pub located: Option<usize>,
    pub rows: Vec<T>,
}

fn space(c: char) -> bool {
    match c {
        '\u{0085}' => false,
        '\u{feff}' => true,
        _ => c.is_whitespace(),
    }
}

fn specific(value: &Option<String>) -> Option<&str> {
    value.as_deref().filter(|value| *value != "all")
}

pub(super) fn axes_label(axes: &str) -> &str {
    if axes.trim_matches(space).is_empty() {
        "unstated"
    } else {
        axes
    }
}

impl Frame {
    fn case_key(&self, i: usize) -> Result<String, String> {
        let kind = self.text(i, Field::BasisType)?;
        if kind.is_empty() {
            return Ok("unstated".into());
        }
        Ok(format!("{}:{}", kind, self.text(i, Field::Set)?))
    }

    fn axes(&self, i: usize) -> Result<&str, String> {
        Ok(axes_label(self.text(i, Field::Axes)?))
    }

    fn matches_text(&self, i: usize, term: &str) -> Result<bool, String> {
        let mut fields = Vec::new();
        for field in [Field::Id, Field::Kind, Field::Entity, Field::Unit] {
            fields.push(self.text(i, field)?);
        }
        let number = self.amount(i)?.map(ecma_number_to_string);
        if let Some(text) = &number {
            fields.push(text);
        }
        for field in [
            Field::BasisType,
            Field::Set,
            Field::Component,
            Field::Axes,
            Field::Station,
            Field::Method,
            Field::Sign,
        ] {
            fields.push(self.text(i, field)?);
        }
        fields.extend(self.sources(i)?);
        fields.retain(|part| !part.is_empty());
        Ok(fields.join(" ").to_lowercase().contains(term))
    }
}

impl Filter {
    fn admits(&self, held: &Held, i: usize, term: &str) -> Result<bool, String> {
        let frame = &held.frame;
        if let Some(family) = specific(&self.family) {
            if family != held.family(i)? {
                return Ok(false);
            }
        }
        if !term.is_empty() && !frame.matches_text(i, term)? {
            return Ok(false);
        }
        if let Some(axes) = specific(&self.frame) {
            if axes != frame.axes(i)? {
                return Ok(false);
            }
        }
        if let Some(case) = specific(&self.case) {
            if case != frame.case_key(i)? {
                return Ok(false);
            }
        }
        for (wanted, field) in [
            (&self.entities, Field::Entity),
            (&self.kinds, Field::Kind),
            (&self.ids, Field::Id),
        ] {
            if !wanted.is_empty() {
                let actual = frame.text(i, field)?;
                if !wanted.iter().any(|item| item == actual) {
                    return Ok(false);
                }
            }
        }
        for (wanted, field) in [(&self.station, Field::Station), (&self.set, Field::Set)] {
            if let Some(value) = wanted {
                if !frame.present(i, field) || value != frame.text(i, field)? {
                    return Ok(false);
                }
            }
        }
        Ok(true)
    }

    fn all(&self, term: &str) -> bool {
        term.is_empty()
            && specific(&self.family).is_none()
            && specific(&self.frame).is_none()
            && specific(&self.case).is_none()
            && self.station.is_none()
            && self.set.is_none()
            && self.entities.is_empty()
            && self.kinds.is_empty()
            && self.ids.is_empty()
    }
}

#[derive(Debug)]
pub(super) enum Selection {
    Publication(usize),
    Ordinals(Vec<usize>),
}

impl Selection {
    fn len(&self) -> usize {
        match self {
            Self::Publication(size) => *size,
            Self::Ordinals(rows) => rows.len(),
        }
    }

    fn position(&self, i: usize) -> Option<usize> {
        match self {
            Self::Publication(size) => (i < *size).then_some(i),
            Self::Ordinals(rows) => rows.iter().position(|item| *item == i),
        }
    }

    pub(super) fn iter(&self) -> impl ExactSizeIterator<Item = usize> + '_ {
        (0..self.len()).map(|i| match self {
            Self::Publication(_) => i,
            Self::Ordinals(rows) => rows[i],
        })
    }
}

impl Held {
    fn family(&self, i: usize) -> Result<&str, String> {
        let kind = self.kinds.get(self.frame.text(i, Field::Kind)?)?;
        Ok(&kind.unit(self.frame.text(i, Field::Unit)?)?.family)
    }

    fn compare_text(&self, field: Column, i: usize, j: usize) -> Result<Ordering, String> {
        let frame = &self.frame;
        let key = match field {
            Column::Case => return Ok(frame.case_key(i)?.cmp(&frame.case_key(j)?)),
            Column::Frame => return Ok(frame.axes(i)?.cmp(frame.axes(j)?)),
            Column::Family => return Ok(self.family(i)?.cmp(self.family(j)?)),
            Column::Id => Field::Id,
            Column::Kind => Field::Kind,
            Column::Unit => Field::Unit,
            Column::Entity => Field::Entity,
            Column::Set => Field::Set,
            Column::Component => Field::Component,
            Column::Station => Field::Station,
            Column::Basis => Field::Method,
            Column::Sign => Field::Sign,
            Column::Quantity => return Ok(self.quantity(i)?.cmp(self.quantity(j)?)),
            Column::SiUnit => return Ok(self.si_unit(i)?.cmp(self.si_unit(j)?)),
            Column::Value | Column::SourceValue => {
                return Err("Use a numerical order for the value column".into())
            }
        };
        Ok(frame.text(i, key)?.cmp(frame.text(j, key)?))
    }

    fn by_value(&self, rows: &mut [usize], direction: Direction) -> Result<(), String> {
        let frame = &self.frame;
        let mut units = HashMap::new();
        let mut ranks = HashMap::new();
        for &ordinal in rows.iter() {
            let rank = match (frame.amount(ordinal)?, frame.text(ordinal, Field::Unit)?) {
                (None, _) | (_, "") => usize::MAX,
                (Some(_), unit) => {
                    let next = units.len();
                    *units.entry(unit).or_insert(next)
                }
            };
            ranks.insert(ordinal, rank);
        }
        rows.sort_by(|&i, &j| {
            let a = ranks[&i];
            let b = ranks[&j];
            if a != b || a == usize::MAX {
                return a.cmp(&b);
            }
            // Why: Only present finite values reached a unit rank in the immutable frame.
            let magnitude = |n| frame.amount(n).unwrap().unwrap().abs();
            direction.apply(magnitude(i).total_cmp(&magnitude(j)))
        });
        Ok(())
    }

    pub(super) fn select(&self, filter: &Filter, sort: Option<Sort>) -> Result<Selection, String> {
        for items in [&filter.kinds, &filter.entities, &filter.ids] {
            if items.len() > MAX_KEYS {
                return Err("Too many filter keys".into());
            }
        }
        let term = filter.text.trim_matches(space).to_lowercase();
        if sort.is_none() && filter.all(&term) {
            return Ok(Selection::Publication(self.len()));
        }
        let mut rows = Vec::new();
        for i in 0..self.len() {
            if filter.admits(self, i, &term)? {
                rows.push(i);
            }
        }
        if let Some(sort) = sort {
            if [Column::Value, Column::SourceValue].contains(&sort.column) {
                self.by_value(&mut rows, sort.direction)?;
            } else {
                let mut problem = None;
                rows.sort_by(|&i, &j| match self.compare_text(sort.column, i, j) {
                    Ok(order) => sort.direction.apply(order),
                    Err(reason) => {
                        problem = Some(reason);
                        Ordering::Equal
                    }
                });
                if let Some(reason) = problem {
                    return Err(reason);
                }
            }
        }
        Ok(Selection::Ordinals(rows))
    }

    pub fn page(&self, query: &Query) -> Result<Page<'_>, String> {
        self.project(query, |ordinal| self.published(ordinal))
    }

    pub(super) fn project<T>(
        &self,
        query: &Query,
        read: impl Fn(usize) -> Result<T, String>,
    ) -> Result<Page<'_, T>, String> {
        if !(1..=MAX_PAGE_ROWS).contains(&query.limit) {
            return Err(format!("A page must request 1 to {MAX_PAGE_ROWS} rows"));
        }
        let selection = self.select(&query.filter, query.sort)?;
        let mut rows = Vec::new();
        for ordinal in selection.iter().skip(query.offset).take(query.limit) {
            rows.push(read(ordinal)?);
        }
        Ok(Page {
            identity: &self.identity,
            offset: query.offset,
            total: selection.len(),
            located: query.locate.and_then(|i| selection.position(i)),
            rows,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::reader::{Builder, Kinds};
    use std::sync::Arc;

    #[test]
    fn search_and_sort_respect_the_entered_column_domain() {
        assert!(!space('\u{0085}'));
        let data = Held::new(
            Identity {
                solve: "solve".into(),
                state: "state".into(),
                revision: 1,
            },
            Frame::open(Builder::new(0).unwrap().finish().unwrap()).unwrap(),
            Arc::new(
                Kinds::discover(&std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("kinds"))
                    .unwrap(),
            ),
        )
        .unwrap();
        assert_eq!(
            data.compare_text(Column::Value, 0, 0).unwrap_err(),
            "Use a numerical order for the value column"
        );
    }
}
