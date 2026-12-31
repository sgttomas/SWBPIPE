//! W-16 slice a, stage 1 (DEL-04-03 Design `pf-imposed-displacement.md` §5):
//! support-targeted primitives on the exact route and in pressure-free replay.
//!
//! The nozzle movement is read from the frozen references in
//! `validation/references/w16_imposed_motion/references.json` (a six-redundant
//! force method in exact rationals with an independent direct-stiffness
//! cross-check; see that package's README), pinned to the hash recorded in its
//! SHA256SUMS. Nothing here derives an expectation from product code. Model
//! inputs are invented.
//!
//! - The oracle: motion alone, thermal alone and both together, on PF (support
//!   primitive loads) and on the exact route (EX, `boundary_motion`, Euler-
//!   Bernoulli), both solver modes; then PF against EX row for row.
//! - Every refusal of the design's §3, the load/reference-state refusal, the retained sub-route's
//!   decline, and the allowed cases.
//! - Linear combination, subtraction and range envelope with motion cases.
//!
//! Criterion (DEC-024/DEC-026, unchanged): |obs - exp| <= 1e-9 |exp|; an
//! exactly zero expectation uses 1e-9 times the case's frozen zero scale of its
//! family.
use open_pipe_stress_product_physics::self_weight::{generate_self_weight_operations, SelfWeightGravity, SelfWeightRequest};
use open_pipe_stress_product_physics::{
    run_linear_static_preview, run_linear_static_preview_value_with_mode,
    LinearStaticPreviewRequest, PreviewModel, PreviewSolverMode,
};
use serde_json::{json, Value};
use sha2::{Digest, Sha256};

const REFERENCES: &str = include_str!("../../../reference/validation/references/w16_imposed_motion/references.json");
const SUMS: &str = include_str!("../../../reference/validation/references/w16_imposed_motion/SHA256SUMS");
const MODES: [PreviewSolverMode; 2] = [PreviewSolverMode::SparseInteractive, PreviewSolverMode::DenseScrutiny];
const RELATIVE: f64 = 1.0e-9;
const PROV: &str = "w16 invented benchmark input; not library, component, material-catalog or code data";
const CASE: &str = "case:w16";
const EX_SEMANTICS: &str = "openpipestress.result_semantics/0.3.0/pressure-3";
const STATE_CONTRACT: &str = "openpipestress.load_reference_state/1.0.0";
const REFERENCE: &str = "reference:installed";
const MOTION: &str = "W16-MOTION";
const THERMAL: &str = "W16-THERMAL";
const BOTH: &str = "W16-MOTION-THERMAL";

#[derive(Clone, Copy, PartialEq, Debug)]
enum Route {
    Primitive,
    Exact,
}

// ------------------------------------------------------------------ references
fn refs() -> Value {
    serde_json::from_str(REFERENCES).expect("references.json parses")
}
fn case_ref(id: &str) -> Value {
    refs()["cases"].as_array().unwrap().iter().find(|c| c["id"] == id).unwrap_or_else(|| panic!("no case {id}")).clone()
}
fn exact_rational(v: &Value) -> f64 {
    v["value"].as_f64().unwrap_or_else(|| panic!("not a value record: {v}"))
}
fn input_f64(text: &Value) -> f64 {
    let s = text.as_str().unwrap_or_else(|| panic!("input text {text}"));
    match s.split_once('/') {
        Some((p, q)) => p.parse::<f64>().unwrap() / q.parse::<f64>().unwrap(),
        None => s.parse().unwrap(),
    }
}

#[test]
fn references_are_the_frozen_bytes() {
    let digest: String = Sha256::digest(REFERENCES.as_bytes()).iter().map(|b| format!("{b:02x}")).collect();
    let line = SUMS.lines().find(|l| l.ends_with("  references.json")).expect("SHA256SUMS lists references.json");
    assert_eq!(&line[..64], digest, "the references must equal the frozen bytes");
    let doc = refs();
    assert!(doc["crosscheck"].as_array().unwrap().iter().all(|c| c["agrees"] == true));
    assert_eq!(doc["cases"].as_array().unwrap().len(), 3);
}

// ------------------------------------------------------------------ comparison
fn tolerance(expected: f64, zero_scale: f64) -> f64 {
    RELATIVE * if expected == 0.0 { zero_scale.abs() } else { expected.abs() }
}
fn close(observed: f64, expected: f64, zero_scale: f64, what: &str) {
    let tol = tolerance(expected, zero_scale);
    assert!(
        observed.is_finite() && (observed - expected).abs() <= tol,
        "{what}: observed {observed:.17e} expected {expected:.17e} tolerance {tol:.3e}"
    );
}

fn rows(out: &Value) -> &Vec<Value> {
    out["results"].as_array().expect("results")
}

/// One published row: (value, unit) in the reference's SI unit (displacements
/// are published in mm). `basis` is ("load_case" | "combination", id).
fn observed(out: &Value, basis: (&str, &str), r: &Value) -> f64 {
    let (entity, component, unit) = (r["entity"].as_str().unwrap(), r["component"].as_str().unwrap(), r["unit"].as_str().unwrap());
    let find = |kind: &str, component: &str, location: Option<&str>| -> (f64, String) {
        let found: Vec<&Value> = rows(out)
            .iter()
            .filter(|row| {
                row["kind"] == kind
                    && row["entity_ref"] == entity
                    && row["basis_ref"]["ref_type"] == basis.0
                    && row["basis_ref"]["ref_id"] == basis.1
                    && row["metadata"]["component"] == component
                    && location.is_none_or(|l| row["metadata"]["location"] == l)
            })
            .collect();
        assert_eq!(found.len(), 1, "one row {kind} {entity} {component} {location:?} on {basis:?}");
        (found[0]["value"].as_f64().unwrap(), found[0]["unit"].as_str().unwrap().to_string())
    };
    match r["quantity"].as_str().unwrap() {
        "support_reaction" => {
            let (v, u) = find("support_reaction_component_v2", component, None);
            assert_eq!(u, unit);
            v
        }
        "nodal_motion" => {
            let axis = &component[1..];
            if component.starts_with('u') {
                let (v, u) = find(&format!("global_nodal_displacement_{axis}"), &format!("nodal_displacement_{axis}"), None);
                assert_eq!(u, "mm");
                v / 1000.0
            } else {
                let (v, u) = find(&format!("global_nodal_rotation_{axis}"), &format!("nodal_rotation_{axis}"), None);
                assert_eq!(u, unit);
                v
            }
        }
        "section_action" => {
            let (location, sign) = match r["station"].as_str().unwrap() {
                "0" => ("end_i", -1.0),
                "1/4" => ("quarter_1", 1.0),
                "1/2" => ("midspan", 1.0),
                "3/4" => ("quarter_3", 1.0),
                "1" => ("end_j", 1.0),
                s => panic!("station {s}"),
            };
            let (v, u) = find(&format!("element_local_{component}"), component, Some(location));
            assert_eq!(u, unit);
            sign * v
        }
        q => panic!("quantity {q}"),
    }
}

fn zero_scale(reference: &Value, unit: &str) -> f64 {
    let family = match unit {
        "N" => "force",
        "N*m" => "moment",
        "m" => "translation",
        "rad" => "rotation",
        other => panic!("unit {other}"),
    };
    exact_rational(&reference["zero_scales"][family])
}

fn label(r: &Value) -> String {
    format!("{} {} {} {}", r["quantity"].as_str().unwrap(), r["entity"].as_str().unwrap(), r["station"].as_str().unwrap_or(""), r["component"].as_str().unwrap())
}

/// Every frozen row of `reference`, with `expected` mapping a row to its
/// expectation (the frozen value by default). Returns the row count, the
/// largest relative error (nonzero rows) and the largest |obs|/zero_scale
/// (zero rows).
fn compare_with(out: &Value, reference: &Value, basis: (&str, &str), what: &str, expected: impl Fn(&Value) -> f64) -> (usize, f64, f64) {
    let (mut count, mut rel, mut zero) = (0, 0.0f64, 0.0f64);
    for r in reference["rows"].as_array().unwrap() {
        let zs = zero_scale(reference, r["unit"].as_str().unwrap());
        let (o, e) = (observed(out, basis, r), expected(r));
        close(o, e, zs, &format!("{what} {}", label(r)));
        if e == 0.0 { zero = zero.max((o / zs).abs()) } else { rel = rel.max(((o - e) / e).abs()) }
        count += 1;
    }
    (count, rel, zero)
}
fn compare(out: &Value, reference: &Value, basis: (&str, &str), what: &str) -> (usize, f64, f64) {
    compare_with(out, reference, basis, what, exact_rational)
}

// ------------------------------------------------------------------ model authoring
struct Inputs {
    nodes: Vec<(String, [f64; 3])>,
    pipes: Vec<(String, String, String, [f64; 3])>,
    supports: Vec<(String, String, Vec<String>)>,
    od: f64,
    wall: f64,
    e: f64,
    g: f64,
    nu: f64,
    /// (dof, value, unit) at `support:d`.
    motion: Vec<(String, f64, String)>,
    alpha: f64,
    delta_t: f64,
}

fn inputs() -> Inputs {
    let reference = case_ref(BOTH);
    let i = &reference["inputs"];
    let g = &i["geometry"];
    let s = &i["section"];
    let vec3 = |v: &Value| -> [f64; 3] {
        let a = v.as_array().unwrap();
        [a[0].as_f64().unwrap(), a[1].as_f64().unwrap(), a[2].as_f64().unwrap()]
    };
    Inputs {
        nodes: g["nodes"].as_object().unwrap().iter().map(|(k, v)| (k.clone(), vec3(v))).collect(),
        pipes: g["pipes"].as_object().unwrap().iter()
            .map(|(k, v)| (k.clone(), v["from"].as_str().unwrap().into(), v["to"].as_str().unwrap().into(), vec3(&v["y_reference"])))
            .collect(),
        supports: g["supports"].as_object().unwrap().iter()
            .map(|(k, v)| (k.clone(), v["node"].as_str().unwrap().into(), v["restraints"].as_array().unwrap().iter().map(|r| r.as_str().unwrap().into()).collect()))
            .collect(),
        od: input_f64(&s["outside_diameter_m"]),
        wall: input_f64(&s["wall_thickness_m"]),
        e: input_f64(&s["elastic_modulus_Pa"]),
        g: input_f64(&s["shear_modulus_Pa_preview_route"]),
        nu: input_f64(&s["poisson_ratio_exact_route"]),
        motion: i["support_motion"]["dofs"].as_array().unwrap().iter()
            .map(|d| (d["dof"].as_str().unwrap().into(), input_f64(&d["value"]), d["unit"].as_str().unwrap().into()))
            .collect(),
        alpha: input_f64(&i["thermal"]["alpha_per_K"]),
        delta_t: input_f64(&i["thermal"]["delta_T_K"]),
    }
}

