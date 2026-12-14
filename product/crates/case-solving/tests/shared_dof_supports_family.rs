//! DEL-04-04 and DEL-04-07 AC-002, the maintained check of supports that share a
//! DOF: a small generated family of invented models (lone supports and same-DOF
//! groups of every kind, and a subset of the coupled riser family), every admitted
//! start (friction sticking, sliding or inactive; the others active or inactive),
//! both routes. A start that does not belong to its behaviour is out of the family
//! until its own refusal exists.
//!
//! Each solve is judged without the published reaction rows: every nonlinear
//! support's force at its DOF is recovered from equilibrium at its node (the member
//! end force on the element at that node less the applied load) and each sliding
//! friction support's own law (mu*N against the slip, N entered or the source's
//! recovered force); then each support's recovered force is tested against its
//! own law, the published support loads against the applied load, and the
//! published rows against the recovered forces. The riser subset is also checked
//! against the independent enumeration's state and values.

use open_pipe_stress_product_physics::{run_linear_static_preview_value_with_mode, PreviewSolverMode, MODEL_SCHEMA_VERSION};
use serde_json::{json, Value};

const PROVENANCE: &str = "invented_shared_dof_family";
const MATERIAL: &str = "material:family";
const CASE: &str = "case:main";

#[derive(Clone, Copy, PartialEq, Debug)]
enum Route {
    Exact,
    PressureFree,
}

#[derive(Clone, Debug)]
enum Kind {
    Gap { sense: i8, clearance: f64 },
    OneWay { sense: i8 },
    LiftOff { sense: i8 },
    Friction { mu: f64, normal: Option<f64>, source: Option<&'static str> },
}

#[derive(Clone, Debug)]
struct Sup {
    id: &'static str,
    dof: &'static str,
    kind: Kind,
}

fn admitted(kind: &Kind) -> &'static [&'static str] {
    match kind {
        Kind::Friction { .. } => &["sticking", "sliding", "inactive"],
        _ => &["active", "inactive"],
    }
}

fn q(v: f64, unit: &str) -> Value {
    json!({"value": v, "unit": unit})
}

fn record(s: &Sup, start: &str) -> Value {
    let mut n = json!({"dof": s.dof, "initial_state": start});
    match &s.kind {
        Kind::Gap { sense, clearance } => {
            n["behavior"] = json!("gap");
            n["closes_when"] = json!(if *sense > 0 { "positive_displacement" } else { "negative_displacement" });
            n["gap"] = q(*clearance, "m");
        }
        Kind::OneWay { sense } => {
            n["behavior"] = json!("one_way");
            n["active_when"] = json!(if *sense > 0 { "positive_reaction" } else { "negative_reaction" });
        }
        Kind::LiftOff { sense } => {
            n["behavior"] = json!("lift_off");
            n["contact_when"] = json!(if *sense > 0 { "positive_reaction" } else { "negative_reaction" });
        }
        Kind::Friction { mu, normal, source } => {
            n["behavior"] = json!("friction");
            n["friction_coefficient"] = q(*mu, "1");
            match (normal, source) {
                (Some(v), _) => n["normal_reaction"] = q(*v, "N"),
                (None, Some(src)) => n["normal_reaction_source"] = json!({"support_ref": format!("support:{src}"), "dof": "UZ"}),
                _ => unreachable!(),
            }
        }
    }
    json!({"id": format!("support:{}", s.id), "node": "node:S", "family": "nonlinear", "restraints": [], "nonlinear": n, "provenance": PROVENANCE})
}

