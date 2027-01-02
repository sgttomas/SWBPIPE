//! Bind a report to the immutable solve record before asking for rows or messages.
use crate::buffer::Buffer;
use crate::table::Span;
use crate::table::Span::Text;
use crate::{BATCH, PreparedPdf, Table, Units, add_results, case_label};
use std::{collections::BTreeSet, sync::Arc};
use swbpipe_model_records::model::Model;
use swbpipe_project_store::{CaseEnd, Lease, Memory, Need, Project, ProjectError, SolveHead};
use swbpipe_results::reader::{Basis, Held, Identity, Kinds};

/// The tables to print from a recorded solve.
#[derive(Clone, Copy)]
pub enum RecordedParts {
    Results(Units),
    Warnings,
    ResultsAndWarnings(Units),
}

/// Read the selected solve from this project, even if another model is open.
/// The caller supplies the selection and the product's result declarations.
/// Each batch of 128 readings is grouped by case, kind, frame, basis and sign.
/// Original row ordinals and source indices start at zero. Case names come
/// from the original model. The caller chooses the output destination.
/// Results also show explicit "Not solved" outcomes from the same record,
/// including their reasons and affected references. Each such key must be unique.
/// The PDF identifies the application version that wrote it. The recorded
/// solve's build identifies the solver that originally produced its rows.
/// No file is opened or saved by the report writer.
/// The caller takes ownership of the returned vector without a memory grant.
/// Use [prepare_recorded_pdf] to keep the output charged while it is held.
pub fn recorded_pdf(
    project: &Project,
    selected: &Identity,
    kinds: Arc<Kinds>,
    parts: RecordedParts,
    memory: &dyn Memory,
) -> Result<Vec<u8>, ProjectError> {
    prepare_recorded_pdf(project, selected, kinds, parts, memory)?.into_vec(Some(memory))
}

/// Prepare the same report as [recorded_pdf] for a caller retaining the output.
/// Project grants cover the history, model and reader while in use. The
/// returned chunks hold their grants until the caller releases them.
pub fn prepare_recorded_pdf(
    project: &Project,
    selected: &Identity,
    kinds: Arc<Kinds>,
    parts: RecordedParts,
    memory: &dyn Memory,
) -> Result<PreparedPdf, ProjectError> {
    project.with_history(memory, |states| {
        let record = states
            .iter()
            .flat_map(|s| &s.solves)
            .find(|r| r.solve == selected.solve)
            .ok_or_else(|| {
                ProjectError::Refused(format!("The history has no solve {}.", selected.solve))
            })?;
        // Why: The stored reader takes its revision from its caller. It cannot check a requested revision for us.
        if record.state != selected.state || record.revision != selected.revision {
            return Err(ProjectError::Refused(
                "The selected model state or revision does not match the recorded solve.".into(),
            ));
        }
        project.with_model(&record.state, memory, |model| {
            solve_sections(project, selected, kinds, parts, memory, record, model)
        })?
    })?
}

fn solve_sections(
    project: &Project,
    selected: &Identity,
    kinds: Arc<Kinds>,
    parts: RecordedParts,
    memory: &dyn Memory,
    record: &SolveHead,
    model: &Model,
) -> Result<PreparedPdf, ProjectError> {
    if model.state_id() != record.state {
        return Err(ProjectError::Refused(
            "The original model does not match the solve's recorded state.".into(),
        ));
    }
    let mut report = Table::new(selected, Some(memory))?;
    let (results, warnings) = match parts {
        RecordedParts::Results(units) => (Some(units), false),
        RecordedParts::Warnings => (None, true),
        RecordedParts::ResultsAndWarnings(units) => (Some(units), true),
    };
    if let Some(units) = results {
        project.table(&record.solve)?.read(
            kinds.clone(),
            record.revision,
            Need::Rows(BATCH + 1),
            memory,
            |reader| {
                Ok(add_results(
                    &mut report,
                    selected,
                    reader,
                    units,
                    model,
                    memory,
                ))
            },
        )??;
        add_not_solved(&mut report, record, model, memory)?;
    }
    if warnings {
        let table = project.table(&record.solve)?;
        let cases = table.read(
            kinds.clone(),
            record.revision,
            Need::Quantities,
            memory,
            |reader| Ok(warning_cases(reader, record, model, memory)),
        )??;
        table.read(kinds, record.revision, Need::Messages, memory, |reader| {
            if reader.identity() != selected {
                return Err("The warning messages do not belong to the selected solve.".into());
            }
            Ok(add_warnings(
                &mut report,
                reader,
                record,
                &cases.keys.data,
                model,
            ))
        })??;
    }
    report.finish()
}

// Why: The keys outlive the quantities reading. Its grant cannot cover the warning index.
struct WarningCases {
    keys: Buffer<Basis>,
    _text: Box<dyn Lease>,
}