fn qv(value: f64, unit: &str) -> Value {
    json!({"value": value, "unit": unit})
}

fn dimension(dof: &str) -> &'static str {
    if dof.starts_with('U') {
        "displacement"
    } else {
        "rotation"
    }
}

/// One support-targeted primitive (the desktop's wire shape).
fn motion_load(id: &str, support: &str, dof: &str, value: f64, unit: &str) -> Value {
    json!({"id": id, "category": "imposed_displacement", "target": {"type": "support", "support": support, "dof": dof},
        "direction": dof, "magnitude": qv(value, unit), "dimension": dimension(dof), "provenance": PROV})
}
fn motion_loads(i: &Inputs) -> Vec<Value> {
    i.motion.iter().map(|(dof, v, u)| motion_load(&format!("motion:{dof}"), "support:d", dof, *v, u)).collect()
}
fn thermal_loads(i: &Inputs) -> Vec<Value> {
    i.pipes.iter().map(|(id, ..)| json!({"id": format!("thermal:{id}"), "category": "thermal", "target": {"type": "element", "pipe": id},
        "direction": "global_x", "magnitude": qv(i.delta_t, "degC"), "dimension": "temperature_interval", "provenance": PROV})).collect()
}
fn force_load(id: &str, node: &str, direction: &str, value: f64) -> Value {
    json!({"id": id, "category": "concentrated_force", "target": {"type": "node", "node": node}, "direction": direction,
        "magnitude": qv(value, "N"), "dimension": "force", "provenance": PROV})
}
fn case(id: &str, loads: Vec<Value>) -> Value {
    json!({"id": id, "primitive_loads": loads, "provenance": PROV})
}

fn pf_document(i: &Inputs, cases: Vec<Value>, combinations: Vec<Value>, density: Option<f64>) -> Value {
    let nodes: Vec<Value> = i.nodes.iter().map(|(id, p)| json!({"id": id, "position": {"x": p[0], "y": p[1], "z": p[2]}, "provenance": PROV})).collect();
    let pipes: Vec<Value> = i.pipes.iter().map(|(id, from, to, y)| {
        let mut section = json!({"outside_diameter": qv(i.od, "m"), "wall_thickness": qv(i.wall, "m")});
        if let Some(rho) = density {
            section["material_density"] = qv(rho, "kg/m^3");
        }
        json!({"id": id, "from": from, "to": to, "section": section, "material": "material:w16",
            "y_reference": {"x": y[0], "y": y[1], "z": y[2]}, "provenance": PROV})
    }).collect();
    let supports: Vec<Value> = i.supports.iter().map(|(id, node, r)| json!({"id": id, "node": node, "family": "anchor", "restraints": r, "provenance": PROV})).collect();
    json!({"model": {"schema_version": "0.9.0", "document_kind": "openpipestress.product_preview.model",
        "project": {"id": "project:w16", "units": {"length": "m", "force": "N", "angle": "rad", "pressure": "Pa", "stress": "Pa", "temperature": "degC"}},
        "analysis_status": {"mechanics": "ready_for_preview_diagnostics", "rule_check": "not_performed_user_rule_inputs_missing", "professional_acceptance": "not_provided"},
        "nodes": nodes, "pipe_segments": pipes, "supports": supports, "components": [],
        "materials": [{"id": "material:w16", "elastic_modulus": qv(i.e, "Pa"), "shear_modulus": qv(i.g, "Pa"),
            "thermal_expansion_coefficient": qv(i.alpha, "1/degC"), "provenance": PROV}],
        "load_cases": cases, "combinations": combinations},
        "materials": []})
}

/// The PF request of one reference case.
fn pf_request(i: &Inputs, motion: bool, thermal: bool) -> Value {
    let mut loads = Vec::new();
    if motion {
        loads.extend(motion_loads(i));
    }
    if thermal {
        loads.extend(thermal_loads(i));
    }
    pf_document(i, vec![case(CASE, loads)], vec![], None)
}

/// The EX request of one reference case: `3.0.0/exact_pressure_v3` with
/// `shear_model: euler_bernoulli` and the load/reference-state group; the
/// motion is `boundary_motion` on `support:d`. `loads` are stored primitives
/// (listed as sources unless `unlisted`).
fn ex_request(i: &Inputs, motion: bool, thermal: bool, loads: Vec<Value>, unlisted: bool) -> Value {
    let mut wire = pf_document(i, vec![], vec![], None);
    let m = &mut wire["model"];
    m["pressure_contract"] = json!({"version": "3.0.0", "mode": "exact_pressure_v3", "shear_model": "euler_bernoulli"});
    for pipe in m["pipe_segments"].as_array_mut().unwrap() {
        pipe["section"]["corrosion_allowance"] = qv(0.0, "m");
    }
    m["materials"] = json!([{"id": "material:w16", "constitutive_basis": "homogeneous_isotropic_E_nu_v1",
        "elastic_modulus": qv(i.e, "Pa"), "poisson_ratio": qv(i.nu, "1"), "provenance": PROV}]);
    let element_states: Vec<Value> = i.pipes.iter().map(|(id, ..)| {
        let thermal_state = if thermal {
            json!({"kind": "constant_alpha_interval", "coefficient": qv(i.alpha, "1/K"), "temperature_change": qv(i.delta_t, "K"),
                "coefficient_meaning": "engineering_interval", "provenance": PROV})
        } else {
            json!({"kind": "unchanged_reference", "provenance": PROV})
        };
        json!({"pipe_ref": id, "material_selection": {"kind": "explicit_base_properties", "material_ref": "material:w16",
            "applicability_reference": "invented analytical basis declared applicable to this member"}, "thermal_state": thermal_state})
    }).collect();
    let support_states: Vec<Value> = i.supports.iter().map(|(id, ..)| {
        let mut state = json!({"support_ref": id, "participation": {"kind": "active_model_device"}});
        if motion && id == "support:d" {
            state["boundary_motion"] = json!(i.motion.iter().map(|(dof, v, u)| json!({"dof": dof, "value": qv(*v, u), "meaning": "absolute_reference_displacement"})).collect::<Vec<_>>());
        }
        state
    }).collect();
    let members: Vec<Value> = i.pipes.iter().map(|(id, ..)| json!({"pipe_ref": id, "basis": {"kind": "direct_strain_reference"}, "fit": {"kind": "none"}, "provenance": PROV})).collect();
    m["reference_configurations"] = json!([{"id": REFERENCE, "label": "Installed reference", "geometry_ref": {"kind": "authored_model_geometry"},
        "member_references": members, "provenance": PROV}]);
    let sources: Vec<Value> = if unlisted { vec![] } else { loads.iter().map(|l| json!({"source_ref": l["id"], "factor": 1.0})).collect() };
    m["load_cases"] = json!([{"id": CASE, "pressure_regions": [], "primitive_loads": loads,
        "analysis_state": {"contract": STATE_CONTRACT, "reference_configuration_ref": REFERENCE,
            "element_states": element_states, "support_states": support_states, "load_sources": sources,
            "history": {"kind": "independent_equilibrium"}, "provenance": PROV},
        "provenance": PROV}]);
    wire
}

// ------------------------------------------------------------------ running
fn run(wire: &Value, mode: PreviewSolverMode) -> Value {
    let out = run_linear_static_preview_value_with_mode(wire.clone(), mode).unwrap_or_else(|e| panic!("typed boundary rejected the request: {e}"));
    serde_json::to_value(out).unwrap()
}
fn blocking(out: &Value) -> Vec<String> {
    out["diagnostics"].as_array().unwrap().iter()
        .filter(|d| d["severity"] == "blocking" || d["severity"] == "failure")
        .map(|d| format!("{}: {}", d["code"].as_str().unwrap(), d["message"].as_str().unwrap()))
        .collect()
}
fn codes(out: &Value) -> Vec<String> {
    out["diagnostics"].as_array().unwrap().iter().map(|d| d["code"].as_str().unwrap().to_string()).collect()
}
fn solved(wire: &Value, _route: Route, mode: PreviewSolverMode, what: &str) -> Value {
    let out = run(wire, mode);
    assert_eq!(out["status"]["mechanics"], "MECHANICS_SOLVED", "{what}: not solved; blocking {:?}", blocking(&out));
    assert!(blocking(&out).is_empty(), "{what}: blocking {:?}", blocking(&out));
    assert_eq!(out["producer"]["semantic_contract_id"], EX_SEMANTICS, "{what}");
    assert!(!codes(&out).iter().any(|c| c.contains("IMPOSED_DISPLACEMENT")), "{what}: an imposed-displacement diagnostic on an admitted case");
    out
}
/// A refused request: the whole document is withheld (`results: []`) with the
/// named blocking code. Returns the matching diagnostics.
fn refused(wire: &Value, code: &str, what: &str) -> Vec<Value> {
    let mut found = Vec::new();
    let checks = LinearStaticPreviewRequest::solve_input_checks_value(wire.clone()).unwrap().findings();
    for mode in MODES {
        let out = run(wire, mode);
        assert_eq!(out["status"]["mechanics"], "MODEL_INCOMPLETE", "{what}");
        assert!(rows(&out).is_empty(), "{what}: a refused document publishes no rows");
        found = out["diagnostics"].as_array().unwrap().iter().filter(|d| d["code"] == code).cloned().collect();
        assert!(!found.is_empty(), "{what}: expected {code}, got {:?}", codes(&out));
        assert!(found.iter().all(|d| d["severity"] == "blocking"), "{what}");
        for refusal in &found {
            assert!(checks.iter().any(|d| d.code == code && d.severity == "blocking"
                && json!(d.affected_refs) == refusal["affected_refs"]), "{what}: {checks:?}");
        }
    }
    found
}

fn route_name(route: Route) -> &'static str {
    if route == Route::Primitive { "primitive" } else { "boundary_motion" }
}

fn oracle_case(id: &str, route: Route) -> Vec<Value> {
    let i = inputs();
    let reference = case_ref(id);
    let (motion, thermal) = (id != THERMAL, id != MOTION);
    let wire = match route {
        Route::Primitive => pf_request(&i, motion, thermal),
        Route::Exact => ex_request(&i, motion, thermal, vec![], false),
    };
    MODES.iter().map(|&mode| {
        let what = format!("{id} {} {}", route_name(route), mode.as_str());
        let out = solved(&wire, route, mode, &what);
        let (n, rel, zero) = compare(&out, &reference, ("load_case", CASE), &what);
        println!("W16 {what}: {n} rows; max relative error {rel:.3e}; max |zero row|/scale {zero:.3e}");
        out
    }).collect()
}

