//! DEL-04-04 (supports that share a degree of freedom) and DEL-04-07 AC-002: two
//! or more nonlinear supports on one node and DOF, solved through PP's public
//! entry on both routes and in both solver modes, from every start the frozen
//! independent reference `validation/references/shared_dof_supports/` lists,
//! against that reference (its README is the binding's account of the models,
//! the cases, the readings and the tolerance class). The reference is read at
//! test time from its committed path and never regenerated here.
//!
//! Each case is authored from the reference's own inputs: the model's members
//! (AX: A→S 15 m; TR: A→S 12 m; E: A→B→C), its section and material, the anchor
//! at A, the case's nonlinear supports (and the case's linear spring) with the
//! start's `initial_state`s, and its nodal loads. Exact route: a plain
//! `3.0.0/exact_pressure_v3` document with `euler_bernoulli` members; the
//! pressure-free route: the same document without the pressure contract. Both
//! use Euler–Bernoulli members, so the reference's k_EB values apply on both.
//!
//! **Unique cases.** No blocking diagnostic; every support's published state
//! equals the reference's; the shared DOF's displacement, each nonlinear
//! support's own published force (its final reaction and its signed action at the
//! DOF) and the anchor's six reactions agree at |observed − expected| ≤
//! 1e-9·max(|expected|, family floor), the floor being the largest magnitude of
//! that family in the case; the published loads balance the applied load on the
//! DOF. **Cases that are not unique.** Only what the reference marks determined:
//! the displacement, the sum of the nonlinear supports' forces, the anchor, each
//! support's force within its admitted hull, and the published states among the
//! admitted combinations under the readings the reference lists. Where two or
//! more supports hold the DOF at one position, the warning
//! `NONLINEAR_SUPPORT_SHARES_NOT_DETERMINED` is published once and each holder's
//! row states the range the reference determines for its force.

use open_pipe_stress_product_physics::{run_linear_static_preview_value_with_mode, PreviewSolverMode, MODEL_SCHEMA_VERSION};
use serde_json::{json, Value};

const REFERENCES: &str = include_str!("../../../reference/validation/references/shared_dof_supports/references.json");
const MODES: [PreviewSolverMode; 2] = [PreviewSolverMode::SparseInteractive, PreviewSolverMode::DenseScrutiny];
const PROVENANCE: &str = "invented_shared_dof_supports_reference";
const MATERIAL: &str = "material:sds";
const CASE: &str = "case:main";
const ANCHOR: &str = "support:anchor-A";
const SHARES: &str = "NONLINEAR_SUPPORT_SHARES_NOT_DETERMINED";

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Route {
    Exact,
    PressureFree,
}

fn references() -> Value {
    serde_json::from_str(REFERENCES).unwrap()
}

fn ratio(text: &Value) -> f64 {
    let text = text.as_str().unwrap_or_else(|| panic!("not a ratio string: {text}"));
    match text.split_once('/') {
        Some((a, b)) => a.parse::<f64>().unwrap() / b.parse::<f64>().unwrap(),
        None => text.parse::<f64>().unwrap(),
    }
}

fn quantity(v: f64, unit: &str) -> Value {
    json!({"value": v, "unit": unit})
}

fn sid(id: &str) -> String {
    format!("support:{id}")
}

/// The members of the case's model: (id, from, to, from xyz, to xyz).
fn members(model: &str) -> Vec<(&'static str, &'static str, &'static str, [f64; 3], [f64; 3])> {
    match model {
        "AX" => vec![("pipe:AS", "A", "S", [0.0; 3], [15.0, 0.0, 0.0])],
        "TR" => vec![("pipe:AS", "A", "S", [0.0; 3], [12.0, 0.0, 0.0])],
        "E" => vec![("pipe:AB", "A", "B", [0.0; 3], [3.0, 0.0, 0.0]), ("pipe:BC", "B", "C", [3.0, 0.0, 0.0], [6.0, 0.0, 0.0])],
        other => panic!("model {other}"),
    }
}

