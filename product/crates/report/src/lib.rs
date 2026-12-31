//! Native report tables for a recorded solve. The caller retains the file decision.
#![forbid(unsafe_code)]

mod buffer;
mod pdf;
mod recorded;
mod table;

pub use buffer::PreparedPdf;
pub use recorded::{RecordedParts, prepare_recorded_pdf, recorded_pdf};

use swbpipe_model_records::model::Model;
use swbpipe_project_store::{Memory, ProjectError};
use swbpipe_results::reader::{
    Combination, Declaration, DisplayUnits, Held, Identity, Query, Row, Section, rounded,
};
use swbpipe_units::{Dimension, UnitId, convert_for_dimension, unit_by_symbol};
use table::{Group, Span, Span::Text, Table};

/// Display units. Quantities without a customary counterpart keep their recorded unit.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Units {
    Stored,
    Si,
    UsCustomary,
}

const BATCH: usize = 128;

fn add_results(
    report: &mut Table,
    selected: &Identity,
    results: &Held,
    units: Units,
    model: &Model,
    memory: &dyn Memory,
) -> Result<(), ProjectError> {
    if results.identity() != selected {
        return Err(ProjectError::Refused(
            "The results do not belong to the selected solve and model revision.".into(),
        ));
    }
    let count = results.len();
    if count == 0 {
        return Err(ProjectError::Refused(
            "The selected solve has no result rows.".into(),
        ));
    }
    report.results(units)?;
    let request = |offset, limit| Query {
        offset,
        limit,
        filter: Default::default(),
        sort: None,
        locate: None,
    };
    for offset in (0..count).step_by(BATCH) {
        let query = request(offset, BATCH);
        let page = results.page(&query).map_err(ProjectError::Refused)?;
        let expected = query.limit.min(count - query.offset);
        if page.identity != selected
            || page.total != count
            || page.rows.len() != expected
            || page
                .rows
                .iter()
                .enumerate()
                .any(|(i, item)| item.ordinal != query.offset + i)
        {
            return Err(ProjectError::Refused(
                "The result selection changed while preparing the report.".into(),
            ));
        }

        let mut printed = [false; BATCH];
        for (first, source) in page.rows.iter().enumerate() {
            if printed[first] {
                continue;
            }
            let row = &source.row;
            let kind = results
                .kinds()
                .get(&row.kind)
                .map_err(ProjectError::Refused)?;
            // Why: IF-04 publishes a checked sign in its table. Read one immutable
            // row per group so long declarations aren't copied for every reading.
            // In addition to the stored row allowance, cover a label and two sign
            // strings, including replacement during spreadsheet quoting.
            let bytes = (kind.label.len() as u64)
                .saturating_mul(3)
                .saturating_add((kind.sign.len() as u64).saturating_mul(4));
            let _declaration = memory.reserve("PDF declaration", bytes).map_err(|reason| {
                ProjectError::Memory {
                    what: "PDF declaration".into(),
                    bytes,
                    reason,
                }
            })?;
            let shown = results
                .table(&request(source.ordinal, 1), DisplayUnits::Stored)
                .map_err(ProjectError::Refused)?;
            let [item] = shown.rows.as_slice() else {
                return Err(ProjectError::Refused(
                    "The selected result is missing.".into(),
                ));
            };
            if shown.identity != selected
                || shown.total != count
                || item.ordinal != source.ordinal
                || row.value.map(f64::to_bits) != item.value.map(f64::to_bits)
                || row.source_result_refs != item.sources
            {
                return Err(ProjectError::Refused(
                    "The result selection changed while preparing the report.".into(),
                ));
            }
            let group = heading(row, kind, &item.sign, model).map_err(ProjectError::Refused)?;
            for (i, item) in page.rows.iter().enumerate().skip(first) {
                if !printed[i] && same_group(row, &item.row) {
                    let reading = reading(&item.row, kind, units).map_err(ProjectError::Refused)?;
                    report.add(
                        item.ordinal,
                        &group,
                        i == first,
                        &item.row,
                        kind.place,
                        reading,
                    )?;
                    printed[i] = true;
                }
            }
        }
    }
    Ok(())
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

fn same_group(a: &Row, b: &Row) -> bool {
    a.kind == b.kind
        && a.basis_ref == b.basis_ref
        && match (&a.metadata, &b.metadata) {
            (None, None) => true,
            (Some(x), Some(y)) => {
                x.coordinate_system == y.coordinate_system
                    && x.basis == y.basis
                    && x.sign_convention == y.sign_convention
            }
            _ => false,
        }
}

fn stated(text: &str) -> &str {
    if text.trim().is_empty() {
        "unstated"
    } else {
        text
    }
}

fn published_section(basis: &str) -> Option<&str> {
    let (recovery, section) = basis.split_once("; section_basis=")?;
    if recovery.trim().is_empty()
        || recovery.trim_start().starts_with("explicit_user_")
        || recovery.contains("section_basis=")
    {
        return None;
    }
    matches!(
        section,
        "nominal_section" | "mill_section" | "reduced_section"
    )
    .then_some(section)
}

fn case_name<'a>(model: &'a Model, basis: &str, id: &str) -> Option<&'a str> {
    model
        .get(id)
        .filter(|record| {
            matches!(
                (basis, record.kind.as_str()),
                ("load_case", "case") | ("combination", "combination") | ("envelope", "envelope")
            )
        })
        .and_then(|r| r.text("name"))
        .filter(|n| !n.trim().is_empty())
}