// ------------------------------------------------------------------ oracle and parity
#[test]
fn nozzle_movement_on_the_pressure_free_route() {
    oracle_case(MOTION, Route::Primitive);
}

#[test]
fn thermal_alone_on_the_pressure_free_route() {
    oracle_case(THERMAL, Route::Primitive);
}

#[test]
fn nozzle_movement_and_thermal_together_on_the_pressure_free_route() {
    oracle_case(BOTH, Route::Primitive);
}

#[test]
fn route_parity_with_exact_boundary_motion() {
    for id in [MOTION, THERMAL, BOTH] {
        let reference = case_ref(id);
        let primitive = oracle_case(id, Route::Primitive);
        let ex = oracle_case(id, Route::Exact);
        for (k, mode) in MODES.iter().enumerate() {
            let (n, rel, zero) = compare_with(&primitive[k], &reference, ("load_case", CASE), &format!("{id} parity {}", mode.as_str()),
                |r| observed(&ex[k], ("load_case", CASE), r));
            println!("W16 {id} primitive-boundary parity {}: {n} rows; max relative difference {rel:.3e}; max |zero row|/scale {zero:.3e}", mode.as_str());
        }
    }
}

// ------------------------------------------------------------------ refusals
fn with_supports(mut wire: Value, extra: Vec<Value>) -> Value {
    wire["model"]["supports"].as_array_mut().unwrap().extend(extra);
    wire
}
fn one_case(loads: Vec<Value>) -> Value {
    pf_document(&inputs(), vec![case(CASE, loads)], vec![], None)
}

#[test]
fn unknown_support_is_refused() {
    let d = refused(&one_case(vec![motion_load("m", "support:zz", "UX", 0.001, "m")]), "IMPOSED_DISPLACEMENT_SUPPORT_UNKNOWN", "unknown");
    assert_eq!(d[0]["affected_refs"], json!(["m", CASE, "support:zz"]));
}

#[test]
fn a_constant_effort_target_is_refused_and_a_spring_base_moves() {
    let spring = json!({"id": "support:s", "node": "node:c", "family": "spring", "restraints": ["UZ"],
        "stiffness": {"dof": "UZ", "value": qv(1.0e6, "N/m")}, "provenance": PROV});
    let hanger = json!({"id": "support:s", "node": "node:c", "family": "variable_spring_hanger", "restraints": ["UZ"],
        "hanger": {"hanger_type": "variable_spring_hanger", "stiffness": {"dof": "UZ", "value": qv(1.0e5, "N/m")}, "installed_load": qv(100.0, "N"),
            "cold_load": qv(100.0, "N"), "hot_load": qv(90.0, "N"), "travel_range": qv(0.05, "m"), "source_reference": "w16 invented"}, "provenance": PROV});
    let constant = json!({"id": "support:s", "node": "node:c", "family": "constant_effort_support", "restraints": ["UZ"],
        "hanger": {"hanger_type": "constant_effort_support", "constant_load": qv(375.0, "N"), "travel_range": qv(0.05, "m"), "source_reference": "w16 invented"}, "provenance": PROV});
    // A nonlinear support's own DOF moves its ground (stage 2, R-b;
    // `w16_nonlinear_motion_tests`); its refusals are tested there. Stage 2's
    // R-c moves a spring's or hanger's base on its axis (Design
    // `pf-nonlinear-imposed-motion.md` §11; references in
    // `w16_nonlinear_motion_tests`); only a constant-effort device stays refused.
    let wire = with_supports(one_case(vec![motion_load("m", "support:s", "UZ", 0.001, "m")]), vec![constant]);
    refused(&wire, "IMPOSED_DISPLACEMENT_SUPPORT_NOT_RIGID", "constant effort");
    for (name, support) in [("spring", spring), ("variable spring hanger", hanger)] {
        let wire = with_supports(one_case(vec![motion_load("m", "support:s", "UZ", 0.001, "m")]), vec![support]);
        solved(&wire, Route::Primitive, PreviewSolverMode::SparseInteractive, name);
    }
}

#[test]
fn an_unrestrained_dof_is_refused() {
    let guide = json!({"id": "support:g", "node": "node:c", "family": "guide", "restraints": ["UZ"], "provenance": PROV});
    let wire = with_supports(one_case(vec![motion_load("m", "support:g", "UX", 0.001, "m")]), vec![guide]);
    refused(&wire, "IMPOSED_DISPLACEMENT_DOF_UNRESTRAINED", "guide UX");
}

#[test]
fn a_dof_mismatch_or_invalid_token_is_refused() {
    let mut mismatch = motion_load("m", "support:d", "UX", 0.001, "m");
    mismatch["direction"] = json!("UY");
    refused(&one_case(vec![mismatch]), "IMPOSED_DISPLACEMENT_DOF_MISMATCH", "UX against UY");
    let mut invalid = motion_load("m", "support:d", "UX", 0.001, "m");
    invalid["target"]["dof"] = json!("UQ");
    invalid["direction"] = json!("UQ");
    refused(&one_case(vec![invalid]), "IMPOSED_DISPLACEMENT_DOF_MISMATCH", "UQ");
    // Accepted spellings of one DOF agree.
    let mut spelled = motion_load("m", "support:d", "UX", 0.001, "m");
    spelled["direction"] = json!("ux");
    solved(&one_case(vec![spelled]), Route::Primitive, PreviewSolverMode::SparseInteractive, "UX and ux");
}

#[test]
fn a_duplicate_global_dof_is_refused_even_with_equal_values() {
    let wire = one_case(vec![motion_load("m1", "support:d", "UX", 0.001, "m"), motion_load("m2", "support:d", "UX", 0.001, "m")]);
    let d = refused(&wire, "IMPOSED_DISPLACEMENT_DOF_DUPLICATE", "duplicate");
    assert_eq!(d.len(), 1);
    assert_eq!(d[0]["affected_refs"], json!(["m2", CASE, "support:d"]));
    // Two cases may each prescribe the DOF.
    let two = pf_document(&inputs(), vec![case("case:one", vec![motion_load("m1", "support:d", "UX", 0.001, "m")]),
        case("case:two", vec![motion_load("m2", "support:d", "UX", 0.001, "m")])], vec![], None);
    solved(&two, Route::Primitive, PreviewSolverMode::SparseInteractive, "one per case");
}

#[test]
fn a_coincident_rigid_restraint_is_refused_before_the_repeated_dof_refusal() {
    let stop = json!({"id": "support:stop", "node": "node:d", "family": "line_stop", "restraints": ["UX"], "provenance": PROV});
    let wire = with_supports(one_case(vec![motion_load("m", "support:d", "UX", 0.001, "m")]), vec![stop.clone()]);
    for mode in MODES {
        let out = run(&wire, mode);
        assert!(codes(&out).contains(&"IMPOSED_DISPLACEMENT_COINCIDENT_RESTRAINT".to_string()), "{:?}", codes(&out));
        assert!(!codes(&out).contains(&"SUPPORT_INPUT_INVALID".to_string()), "the named check runs first: {:?}", codes(&out));
        assert!(rows(&out).is_empty());
    }
    // Without motion, the generic refusal of the repeated rigid DOF is unchanged.
    let plain = with_supports(one_case(vec![force_load("f", "node:c", "global_z", 100.0)]), vec![stop]);
    refused(&plain, "SUPPORT_INPUT_INVALID", "repeated rigid DOF without motion");
}

/// Stage 2, R-a (DEL-04-03 Design `pf-nonlinear-imposed-motion.md`): motion
/// of a rigid anchor in a model with nonlinear supports solves; the retired
/// `IMPOSED_DISPLACEMENT_WITH_NONLINEAR_SUPPORTS` is gone. An authored zero
/// motion is the no-motion path, row for row. The gap case keeps its recovery
/// basis branch (R1).
#[test]
fn rigid_motion_in_a_model_with_nonlinear_supports_solves() {
    let gap = json!({"id": "support:gap", "node": "node:c", "family": "nonlinear", "restraints": [],
        "nonlinear": {"behavior": "gap", "closes_when": "positive_displacement", "dof": "UZ", "gap": qv(0.0004, "m"), "initial_state": "inactive"}, "provenance": PROV});
    let zero = with_supports(one_case(vec![motion_load("m", "support:d", "UX", 0.0, "m"), force_load("f", "node:c", "global_z", 100.0)]), vec![gap.clone()]);
    let plain = with_supports(one_case(vec![force_load("f", "node:c", "global_z", 100.0)]), vec![gap.clone()]);
    let moved = with_supports(one_case(vec![motion_load("m", "support:d", "UX", 0.001, "m"), force_load("f", "node:c", "global_z", 100.0)]), vec![gap]);
    for mode in MODES {
        let (a, b) = (run(&plain, mode), run(&zero, mode));
        assert_eq!(a["status"]["mechanics"], "MECHANICS_SOLVED", "{:?}", blocking(&a));
        assert_eq!(a["results"], b["results"], "{mode:?}: an authored zero motion keeps every row");
        assert_eq!(a["diagnostics"], b["diagnostics"], "{mode:?}");
        let out = run(&moved, mode);
        assert_eq!(out["status"]["mechanics"], "MECHANICS_SOLVED", "{:?}", blocking(&out));
        assert!(!codes(&out).iter().any(|c| c == "IMPOSED_DISPLACEMENT_WITH_NONLINEAR_SUPPORTS"));
        assert!(codes(&out).contains(&"NUMERICAL_INTEGRITY_RECOVERY_BASIS_UNQUALIFIED".to_string()), "{:?}", codes(&out));
        let ux = rows(&out).iter().find(|r| r["id"] == "result:disp:node-d:ux").unwrap_or_else(|| panic!("{:?}", rows(&out).iter().map(|r| r["id"].clone()).collect::<Vec<_>>()));
        assert_eq!(ux["value"].as_f64().unwrap(), 0.001 * 1000.0, "{mode:?}: the moved anchor publishes g");
    }
}

