//! The product's active-set iteration cap (`DEC_046_PRODUCT_PREVIEW_ACTIVE_SET_MAX_ITERATIONS`,
//! twelve; DEL-09-03 REQ-007), pinned at its boundary along each dimension a control could
//! depend on: for each case below, the model that settles at iteration twelve solves, and its
//! neighbour that needs thirteen is refused as not converged, in both solver modes.
//!
//! **The bar.** Every model is one straight bar along +X (two in the twin case): nodes n0 … nn at x = 0, 1, …, n m, one
//! member per span (OD 0.168 m, wall 0.007 m, E = 200 GPa, so k = EA/L ≈ 7.081·10⁸ N/m per span),
//! anchored at n0, with P = 1000 N along +X at the tip nn. The bar is collinear, so its axial
//! (UX) problem is uncoupled from its transverse ones; at each node i = 1 … n the degrees of
//! freedom a case does not use are held, and holding a node's UY (or UZ) and rotations uncouples
//! that node's transverse problem from the other nodes'.
//!
//! | Case | At each node i = 1 … n | Count | Route |
//! |---|---|---|---|
//! | gap chain | a gap on UX, closing positive, clearance c_i = 0.01·i(i+1)/2 mm, started closed; node 1 also has a one-way rest on UY under −100 N | n + 1 | pressure-free |
//! | one-way chain; lift-off chain | a one-way (or lift-off) support on UX bearing on a positive reaction, started active, under −10 N along X | n + 1 | pressure-free |
//! | shoe chain | a one-way (or lift-off) rest on UY bearing on a positive reaction, started active, under −40 N along Y; a friction support on UX, μ = 0.25, started sticking, its normal derived from the rest or entered as 40 N | n + 1 | pressure-free; derived one-way also exact |
//! | shoe chain with an idle support | as the shoe chain, and at node 1 a one-way support on UZ bearing on a positive reaction, started inactive, under +40 N along Z | n + 1 | pressure-free |
//! | easy case first | the shoe chain's document with a first case whose tip load is 5 N | 1, then n + 1 | pressure-free |
//! | twin shoe chains | the shoe chain, and an unconnected copy of it 2 m along +Y | n + 1 | pressure-free |
//!
//! With the cap of twelve, n = 11 settles at iteration 12 and n = 12 would need 13.
//!
//! **The gap chain.** While gaps 1…m are closed, node i sits at c_i, so span i is stretched by
//! Δ_i = c_i − c_{i−1} = 0.01·i mm. A closed gap i < m has reaction k(Δ_i − Δ_{i+1}) =
//! −k·0.01 mm ≈ −7081 N: it bears, and stays closed. The outermost closed gap m has reaction
//! kΔ_m − P ≈ 7081·m − 1000 N > 0: it would have to pull, so it opens. A gap that has opened
//! stays open: the nodes beyond gap m move by at most (i − m)·P/k ≈ 0.0014·(i − m) mm past c_m,
//! less than c_i − c_m = 0.005·(i − m)(i + m + 1) mm. So each iteration opens one gap, and
//! iteration n + 1 finds the free bar (u_i = i·P/k ≈ 0.0014·i mm < c_i) with no change. The
//! rest bears +100 N throughout; it makes the model more than gaps alone, so its result is
//! published for inspection rather than met by the gap-only final qualification (LIM-017).
//!
//! **The one-way and lift-off chains.** An engaged support stays engaged only on a reaction
//! strictly in its bearing sense, and a released one re-engages only on a displacement into it
//! (`classify_support_state`, nonlinear_supports). While supports 1…m bear, nodes 1…m sit at
//! x-displacement 0. A bearing support i < m carries only its node's holding load: R_i = +10 N,
//! strictly positive, so it stays engaged (without the holding loads it would carry exactly 0
//! and release at once). The outermost bearing support m carries what the released outboard
//! nodes pass to it: the tip load less their holding loads, R_m = −(P − (n − m + 1)·10) N,
//! negative while P > n·10 N: it would have to pull, so it releases. A released node does not
//! return: every span outboard of the last bearing support carries the tension
//! P − (n − j + 1)·10 N > 0, so every released node moves along +X, away from its support. So
//! each iteration releases one support, and iteration n + 1 finds every support released with
//! no change. For n = 11: every support inactive, with no reaction; the anchor carries
//! −(1000 − 110) = −890 N along X; node 1 moves 890/k ≈ 1.2569·10⁻³ mm and the tip
//! 10340/k ≈ 1.4602·10⁻² mm, along +X.
//!
//! **The shoe chain.** Each rest carries its own node's load, R = +40 N, and bears throughout,
//! so each shoe's normal is N = 40 N and its capacity μN = 10 N. In iteration 1 every shoe
//! sticks, so every node is held along X and the tip shoe alone carries T_n = −1000 N, beyond its
//! capacity: it slides, and every other shoe carries nothing and sticks. Once shoes n … m + 1
//! slide, each passes on its load less its capacity, so the outermost sticking shoe m carries
//! T_m = −(P − 10·(n − m)) N, beyond 10 N while m ≥ 1 because P > n·10 N: it slides. Each span
//! outboard of the last sticking shoe is in tension, so every sliding shoe moves along +X,
//! opposite its friction force, and stays sliding. So each iteration sets one more shoe sliding,
//! and iteration n + 1 finds no change. For n = 11: every shoe slides along +X with force
//! −μN = −10 N on N = 40 N (derived from, or equal to, its rest's +40 N); the anchor carries
//! −890 N along X; node 1 and the tip move as in the one-way chain. The route changes none of
//! this: the exact route solves the same Euler–Bernoulli bar.
//!
//! **The idle support** at node 1 starts released and is pushed away from its bearing side by
//! +40 N along Z; node 1's UZ is then free (its rotations held, n0's and n2's UZ held), so it
//! moves along +Z, never into the support, which stays released with no reaction and changes
//! no count. A friction support started sliding is not among the cases: a sliding start's first
//! iteration takes its direction from no previous iterate, so its count is not derived here
//! from statics alone.
//!
//! **The twin shoe chains** share no node, so each settles as the shoe chain does, in the same
//! iterations: each iteration changes one shoe in each bar, two in all, and the count stays
//! n + 1. A control that counts changed supports rather than iterations is told apart here.
//!
//! **The easy first case** puts 5 N at the tip, within the tip shoe's capacity: in iteration 1
//! every shoe sticks, the tip shoe carries −5 N and the others nothing, so nothing changes and
//! the case settles at iteration 1, with the anchor carrying nothing. Each case starts from the
//! entered states, so the second case is the shoe chain's. When the second case needs thirteen
//! iterations, the product refuses the whole document: no row of the first case is published
//! either (what the product does today; the refusal's assertions below hold it to that).
use open_pipe_stress_product_physics::{run_linear_static_preview_value_with_mode, PreviewSolverMode, MODEL_SCHEMA_VERSION};
use serde_json::{json, Value};

