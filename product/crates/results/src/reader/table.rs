//! One projection supplies both the displayed table and its native CSV stream.
use super::{frame::Field, query::axes_label, Column, Held, Identity, Query};
use open_pipe_stress_units::{canonical_unit, convert_for_dimension, unit_by_symbol};
use serde::{Deserialize, Serialize};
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
const WIDTH: usize = 11;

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

fn rounded(value: f64) -> String {
    let scientific = format!("{value:.5e}");
    let (_, exponent) = scientific.split_once('e').unwrap();
    let power: i32 = exponent.parse().unwrap();
    if (-4..6).contains(&power) {
        format!("{value:.*}", (5 - power) as usize)
    } else {
        scientific
    }
}

fn csv_field(line: &mut String, cell: &str, numeric: bool) {
    if !numeric && cell.starts_with(['=', '+', '-', '@', '\t', '\n', '\r', '＝', '＋', '－', '＠'])
    {
        line.push('\'');
    }
    line.push_str(&cell.replace('"', "\"\""));
}

fn write_line(
    output: &mut impl Write,
    fields: impl IntoIterator<Item = (bool, impl AsRef<str>)>,
) -> Result<(), String> {
    let mut line = String::new();
    for (numeric, cell) in fields {
        if !line.is_empty() {
            line.push(',');
        }
        line.push('"');
        csv_field(&mut line, cell.as_ref(), numeric);
        line.push('"');
    }
    line.push_str("\r\n");
    output.write_all(line.as_bytes()).map_err(|e| e.to_string())
}

impl Held {
    pub(super) fn quantity(&self, ordinal: usize) -> Result<&str, String> {
        let kind = self.frame.text(ordinal, Field::Kind)?;
        Ok(&self.kinds.get(kind)?.label)
    }

    pub(super) fn si_unit(&self, ordinal: usize) -> Result<&str, String> {
        let kind = self.frame.text(ordinal, Field::Kind)?;
        let unit = self.frame.text(ordinal, Field::Unit)?;
        let physical = self.kinds.get(kind)?.unit(unit)?.physical();
        Ok(physical
            .and_then(canonical_unit)
            .map_or(unit, |id| id.definition().symbol))
    }

    fn display_row(&self, ordinal: usize, units: DisplayUnits) -> Result<TableRow, String> {
        let (row, definition, unit) = self.checked_row(ordinal)?;
        let mut symbol = row.unit.as_str();
        let mut value = row.value;
        if let (DisplayUnits::Si, Some(dimension)) = (units, unit.physical()) {
            let target = canonical_unit(dimension)
                .expect("All declared physical dimensions have a canonical unit");
            symbol = target.definition().symbol;
            if let Some(number) = row.value {
                let source = unit_by_symbol(&row.unit, dimension)
                    .expect("Units are checked on registration");
                let converted = convert_for_dimension(number, dimension, source, target)
                    .expect("The frame holds finite values of the declared dimension");
                if !converted.is_finite() {
                    return Err("The converted result is outside the display range".into());
                }
                // Why: Adding a zero origin during a linear conversion can discard the sign of zero.
                value = Some(if number == 0.0 { number } else { converted });
            }
        }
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
            Some(basis) if !basis.ref_type.is_empty() => {
                format!("{}:{}", basis.ref_type, basis.ref_id)
            }
            _ => "unstated".into(),
        };
        let axes = row
            .metadata
            .as_ref()
            .map(|m| m.coordinate_system.as_str())
            .unwrap_or_default();
        Ok(TableRow {
            ordinal,
            cells: [
                definition.label.clone(),
                row.entity_ref,
                case,
                location,
                axes_label(axes).to_owned(),
                component,
                value.map(rounded).unwrap_or_default(),
                symbol.to_owned(),
                source,
                row.kind,
                row.id,
            ],
            value: row.value,
            sign: definition.sign.clone(),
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
            write_line(output, [(false, key), (false, value)])?;
        }
        write_line(
            output,
            [
                (false, "Revision"),
                (true, &self.identity.revision.to_string()),
            ],
        )?;
        let labels = headers(units);
        write_line(output, labels.iter().map(|(_, label)| (false, *label)))?;
        let mut written = 0;
        for ordinal in order.iter() {
            let row = self.display_row(ordinal, units)?;
            write_line(
                output,
                labels.iter().zip(&row.cells).map(|((column, _), value)| {
                    ([Column::Value, Column::SourceValue].contains(column), value)
                }),
            )?;
            written += 1;
        }
        Ok(written)
    }
}
