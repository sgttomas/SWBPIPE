//! DEL-08-01 REQ-024's connecting-path witnesses: two invented exact-route
//! results that are solved but not checks passed, produced by this producer and
//! committed with the requests that produce them, so the desktop's report
//! builder and the native host can be exercised on real output.
//!
//! - `pressure_3_gap_unresolved`: `validation/references/rt_a3_s6/requests/c1_gap.json`
//!   (a frozen reference input, read and never rewritten): a gap support, so
//!   every load case is quality unresolved with
//!   `NUMERICAL_INTEGRITY_RECOVERY_BASIS_UNQUALIFIED`, and the integrity
//!   message records no support-state confirmation.
//! - `pressure_3_coupled_friction_sensitive`: the RT-A3 S6 reference system's
//!   no-gap overlay (`rt_a3_s6_reference_system.rs`, `overlay_without_gap`) as
//!   it stood when this witness was made, with only its sustained case and no
//!   combinations; committed as its own request so it does not follow later
//!   changes to the reference system. Its friction support RS-FR1 takes its
//!   normal force from RS-FR1V's reaction and slides; the case is sensitive and
//!   carries the producer's confirmed-state line.
//!
//! Replay reproduces the original bytes. A change to the iteration's
//! observations cannot change the reported physical solution or its standing.
use open_pipe_stress_product_physics::{run_linear_static_preview_value_with_mode, PreviewSolverMode};
use serde_json::Value;
use std::path::PathBuf;

#[path = "common/reader_bytes.rs"]
mod reader_bytes;
#[path = "common/gap_warning.rs"]
mod gap_warning;
const DIR: &str = "fixtures/reports/invented/report_standing_witnesses";
const CONFIRMED: &str = "Converged support state: established at 128-bit precision by one formation-checked solve;";
const NOT_ESTABLISHED: &str = "the converged support state is not established at 128-bit precision (";

fn project(path: &str) -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../..").join(path)
}

fn integrity<'a>(envelope: &'a Value, case: &str) -> &'a Value {
    let id = format!("diagnostic:numerical-integrity:{case}");
    let found: Vec<&Value> = envelope["diagnostics"].as_array().unwrap().iter().filter(|d| d["id"] == id.as_str()).collect();
    assert_eq!(found.len(), 1, "{case}: one integrity diagnostic");
    found[0]
}

fn state(envelope: &Value, case: &str, support: &str) -> f64 {
    envelope["results"]
        .as_array()
        .unwrap()
        .iter()
        .find(|r| r["kind"] == "nonlinear_support_active_set_state_code" && r["basis_ref"]["ref_id"] == case && r["entity_ref"] == support)
        .and_then(|r| r["value"].as_f64())
        .unwrap_or_else(|| panic!("{case}: no state row for {support}"))
}