/// The section and material of the case's model, from the reference's `models`.
fn section_material(references: &Value, model: &str) -> (f64, f64, f64, f64) {
    let m = &references["models"][model];
    let d = m["section"]["outside_diameter"]["exact"].clone();
    let t = m["section"]["wall_thickness"]["exact"].clone();
    let e = m["material"]["E"]["exact"].clone();
    let nu = m["material"]["nu"]["exact"].clone();
    (ratio(&d), ratio(&t), ratio(&e), ratio(&nu))
}

/// A support record of the case, in the product's tokens, started at `start`.
fn support_record(s: &Value, start: &str) -> Value {
    let node = format!("node:{}", s["node"].as_str().unwrap());
    if s["family"] == "guide" {
        return json!({"id": sid(s["id"].as_str().unwrap()), "node": node, "family": "guide", "restraints": s["restraints"], "provenance": PROVENANCE});
    }
    if s["family"] == "spring" {
        let k = &s["stiffness"];
        return json!({"id": sid(s["id"].as_str().unwrap()), "node": node, "family": "spring", "restraints": [k["dof"]],
            "stiffness": {"dof": k["dof"], "value": {"value": ratio(&k["value"]["exact"]), "unit": "N/m"}}, "provenance": PROVENANCE});
    }
    let mut nonlinear = json!({"behavior": s["behavior"], "dof": s["dof"], "initial_state": start});
    match s["behavior"].as_str().unwrap() {
        "gap" => {
            nonlinear["closes_when"] = s["closes_when"].clone();
            nonlinear["gap"] = quantity(ratio(&s["gap"]["exact"]), "m");
        }
        "one_way" => nonlinear["active_when"] = s["active_when"].clone(),
        "lift_off" => nonlinear["contact_when"] = s["contact_when"].clone(),
        "friction" => {
            nonlinear["friction_coefficient"] = quantity(ratio(&s["friction_coefficient"]["exact"]), "1");
            if let Some(n) = s.get("normal_reaction") {
                nonlinear["normal_reaction"] = quantity(ratio(&n["exact"]), "N");
            } else {
                let source = &s["normal_reaction_source"];
                nonlinear["normal_reaction_source"] = json!({"support_ref": sid(source["support_ref"].as_str().unwrap()), "dof": source["dof"]});
            }
        }
        other => panic!("behavior {other}"),
    }
    json!({"id": sid(s["id"].as_str().unwrap()), "node": node, "family": "nonlinear", "restraints": [], "nonlinear": nonlinear, "provenance": PROVENANCE})
}

