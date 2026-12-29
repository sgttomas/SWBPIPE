//! One projection supplies both the displayed table and its native CSV stream.
use super::{
    frame::Field, query::axes_label, sign, stored::Cells, Basis, Column, Combination, Held,
    Identity, Kinds, Place, Published, Query, Row, Unit,
};
use open_pipe_stress_units::{
    canonical_unit, convert_for_dimension, unit_by_symbol, Dimension, UnitError,
};
use serde::{Deserialize, Serialize};
use std::borrow::Cow;
use std::io::Write;

/// A write completes before the next data row is requested.
pub const CSV_ROWS_PER_CHUNK: usize = 1;

#[derive(Clone, Copy, Debug, Deserialize, Serialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum DisplayUnits {
    Stored,
    Si,
}

type Header = (Column, &'static str);
const WIDTH: usize = 12;

fn headers(units: DisplayUnits) -> [Header; WIDTH] {
    use Column::*;
    [
        (Quantity, "Quantity"),
        (Entity, "Entity"),
        (Case, "Case"),
        (Station, "Location"),
        (Frame, "Frame"),
        (Component, "Component"),
        (Value, "Value"),
        (
            if units == DisplayUnits::Si {
                SiUnit
            } else {
                Unit
            },
            "Unit",
        ),
        (SourceValue, "Entered source"),
        (Kind, "Kind"),
        (Id, "ID"),
        (SignConvention, "Sign convention"),
    ]
}

#[derive(Debug, Serialize)]
pub struct TableRow {
    pub ordinal: usize,
    pub cells: [String; WIDTH],
    pub value: Option<f64>,
    pub sign: String,
    pub sources: Vec<String>,
}

#[derive(Debug, Serialize)]
pub struct TablePage<'a> {
    pub identity: &'a Identity,
    pub offset: usize,
    pub total: usize,
    pub located: Option<usize>,
    pub columns: [Header; WIDTH],
    pub rows: Vec<TableRow>,
}

#[derive(Debug, Serialize)]
pub struct ViewArray<'a> {
    pub identity: &'a Identity,
    pub quantity: &'a str,
    pub sign: Cow<'a, str>,
    pub place: Place,
    pub combine: Combination,
    pub entries: Vec<ViewEntry>,
}

#[derive(Debug, Serialize)]
pub struct ViewEntry {
    #[serde(flatten)]
    pub source: Published,
    pub shown: Option<String>,
    pub si_value: Option<f64>,
    pub si_unit: String,
    pub si_shown: Option<String>,
}

/// A number as every table shows it, to six significant digits.
pub fn rounded(value: f64) -> String {
    let scientific = format!("{value:.5e}");
    let (_, exponent) = scientific.split_once('e').unwrap();
    let power: i32 = exponent.parse().unwrap();
    if (-4..6).contains(&power) {
        format!("{value:.*}", (5 - power) as usize)
    } else {
        scientific
    }
}

/// A label no spreadsheet takes for a formula.
pub fn text_label(mut label: String) -> String {
    // Why: A spreadsheet can interpret a label as a formula. Quote a literal leading apostrophe too.
    let content = label.trim_start_matches(|c: char| c.is_whitespace() || c == '\u{feff}');
    if label.starts_with(['\'', '\t', '\n', '\r'])
        || content.starts_with(['=', '+', '-', '@', '＝', '＋', '－', '＠'])
    {
        label.insert(0, '\'');
    }
    label
}

/// One line of a CSV file, with every cell quoted.
pub fn write_line(
    output: &mut impl Write,
    fields: impl IntoIterator<Item = impl AsRef<str>>,
) -> Result<(), String> {
    let mut line = String::new();
    for cell in fields {
        if !line.is_empty() {
            line.push(',');
        }
        line.push('"');
        line.push_str(&cell.as_ref().replace('"', "\"\""));
        line.push('"');
    }
    line.push_str("\r\n");
    output.write_all(line.as_bytes()).map_err(|e| e.to_string())
}

