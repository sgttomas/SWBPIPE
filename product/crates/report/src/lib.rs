//! Native report tables for a recorded solve. The caller retains the file decision.
#![forbid(unsafe_code)]

mod buffer;
mod model_input;
mod pdf;
mod recorded;
mod rule_outcomes;
mod rule_sources;
mod table;

pub use buffer::PreparedPdf;
pub use recorded::{RecordedParts, prepare_recorded_pdf, recorded_pdf};

use swbpipe_model_records::model::Model;
use swbpipe_project_store::ProjectError;
use swbpipe_results::reader::{
    Combination, Declaration, Held, Identity, Query, Row, Section, rounded,
};
use swbpipe_units::{Dimension, UnitId, convert_for_dimension, unit_by_symbol};
use table::{Group, Table};

/// Display units. Quantities without a customary counterpart keep their recorded unit.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Units {
    Stored,
    Si,
    UsCustomary,
}

/// Render every reading with its original zero-based publication ordinal.
/// Each batch of at most 128 rows groups matching readings under shared
/// headings, in order of first occurrence. Rows within a group and their
/// source references retain their order. Source indices start at zero
/// within each reading. Sort by ordinal to recover the reader's sequence.
/// Supply the requested identity independently of the available table.
/// The state is the original canonical model identifier carried by the reader.
/// For a selection in a project's history use [recorded_pdf], which also
/// verifies the model and revision against the selected project.
pub fn results_pdf(selected: &Identity, results: &Held, units: Units) -> Result<Vec<u8>, String> {
    let render = || {
        let mut report = Table::new(selected, None)?;
        add_results(&mut report, selected, results, units, None)?;
        report.finish()?.into_vec(None)
    };
    render().map_err(|e| e.to_string())
}

const BATCH: usize = 128;

fn add_results(
    report: &mut Table,
    selected: &Identity,
    results: &Held,
    units: Units,
    model: Option<&Model>,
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
    let mut query = Query {
        offset: 0,
        limit: BATCH,
        filter: Default::default(),
        sort: None,
        locate: None,
    };
    while query.offset < count {
        let page = results.page(&query).map_err(ProjectError::Refused)?;
        for source in &page.rows {
            let row = &source.row;
            if row.value.is_some_and(|v| !v.is_finite())
                || row
                    .component_body
                    .as_ref()
                    .is_some_and(|b| !b.stiffness_scale.is_finite())
            {
                return Err(ProjectError::Refused(format!(
                    "Result {} contains a non-finite reading or stiffness scale.",
                    row.id
                )));
            }
        }
        // Why: A changing store can substitute a different operation while every displayed key still matches.
        let checked = results.page(&query).map_err(ProjectError::Refused)?;
        let expected = query.limit.min(count - query.offset);
        if page.identity != selected
            || checked.identity != selected
            || page.total != count
            || checked.total != count
            || page.rows.len() != expected
            || checked.rows.len() != expected
        {
            return Err(ProjectError::Refused(
                "The result selection changed while preparing the report.".into(),
            ));
        }
        for (i, (source, again)) in page.rows.iter().zip(&checked.rows).enumerate() {
            if source.ordinal != query.offset + i
                || again.ordinal != source.ordinal
                || !same_reading(&source.row, &again.row)
            {
                return Err(ProjectError::Refused(format!(
                    "Result {} changed while preparing the report.",
                    source.row.id
                )));
            }
        }

        drop(checked);

        // Why: Bind every sign to the exact row used for grouping and printing.
        let signs = page
            .rows
            .iter()
            .map(|item| results.reading_sign(&item.row))
            .collect::<Result<Vec<_>, _>>()
            .map_err(ProjectError::Refused)?;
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
            let sign = &signs[first];
            let group = heading(row, kind, sign, model).map_err(ProjectError::Refused)?;
            for (i, item) in page.rows.iter().enumerate().skip(first) {
                if !printed[i] && same_group(row, &item.row) && signs[i] == *sign {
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
        query.offset += expected;
    }
    Ok(())
}

// Why: Row equality compares both numbers numerically and would accept a changed sign of zero.
fn same_reading(row: &Row, again: &Row) -> bool {
    let scale = |r: &Row| {
        r.component_body
            .as_ref()
            .map(|b| b.stiffness_scale.to_bits())
    };
    row == again
        && row.value.map(f64::to_bits) == again.value.map(f64::to_bits)
        && scale(row) == scale(again)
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
            (Some(x), Some(y)) => x.coordinate_system == y.coordinate_system && x.basis == y.basis,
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

fn case_label(
    model: Option<&Model>,
    basis: Option<&swbpipe_results::reader::Basis>,
) -> Result<String, String> {
    match basis {
        None => Ok("Model".into()),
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
            let name = model.and_then(|m| case_name(m, &b.ref_type, &b.ref_id));
            let mut label = format!("{} {}", b.ref_type, field(&b.ref_id));
            if let Some(name) = name {
                label.push_str(" / ");
                label.push_str(&field(name));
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

fn field(value: &str) -> String {
    if needs_quotes(value) {
        format!("\"{}\"", value.replace('"', "\"\""))
    } else {
        value.into()
    }
}

fn heading(
    row: &Row,
    kind: &Declaration,
    sign: &str,
    model: Option<&Model>,
) -> Result<Group, String> {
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
    let title = format!(
        "{} | Kind {} | Axes {} | Frame {}",
        field(&kind.label),
        field(&row.kind),
        field(&kind.axes),
        field(frame)
    );
    let mut details = Vec::new();
    if let Some(m) = meta.filter(|m| !m.basis.trim().is_empty()) {
        details.push(format!("Basis {}", field(&m.basis)));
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
    Ok(Group::new(case, title, details))
}
