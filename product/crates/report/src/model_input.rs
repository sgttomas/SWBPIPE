//! Model inputs and case definitions in their original units, from the recorded state.
use crate::table::Span::{Quoted, Text};
use crate::{
    Table,
    buffer::{Buffer, Render},
    table::InputRecord,
};
use std::fmt::Write;
use swbpipe_model_records::model::{
    Attribution, Author, Datum, Model, Origin, PressureBasis, Record, definition::MODEL,
};
use swbpipe_project_store::Memory;

const UNANSWERED: &str = "Not entered";

pub(super) fn quoted(value: &str) -> String {
    format!("\"{}\"", value.replace('"', "\"\""))
}

fn author(who: Author) -> &'static str {
    match who {
        Author::Person => "Person",
        Author::Assistant => "Assistant",
    }
}

fn source(entry: &Attribution) -> String {
    let origin = match &entry.origin {
        Origin::Entered {} => "Entered".into(),
        Origin::EnteredByAssistant {} => "Assistant entry".into(),
        Origin::Imported { file, record } => format!(
            "Imported | File {} | Record {}",
            quoted(file),
            quoted(record)
        ),
        Origin::Carried { record, field } => format!(
            "Carried | Record {} | Field {}",
            quoted(record),
            quoted(field)
        ),
        Origin::Proposed { proposal } => format!("Proposed | Proposal {}", quoted(proposal)),
        Origin::Library {
            file,
            version,
            record,
            content_sha256,
        } => format!(
            "Library | File {} | Version {} | Record {} | SHA-256 {content_sha256}",
            quoted(file),
            quoted(version),
            quoted(record)
        ),
    };
    let mut line = format!("{origin} | Author {}", author(entry.author));
    if entry.pending {
        line.push_str(" | Pending confirmation");
    }
    if let Some(decision) = &entry.confirmation {
        write!(
            line,
            " | Confirmed by {} | Change {}",
            author(decision.by),
            quoted(&decision.change)
        )
        .unwrap();
    }
    if let Some(note) = &entry.note {
        write!(line, " | Note {}", quoted(note)).unwrap();
    }
    line
}

pub(super) fn listing(report: &mut Table, model: &Model) -> Render {
    report.inputs()?;
    let data = model.records();
    let mut row = 0;
    for record in std::iter::once(&data.project).chain(&data.records) {
        row += 1;
        let id = quoted(&record.id);
        let group = InputRecord::new(&record.kind, &id, row);
        report.input_row(&group, row, true, "Record ID", &id, &source(&record.source))?;
        let layout = &MODEL.records[&record.kind];
        for (key, domain) in &layout.fields {
            let Some(field) = record.fields.get(key) else {
                continue;
            };
            let name = format!("{key} [{domain}]");
            if let Some(entry) = &field.entered {
                row += 1;
                let mut value = entered(record, key);
                if record.pressure_basis(key) == Some(PressureBasis::NotApplicable) {
                    value.push_str(" (surface pressure)");
                }
                report.input_row(&group, row, false, &name, &value, &source(&entry.source))?;
            }
            // Why: An unanswered offer can remain beside a different entered value.
            if let Some(offer) = &field.offered {
                row += 1;
                report.input_row(
                    &group,
                    row,
                    false,
                    &format!("Offer {name}"),
                    &cell(offer),
                    "Offer only",
                )?;
            }
        }
    }
    Ok(())
}

fn text(record: &Record, key: &str) -> String {
    record.text(key).map_or_else(|| UNANSWERED.into(), quoted)
}

fn cell(value: &Datum) -> String {
    match value {
        Datum::Text(value) => quoted(value),
        Datum::Quantity(q) => format!("{} [{}]", q.value, q.unit),
        Datum::Flag(true) => "Yes".into(),
        Datum::Flag(false) => "No".into(),
        Datum::List(items) if items.is_empty() => "None".into(),
        Datum::List(items) => items
            .iter()
            .map(|s| quoted(s))
            .collect::<Vec<_>>()
            .join(", "),
    }
}

fn entered(record: &Record, key: &str) -> String {
    let value = record.entered(key);
    let amount = value.map_or_else(|| UNANSWERED.into(), cell);
    let basis = match record.pressure_basis(key) {
        Some(PressureBasis::Gauge) => "gauge",
        Some(PressureBasis::Absolute) => "absolute",
        Some(PressureBasis::NotStated) if value.is_none() => UNANSWERED,
        Some(PressureBasis::NotStated) => "(basis not entered)",
        Some(PressureBasis::NotApplicable) | None => return amount,
    };
    if value.is_none() {
        return format!("{amount} | Basis {basis}");
    }
    format!("{amount} {basis}")
}