/// The case's document on `route` from `start` (module docs).
pub fn document(references: &Value, case: &Value, start: &Value, route: Route) -> Value {
    let model = case["model"].as_str().unwrap();
    let (d, t, e, nu) = section_material(references, model);
    let mut nodes = Vec::new();
    for (_, from, to, a, b) in members(model) {
        for (name, xyz) in [(from, a), (to, b)] {
            let id = format!("node:{name}");
            if !nodes.iter().any(|n: &Value| n["id"] == id.as_str()) {
                nodes.push(json!({"id": id, "position": {"x": xyz[0], "y": xyz[1], "z": xyz[2]}, "provenance": PROVENANCE}));
            }
        }
    }
    let mut section = json!({"outside_diameter": quantity(d, "m"), "wall_thickness": quantity(t, "m")});
    if route == Route::Exact {
        section["mill_tolerance"] = quantity(0.0, "m");
        section["corrosion_allowance"] = quantity(0.0, "m");
    }
    let pipes = members(model).iter().map(|(id, from, to, _, _)| json!({"id": id, "from": format!("node:{from}"), "to": format!("node:{to}"),
        "section": section, "material": MATERIAL, "y_reference": {"x": 0.0, "y": 1.0, "z": 0.0}, "provenance": PROVENANCE})).collect::<Vec<_>>();
    let mut supports = vec![json!({"id": ANCHOR, "node": "node:A", "family": "anchor", "restraints": ["UX", "UY", "UZ", "RX", "RY", "RZ"], "provenance": PROVENANCE})];
    for s in case["supports"].as_array().unwrap() {
        let id = s["id"].as_str().unwrap();
        supports.push(support_record(s, start[id].as_str().unwrap_or("active")));
    }
    let loads = case["loads"].as_array().unwrap().iter().enumerate().map(|(k, load)| {
        let direction = match load["component"].as_str().unwrap() { "FX" => "global_x", "FY" => "global_y", "FZ" => "global_z", o => panic!("{o}") };
        json!({"id": format!("load:{k}"), "category": "concentrated_force", "target": {"type": "node", "node": format!("node:{}", load["node"].as_str().unwrap())},
            "direction": direction, "magnitude": quantity(ratio(&load["exact"]), "N"), "dimension": "force", "provenance": PROVENANCE})
    }).collect::<Vec<_>>();
    let material = match route {
        Route::Exact => json!({"id": MATERIAL, "constitutive_basis": "homogeneous_isotropic_E_nu_v1", "elastic_modulus": quantity(e, "Pa"), "poisson_ratio": quantity(nu, "1"), "provenance": PROVENANCE}),
        Route::PressureFree => json!({"id": MATERIAL, "elastic_modulus": quantity(e, "Pa"), "shear_modulus": quantity(e / (2.0 * (1.0 + nu)), "Pa"), "provenance": PROVENANCE}),
    };
    let mut case_record = json!({"id": CASE, "primitive_loads": loads, "provenance": PROVENANCE});
    if route == Route::Exact {
        case_record["pressure_regions"] = json!([]);
    }
    let mut doc = json!({"schema_version": MODEL_SCHEMA_VERSION, "document_kind": "openpipestress.product_preview.model",
        "project": {"id": "project:shared-dof-supports", "units": {"length": "m", "force": "N", "angle": "rad", "pressure": "Pa", "stress": "Pa", "temperature": "degC"}},
        "analysis_status": {"mechanics": "ready_for_preview_diagnostics", "rule_check": "not_performed_user_rule_inputs_missing", "professional_acceptance": "not_provided"},
        "nodes": nodes, "pipe_segments": pipes, "materials": [material], "supports": supports, "components": [],
        "load_cases": [case_record], "combinations": []});
    if route == Route::Exact {
        doc["pressure_contract"] = json!({"version": "3.0.0", "mode": "exact_pressure_v3", "shear_model": "euler_bernoulli"});
    }
    json!({"model": doc, "materials": []})
}

pub fn solve(document: &Value, mode: PreviewSolverMode) -> Value {
    serde_json::to_value(run_linear_static_preview_value_with_mode(document.clone(), mode).expect("the entry accepts the document")).unwrap()
}

fn case_rows<'a>(envelope: &'a Value, kind: &str, entity: &str) -> Vec<&'a Value> {
    envelope["results"].as_array().unwrap().iter().filter(|r| {
        r["kind"] == kind && r["entity_ref"] == entity
            && !r["metadata"]["basis"].as_str().unwrap_or("").contains("; section_basis=reduced_section")
            && r["basis_ref"]["ref_type"] == "load_case" && r["basis_ref"]["ref_id"] == CASE
    }).collect()
}

fn one(envelope: &Value, kind: &str, entity: &str, component: Option<&str>) -> f64 {
    let found: Vec<&Value> = case_rows(envelope, kind, entity).into_iter().filter(|r| component.is_none_or(|c| r["metadata"]["component"] == c)).collect();
    assert_eq!(found.len(), 1, "{kind} {entity} {component:?}: {} rows", found.len());
    found[0]["value"].as_f64().unwrap()
}

pub fn state_token(envelope: &Value, support: &str) -> String {
    let found = case_rows(envelope, "nonlinear_support_active_set_state_code", support);
    assert_eq!(found.len(), 1, "{support}: state rows");
    let basis = found[0]["metadata"]["basis"].as_str().unwrap();
    basis.split("final_state=").nth(1).unwrap().split(';').next().unwrap().trim().to_string()
}