#[test]
fn an_invalid_dimension_unit_or_magnitude_is_refused_by_name() {
    let mut rotation = motion_load("m", "support:d", "UX", 0.001, "m");
    rotation["dimension"] = json!("rotation");
    refused(&one_case(vec![rotation]), "IMPOSED_DISPLACEMENT_DIMENSION_INVALID", "UX as rotation");
    let mut translation = motion_load("m", "support:d", "RY", 0.001, "rad");
    translation["dimension"] = json!("displacement");
    translation["magnitude"]["unit"] = json!("m");
    refused(&one_case(vec![translation]), "IMPOSED_DISPLACEMENT_DIMENSION_INVALID", "RY as displacement");
    // An incompatible unit: the named check runs ahead of the generic unit checks.
    for (dof, unit) in [("UX", "N"), ("UX", "rad"), ("RY", "m")] {
        let wire = one_case(vec![motion_load("m", "support:d", dof, 0.001, unit)]);
        refused(&wire, "IMPOSED_DISPLACEMENT_DIMENSION_INVALID", &format!("{dof} in {unit}"));
        let out = run(&wire, PreviewSolverMode::SparseInteractive);
        assert!(!codes(&out).contains(&"UNIT_INPUT_INVALID".to_string()), "{:?}", codes(&out));
    }
    // A non-finite magnitude (not representable in JSON) through the typed entry.
    for value in [f64::INFINITY, f64::NAN] {
        let mut request: LinearStaticPreviewRequest = serde_json::from_value(one_case(vec![motion_load("m", "support:d", "UX", 0.001, "m")])).unwrap();
        request.model.load_cases[0].primitive_loads[0].magnitude.value = value;
        let out = serde_json::to_value(run_linear_static_preview(request)).unwrap();
        assert_eq!(out["status"]["mechanics"], "MODEL_INCOMPLETE");
        assert!(rows(&out).is_empty());
        assert!(codes(&out).contains(&"IMPOSED_DISPLACEMENT_DIMENSION_INVALID".to_string()), "{value}: {:?}", codes(&out));
    }
}

#[test]
fn a_support_target_needs_the_imposed_displacement_category_and_back() {
    let mut force = motion_load("m", "support:d", "UX", 100.0, "N");
    force["category"] = json!("concentrated_force");
    force["dimension"] = json!("force");
    let d = refused(&one_case(vec![force]), "IMPOSED_DISPLACEMENT_TARGET_INVALID", "a force on a support target");
    assert_eq!(d[0]["affected_refs"], json!(["m", CASE, "support:d"]));
    let mut on_node = motion_load("m", "support:d", "UX", 0.001, "m");
    on_node["target"] = json!({"type": "node", "node": "node:c"});
    refused(&one_case(vec![on_node]), "IMPOSED_DISPLACEMENT_TARGET_INVALID", "imposed displacement on a node");
    let mut on_pipe = motion_load("m", "support:d", "UX", 0.001, "m");
    on_pipe["target"] = json!({"type": "element", "pipe": "pipe:a-c"});
    refused(&one_case(vec![on_pipe]), "IMPOSED_DISPLACEMENT_TARGET_INVALID", "imposed displacement on an element");
    // The closed target refuses a support target without its DOF, or with another key.
    for target in [json!({"type": "support", "support": "support:d"}), json!({"type": "support", "support": "support:d", "dof": "UX", "node": "node:d"})] {
        let mut load = motion_load("m", "support:d", "UX", 0.001, "m");
        load["target"] = target;
        assert!(run_linear_static_preview_value_with_mode(one_case(vec![load]), PreviewSolverMode::SparseInteractive).is_err());
    }
}

#[test]
fn one_invalid_case_withholds_the_whole_document() {
    let i = inputs();
    let wire = pf_document(&i, vec![case("case:valid", motion_loads(&i)), case("case:invalid", vec![motion_load("m", "support:zz", "UX", 0.001, "m")])], vec![], None);
    let d = refused(&wire, "IMPOSED_DISPLACEMENT_SUPPORT_UNKNOWN", "mixed document");
    assert_eq!(d.len(), 1);
    assert_eq!(d[0]["affected_refs"][1], "case:invalid");
    let out = run(&wire, PreviewSolverMode::SparseInteractive);
    assert!(out["summary"]["max_displacement"].is_null());
}

#[test]
fn primitive_motion_on_an_explicit_exact_contract() {
    let i = inputs();
    let mut wire = ex_request(&i, false, false, motion_loads(&i), false);
    let m = wire["model"].as_object_mut().unwrap();
    m.remove("reference_configurations");
    m["load_cases"][0].as_object_mut().unwrap().remove("analysis_state");
    for mode in MODES {
        let out = solved(&wire, Route::Exact, mode, "primitive on an explicit contract");
        compare(&out, &case_ref(MOTION), ("load_case", CASE), "explicit contract");
    }
}

#[test]
fn load_state_motion_is_owned_by_the_support_state_even_for_unlisted_primitives() {
    let i = inputs();
    let load = || vec![motion_load("m", "support:d", "UX", 0.001, "m")];
    for (name, wire) in [("group, listed", ex_request(&i, false, false, load(), false)),
        ("group, unlisted", ex_request(&i, false, false, load(), true))] {
        let d = refused(&wire, "EXACT_IMPOSED_DISPLACEMENT_PRIMITIVE_UNSUPPORTED", name);
        assert_eq!(d.len(), 1, "{name}");
        assert!(d[0]["message"].as_str().unwrap().contains("boundary_motion"), "{name}");
        assert_eq!(d[0]["affected_refs"], json!(["m", CASE, "support:d"]), "{name}");
        let out = run(&wire, PreviewSolverMode::SparseInteractive);
        assert!(!codes(&out).iter().any(|c| c.starts_with("IMPOSED_DISPLACEMENT_")), "{name}: PF codes on EX {:?}", codes(&out));
    }
}

// ------------------------------------------------------------------ allowed cases
/// A spring and a rigid component share the moved node; neither is a
/// coincident rigid restraint. The structure's response is the oracle's.
#[test]
fn a_spring_or_a_rigid_component_at_the_moved_node_is_allowed() {
    let i = inputs();
    let reference = case_ref(MOTION);
    let spring = json!({"id": "support:spring", "node": "node:d", "family": "spring", "restraints": ["UX"],
        "stiffness": {"dof": "UX", "value": qv(2.0e6, "N/m")}, "provenance": PROV});
    let valve = json!({"id": "component:valve", "label": "w16 invented rigid valve marker", "kind": "valve", "node": "node:d",
        "geometry": {"rigid_pipe_ref": "pipe:c-d", "rigid_body_length": qv(0.5, "m"), "end_a_size": qv(0.25, "m"), "end_b_size": qv(0.25, "m"),
            "weight": qv(0.0, "N"), "center_of_gravity": {"x": 0.0, "y": 0.0, "z": 0.0, "unit": "m"},
            "connection_end_a_reference": "w16 invented end a", "connection_end_b_reference": "w16 invented end b",
            "stiffness_behavior_reference": "w16 invented rigid behaviour", "rigid_component_source_reference": "w16 invented rigid component geometry"},
        "modifiers": {"stiffness_scaling_user_value": qv(10.0, "none"), "source_reference": "w16 invented modifier"},
        "provenance": PROV});
    let mut with_spring = with_supports(pf_request(&i, true, false), vec![spring]);
    let mut with_valve = pf_request(&i, true, false);
    with_valve["model"]["components"] = json!([valve]);
    for (name, wire) in [("spring", &mut with_spring), ("rigid component", &mut with_valve)] {
        for mode in MODES {
            let out = solved(wire, Route::Primitive, mode, name);
            for r in reference["rows"].as_array().unwrap().iter().filter(|r| r["quantity"] != "support_reaction" || r["entity"] == "support:a") {
                close(observed(&out, ("load_case", CASE), r), exact_rational(r), zero_scale(&reference, r["unit"].as_str().unwrap()), &format!("{name} {}", label(r)));
            }
        }
    }
}

/// The nozzle movement split over two supports at the moved node, on different
/// DOFs: all six DOFs held, four moved.
#[test]
fn motion_on_a_different_dof_of_the_same_node_is_allowed() {
    let i = inputs();
    let reference = case_ref(MOTION);
    let mut wire = pf_request(&i, false, false);
    let supports = wire["model"]["supports"].as_array_mut().unwrap();
    let d = supports.iter_mut().find(|s| s["id"] == "support:d").unwrap();
    d["restraints"] = json!(["UX", "UY", "RX", "RY", "RZ"]);
    supports.push(json!({"id": "support:d-z", "node": "node:d", "family": "vertical_support", "restraints": ["UZ"], "provenance": PROV}));
    let loads: Vec<Value> = i.motion.iter().map(|(dof, v, u)| motion_load(&format!("motion:{dof}"), if dof == "UZ" { "support:d-z" } else { "support:d" }, dof, *v, u)).collect();
    wire["model"]["load_cases"][0]["primitive_loads"] = json!(loads);
    for mode in MODES {
        let out = solved(&wire, Route::Primitive, mode, "split supports");
        for r in reference["rows"].as_array().unwrap() {
            let zs = zero_scale(&reference, r["unit"].as_str().unwrap());
            let mut row = r.clone();
            if r["entity"] == "support:d" && r["component"] == "Fz" {
                row["entity"] = json!("support:d-z");
            }
            close(observed(&out, ("load_case", CASE), &row), exact_rational(r), zs, &format!("split {}", label(&row)));
        }
    }
}

fn subtract_documents(with: &Value, without: &Value, reference: &Value, what: &str) {
    compare_with(with, reference, ("load_case", CASE), what, |r| exact_rational(r) + observed(without, ("load_case", CASE), r));
}

/// An unrelated constant-effort support (a fixed nodal force; no nonlinear
/// solve), and motion with ordinary forces and generated weight: motion
/// superposes on each.
#[test]
fn motion_superposes_on_constant_effort_forces_and_generated_weight() {
    let i = inputs();
    let reference = case_ref(MOTION);
    let constant = json!({"id": "support:ce", "node": "node:c", "family": "constant_effort_support", "restraints": ["UZ"],
        "hanger": {"hanger_type": "constant_effort_support", "constant_load": qv(375.0, "N"), "travel_range": qv(0.05, "m"), "source_reference": "w16 invented"}, "provenance": PROV});
    let forces = || vec![force_load("f:c:x", "node:c", "global_x", 1500.0), force_load("f:c:z", "node:c", "global_z", -800.0)];
    for mode in MODES {
        // Constant effort.
        let with = with_supports(pf_request(&i, true, false), vec![constant.clone()]);
        let without = with_supports(one_case(forces()), vec![constant.clone()]);
        let mut with_forces = with.clone();
        with_forces["model"]["load_cases"][0]["primitive_loads"].as_array_mut().unwrap().extend(forces());
        let a = solved(&with_forces, Route::Primitive, mode, "constant effort with motion");
        let b = solved(&without, Route::Primitive, mode, "constant effort without motion");
        subtract_documents(&a, &b, &reference, "constant effort");
        // Generated weight, with the ordinary forces.
        let (with, _) = with_self_weight(pf_document(&i, vec![case(CASE, motion_loads(&i).into_iter().chain(forces()).collect())], vec![], Some(7850.0)));
        let (without, _) = with_self_weight(pf_document(&i, vec![case(CASE, forces())], vec![], Some(7850.0)));
        let a = solved(&with, Route::Primitive, mode, "weight with motion");
        let b = solved(&without, Route::Primitive, mode, "weight without motion");
        subtract_documents(&a, &b, &reference, "generated weight");
    }
}

