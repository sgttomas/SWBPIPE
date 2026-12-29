//! An invented run of a rule pack on the invented solves.
use super::exchange::{draft, saved};
use swbpipe_model_records::model::Quantity;
use swbpipe_project_store::{
    Entered, Evaluation, LibraryInput, LibraryOrigin, Outcome, Place, Reason, RowRead, Run,
    RunCase, RunRule, RunWarning, Source,
};

pub fn amount(value: f64, unit: &str) -> Quantity {
    Quantity {
        value,
        unit: unit.into(),
    }
}

/// Deliberately equal hanger loads with identical notes in the same file.
pub fn selected(field: &str) -> LibraryInput {
    let record = "Plover / Δ\nB";
    LibraryInput {
        input_id: "my Δ:load\\u0000".into(),
        value: amount(875., "N"),
        source: Source::Saved {
            name: record.into(),
            file: " birds\t.lib ".into(),
            version: " v1\n ".into(),
            content_sha256: "ab".repeat(32),
        },
        origin: Some(LibraryOrigin {
            record: record.into(),
            field: field.into(),
            note: "  chosen Δ\0note\n\\u0000  ".into(),
            dof: None,
        }),
    }
}

pub fn run() -> Run {
    let rule = |id: &str, relation: Option<&str>| RunRule {
        id: id.into(),
        name: format!("Rule {id} Δ"),
        relation: relation.map(str::to_owned),
    };
    let case = |basis: &str, id: &str, codes: &[&str]| RunCase {
        basis: basis.into(),
        id: id.into(),
        name: format!("{id} ({basis})"),
        warnings: codes
            .iter()
            .map(|code| {
                let (case, code) = (id.into(), (*code).into());
                RunWarning { case, code }
            })
            .collect(),
    };
    Run {
        source: saved("1"),
        pack_id: "plant".into(),
        pack: "Plant rules".into(),
        language_version: "2".into(),
        swbpipe_version: "0.0.0".into(),
        library: vec![LibraryInput {
            origin: None,
            input_id: "allowable".into(),
            value: amount(-0.0, "MPa"),
            source: draft("2", Some("plant.materials")),
        }],
        rules: vec![rule("one", Some("at_most")), rule("two", None)],
        cases: vec![
            case("load_case", "SUS:1", &[]),
            case("combination", "SUS:1", &["HIGH_DISPLACEMENT_REVIEW"]),
        ],
        warnings_of_no_case: vec!["MODEL_REVIEW".into()],
        rules_without_a_case: vec!["Rule three".into()],
    }
}

pub fn reason(code: &str, message: &str) -> Reason {
    let code = code.into();
    Reason {
        code,
        subject: "limit".into(),
        message: message.into(),
    }
}

fn entered(input: &str, value: f64) -> Entered {
    Entered {
        input_id: input.into(),
        read: amount(value, "mm"),
    }
}

fn read(input: &str, ordinal: u64) -> RowRead {
    RowRead {
        input_id: input.into(),
        ordinal,
    }
}

fn place(entity: &str, location: Option<&str>) -> Place {
    Place {
        entity: entity.into(),
        location: location.map(str::to_owned),
    }
}

/// Every form an evaluation can take, with awkward numbers.
pub fn evaluations() -> Vec<Evaluation> {
    let outcome = |exceeds, ratio| Outcome {
        exceeds,
        value: Some(amount(90.0, "MPa")),
        limit: Some(amount(13.0, "ksi")),
        value_in_limit_unit: Some(13.053396),
        ratio,
    };
    vec![
        Evaluation {
            rule: 0,
            case: Some(0),
            places: vec![place("pipe:a", Some("end_i"))],
            result: Ok(outcome(true, Ok(1.0 + f64::EPSILON))),
            readings: vec![read("stress", 3), read("force", 1), read("stress", 3)],
            entered: vec![entered("wall", 0.0), entered("wall", -0.0)],
            inputs_converted: true,
        },
        Evaluation {
            rule: 0,
            case: Some(1),
            places: vec![place("pipe:a", None), place("", Some(""))],
            result: Ok(Outcome {
                exceeds: false,
                value: Some(amount(-0.0, "")),
                limit: Some(amount(5e-324, "")),
                value_in_limit_unit: None,
                ratio: Err("LIMIT_NOT_POSITIVE".into()),
            }),
            readings: vec![],
            entered: vec![entered("wall", -0.0)],
            inputs_converted: false,
        },
        Evaluation {
            rule: 1,
            case: Some(1),
            places: vec![],
            // Why: A condition has an outcome, and neither a value nor a limit.
            result: Ok(Outcome {
                exceeds: false,
                value: None,
                limit: None,
                value_in_limit_unit: None,
                ratio: Err("CONDITION".into()),
            }),
            readings: vec![read("rotation", 8)],
            entered: vec![],
            inputs_converted: false,
        },
        Evaluation {
            rule: 1,
            case: None,
            places: vec![],
            result: Err(vec![
                reason("LIMIT_MISSING", "The pack holds no number Δ."),
                reason("VALUE_IMPOSSIBLE", "It is negative."),
                reason("LIMIT_MISSING", "The pack holds no number Δ."),
            ]),
            readings: vec![],
            entered: vec![],
            inputs_converted: false,
        },
        Evaluation {
            rule: 1,
            case: Some(0),
            places: vec![place("pipe:b", Some("end_j"))],
            result: Err(vec![reason("LIMIT_MISSING", "The pack holds no number Δ.")]),
            readings: vec![read("stress", 0)],
            entered: vec![entered("wall", 7.5)],
            inputs_converted: false,
        },
    ]
}

/// Runs on one result of 90 whose packs carry the same name and version. Only what is in the pack
/// and where it came from differ, and with them the outcome.
pub fn runs_of_like_named_packs() -> Vec<(Run, Vec<Evaluation>)> {
    [
        (saved("1"), 100.0),
        (draft("2", Some("plant.rules")), 80.0),
        (saved("2"), 80.0),
        (draft("2", Some("other.rules")), 80.0),
        (draft("3", None), 80.0),
    ]
    .into_iter()
    .map(|(source, limit)| {
        let mut all = evaluations();
        all[0].result = Ok(Outcome {
            exceeds: 90.0 > limit,
            value: Some(amount(90.0, "MPa")),
            limit: Some(amount(limit, "MPa")),
            value_in_limit_unit: None,
            ratio: Ok(90.0 / limit),
        });
        (Run { source, ..run() }, all)
    })
    .collect()
}