/// One member A -> S, section (D, t), modulus E, nu 1/4; the supports at S.
fn document(tip: [f64; 3], d: f64, t: f64, e: f64, sups: &[Sup], starts: &[&str], loads: &[(&str, f64)], route: Route) -> Value {
    let y_ref = if tip[1] == 0.0 && tip[2] == 0.0 { json!({"x": 0.0, "y": 1.0, "z": 0.0}) } else { json!({"x": 1.0, "y": 0.0, "z": 0.0}) };
    let mut section = json!({"outside_diameter": q(d, "m"), "wall_thickness": q(t, "m")});
    if route == Route::Exact {
        section["mill_tolerance"] = q(0.0, "m");
        section["corrosion_allowance"] = q(0.0, "m");
    }
    let mut supports = vec![json!({"id": "support:anchor-A", "node": "node:A", "family": "anchor", "restraints": ["UX", "UY", "UZ", "RX", "RY", "RZ"], "provenance": PROVENANCE})];
    supports.extend(sups.iter().zip(starts).map(|(s, st)| record(s, st)));
    let loads = loads.iter().enumerate().map(|(k, (dir, v))| json!({"id": format!("load:{k}"), "category": "concentrated_force", "target": {"type": "node", "node": "node:S"},
        "direction": dir, "magnitude": q(*v, "N"), "dimension": "force", "provenance": PROVENANCE})).collect::<Vec<_>>();
    let material = match route {
        Route::Exact => json!({"id": MATERIAL, "constitutive_basis": "homogeneous_isotropic_E_nu_v1", "elastic_modulus": q(e, "Pa"), "poisson_ratio": q(0.25, "1"), "provenance": PROVENANCE}),
        Route::PressureFree => json!({"id": MATERIAL, "elastic_modulus": q(e, "Pa"), "shear_modulus": q(e / 2.5, "Pa"), "provenance": PROVENANCE}),
    };
    let mut case = json!({"id": CASE, "primitive_loads": loads, "provenance": PROVENANCE});
    if route == Route::Exact {
        case["pressure_regions"] = json!([]);
    }
    let mut model = json!({"schema_version": MODEL_SCHEMA_VERSION, "document_kind": "openpipestress.product_preview.model",
        "project": {"id": "project:shared-dof-family", "units": {"length": "m", "force": "N", "angle": "rad", "pressure": "Pa", "stress": "Pa", "temperature": "degC"}},
        "analysis_status": {"mechanics": "ready_for_preview_diagnostics", "rule_check": "not_performed_user_rule_inputs_missing", "professional_acceptance": "not_provided"},
        "nodes": [json!({"id": "node:A", "position": {"x": 0.0, "y": 0.0, "z": 0.0}, "provenance": PROVENANCE}),
                  json!({"id": "node:S", "position": {"x": tip[0], "y": tip[1], "z": tip[2]}, "provenance": PROVENANCE})],
        "pipe_segments": [json!({"id": "pipe:AS", "from": "node:A", "to": "node:S", "section": section, "material": MATERIAL, "y_reference": y_ref, "provenance": PROVENANCE})],
        "materials": [material], "supports": supports, "components": [], "load_cases": [case], "combinations": []});
    if route == Route::Exact {
        model["pressure_contract"] = json!({"version": "3.0.0", "mode": "exact_pressure_v3", "shear_model": "euler_bernoulli"});
    }
    json!({"model": model, "materials": []})
}

fn rows<'a>(env: &'a Value, kind: &str, entity: &str) -> Vec<&'a Value> {
    env["results"].as_array().unwrap().iter().filter(|r| r["kind"] == kind && r["entity_ref"] == entity
        && !r["metadata"]["basis"].as_str().unwrap_or("").contains("; section_basis=reduced_section")
        && r["basis_ref"]["ref_id"] == CASE).collect()
}

fn one(env: &Value, kind: &str, entity: &str, component: Option<&str>, location: Option<&str>) -> f64 {
    let found: Vec<&Value> = rows(env, kind, entity).into_iter()
        .filter(|r| component.is_none_or(|c| r["metadata"]["component"] == c) && location.is_none_or(|l| r["metadata"]["location"] == l)).collect();
    assert_eq!(found.len(), 1, "{kind} {entity} {component:?} {location:?}");
    found[0]["value"].as_f64().unwrap()
}

fn state(env: &Value, id: &str) -> String {
    let found = rows(env, "nonlinear_support_active_set_state_code", &format!("support:{id}"));
    assert_eq!(found.len(), 1);
    found[0]["metadata"]["basis"].as_str().unwrap().split("final_state=").nth(1).unwrap().split(';').next().unwrap().to_string()
}