/// The product's own self-weight generation on the document's model, applied
/// as drafted (gravity -9.80665 m/s^2 along global Z), kept with the case's
/// existing primitives.
fn with_self_weight(mut wire: Value) -> (Value, usize) {
    let mut source = wire["model"].clone();
    let existing = source["load_cases"][0].clone();
    source["load_cases"] = json!([]);
    let digest: String = Sha256::digest(serde_json::to_string(&source).unwrap().as_bytes()).iter().map(|b| format!("{b:02x}")).collect();
    let typed: PreviewModel = serde_json::from_value(source).expect("model parses");
    let request = SelfWeightRequest {
        case_id: CASE.into(),
        label: "W16 metal self weight".into(),
        pipe_refs: inputs().pipes.iter().map(|p| p.0.clone()).collect(),
        gravity: SelfWeightGravity { value: -9.80665, unit: "m/s^2".into(), axis: "global_z".into() },
        provenance: PROV.into(),
        source_model_hash: format!("sha256:{digest}"),
    };
    let plan = generate_self_weight_operations(&typed, &request).unwrap_or_else(|d| panic!("self-weight generation refused: {d:?}"));
    let generated: Vec<Value> = plan.changes[1..].iter().map(|c| serde_json::from_str(&c.after).unwrap()).collect();
    let drafted: Value = serde_json::from_str(&plan.changes[0].after).unwrap();
    let mut case = existing;
    for key in ["label", "kind", "status"] {
        case[key] = drafted[key].clone();
    }
    let n = generated.len();
    case["primitive_loads"].as_array_mut().unwrap().extend(generated);
    wire["model"]["load_cases"] = json!([case]);
    (wire, n)
}

/// Non-SI inputs: translations in mm and in, the rotation in deg.
#[test]
fn non_si_translation_and_rotation_inputs_are_normalized() {
    let i = inputs();
    let reference = case_ref(MOTION);
    let loads: Vec<Value> = i.motion.iter().map(|(dof, v, _)| match dof.as_str() {
        "UX" => motion_load("motion:UX", "support:d", dof, v * 1000.0, "mm"),
        "UY" => motion_load("motion:UY", "support:d", dof, v * 1000.0, "mm"),
        "UZ" => motion_load("motion:UZ", "support:d", dof, v / 0.0254, "in"),
        _ => motion_load(&format!("motion:{dof}"), "support:d", dof, v.to_degrees(), "deg"),
    }).collect();
    let wire = one_case(loads);
    for mode in MODES {
        let out = solved(&wire, Route::Primitive, mode, "non-SI");
        compare(&out, &reference, ("load_case", CASE), &format!("non-SI {}", mode.as_str()));
    }
}

// ------------------------------------------------------------------ combinations
/// Linear combination, subtraction (a labelled state difference) and range
/// envelope (a row envelope, not one equilibrium state) with motion cases.
#[test]
fn combinations_take_motion_cases() {
    let i = inputs();
    let (motion, thermal, both) = (case_ref(MOTION), case_ref(THERMAL), case_ref(BOTH));
    // Primitive-load ids are unique within the model.
    let ids = |prefix: &str, loads: Vec<Value>| -> Vec<Value> {
        loads.into_iter().map(|mut l| { l["id"] = json!(format!("{prefix}:{}", l["id"].as_str().unwrap())); l }).collect()
    };
    let mut both_loads = ids("both", motion_loads(&i));
    both_loads.extend(ids("both", thermal_loads(&i)));
    let wire = pf_document(&i, vec![case("case:motion", ids("motion", motion_loads(&i))), case("case:thermal", ids("thermal", thermal_loads(&i))), case("case:both", both_loads)],
        vec![json!({"id": "comb:lin", "basis": "mechanics", "terms": [{"load_case": "case:motion", "factor": 1.0}, {"load_case": "case:thermal", "factor": 1.0}], "provenance": PROV}),
             json!({"id": "comb:scaled", "basis": "mechanics", "terms": [{"load_case": "case:motion", "factor": 2.0}, {"load_case": "case:thermal", "factor": -0.5}], "provenance": PROV}),
             json!({"id": "comb:sub", "basis": "result_state_subtraction", "minuend_id": "case:both", "subtrahend_id": "case:thermal", "provenance": PROV}),
             json!({"id": "comb:env", "basis": "range_envelope", "operand_ids": ["case:motion", "case:thermal"], "mode": "max", "provenance": PROV})],
        None);
    for mode in MODES {
        let out = solved(&wire, Route::Primitive, mode, "combinations");
        for gate in out["contract_evidence"]["exact_combinations"].as_array().unwrap() {
            assert_eq!(gate["gate"]["withheld"], false, "{gate}");
        }
        assert!(!codes(&out).contains(&"LOAD_COMBINATION_ROW_WITHHELD".to_string()), "{:?}", codes(&out));
        for (case_id, reference) in [("case:motion", &motion), ("case:thermal", &thermal), ("case:both", &both)] {
            compare(&out, reference, ("load_case", case_id), case_id);
        }
        compare(&out, &both, ("combination", "comb:lin"), "motion + thermal");
        compare_with(&out, &both, ("combination", "comb:scaled"), "2 motion - 0.5 thermal", |r| {
            let pick = |c: &Value| exact_rational(c["rows"].as_array().unwrap().iter().find(|x| label(x) == label(r)).unwrap());
            2.0 * pick(&motion) - 0.5 * pick(&thermal)
        });
        compare(&out, &motion, ("combination", "comb:sub"), "both - thermal");
        let sub = rows(&out).iter().find(|r| r["basis_ref"]["ref_id"] == "comb:sub" && r["kind"] == "support_reaction_component_v2").unwrap();
        assert!(sub["metadata"]["sign_convention"].as_str().unwrap().contains("not an equilibrium state"));
        compare_with(&out, &both, ("combination", "comb:env"), "envelope max", |r| {
            let pick = |c: &Value| exact_rational(c["rows"].as_array().unwrap().iter().find(|x| label(x) == label(r)).unwrap());
            // The envelope selects among published rows; an end_i row publishes -section(0).
            if r["station"] == "0" { pick(&motion).min(pick(&thermal)) } else { pick(&motion).max(pick(&thermal)) }
        });
    }
}

#[test]
fn moving_the_ground_changes_the_contact_state_and_relative_displacement() {
    let mut wire: Value = serde_json::from_str(include_str!(
        "../../../reference/validation/references/w16_nonlinear_motion/requests/b1.json"
    )).unwrap();
    let references: Value = serde_json::from_str(include_str!(
        "../../../reference/validation/references/w16_nonlinear_motion/references.json"
    )).unwrap();
    let oracle = &references["requests"]["b1"];
    wire["model"]["schema_version"] = json!(open_pipe_stress_product_physics::MODEL_SCHEMA_VERSION);
    wire["model"]["load_cases"].as_array_mut().unwrap().retain(|case| case["id"] != "load:BOUNDARY");
    let checks = LinearStaticPreviewRequest::solve_input_checks_value(wire.clone()).unwrap().findings();
    assert!(!checks.iter().any(|d| d.severity == "blocking"), "{checks:?}");
    for mode in MODES {
        let output = solved(&wire, Route::Primitive, mode, "B1");
        for id in ["load:ACTIVE", "load:LIFTED"] {
            let reference = &oracle["cases"][id]["strict_states"][0];
            let actual = |kind: &str| {
                rows(&output).iter().find(|row|
                    row["basis_ref"]["ref_id"] == id && row["entity_ref"] == "support:LIFT" && row["kind"] == kind
                ).unwrap()["value"].as_f64().unwrap()
            };
            let active = reference["states"]["support:LIFT"] == "active";
            assert_eq!(actual("nonlinear_support_active_set_state_code"), if active { 1.0 } else { 0.0 });
            let signed = &reference["signed"]["support:LIFT"];
            for (kind, field, scale) in [
                ("nonlinear_support_final_relative_displacement", "relative_displacement", 1000.0),
                ("nonlinear_support_final_reaction", "value", 1.0),
            ] {
                let expected = signed[field][0].as_f64().unwrap() * scale;
                assert!((actual(kind) - expected).abs() <= RELATIVE * expected.abs(), "{mode:?} {id} {kind}");
            }
        }
    }
}

#[test]
fn a_moving_anchor_keeps_the_other_cases_retained_source_recovery() {
    let mut wire: Value = serde_json::from_str(include_str!(
        "../../../../fixtures/product_preview/pressure_source/physics_source/mixed.request.json"
    )).unwrap();
    let model = &mut wire["model"];
    model.as_object_mut().unwrap().remove("model_settings");
    model["load_cases"][1] = json!({
        "id": "moved", "modulus_basis_ref": "point:compliant", "pressure_regions": [],
        "primitive_loads": [motion_load("move", "anchor", "UX", 1.0, "mm")], "provenance": PROV,
    });
    for mode in MODES {
        let out = run(&wire, mode);
        assert_eq!(out["status"]["mechanics"], "MECHANICS_SOLVED", "{:?}", blocking(&out));
        assert_eq!(out["producer"]["semantic_contract_id"], "openpipestress.result_semantics/0.3.0/pressure-source-1");
        let cases = &out["contract_evidence"]["exact_cases"];
        assert_eq!(cases[0]["recovery_method"], "retained_source_blocks_exact_v1");
        assert_eq!(cases[1]["load_case_id"], "moved");
        let moved = rows(&out).iter().find(|r| r["id"] == "result:loadcase:moved:disp:independent-root:ux").unwrap();
        assert_eq!(moved["value"], 1.0);
        assert_eq!(moved["unit"], "mm");
    }
}

mod moving_contact {
    use super::*;

    const A1: &str = include_str!("../../../reference/validation/references/w16_nonlinear_motion/requests/a1.json");
    const B1: &str = include_str!("../../../reference/validation/references/w16_nonlinear_motion/requests/b1.json");
    const D1: &str = include_str!("../../../reference/validation/references/w16_nonlinear_motion/requests/d1.json");
    const TRANSLATED: &str = include_str!("../../../reference/validation/references/w16_nonlinear_motion/requests/d1_translated.json");

    fn request(source: &str, case: &str, factor: f64) -> Value {
        let mut wire: Value = serde_json::from_str(source).unwrap();
        let m = &mut wire["model"];
        m["schema_version"] = json!(open_pipe_stress_product_physics::MODEL_SCHEMA_VERSION);
        let cases = m["load_cases"].as_array_mut().unwrap();
        cases.retain(|c| c["id"] == case);
        assert_eq!(cases.len(), 1);
        let motion = &mut cases[0]["primitive_loads"][1];
        assert_eq!(motion["category"], "imposed_displacement");
        motion["magnitude"]["value"] = json!(factor * motion["magnitude"]["value"].as_f64().unwrap());
        wire
    }

