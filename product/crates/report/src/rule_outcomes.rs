//! Project a recorded IF-15 evaluation into IF-12's display cells without running a pack.
use crate::rule_sources::required;
use crate::table::Span::{Index, Quoted, Text};
use crate::{BATCH, Table, model_input::quoted, rule_sources};
use std::collections::{BTreeMap, BTreeSet};
use swbpipe_project_store::{self as store, Memory, Project, ProjectError, Run};
use swbpipe_results::reader::{Identity, Row};
use swbpipe_rules::{
    expression_evaluator::NoRatio,
    rule_check_runner::{self as rules, Kind, Ratio, Standing},
    rule_pack_document::BasisRef,
};

fn refused(why: &str) -> ProjectError {
    ProjectError::Refused(why.into())
}

pub(super) fn append(
    report: &mut Table,
    project: &Project,
    selected: &Identity,
    name: &str,
    memory: &dyn Memory,
) -> Result<(), ProjectError> {
    project.with_run(name, memory, |head| {
        if head.name != name || head.solve != selected.solve || head.state != selected.state {
            return Err(refused(
                "The rule run does not belong to the selected solve and model.",
            ));
        }
        let run = &head.run;
        let relations = validate(run)?;
        report.rules()?;
        rule_sources::print(report, &head)?;
        // Why: Two bounded scans can put impossible readings first without keeping an index of every evaluation.
        for wrong_first in [true, false] {
            if wrong_first && head.no_outcome == 0 {
                continue;
            }
            for first in (0..head.count()).step_by(BATCH) {
                let count = (head.count() - first).min(BATCH as u64);
                project.with_run_page(name, first, count, memory, |page| {
                    // Why: Even on a print error the view must drop moved fields before the page grant ends.
                    let mut view = rules::PackEvaluation {
                        rule_pack_id: run.pack_id.clone(),
                        rule_pack: run.pack.clone(),
                        solve: head.solve.clone(),
                        model_state: head.state.clone(),
                        warnings_of_no_case: Default::default(),
                        rules_without_a_case: vec![],
                        rules: Vec::with_capacity(1),
                        evaluations: Vec::with_capacity(1),
                    };
                    if page.evaluations.len() != count as usize {
                        return Err(refused("The recorded run has an incomplete page."));
                    }
                    for (offset, item) in page.evaluations.into_iter().enumerate() {
                        if wrong_first && item.result.is_ok() {
                            continue;
                        }
                        let rule = &run.rules[item.rule];
                        let relation = relations[item.rule];
                        let evaluation = project_row(run, item, &page.rows)?;
                        if (evaluation.kind() == Kind::LooksWrong) != wrong_first {
                            continue;
                        }
                        let ordinal = usize::try_from(first + offset as u64)
                            .map_err(|_| refused("The evaluation index is too large."))?;
                        view.rules.push(rules::RuleRead {
                            id: rule.id.clone(),
                            name: rule.name.clone(),
                            relation,
                        });
                        view.evaluations.push(evaluation);
                        print(report, ordinal, &view, memory)?;
                        view.evaluations.clear();
                        view.rules.clear();
                    }
                    Ok(())
                })??;
            }
        }
        Ok(())
    })?
}

fn validate(run: &Run) -> Result<Vec<Option<&'static str>>, ProjectError> {
    for code in &run.warnings_of_no_case {
        required(code, "warning code")?;
    }
    for case in &run.cases {
        if !matches!(case.basis.as_str(), "load_case" | "combination") {
            return Err(refused("Unknown recorded rule case basis."));
        }
        required(&case.id, "case identifier")?;
        for warning in &case.warnings {
            required(&warning.code, "warning code")?;
        }
    }
    // Why: A rule with no matching case still belongs to the run and has no evaluation to check later.
    let mut ids = BTreeSet::new();
    run.rules
        .iter()
        .map(|rule| {
            required(&rule.id, "rule identifier")?;
            if !ids.insert(&rule.id) {
                return Err(refused("The recorded run repeats a rule identifier."));
            }
            rule.relation.as_deref().map(relation).transpose()
        })
        .collect()
}

