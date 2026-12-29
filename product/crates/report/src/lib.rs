//! Native result tables for a recorded solve. The caller retains the file decision.
#![forbid(unsafe_code)]

mod pdf;
mod recorded;
mod table;

pub use recorded::{RecordedParts, recorded_pdf};

use swbpipe_results::reader::{
    Combination, Declaration, DisplayUnits, Held, Identity, Query, Row, Section, TableRow, rounded,
    text_label,
};
use swbpipe_units::{Dimension, UnitId, convert_for_dimension, unit_by_symbol};
use table::{Entry, Table};

/// Display units. Quantities without a customary counterpart keep their recorded unit.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Units {
    Stored,
    Si,
    UsCustomary,
}

/// Render all rows in publication order. Supply the identity requested by the
/// person independently of the table made available for that request.
/// The state is the original canonical model identifier carried by the reader.
/// For a selection in a project's history use [recorded_pdf], which also
/// verifies the model and revision against the selected project.
pub fn results_pdf(selected: &Identity, results: &Held, units: Units) -> Result<Vec<u8>, String> {
    let mut report = Table::new(selected)?;
    add_results(&mut report, selected, results, units)?;
    report.finish()
}

const BATCH: usize = 128;

fn add_results(
    report: &mut Table,
    selected: &Identity,
    results: &Held,
    units: Units,
) -> Result<(), String> {
    if results.identity() != selected {
        return Err("The results do not belong to the selected solve and model revision.".into());
    }
    let count = results.len();
    if count == 0 {
        return Err("The selected solve has no result rows.".into());
    }
    report.results(units);
    let mut query = Query {
        offset: 0,
        limit: BATCH,
        filter: Default::default(),
        sort: None,
        locate: None,
    };
    while query.offset < count {
        // Why: The table supplies row-specific signs. Original keys and section metadata precede spreadsheet quoting.
        let page = results.page(&query)?;
        for source in &page.rows {
            let row = &source.row;
            if row.value.is_some_and(|v| !v.is_finite())
                || row
                    .component_body
                    .as_ref()
                    .is_some_and(|b| !b.stiffness_scale.is_finite())
            {
                return Err(format!(
                    "Result {} contains a non-finite reading or stiffness scale.",
                    row.id
                ));
            }
        }
        let display = results.table(&query, DisplayUnits::Stored)?;
        let expected = query.limit.min(count - query.offset);
        if page.identity != selected
            || display.identity != selected
            || page.total != count
            || display.total != count
            || page.rows.len() != expected
            || display.rows.len() != expected
        {
            return Err("The result selection changed while preparing the report.".into());
        }
        for (source, shown) in page.rows.into_iter().zip(display.rows) {
            let row = source.row;
            if source.ordinal != query.offset
                || shown.ordinal != source.ordinal
                || !same_reading(&row, &shown)
            {
                return Err(format!(
                    "Result {} changed while preparing the report.",
                    row.id
                ));
            }
            let kind = results.kinds().get(&row.kind)?;
            let entry = entry(&row, kind, &shown.sign, units)?;
            query.offset += 1;
            report.add(query.offset, entry);
        }
    }
    Ok(())
}

// Why: Equal numbers and source links can denote distinct operations with opposite sign meanings.
fn same_reading(row: &Row, shown: &TableRow) -> bool {
    let meta = row.metadata.as_ref();
    let component = meta.map_or("", |m| &m.component);
    let location = meta.map_or("", |m| &m.location);
    let frame = meta.map_or("", |m| &m.coordinate_system);
    let frame = if frame
        .chars()
        .all(|c| c == '\u{feff}' || (c != '\u{0085}' && c.is_whitespace()))
    {
        "unstated"
    } else {
        frame
    };
    let case = row.basis_ref.as_ref().map_or_else(
        || "unstated".into(),
        |b| format!("{}:{}", b.ref_type, b.ref_id),
    );
    let [
        _,
        entity,
        basis,
        station,
        axes,
        part,
        _,
        unit,
        _,
        kind,
        id,
        _,
    ] = &shown.cells;
    let same = |cell: &String, raw: &str| *cell == text_label(raw.into());
    shown.value.map(f64::to_bits) == row.value.map(f64::to_bits)
        && shown.sources == row.source_result_refs
        && same(id, &row.id)
        && same(kind, &row.kind)
        && same(unit, &row.unit)
        && same(entity, &row.entity_ref)
        && same(basis, &case)
        && same(station, location)
        && same(axes, frame)
        && same(part, component)
}