fn warning_cases(
    reader: &Held,
    record: &SolveHead,
    model: &Model,
    memory: &dyn Memory,
) -> Result<WarningCases, ProjectError> {
    // Why: A warning may name a rowless case, or a result with no recorded case outcome.
    let quantities = reader.case_quantities().map_err(ProjectError::Refused)?;
    let outcomes = record
        .cases
        .iter()
        .map(|c| (c.basis.as_str(), c.id.as_str()));
    let definitions = model.records().records.iter().filter_map(|item| {
        let ty = match item.kind.as_str() {
            "case" => "load_case",
            "combination" => "combination",
            "envelope" => "envelope",
            _ => return None,
        };
        Some((ty, item.id.as_str()))
    });
    let readings = quantities
        .iter()
        .filter_map(|q| q.basis.as_ref())
        .map(|b| (b.ref_type.as_str(), b.ref_id.as_str()));
    let other = definitions.chain(readings);
    let all = outcomes.clone().chain(other.clone());
    let bytes = all
        .clone()
        .try_fold(0u64, |n, (ty, id)| {
            n.checked_add(ty.len() as u64)?.checked_add(id.len() as u64)
        })
        .ok_or_else(crate::buffer::too_large)?;
    let text = memory
        .reserve("PDF warning keys", bytes)
        .map_err(|reason| ProjectError::Memory {
            what: "PDF warning keys".into(),
            bytes,
            reason,
        })?;
    let mut keys = Buffer::allocate(Some(memory), "PDF warning index", all.count())?;
    let order = |a: &Basis, b: &Basis| {
        a.ref_type
            .cmp(&b.ref_type)
            .then_with(|| a.ref_id.cmp(&b.ref_id))
    };
    keys.data
        .extend(outcomes.map(|(ty, id)| Basis::new(ty, id)));
    keys.data.sort_unstable_by(order);
    if keys.data.windows(2).any(|pair| pair[0] == pair[1]) {
        return Err(ProjectError::Refused(
            "The recorded solve has duplicate case outcomes.".into(),
        ));
    }
    keys.data.extend(other.map(|(ty, id)| Basis::new(ty, id)));
    keys.data.sort_unstable_by(order);
    keys.data.dedup();
    Ok(WarningCases { keys, _text: text })
}

fn add_not_solved(
    report: &mut Table,
    record: &SolveHead,
    model: &Model,
    memory: &dyn Memory,
) -> Result<(), ProjectError> {
    // Why: Only keys printed here need checking. Unrelated warning records can be ambiguous.
    let cases = &record.cases;
    let unsolved = cases
        .iter()
        .enumerate()
        .filter_map(|(i, c)| matches!(c.result, CaseEnd::NotSolved { .. }).then_some((i, false)));
    let count = unsolved.clone().count();
    if count == 0 {
        return Ok(());
    }
    let mut seen = Buffer::allocate(Some(memory), "PDF outcome index", count)?;
    seen.data.extend(unsolved);
    // Why: Each typed key has one flag, even if a solved record comes before its Not solved duplicate.
    let key = |i: usize| (&cases[i].basis, &cases[i].id);
    seen.data.sort_unstable_by_key(|&(i, _)| key(i));
    seen.data.dedup_by_key(|(i, _)| key(*i));
    let mut row = 0;
    for case in cases {
        let Ok(position) = seen
            .data
            .binary_search_by_key(&(&case.basis, &case.id), |&(i, _)| key(i))
        else {
            continue;
        };
        let found = &mut seen.data[position].1;
        if *found {
            return Err(ProjectError::Refused(format!(
                "The recorded solve has duplicate outcomes for basis {:?}, ID {:?}, including Not solved.",
                case.basis, case.id
            )));
        }
        *found = true;
        // Why: A case can have readings even when the recorded solve says it did not solve.
        let CaseEnd::NotSolved { reason, places } = &case.result else {
            continue;
        };
        row += 1;
        let name = crate::case_name(model, &case.basis, &case.id);
        let title = [
            Text("Not solved | Basis "),
            Span::fact(&case.basis),
            Text(" | ID "),
            Span::fact(&case.id),
            Text(" | Name "),
            Span::fact(name.unwrap_or_default()),
        ];
        report.result_outcome(row, &title, reason, places)?;
    }
    Ok(())
}

fn add_warnings(
    report: &mut Table,
    reader: &Held,
    record: &SolveHead,
    cases: &[Basis],
    model: &Model,
) -> Result<(), ProjectError> {
    let warnings = reader.warnings(cases).map_err(ProjectError::Refused)?;
    for case in &record.cases {
        let basis = Basis::new(&case.basis, &case.id);
        let given: BTreeSet<_> = warnings.of(&basis).collect();
        let consistent = match &case.result {
            CaseEnd::Solved {} => given.is_empty(),
            CaseEnd::SolvedWithWarning { warnings: codes } => {
                !codes.is_empty() && given == codes.iter().map(String::as_str).collect()
            }
            CaseEnd::NotSolved { .. } => true,
        };
        if !consistent {
            return Err(ProjectError::Refused(format!(
                "The warnings of {:?} {:?} disagree with its recorded outcome.",
                case.basis, case.id
            )));
        }
    }
    report.warnings()?;
    let mut ordinal = 0;
    let mut print = |case: &[Span], code: &str| -> Result<(), ProjectError> {
        if code.trim().is_empty() {
            return Err(ProjectError::Refused(
                "The solve contains an unnamed warning.".into(),
            ));
        }
        ordinal += 1;
        report.warning(ordinal, case, code)?;
        Ok(())
    };
    for case in cases {
        let label = case_label(model, Some(case)).map_err(ProjectError::Refused)?;
        for code in warnings.of(case) {
            print(&label, code)?;
        }
    }
    for code in &warnings.of_no_case {
        print(&[Text("No case named")], code)?;
    }
    if ordinal == 0 {
        report.empty("No warnings recorded.")?;
    }
    Ok(())
}