// Why: Region IDs can persist across states even when the applied pressure changes.
fn regions<'a>(model: &'a Model, owner: &'a Record) -> impl Iterator<Item = String> + 'a {
    let (ids, prefix) = if owner.kind == "pressure_load" {
        (
            owner.list("regions"),
            format!("Load {} | ", quoted(&owner.id)),
        )
    } else {
        (owner.list("pressure_regions"), String::new())
    };
    let empty = match ids {
        None => Some(format!("{prefix}Pressure regions {UNANSWERED}")),
        Some([]) => Some(format!("{prefix}Pressure regions None")),
        _ => None,
    };
    empty
        .into_iter()
        .chain(ids.unwrap_or_default().iter().map(move |id| {
            let title = format!("{prefix}Pressure region {}", quoted(id));
            let Some(region) = model.get(id) else {
                return format!("{title} | Missing reference");
            };
            format!(
                "{title} | Name {} | Pressure {} | Members {} | Terminals {}",
                text(region, "name"),
                entered(region, "pressure"),
                entered(region, "members"),
                entered(region, "terminals")
            )
        }))
}

fn label(kind: &str) -> &str {
    match kind {
        "case" => "Case",
        "combination" => "Combination",
        "envelope" => "Envelope",
        _ => "Unknown",
    }
}

fn reference(model: &Model, id: &str) -> String {
    let kind = model
        .get(id)
        .map_or("Missing reference", |r| label(&r.kind));
    format!("{kind} {}", quoted(id))
}

// Why: A case can share a primitive load with another case. Follow the case's list in order.
struct LoadRow<'a> {
    load_id: &'a str,
    load: Option<&'a Record>,
}

impl LoadRow<'_> {
    fn line(&self) -> String {
        let id = quoted(self.load_id);
        let Some(load) = self.load else {
            return format!("Load {id} | Missing reference");
        };
        let mut line = format!("Load {id} | {}", load.kind.replace('_', " "));
        for (key, field) in &load.fields {
            if matches!(key.as_str(), "notes" | "tags" | "regions") {
                continue;
            }
            if field.entered.is_some() {
                line.push_str(&format!(
                    " | {} {}",
                    key.replace('_', " "),
                    entered(load, key)
                ));
            }
        }
        line
    }
}

fn loads<'a>(model: &'a Model, case: &'a Record) -> impl Iterator<Item = String> + 'a {
    let ids = case.list("loads");
    let empty = match ids {
        None => Some("Primitive loads Not entered".into()),
        Some([]) => Some("Primitive loads None".into()),
        _ => None,
    };
    let loads = ids.unwrap_or_default().iter().flat_map(|load_id| {
        let load = model.get(load_id);
        let row = LoadRow { load_id, load };
        let children = load
            .filter(|r| r.kind == "pressure_load")
            .into_iter()
            .flat_map(|r| regions(model, r));
        std::iter::once(row.line()).chain(children)
    });
    let settings = case.fields.iter().filter_map(|(key, field)| {
        if matches!(
            key.as_str(),
            "name" | "category" | "loads" | "pressure_regions" | "tags" | "notes" | "number"
        ) {
            return None;
        }
        Some(format!(
            "{} {}",
            key.replace('_', " "),
            cell(&field.entered.as_ref()?.value)
        ))
    });
    empty
        .into_iter()
        .chain(loads)
        .chain(regions(model, case))
        .chain(settings)
}

// Why: Factors and references belong to individual term records, even for repeated operands.
struct CombinationRow<'a> {
    definition: &'a Record,
    terms: &'a [usize],
}