fn si_reading(
    value: Option<f64>,
    dimension: Dimension,
    symbol: &str,
) -> Result<(Option<f64>, &'static str), String> {
    // Why: A failed conversion must refuse the whole page or export without unwinding the session lock.
    let target =
        canonical_unit(dimension).ok_or_else(|| UnitError::UnresolvedDimension.to_string())?;
    let source = unit_by_symbol(symbol, dimension).map_err(|error| error.to_string())?;
    let unit = target.definition().symbol;
    let Some(number) = value else {
        return Ok((None, unit));
    };
    let converted = convert_for_dimension(number, dimension, source, target)
        .map_err(|error| error.to_string())?;
    if !converted.is_finite() {
        return Err("The converted result is outside the display range".into());
    }
    // Why: Adding a zero origin during a linear conversion can discard the sign of zero.
    Ok((Some(if number == 0.0 { number } else { converted }), unit))
}

pub(super) fn quantity<'a>(kinds: &'a Kinds, row: impl Cells<'a>) -> Result<&'a str, String> {
    Ok(&kinds.get(row.text(Field::Kind)?)?.label)
}

pub(super) fn si_unit<'a>(kinds: &'a Kinds, row: impl Cells<'a>) -> Result<&'a str, String> {
    let unit = row.text(Field::Unit)?;
    let physical = kinds.get(row.text(Field::Kind)?)?.unit(unit)?.physical();
    Ok(physical
        .and_then(canonical_unit)
        .map_or(unit, |id| id.definition().symbol))
}