fn case_label<'a>(
    model: &'a Model,
    basis: Option<&'a swbpipe_results::reader::Basis>,
) -> Result<Vec<Span<'a>>, String> {
    match basis {
        None => Ok(vec![Text("Model")]),
        Some(b)
            if b.ref_type.is_empty()
                || (b.ref_type == "No" && b.ref_id.split_whitespace().eq(["case", "named"]))
                || b.ref_type.contains(':')
                || b.ref_type.contains(char::is_whitespace)
                || b.ref_id.trim().is_empty() =>
        {
            Err("The solve has an incomplete or ambiguous case reference.".into())
        }
        Some(b) => {
            let mut label = vec![Text(&b.ref_type), Text(" "), Span::field(&b.ref_id)];
            if let Some(name) = case_name(model, &b.ref_type, &b.ref_id) {
                label.extend([Text(" / "), Span::field(name)]);
            }
            Ok(label)
        }
    }
}

// Why: A slash separating an ID and name, or a vertical bar between fields, can also occur inside a label.
fn needs_quotes(value: &str) -> bool {
    value.split(' ').any(|word| word == "/")
        || value.contains(['|', '"'])
        || value.starts_with(' ')
        || value.ends_with(' ')
}

fn heading<'a>(
    row: &'a Row,
    kind: &'a Declaration,
    sign: &'a str,
    model: &'a Model,
) -> Result<Group<'a>, String> {
    let case = case_label(model, row.basis_ref.as_ref())?;
    let meta = row.metadata.as_ref();
    // Why: IF-04 treats a BOM as whitespace and a next-line character as a stated frame.
    let frame = meta.map_or("-", |m| {
        if m.coordinate_system
            .chars()
            .all(|c| c == '\u{feff}' || (c != '\u{0085}' && c.is_whitespace()))
        {
            "unstated"
        } else {
            m.coordinate_system.as_str()
        }
    });
    let title = vec![
        Span::field(&kind.label),
        Text(" | Kind "),
        Span::field(&row.kind),
        Text(" | Axes "),
        Span::field(&kind.axes),
        Text(" | Frame "),
        Span::field(frame),
    ];
    let mut details = Vec::new();
    if let Some(m) = meta.filter(|m| !m.basis.trim().is_empty()) {
        details.push(vec![Text("Basis "), Span::field(&m.basis)]);
    }
    match kind.section {
        Section::Nominal => details.push(vec![Text("Section nominal")]),
        Section::Reduced => details.push(vec![Text("Section reduced")]),
        Section::PublishedBasis => {
            let section = meta
                .and_then(|m| published_section(&m.basis))
                .unwrap_or("unstated");
            details.push(vec![Text("Section basis "), Text(section)]);
        }
        Section::NotApplicable => {}
    }
    details.push(vec![Text("Sign "), Text(sign)]);
    if let Some(basis) = &row.basis_ref {
        if basis.ref_type == "envelope" || sign.starts_with("Envelope.") {
            details.push(vec![Text(
                "Governing source unavailable. References do not identify the selected operand.",
            )]);
        } else if basis.ref_type == "combination"
            && !matches!(kind.combine, Combination::Separate | Combination::State)
            && (sign.starts_with("Linear combination")
                || sign.starts_with("Absolute sum.")
                || sign.starts_with("Square root of the sum of squares"))
        {
            details.push(vec![Text(
                "Operand factors unavailable in the supplied rows.",
            )]);
        }
    }
    Ok(Group::new(case, title, details))
}