fn reaction_basis(envelope: &Value, support: &str) -> String {
    let found = case_rows(envelope, "nonlinear_support_final_reaction", support);
    assert_eq!(found.len(), 1, "{support}: reaction rows");
    found[0]["metadata"]["basis"].as_str().unwrap().to_string()
}

fn component_name(dof: &str) -> &'static str {
    match dof {
        "UX" => "Fx",
        "UY" => "Fy",
        "UZ" => "Fz",
        o => panic!("{o}"),
    }
}

fn nodal_kind(dof: &str) -> &'static str {
    match dof {
        "UX" => "global_nodal_displacement_x",
        "UY" => "global_nodal_displacement_y",
        "UZ" => "global_nodal_displacement_z",
        o => panic!("{o}"),
    }
}

fn close(observed: f64, expected: f64, floor: f64) -> bool {
    (observed - expected).abs() <= 1e-9 * expected.abs().max(floor)
}

fn package_state(token: &str) -> &str {
    match token {
        "stick" => "sticking",
        "slide+" | "slide-" => "sliding",
        other => other,
    }
}

/// The shared DOF and its node, from the case's `shared_dof` ("UX at node S").
fn shared(case: &Value) -> (String, String) {
    let text = case["shared_dof"].as_str().unwrap();
    let mut parts = text.split(" at node ");
    (parts.next().unwrap().to_string(), parts.next().unwrap().to_string())
}

fn nonlinear_on(case: &Value, dof: &str) -> Vec<String> {
    case["supports"].as_array().unwrap().iter().filter(|s| s["family"] != "spring" && s["dof"] == dof).map(|s| s["id"].as_str().unwrap().to_string()).collect()
}

fn applied_on(case: &Value, dof: &str) -> f64 {
    let component = format!("F{}", &dof[1..]);
    case["loads"].as_array().unwrap().iter().filter(|l| l["component"] == component.as_str()).map(|l| ratio(&l["exact"])).sum()
}

fn blocking(envelope: &Value) -> Vec<&Value> {
    envelope["diagnostics"].as_array().unwrap().iter().filter(|d| d["severity"] == "blocking").collect()
}

fn shares_warnings(envelope: &Value) -> Vec<&Value> {
    envelope["diagnostics"].as_array().unwrap().iter().filter(|d| d["code"] == SHARES).collect()
}

