use super::frame::Field;
use super::sign::{self, Statement};
use super::stored::{Cells, Wanted};
use super::table::{quantity, si_unit};
use super::{Held, Identity, Kinds, Published, Table};
use open_pipe_stress_canonical_json::ecma_number_to_string;
use serde::{Deserialize, Serialize};
use std::borrow::Cow;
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
    SignConvention,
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

fn case_key<'a>(row: impl Cells<'a>) -> Result<String, String> {
    let Some(kind) = row.optional_text(Field::BasisType)? else {
        return Ok("unstated".into());
    };
    Ok(format!("{}:{}", kind, row.text(Field::Set)?))
}

fn axes<'a>(row: impl Cells<'a>) -> Result<&'a str, String> {
    Ok(axes_label(row.text(Field::Axes)?))
}

fn matches_text<'a>(row: impl Cells<'a>, term: &str) -> Result<bool, String> {
    let mut fields = Vec::new();
    for field in [Field::Id, Field::Kind, Field::Entity, Field::Unit] {
        fields.push(row.text(field)?);
    }
    let number = row.amount()?.map(ecma_number_to_string);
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
        fields.push(row.text(field)?);
    }
    fields.extend(row.sources()?);
    fields.retain(|part| !part.is_empty());
    Ok(fields.join(" ").to_lowercase().contains(term))
}

fn family<'a>(kinds: &'a Kinds, row: impl Cells<'a>) -> Result<&'a str, String> {
    let kind = kinds.get(row.text(Field::Kind)?)?;
    Ok(&kind.unit(row.text(Field::Unit)?)?.family)
}

fn sign_key<'k, 'r>(kinds: &'k Kinds, row: impl Cells<'r>) -> Result<Statement<'k>, String> {
    sign::reading(kinds.get(row.text(Field::Kind)?)?, row)
}

fn text_key<'a>(
    kinds: &'a Kinds,
    field: Column,
    row: impl Cells<'a>,
) -> Result<Cow<'a, str>, String> {
    let key = match field {
        Column::Case => return case_key(row).map(Cow::Owned),
        Column::Frame => return axes(row).map(Cow::Borrowed),
        Column::Family => return family(kinds, row).map(Cow::Borrowed),
        Column::Id => Field::Id,
        Column::Kind => Field::Kind,
        Column::Unit => Field::Unit,
        Column::Entity => Field::Entity,
        Column::Set => Field::Set,
        Column::Component => Field::Component,
        Column::Station => Field::Station,
        Column::Basis => Field::Method,
        Column::Sign => Field::Sign,
        Column::SignConvention => return Err("Use the borrowed sign convention key".into()),
        Column::Quantity => return quantity(kinds, row).map(Cow::Borrowed),
        Column::SiUnit => return si_unit(kinds, row).map(Cow::Borrowed),
        Column::Value | Column::SourceValue => {
            return Err("Use a numerical order for the value column".into())
        }
    };
    row.text(key).map(Cow::Borrowed)
}

struct Magnitudes<'a> {
    units: HashMap<Cow<'a, str>, usize>,
    keys: Vec<(usize, f64, usize)>,
}

impl<'a> Magnitudes<'a> {
    fn new() -> Self {
        Self {
            units: HashMap::new(),
            keys: Vec::new(),
        }
    }

    fn add(&mut self, ordinal: usize, value: Option<f64>, unit: Cow<'a, str>) {
        let (rank, magnitude) = match value {
            Some(value) if !unit.is_empty() => {
                let next = self.units.len();
                let rank = match self.units.get(&unit) {
                    Some(rank) => *rank,
                    None => {
                        self.units.insert(unit, next);
                        next
                    }
                };
                (rank, value.abs())
            }
            _ => (usize::MAX, 0.),
        };
        self.keys.push((rank, magnitude, ordinal));
    }

    fn ordered(mut self, direction: Direction) -> Vec<usize> {
        self.keys.sort_by(|a, b| {
            if a.0 != b.0 || a.0 == usize::MAX {
                return a.0.cmp(&b.0);
            }
            direction.apply(a.1.total_cmp(&b.1))
        });
        self.keys
            .into_iter()
            .map(|(_, _, ordinal)| ordinal)
            .collect()
    }
}

fn by_text<K>(
    mut keyed: Vec<(K, usize)>,
    direction: Direction,
    compare: impl Fn(&K, &K) -> Ordering,
) -> Vec<usize> {
    keyed.sort_by(|a, b| direction.apply(compare(&a.0, &b.0)));
    keyed.into_iter().map(|(_, ordinal)| ordinal).collect()
}

fn numerical(sort: Sort) -> bool {
    [Column::Value, Column::SourceValue].contains(&sort.column)
}