    fn value(out: &Value, kind: &str, entity: &str, unit: &str) -> f64 {
        let mut matching = rows(out).iter().filter(|r| r["kind"] == kind && r["entity_ref"] == entity);
        let row = matching.next().unwrap_or_else(|| panic!("missing {entity} {kind}"));
        assert!(matching.next().is_none());
        assert_eq!(row["unit"], unit);
        row["value"].as_f64().unwrap()
    }

    fn settled(out: &Value, support: &str, active: bool) {
        assert_eq!(out["status"]["mechanics"], "MECHANICS_SOLVED", "{:?}", blocking(out));
        assert_eq!(value(out, "nonlinear_support_active_set_converged_flag", "nonlinear_supports", "boolean"), 1.0);
        assert_eq!(value(out, "nonlinear_support_active_set_final_residual_count", "nonlinear_supports", "count"), 0.0);
        assert_eq!(value(out, "nonlinear_support_active_set_state_code", support, "state_code"), if active { 1.0 } else { 0.0 });
        assert!(!codes(out).iter().any(|code| code == "NONLINEAR_SUPPORT_LAW_UNMET"));
    }

    #[test]
    fn a1_checks_the_settled_cantilever_and_both_sides_of_lift_off() {
        for id in ["load:BOUNDARY", "load:ROT-BOUNDARY"] {
            for factor in [1.0 - 1e-7, 1.0, 1.0 + 1e-7] {
                let wire = request(A1, id, factor);
                let loads = &wire["model"]["load_cases"][0]["primitive_loads"];
                let load = -loads[0]["magnitude"]["value"].as_f64().unwrap();
                let motion = loads[1]["magnitude"]["value"].as_f64().unwrap();
                let (rise, rotation) = if id == "load:BOUNDARY" { (motion, 0.0) } else { (0.0, motion) };
                for mode in MODES {
                    let out = run(&wire, mode);
                    if factor == 1.0 && id == "load:BOUNDARY" && mode == PreviewSolverMode::SparseInteractive
                        && out["status"]["mechanics"] == "MODEL_INCOMPLETE" {
                        assert!(rows(&out).is_empty());
                        assert!(codes(&out).contains(&"NONLINEAR_SUPPORT_NONCONVERGENCE".to_owned()));
                        assert!(codes(&out).contains(&"SOLVER_SYSTEM_BLOCKED".to_owned()));
                        continue;
                    }
                    let active = factor < 1.0;
                    settled(&out, "support:PROP", active);
                    let reaction = (5.0 * load / 16.0) * (1.0 - factor).max(0.0);
                    let prop = value(&out, "nonlinear_support_final_reaction", "support:PROP", "N");
                    assert!((prop - reaction).abs() < 1e-8);
                    assert_eq!(value(&out, "global_nodal_displacement_z", "node:A", "mm"), rise * 1000.0);
                    assert_eq!(value(&out, "global_nodal_rotation_y", "node:A", "rad"), rotation);
                    let action = |component: &str, unit: &str| observed(&out, ("load_case", id),
                        &json!({"quantity":"support_reaction", "entity":"support:ANCHOR", "component":component, "unit":unit}));
                    assert!((action("Fz", "N") - (load - reaction)).abs() < 1e-8);
                    assert!((action("My", "N*m") - (4.0 * reaction - 2.0 * load)).abs() < 1e-8);
                    // Why: At first lift the midspan point load deflects the free tip by exactly the original anchor rise.
                    let tip = value(&out, "global_nodal_displacement_z", "node:T", "mm") / 1000.0;
                    let free = rise - 4.0 * rotation - 1.0 / 1024.0;
                    assert!((tip - free.max(0.0)).abs() < 1e-12);
                }
            }
        }
    }

    #[test]
    fn b1_and_d1_settle_on_both_sides_of_the_moving_contact_boundary() {
        for (source, support, unit) in [(B1, "support:LIFT", "N"), (D1, "support:TIP", "N*m"), (TRANSLATED, "support:TIP", "N*m")] {
            for factor in [1.0 - 1e-7, 1.0_f64.next_down(), 1.0, 1.0_f64.next_up(), 1.0 + 1e-7] {
                let wire = request(source, "load:BOUNDARY", factor);
                let load = -wire["model"]["load_cases"][0]["primitive_loads"][0]["magnitude"]["value"].as_f64().unwrap();
                for mode in MODES {
                    let out = run(&wire, mode);
                    if factor == 1.0_f64.next_down() {
                        // Why: A one-increment shift can leave contact unresolved within the formation error bound.
                        let state = value(&out, "nonlinear_support_active_set_state_code", support, "state_code");
                        if state == 1.0 {
                            assert!(codes(&out).contains(&"NUMERICAL_INTEGRITY_SENSITIVE".to_string()));
                        }
                        settled(&out, support, state == 1.0);
                    } else {
                        settled(&out, support, factor < 1.0);
                    }
                    let at_zero_motion = if unit == "N" { load } else { load * 4.0 / 8.0 };
                    let expected = at_zero_motion * (1.0 - factor).max(0.0);
                    let reaction = value(&out, "nonlinear_support_final_reaction", support, unit);
                    assert!((reaction - expected).abs() < 1e-8, "{support} {factor} {mode:?} {reaction}");
                    let lift = (factor - 1.0).max(0.0) / 1024.0;
                    if unit == "N" {
                        let relative = value(&out, "nonlinear_support_final_relative_displacement", support, "mm");
                        assert!((relative / 1000.0 - lift).abs() < 1e-12);
                    } else {
                        let angle = value(&out, "nonlinear_support_final_displacement", support, "rad");
                        assert!((angle - 3.0 * lift / 8.0).abs() < 1e-12);
                    }
                }
            }
        }
    }

    fn boundary_motion(mut wire: Value) -> Value {
        let model = &mut wire["model"];
        let material = &mut model["materials"][0];
        let e = material["elastic_modulus"]["value"].as_f64().unwrap();
        let g = material["shear_modulus"]["value"].as_f64().unwrap();
        material["poisson_ratio"] = qv(e / (2.0 * g) - 1.0, "1");
        material["constitutive_basis"] = json!("homogeneous_isotropic_E_nu_v1");
        model["pressure_contract"] = json!({"version": "3.0.0", "mode": "exact_pressure_v3", "shear_model": "euler_bernoulli"});
        let pipe = &mut model["pipe_segments"][0];
        pipe["section"]["corrosion_allowance"] = qv(0.0, "m");
        let members = json!([{"pipe_ref": pipe["id"], "basis": {"kind": "direct_strain_reference"},
            "fit": {"kind": "none"}, "provenance": PROV}]);
        let elements = json!([{"pipe_ref": pipe["id"], "material_selection": {"kind": "explicit_base_properties",
            "material_ref": pipe["material"], "applicability_reference": PROV},
            "thermal_state": {"kind": "unchanged_reference", "provenance": PROV}}]);
        model["reference_configurations"] = json!([{"id": REFERENCE, "label": "Installed reference",
            "geometry_ref": {"kind": "authored_model_geometry"}, "member_references": members, "provenance": PROV}]);
        let case = &mut model["load_cases"][0];
        let loads = case["primitive_loads"].as_array_mut().unwrap();
        let seat = loads.pop().unwrap();
        assert_eq!(seat["category"], "imposed_displacement");
        assert_eq!(seat["target"]["support"], "support:LIFT");
        assert_eq!(loads.len(), 1);
        let sources = json!([{"source_ref": loads[0]["id"], "factor": 1.0}]);
        case["pressure_regions"] = json!([]);
        case["analysis_state"] = json!({"contract": STATE_CONTRACT, "reference_configuration_ref": REFERENCE,
            "element_states": elements, "load_sources": sources, "history": {"kind": "independent_equilibrium"},
            "provenance": PROV, "support_states": [
                {"support_ref": "support:ANCHOR", "participation": {"kind": "active_model_device"}},
                {"support_ref": "support:LIFT", "participation": {"kind": "active_model_device"},
                 "boundary_motion": [{"dof": seat["target"]["dof"], "value": seat["magnitude"],
                    "meaning": "absolute_reference_displacement"}]}
            ]});
        wire
    }

    #[test]
    fn only_the_primitive_enters_the_dense_repeated_boundary_correction() {
        let primitive = request(B1, "load:BOUNDARY", 1.0);
        let resolved = boundary_motion(primitive.clone());
        let lift = "support:LIFT";
        for mode in MODES {
            let a = run(&primitive, mode);
            let b = run(&resolved, mode);
            let count = |out: &Value| value(out, "nonlinear_support_active_set_iteration_count", "nonlinear_supports", "count");
            settled(&a, lift, false);
            if mode == PreviewSolverMode::DenseScrutiny {
                assert_eq!(count(&a), 4.0);
                settled(&b, lift, false);
                assert_eq!(count(&b), 2.0);
            } else {
                settled(&b, lift, false);
                assert_eq!((count(&a), count(&b)), (2.0, 2.0));
            }
        }
    }

