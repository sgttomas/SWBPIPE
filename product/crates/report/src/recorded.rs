//! Bind a report to the immutable solve record before asking for rows or messages.
use crate::buffer::Buffer;
use crate::table::Span;
use crate::table::Span::Text;
use crate::{BATCH, PreparedPdf, Table, Units, add_results, case_label};
use std::{collections::BTreeSet, sync::Arc};
use swbpipe_model_records::model::Model;
use swbpipe_project_store::{CaseEnd, Memory, Need, Project, ProjectError, SolveHead};
use swbpipe_results::reader::{Basis, Held, Identity, Kinds};

/// The tables to print from a recorded solve.
#[derive(Clone, Copy)]
pub enum RecordedParts<'a> {
    /// Append the outcomes of this recorded run to the selected earlier parts.
    RuleOutcomes {
        run: &'a str,
        input: bool,
        cases: bool,
        results: Option<Units>,
        warnings: bool,
    },
    /// List the original inputs before any other selected sections.
    Input {
        cases: bool,
        results: Option<Units>,
        warnings: bool,
    },
    /// Entered definitions can be read even when the solve published no result rows.
    CasesAndCombinations {
        results: Option<Units>,
        warnings: bool,
    },
    Results(Units),
    Warnings,
    ResultsAndWarnings(Units),
}

/// Read the selected solve from this project, even if another model is open.
/// The caller supplies the selection and the product's result declarations.
/// Results use the same bounded grouping and publication ordinals as
/// [crate::results_pdf]. Names come from the solved model, when present.
/// Results also show explicit "Not solved" outcomes from the same record,
/// including their reasons and affected references. Each such key must be unique.
/// The PDF identifies the application version that wrote it. The recorded
/// solve's build identifies the solver that originally produced its rows.
/// Rule outcomes require the exact project run name. No pack is evaluated. The
/// report prints impossible readings first and retains zero-based evaluation
/// and result indices. A rejected selection returns no PDF.
/// No file is opened or saved by the report writer.
/// The caller takes ownership of the returned vector without a memory grant.
/// Use [prepare_recorded_pdf] to keep the output charged while it is held.
pub fn recorded_pdf(
    project: &Project,
    selected: &Identity,
    kinds: Arc<Kinds>,
    parts: RecordedParts<'_>,
    memory: &dyn Memory,
) -> Result<Vec<u8>, ProjectError> {
    prepare_recorded_pdf(project, selected, kinds, parts, memory)?.into_vec(Some(memory))
}

/// Prepare the same report as [recorded_pdf] for a caller retaining the output.
/// Store grants cover the solve, model, result batches, run and run pages
/// while they are read. The encoder reserves its buffers before allocation
/// and the returned PDF keeps its output grants. Formatting, grouping
/// warnings and projecting evaluations still need separate working space.
pub fn prepare_recorded_pdf(
    project: &Project,
    selected: &Identity,
    kinds: Arc<Kinds>,
    parts: RecordedParts<'_>,
    memory: &dyn Memory,
) -> Result<PreparedPdf, ProjectError> {
    let (mut report, run) = project.with_solve_head(&selected.solve, memory, |record| {
        // Why: The stored reader takes its revision from its caller. It cannot check a requested revision for us.
        if record.state != selected.state || record.revision != selected.revision {
            return Err(ProjectError::Refused(
                "The selected model state or revision does not match the recorded solve.".into(),
            ));
        }
        project.with_model(&record.state, memory, |model| {
            solve_sections(project, selected, kinds, parts, memory, record, model)
        })?
    })??;
    // Why: Only the encoded pages and the caller's run name are needed for the rule section.
    if let Some(name) = run {
        crate::rule_outcomes::append(&mut report, project, selected, name, memory)?;
    }
    report.finish()
}