fn comp(dof: &str) -> &'static str {
    match dof { "UX" => "Fx", "UY" => "Fy", "UZ" => "Fz", o => panic!("{o}") }
}

fn nodal(dof: &str) -> &'static str {
    match dof { "UX" => "global_nodal_displacement_x", "UY" => "global_nodal_displacement_y", "UZ" => "global_nodal_displacement_z", o => panic!("{o}") }
}

fn direction(dof: &str) -> &'static str {
    match dof { "UX" => "global_x", "UY" => "global_y", "UZ" => "global_z", o => panic!("{o}") }
}

/// The findings for one solve (module docs); empty when sound.
fn judge(env: &Value, sups: &[Sup], loads: &[(&str, f64)]) -> Vec<String> {
    let mut out = Vec::new();
    let blocking: Vec<&Value> = env["diagnostics"].as_array().unwrap().iter().filter(|d| d["severity"] == "blocking").collect();
    if !blocking.is_empty() {
        return vec![format!("blocked: {:?}", blocking.iter().map(|d| d["code"].clone()).collect::<Vec<_>>())];
    }
    let applied = |dof: &str| loads.iter().filter(|(d, _)| *d == direction(dof)).map(|(_, v)| v).sum::<f64>();
    // Equilibrium at S on a DOF: the supports' total = member end force on the element - applied.
    let total = |dof: &str| one(env, "element_global_end_force_v1", "pipe:AS", Some(comp(dof)), Some("end_j")) - applied(dof);
    let u = |dof: &str| one(env, nodal(dof), "node:S", None, None) / 1000.0;
    let scale = loads.iter().map(|(_, v)| v.abs()).fold(1.0, f64::max)
        + sups.iter().map(|s| match s.kind { Kind::Friction { mu, normal: Some(n), .. } => mu * n, _ => 0.0 }).sum::<f64>();
    let tol = 1e-8 * scale;
    let holds = |s: &Sup, st: &str| match s.kind { Kind::Friction { .. } => st == "sticking", _ => st == "active" };
    let mut recovered: std::collections::BTreeMap<&str, f64> = Default::default();
    // Two passes so that a derived normal reads its source's recovered force.
    for _ in 0..2 {
        for dof in ["UX", "UY", "UZ"] {
            let here: Vec<&Sup> = sups.iter().filter(|s| s.dof == dof).collect();
            if here.is_empty() {
                continue;
            }
            let ud = u(dof);
            let normal = |s: &Sup, rec: &std::collections::BTreeMap<&str, f64>| match s.kind {
                Kind::Friction { normal: Some(n), .. } => n,
                Kind::Friction { source: Some(src), .. } => if state(env, src) == "active" { rec.get(src).copied().unwrap_or(0.0).max(0.0) } else { 0.0 },
                _ => 0.0,
            };
            let mut sliding = 0.0;
            for s in &here {
                if let Kind::Friction { mu, .. } = s.kind {
                    if state(env, s.id) == "sliding" {
                        let f = if ud == 0.0 { 0.0 } else { -ud.signum() * mu * normal(s, &recovered) };
                        recovered.insert(s.id, f);
                        sliding += f;
                    }
                }
            }
            let holders: Vec<&&Sup> = here.iter().filter(|s| holds(s, &state(env, s.id))).collect();
            for s in &here {
                let st = state(env, s.id);
                if st == "sliding" && matches!(s.kind, Kind::Friction { .. }) {
                    continue;
                }
                if holders.len() == 1 && holds(s, &st) {
                    recovered.insert(s.id, total(dof) - sliding);
                } else if holders.len() > 1 && holds(s, &st) {
                    // Coincident holders: the published share, whose sum is checked below.
                    recovered.insert(s.id, one(env, "nonlinear_support_final_reaction", &format!("support:{}", s.id), None, None));
                } else {
                    recovered.insert(s.id, 0.0);
                }
            }
            if holders.len() > 1 {
                let shares: f64 = holders.iter().map(|s| recovered[s.id]).sum();
                if (shares - (total(dof) - sliding)).abs() > tol {
                    out.push(format!("{dof}: coincident shares {shares} != remainder {}", total(dof) - sliding));
                }
            }
        }
    }
    for s in sups {
        let st = state(env, s.id);
        let f = recovered[s.id];
        let ud = u(s.dof);
        let published = one(env, "nonlinear_support_final_reaction", &format!("support:{}", s.id), None, None);
        let action = one(env, "support_reaction_component_v2", &format!("support:{}", s.id), Some(comp(s.dof)), None);
        if (published - f).abs() > tol || published.to_bits() != action.to_bits() {
            out.push(format!("{}: published {published} / action {action} != recovered {f}", s.id));
        }
        let ok = match (&s.kind, st.as_str()) {
            (Kind::Gap { sense, clearance }, "active") => ((*sense as f64) * ud - clearance).abs() <= 1e-12 && (*sense as f64) * f <= tol,
            (Kind::Gap { sense, clearance }, "inactive") => (*sense as f64) * ud <= clearance + 1e-12 && f == 0.0,
            (Kind::OneWay { sense } | Kind::LiftOff { sense }, "active") => ud.abs() <= 1e-12 && (*sense as f64) * f >= -tol,
            (Kind::OneWay { sense } | Kind::LiftOff { sense }, "inactive") => (*sense as f64) * ud >= -1e-12 && f == 0.0,
            (Kind::Friction { mu, .. }, st) => {
                let n = match s.kind { Kind::Friction { normal: Some(n), .. } => n, Kind::Friction { source: Some(src), .. } => if state(env, src) == "active" { recovered[src].max(0.0) } else { 0.0 }, _ => 0.0 };
                let c = mu * n;
                match st {
                    "inactive" => n <= tol && f == 0.0,
                    "sticking" => ud.abs() <= 1e-12 && f.abs() <= c + tol,
                    "sliding" => ud != 0.0 && (f.abs() - c).abs() <= tol && (c <= tol || f * ud < 0.0),
                    _ => false,
                }
            }
            _ => false,
        };
        if !ok {
            out.push(format!("{} ({st}): own force {f} at u {ud} breaks its law", s.id));
        }
    }
    // The published support loads balance the applied load on every DOF.
    for dof in ["UX", "UY", "UZ"] {
        let sum: f64 = sups.iter().filter(|s| s.dof == dof).map(|s| one(env, "support_reaction_component_v2", &format!("support:{}", s.id), Some(comp(dof)), None)).sum::<f64>()
            + one(env, "support_reaction_component_v2", "support:anchor-A", Some(comp(dof)), None);
        if (sum + applied(dof)).abs() > tol {
            out.push(format!("{dof}: published support loads {sum} do not balance the applied {}", applied(dof)));
        }
    }
    out
}

