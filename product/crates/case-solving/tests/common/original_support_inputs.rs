//! DEL-03-13 VER-013. Replay the damage separately from solving the intact
//! documents. The library's unit tests select the historical dry route.
//! This integration test also reaches the product route without changing
//! a request to declare a pressure contract.
use super::{
    faults, run_linear_static_preview_value_with_mode, support_law_probe as probe,
    PreviewSolverMode, ResultItem,
};
use faults::{Fault, FAULTS};
use open_pipe_stress_result_export::support_law::{Fact, Law};
use serde_json::{json, Value};

// refusal_trials checks these copies against each archived input using the
// archive's own encoding, including its spelling of floating-point values.
fn input(text: &str, case: Option<&str>) -> Value {
    let mut doc: Value = serde_json::from_str(text).unwrap();
    assert_eq!(doc["model"]["schema_version"], "0.8.0");
    assert!(doc["model"].get("pressure_contract").is_none());
    doc["model"]["schema_version"] = json!("0.9.0");
    if let Some(case) = case {
        doc["model"]["load_cases"]
            .as_array_mut()
            .unwrap()
            .retain(|c| c["id"] == case);
    }
    doc
}

fn solve(doc: &Value, mode: PreviewSolverMode) -> Value {
    serde_json::to_value(run_linear_static_preview_value_with_mode(doc.clone(), mode).unwrap())
        .unwrap()
}

fn intact(doc: &Value, mode: PreviewSolverMode) -> Vec<probe::GateCall> {
    let (reply, calls) = probe::recorded(|| solve(doc, mode));
    assert_eq!(reply["status"]["mechanics"], "MECHANICS_SOLVED");
    assert!(!reply["results"].as_array().unwrap().is_empty());
    if !cfg!(swbpipe_replay) {
        assert_eq!(
            reply["producer"]["semantic_contract_id"],
            "openpipestress.result_semantics/0.3.0/pressure-3"
        );
    }
    assert_eq!(
        calls.len(),
        doc["model"]["load_cases"].as_array().unwrap().len()
    );
    assert!(calls
        .iter()
        .all(|c| !c.held && c.facts.is_empty() && c.laws.is_empty()));
    calls
}

fn refused(
    doc: &Value,
    mode: PreviewSolverMode,
    alter: impl Fn(&mut Vec<ResultItem>, &mut Vec<f64>) + 'static,
) -> Vec<probe::GateCall> {
    let (reply, calls) = probe::with_alteration(
        move |_, held, rows, reactions| {
            assert!(!held);
            alter(rows, reactions);
        },
        || solve(doc, mode),
    );
    assert_eq!(reply["status"]["mechanics"], "MODEL_INCOMPLETE");
    assert!(reply["results"].as_array().unwrap().is_empty());
    let blocking: Vec<_> = reply["diagnostics"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|d| d["severity"] == "blocking")
        .map(|d| d["code"].as_str().unwrap())
        .collect();
    assert_eq!(blocking, ["NONLINEAR_SUPPORT_LAW_UNMET"]);
    assert!(!calls.is_empty());
    calls
}

fn check_table(doc: &Value, support: &str, friction: bool) -> usize {
    use Fact::*;
    let mode = PreviewSolverMode::DenseScrutiny;
    let calls = intact(doc, mode);
    let [call] = calls.as_slice() else {
        panic!("expected one case")
    };
    // Why: The archived set must still be exercised if the gate stops
    // reading a fact. Take only its location from the live gate.
    let mut facts = vec![
        State,
        Displacement,
        NodalDisplacement,
        Ground,
        Relative,
        Force,
        Component,
        RowBound,
        Total,
        FreeRowReport,
    ];
    if friction {
        facts.extend([Normal, Coefficient, SourceComponent]);
    }
    let mut count = 0;
    for fact in facts {
        let mut matches = call
            .sources
            .iter()
            .filter(|(id, f, ..)| id == support && *f == fact);
        let (_, _, _, source, _) = matches
            .next()
            .unwrap_or_else(|| panic!("missing {support} {fact:?}"));
        assert!(matches.next().is_none(), "duplicate {support} {fact:?}");
        let law = match fact {
            NodalDisplacement | Relative => Some(Law::DisplacementRowsDisagree),
            Component => Some(Law::ForceRowsDisagree),
            Normal => Some(Law::NormalNotSourceForce),
            _ => None,
        };
        if let Some(law) = law {
            let src = source.clone();
            let blocked = refused(doc, mode, move |rows, _| faults::disagree(&src, rows));
            assert!(
                blocked
                    .iter()
                    .any(|c| c.case == call.case && c.laws.contains(&law)),
                "{support} {fact:?}"
            );
            count += 1;
        }
        for fault in FAULTS {
            // Ground and row bound are optional. Only rows can be duplicated,
            // and the bound is absent in both captures.
            if (fault == Fault::Absent && matches!(fact, Ground | RowBound))
                || (fault == Fault::Twice && matches!(fact, RowBound | Total))
            {
                continue;
            }
            let src = source.clone();
            let blocked = refused(doc, mode, move |rows, reactions| {
                assert!(faults::apply(&src, fault, rows, reactions));
            });
            assert!(
                blocked
                    .iter()
                    .any(|c| c.case == call.case && c.facts.contains(&fact)),
                "{support} {fact:?} {fault:?}"
            );
            count += 1;
        }
    }
    count
}

#[test]
fn b1_moved_lift_off_blocks_49_faults() {
    let doc = input(
        include_str!(
            "../../../../reference/validation/references/w16_nonlinear_motion/requests/b1.json"
        ),
        Some("load:ACTIVE"),
    );
    assert_eq!(check_table(&doc, "support:LIFT", false), 49);
}

#[test]
fn b3_moved_shoe_blocks_65_faults() {
    let doc = input(
        include_str!(
            "../../../../reference/validation/references/w16_nonlinear_motion/requests/b3.json"
        ),
        Some("load:STICK"),
    );
    assert_eq!(check_table(&doc, "support:NL-F", true), 65);
}

#[test]
fn c7_blocks_an_extra_newton_of_normal_force_in_both_modes() {
    let doc = input(
        include_str!(
            "../../../../reference/validation/references/w16_nonlinear_motion/requests/c7.json"
        ),
        None,
    );
    for mode in [
        PreviewSolverMode::DenseScrutiny,
        PreviewSolverMode::SparseInteractive,
    ] {
        intact(&doc, mode);
        let blocked = refused(&doc, mode, |rows, _| {
            let mut normals = rows
                .iter_mut()
                .filter(|r| r.kind == "nonlinear_support_friction_normal_reaction_derived");
            normals.next().unwrap().value += 1.0;
            assert!(normals.next().is_none());
        });
        assert_eq!(blocked[0].case, "load:SLIDE-N");
        assert!(blocked
            .iter()
            .all(|c| c.laws.contains(&Law::NormalNotSourceForce)));
    }
}