impl Filter {
    fn admits<'a>(
        &self,
        kinds: &'a Kinds,
        row: impl Cells<'a>,
        term: &str,
    ) -> Result<bool, String> {
        if let Some(wanted) = specific(&self.family) {
            if wanted != family(kinds, row)? {
                return Ok(false);
            }
        }
        if !term.is_empty() && !matches_text(row, term)? {
            return Ok(false);
        }
        if let Some(wanted) = specific(&self.frame) {
            if wanted != axes(row)? {
                return Ok(false);
            }
        }
        if let Some(case) = specific(&self.case) {
            if case != case_key(row)? {
                return Ok(false);
            }
        }
        for (wanted, field) in [
            (&self.entities, Field::Entity),
            (&self.kinds, Field::Kind),
            (&self.ids, Field::Id),
        ] {
            if !wanted.is_empty() {
                let actual = row.text(field)?;
                if !wanted.iter().any(|item| item == actual) {
                    return Ok(false);
                }
            }
        }
        for (wanted, field) in [(&self.station, Field::Station), (&self.set, Field::Set)] {
            if let Some(value) = wanted {
                if row.optional_text(field)? != Some(value.as_str()) {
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
        let rows = match &self.table {
            Table::Frame(frame) => {
                let mut rows = Vec::new();
                for i in 0..self.len() {
                    if filter.admits(&self.kinds, (&**frame, i), &term)? {
                        rows.push(i);
                    }
                }
                match sort {
                    None => rows,
                    Some(sort) if numerical(sort) => {
                        let mut keys = Magnitudes::new();
                        for i in rows {
                            let unit = frame.text(i, Field::Unit)?;
                            keys.add(i, frame.amount(i)?, Cow::Borrowed(unit));
                        }
                        keys.ordered(sort.direction)
                    }
                    Some(sort) if sort.column == Column::SignConvention => {
                        let mut signs = Vec::with_capacity(rows.len());
                        for i in rows {
                            signs.push((sign_key(&self.kinds, (&**frame, i))?, i));
                        }
                        by_text(signs, sort.direction, Statement::compare)
                    }
                    Some(sort) => {
                        // Why: An unreadable key treated as equal to every other key breaks the total order.
                        let mut keyed = Vec::with_capacity(rows.len());
                        for i in rows {
                            keyed.push((text_key(&self.kinds, sort.column, (&**frame, i))?, i));
                        }
                        by_text(keyed, sort.direction, Ord::cmp)
                    }
                }
            }
            Table::Stored(stored) => {
                let mut plain = Vec::new();
                let mut signs = Vec::new();
                let mut keyed = Vec::new();
                let mut numbers = Magnitudes::new();
                let wanted = Wanted {
                    id: !term.is_empty()
                        || !filter.ids.is_empty()
                        || sort.is_some_and(|sort| sort.column == Column::Id),
                    value: !term.is_empty() || sort.is_some_and(numerical),
                    sources: !term.is_empty(),
                };
                stored.visit(wanted, &mut |i, row| {
                    if !filter.admits(&self.kinds, row, &term)? {
                        return Ok(());
                    }
                    match sort {
                        None => plain.push(i),
                        Some(sort) if numerical(sort) => {
                            numbers.add(i, row.amount()?, Cow::Owned(row.unit.clone()))
                        }
                        Some(sort) if sort.column == Column::SignConvention => {
                            signs.push((sign_key(&self.kinds, row)?, i));
                        }
                        Some(sort) => {
                            let key = text_key(&self.kinds, sort.column, row)?.into_owned();
                            keyed.push((key, i));
                        }
                    }
                    Ok(())
                })?;
                match sort {
                    None => plain,
                    Some(sort) if numerical(sort) => numbers.ordered(sort.direction),
                    Some(sort) if sort.column == Column::SignConvention => {
                        by_text(signs, sort.direction, Statement::compare)
                    }
                    Some(sort) => by_text(keyed, sort.direction, Ord::cmp),
                }
            }
        };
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

    #[test]
    fn search_and_sort_respect_the_entered_column_domain() {
        assert!(!space('\u{0085}'));
        let kinds =
            Kinds::discover(&std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("kinds"))
                .unwrap();
        let row = &kinds.declarations().next().unwrap().example;
        assert_eq!(
            text_key(&kinds, Column::Value, row).unwrap_err(),
            "Use a numerical order for the value column"
        );
    }

    #[test]
    fn sign_order_fits_the_original_allowance_even_when_the_display_text_does_not() {
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR"));
        let kinds = Kinds::discover(&root.join("kinds")).unwrap();
        let path =
            root.join("../../../fixtures/results/skew_along_direction_combinations_preview.json");
        let mut fixture: serde_json::Value =
            serde_json::from_slice(&std::fs::read(path).unwrap()).unwrap();
        let rows: Vec<crate::reader::Row> =
            serde_json::from_value(fixture["envelope"]["results"].take()).unwrap();
        // Why: A stored row expires after its visit, so the key can borrow only shared text.
        fn key_bytes<T: Copy>(key: T) -> usize {
            std::mem::size_of_val(&key)
        }
        let mut allowed = 0;
        let mut over = 0;
        let mut retained = 0;
        for row in &rows {
            let mut size = crate::reader::TextSize::default();
            size.add(row, None).unwrap();
            allowed += size.keys;
            let key = sign_key(&kinds, row).unwrap();
            over += usize::from(key.text().len() > size.keys);
            assert!(key_bytes(key) <= size.keys);
            retained += key_bytes(key);
        }
        assert_eq!(allowed, 127_182);
        assert!(over > 0, "the control must exceed a stored key");
        assert!(
            retained <= allowed,
            "{retained} bytes for sign keys, {allowed} allowed"
        );
    }
}