fn every_start(sups: &[Sup]) -> Vec<Vec<&'static str>> {
    let mut out: Vec<Vec<&'static str>> = vec![Vec::new()];
    for s in sups {
        out = out.into_iter().flat_map(|p| admitted(&s.kind).iter().map(move |st| { let mut n = p.clone(); n.push(*st); n })).collect();
    }
    out
}

fn gap(id: &'static str, dof: &'static str, sense: i8, clearance: f64) -> Sup { Sup { id, dof, kind: Kind::Gap { sense, clearance } } }
fn one_way(id: &'static str, dof: &'static str, sense: i8) -> Sup { Sup { id, dof, kind: Kind::OneWay { sense } } }
fn lift_off(id: &'static str, dof: &'static str, sense: i8) -> Sup { Sup { id, dof, kind: Kind::LiftOff { sense } } }
fn friction(id: &'static str, dof: &'static str, mu: f64, n: f64) -> Sup { Sup { id, dof, kind: Kind::Friction { mu, normal: Some(n), source: None } } }
fn derived(id: &'static str, dof: &'static str, mu: f64, source: &'static str) -> Sup { Sup { id, dof, kind: Kind::Friction { mu, normal: None, source: Some(source) } } }

/// The axial family: the reference's AX member (15 m, D 0.25 m, t 1/64 m, E 1e9 Pa,
/// k = 766 990 N/m along UX, k*1mm = 767 N); loads -5000, 1000 and 5000 N along X.
fn axial_arrangements() -> Vec<(&'static str, Vec<Sup>, Vec<(&'static str, f64)>)> {
    let g = 0.001;
    let arrangements: Vec<(&str, Vec<Sup>)> = vec![
        ("gap+", vec![gap("g", "UX", 1, g)]),
        ("gap-", vec![gap("g", "UX", -1, g)]),
        ("one-way+", vec![one_way("r", "UX", 1)]),
        ("lift-off-", vec![lift_off("r", "UX", -1)]),
        ("friction", vec![friction("f", "UX", 0.3, 10000.0)]),
        ("guide", vec![gap("g+", "UX", 1, g), gap("g-", "UX", -1, g)]),
        ("rest and stop opposed", vec![one_way("r", "UX", 1), gap("s", "UX", 1, g)]),
        ("rest and stop behind", vec![one_way("r", "UX", 1), gap("s", "UX", -1, g)]),
        ("friction and gap", vec![friction("f", "UX", 0.3, 10000.0), gap("g", "UX", 1, g)]),
        ("shoe and guide", vec![friction("f", "UX", 0.3, 10000.0), gap("g+", "UX", 1, g), gap("g-", "UX", -1, g)]),
        ("two frictions", vec![friction("f1", "UX", 0.15, 10000.0), friction("f2", "UX", 0.3, 10000.0)]),
        ("friction and zero stop", vec![friction("f", "UX", 0.3, 10000.0), gap("s", "UX", 1, 0.0)]),
        ("nested stops and friction", vec![gap("g1", "UX", 1, g), gap("g2", "UX", 1, 0.002), friction("f", "UX", 0.3, 10000.0)]),
        ("one-way and lift-off", vec![one_way("r", "UX", 1), lift_off("l", "UX", 1)]),
        ("derived shoe and guide", vec![one_way("rest", "UZ", 1), derived("f", "UX", 0.3, "rest"), gap("g+", "UX", 1, g), gap("g-", "UX", -1, g)]),
    ];
    let mut out = Vec::new();
    for (name, sups) in arrangements {
        for fx in [-5000.0, 1000.0, 5000.0] {
            let mut loads = vec![("global_x", fx)];
            if sups.iter().any(|s| s.id == "rest") {
                loads.push(("global_z", -10000.0));
            }
            out.push((name, sups.clone(), loads));
        }
    }
    out
}