/// Every finding for one solve of one start (empty when it agrees).
fn findings(case: &Value, envelope: &Value, route: Route) -> Vec<String> {
    let mut out = Vec::new();
    let block = blocking(envelope);
    if !block.is_empty() {
        out.push(format!("blocked: {:?}", block.iter().map(|d| (d["code"].clone(), d["message"].clone())).collect::<Vec<_>>()));
        return out;
    }
    let (dof, node) = shared(case);
    let ids = nonlinear_on(case, &dof);
    let u = one(envelope, nodal_kind(&dof), &format!("node:{node}"), None) / 1000.0;
    let own: Vec<(String, f64, f64)> = ids.iter().map(|id| {
        let reaction = one(envelope, "nonlinear_support_final_reaction", &sid(id), None);
        let slot = one(envelope, "support_reaction_component_v2", &sid(id), Some(component_name(&dof)));
        (id.clone(), reaction, slot)
    }).collect();
    let anchor: Vec<f64> = ["Fx", "Fy", "Fz", "Mx", "My", "Mz"].iter().map(|c| one(envelope, "support_reaction_component_v2", ANCHOR, Some(c))).collect();
    for (id, reaction, slot) in &own {
        if reaction.to_bits() != slot.to_bits() {
            out.push(format!("{id}: final reaction {reaction} is not its signed action {slot}"));
        }
    }
    let spring: f64 = case["supports"].as_array().unwrap().iter().filter(|s| s["family"] == "spring").map(|s| one(envelope, "support_reaction_component_v2", &sid(s["id"].as_str().unwrap()), Some(component_name(&dof)))).sum();
    let anchor_on = anchor[["UX", "UY", "UZ"].iter().position(|d| *d == dof).unwrap()];
    let force_floor = own.iter().map(|(_, r, _)| r.abs()).chain(anchor.iter().map(|a| a.abs())).fold(applied_on(case, &dof).abs(), f64::max);
    let balance = applied_on(case, &dof) + own.iter().map(|(_, r, _)| r).sum::<f64>() + anchor_on + spring;
    if balance.abs() > 1e-9 * force_floor.max(1.0) {
        out.push(format!("published loads on {dof} do not balance the applied load: residual {balance}"));
    }
    let _ = route;
    if case["unique"] == true {
        let expected = &case["expected"];
        let du = expected["displacement"].as_object().unwrap().values().next().unwrap()["value"].as_f64().unwrap();
        if !close(u, du, du.abs().max(1e-6)) {
            out.push(format!("u {u} != {du}"));
        }
        for (id, token) in expected["states"].as_object().unwrap() {
            if case["supports"].as_array().unwrap().iter().any(|s| s["id"] == id.as_str() && s["family"] == "spring") {
                continue;
            }
            let observed = state_token(envelope, &sid(id));
            if observed != package_state(token.as_str().unwrap()) {
                out.push(format!("{id}: state {observed} != {token}"));
            }
        }
        for (id, reaction, _) in &own {
            let f = expected["support_forces"][id]["value"].as_f64().unwrap();
            if !close(*reaction, f, force_floor) {
                out.push(format!("{id}: own force {reaction} != {f}"));
            }
        }
        for (k, c) in ["FX", "FY", "FZ", "MX", "MY", "MZ"].iter().enumerate() {
            let e = expected["anchor_A"][c]["value"].as_f64().unwrap();
            let floor = if k < 3 { force_floor } else { anchor[3..].iter().map(|a| a.abs()).fold(e.abs(), f64::max).max(1.0) };
            if !close(anchor[k], e, floor) {
                out.push(format!("anchor {c} {} != {e}", anchor[k]));
            }
        }
    } else {
        let determined = &case["determined"];
        let du = determined["displacement"]["value"].as_f64().unwrap();
        if !close(u, du, du.abs().max(1e-6)) {
            out.push(format!("u {u} != determined {du}"));
        }
        let sum: f64 = own.iter().map(|(_, r, _)| r).sum();
        let ds = determined["sum of the nonlinear supports' forces on the DOF"]["value"].as_f64().unwrap();
        if !close(sum, ds, force_floor) {
            out.push(format!("sum {sum} != determined {ds}"));
        }
        let hull_key = determined.as_object().unwrap().keys().find(|k| k.starts_with("each support's force over the admissible combinations")).unwrap().clone();
        for (id, reaction, _) in &own {
            let (mut lo, mut hi) = (f64::INFINITY, f64::NEG_INFINITY);
            for item in determined[&hull_key][id].as_array().unwrap() {
                let (a, b) = if item.get("interval").is_some() {
                    (bound(&item["lower"], f64::NEG_INFINITY), bound(&item["upper"], f64::INFINITY))
                } else {
                    (item["value"].as_f64().unwrap(), item["value"].as_f64().unwrap())
                };
                lo = lo.min(a);
                hi = hi.max(b);
            }
            let tol = 1e-9 * force_floor;
            if *reaction < lo - tol || *reaction > hi + tol {
                out.push(format!("{id}: own force {reaction} outside determined [{lo}, {hi}]"));
            }
        }
        let admitted = determined["states admitted, by reading"].as_object().unwrap();
        let published: Vec<(String, String)> = ids.iter().map(|id| (id.clone(), state_token(envelope, &sid(id)))).collect();
        let among = admitted.values().flat_map(|combos| combos.as_array().unwrap().iter()).any(|combo| {
            published.iter().all(|(id, token)| combo[id].as_str().is_some_and(|t| package_state(t) == token))
        });
        if !among {
            out.push(format!("states {published:?} are not among the admitted combinations"));
        }
    }
    out
}