const MODES: [PreviewSolverMode; 2] = [PreviewSolverMode::SparseInteractive, PreviewSolverMode::DenseScrutiny];
const PROV: &str = "invented active-set cap boundary chain";
const CASE: &str = "case:tip";
const EASY: &str = "case:easy";

/// A one-way or a lift-off support: the two unilateral families.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Unilateral {
    OneWay,
    LiftOff,
}

/// How a shoe takes its normal.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Normal {
    Derived,
    Entered,
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum Family {
    Gaps,
    Unilateral(Unilateral),
    Shoes { rest: Unilateral, normal: Normal },
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum Route {
    PressureFree,
    Exact,
}

/// One boundary case of the module comment's table.
#[derive(Clone, Copy, Debug)]
struct Boundary {
    family: Family,
    route: Route,
    /// An uncoupled one-way support started inactive at node 1.
    idle: bool,
    /// An easy first load case ahead of the boundary case.
    easy_first: bool,
    /// A second, unconnected copy of the bar 2 m along +Y, its ids prefixed `b:` (nodes m0 … mn).
    twin: bool,
}

const fn case(family: Family) -> Boundary {
    Boundary { family, route: Route::PressureFree, idle: false, easy_first: false, twin: false }
}

const SHOES: Family = Family::Shoes { rest: Unilateral::OneWay, normal: Normal::Derived };

/// Every boundary case: family, route, starting state, load-case index and changes per iteration.
const CASES: [Boundary; 10] = [
    case(Family::Gaps),
    case(Family::Unilateral(Unilateral::OneWay)),
    case(Family::Unilateral(Unilateral::LiftOff)),
    case(SHOES),
    case(Family::Shoes { rest: Unilateral::OneWay, normal: Normal::Entered }),
    case(Family::Shoes { rest: Unilateral::LiftOff, normal: Normal::Derived }),
    Boundary { route: Route::Exact, ..case(SHOES) },
    Boundary { idle: true, ..case(SHOES) },
    Boundary { easy_first: true, ..case(SHOES) },
    Boundary { twin: true, ..case(SHOES) },
];

fn q(value: f64, unit: &str) -> Value {
    json!({"value": value, "unit": unit})
}

fn load(id: &str, node: &str, direction: &str, value: f64) -> Value {
    json!({"id": id, "category": "concentrated_force", "target": {"type": "node", "node": node}, "direction": direction,
        "magnitude": q(value, "N"), "dimension": "force", "provenance": PROV})
}

fn support(id: &str, node: &str, restraints: Value) -> Value {
    json!({"id": id, "node": node, "family": "anchor", "restraints": restraints, "provenance": PROV})
}

fn nonlinear(id: &str, node: &str, record: Value) -> Value {
    json!({"id": id, "node": node, "family": "nonlinear", "restraints": [], "nonlinear": record, "provenance": PROV})
}

fn unilateral(kind: Unilateral, dof: &str, seed: &str) -> Value {
    match kind {
        Unilateral::OneWay => json!({"behavior": "one_way", "dof": dof, "initial_state": seed, "active_when": "positive_reaction"}),
        Unilateral::LiftOff => json!({"behavior": "lift_off", "dof": dof, "initial_state": seed, "contact_when": "positive_reaction"}),
    }
}

/// The document of `spec` with `n` supports (gaps, unilateral supports or shoes) on the bar.
fn document(spec: Boundary, n: usize) -> Value {
    let exact = spec.route == Route::Exact;
    let nodes: Vec<Value> = (0..=n).map(|i| json!({"id": format!("n{i}"), "position": {"x": i as f64, "y": 0.0, "z": 0.0}, "provenance": PROV})).collect();
    let mut section = json!({"outside_diameter": q(0.168, "m"), "wall_thickness": q(0.007, "m")});
    if exact {
        section["mill_tolerance"] = q(0.0, "m");
        section["corrosion_allowance"] = q(0.0, "m");
    }
    let pipes: Vec<Value> = (1..=n)
        .map(|i| json!({"id": format!("p{i}"), "from": format!("n{}", i - 1), "to": format!("n{i}"), "section": section,
            "material": "m", "y_reference": {"x": 0.0, "y": 1.0, "z": 0.0}, "provenance": PROV}))
        .collect();
    let mut supports = vec![support("s:anchor", "n0", json!(["UX", "UY", "UZ", "RX", "RY", "RZ"]))];
    let mut held = Vec::new();
    for i in 1..=n {
        let node = format!("n{i}");
        match spec.family {
            Family::Gaps => {
                let restraints = if i == 1 { json!(["UZ", "RX", "RY", "RZ"]) } else { json!(["UY", "UZ", "RX", "RY", "RZ"]) };
                supports.push(support(&format!("s:hold{i}"), &node, restraints));
                let clearance = 0.01 * (i * (i + 1)) as f64 / 2.0;
                supports.push(nonlinear(&format!("s:gap{i}"), &node,
                    json!({"behavior": "gap", "dof": "UX", "initial_state": "active", "closes_when": "positive_displacement", "gap": q(clearance, "mm")})));
            }
            Family::Unilateral(kind) => {
                supports.push(support(&format!("s:hold{i}"), &node, json!(["UY", "UZ", "RX", "RY", "RZ"])));
                supports.push(nonlinear(&format!("s:stop{i}"), &node, unilateral(kind, "UX", "active")));
                held.push(load(&format!("load:hold{i}"), &node, "global_x", -10.0));
            }
            Family::Shoes { rest, normal } => {
                let restraints = if spec.idle && i == 1 { json!(["RX", "RY", "RZ"]) } else { json!(["UZ", "RX", "RY", "RZ"]) };
                supports.push(support(&format!("s:hold{i}"), &node, restraints));
                supports.push(nonlinear(&format!("s:rest{i}"), &node, unilateral(rest, "UY", "active")));
                let mut friction = json!({"behavior": "friction", "dof": "UX", "initial_state": "sticking", "friction_coefficient": q(0.25, "1")});
                match normal {
                    Normal::Derived => friction["normal_reaction_source"] = json!({"support_ref": format!("s:rest{i}"), "dof": "UY"}),
                    Normal::Entered => friction["normal_reaction"] = q(40.0, "N"),
                }
                supports.push(nonlinear(&format!("s:shoe{i}"), &node, friction));
                held.push(load(&format!("load:rest{i}"), &node, "global_y", -40.0));
            }
        }
    }
    if let Family::Gaps = spec.family {
        supports.push(nonlinear("s:rest1", "n1", unilateral(Unilateral::OneWay, "UY", "active")));
        held.push(load("load:rest1", "n1", "global_y", -100.0));
    }
    if spec.idle {
        supports.push(nonlinear("s:idle", "n1", unilateral(Unilateral::OneWay, "UZ", "inactive")));
        held.push(load("load:idle", "n1", "global_z", 40.0));
    }
    let tip = format!("n{n}");
    let load_case = |id: &str, tip_load: f64| {
        let mut loads = vec![load("load:tip", &tip, "global_x", tip_load)];
        loads.extend(held.iter().cloned());
        if id == EASY {
            for record in &mut loads {
                record["id"] = json!(format!("{}:easy", record["id"].as_str().unwrap()));
            }
        }
        let mut record = json!({"id": id, "primitive_loads": loads, "provenance": PROV});
        if exact {
            record["pressure_regions"] = json!([]);
        }
        record
    };
    let mut cases = Vec::new();
    if spec.easy_first {
        cases.push(load_case(EASY, 5.0));
    }
    cases.push(load_case(CASE, 1000.0));
    let material = if exact {
        json!({"id": "m", "constitutive_basis": "homogeneous_isotropic_E_nu_v1", "elastic_modulus": q(200e9, "Pa"), "poisson_ratio": q(0.3, "1"), "provenance": PROV})
    } else {
        json!({"id": "m", "elastic_modulus": q(200e9, "Pa"), "shear_modulus": q(77e9, "Pa"), "provenance": PROV})
    };
    let (mut nodes, mut pipes, mut supports, mut cases) = (nodes, pipes, supports, cases);
    if spec.twin {
        twin(&mut nodes, &mut pipes, &mut supports, &mut cases);
    }
    let mut model = json!({"schema_version": MODEL_SCHEMA_VERSION, "document_kind": "openpipestress.product_preview.model",
        "project": {"id": "project:cap-boundary", "units": {"length": "m", "force": "N", "angle": "rad", "pressure": "Pa", "stress": "Pa", "temperature": "degC"}},
        "analysis_status": {"mechanics": "ready_for_preview_diagnostics", "rule_check": "not_performed_user_rule_inputs_missing", "professional_acceptance": "not_provided"},
        "nodes": nodes, "pipe_segments": pipes, "materials": [material],
        "supports": supports, "components": [], "load_cases": cases, "combinations": []});
    if exact {
        model["pressure_contract"] = json!({"version": "3.0.0", "mode": "exact_pressure_v3", "shear_model": "euler_bernoulli"});
    }
    json!({"model": model, "materials": []})
}

/// Adds an unconnected copy of the bar 2 m along +Y: node nX becomes mX, every other id gains `b:`.
fn twin(nodes: &mut Vec<Value>, pipes: &mut Vec<Value>, supports: &mut Vec<Value>, cases: &mut [Value]) {
    let node = |id: &Value| json!(format!("m{}", &id.as_str().unwrap()[1..]));
    let prefixed = |id: &Value| json!(format!("b:{}", id.as_str().unwrap()));
    for mut copy in nodes.clone() {
        copy["id"] = node(&copy["id"]);
        copy["position"]["y"] = json!(2.0);
        nodes.push(copy);
    }
    for mut copy in pipes.clone() {
        (copy["id"], copy["from"], copy["to"]) = (prefixed(&copy["id"]), node(&copy["from"]), node(&copy["to"]));
        pipes.push(copy);
    }
    for mut copy in supports.clone() {
        (copy["id"], copy["node"]) = (prefixed(&copy["id"]), node(&copy["node"]));
        if copy["nonlinear"]["normal_reaction_source"].is_object() {
            copy["nonlinear"]["normal_reaction_source"]["support_ref"] = prefixed(&copy["nonlinear"]["normal_reaction_source"]["support_ref"]);
        }
        supports.push(copy);
    }
    for case in cases.iter_mut() {
        let loads = case["primitive_loads"].as_array_mut().unwrap();
        for mut copy in loads.clone() {
            (copy["id"], copy["target"]["node"]) = (prefixed(&copy["id"]), node(&copy["target"]["node"]));
            loads.push(copy);
        }
    }
}

fn solve(document: &Value, mode: PreviewSolverMode) -> Value {
    serde_json::to_value(run_linear_static_preview_value_with_mode(document.clone(), mode).expect("the entry accepts the document")).unwrap()
}

fn blocking(envelope: &Value) -> Vec<String> {
    let mut codes: Vec<String> = envelope["diagnostics"].as_array().unwrap().iter()
        .filter(|d| d["severity"] == "blocking").map(|d| d["code"].as_str().unwrap().to_string()).collect();
    codes.sort_unstable();
    codes
}

/// The rows of `kind` for `entity` in `load_case`, of `component` where given, on the full section.
fn rows<'a>(envelope: &'a Value, load_case: &str, kind: &str, entity: Option<&str>, component: Option<&str>) -> Vec<&'a Value> {
    envelope["results"].as_array().unwrap().iter().filter(|r| {
        r["kind"] == kind && entity.is_none_or(|e| r["entity_ref"] == e)
            && r["basis_ref"]["ref_type"] == "load_case" && r["basis_ref"]["ref_id"] == load_case
            && !r["metadata"]["basis"].as_str().unwrap_or("").contains("section_basis=reduced_section")
            && component.is_none_or(|c| r["metadata"]["component"] == c)
    }).collect()
}

