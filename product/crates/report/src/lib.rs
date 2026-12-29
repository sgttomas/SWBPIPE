//! Native result tables for a recorded solve. The caller retains the file decision.
#![forbid(unsafe_code)]

mod pdf;
mod table;

use swbpipe_results::reader::{
    Declaration, DisplayUnits, Held, Identity, Query, Row, Section, rounded,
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
pub fn results_pdf(selected: &Identity, results: &Held, units: Units) -> Result<Vec<u8>, String> {
    if results.identity() != selected {
        return Err("The results do not belong to the selected solve and model revision.".into());
    }
    let count = results.len();
    if count == 0 {
        return Err("The selected solve has no result rows.".into());
    }
    let mut report = Table::new(selected, units)?;
    let mut query = Query {
        offset: 0,
        limit: 128,
        filter: Default::default(),
        sort: None,
        locate: None,
    };
    while query.offset < count {
        // Why: The table supplies row-specific signs. Original keys and section metadata precede spreadsheet quoting.
        let page = results.page(&query)?;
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
                || shown.value.map(f64::to_bits) != row.value.map(f64::to_bits)
                || shown.sources != row.source_result_refs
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
    report.finish()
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

fn entry(row: &Row, kind: &Declaration, sign: &str, units: Units) -> Result<Entry, String> {
    let (number, unit) = reading(row, kind, units)?;
    let case = row.basis_ref.as_ref().map_or_else(
        || "Model".into(),
        |b| format!("{} {}", b.ref_type, b.ref_id),
    );
    let mut details = vec![format!(
        "ID {}   |   Kind {}   |   Axes {}",
        row.id, row.kind, kind.axes
    )];
    if let Some(meta) = &row.metadata {
        details.push(format!(
            "Component {}   |   Frame {}   |   Location {}",
            meta.component, meta.coordinate_system, meta.location
        ));
        if !meta.basis.is_empty() {
            let label = if kind.section == Section::PublishedBasis {
                "Section basis"
            } else {
                "Basis"
            };
            details.push(format!("{label} {}", meta.basis));
        }
        if !meta.sign_convention.is_empty() && meta.sign_convention != sign {
            details.push(format!("Recorded convention {}", meta.sign_convention));
        }
    }
    match kind.section {
        Section::Nominal => details.push("Section nominal".into()),
        Section::Reduced => details.push("Section reduced".into()),
        Section::PublishedBasis if row.metadata.as_ref().is_none_or(|m| m.basis.is_empty()) => {
            details.push("Section basis unstated".into())
        }
        _ => {}
    }
    if let Some(body) = &row.component_body {
        details.push(format!(
            "Body {}   |   Section {}   |   Stiffness scale {}",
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
        } else if basis.ref_type == "combination" {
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