#[test]
fn report_standing_witnesses_are_current_and_keep_their_shapes() {
    let gap_request: Value = serde_json::from_str(include_str!("../../../reference/validation/references/rt_a3_s6/requests/c1_gap.json")).unwrap();
    let friction_request: Value =
        serde_json::from_str(include_str!("../../../../fixtures/reports/invented/report_standing_witnesses/coupled_friction.request.json")).unwrap();
    for (name, request) in [("pressure_3_gap_unresolved", gap_request), ("pressure_3_coupled_friction_sensitive", friction_request)] {
        let envelope = run_linear_static_preview_value_with_mode(request.clone(), PreviewSolverMode::SparseInteractive)
            .unwrap_or_else(|error| panic!("{name}: the producer refused: {error}"));
        let raw = serde_json::to_string(&envelope).unwrap();
        let value: Value = serde_json::from_str(&raw).unwrap();
        assert_eq!(value["status"]["mechanics"], "MECHANICS_SOLVED", "{name}");
        assert_eq!(value["producer"]["semantic_contract_id"], "openpipestress.result_semantics/0.3.0/pressure-3", "{name}: the exact pressure route");
        match name {
            "pressure_3_gap_unresolved" => {
                assert_eq!(value["numerical_quality"]["status"], "unresolved");
                for case in ["load:PRESSURE", "load:VACUUM"] {
                    let d = integrity(&value, case);
                    assert_eq!(d["code"], "NUMERICAL_INTEGRITY_RECOVERY_BASIS_UNQUALIFIED", "{case}");
                    let message = d["message"].as_str().unwrap();
                    assert!(!message.contains(CONFIRMED) && !message.contains(NOT_ESTABLISHED), "{case}: no confirmation sentence is published");
                }
            }
            _ => {
                assert_eq!(value["numerical_quality"]["status"], "sensitive");
                let d = integrity(&value, "load:RS-SUS");
                assert_eq!(d["code"], "NUMERICAL_INTEGRITY_SENSITIVE");
                assert!(d["message"].as_str().unwrap().contains(CONFIRMED), "the confirmed-state line is published");
                assert_eq!(state(&value, "load:RS-SUS", "support:RS-FR1"), 3.0, "RS-FR1 slides");
            }
        }
        let path = project(&format!("{DIR}/{name}-sparse_interactive.raw.json"));
        let committed = std::fs::read_to_string(&path).unwrap();
        if name == "pressure_3_gap_unresolved" {
            let nodes: Vec<&str> = request["model"]["nodes"].as_array().unwrap().iter().map(|n| n["id"].as_str().unwrap()).collect();
            let (expected, count) = if cfg!(swbpipe_replay) { (committed, 2) } else { gap_warning::shortened(&committed, &nodes) };
            assert!(count == 2 && expected == raw, "{name}: witness changed");
        } else if cfg!(swbpipe_replay) {
            assert!(committed == raw, "{name}: witness changed");
        } else {
            let typed = open_pipe_stress_product_physics::run_linear_static_preview_with_mode(
                serde_json::from_value(request).unwrap(), PreviewSolverMode::SparseInteractive,
            );
            assert!(raw == serde_json::to_string(&typed).unwrap(), "{name} entry mismatch");
            compare_friction(&committed, &raw);
        }
    }
}

fn compare_friction(frozen: &str, current: &str) {
    let (prior, before) = checked_iteration(frozen);
    let (now, after) = checked_iteration(current);
    reader_bytes::compare(&prior, &now);
    // Why: The iteration deltas must stay under DEC-046 and within the absolute SI allowances of each other.
    for ((a, b), (limit, allowance)) in before.into_iter().zip(after).zip([
        (50.0, 1e-9), (0.05, 1e-12), (110_000.0, 1e-4), (110_000.0, 1e-4),
    ]) {
        assert!((0.0..=limit).contains(&a) && (0.0..=limit).contains(&b));
        assert!((a - b).abs() <= allowance, "iteration delta {a} vs {b}");
    }
}