fn relation(key: &str) -> Result<&'static str, ProjectError> {
    let mut matches = rules::RELATIONS
        .into_iter()
        .filter(|(name, _)| *name == key);
    match (matches.next(), matches.next()) {
        (Some((name, _)), None) => Ok(name),
        _ => Err(refused(
            "The recorded rule relation is unknown or ambiguous.",
        )),
    }
}

fn recorded_outcome(
    outcome: store::Outcome,
    rule: &store::RunRule,
) -> Result<rules::Outcome, ProjectError> {
    let ratio = match outcome.ratio {
        Ok(number) if number.is_finite() && number >= 0.0 => Ratio::Formed(number),
        Ok(_) => return Err(refused("Invalid recorded rule ratio.")),
        Err(code) => Ratio::Missing(
            NoRatio::from_code(&code)
                .ok_or_else(|| refused("Unknown recorded reason for no ratio."))?,
        ),
    };
    // Why: A conversion may overflow and displayed values can tie. Only the recorded evaluator decides the outcome.
    let condition = ratio == Ratio::Missing(NoRatio::Condition);
    match (&outcome.value, &outcome.limit) {
        (None, None) if condition && outcome.value_in_limit_unit.is_none() => {}
        (Some(value), Some(limit))
            if !condition
                && rule.relation.is_some()
                && (value.unit != limit.unit || outcome.value_in_limit_unit.is_none()) =>
        {
            required(&value.unit, "rule value unit")?;
            required(&limit.unit, "rule limit unit")?;
        }
        _ => return Err(refused("Incomplete recorded rule comparison.")),
    }
    Ok(rules::Outcome {
        standing: if outcome.exceeds {
            Standing::Exceeding
        } else {
            Standing::Within
        },
        value: outcome.value,
        limit: outcome.limit,
        value_in_limit_unit: outcome.value_in_limit_unit,
        ratio,
    })
}

fn project_row(
    run: &Run,
    item: store::Evaluation,
    rows: &BTreeMap<u64, Row>,
) -> Result<rules::Evaluation, ProjectError> {
    // Why: IF-15 checks rule and case indices against this run before giving out a page.
    let rule = &run.rules[item.rule];
    let case = item.case.map(|index| &run.cases[index]);
    let result = match item.result {
        Ok(outcome) => Ok(recorded_outcome(outcome, rule)?),
        Err(reasons) => Err(reasons
            .into_iter()
            .map(
                |store::Reason {
                     code,
                     subject,
                     message,
                 }| rules::Reason {
                    code,
                    subject,
                    message,
                },
            )
            .collect()),
    };
    let mut readings = Vec::with_capacity(item.readings.len());
    for input in item.readings {
        let row = rows
            .get(&input.ordinal)
            .ok_or_else(|| refused("Missing recorded result row."))?;
        readings.push(rules::Reading {
            input_id: input.input_id,
            row_id: row.id.clone(),
            ordinal: usize::try_from(input.ordinal)
                .map_err(|_| refused("The result index is too large."))?,
            read: rules::Amount {
                value: row
                    .value
                    .ok_or_else(|| refused("The recorded reading has no value."))?,
                unit: row.unit.clone(),
            },
        });
    }
    Ok(rules::Evaluation {
        rule_id: rule.id.clone(),
        rule: rule.name.clone(),
        basis: case.map(|c| BasisRef::new(&c.basis, &c.id)),
        case: case.map(|c| c.name.clone()),
        places: item
            .places
            .into_iter()
            .map(|p| rules::Place {
                entity_ref: p.entity,
                location: p.location,
            })
            .collect(),
        warnings: case
            .into_iter()
            .flat_map(|c| &c.warnings)
            .cloned()
            .map(|store::RunWarning { case, code }| rules::CaseWarning { case, code })
            .collect(),
        result,
        readings,
        entered: item
            .entered
            .into_iter()
            .map(|v| rules::Entered {
                input_id: v.input_id,
                read: v.read,
            })
            .collect(),
        inputs_converted: item.inputs_converted,
    })
}