/// The reference's holders with a non-degenerate determined interval: (support, lower, upper).
/// An interval's bound: null where it is unbounded (the generator's `Iv.record`).
fn bound(record: &Value, unbounded: f64) -> f64 {
    if record.is_null() { unbounded } else { record["value"].as_f64().unwrap() }
}

fn determined_intervals(case: &Value) -> Vec<(String, f64, f64)> {
    let determined = &case["determined"];
    let Some(hull_key) = determined.as_object().and_then(|d| d.keys().find(|k| k.starts_with("each support's force over the admissible combinations")).cloned()) else {
        return Vec::new();
    };
    let mut out = Vec::new();
    for (id, items) in determined[&hull_key].as_object().unwrap() {
        for item in items.as_array().unwrap() {
            if item.get("interval").is_some() {
                out.push((id.clone(), bound(&item["lower"], f64::NEG_INFINITY), bound(&item["upper"], f64::INFINITY)));
            }
        }
    }
    out
}

#[test]
fn every_listed_start_reaches_the_reference_on_both_routes_and_modes() {
    let references = references();
    let mut failures = Vec::new();
    let mut solves = 0usize;
    for case in references["cases"].as_array().unwrap() {
        for start in case["starts"]["each"].as_array().unwrap() {
            for route in [Route::Exact, Route::PressureFree] {
                for mode in MODES {
                    let envelope = solve(&document(&references, case, start, route), mode);
                    solves += 1;
                    for finding in findings(case, &envelope, route) {
                        failures.push(format!("{} {route:?} {mode:?} {start}: {finding}", case["id"].as_str().unwrap()));
                    }
                    // DEL-04-04 REQ-015: every listed start reaches the reference within the
                    // cap of twelve, without the walk past it (at most 5 passes when this was added).
                    if blocking(&envelope).is_empty() {
                        let passes = one(&envelope, "nonlinear_support_active_set_iteration_count", "nonlinear_supports", None);
                        if passes > 12.0 {
                            failures.push(format!("{} {route:?} {mode:?} {start}: {passes} passes, beyond the cap", case["id"].as_str().unwrap()));
                        }
                    }
                }
            }
        }
    }
    assert!(failures.is_empty(), "{} of {solves} solves disagree:\n{}", failures.len(), failures.join("\n"));
}

/// Where two or more supports hold the DOF at one position (the reference's
/// intervals), the warning is published once, names the supports, and each
/// holder's row states the range the reference determines; elsewhere no such
/// warning is published.
#[test]
fn shares_not_determined_are_warned_with_the_reference_ranges() {
    let references = references();
    let mut failures = Vec::new();
    for case in references["cases"].as_array().unwrap() {
        let intervals = if case["unique"] == true { Vec::new() } else { determined_intervals(case) };
        let start = &case["starts"]["each"][0];
        for route in [Route::Exact, Route::PressureFree] {
            let envelope = solve(&document(&references, case, start, route), PreviewSolverMode::SparseInteractive);
            let warnings = shares_warnings(&envelope);
            let id = case["id"].as_str().unwrap();
            if intervals.is_empty() {
                if !warnings.is_empty() {
                    failures.push(format!("{id} {route:?}: unexpected warning {warnings:?}"));
                }
                continue;
            }
            if warnings.len() != 1 {
                failures.push(format!("{id} {route:?}: {} warnings", warnings.len()));
                continue;
            }
            let w = warnings[0];
            let message = w["message"].as_str().unwrap();
            // The checklist: a unique id carrying the case, the node and the DOF;
            // at most 1000 characters; no combination id among the refs.
            if !w["id"].as_str().unwrap().starts_with("diagnostic:nonlinear-support:shares-not-determined:") || message.chars().count() > 1000 || w["severity"] != "warning" {
                failures.push(format!("{id} {route:?}: warning form {w}"));
            }
            for (support, lo, hi) in &intervals {
                if !w["affected_refs"].as_array().unwrap().iter().any(|r| r == sid(support).as_str()) {
                    failures.push(format!("{id} {route:?}: warning does not name {support}"));
                }
                let basis = reaction_basis(&envelope, &sid(support));
                let range = basis.split("share_range=").nth(1).map(|r| r.split(';').next().unwrap().to_string());
                let parse = |t: &str| match t { "inf" => f64::INFINITY, "-inf" => f64::NEG_INFINITY, v => v.parse::<f64>().unwrap() };
                match range.as_deref().and_then(|r| r.split_once("..")) {
                    Some((a, b)) => {
                        let (a, b) = (parse(a), parse(b));
                        let tol = 1e-9 * [lo, hi].iter().filter(|v| v.is_finite()).fold(1.0_f64, |m, v| m.max(v.abs()));
                        let differs = |x: f64, r: f64| if r.is_finite() { (x - r).abs() > tol } else { x != r };
                        if differs(a, *lo) || differs(b, *hi) {
                            failures.push(format!("{id} {route:?}: {support} range [{a}, {b}] != reference [{lo}, {hi}]"));
                        }
                    }
                    None => failures.push(format!("{id} {route:?}: {support} row states no range ({basis})")),
                }
            }
        }
    }
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}