fn checked_iteration(raw: &str) -> (String, [f64; 4]) {
    let mut value: Value = serde_json::from_str(raw).unwrap();
    let diagnostics = value["diagnostics"].as_array_mut().unwrap();
    let diagnostic = diagnostics.iter_mut().find(|d| d["id"] == "diagnostic:numerical-integrity:load:RS-SUS").unwrap();
    let message = diagnostic["message"].as_str().unwrap();
    let (prefix, rest) = message.split_once("work_rows: [").unwrap();
    let (work, suffix) = rest.split_once("], observed_governing_work_dof: ").unwrap();
    let mut maxima = [0.0_f64; 3];
    let equations = prefix.split_once("ProductEquilibriumReport { ").unwrap().1;
    let residuals = equations.split("ResidualRow { ").skip(1).collect::<Vec<_>>();
    let rows = work.strip_prefix("WorkRow { ").unwrap().strip_suffix(" }").unwrap()
        .split(" }, WorkRow { ").collect::<Vec<_>>();
    assert_eq!((rows.len(), residuals.len()), (135, 135));
    let mut identities = Vec::new();
    for (row, equation) in rows.into_iter().zip(residuals) {
        let (dof, fields) = equation.strip_prefix("global_dof: ").unwrap().split_once(", residual: ").unwrap();
        let axis = usize::from(dof.parse::<usize>().unwrap() % 6 >= 3);
        let residual = fields.split_once(',').unwrap().0.parse::<f64>().unwrap();
        assert!(residual.is_finite());
        maxima[axis] = maxima[axis].max(residual.abs());
        let (scale, observed) = check_work(row, dof);
        maxima[2] = maxima[2].max(observed);
        identities.push((dof, scale));
    }
    // Why: A moved error bound must still trigger the same sensitive group at the same magnitude.
    let mut groups = suffix.split(", B=");
    let mut warning = groups.next().unwrap().to_owned();
    for group in groups {
        let magnitude = warning.rsplit_once("q=").unwrap().1.parse::<f64>().unwrap();
        let end = group.find([';', ']']).unwrap();
        let bound = group[..end].parse::<f64>().unwrap();
        assert!(bound.is_finite() && bound > 1e-9 * magnitude);
        warning.push_str(&group[end..]);
    }
    diagnostic["message"] = Value::String(format!("{prefix}work_rows: {identities:?}, observed_governing_work_dof: {warning}"));
    let mut take = |key: &str| {
        let id = format!("result:nonlinear-support:{key}");
        let mut found = value["results"].as_array_mut().unwrap().iter_mut().filter(|r| r["id"] == id);
        let item = found.next().unwrap();
        assert!(found.next().is_none());
        item["value"].take().as_f64().unwrap()
    };
    assert_eq!(maxima, ["free-dof-force-residual", "free-dof-moment-residual", "free-dof-work-residual"].map(&mut take));
    let deltas = ["max-translation-delta", "max-rotation-delta", "max-force-reaction-delta", "max-moment-reaction-delta"].map(take);
    (value.to_string(), deltas)
}

fn check_work(row: &str, dof: &str) -> (i32, f64) {
    let mut fields = row.split(", ");
    let mut read = |key: &str| {
        let (name, value) = fields.next().unwrap().split_once(": ").unwrap();
        assert_eq!(name, key);
        value
    };
    assert_eq!(read("global_dof"), dof);
    let mut number = |key| read(key).parse::<f64>().unwrap();
    let observed = number("observed_work");
    let allowance = number("evaluation_allowance");
    let target = number("derived_target");
    let normalized = ["normalized_work", "normalized_allowance", "normalized_target"].map(&mut number);
    let power = read("scale_exponent").parse().unwrap();
    assert_eq!(read("passed"), "true");
    assert!(fields.next().is_none());
    assert!(normalized.iter().all(|n| n.is_finite() && *n >= 0.0));
    assert_eq!([observed, allowance, target], normalized.map(|n| n * 2.0_f64.powi(power)));
    assert!(observed + allowance <= target);
    (power, observed)
}

#[test]
#[cfg(not(swbpipe_replay))]
fn a_consistent_residual_cannot_inflate_its_own_limit() {
    let row = |ops: usize, d: f64| {
        let x = ops as f64 * (f64::EPSILON / 2.);
        let g = x / (1. - x);
        let a = g * d / (1. - g);
        let ratio = (g / (1. - g)) * (1. + g) * (1. + 4. * f64::EPSILON);
        let target = 64. * g;
        format!("ResidualRow {{ global_dof: 7, residual: 0, denominator: {d}, row_scale_exponent: 0, \
            normalized_residual: 0, normalized_denominator: {d}, normalized_evaluation_allowance: {a}, \
            normalization_basis: radix mantissas, operation_count: {ops}, evaluation_allowance: {a}, \
            guarded_ratio: {ratio}, target: {target}, passed: true }}")
    };
    let original = row(10, 1.5);
    reader_bytes::compare(&original, &row(10, 1.5 + f64::EPSILON));
    for changed in [row(10_000, 1.5), row(10, 15.)] {
        assert!(std::panic::catch_unwind(|| reader_bytes::compare(&original, &changed)).is_err());
    }
}