    #[test]
    fn adjacent_tip_forces_straddle_the_exact_moving_rest_load() {
        let reference: Value = serde_json::from_str(include_str!("../../../reference/supports/motion.json")).unwrap();
        let b1 = &reference["requests"]["b1"];
        let mut original = b1["document"].clone();
        let boundary = original["model"]["load_cases"].as_array().unwrap().iter()
            .find(|case| case["id"] == "load:BOUNDARY").unwrap().clone();
        original["model"]["schema_version"] = json!(open_pipe_stress_product_physics::MODEL_SCHEMA_VERSION);
        original["model"]["load_cases"] = json!([boundary]);
        // Why: this section represents 3EI / L³ and the tie load exactly, including the imposed drop.
        let e = reference["elastic_modulus_pa"].as_f64().unwrap();
        let i = reference["normalized_section"]["I_m4"].as_f64().unwrap();
        let drop = 1.0 / 1024.0;
        let k = 3.0 * e * i / 64.0;
        let tie = k * drop;
        let loads = &original["model"]["load_cases"][0]["primitive_loads"];
        assert_eq!(loads[0]["magnitude"]["value"].as_f64(), Some(-tie));
        assert_eq!(loads[1]["magnitude"]["value"].as_f64(), Some(-drop));
        let mut wrong = Vec::new();
        for steps in [0, 40, 50, 58] {
            // Why: the rounded product can lie on either side of contact. Retain its exact remainder.
            let seat = f64::from_bits(drop.to_bits() + steps);
            let nearest = k * seat;
            let remainder = k.mul_add(seat, -nearest);
            assert_eq!(remainder == 0.0, steps == 0);
            let forces = match remainder.total_cmp(&0.0) {
                std::cmp::Ordering::Less => vec![nearest.next_down(), nearest],
                std::cmp::Ordering::Greater => vec![nearest, nearest.next_up()],
                std::cmp::Ordering::Equal => vec![nearest.next_down(), nearest, nearest.next_up()],
            };
            for &load in &forces {
                let bearing = (load - nearest) - remainder;
                for (sense, translated) in [(1.0, false), (-1.0, false), (1.0, true), (-1.0, true)] {
                    let mut wire = original.clone();
                    let model = &mut wire["model"];
                    let loads = &mut model["load_cases"][0]["primitive_loads"];
                    loads[0]["magnitude"]["value"] = json!(-sense * load);
                    loads[1]["magnitude"]["value"] = json!(-sense * seat);
                    if sense < 0.0 {
                        model["supports"][1]["nonlinear"]["contact_when"] = json!("negative_reaction");
                    }
                    if translated {
                        for node in model["nodes"].as_array_mut().unwrap() {
                            for (axis, shift) in [("x", 8.0), ("y", -16.0), ("z", 32.0)] {
                                let x = &mut node["position"][axis];
                                *x = json!(x.as_f64().unwrap() + shift);
                            }
                        }
                    }
                    let mut origins = vec![wire];
                    if sense > 0.0 && !translated {
                        origins.push(boundary_motion(origins[0].clone()));
                    }
                    for (origin, wire) in origins.iter().enumerate() {
                        for mode in MODES {
                            let out = run(wire, mode);
                            if out["status"]["mechanics"] != "MECHANICS_SOLVED" {
                                assert!(rows(&out).is_empty());
                                assert!(codes(&out).contains(&"NONLINEAR_SUPPORT_NONCONVERGENCE".to_owned()));
                                assert!(codes(&out).contains(&"SOLVER_SYSTEM_BLOCKED".to_owned()));
                                if bearing != 0.0 || mode != PreviewSolverMode::DenseScrutiny {
                                    wrong.push((origin, mode, sense, translated, steps, bearing, "stopped"));
                                }
                                continue;
                            }
                            let lift = "support:LIFT";
                            let active = value(&out, "nonlinear_support_active_set_state_code", lift, "state_code") == 1.0;
                            settled(&out, lift, active);
                            let gap = value(&out, "nonlinear_support_final_relative_displacement", lift, "mm");
                            let force = value(&out, "nonlinear_support_final_reaction", lift, "N");
                            if (bearing > 0.0 && !active) || (bearing < 0.0 && active) {
                                wrong.push((origin, mode, sense, translated, steps, bearing, "wrong state"));
                                continue;
                            }
                            let fz = rows(&out).iter().find(|r| r["kind"] == "support_reaction_component_v2"
                                && r["entity_ref"] == lift && r["metadata"]["component"] == "Fz").unwrap();
                            assert_eq!(fz["value"].as_f64(), Some(force));
                            assert_eq!(force, sense * bearing.max(0.0));
                            let vertical = sense * load - force;
                            for (direction, unit, expected) in [("Fz", "N", vertical), ("My", "N*m", -4.0 * vertical)] {
                                let anchor = rows(&out).iter().find(|r| r["kind"] == "support_reaction_component_v2"
                                    && r["entity_ref"] == "support:ANCHOR" && r["metadata"]["component"] == direction).unwrap();
                                assert_eq!(anchor["unit"], unit);
                                assert_eq!(anchor["value"].as_f64(), Some(expected));
                            }
                            let rotation = value(&out, "global_nodal_rotation_y", "node:T", "rad");
                            let tip = if active { seat } else { load / k };
                            let expected = sense * 3.0 * tip / 8.0;
                            assert!((rotation - expected).abs() <= RELATIVE * expected.abs());
                            if bearing != 0.0 {
                                assert!(codes(&out).contains(&"NUMERICAL_INTEGRITY_CHECKS_PASSED".to_owned()));
                            }
                            if bearing < 0.0 {
                                assert!(sense * gap >= 0.0);
                                if steps == 0 {
                                    assert!(sense * gap > 0.0);
                                }
                            } else {
                                assert_eq!(gap, 0.0);
                                assert_eq!(value(&out, "nonlinear_support_final_displacement", lift, "mm"), -sense * seat * 1000.0);
                            }
                        }
                    }
                }
            }
        }
        assert!(wrong.is_empty(), "moving rest load neighbors: {wrong:?}");
    }

    fn normalized(name: &str, id: &str) -> Value {
        let reference: Value = serde_json::from_str(include_str!("../../../reference/supports/motion.json")).unwrap();
        let mut wire = reference["requests"][name]["document"].clone();
        let m = &mut wire["model"];
        m["schema_version"] = json!(open_pipe_stress_product_physics::MODEL_SCHEMA_VERSION);
        m["load_cases"].as_array_mut().unwrap().retain(|c| c["id"] == id);
        assert_eq!(m["load_cases"].as_array().unwrap().len(), 1);
        wire
    }

    fn split_span(m: &mut Value, location: f64) {
        let mut middle = m["nodes"][0].clone();
        middle["id"] = json!("node:M");
        middle["position"]["x"] = json!(location);
        m["nodes"].as_array_mut().unwrap().insert(1, middle);
        let mut a = m["pipe_segments"][0].clone();
        let mut b = a.clone();
        a["to"] = json!("node:M");
        a["id"] = json!("pipe:AM");
        b["from"] = json!("node:M");
        b["id"] = json!("pipe:MT");
        m["pipe_segments"] = json!([a, b]);
    }

    fn strict_bearing(wire: &Value, support: &str, active: bool, reaction: f64, moment: bool) {
        let (unit, component) = if moment { ("N*m", "My") } else { ("N", "Fz") };
        for mode in MODES {
            let out = run(wire, mode);
            settled(&out, support, active);
            let expected = if active { reaction } else { 0.0 };
            assert_eq!(value(&out, "nonlinear_support_final_reaction", support, unit), expected);
            let row = rows(&out).iter().find(|r| r["kind"] == "support_reaction_component_v2"
                && r["entity_ref"] == support && r["metadata"]["component"] == component).unwrap();
            assert_eq!(row["value"].as_f64(), Some(expected));
            assert_eq!(row["unit"], unit);
        }
    }

    #[test]
    fn motion_and_signed_load_decide_contact_with_either_seed() {
        let mut original = normalized("b1", "load:BOUNDARY");
        let force = original["model"]["load_cases"][0]["primitive_loads"][0]["magnitude"]["value"].as_f64().unwrap();
        let k = -force * 1024.0;
        let drop = 1.0_f64 / 1024.0;
        for offset in [-1, 1, 3, 5, 39, 41, 49, 50, 51, 57, 59] {
            let seat = f64::from_bits(drop.to_bits().checked_add_signed(offset).unwrap());
            let nearest = k * seat;
            let remainder = k.mul_add(seat, -nearest);
            assert_ne!(remainder, 0.0);
            let lower = if remainder < 0.0 { nearest.next_down() } else { nearest };
            for p in [lower, lower.next_up()] {
                let bearing = (p - nearest) - remainder;
                let case = &mut original["model"]["load_cases"][0]["primitive_loads"];
                case[0]["magnitude"]["value"] = json!(-p);
                case[1]["magnitude"]["value"] = json!(-seat);
                for seed in ["inactive", "active"] {
                    original["model"]["supports"][1]["nonlinear"]["initial_state"] = json!(seed);
                    strict_bearing(&original, "support:LIFT", bearing > 0.0, bearing, false);
                    if offset == 50 {
                        strict_bearing(&boundary_motion(original.clone()), "support:LIFT", bearing > 0.0, bearing, false);
                    }
                }
            }
        }
    }

    #[test]
    fn subdividing_the_run_or_loading_an_orthogonal_direction_preserves_bearing() {
        let wire = normalized("b1", "load:BOUNDARY");
        let tie = -wire["model"]["load_cases"][0]["primitive_loads"][0]["magnitude"]["value"].as_f64().unwrap();
        for load in [tie.next_down(), tie.next_up()] {
            for axial in [None, Some(1.0), Some(100.0)] {
                let mut wire = wire.clone();
                let m = &mut wire["model"];
                m["load_cases"][0]["primitive_loads"][0]["magnitude"]["value"] = json!(-load);
                if let Some(p) = axial {
                    m["load_cases"][0]["primitive_loads"].as_array_mut().unwrap()
                        .push(force_load("load:X", "node:T", "global_x", p));
                } else {
                    split_span(m, 2.0);
                }
                for seed in ["active", "inactive"] {
                    wire["model"]["supports"][1]["nonlinear"]["initial_state"] = json!(seed);
                    strict_bearing(&wire, "support:LIFT", load > tie, load - tie, false);
                }
            }
        }
    }

    #[test]
    fn the_formed_section_and_span_determine_the_load_at_lift_off() {
        // Why: the rounded stiffness coefficients give the opposite sign on the lower loads.
        let e = 171798691840.0_f64;
        for (wire, length, inertia, lower) in [
            (request(B1, "load:BOUNDARY", 1.0), 4.0, 3.2131883720678586e-5, 252.695415782207_f64),
            (normalized("b1", "load:BOUNDARY"), 5.0, 7.226429887239975e-5, 290.9745003049937),
        ] {
            for p in [lower, lower.next_up()] {
                let action = if length == 4.0 {
                    (-3.0*e/65536.0).mul_add(inertia, p)
                } else {
                    p.mul_add(125.0, -(3.0*e*inertia/1024.0)) / 125.0
                };
                assert_eq!(action > 0.0, p > lower);
                for sense in [-1.0, 1.0] {
                    let mut wire = wire.clone();
                    let m = &mut wire["model"];
                    m["nodes"][1]["position"]["x"] = json!(length);
                    let loads = &mut m["load_cases"][0]["primitive_loads"];
                    loads[0]["magnitude"]["value"] = json!(-sense * p);
                    loads[1]["magnitude"]["value"] = json!(-sense / 1024.0);
                    if sense < 0.0 {
                        m["supports"][1]["nonlinear"]["contact_when"] = json!("negative_reaction");
                    }
                    for seed in ["active", "inactive"] {
                        wire["model"]["supports"][1]["nonlinear"]["initial_state"] = json!(seed);
                        strict_bearing(&wire, "support:LIFT", action > 0.0, sense * action, false);
                    }
                }
            }
        }
    }