#[test]
fn every_admitted_start_of_the_family_is_sound_on_both_routes() {
    let mut failures = Vec::new();
    let mut solves = 0;
    for (name, sups, loads) in axial_arrangements() {
        for (k, starts) in every_start(&sups).into_iter().enumerate() {
            for route in [Route::Exact, Route::PressureFree] {
                // Dense scrutiny on the first start of each model, sparse on all.
                let modes: &[PreviewSolverMode] = if k == 0 { &[PreviewSolverMode::SparseInteractive, PreviewSolverMode::DenseScrutiny] } else { &[PreviewSolverMode::SparseInteractive] };
                for mode in modes {
                    let doc = document([15.0, 0.0, 0.0], 0.25, 1.0 / 64.0, 1.0e9, &sups, &starts, &loads, route);
                    let env = serde_json::to_value(run_linear_static_preview_value_with_mode(doc, *mode).unwrap()).unwrap();
                    solves += 1;
                    for f in judge(&env, &sups, &loads) {
                        failures.push(format!("{name} {loads:?} {starts:?} {route:?} {mode:?}: {f}"));
                    }
                }
            }
        }
    }
    assert!(failures.is_empty(), "{} findings over {solves} solves:\n{}", failures.len(), failures.join("\n"));
}

/// A subset of the coupled riser family (scratch `shared-dof-repair/probes/riser.py`):
/// a 12 m riser (D 0.25 m, t 1/64 m, E 2e11 Pa) tilted theta from vertical towards
/// +Y, a lift-off bearing on UZ, friction mu 0.3 on UY with the lift-off as its
/// normal, and a 1 mm guide on UY; Fy across and W down. From the ordinary start
/// and the six kinds of start among the 180 that today solved and the joint form
/// stopped before the repeat rule. Expected: the independent enumeration's.
#[test]
fn the_riser_subset_reaches_the_reference_from_the_starts_that_cycled() {
    let sups = vec![lift_off("lo", "UZ", 1), derived("f", "UY", 0.3, "lo"), gap("g+", "UY", 1, 0.001), gap("g-", "UY", -1, 0.001)];
    // (theta, W, Fy, states (lo, f, g+, g-), u_y, u_z, forces (lo, f, g+, g-)).
    let models: [(f64, f64, f64, [&str; 4], f64, f64, [f64; 4]); 3] = [
        (0.005, 1000.0, 100.0, ["active", "sticking", "inactive", "inactive"], 0.0, 0.0, [999.9999999999997, -99.99999999999999, 0.0, 0.0]),
        (0.05, 500.0, -500.0, ["inactive", "inactive", "inactive", "active"], -0.001, 4.742037651894574e-05, [0.0, 0.0, 0.0, 447.3621420749131]),
        (0.02, 5000.0, 3000.0, ["active", "sliding", "active", "inactive"], 0.001, 0.0, [8833.378512118425, -2650.0135536890443, -245.75702826385034, 0.0]),
    ];
    // (lo, f, g+, g-): the ordinary start, then the six kinds.
    let starts: [[&str; 4]; 7] = [
        ["active", "sticking", "inactive", "inactive"],
        ["active", "sliding", "inactive", "inactive"],
        ["active", "inactive", "inactive", "inactive"],
        ["inactive", "sliding", "inactive", "active"],
        ["inactive", "inactive", "inactive", "active"],
        ["inactive", "sliding", "active", "inactive"],
        ["inactive", "inactive", "active", "inactive"],
    ];
    let mut failures = Vec::new();
    for (theta, w, fy, states, uy, uz, forces) in models {
        let loads = vec![("global_y", fy), ("global_z", -w)];
        for start in starts {
            for route in [Route::Exact, Route::PressureFree] {
                for mode in [PreviewSolverMode::SparseInteractive, PreviewSolverMode::DenseScrutiny] {
                    let doc = document([0.0, 12.0 * theta.sin(), 12.0 * theta.cos()], 0.25, 1.0 / 64.0, 2.0e11, &sups, &start, &loads, route);
                    let env = serde_json::to_value(run_linear_static_preview_value_with_mode(doc, mode).unwrap()).unwrap();
                    let label = format!("theta {theta} {start:?} {route:?} {mode:?}");
                    let found = judge(&env, &sups, &loads);
                    if !found.is_empty() {
                        failures.push(format!("{label}: {found:?}"));
                        continue;
                    }
                    for (k, s) in sups.iter().enumerate() {
                        if state(&env, s.id) != states[k] {
                            failures.push(format!("{label}: {} state {} != {}", s.id, state(&env, s.id), states[k]));
                        }
                        let f = one(&env, "nonlinear_support_final_reaction", &format!("support:{}", s.id), None, None);
                        if (f - forces[k]).abs() > 1e-6 * forces[k].abs().max(1.0) {
                            failures.push(format!("{label}: {} force {f} != {}", s.id, forces[k]));
                        }
                    }
                    let (gy, gz) = (one(&env, "global_nodal_displacement_y", "node:S", None, None) / 1000.0, one(&env, "global_nodal_displacement_z", "node:S", None, None) / 1000.0);
                    if (gy - uy).abs() > 1e-12 + 1e-9 * uy.abs() || (gz - uz).abs() > 1e-12 + 1e-9 * uz.abs() {
                        failures.push(format!("{label}: u ({gy}, {gz}) != ({uy}, {uz})"));
                    }
                }
            }
        }
    }
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}