fn reading(row: &Row, kind: &Declaration, units: Units) -> Result<(String, String), String> {
    let dimension = &kind.unit(&row.unit)?.dimension;
    let target = match (units, dimension.as_str()) {
        (Units::Stored, _) | (_, "dimensionless" | "work") => None,
        (Units::Si, _) => {
            let physical = Dimension::from_schema_value(dimension).map_err(|e| e.to_string())?;
            swbpipe_units::canonical_unit(physical)
        }
        (Units::UsCustomary, "length") => Some(UnitId::Inch),
        (Units::UsCustomary, "force") => Some(UnitId::PoundForce),
        (Units::UsCustomary, "moment") => Some(UnitId::PoundForceInch),
        (Units::UsCustomary, "stress") => Some(UnitId::Psi),
        (Units::UsCustomary, "linear_stiffness") => Some(UnitId::PoundForcePerInch),
        _ => None,
    };
    let mut value = row.value;
    let mut symbol = row.unit.as_str();
    if let Some(to) = target {
        let physical = Dimension::from_schema_value(dimension).map_err(|e| e.to_string())?;
        let from = unit_by_symbol(symbol, physical).map_err(|e| e.to_string())?;
        if let Some(v) = value {
            let converted =
                convert_for_dimension(v, physical, from, to).map_err(|e| e.to_string())?;
            value = Some(if v == 0.0 { v } else { converted });
        }
        symbol = to.definition().symbol;
    }
    let number = match value {
        Some(v) if v.is_finite() => rounded(v),
        Some(_) => return Err(format!("Result {} is outside the display range.", row.id)),
        None => "No value".into(),
    };
    Ok((number, symbol.into()))
}

fn stated(text: &str) -> &str {
    if text.trim().is_empty() {
        "unstated"
    } else {
        text
    }
}

fn published_section(basis: &str) -> Option<&str> {
    let token = basis.rsplit(';').next()?.trim();
    let section = token.strip_prefix("section_basis=").unwrap_or(token);
    matches!(
        section,
        "nominal_section" | "reduced_section" | "mill_section"
    )
    .then_some(section)
}

fn case_label(basis: Option<&swbpipe_results::reader::Basis>) -> Result<String, String> {
    match basis {
        None => Ok("Model".into()),
        Some(b)
            if b.ref_type.is_empty()
                || b.ref_type.contains(':')
                || b.ref_type.contains(char::is_whitespace)
                || b.ref_id.trim().is_empty() =>
        {
            Err("The solve has an incomplete or ambiguous case reference.".into())
        }
        Some(b) => Ok(format!("{} {}", b.ref_type, b.ref_id)),
    }
}

fn entry(row: &Row, kind: &Declaration, sign: &str, units: Units) -> Result<Entry, String> {
    let (number, unit) = reading(row, kind, units)?;
    let case = case_label(row.basis_ref.as_ref())?;
    let mut details = vec![format!(
        "ID {} | Kind {} | Axes {}",
        row.id, row.kind, kind.axes
    )];
    let meta = row.metadata.as_ref();
    if let Some(m) = meta {
        details.push(format!(
            "Component {} | Frame {} | Location {}",
            stated(&m.component),
            stated(&m.coordinate_system),
            stated(&m.location)
        ));
        if !m.basis.trim().is_empty() {
            details.push(format!("Basis {}", m.basis));
        }
    }
    match kind.section {
        Section::Nominal => details.push("Section nominal".into()),
        Section::Reduced => details.push("Section reduced".into()),
        Section::PublishedBasis => {
            let section = meta
                .and_then(|m| published_section(&m.basis))
                .unwrap_or("unstated");
            details.push(format!("Section basis {section}"));
        }
        Section::NotApplicable => {}
    }
    if let Some(body) = &row.component_body {
        details.push(format!(
            "Body {} | Section {} | Stiffness scale {}",
            body.component_ref, body.section_role, body.stiffness_scale
        ));
    }
    details.push(format!("Sign {sign}"));
    if let Some(basis) = &row.basis_ref {
        if basis.ref_type == "envelope" || sign.starts_with("Envelope.") {
            details.push(
                "Governing source unavailable. References do not identify the selected operand."
                    .into(),
            );
        } else if basis.ref_type == "combination"
            && !matches!(kind.combine, Combination::Separate | Combination::State)
            && (sign.starts_with("Linear combination")
                || sign.starts_with("Absolute sum.")
                || sign.starts_with("Square root of the sum of squares"))
        {
            details.push("Operand factors unavailable in the supplied rows.".into());
        }
    }
    for source in &row.source_result_refs {
        details.push(format!("Source reference {source}"));
    }
    Ok(Entry {
        cells: [
            case,
            kind.label.clone(),
            format!("{:?} {}", kind.place, row.entity_ref),
            number,
            unit,
        ],
        details,
    })
}