/// The decided convention's split of a non-unique case (REQ-016), from the reference alone:
/// the holders are the supports whose force the reference gives as an interval; the
/// remainder is the DOF's total less every other support's determined force. A stop
/// bearing in the remainder's sense carries the whole, the first such in the model's order;
/// otherwise the friction supports among the holders share it by capacity (mu*N, entered).
fn convention_split(case: &Value) -> Vec<(String, f64)> {
    let determined = &case["determined"];
    let total = determined["sum of the nonlinear supports' forces on the DOF"]["value"].as_f64().unwrap();
    let holders: Vec<String> = determined_intervals(case).into_iter().map(|(id, _, _)| id).collect();
    let hull_key = determined.as_object().unwrap().keys().find(|k| k.starts_with("each support's force over the admissible combinations")).unwrap().clone();
    let mut remainder = total;
    for (id, items) in determined[&hull_key].as_object().unwrap() {
        if !holders.contains(id) {
            remainder -= items[0]["value"].as_f64().unwrap();
        }
    }
    let supports: Vec<&Value> = case["supports"].as_array().unwrap().iter().filter(|s| holders.iter().any(|h| s["id"] == h.as_str())).collect();
    let sense = |s: &Value| -> Option<f64> {
        match s["behavior"].as_str().unwrap() {
            "gap" => Some(if s["closes_when"] == "positive_displacement" { -1.0 } else { 1.0 }),
            "one_way" | "lift_off" => {
                let when = s.get("active_when").or_else(|| s.get("contact_when")).and_then(Value::as_str).unwrap();
                Some(if when == "positive_reaction" { 1.0 } else { -1.0 })
            }
            _ => None,
        }
    };
    if let Some(stop) = supports.iter().find(|s| sense(s).is_some_and(|sign| sign * remainder > 0.0)) {
        return supports.iter().map(|s| (s["id"].as_str().unwrap().to_string(), if s["id"] == stop["id"] { remainder } else { 0.0 })).collect();
    }
    let capacity = |s: &Value| s["friction_coefficient"]["value"].as_f64().unwrap() * s["normal_reaction"]["value"].as_f64().unwrap();
    let frictions: f64 = supports.iter().filter(|s| s["behavior"] == "friction").map(|s| capacity(s)).sum();
    supports
        .iter()
        .map(|s| (s["id"].as_str().unwrap().to_string(), if s["behavior"] == "friction" && frictions > 0.0 { remainder * capacity(s) / frictions } else { 0.0 }))
        .collect()
}

