//! A hanger's axis and the record that carries it (DEL-04-03 REQ-014, DEL-04-11
//! REQ-014). A hanger's axis is its stiffness DOF (a variable spring hanger) or
//! its single translational restraint (a constant-effort hanger), and its load
//! acts along the positive axis of that DOF. A `direction` is not an input of a
//! hanger: a record that carries a hanger member and a direction is refused by
//! name before any solve (`SUPPORT_DIRECTION_RECORD_UNSUPPORTED`), whatever the
//! direction's sign or axis and whatever the record's family, with the one
//! message that says what to enter instead. The refusal names the record and
//! publishes no result row. A hanger-family record with no hanger member keeps
//! the family's own refusal.
//!
//! Model P-A of the frozen preload reference (`validation/references/hanger_sizing/
//! preload.json`), with SH-3 authored in each form, on both routes and both
//! modes; the control without a direction compares with the reference's own
//! expected values. Invented data.

use open_pipe_stress_product_physics::{run_linear_static_preview_value_with_mode, PreviewSolverMode, MODEL_SCHEMA_VERSION};
use serde_json::{json, Value};

#[path = "common/spring_preload_model.rs"]
mod model;
use model::*;

const MODES: [PreviewSolverMode; 2] = [PreviewSolverMode::SparseInteractive, PreviewSolverMode::DenseScrutiny];
const DIRECTION_REFUSED: &str = "SUPPORT_DIRECTION_RECORD_UNSUPPORTED";
const HANGER_REASON: &str = "is not an input of a hanger: a hanger acts along the positive axis of its stiffness DOF (or of its single translational restraint); remove the direction and enter that axis (UX, UY or UZ) as the hanger's stiffness DOF or restraint.";
const FAMILY_REASON: &str = "is admitted only on an explicit line_stop, spring or snubber family.";
const DIRECTIONS: [[f64; 3]; 5] = [[0.0, 0.0, 1.0], [0.0, 0.0, -1.0], [1.0, 0.0, 0.0], [-1.0, 0.0, 0.0], [1.0, 0.0, 1.0]];

fn solve(document: &Value, mode: PreviewSolverMode) -> Value {
    serde_json::to_value(run_linear_static_preview_value_with_mode(document.clone(), mode).expect("the entry accepts the document")).unwrap()
}

/// A reference case's document with SH-3 rewritten by `edit`.
fn with_sh3(route: Route, edit: impl Fn(&mut Value)) -> Value {
    let mut document = document("PA-WT", route, MODEL_SCHEMA_VERSION);
    assert_eq!(document["model"]["supports"][4]["id"], "SH-3", "SH-3 is supports[4]");
    edit(&mut document["model"]["supports"][4]);
    document
}

/// SH-3 as a constant-effort hanger of the given family, holding the reference's cold load.
fn constant_effort(sh3: &mut Value, family: &str) {
    *sh3 = json!({"id": "SH-3", "node": "N3", "family": family, "restraints": ["UZ"],
        "hanger": {"hanger_type": "constant_effort_support", "constant_load": q(6000.0, "N"),
            "travel_range": q(0.05, "m"), "source_reference": "invented"},
        "provenance": PROV});
}

fn direction(sh3: &mut Value, [x, y, z]: [f64; 3]) {
    sh3["direction"] = json!({"x": x, "y": y, "z": z});
}

/// The document is refused by `code` naming SH-3, with `reason`, and publishes no row.
fn refused(document: &Value, code: &str, reason: &str, what: &str) {
    let message = format!("supports[4].direction of support `SH-3` {reason}");
    for mode in MODES {
        let envelope = solve(document, mode);
        let what = format!("{what} {mode:?}");
        assert_ne!(envelope["status"]["mechanics"], "MECHANICS_SOLVED", "{what}");
        assert_eq!(envelope["results"].as_array().map(Vec::len), Some(0), "{what}");
        let named: Vec<&Value> = envelope["diagnostics"].as_array().unwrap().iter().filter(|d| d["code"] == code).collect();
        assert_eq!(named.len(), 1, "{what}: {:#?}", envelope["diagnostics"]);
        assert_eq!(named[0]["severity"], "blocking", "{what}");
        assert_eq!(named[0]["affected_refs"], json!(["SH-3"]), "{what}");
        assert_eq!(named[0]["message"], message, "{what}");
    }
}

/// A variable spring hanger with any direction, of either sign, along its stiffness DOF
/// or another axis, or skewed: refused by name, on the `spring` and `line_stop` families
/// (on which a direction is otherwise admitted), on its own families, and on a family on
/// which no direction is admitted.
#[test]
fn a_variable_spring_hanger_with_a_direction_is_refused_by_name() {
    for route in ROUTES {
        for family in ["spring", "line_stop"] {
            for d in DIRECTIONS {
                let document = with_sh3(route, |sh3| {
                    sh3["family"] = json!(family);
                    direction(sh3, d);
                });
                refused(&document, DIRECTION_REFUSED, HANGER_REASON, &format!("{family} {d:?} {route:?}"));
            }
        }
        for family in ["variable_spring_hanger", "spring_hanger", "anchor"] {
            let document = with_sh3(route, |sh3| {
                sh3["family"] = json!(family);
                direction(sh3, [0.0, 0.0, -1.0]);
            });
            refused(&document, DIRECTION_REFUSED, HANGER_REASON, &format!("{family} {route:?}"));
        }
    }
}

/// A constant-effort hanger with a direction is refused by the same message on its own
/// family and on the `spring` and `line_stop` families.
#[test]
fn a_constant_effort_hanger_with_a_direction_is_refused_by_name() {
    for route in ROUTES {
        for family in ["constant_effort_support", "spring", "line_stop"] {
            for d in DIRECTIONS {
                let document = with_sh3(route, |sh3| {
                    constant_effort(sh3, family);
                    direction(sh3, d);
                });
                refused(&document, DIRECTION_REFUSED, HANGER_REASON, &format!("constant-effort on {family} {d:?} {route:?}"));
            }
        }
    }
}

/// A hanger-family record with no hanger member keeps the family's refusal of a direction
/// (its missing hanger is refused on its own as SPRING_HANGER_DATA_MISSING).
#[test]
fn a_hanger_family_record_without_a_hanger_keeps_the_family_refusal() {
    for route in ROUTES {
        for family in ["variable_spring_hanger", "constant_effort_support"] {
            let document = with_sh3(route, |sh3| {
                *sh3 = json!({"id": "SH-3", "node": "N3", "family": family, "restraints": ["UZ"], "provenance": PROV});
                direction(sh3, [0.0, 0.0, 1.0]);
            });
            refused(&document, DIRECTION_REFUSED, FAMILY_REASON, &format!("{family} without a hanger {route:?}"));
        }
    }
}

/// The control: SH-3 as the reference authors it, with no direction, solves and agrees
/// with the reference's PA-WT on both routes and modes.
#[test]
fn the_control_without_a_direction_solves_as_the_reference_states() {
    let reference = reference();
    let (_, case) = model_of(&reference, "PA-WT");
    for route in ROUTES {
        for mode in MODES {
            let what = format!("control {route:?} {mode:?}");
            let envelope = solve(&document("PA-WT", route, MODEL_SCHEMA_VERSION), mode);
            assert_eq!(envelope["status"]["mechanics"], "MECHANICS_SOLVED", "{what}: {:#?}", envelope["diagnostics"]);
            compare_block(&envelope, &case["expected"], &what);
        }
    }
}