// Why: IF-12 joins every input on the evaluation, including the full decimal for a subnormal.
fn input_bytes(e: &rules::Evaluation) -> Result<u64, ProjectError> {
    let too_large = crate::buffer::too_large;
    let n = e
        .readings
        .len()
        .checked_add(e.entered.len())
        .ok_or_else(too_large)?;
    if n == 0 {
        return Ok(0);
    }
    let read = e.readings.iter().map(|r| (&r.input_id, &r.read));
    let entered = e.entered.iter().map(|r| (&r.input_id, &r.read));
    // Why: The join holds a temporary vector of strings, even for a single input.
    let mut bytes = n
        .max(4)
        .checked_mul(size_of::<String>())
        .ok_or_else(too_large)?;
    for (id, amount) in read.chain(entered) {
        let scalar = crate::table::Scalar::number(amount.value);
        // Why: IF-12 adds a colon and two spaces to each input, then separates inputs with a semicolon and space.
        let length = id
            .len()
            .checked_add(amount.unit.len())
            .and_then(|k| k.checked_add(scalar.as_str().len() + 3))
            .ok_or_else(too_large)?;
        // Why: The formatted string can double while the joined destination and its separators are live.
        bytes = length
            .max(8)
            .checked_mul(3)
            .and_then(|k| k.checked_add(2))
            .and_then(|k| bytes.checked_add(k))
            .ok_or_else(too_large)?;
    }
    u64::try_from(bytes).map_err(|_| too_large())
}

fn print(
    report: &mut Table,
    index: usize,
    view: &rules::PackEvaluation,
    memory: &dyn Memory,
) -> Result<(), ProjectError> {
    let e = &view.evaluations[0];
    let bytes = input_bytes(e)?;
    let what = "PDF rule inputs";
    let mut grant = (bytes > 0)
        .then(|| memory.reserve(what, bytes))
        .transpose()
        .map_err(|reason| ProjectError::Memory {
            what: what.into(),
            bytes,
            reason,
        })?;
    let [
        outcome,
        ratio,
        rule,
        case,
        place,
        value,
        unit,
        relation,
        limit,
        limit_unit,
        conversion,
        reason,
        warnings,
        inputs,
    ] = view.original_cells(0);
    let title = [
        Text("Evaluation "),
        Index(index),
        Text(" | Pack "),
        Quoted(&view.rule_pack),
        Text(" | Rule "),
        Quoted(&rule),
        Text(" | ID "),
        Quoted(&e.rule_id),
    ];
    let mut details = vec![format!("Outcome {outcome} | Ratio {ratio}")];
    if let Some(basis) = &e.basis {
        details.push(format!(
            "Case {} | {} {}",
            quoted(&case),
            basis.ref_type,
            quoted(&basis.ref_id)
        ));
    }
    if !place.is_empty() {
        details.push(format!("Place {place}"));
    }
    if let Ok(answer) = &e.result
        && let (Some(v), Some(l)) = (&answer.value, &answer.limit)
    {
        details.push(format!(
            "Value {value} {unit} | Must be {relation} | Limit {limit} {limit_unit}"
        ));
        // Why: Different recorded numbers may round to the same displayed number.
        let mut original = format!(
            "Recorded value {} {} | Recorded limit {} {}",
            v.value, v.unit, l.value, l.unit
        );
        if let Some(compared) = answer.value_in_limit_unit {
            original.push_str(&format!(" | Compared as {compared} {}", l.unit));
        }
        details.push(original);
    }
    for (label, text) in [
        ("", conversion),
        ("Reason ", reason),
        ("Warnings ", warnings),
    ] {
        if !text.is_empty() {
            details.push(format!("{label}{text}"));
        }
    }
    if let Some(held) = &mut grant {
        let line = format!("Inputs {inputs}");
        drop(inputs);
        held.shrink_to(line.capacity() as u64);
        details.push(line);
    }
    let sources = e.readings.iter().map(|input| {
        format!(
            "Result {} | ID {} | Input {} | {} {}",
            input.ordinal,
            quoted(&input.row_id),
            quoted(&input.input_id),
            input.read.value,
            input.read.unit
        )
    });
    report.indexed(
        "Evaluation",
        index,
        &title,
        details.into_iter().chain(sources),
    )
}
