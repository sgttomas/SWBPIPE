//! Bind a report to the immutable solve record before asking for rows or messages.
use crate::{BATCH, Table, Units, add_results, case_label};
use std::{collections::BTreeSet, sync::Arc};
use swbpipe_project_store::{CaseEnd, Memory, Need, Project, ProjectError, SolveHead};
use swbpipe_results::reader::{Basis, Held, Identity, Kinds};

/// The tables to print from a recorded solve.
#[derive(Clone, Copy)]
pub enum RecordedParts {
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
/// The PDF identifies the application version that wrote it. The recorded
/// solve's build identifies the solver that originally produced its rows.
/// No file is opened or saved by the report writer.
pub fn recorded_pdf(
    project: &Project,
    selected: &Identity,
    kinds: Arc<Kinds>,
    parts: RecordedParts,
    memory: &dyn Memory,
) -> Result<Vec<u8>, ProjectError> {
    let record = project
        .history(memory)?
        .into_iter()
        .flat_map(|state| state.solves)
        .find(|s| s.solve == selected.solve)
        .ok_or_else(|| {
            ProjectError::Refused("The selected solve is absent from this project.".into())
        })?;
    // Why: The stored reader takes its revision from its caller. It cannot check a requested revision for us.
    if record.state != selected.state || record.revision != selected.revision {
        return Err(ProjectError::Refused(
            "The selected model state or revision does not match the recorded solve.".into(),
        ));
    }
    let model = project.model(&record.state, memory)?;
    if model.state_id() != record.state {
        return Err(ProjectError::Refused(
            "The original model does not match the solve's recorded state.".into(),
        ));
    }
    let mut report = Table::new(selected).map_err(ProjectError::Refused)?;
    let (cases, results, warnings) = match parts {
        RecordedParts::Input {
            cases,
            results,
            warnings,
        } => {
            crate::model_input::listing(&mut report, &model);
            (cases, results, warnings)
        }
        RecordedParts::CasesAndCombinations { results, warnings } => (true, results, warnings),
        RecordedParts::Results(units) => (false, Some(units), false),
        RecordedParts::Warnings => (false, None, true),
        RecordedParts::ResultsAndWarnings(units) => (false, Some(units), true),
    };
    if cases {
        crate::model_input::cases_and_combinations(&mut report, &model);
    }
    if results.is_none() && !warnings {
        return report.finish().map_err(ProjectError::Refused);
    }
    let table = project.table(&record.solve)?;
    if let Some(units) = results {
        table.read(
            kinds.clone(),
            record.revision,
            Need::Rows(2 * BATCH),
            memory,
            |reader| add_results(&mut report, selected, reader, units, Some(&model)),
        )?;
    }
    if warnings {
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
            add_warnings(&mut report, reader, &record, &cases, &model)
        })?;
    }
    report.finish().map_err(ProjectError::Refused)
}

fn add_warnings(
    report: &mut Table,
    reader: &Held,
    record: &SolveHead,
    cases: &[Basis],
    model: &swbpipe_model_records::model::Model,
) -> Result<(), String> {
    let warnings = reader.warnings(cases)?;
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
            return Err(format!(
                "The warnings of {} disagree with its recorded outcome.",
                case_label(Some(model), Some(&basis))?
            ));
        }
    }
    report.warnings();
    let mut ordinal = 0;
    let mut print = |case: &str, key: &str, code: &str| -> Result<(), String> {
        if code.trim().is_empty() {
            return Err("The solve contains an unnamed warning.".into());
        }
        ordinal += 1;
        report.warning(ordinal, case, key, code);
        Ok(())
    };
    for case in cases {
        let label = case_label(Some(model), Some(case))?;
        let key = case_label(None, Some(case))?;
        for code in warnings.of(case) {
            print(&label, &key, code)?;
        }
    }
    for code in &warnings.of_no_case {
        print("No case named", "No case named", code)?;
    }
    if ordinal == 0 {
        report.empty("No warnings recorded.");
    }
    Ok(())
}