    #[test]
    fn a_separate_load_can_reverse_contact_without_changing_the_rounded_total() {
        let mut wire = normalized("b1", "load:BOUNDARY");
        let loads = &mut wire["model"]["load_cases"][0]["primitive_loads"];
        let lower = 568.3095709081971_f64;
        let extra = 2.0_f64.powi(-44).next_down();
        assert_eq!(lower + extra, lower);
        let drop = 0.0009765625000000108;
        let k = 624862981389945.0_f64 / 1073741824.0;
        let bearing = extra - k.mul_add(drop, -lower);
        assert!(bearing > 0.0);
        loads[0]["magnitude"]["value"] = json!(-lower);
        loads[1]["magnitude"]["value"] = json!(-drop);
        strict_bearing(&wire, "support:LIFT", false, 0.0, false);
        wire["model"]["load_cases"][0]["primitive_loads"].as_array_mut().unwrap()
            .push(force_load("load:tail", "node:T", "global_z", -extra));
        strict_bearing(&wire, "support:LIFT", true, bearing, false);
        wire["model"]["load_cases"][0]["primitive_loads"].as_array_mut().unwrap().reverse();
        strict_bearing(&wire, "support:LIFT", true, bearing, false);
    }

    #[test]
    fn rounding_a_member_length_or_station_can_reverse_first_contact() {
        // Why: these independent rational projections retain both words of the coordinate differences.
        for (root, middle, tip, load, reaction) in [
            (-f64::EPSILON, None, 4.0, 568.3095709081971, 3.7914922928285144e-14),
            (0.0, None, 4.0_f64.next_up(), 568.3095709081967, -1.9217923404857525e-14),
            (-2.0, Some(f64::EPSILON), 2.0, 1818.5906269062307, 5.684343405039885e-14),
        ] {
            let mut wire = normalized("b1", "load:BOUNDARY");
            let m = &mut wire["model"];
            m["nodes"][0]["position"]["x"] = json!(root);
            m["nodes"][1]["position"]["x"] = json!(tip);
            if let Some(x) = middle {
                split_span(m, x);
                m["load_cases"][0]["primitive_loads"][0]["target"]["node"] = json!("node:M");
            }
            let loads = &mut m["load_cases"][0]["primitive_loads"];
            loads[0]["magnitude"]["value"] = json!(-load);
            loads[1]["magnitude"]["value"] = json!(-0.0009765625000000108);
            strict_bearing(&wire, "support:LIFT", reaction > 0.0, reaction, false);
        }
    }

    #[test]
    fn midpoint_forces_and_a_rotating_seat_retain_their_signed_work() {
        // Why: each multiplier is the loaded station's translation per unit of the restrained tip motion.
        let ei = 208287660463315.0_f64 / 16777216.0;
        for (name, case, support, tie, multiplier) in [
            ("a1", "load:BOUNDARY", "support:PROP", 3.0*ei/20480.0, 5.0/16.0),
            ("a1", "load:ROT-BOUNDARY", "support:PROP", 3.0*ei/20480.0, 5.0/16.0),
            ("b1_rot", "load:ACTIVE", "support:LIFT", ei/16384.0, -2.0),
            ("b1_rot", "load:LIFTED", "support:LIFT", ei/4096.0, -2.0),
            ("d1", "load:BOUNDARY", "support:TIP", 3.0*ei/4096.0, 0.5),
            ("d1_translated", "load:BOUNDARY", "support:TIP", 3.0*ei/4096.0, 0.5),
            ("d3", "load:ACTIVE", "support:TIP", 3.0*ei/8192.0, 0.5),
        ] {
            let mut wire = normalized(name, case);
            for load in [tie.next_down(), tie.next_up()] {
                wire["model"]["load_cases"][0]["primitive_loads"][0]["magnitude"]["value"] = json!(-load);
                for seed in ["active", "inactive"] {
                    wire["model"]["supports"][1]["nonlinear"]["initial_state"] = json!(seed);
                    strict_bearing(&wire, support, load > tie, (load - tie) * multiplier, name != "a1");
                }
            }
        }
    }

    #[test]
    fn a_strict_tip_moment_survives_cancellation_against_imposed_translation() {
        let mut wire = request(D1, "load:BOUNDARY", 1.0);
        let force = &mut wire["model"]["load_cases"][0]["primitive_loads"][0]["magnitude"]["value"];
        *force = json!(force.as_f64().unwrap().next_down().next_down());
        let p = -force.as_f64().unwrap();
        // Why: the opposing fixed-end actions differ only in the low word of the product.
        let e = 171798691840.0_f64;
        let inertia = f64::from_bits(0x3f00_d8ab_1e2f_9481);
        let drop = 1.0 / 1024.0;
        let moment = (-3.0 * e * drop / 8.0).mul_add(inertia, p / 2.0);
        assert_eq!(moment, 2.0_f64.powi(-45));
        let tip = p / 2.0 - 12.0 * e * inertia * drop / 64.0;
        let mid = -drop / 2.0 - p * 64.0 / (192.0 * e * inertia);
        for mode in MODES {
            let out = run(&wire, mode);
            settled(&out, "support:TIP", true);
            let action = |support: &str, component: &str, unit: &str| observed(&out, ("load_case", "load:BOUNDARY"),
                &json!({"quantity":"support_reaction", "entity":support, "component":component, "unit":unit}));
            assert_eq!(value(&out, "nonlinear_support_final_reaction", "support:TIP", "N*m"), moment);
            assert_eq!(action("support:TIP", "My", "N*m"), moment);
            assert!((action("support:TIP", "Fz", "N") - tip).abs() < 1e-8);
            assert!((action("support:ANCHOR", "Fz", "N") - (p - tip)).abs() < 1e-8);
            assert!((action("support:ANCHOR", "My", "N*m") - (4.0 * tip - 2.0 * p - moment)).abs() < 1e-8);
            assert_eq!(value(&out, "global_nodal_displacement_z", "node:T", "mm"), -1000.0 * drop);
            assert_eq!(value(&out, "global_nodal_rotation_y", "node:T", "rad"), 0.0);
            assert!((value(&out, "global_nodal_displacement_z", "node:M", "mm") - mid * 1000.0).abs() < 1e-12);
            assert!((value(&out, "global_nodal_rotation_y", "node:M", "rad") - 3.0 * drop / 8.0).abs() < 1e-15);
        }
    }

    fn assert_cycling(wire: &Value, support: &str) {
        let out = run(wire, PreviewSolverMode::DenseScrutiny);
        assert_eq!(out["status"]["mechanics"], "MODEL_INCOMPLETE");
        assert!(rows(&out).is_empty());
        let diagnostics = out["diagnostics"].as_array().unwrap();
        let blocking = diagnostics.iter().filter(|d| d["severity"] == "blocking").collect::<Vec<_>>();
        assert_eq!(blocking.iter().map(|d| d["code"].as_str().unwrap()).collect::<Vec<_>>(),
            ["NONLINEAR_SUPPORT_NONCONVERGENCE", "SOLVER_SYSTEM_BLOCKED"]);
        let detail = blocking[0]["message"].as_str().unwrap();
        assert!(detail.contains("did not converge after 12 iterations; residual 1 exceeds tolerance 0"));
        assert!(detail.contains(&format!("active-set changed supports: {support}")));
        let summary = diagnostics.iter().find(|d| d["code"] == "NONLINEAR_SUPPORT_LOOP_NOT_CONVERGED").unwrap();
        assert!(summary["message"].as_str().unwrap().contains("completed 12 iteration(s); final residual count 1"));
    }

    #[test]
    fn both_unresolved_cycles_withhold_every_row() {
        assert_cycling(&normalized("b1", "load:BOUNDARY"), "support:LIFT");
        assert_cycling(&normalized("d1", "load:BOUNDARY"), "support:TIP");
    }

    #[test]
    fn translated_tip_rounding_alone_cannot_clear_the_warning() {
        let source = include_str!("../../../reference/validation/references/w16_nonlinear_motion/requests/b1_translated.json");
        let original = request(source, "load:BOUNDARY", 1.0);
        let magnitude = -original["model"]["load_cases"][0]["primitive_loads"][0]["magnitude"]["value"].as_f64().unwrap();
        for mode in MODES {
            let tied = run(&normalized("b1_translated", "load:BOUNDARY"), mode);
            settled(&tied, "support:LIFT", false);
            assert_eq!(tied["numerical_quality"]["status"], "sensitive");
            assert!(codes(&tied).contains(&"NUMERICAL_INTEGRITY_SENSITIVE".to_owned()));
            // Why: unconfirmed motion still reports the iteration's rounded displacement.
            let published = value(&tied, "global_nodal_displacement_z", "node:T", "mm") / 1000.0;
            let observed = value(&tied, "nonlinear_support_final_relative_displacement", "support:LIFT", "mm");
            assert_eq!(observed, (published - 3.0 / 1024.0) * 1000.0);
            assert!(observed > 0.0);
            assert!(tied["diagnostics"].as_array().unwrap().iter().any(|d|
                d["message"].as_str().unwrap().contains("separation not established")));
            for (load, units) in [(magnitude.next_down(), -23.0), (magnitude, -15.0),
                (magnitude.next_up(), -7.0), (magnitude.next_up().next_up(), 1.0)] {
                let mut wire = original.clone();
                wire["model"]["load_cases"][0]["primitive_loads"][0]["magnitude"]["value"] = json!(-load);
                let out = run(&wire, mode);
                // Why: the held reaction advances by eight units of 2^-48 N per load step.
                let force = units * 2.0_f64.powi(-48);
                settled(&out, "support:LIFT", force > 0.0);
                assert_eq!(value(&out, "nonlinear_support_final_reaction", "support:LIFT", "N"), force.max(0.0));
                assert_eq!(out["numerical_quality"]["status"], "checks_passed");
                let evidence = out["diagnostics"].as_array().unwrap().iter()
                    .find(|d| d["code"] == "NUMERICAL_INTEGRITY_CHECKS_PASSED").unwrap();
                assert!(evidence["message"].as_str().unwrap().contains("established at 128-bit precision"));
                if load == magnitude {
                    assert_eq!(value(&out, "nonlinear_support_final_relative_displacement", "support:LIFT", "mm"), 0.0);
                    assert_eq!(value(&out, "nonlinear_support_active_set_iteration_count", "nonlinear_supports", "count"), 2.0);
                }
            }
        }
    }

    #[test]
    fn signed_d1_force_steps_cross_the_tip_moment_boundary() {
        let original = request(D1, "load:BOUNDARY", 1.0);
        let value = original["model"]["load_cases"][0]["primitive_loads"][0]["magnitude"]["value"].as_f64().unwrap();
        let force = value.next_down().next_down();
        assert_eq!(force, -4043.1266525153123);
        for (f, units) in [(force.next_up(), -7.0), (force, 1.0), (force.next_down(), 9.0)] {
            let mut wire = original.clone();
            wire["model"]["load_cases"][0]["primitive_loads"][0]["magnitude"]["value"] = json!(f);
            strict_bearing(&wire, "support:TIP", units > 0.0, units * 2.0_f64.powi(-45), true);
        }
    }
}