fn solve_sections<'m, 'r>(
    project: &Project,
    selected: &Identity,
    kinds: Arc<Kinds>,
    parts: RecordedParts<'r>,
    memory: &'m dyn Memory,
    record: &SolveHead,
    model: &Model,
) -> Result<(Table<'m>, Option<&'r str>), ProjectError> {
    if model.state_id() != record.state {
        return Err(ProjectError::Refused(
            "The original model does not match the solve's recorded state.".into(),
        ));
    }
    let mut report = Table::new(selected, Some(memory))?;
    let (input, cases, results, warnings, run) = match parts {
        RecordedParts::RuleOutcomes {
            run,
            input,
            cases,
            results,
            warnings,
        } => (input, cases, results, warnings, Some(run)),
        RecordedParts::Input {
            cases,
            results,
            warnings,
        } => (true, cases, results, warnings, None),
        RecordedParts::CasesAndCombinations { results, warnings } => {
            (false, true, results, warnings, None)
        }
        RecordedParts::Results(units) => (false, false, Some(units), false, None),
        RecordedParts::Warnings => (false, false, None, true, None),
        RecordedParts::ResultsAndWarnings(units) => (false, false, Some(units), true, None),
    };
    if input {
        crate::model_input::listing(&mut report, model)?;
    }
    if cases {
        crate::model_input::cases_and_combinations(&mut report, model, memory)?;
    }
    if let Some(units) = results {
        project.table(&record.solve)?.read(
            kinds.clone(),
            record.revision,
            Need::Rows(2 * BATCH),
            memory,
            |reader| {
                Ok(add_results(
                    &mut report,
                    selected,
                    reader,
                    units,
                    Some(model),
                ))
            },
        )??;
        add_not_solved(&mut report, record, model, memory)?;
    }
    if warnings {
        let table = project.table(&record.solve)?;
        // Why: Some records have no case outcomes. A warning may name a case with no rows or only a result ID.
        let mut keys = BTreeSet::new();
        for case in &record.cases {
            if !keys.insert((case.basis.clone(), case.id.clone())) {
                return Err(ProjectError::Refused(
                    "The recorded solve has duplicate case outcomes.".into(),
                ));
            }
        }
        for item in &model.records().records {
            let ty = match item.kind.as_str() {
                "case" => "load_case",
                "combination" => "combination",
                "envelope" => "envelope",
                _ => continue,
            };
            keys.insert((ty.to_owned(), item.id.clone()));
        }
        table.read(
            kinds.clone(),
            record.revision,
            Need::Quantities,
            memory,
            |reader| {
                for quantity in reader.quantities()? {
                    if let Some(case) = quantity.basis {
                        keys.insert((case.ref_type, case.ref_id));
                    }
                }
                Ok(())
            },
        )?;
        let cases: Vec<_> = keys
            .into_iter()
            .map(|(ty, id)| Basis::new(ty, id))
            .collect();
        table.read(kinds, record.revision, Need::Messages, memory, |reader| {
            if reader.identity() != selected {
                return Err("The warning messages do not belong to the selected solve.".into());
            }
            Ok(add_warnings(&mut report, reader, record, &cases, model))
        })??;
    }
    Ok((report, run))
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
                "The warnings of {} disagree with its recorded outcome.",
                case_label(Some(model), Some(&basis)).map_err(ProjectError::Refused)?
            )));
        }
    }
    report.warnings()?;
    let mut ordinal = 0;
    let mut print = |case: &str, key: &str, code: &str| -> Result<(), ProjectError> {
        if code.trim().is_empty() {
            return Err(ProjectError::Refused(
                "The solve contains an unnamed warning.".into(),
            ));
        }
        ordinal += 1;
        report.warning(ordinal, case, key, code)?;
        Ok(())
    };
    for case in cases {
        let label = case_label(Some(model), Some(case)).map_err(ProjectError::Refused)?;
        let key = case_label(None, Some(case)).map_err(ProjectError::Refused)?;
        for code in warnings.of(case) {
            print(&label, &key, code)?;
        }
    }
    for code in &warnings.of_no_case {
        print("No case named", "No case named", code)?;
    }
    if ordinal == 0 {
        report.empty("No warnings recorded.")?;
    }
    Ok(())
}