impl Held {
    fn amount_in<'a>(
        row: &'a Row,
        unit: &Unit,
        units: DisplayUnits,
    ) -> Result<(Option<f64>, &'a str), String> {
        match (units, unit.physical()) {
            (DisplayUnits::Si, Some(dimension)) => si_reading(row.value, dimension, &row.unit),
            _ => Ok((row.value, row.unit.as_str())),
        }
    }

    pub fn view_array(&self, basis: &Basis, kind: &str) -> Result<ViewArray<'_>, String> {
        self.drawing(Some(basis), kind)
    }

    pub fn model_view_array(&self, kind: &str) -> Result<ViewArray<'_>, String> {
        self.drawing(None, kind)
    }

    fn drawing(&self, basis: Option<&Basis>, kind: &str) -> Result<ViewArray<'_>, String> {
        let (definition, entries) = self.project_array(basis, kind, Self::view_entry)?;
        Ok(self.projected_view(basis, definition, entries))
    }

    /// Project a bounded slice of a stored group's publication ordinals, keeping their original keys.
    pub fn view_slice(
        &self,
        basis: Option<&Basis>,
        kind: &str,
        ordinals: &[usize],
    ) -> Result<ViewArray<'_>, String> {
        if !(1..=super::MAX_PAGE_ROWS).contains(&ordinals.len())
            || ordinals.windows(2).any(|pair| pair[0] >= pair[1])
        {
            return Err("Request a nonempty page in publication order.".into());
        }
        let definition = self.kinds.get(kind)?;
        let mut entries = Vec::with_capacity(ordinals.len());
        for &ordinal in ordinals {
            let (row, _, unit) = self.checked_row(ordinal)?;
            if row.kind != kind || row.basis_ref.as_ref() != basis {
                return Err("A row belongs to another drawing group.".into());
            }
            entries.push(Self::view_entry(Published { ordinal, row }, unit)?);
        }
        Ok(self.projected_view(basis, definition, entries))
    }

    fn view_entry(source: Published, unit: &Unit) -> Result<ViewEntry, String> {
        let row = &source.row;
        let (si_value, si_unit) = Self::amount_in(row, unit, DisplayUnits::Si)?;
        let shown = row.value.map(|v| format!("{} {}", rounded(v), row.unit));
        let si_shown = si_value.map(|v| format!("{} {si_unit}", rounded(v)));
        Ok(ViewEntry {
            shown,
            si_value,
            si_unit: si_unit.to_owned(),
            si_shown,
            source,
        })
    }

    fn projected_view<'a>(
        &'a self,
        basis: Option<&Basis>,
        definition: &'a super::Declaration,
        entries: Vec<ViewEntry>,
    ) -> ViewArray<'a> {
        ViewArray {
            identity: &self.identity,
            quantity: &definition.label,
            sign: sign::group(basis.map(|b| b.ref_type.as_str()), definition),
            place: definition.place,
            combine: definition.combine,
            entries,
        }
    }

    fn display_row(&self, ordinal: usize, units: DisplayUnits) -> Result<TableRow, String> {
        let (row, definition, unit) = self.checked_row(ordinal)?;
        let (value, symbol) = Self::amount_in(&row, unit, units)?;
        let symbol = symbol.to_owned();
        let source = row
            .value
            .map(|n| format!("{n} {}", row.unit))
            .unwrap_or_default();
        let location = row
            .metadata
            .as_ref()
            .map(|m| m.location.clone())
            .unwrap_or_default();
        let component = row
            .metadata
            .as_ref()
            .map(|m| m.component.clone())
            .unwrap_or_default();
        let case = match &row.basis_ref {
            Some(basis) => format!("{}:{}", basis.ref_type, basis.ref_id),
            None => "unstated".into(),
        };
        let axes = row
            .metadata
            .as_ref()
            .map(|m| m.coordinate_system.as_str())
            .unwrap_or_default();
        let sign = sign::reading(definition, &row)?.text();
        Ok(TableRow {
            ordinal,
            cells: [
                text_label(definition.label.clone()),
                text_label(row.entity_ref),
                text_label(case),
                text_label(location),
                text_label(axes_label(axes).to_owned()),
                text_label(component),
                value.map(rounded).unwrap_or_default(),
                text_label(symbol),
                source,
                text_label(row.kind),
                text_label(row.id),
                text_label(sign.clone()),
            ],
            value: row.value,
            sign,
            sources: row.source_result_refs,
        })
    }

    pub fn table(&self, query: &Query, units: DisplayUnits) -> Result<TablePage<'_>, String> {
        let page = self.project(query, |ordinal| self.display_row(ordinal, units))?;
        Ok(TablePage {
            identity: page.identity,
            total: page.total,
            offset: page.offset,
            located: page.located,
            columns: headers(units),
            rows: page.rows,
        })
    }

    /// The page viewport has no effect on the selection to save.
    pub fn write_csv(
        &self,
        query: &Query,
        units: DisplayUnits,
        output: &mut impl Write,
    ) -> Result<usize, String> {
        let order = self.select(&query.filter, query.sort)?;
        output
            .write_all(b"\xef\xbb\xbf")
            .map_err(|e| e.to_string())?;
        for (key, value) in [
            ("Solve", &self.identity.solve),
            ("State", &self.identity.state),
        ] {
            write_line(output, [key, &text_label(value.clone())])?;
        }
        write_line(output, ["Revision", &self.identity.revision.to_string()])?;
        write_line(output, headers(units).map(|(_, label)| label))?;
        let mut written = 0;
        for ordinal in order.iter() {
            let row = self.display_row(ordinal, units)?;
            write_line(output, row.cells)?;
            written += 1;
        }
        Ok(written)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn failed_si_conversions_return_the_reason_without_publishing_a_value() {
        assert_eq!(
            si_reading(Some(1.), Dimension::Tbd, "mm").unwrap_err(),
            "dimension is unresolved"
        );
        assert_eq!(
            si_reading(Some(1.), Dimension::Length, "N").unwrap_err(),
            "N is not in the catalog for length"
        );
        assert_eq!(
            si_reading(Some(f64::INFINITY), Dimension::Length, "mm").unwrap_err(),
            "quantity must be finite, got inf"
        );
        assert_eq!(
            si_reading(None, Dimension::Length, "mm").unwrap(),
            (None, "m")
        );
    }
}