/// B4: the published split of every non-unique case is the decided convention's, apart from
/// the intervals (a split inside every range but by another rule fails), and the warning's
/// text states each listed holder's force and the reference's bounds, says how many holders
/// it does not list, and lists those that bear first: from every listed start, on both
/// routes and in both modes.
#[test]
fn the_published_split_is_the_convention_and_the_warning_states_the_reference_bounds() {
    let references = references();
    let mut failures = Vec::new();
    let parse = |t: &str| match t { "inf" => f64::INFINITY, "-inf" => f64::NEG_INFINITY, v => v.parse::<f64>().unwrap_or_else(|_| panic!("not a number: {t:?}")) };
    for case in references["cases"].as_array().unwrap() {
        if case["unique"] == true {
            continue;
        }
        let intervals = determined_intervals(case);
        if intervals.is_empty() {
            continue;
        }
        let id = case["id"].as_str().unwrap();
        let split = convention_split(case);
        for start in case["starts"]["each"].as_array().unwrap() {
            for route in [Route::Exact, Route::PressureFree] {
                for mode in MODES {
                    let at = format!("{id} {start} {route:?} {mode:?}");
                    let envelope = solve(&document(&references, case, start, route), mode);
                    for (support, expected) in &split {
                        let published = one(&envelope, "nonlinear_support_final_reaction", &sid(support), None);
                        if !close(published, *expected, 1.0) {
                            failures.push(format!("{at}: {support} publishes {published}, the convention gives {expected}"));
                        }
                    }
                    let warnings = shares_warnings(&envelope);
                    let Some(message) = warnings.first().and_then(|w| w["message"].as_str()) else {
                        failures.push(format!("{at}: no warning"));
                        continue;
                    };
                    let listed: Vec<(&str, &str)> = message.split("support support:").skip(1).map(|t| t.split_once(" carries ").unwrap()).collect();
                    if listed.len() != intervals.len().min(3) {
                        failures.push(format!("{at}: {} holders listed of {}", listed.len(), intervals.len()));
                    }
                    let more = intervals.len().saturating_sub(3);
                    let says = if more == 1 { " 1 more support holds there.".to_string() } else { format!(" {more} more supports hold there.") };
                    if !message.contains(&says) || !message.contains(&format!(": {} supports hold node ", intervals.len())) {
                        failures.push(format!("{at}: the counts are not stated ({message})"));
                    }
                    let mut bearing_seen_zero = false;
                    for (holder, rest) in listed {
                        let (force, range) = rest.split_once(" N, range ").unwrap();
                        let end = [range.find("; "), range.find(". ")].into_iter().flatten().min().unwrap_or(range.len());
                        let range = &range[..end];
                        let (lo, hi) = range.split_once(" to ").unwrap();
                        let (force, lo, hi) = (parse(force), parse(lo), parse(hi));
                        let Some((_, rlo, rhi)) = intervals.iter().find(|(s, _, _)| s == holder) else {
                            failures.push(format!("{at}: the warning lists {holder}, not a holder"));
                            continue;
                        };
                        let expected = split.iter().find(|(s, _)| s == holder).unwrap().1;
                        let tol = 1e-9 * [rlo, rhi].iter().filter(|v| v.is_finite()).fold(1.0_f64, |m, v| m.max(v.abs()));
                        let differs = |x: f64, r: f64| if r.is_finite() { (x - r).abs() > tol } else { x != r };
                        if !close(force, expected, 1.0) || differs(lo, *rlo) || differs(hi, *rhi) {
                            failures.push(format!("{at}: {holder} carries {force} range [{lo}, {hi}]; expected {expected} within [{rlo}, {rhi}]"));
                        }
                        if force == 0.0 {
                            bearing_seen_zero = true;
                        } else if bearing_seen_zero {
                            failures.push(format!("{at}: {holder} bears but is listed after one that does not"));
                        }
                    }
                }
            }
        }
    }
    assert!(failures.is_empty(), "{} failures:\n{}", failures.len(), failures.join("\n"));
}
