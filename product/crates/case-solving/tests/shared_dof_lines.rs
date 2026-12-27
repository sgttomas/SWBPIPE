//! DEL-04-04 REQ-014 and REQ-015, the ordinary lines the user guide names: from the ordinary
//! start (a gap open, a one-way or lift-off support bearing, a friction support sticking), on
//! both routes and in both solver modes, each of these solves with every published row right:
//!
//! - a line of two-sided gapped guides (3 mm each side) at 2, 3, 4 and 6 nodes, with and without
//!   a shoe's friction (mu 0.3, entered normal 12 000 N) on the guided DOF;
//! - a line stop (two-sided axial stop, 3 mm) at node 2 among guides at nodes 1 to 3;
//! - shoes on rests at 2, 3 and 4 nodes: a one-way rest on UZ under 15 000 N, a friction shoe
//!   (mu 0.3) on UY with the rest as its normal, inside a two-sided guide on UY.
//!
//! (A rest with a hold-down is pinned in `shared_dof_soundness.rs`; a guide, a shoe on a rest
//! and the one-node arrangements in `shared_dof_supports_references.rs` and
//! `shared_dof_supports_family.rs`.)
//!
//! The pipe is the reference system's (OD 0.27 m, wall 9 mm, E 200 GPa, nu 0.3), in 4 m spans
//! along +X from an anchor at node A, with a second anchor at the far end except for the line
//! stop's run, which is free there. Each solve is judged without trusting the published rows'
//! bookkeeping: at every node and DOF with supports, their total is recovered from node
//! equilibrium (the element end forces at the node less the applied load); each sliding friction
//! support carries mu*N against its slip (N entered, or the rest's recovered force); a single
//! holder carries the remainder; every other support carries exactly zero; each support's
//! recovered force is held to its own law, each published row to the recovered force, and the
//! published support loads to the applied load. The pass count of each solve is recorded as what
//! it is, so that a change that makes an ordinary line walk, or walk longer, is seen.
//!
//! Cost: 96 small solves (24 lines, both routes and modes; at most 8 nodes and 18 nonlinear supports).
use open_pipe_stress_product_physics::{run_linear_static_preview_value_with_mode, PreviewSolverMode, MODEL_SCHEMA_VERSION};
use serde_json::{json, Value};
use std::collections::BTreeMap;

const PROV: &str = "invented shared-DOF ordinary line";
const CASE: &str = "case:line";
const MODES: [PreviewSolverMode; 2] = [PreviewSolverMode::SparseInteractive, PreviewSolverMode::DenseScrutiny];
const SPAN: f64 = 4.0;
const C: f64 = 0.003;

#[derive(Clone, Debug)]
enum Kind {
    Gap { sense: f64, clearance: f64 },
    OneWay,
    Friction { mu: f64, normal: Option<f64>, source: Option<String> },
}

#[derive(Clone, Debug)]
struct Sup {
    id: String,
    node: usize,
    dof: &'static str,
    kind: Kind,
}

impl Sup {
    fn ordinary(&self) -> &'static str {
        match self.kind {
            Kind::Gap { .. } => "inactive",
            Kind::OneWay => "active",
            Kind::Friction { .. } => "sticking",
        }
    }
}