impl CombinationRow<'_> {
    fn method(&self, model: &Model) -> String {
        let method = match self.definition.text("method") {
            Some("algebraic") => "Algebraic sum",
            Some("absolute") => "Absolute sum",
            Some("srss") => "Square root of the sum of squares",
            Some(other) => return format!("Method {}", quoted(other)),
            None => UNANSWERED,
        };
        let mut line = format!("Method {method}");
        if self.definition.text("method") == Some("algebraic")
            && let Some((add, subtract)) = self.difference(model)
        {
            line.push_str(&format!(
                " | Difference {} minus {}",
                quoted(add),
                quoted(subtract)
            ));
        }
        line
    }

    fn difference<'a>(&self, model: &'a Model) -> Option<(&'a str, &'a str)> {
        let [a, b] = self.terms else { return None };
        let records = &model.records().records;
        let (a, b) = (&records[*a], &records[*b]);
        let x = a.text("operand")?;
        let y = b.text("operand")?;
        if x == y || model.get(x)?.kind != "case" || model.get(y)?.kind != "case" {
            return None;
        }
        let p = a.quantity("factor")?;
        let q = b.quantity("factor")?;
        if p.unit != "1" || q.unit != "1" {
            return None;
        }
        match (p.value, q.value) {
            (1., -1.) => Some((x, y)),
            (-1., 1.) => Some((y, x)),
            _ => None,
        }
    }

    fn lines<'a>(&'a self, model: &'a Model) -> impl Iterator<Item = String> + 'a {
        let method = std::iter::once(self.method(model));
        let empty = self.terms.is_empty().then(|| "Terms None".into());
        method.chain(empty).chain(
            self.terms
                .iter()
                .map(|&i| term_line(model, &model.records().records[i])),
        )
    }
}

fn term_line(model: &Model, term: &Record) -> String {
    let operand = term
        .text("operand")
        .map_or_else(|| "Operand Not entered".into(), |id| reference(model, id));
    let factor = term
        .entered("factor")
        .map_or_else(|| UNANSWERED.into(), cell);
    format!("Term {} | {operand} | Factor {factor}", quoted(&term.id))
}

fn envelope<'a>(model: &'a Model, record: &'a Record) -> impl Iterator<Item = String> + 'a {
    let method =
        std::iter::once("Method Envelope | Greatest and least per quantity | No factors".into());
    let members = record.list("operands");
    let empty = match members {
        None => Some("Operands Not entered".into()),
        Some([]) => Some("Operands None".into()),
        _ => None,
    };
    method.chain(empty).chain(
        members
            .unwrap_or_default()
            .iter()
            .enumerate()
            .map(|(i, id)| format!("Operand {} | {}", i + 1, reference(model, id))),
    )
}

pub(super) fn cases_and_combinations(
    report: &mut Table,
    model: &Model,
    memory: &dyn Memory,
) -> Render {
    let records = &model.records().records;
    let terms = records
        .iter()
        .enumerate()
        .filter_map(|(i, r)| (r.kind == "term").then_some(i));
    let count = terms.clone().count();
    let mut order = if count == 0 {
        Buffer::empty()
    } else {
        Buffer::allocate(Some(memory), "PDF term index", count)?
    };
    order.data.extend(terms);
    // Why: The original position keeps terms in entered order without a stable sort's scratch allocation.
    let parent = |i: usize| records[i].text("combination");
    order.data.sort_unstable_by_key(|&i| (parent(i), i));
    let terms_for = |id: Option<&str>| {
        let start = order.data.partition_point(|&i| parent(i) < id);
        let end = order.data.partition_point(|&i| parent(i) <= id);
        &order.data[start..end]
    };
    report.definitions()?;
    let mut number = 0;
    for record in records {
        if !matches!(record.kind.as_str(), "case" | "combination" | "envelope") {
            continue;
        }
        number += 1;
        let heading = [
            Text(label(&record.kind)),
            Text(" "),
            Quoted(&record.id),
            Text(" | Name "),
            record.text("name").map_or(Text(UNANSWERED), Quoted),
            Text(" | Category "),
            record.text("category").map_or(Text(UNANSWERED), Quoted),
        ];
        match record.kind.as_str() {
            "case" => report.definition(number, &heading, loads(model, record))?,
            "combination" => {
                let row = CombinationRow {
                    definition: record,
                    terms: terms_for(Some(&record.id)),
                };
                report.definition(number, &heading, row.lines(model))?;
            }
            _ => report.definition(number, &heading, envelope(model, record))?,
        }
    }
    let unassigned = terms_for(None);
    if !unassigned.is_empty() {
        number += 1;
        report.definition(
            number,
            &[Text("Terms without a recorded combination")],
            unassigned.iter().map(|&i| term_line(model, &records[i])),
        )?;
    }
    if number == 0 {
        report.empty("No cases or combinations recorded.")?;
    }
    Ok(())
}