fn row(envelope: &Value, load_case: &str, kind: &str, entity: &str, component: Option<&str>) -> f64 {
    let found = rows(envelope, load_case, kind, Some(entity), component);
    assert_eq!(found.len(), 1, "{load_case} {kind} {entity} {component:?}: {} rows", found.len());
    found[0]["value"].as_f64().unwrap()
}

fn state(envelope: &Value, load_case: &str, support: &str) -> String {
    let found = rows(envelope, load_case, "nonlinear_support_active_set_state_code", Some(support), None);
    assert_eq!(found.len(), 1, "{load_case} {support}: state rows");
    found[0]["metadata"]["basis"].as_str().unwrap().split("final_state=").nth(1).unwrap().split(';').next().unwrap().trim().to_string()
}

fn iterations(envelope: &Value, load_case: &str) -> f64 {
    let found = rows(envelope, load_case, "nonlinear_support_active_set_iteration_count", None, None);
    assert_eq!(found.len(), 1, "{load_case}: iteration count rows");
    found[0]["value"].as_f64().unwrap()
}

fn close(actual: f64, expected: f64, what: &str) {
    assert!((actual - expected).abs() <= 1e-9 * expected.abs().max(1.0), "{what}: {actual} against {expected}");
}

/// The settled state of `spec` with eleven supports, as the module comment derives it.
fn assert_settled_at_twelve(envelope: &Value, spec: Boundary, at: &str) {
    assert_eq!(envelope["status"]["mechanics"], "MECHANICS_SOLVED", "{at}: {:?}", blocking(envelope));
    assert_eq!(iterations(envelope, CASE), 12.0, "{at}");
    let reaction = "support_reaction_component_v2";
    match spec.family {
        Family::Gaps => {
            for i in 1..=11 {
                assert_eq!(state(envelope, CASE, &format!("s:gap{i}")), "inactive", "{at} gap {i}");
            }
            assert_eq!(state(envelope, CASE, "s:rest1"), "active", "{at}");
        }
        Family::Unilateral(_) => {
            for i in 1..=11 {
                let stop = format!("s:stop{i}");
                assert_eq!(state(envelope, CASE, &stop), "inactive", "{at} {stop}");
                assert_eq!(row(envelope, CASE, "nonlinear_support_final_reaction", &stop, None), 0.0, "{at} {stop} reaction");
                assert!(row(envelope, CASE, "nonlinear_support_final_displacement", &stop, None) > 0.0, "{at} {stop} moves along +X");
            }
            close(row(envelope, CASE, reaction, "s:anchor", Some("Fx")), -890.0, &format!("{at} anchor Fx"));
        }
        Family::Shoes { normal, .. } => {
            let normal_kind = match normal {
                Normal::Derived => "nonlinear_support_friction_normal_reaction_derived",
                Normal::Entered => "nonlinear_support_friction_normal_reaction_input",
            };
            let bars: &[&str] = if spec.twin { &["", "b:"] } else { &[""] };
            for (bar, i) in bars.iter().flat_map(|bar| (1..=11).map(move |i| (bar, i))) {
                let (rest, shoe) = (format!("{bar}s:rest{i}"), format!("{bar}s:shoe{i}"));
                assert_eq!(state(envelope, CASE, &rest), "active", "{at} {rest}");
                close(row(envelope, CASE, reaction, &rest, Some("Fy")), 40.0, &format!("{at} {rest} Fy"));
                assert_eq!(state(envelope, CASE, &shoe), "sliding", "{at} {shoe}");
                close(row(envelope, CASE, normal_kind, &shoe, None), 40.0, &format!("{at} {shoe} N"));
                close(row(envelope, CASE, reaction, &shoe, Some("Fx")), -10.0, &format!("{at} {shoe} Fx"));
                assert!(row(envelope, CASE, "nonlinear_support_final_displacement", &shoe, None) > 0.0, "{at} {shoe} slips along +X");
            }
            for bar in bars {
                close(row(envelope, CASE, reaction, &format!("{bar}s:anchor"), Some("Fx")), -890.0, &format!("{at} {bar}anchor Fx"));
            }
        }
    }
    if spec.idle {
        assert_eq!(state(envelope, CASE, "s:idle"), "inactive", "{at} idle");
        assert_eq!(row(envelope, CASE, "nonlinear_support_final_reaction", "s:idle", None), 0.0, "{at} idle reaction");
        assert!(row(envelope, CASE, "nonlinear_support_final_displacement", "s:idle", None) > 0.0, "{at} idle moves along +Z");
    }
    if spec.easy_first {
        assert_eq!(iterations(envelope, EASY), 1.0, "{at} easy case");
        for i in 1..=11 {
            let shoe = format!("s:shoe{i}");
            assert_eq!(state(envelope, EASY, &shoe), "sticking", "{at} easy {shoe}");
            close(row(envelope, EASY, reaction, &shoe, Some("Fx")), if i == 11 { -5.0 } else { 0.0 }, &format!("{at} easy {shoe} Fx"));
        }
        close(row(envelope, EASY, reaction, "s:anchor", Some("Fx")), 0.0, &format!("{at} easy anchor Fx"));
    }
}