struct Line {
    name: String,
    spans: usize,
    anchored_far: bool,
    sups: Vec<Sup>,
    loads: Vec<(usize, &'static str, f64)>,
}

fn gap(id: String, node: usize, dof: &'static str, sense: f64) -> Sup {
    Sup { id, node, dof, kind: Kind::Gap { sense, clearance: C } }
}

fn q(value: f64, unit: &str) -> Value {
    json!({"value": value, "unit": unit})
}

fn node_id(i: usize) -> String {
    if i == 0 { "node:A".to_string() } else { format!("node:{i}") }
}

fn lines() -> Vec<Line> {
    let mut out = Vec::new();
    for n in [2, 3, 4, 6] {
        for friction in [false, true] {
            for (w, alternate) in [(8000.0, false), (20000.0, true)] {
                let mut sups = Vec::new();
                let mut loads = Vec::new();
                for i in 1..=n {
                    sups.push(gap(format!("g{i}+"), i, "UY", 1.0));
                    sups.push(gap(format!("g{i}-"), i, "UY", -1.0));
                    if friction {
                        sups.push(Sup { id: format!("s{i}"), node: i, dof: "UY", kind: Kind::Friction { mu: 0.3, normal: Some(12000.0), source: None } });
                    }
                    loads.push((i, "UY", if alternate && i % 2 == 0 { -w } else { w }));
                }
                let name = format!("guides-{n}{} w{w}{}", if friction { "-friction" } else { "" }, if alternate { "-alternate" } else { "-same" });
                out.push(Line { name, spans: n + 1, anchored_far: true, sups, loads });
            }
        }
    }
    for (fx, fy) in [(100000.0, 5000.0), (-600000.0, 40000.0)] {
        let mut sups = Vec::new();
        for i in 1..=3 {
            sups.push(gap(format!("g{i}+"), i, "UY", 1.0));
            sups.push(gap(format!("g{i}-"), i, "UY", -1.0));
        }
        sups.push(gap("ls+".to_string(), 2, "UX", 1.0));
        sups.push(gap("ls-".to_string(), 2, "UX", -1.0));
        out.push(Line { name: format!("line-stop-among-guides fx{fx} fy{fy}"), spans: 4, anchored_far: false, sups, loads: vec![(4, "UX", fx), (4, "UY", fy)] });
    }
    for n in [2, 3, 4] {
        for (fy, alternate) in [(6000.0, false), (30000.0, true)] {
            let mut sups = Vec::new();
            let mut loads = Vec::new();
            for i in 1..=n {
                sups.push(Sup { id: format!("rest{i}"), node: i, dof: "UZ", kind: Kind::OneWay });
                sups.push(Sup { id: format!("s{i}"), node: i, dof: "UY", kind: Kind::Friction { mu: 0.3, normal: None, source: Some(format!("rest{i}")) } });
                sups.push(gap(format!("g{i}+"), i, "UY", 1.0));
                sups.push(gap(format!("g{i}-"), i, "UY", -1.0));
                loads.push((i, "UZ", -15000.0));
                loads.push((i, "UY", if alternate && i % 2 == 0 { -fy } else { fy }));
            }
            out.push(Line { name: format!("shoes-on-rests-{n} fy{fy}{}", if alternate { "-alternate" } else { "-same" }), spans: n + 1, anchored_far: true, sups, loads });
        }
    }
    out
}

fn document(line: &Line, exact: bool) -> Value {
    let mut section = json!({"outside_diameter": q(0.27, "m"), "wall_thickness": q(0.009, "m")});
    let material = if exact {
        section["mill_tolerance"] = q(0.0, "m");
        section["corrosion_allowance"] = q(0.0, "m");
        json!({"id": "material:m", "constitutive_basis": "homogeneous_isotropic_E_nu_v1", "elastic_modulus": q(2.0e11, "Pa"), "poisson_ratio": q(0.3, "1"), "provenance": PROV})
    } else {
        json!({"id": "material:m", "elastic_modulus": q(2.0e11, "Pa"), "shear_modulus": q(2.0e11 / 2.6, "Pa"), "provenance": PROV})
    };
    let nodes: Vec<Value> = (0..=line.spans).map(|i| json!({"id": node_id(i), "position": {"x": SPAN * i as f64, "y": 0.0, "z": 0.0}, "provenance": PROV})).collect();
    let pipes: Vec<Value> = (0..line.spans).map(|i| json!({"id": format!("pipe:{i}"), "from": node_id(i), "to": node_id(i + 1), "section": section,
        "material": "material:m", "y_reference": {"x": 0.0, "y": 0.0, "z": 1.0}, "provenance": PROV})).collect();
    let mut supports = vec![json!({"id": "support:anchor-A", "node": "node:A", "family": "anchor", "restraints": ["UX", "UY", "UZ", "RX", "RY", "RZ"], "provenance": PROV})];
    if line.anchored_far {
        supports.push(json!({"id": "support:anchor-far", "node": node_id(line.spans), "family": "anchor", "restraints": ["UX", "UY", "UZ", "RX", "RY", "RZ"], "provenance": PROV}));
    }
    for s in &line.sups {
        let mut n = json!({"dof": s.dof, "initial_state": s.ordinary()});
        match &s.kind {
            Kind::Gap { sense, clearance } => {
                n["behavior"] = json!("gap");
                n["closes_when"] = json!(if *sense > 0.0 { "positive_displacement" } else { "negative_displacement" });
                n["gap"] = q(*clearance, "m");
            }
            Kind::OneWay => {
                n["behavior"] = json!("one_way");
                n["active_when"] = json!("positive_reaction");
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
        supports.push(json!({"id": format!("support:{}", s.id), "node": node_id(s.node), "family": "nonlinear", "restraints": [], "nonlinear": n, "provenance": PROV}));
    }
    let loads: Vec<Value> = line.loads.iter().enumerate().map(|(k, (node, dof, v))| json!({"id": format!("load:{k}"), "category": "concentrated_force",
        "target": {"type": "node", "node": node_id(*node)}, "direction": direction(dof), "magnitude": q(*v, "N"), "dimension": "force", "provenance": PROV})).collect();
    let mut case = json!({"id": CASE, "primitive_loads": loads, "provenance": PROV});
    if exact {
        case["pressure_regions"] = json!([]);
    }
    let mut model = json!({"schema_version": MODEL_SCHEMA_VERSION, "document_kind": "openpipestress.product_preview.model",
        "project": {"id": "project:shared-dof-lines", "units": {"length": "m", "force": "N", "angle": "rad", "pressure": "Pa", "stress": "Pa", "temperature": "degC"}},
        "analysis_status": {"mechanics": "ready_for_preview_diagnostics", "rule_check": "not_performed_user_rule_inputs_missing", "professional_acceptance": "not_provided"},
        "nodes": nodes, "pipe_segments": pipes, "materials": [material], "supports": supports, "components": [], "load_cases": [case], "combinations": []});
    if exact {
        model["pressure_contract"] = json!({"version": "3.0.0", "mode": "exact_pressure_v3", "shear_model": "euler_bernoulli"});
    }
    json!({"model": model, "materials": []})
}

fn direction(dof: &str) -> &'static str {
    match dof { "UX" => "global_x", "UY" => "global_y", "UZ" => "global_z", o => panic!("{o}") }
}

fn comp(dof: &str) -> &'static str {
    match dof { "UX" => "Fx", "UY" => "Fy", "UZ" => "Fz", o => panic!("{o}") }
}

fn nodal(dof: &str) -> &'static str {
    match dof { "UX" => "global_nodal_displacement_x", "UY" => "global_nodal_displacement_y", "UZ" => "global_nodal_displacement_z", o => panic!("{o}") }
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
    assert_eq!(found.len(), 1, "state {id}");
    found[0]["metadata"]["basis"].as_str().unwrap().split("final_state=").nth(1).unwrap().split(';').next().unwrap().to_string()
}