/// The refusal at the cap: not converged after twelve iterations, and no result row.
fn assert_refused_at_the_cap(envelope: &Value, at: &str) {
    assert_eq!(envelope["status"]["mechanics"], "MODEL_INCOMPLETE", "{at}");
    assert_eq!(blocking(envelope), ["NONLINEAR_SUPPORT_NONCONVERGENCE", "SOLVER_SYSTEM_BLOCKED"], "{at}");
    let message = envelope["diagnostics"].as_array().unwrap().iter()
        .find(|d| d["code"] == "NONLINEAR_SUPPORT_NONCONVERGENCE").unwrap()["message"].as_str().unwrap().to_string();
    assert!(message.contains("did not converge after 12 iterations"), "{at}: {message}");
    assert!(envelope["results"].as_array().unwrap().is_empty(), "{at}");
}

/// Runs `check` on every case and mode, and fails naming every case and mode that failed.
fn each_case(n: usize, check: fn(&Value, Boundary, &str)) {
    let mut failed = Vec::new();
    for spec in CASES {
        let document = document(spec, n);
        for mode in MODES {
            let at = format!("{spec:?} {mode:?}");
            let envelope = solve(&document, mode);
            if std::panic::catch_unwind(|| check(&envelope, spec, &at)).is_err() {
                failed.push(at);
            }
        }
    }
    assert!(failed.is_empty(), "{} of {} failed:\n{}", failed.len(), CASES.len() * MODES.len(), failed.join("\n"));
}

#[test]
fn every_boundary_model_that_settles_at_iteration_twelve_solves() {
    each_case(11, assert_settled_at_twelve);
}

#[test]
fn every_boundary_model_that_needs_iteration_thirteen_is_refused_as_not_converged() {
    each_case(12, |envelope, _, at| assert_refused_at_the_cap(envelope, at));
}