/// The findings for one solve (module docs); empty when sound.
fn judge(env: &Value, line: &Line) -> Vec<String> {
    let mut out = Vec::new();
    let applied = |node: usize, dof: &str| line.loads.iter().filter(|(n, d, _)| *n == node && *d == dof).map(|(_, _, v)| v).sum::<f64>();
    // The supports' total at a node and DOF: the element end forces at the node less the applied load.
    let total = |node: usize, dof: &str| {
        let mut sum = -applied(node, dof);
        if node < line.spans {
            sum += one(env, "element_global_end_force_v1", &format!("pipe:{node}"), Some(comp(dof)), Some("end_i"));
        }
        if node > 0 {
            sum += one(env, "element_global_end_force_v1", &format!("pipe:{}", node - 1), Some(comp(dof)), Some("end_j"));
        }
        sum
    };
    let u = |node: usize, dof: &str| one(env, nodal(dof), &node_id(node), None, None) / 1000.0;
    let scale = line.loads.iter().map(|(_, _, v)| v.abs()).fold(1.0, f64::max) * line.sups.len() as f64;
    let tol = 1e-8 * scale;
    let holds = |s: &Sup, st: &str| match s.kind { Kind::Friction { .. } => st == "sticking", _ => st == "active" };
    let normal = |s: &Sup, rec: &BTreeMap<String, f64>| match &s.kind {
        Kind::Friction { normal: Some(n), .. } => *n,
        Kind::Friction { source: Some(src), .. } => if state(env, src) == "active" { rec.get(src).copied().unwrap_or(0.0).max(0.0) } else { 0.0 },
        _ => 0.0,
    };
    let mut recovered: BTreeMap<String, f64> = BTreeMap::new();
    let places: Vec<(usize, &str)> = {
        let mut p: Vec<(usize, &str)> = line.sups.iter().map(|s| (s.node, s.dof)).collect();
        p.sort();
        p.dedup();
        // The rests (UZ) first, so that a derived normal reads its source's recovered force.
        p.sort_by_key(|(_, dof)| *dof != "UZ");
        p
    };
    for (node, dof) in places {
        let here: Vec<&Sup> = line.sups.iter().filter(|s| s.node == node && s.dof == dof).collect();
        let ud = u(node, dof);
        let mut sliding = 0.0;
        for s in &here {
            if let Kind::Friction { mu, .. } = s.kind {
                if state(env, &s.id) == "sliding" {
                    let f = if ud == 0.0 { 0.0 } else { -ud.signum() * mu * normal(s, &recovered) };
                    recovered.insert(s.id.clone(), f);
                    sliding += f;
                }
            }
        }
        let holders: Vec<&&Sup> = here.iter().filter(|s| holds(s, &state(env, &s.id))).collect();
        for s in &here {
            let st = state(env, &s.id);
            if st == "sliding" && matches!(s.kind, Kind::Friction { .. }) {
                continue;
            }
            let f = if holders.len() == 1 && holds(s, &st) {
                total(node, dof) - sliding
            } else if holders.len() > 1 && holds(s, &st) {
                one(env, "nonlinear_support_final_reaction", &format!("support:{}", s.id), None, None)
            } else {
                0.0
            };
            recovered.insert(s.id.clone(), f);
        }
        if holders.len() > 1 {
            let shares: f64 = holders.iter().map(|s| recovered[&s.id]).sum();
            if (shares - (total(node, dof) - sliding)).abs() > tol {
                out.push(format!("node {node} {dof}: coincident shares {shares} != remainder {}", total(node, dof) - sliding));
            }
        } else if holders.is_empty() && (total(node, dof) - sliding).abs() > tol {
            out.push(format!("node {node} {dof}: no holder, but the supports carry {} besides the sliding forces", total(node, dof) - sliding));
        }
    }
    for s in &line.sups {
        let st = state(env, &s.id);
        let f = recovered[&s.id];
        let ud = u(s.node, s.dof);
        let published = one(env, "nonlinear_support_final_reaction", &format!("support:{}", s.id), None, None);
        let action = one(env, "support_reaction_component_v2", &format!("support:{}", s.id), Some(comp(s.dof)), None);
        if (published - f).abs() > tol || published.to_bits() != action.to_bits() {
            out.push(format!("{}: published {published} / action {action} != recovered {f}", s.id));
        }
        let ok = match (&s.kind, st.as_str()) {
            (Kind::Gap { sense, clearance }, "active") => (sense * ud - clearance).abs() <= 1e-12 && sense * f <= tol,
            (Kind::Gap { sense, clearance }, "inactive") => sense * ud <= clearance + 1e-12 && f == 0.0,
            (Kind::OneWay, "active") => ud.abs() <= 1e-12 && f >= -tol,
            (Kind::OneWay, "inactive") => ud >= -1e-12 && f == 0.0,
            (Kind::Friction { mu, .. }, st) => {
                let c = mu * normal(s, &recovered);
                match st {
                    "inactive" => c <= tol && f == 0.0,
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
    // The published support loads balance the applied loads on every global direction.
    for dof in ["UX", "UY", "UZ"] {
        let mut sum: f64 = line.sups.iter().filter(|s| s.dof == dof).map(|s| one(env, "support_reaction_component_v2", &format!("support:{}", s.id), Some(comp(dof)), None)).sum();
        sum += one(env, "support_reaction_component_v2", "support:anchor-A", Some(comp(dof)), None);
        if line.anchored_far {
            sum += one(env, "support_reaction_component_v2", "support:anchor-far", Some(comp(dof)), None);
        }
        let applied_all: f64 = line.loads.iter().filter(|(_, d, _)| *d == dof).map(|(_, _, v)| v).sum();
        if (sum + applied_all).abs() > tol {
            out.push(format!("{dof}: published support loads {sum} do not balance the applied {applied_all}"));
        }
    }
    out
}

/// The pass count of each line from the ordinary start, recorded as it is at the change that
/// added this test, in the order (exact sparse, exact dense, pressure-free sparse, pressure-free
/// dense). Two lines walk after a repeat (guides-3-friction w8000-same: the repeat at pass 6,
/// settled at 9; shoes-on-rests-4 fy6000-same: the repeat at 6, settled at 10); every other line
/// settles in the simultaneous iteration. A change to any count is a change to see, not a failure
/// of the law: the test fails on it so that it is reviewed.
const PASSES: &[(&str, [u32; 4])] = &[
    ("guides-2 w20000-alternate", [2, 2, 2, 2]),
    ("guides-2 w8000-same", [2, 2, 2, 2]),
    ("guides-2-friction w20000-alternate", [2, 2, 2, 2]),
    ("guides-2-friction w8000-same", [3, 3, 3, 3]),
    ("guides-3 w20000-alternate", [2, 2, 2, 2]),
    ("guides-3 w8000-same", [2, 2, 2, 2]),
    ("guides-3-friction w20000-alternate", [3, 4, 3, 3]),
    ("guides-3-friction w8000-same", [9, 9, 9, 9]),
    ("guides-4 w20000-alternate", [2, 2, 2, 2]),
    ("guides-4 w8000-same", [2, 2, 2, 2]),
    ("guides-4-friction w20000-alternate", [3, 3, 3, 3]),
    ("guides-4-friction w8000-same", [5, 5, 5, 5]),
    ("guides-6 w20000-alternate", [2, 2, 2, 2]),
    ("guides-6 w8000-same", [2, 2, 2, 2]),
    ("guides-6-friction w20000-alternate", [3, 3, 3, 3]),
    ("guides-6-friction w8000-same", [5, 5, 5, 5]),
    ("line-stop-among-guides fx-600000 fy40000", [4, 4, 4, 4]),
    ("line-stop-among-guides fx100000 fy5000", [5, 5, 5, 5]),
    ("shoes-on-rests-2 fy30000-alternate", [3, 3, 3, 3]),
    ("shoes-on-rests-2 fy6000-same", [2, 2, 2, 2]),
    ("shoes-on-rests-3 fy30000-alternate", [4, 5, 4, 4]),
    ("shoes-on-rests-3 fy6000-same", [3, 3, 3, 3]),
    ("shoes-on-rests-4 fy30000-alternate", [4, 4, 4, 4]),
    ("shoes-on-rests-4 fy6000-same", [10, 10, 10, 10]),
];

#[test]
fn every_ordinary_line_solves_from_the_ordinary_start_with_every_row_right() {
    let mut failures = Vec::new();
    let mut passes: BTreeMap<String, Vec<f64>> = BTreeMap::new();
    for line in lines() {
        for exact in [true, false] {
            let doc = document(&line, exact);
            for mode in MODES {
                let at = format!("{} exact={exact} {mode:?}", line.name);
                let env = serde_json::to_value(run_linear_static_preview_value_with_mode(doc.clone(), mode).unwrap()).unwrap();
                if env["status"]["mechanics"] != "MECHANICS_SOLVED" {
                    let blocking: Vec<&Value> = env["diagnostics"].as_array().unwrap().iter().filter(|d| d["severity"] == "blocking").map(|d| &d["code"]).collect();
                    failures.push(format!("{at}: not solved {blocking:?}"));
                    continue;
                }
                for f in judge(&env, &line) {
                    failures.push(format!("{at}: {f}"));
                }
                passes.entry(line.name.clone()).or_default().push(one(&env, "nonlinear_support_active_set_iteration_count", "nonlinear_supports", None, None));
            }
        }
    }
    assert!(failures.is_empty(), "{} findings:\n{}", failures.len(), failures.join("\n"));
    // Why: On the ordinary route a line with no pressure contract takes the same passes as one with it.
    let columns = if cfg!(swbpipe_replay) { [0, 1, 2, 3] } else { [0, 1, 0, 1] };
    let recorded: BTreeMap<String, Vec<f64>> = PASSES.iter().map(|(name, p)| (name.to_string(), columns.iter().map(|&x| f64::from(p[x])).collect())).collect();
    assert_eq!(passes, recorded, "the pass counts changed from those recorded");
}
