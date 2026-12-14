//! RT-A3 reducer increment 2b on the full reference system (DEL-09-01
//! design §5 RS-R1; DEL-04-07, the eccentric reducer pressure step;
//! DEL-03-05, the eccentric reducer offset and rigid component
//! stiffness scaling): the RS-R1
//! connecting path through PP's public entry, with weight, pressure, the
//! temperature modulus state, thermal eigenstrain and boundary motion together,
//! in each of the fixture's four cases with the sections' contents: RS-SUS,
//! RS-OPE (the operating thermal state on the modulus at 210 degC), RS-SAM and
//! RS-OPE-REF (the same thermal state on the 20 degC modulus, specification
//! §8.1), and the combinations RS-EXP = RS-OPE-REF - RS-SUS and
//! RS-dSAM = RS-SAM - RS-SUS. The fixture's fifth case, the hydrotest RS-HYD
//! (§8.3), is solved with them and counted where a check counts every case; its
//! weight takes the test contents, so the weight and recovery relations here,
//! which use the sections' contents, are not stated for it.
//!
//! **Input.** The maintained fixture `fixtures/reference_system/reference_system.json`
//! (read only), which holds RS-R1 and RS-CE1 (DEL-09-01 specification §10):
//! RS-R1 a `reducer` at RS-160 mapping RS-P150 as `mechanics_geometry_only`,
//! the declared offset (0, 0, +25) mm, end sizes 270/220 mm, weight 300 N with
//! its centre of gravity at the body midpoint (global, from the component's
//! node) and the DEC-045 scale 2; RS-CE1 at RS-120, UZ, 9300 N. The test first
//! checks that the fixture's RS-R1 is that record as spec §5 enters it. Its
//! variants change only what they name, and the test checks that: the fixture
//! with `shear_model` switched to `timoshenko_annulus_energy_v1`, the fixture
//! without RS-R1 (the baseline the reducer is measured against), and RS-R1
//! replaced by a rigid surrogate. W is regenerated on each variant by the
//! product's own generator (`self_weight::generate_self_weight_operations`, the
//! producer behind `self_weight_wasm`) with its own source hash, the fixture's
//! requests, and the fixture's rule for `load_sources`; on the fixture itself the
//! regenerated W is the fixture's captured W, payload for payload. A W generated
//! without RS-R1 and solved with it is the stale-weight negative control.
//!
//! **What is independent and what is not.** The closed numerical basis for the
//! eccentric step remains the 27 exact 3-D reference cases bound by
//! `rt_a3_reducer_2b_references.rs`. No independent global solution of the
//! 27-node system exists, and none is claimed. On the full model this file
//! checks the following relations. Loads, geometry and constitutive parameters
//! are computed here from the inputs. Local recovery uses the product's
//! published motions, and section checks use its actions; these consistency
//! relations do not supply independent global displacements or reactions:
//! - total weight and its first moment (EQ-1, EQ-2): the frozen independent
//!   `validation/references/reference_system_r1_ce/` totals, with RS-R1's 300 N
//!   in place of RS-P150's distributed weight, which equal the tranche-1
//!   `validation/references/reference_system/` totals less RS-P150's record plus
//!   300 N at the body midpoint (checked here); RS-OPE-REF carries the same
//!   weight, as `validation/references/reference_system_ope_ref/` binds; EQ-5 on
//!   RS-dSAM; RS-CE1 is one support action among all, counted once. The weight
//!   does not move with the supports: `validation/references/reference_system_arrangement/`
//!   binds the same totals to the present arrangement;
//! - the generated W: every member intensity equals the record's section
//!   weight per length, RS-P150 has none, and RS-R1's wrench is F = (0, 0, -300) N
//!   with M = r x F;
//! - local formation and recovery on the body and both neighbours. The product's
//!   published end wrenches equal an independently assembled member stiffness
//!   (s*E, s*G on the nominal annulus, kappa_E, frame from the chord and
//!   y_reference) times the product's displacements, less the independently
//!   formed eigen actions: thermal s*E*A_n*alpha*dT at the case's modulus
//!   state (read from the case's element states: 188.3 GPa interpolated at
//!   210 degC in RS-OPE, the 20 degC point's 200 GPa in RS-OPE-REF), the unscaled
//!   Poisson pair 2*nu*p*A_i, and the uniform weight from
//!   the reference record on the neighbours only. The tolerance is an a priori
//!   rounding bound, 1e-12 of the sum of the absolute terms. This checks the
//!   relation, not the displacements;
//! - nodal equilibrium at RS-150 and RS-160 against independently formed caps
//!   -p*A_i*s at the actual nodes along each member's own axis, plus the
//!   RS-R1 weight wrench. No other force or moment acts, so no p*A*e term
//!   exists;
//! - body station statics, wall/effective force, stress, extreme and Lamé
//!   relations on both section bases, and the reference-section record;
//! - mutants of the recovery and equilibrium checks that miss by orders of
//!   magnitude: among them, RS-OPE recovered on RS-SUS's modulus, RS-OPE-REF on
//!   RS-OPE's hot modulus, and either thermal case without its thermal strain.
//!   These show that the checks discriminate. They are not references.
//!
//! Product consistency controls, which are not mathematical references, are
//! the diagnostics against the fixture without RS-R1 solved alike and a
//! rigid-family surrogate with the same body, scale and weight but no
//! reducer branch, which gives bit-identical rows.
use open_pipe_stress_canonical_json::canonical_json;
use open_pipe_stress_product_physics::result_export::{reader_verdict, semantic_contract};
use open_pipe_stress_product_physics::self_weight::{
    component_load_id, generate_self_weight_operations, inspect_applied_self_weight, AppliedSelfWeightState, SelfWeightGravity,
    SelfWeightRequest, COMPONENT_WEIGHT_METHOD, COMPONENT_WEIGHT_SCOPE, GENERATED_METHOD,
};
use open_pipe_stress_product_physics::{run_linear_static_preview_value_with_mode, PreviewModel, PreviewSolverMode};
use open_pipe_stress_units::{canonical_unit, convert_for_dimension, unit_by_symbol, Dimension};
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use std::collections::{BTreeMap, HashMap};

const FIXTURE: &str = include_str!("../../../reference/fixtures/reference_system/reference_system.json");
const WEIGHT_REFERENCES: &str = include_str!("../../../reference/validation/references/reference_system_r1_ce/references.json");
/// The tranche-1 record (RS-P150 a plain member, no RS-R1), for the replacement relation only.
const TRANCHE1_REFERENCES: &str = include_str!("../../../reference/validation/references/reference_system/references.json");
const MODES: [PreviewSolverMode; 2] = [PreviewSolverMode::SparseInteractive, PreviewSolverMode::DenseScrutiny];
const EB: &str = "euler_bernoulli";
const TIMO: &str = "timoshenko_annulus_energy_v1";
const R1: &str = "component:RS-R1";
const BODY: &str = "pipe:RS-P150";
const N: &str = "node:RS-160";
const F: &str = "node:RS-150";
const CASES: [&str; 4] = ["load:RS-SUS", "load:RS-OPE", "load:RS-SAM", "load:RS-OPE-REF"];
/// Every case of the fixture, the hydrotest RS-HYD included: what a per-case count counts.
const FIXTURE_CASES: [&str; 5] = ["load:RS-SUS", "load:RS-OPE", "load:RS-SAM", "load:RS-OPE-REF", "load:RS-HYD"];
/// RS-CE1's node and entered constant load (spec §6).
const CE1_NODE: &str = "node:RS-120";
const CE1_LOAD_N: f64 = 9300.0;
/// The cases whose integrity code the RT-S3 test below states. RS-CE1's applied
/// load and support action, KR-03's identity, are stated in every case of
/// `CASES`, RS-OPE-REF's from the entered load alone; RS-OPE-REF's equilibrium
/// is checked with the others in `check_eq`.
const STANDING_CASES: [&str; 3] = ["load:RS-SUS", "load:RS-OPE", "load:RS-SAM"];
const SOURCE: &str = "invented user value, DEL-09-01";
const R1_WEIGHT_N: f64 = 300.0;
const R1_SCALE: f64 = 2.0;
/// The a priori rounding allowance of the local relations (about 4500 ulp of
/// the sum of the absolute terms).
const LOCAL: f64 = 1e-12;
/// The fixture's EQ criterion (DEC-024/DEC-026).
const EQ: f64 = 1e-9;
const STATIONS: [(&str, f64); 5] = [("end_i", 0.0), ("quarter_1", 0.25), ("midspan", 0.5), ("quarter_3", 0.75), ("end_j", 1.0)];
const BASES: [&str; 2] = ["nominal_section", "reduced_section"];

// ------------------------------------------------------------------ the variants

fn fixture() -> Value {
    serde_json::from_str(FIXTURE).unwrap()
}

fn q(value: f64, unit: &str) -> Value {
    json!({"value": value, "unit": unit})
}

fn position(model: &Value, node: &str) -> [f64; 3] {
    let n = model["nodes"].as_array().unwrap().iter().find(|n| n["id"] == node).unwrap_or_else(|| panic!("no {node}"));
    let p = &n["position"];
    [p["x"].as_f64().unwrap(), p["y"].as_f64().unwrap(), p["z"].as_f64().unwrap()]
}

fn sub(a: [f64; 3], b: [f64; 3]) -> [f64; 3] {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}

fn add(a: [f64; 3], b: [f64; 3]) -> [f64; 3] {
    [a[0] + b[0], a[1] + b[1], a[2] + b[2]]
}

fn scale(a: [f64; 3], s: f64) -> [f64; 3] {
    [a[0] * s, a[1] * s, a[2] * s]
}

fn dot(a: [f64; 3], b: [f64; 3]) -> f64 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

fn cross(a: [f64; 3], b: [f64; 3]) -> [f64; 3] {
    [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]]
}

fn norm(a: [f64; 3]) -> f64 {
    dot(a, a).sqrt()
}

fn abs3(a: [f64; 3]) -> f64 {
    a[0].abs() + a[1].abs() + a[2].abs()
}

/// Spec §5 "CoG at the body midpoint", entered from the component's node in
/// global axes (R10): the decimal midpoint (6, 20.2, 6.9875) m less RS-160
/// (6, 20.4, 6.975) m, as the generator converts it (exact decimals, then
/// binary64). `check_variant` checks it against the node geometry.
const R1_COG: [f64; 3] = [0.0, -0.2, 0.0125];

/// RS-R1 as spec §5 enters it, in the record shape the generator gives the
/// rigid family (`components()`), kind `reducer`, with the declared offset.
/// `surrogate`: the same body, scale, weight and CoG as a `rigid` component
/// without an offset (the consistency control).
fn r1(surrogate: bool) -> Value {
    let cog = R1_COG;
    let mut geometry = json!({"rigid_pipe_ref": BODY, "rigid_body_length": q(0.160625f64.sqrt(), "m"),
        "end_a_size": q(270.0, "mm"), "end_b_size": q(220.0, "mm"),
        "connection_end_a_reference": "node:RS-150 (body end on RS-P150)", "connection_end_b_reference": "node:RS-160 (body end on RS-P150)",
        "stiffness_behavior_reference": format!("rigid body, user stiffness scale {R1_SCALE:.1} (DEC-045); {SOURCE}"),
        "weight": q(R1_WEIGHT_N, "N"), "center_of_gravity": {"x": cog[0], "y": cog[1], "z": cog[2], "unit": "m"},
        "rigid_component_source_reference": SOURCE});
    if !surrogate {
        geometry["eccentric_offset"] = json!({"x": 0.0, "y": 0.0, "z": 25.0, "unit": "mm"});
    }
    json!({"id": R1, "label": "Reducer R1", "kind": if surrogate { "rigid" } else { "reducer" }, "node": N, "geometry": geometry,
        "modifiers": {"stiffness_scaling_user_value": q(R1_SCALE, "none"), "source_reference": SOURCE},
        "mechanics_interface": {"solver_consumption": "mechanics_geometry_only"},
        "provenance": fixture()["components"][0]["provenance"].clone()})
}

/// Every pipe the fixture's W requests select: every member but the span the
/// expansion joint replaces.
fn weighted_pipes(model: &Value) -> Vec<String> {
    let replaced: Vec<&Value> = model["components"].as_array().unwrap().iter()
        .filter_map(|c| c.get("objective_connector").map(|o| &o["topology"]["span_ref"])).collect();
    assert_eq!(replaced, [&json!("pipe:RS-P180")]);
    model["pipe_segments"].as_array().unwrap().iter().map(|p| p["id"].as_str().unwrap().to_string())
        .filter(|p| p != "pipe:RS-P180").collect()
}

/// Whether two records are equal, numbers compared by value (the fixture
/// writes integral inputs such as RS-R1's 300 N as JSON integers).
fn same_record(a: &Value, b: &Value) -> bool {
    match (a, b) {
        (Value::Number(x), Value::Number(y)) => x.as_f64() == y.as_f64(),
        (Value::Object(x), Value::Object(y)) => x.len() == y.len() && x.iter().all(|(k, v)| y.get(k).is_some_and(|w| same_record(v, w))),
        (Value::Array(x), Value::Array(y)) => x.len() == y.len() && x.iter().zip(y).all(|(v, w)| same_record(v, w)),
        _ => a == b,
    }
}

/// The fixture carries RS-R1 once, immediately before the expansion joint,
/// as the record spec §5 enters (`r1(false)`).
fn check_fixture_r1(model: &Value) {
    let components = model["components"].as_array().unwrap();
    let found: Vec<usize> = components.iter().enumerate().filter(|(_, c)| c["id"] == R1).map(|(i, _)| i).collect();
    assert_eq!(found.len(), 1, "the fixture carries RS-R1 exactly once");
    assert!(same_record(&components[found[0]], &r1(false)), "the fixture's RS-R1 is spec §5's: {:#}", components[found[0]]);
    assert_eq!(components[found[0] + 1]["kind"], "expansion_joint");
}

/// Which RS-R1 a variant carries: the fixture's, none (the baseline), or the
/// rigid surrogate in its place.
#[derive(Clone, Copy, PartialEq, Debug)]
enum Reducer {
    Fixture,
    Without,
    Surrogate,
}

struct Variant {
    model: Value,
    /// The canonical sha256 of the model without cases and combinations (the generator's input).
    source_hash: String,
    scope: Vec<String>,
}

/// The fixture with `shear_model` set and RS-R1 as `reducer` says, with W
/// regenerated on the result.
fn variant(shear: &str, reducer: Reducer) -> Variant {
    let mut model = fixture();
    check_fixture_r1(&model);
    model["pressure_contract"]["shear_model"] = json!(shear);
    let components = model["components"].as_array_mut().unwrap();
    let at = components.iter().position(|c| c["id"] == R1).unwrap();
    match reducer {
        Reducer::Fixture => {}
        Reducer::Without => {
            components.remove(at);
        }
        Reducer::Surrogate => components[at] = r1(true),
    }
    regenerate(model)
}

/// W regenerated by the product's generator on `model` with its own source
/// hash, the fixture's requests and the fixture's `load_sources` rule.
fn regenerate(mut model: Value) -> Variant {
    let mut base = model.clone();
    base["load_cases"] = json!([]);
    base["combinations"] = json!([]);
    let source_hash = format!("sha256:{:x}", Sha256::digest(canonical_json(&base).as_bytes()));
    let mut scope = Vec::new();
    let typed: PreviewModel = serde_json::from_value(base).expect("the variant parses");
    let pipes = weighted_pipes(&model);
    for case in model["load_cases"].as_array_mut().unwrap() {
        // The fixture's rule: one source per primitive, factor 1.
        let sources: Vec<Value> = case["primitive_loads"].as_array().unwrap().iter().map(|l| json!({"source_ref": l["id"], "factor": 1.0})).collect();
        assert_eq!(case["analysis_state"]["load_sources"], json!(sources), "the fixture's load_sources rule");
        let request = SelfWeightRequest {
            case_id: case["id"].as_str().unwrap().into(),
            label: case["label"].as_str().unwrap().into(),
            pipe_refs: pipes.clone(),
            gravity: SelfWeightGravity { value: -9.80665, unit: "m/s^2".into(), axis: "global_z".into() },
            provenance: case["provenance"].as_str().unwrap().into(),
            source_model_hash: source_hash.clone(),
        };
        let plan = generate_self_weight_operations(&typed, &request).unwrap_or_else(|d| panic!("self-weight generation refused: {d:?}"));
        assert!(plan.warnings.is_empty(), "{:?}", plan.warnings);
        assert_eq!(plan.changes[0].change_kind, "create_load_case");
        assert!(plan.changes[1..].iter().all(|c| c.change_kind == "create_primitive_load"));
        let drafted: Value = serde_json::from_str(&plan.changes[0].after).unwrap();
        for key in ["id", "label", "kind", "status", "provenance"] {
            assert_eq!(drafted[key], case[key], "{key}: the drafted case record is the fixture's");
        }
        scope.push(plan.scope_label.clone());
        let loads: Vec<Value> = plan.changes[1..].iter().map(|c| serde_json::from_str(&c.after).unwrap()).collect();
        case["analysis_state"]["load_sources"] = json!(loads.iter().map(|l| json!({"source_ref": l["id"], "factor": 1.0})).collect::<Vec<_>>());
        case["primitive_loads"] = json!(loads);
    }
    Variant { model, source_hash, scope }
}

fn solve(model: &Value, mode: PreviewSolverMode) -> Value {
    serde_json::to_value(run_linear_static_preview_value_with_mode(json!({"model": model, "materials": []}), mode).expect("the entry accepts the document")).unwrap()
}

fn diagnostics(envelope: &Value) -> &Vec<Value> {
    envelope["diagnostics"].as_array().unwrap()
}

fn with_code<'a>(envelope: &'a Value, code: &str) -> Vec<&'a Value> {
    diagnostics(envelope).iter().filter(|d| d["code"] == code).collect()
}

fn blocking(envelope: &Value) -> Vec<String> {
    diagnostics(envelope).iter().filter(|d| d["severity"] == "blocking").map(|d| format!("{}: {}", d["code"], d["message"])).collect()
}

fn code_counts(envelope: &Value) -> BTreeMap<(String, String), i64> {
    let mut counts = BTreeMap::new();
    for d in diagnostics(envelope) {
        *counts.entry((d["code"].as_str().unwrap().to_string(), d["severity"].as_str().unwrap().to_string())).or_insert(0) += 1;
    }
    counts
}

// ------------------------------------------------------------------ rows

/// Published rows by (kind, entity, basis ref).
struct Rows<'a> {
    by: HashMap<(&'a str, &'a str, &'a str), Vec<&'a Value>>,
}

fn section_basis(row: &Value) -> &str {
    row["metadata"]["basis"].as_str().unwrap_or("").split("; section_basis=").nth(1).unwrap_or("")
}

impl<'a> Rows<'a> {
    fn new(envelope: &'a Value) -> Self {
        let mut by: HashMap<_, Vec<&Value>> = HashMap::new();
        for r in envelope["results"].as_array().unwrap() {
            let basis = r["basis_ref"]["ref_id"].as_str().unwrap_or("");
            by.entry((r["kind"].as_str().unwrap(), r["entity_ref"].as_str().unwrap(), basis)).or_default().push(r);
        }
        Rows { by }
    }

    fn get(&self, kind: &str, entity: &str, basis: &str, location: Option<&str>, component: Option<&str>, section: &str) -> f64 {
        let found: Vec<_> = self.by.get(&(kind, entity, basis)).map(|v| v.as_slice()).unwrap_or(&[]).iter()
            .filter(|r| location.is_none_or(|l| r["metadata"]["location"] == l) && component.is_none_or(|c| r["metadata"]["component"] == c) && section_basis(r) == section)
            .collect();
        assert_eq!(found.len(), 1, "{kind} {entity} {basis} {location:?} {component:?} [{section}]: {} rows", found.len());
        found[0]["value"].as_f64().unwrap()
    }

    /// The node's six global motions, SI (translation rows are mm).
    fn motion(&self, node: &str, basis: &str) -> [f64; 6] {
        let mut u = [0.0; 6];
        for (k, axis) in ["x", "y", "z"].iter().enumerate() {
            let (kt, kr) = (format!("global_nodal_displacement_{axis}"), format!("global_nodal_rotation_{axis}"));
            let t = &self.by[&(kt.as_str(), node, basis)];
            assert_eq!(t.len(), 1);
            assert_eq!(t[0]["unit"], "mm");
            u[k] = t[0]["value"].as_f64().unwrap() / 1000.0;
            let r = &self.by[&(kr.as_str(), node, basis)];
            assert_eq!(r.len(), 1);
            assert_eq!(r[0]["unit"], "rad");
            u[3 + k] = r[0]["value"].as_f64().unwrap();
        }
        u
    }

    /// The published global end wrench of a member at one end (node on member).
    fn global_end(&self, pipe: &str, basis: &str, location: &str) -> [f64; 6] {
        let mut w = [0.0; 6];
        for (k, c) in ["Fx", "Fy", "Fz"].iter().enumerate() {
            w[k] = self.get("element_global_end_force_v1", pipe, basis, Some(location), Some(c), "");
        }
        for (k, c) in ["Mx", "My", "Mz"].iter().enumerate() {
            w[3 + k] = self.get("element_global_end_moment_v1", pipe, basis, Some(location), Some(c), "");
        }
        w
    }

    /// The published element-local end-DOF actions (axial: the wall endpoint action).
    fn local_end(&self, pipe: &str, basis: &str, location: &str) -> [f64; 6] {
        [
            self.get("pipe_wall_endpoint_action_v2", pipe, basis, Some(location), Some("wall_axial_end_action"), ""),
            self.get("element_local_shear_force_y", pipe, basis, Some(location), None, ""),
            self.get("element_local_shear_force_z", pipe, basis, Some(location), None, ""),
            self.get("element_local_torsional_moment", pipe, basis, Some(location), None, ""),
            self.get("element_local_bending_moment_y", pipe, basis, Some(location), None, ""),
            self.get("element_local_bending_moment_z", pipe, basis, Some(location), None, ""),
        ]
    }
}

// ------------------------------------------------------------------ independent member model

struct Section {
    ro: f64,
    ri_nominal: f64,
    ri_reduced: f64,
    an: f64,
    i: f64,
    ai: f64,
    kappa: f64,
}

fn mm(v: &Value) -> f64 {
    assert_eq!(v["unit"], "mm");
    v["value"].as_f64().unwrap() / 1000.0
}

/// The annulus from the authored section (D-5: stiffness on the nominal wall,
/// the pressure bore on the wall less mill tolerance and corrosion allowance),
/// with the energy-matched annular shear factor kappa_E.
fn section(model: &Value, pipe: &str, nu: f64) -> Section {
    let s = &model["pipe_segments"].as_array().unwrap().iter().find(|p| p["id"] == pipe).unwrap()["section"];
    let (d, t, cm, ca) = (mm(&s["outside_diameter"]), mm(&s["wall_thickness"]), mm(&s["mill_tolerance"]), mm(&s["corrosion_allowance"]));
    let ro = d / 2.0;
    let ri_nominal = ro - t;
    let ri_reduced = ro - ((t - cm) - ca);
    let m2 = (ri_nominal / ro).powi(2);
    let (a, b, n1) = (1.0 + m2, 1.0 - m2, 1.0 + nu);
    let c = (8.0 * nu + 14.0) * nu + 7.0;
    let kappa = 6.0 * n1 * n1 * a * a / (c * b * b + 48.0 * m2 * n1 * n1);
    let pi = std::f64::consts::PI;
    Section { ro, ri_nominal, ri_reduced, an: pi * (ro * ro - ri_nominal * ri_nominal), i: pi / 4.0 * (ro.powi(4) - ri_nominal.powi(4)),
        ai: pi * ri_reduced * ri_reduced, kappa }
}

/// The case's material state for one member, read from its element state:
/// (E, nu, free thermal strain).
fn member_state(model: &Value, case: &str, pipe: &str) -> (f64, f64, f64) {
    let material = &model["materials"][0];
    let gpa = |v: &Value| {
        assert_eq!(v["unit"], "GPa");
        v["value"].as_f64().unwrap() * 1e9
    };
    let points: Vec<(f64, f64, f64, String)> = material["temperature_points"].as_array().unwrap().iter()
        .map(|p| (p["temperature"]["value"].as_f64().unwrap(), gpa(&p["elastic_modulus"]), p["poisson_ratio"]["value"].as_f64().unwrap(), p["id"].as_str().unwrap().to_string()))
        .collect();
    let case = model["load_cases"].as_array().unwrap().iter().find(|c| c["id"] == case).unwrap();
    let state = case["analysis_state"]["element_states"].as_array().unwrap().iter().find(|s| s["pipe_ref"] == pipe).unwrap();
    let selection = &state["material_selection"];
    let (e, nu) = match selection["kind"].as_str().unwrap() {
        "exact_point" => {
            let p = points.iter().find(|p| selection["point_ref"] == p.3.as_str()).unwrap();
            (p.1, p.2)
        }
        "temperature_interpolation" => {
            assert_eq!(selection["interpolation"], "piecewise_linear");
            let t = selection["temperature"]["value"].as_f64().unwrap();
            let k = points.windows(2).position(|w| w[0].0 <= t && t <= w[1].0).unwrap();
            let (a, b) = (&points[k], &points[k + 1]);
            assert_eq!(a.2, b.2);
            (a.1 + (t - a.0) / (b.0 - a.0) * (b.1 - a.1), a.2)
        }
        other => panic!("unexpected selection {other}"),
    };
    let strain = match state["thermal_state"]["kind"].as_str().unwrap() {
        "unchanged_reference" => 0.0,
        "free_length_state" => {
            let law = material["expansion_laws"].as_array().unwrap().iter().find(|l| l["id"] == state["thermal_state"]["expansion_law_ref"]).unwrap();
            assert_eq!(law["definition"], "engineering_secant");
            assert_eq!(law["data"]["kind"], "constant");
            let alpha = law["data"]["coefficient"]["value"].as_f64().unwrap();
            alpha * (state["operating_temperature"]["value"].as_f64().unwrap() - law["datum_temperature"]["value"].as_f64().unwrap())
        }
        other => panic!("unexpected thermal state {other}"),
    };
    (e, nu, strain)
}

fn case_pressure(model: &Value, case: &str) -> f64 {
    let case = model["load_cases"].as_array().unwrap().iter().find(|c| c["id"] == case).unwrap();
    let p: Vec<f64> = case["pressure_regions"].as_array().unwrap().iter().map(|r| {
        assert_eq!(r["pressure"]["unit"], "kPa");
        r["pressure"]["value"].as_f64().unwrap() * 1000.0
    }).collect();
    assert!(p.windows(2).all(|w| w[0] == w[1]), "one pressure (D-1 unequal closures not exercised here)");
    p[0]
}

/// A member of the RS-R1 neighbourhood: its pipe, ends, scale and the uniform
/// weight it carries (N/m along global -Z; zero on the replaced body).
#[derive(Clone, Copy)]
struct Member {
    pipe: &'static str,
    from: &'static str,
    to: &'static str,
    scale: f64,
    weight_per_length: f64,
}

/// The local frame: x along the chord, y from y_reference made orthogonal to
/// x, z = x × y (the frame the 2b packet's generator uses).
fn frame(model: &Value, m: &Member) -> (f64, [[f64; 3]; 3]) {
    let d = sub(position(model, m.to), position(model, m.from));
    let length = norm(d);
    let x = scale(d, 1.0 / length);
    let y_ref = &model["pipe_segments"].as_array().unwrap().iter().find(|p| p["id"] == m.pipe).unwrap()["y_reference"];
    let y_ref = [y_ref["x"].as_f64().unwrap(), y_ref["y"].as_f64().unwrap(), y_ref["z"].as_f64().unwrap()];
    let y = sub(y_ref, scale(x, dot(y_ref, x)));
    let y = scale(y, 1.0 / norm(y));
    (length, [x, y, cross(x, y)])
}

/// The 12x12 local frame stiffness, Euler-Bernoulli (gas None) or Timoshenko.
fn local_k(length: f64, ea: f64, ei: f64, gj: f64, gas: Option<f64>) -> [[f64; 12]; 12] {
    let mut k = [[0.0; 12]; 12];
    let mut put = |i: usize, j: usize, v: f64| {
        k[i][j] += v;
        if i != j {
            k[j][i] += v;
        }
    };
    put(0, 0, ea / length);
    put(6, 6, ea / length);
    put(0, 6, -ea / length);
    put(3, 3, gj / length);
    put(9, 9, gj / length);
    put(3, 9, -gj / length);
    let phi = gas.map_or(0.0, |gas| 12.0 * ei / (gas * length * length));
    let a = 12.0 * ei / (1.0 + phi) / length.powi(3);
    let b = 6.0 * ei / (1.0 + phi) / length.powi(2);
    let c = (4.0 + phi) * ei / (1.0 + phi) / length;
    let d = (2.0 - phi) * ei / (1.0 + phi) / length;
    // x-y plane (v = u_y, theta = r_z)
    for (i, j, v) in [(1, 1, a), (1, 5, b), (1, 7, -a), (1, 11, b), (5, 5, c), (5, 7, -b), (5, 11, d), (7, 7, a), (7, 11, -b), (11, 11, c)] {
        put(i, j, v);
    }
    // x-z plane (w = u_z, theta = -w')
    for (i, j, v) in [(2, 2, a), (2, 4, -b), (2, 8, -a), (2, 10, -b), (4, 4, c), (4, 8, b), (4, 10, d), (8, 8, a), (8, 10, b), (10, 10, c)] {
        put(i, j, v);
    }
    k
}

/// A deliberate departure of the independent model (a mutant of the check).
#[derive(Clone, Copy, PartialEq, Debug)]
enum Mutant {
    None,
    BodyUnscaled,
    PoissonScaled,
    /// RS-OPE recovered on RS-SUS's (20 degC) modulus.
    ReferenceModulus,
    /// RS-OPE-REF recovered on RS-OPE's (210 degC) modulus.
    HotModulus,
    NoThermalStrain,
    BodyKeepsPipeWeight,
}

/// The independent end actions of one member from the product's
/// displacements: f = k·T·u - f_eq, local and global, with each end-block's
/// rounding bound (the sum of the absolute terms of its three rows).
struct Recovered {
    local: [f64; 12],
    global: [f64; 12],
    bound: [f64; 4],
}

fn recover(model: &Value, rows: &Rows, case: &str, shear: &str, m: &Member, mutant: Mutant) -> Recovered {
    let (length, r) = frame(model, m);
    let (mut e, nu, mut strain) = member_state(model, case, m.pipe);
    let body = m.pipe == BODY;
    if mutant == Mutant::ReferenceModulus {
        e = member_state(model, "load:RS-SUS", m.pipe).0;
    }
    if mutant == Mutant::HotModulus {
        e = member_state(model, "load:RS-OPE", m.pipe).0;
    }
    if mutant == Mutant::NoThermalStrain {
        strain = 0.0;
    }
    let s = if body && mutant == Mutant::BodyUnscaled { 1.0 } else { m.scale };
    let sec = section(model, m.pipe, nu);
    let (se, sg) = (s * e, s * e / (2.0 * (1.0 + nu)));
    let k = local_k(length, se * sec.an, se * sec.i, sg * 2.0 * sec.i, (shear == TIMO).then_some(sg * sec.kappa * sec.an));
    let mut u = [0.0; 12];
    u[..6].copy_from_slice(&rows.motion(m.from, case));
    u[6..].copy_from_slice(&rows.motion(m.to, case));
    let mut ul = [0.0; 12];
    for block in 0..4 {
        for i in 0..3 {
            ul[3 * block + i] = (0..3).map(|j| r[i][j] * u[3 * block + j]).sum();
        }
    }
    // Equivalent nodal actions: thermal (ends pushed apart), the Poisson pair
    // (ends pulled together, no E), and a uniform global -Z load.
    let p = case_pressure(model, case);
    let mut poisson = 2.0 * nu * p * sec.ai;
    if body && mutant == Mutant::PoissonScaled {
        poisson *= s;
    }
    let thermal = se * sec.an * strain;
    let mut fe = [0.0; 12];
    fe[0] = poisson - thermal;
    fe[6] = -poisson + thermal;
    let w = if body && mutant == Mutant::BodyKeepsPipeWeight { body_pipe_weight_per_length() } else { m.weight_per_length };
    let ql = [-w * r[0][2], -w * r[1][2], -w * r[2][2]];
    fe[0] += ql[0] * length / 2.0;
    fe[6] += ql[0] * length / 2.0;
    fe[1] += ql[1] * length / 2.0;
    fe[7] += ql[1] * length / 2.0;
    fe[5] += ql[1] * length * length / 12.0;
    fe[11] -= ql[1] * length * length / 12.0;
    fe[2] += ql[2] * length / 2.0;
    fe[8] += ql[2] * length / 2.0;
    fe[4] -= ql[2] * length * length / 12.0;
    fe[10] += ql[2] * length * length / 12.0;
    let mut local = [0.0; 12];
    let mut bound = [0.0; 4];
    for i in 0..12 {
        local[i] = (0..12).map(|j| k[i][j] * ul[j]).sum::<f64>() - fe[i];
        bound[i / 3] += (0..12).map(|j| (k[i][j] * ul[j]).abs()).sum::<f64>() + fe[i].abs();
    }
    let mut global = [0.0; 12];
    for block in 0..4 {
        for j in 0..3 {
            global[3 * block + j] = (0..3).map(|i| r[i][j] * local[3 * block + i]).sum();
        }
    }
    Recovered { local, global, bound }
}

fn weight_references() -> &'static Value {
    static PARSED: std::sync::OnceLock<Value> = std::sync::OnceLock::new();
    PARSED.get_or_init(|| serde_json::from_str(WEIGHT_REFERENCES).unwrap())
}

/// The independent record's weight per length of a section (N/m).
fn weight_per_length(section: &str) -> f64 {
    let r = weight_references();
    r["sections"].as_array().unwrap().iter().find(|s| s["section"] == section).unwrap()["weight_per_length_N_m"]["value"].as_f64().unwrap()
}

fn body_pipe_weight_per_length() -> f64 {
    weight_per_length("section:RS-S270")
}

fn neighbourhood() -> [Member; 3] {
    [
        Member { pipe: "pipe:RS-P140", from: "node:RS-140", to: F, scale: 1.0, weight_per_length: weight_per_length("section:RS-S270") },
        Member { pipe: BODY, from: F, to: N, scale: R1_SCALE, weight_per_length: 0.0 },
        Member { pipe: "pipe:RS-P160", from: N, to: "node:RS-170", scale: 1.0, weight_per_length: weight_per_length("section:RS-S220") },
    ]
}

/// The largest |observed - recovered| / (LOCAL · bound) over a member's end
/// rows (global wrench, local end-DOF actions).
fn recovery_miss(rows: &Rows, case: &str, m: &Member, rec: &Recovered) -> f64 {
    let mut worst: f64 = 0.0;
    for (end, location) in [(0, "end_i"), (1, "end_j")] {
        let global = rows.global_end(m.pipe, case, location);
        let local = rows.local_end(m.pipe, case, location);
        for k in 0..6 {
            let tol = LOCAL * rec.bound[2 * end + k / 3];
            worst = worst.max((global[k] - rec.global[6 * end + k]).abs() / tol);
            worst = worst.max((local[k] - rec.local[6 * end + k]).abs() / tol);
        }
    }
    worst
}

/// A terminal cap -p·A_i·s_into at `node` of member `m` (s_into: the member's
/// direction into the member from that node).
fn cap(model: &Value, case: &str, m: &Member, node: &str) -> [f64; 3] {
    let (_, r) = frame(model, m);
    let (_, nu, _) = member_state(model, case, m.pipe);
    let into = if node == m.from { r[0] } else { scale(r[0], -1.0) };
    scale(into, -case_pressure(model, case) * section(model, m.pipe, nu).ai)
}

/// The independently formed external wrench at RS-150 and RS-160: the caps at
/// the actual nodes along each member's own axis, plus RS-R1's weight.
fn external(model: &Value, case: &str, node: &str) -> [f64; 6] {
    let [p140, body, p160] = neighbourhood();
    let mut w = [0.0; 6];
    let caps = if node == F { add(cap(model, case, &p140, F), cap(model, case, &body, F)) } else { add(cap(model, case, &body, N), cap(model, case, &p160, N)) };
    w[..3].copy_from_slice(&caps);
    if node == N {
        let force = [0.0, 0.0, -R1_WEIGHT_N];
        let moment = cross(R1_COG, force);
        for k in 0..3 {
            w[k] += force[k];
            w[3 + k] += moment[k];
        }
    }
    w
}

/// Nodal equilibrium: the members' published node-on-member wrenches at the
/// node sum to the external wrench. Returns the largest residual over its
/// allowance (LOCAL times the absolute terms plus the members' recovery bounds).
fn equilibrium_miss(rows: &Rows, case: &str, node: &str, recs: &[Recovered; 3], ext: [f64; 6]) -> f64 {
    let [p140, body, p160] = neighbourhood();
    let ends: [(&Member, &str, usize); 2] = if node == F { [(&p140, "end_j", 1), (&body, "end_i", 0)] } else { [(&body, "end_j", 1), (&p160, "end_i", 0)] };
    let recs: [&Recovered; 2] = if node == F { [&recs[0], &recs[1]] } else { [&recs[1], &recs[2]] };
    let mut worst: f64 = 0.0;
    for part in 0..2 {
        let mut sum = [0.0; 3];
        let mut size = abs3([ext[3 * part], ext[3 * part + 1], ext[3 * part + 2]]);
        for ((m, location, end), rec) in ends.iter().zip(recs) {
            let w = rows.global_end(m.pipe, case, location);
            for k in 0..3 {
                sum[k] += w[3 * part + k];
                size += w[3 * part + k].abs();
            }
            size += rec.bound[2 * end + part];
        }
        for k in 0..3 {
            worst = worst.max((sum[k] - ext[3 * part + k]).abs() / (LOCAL * size));
        }
    }
    worst
}

// ------------------------------------------------------------------ the checks

fn stress_kind(kind: &str) -> bool {
    semantic_contract::pressure_rows_contract()["rows"].as_array().unwrap().iter()
        .any(|r| r["kind"] == kind && r["source_physical_semantic_dimension"] == "stress")
}

/// The structural identity of a variant: the fixture with RS-R1 as `reducer`
/// says, W regenerated and nothing else changed. On the fixture itself (and
/// on the surrogate, which weighs alike) the regenerated W is the fixture's
/// captured W, payload for payload; without RS-R1 it is that W less RS-R1's
/// wrench plus RS-P150's distributed weight.
fn check_variant(v: &Variant, shear: &str, reducer: Reducer) {
    let fixture = fixture();
    let model = &v.model;
    for key in ["nodes", "pipe_segments", "supports", "materials", "sections", "reference_configurations", "combinations", "project", "analysis_status", "schema_version", "document_kind"] {
        assert_eq!(model[key], fixture[key], "{key} unchanged");
    }
    assert_eq!(model["pressure_contract"], json!({"version": "3.0.0", "mode": "exact_pressure_v3", "shear_model": shear}));
    let mut expected_components = fixture["components"].as_array().unwrap().clone();
    let at = expected_components.iter().position(|c| c["id"] == R1).unwrap();
    match reducer {
        Reducer::Fixture => {}
        Reducer::Without => {
            expected_components.remove(at);
        }
        Reducer::Surrogate => expected_components[at] = r1(true),
    }
    assert_eq!(model["components"].as_array().unwrap(), &expected_components, "every other component unchanged");
    // The declared offset is the realized transverse separation from N to F
    // about the neighbours' run axis (both run along +Y), so W-15c can realize it.
    let d = sub(position(model, F), position(model, N));
    assert_eq!(d, [0.0, 20.0 - 20.4, 7.0 - 6.975]);
    let run = [0.0, 1.0, 0.0];
    for (from, to) in [("node:RS-140", F), (N, "node:RS-170")] {
        let t = sub(position(model, to), position(model, from));
        assert_eq!(scale(t, 1.0 / norm(t)), run);
    }
    let mid = scale(add(position(model, F), position(model, N)), 0.5);
    let cog = sub(mid, position(model, N));
    assert!((0..3).all(|k| (cog[k] - R1_COG[k]).abs() <= 1e-14), "the entered CoG is the body midpoint: {cog:?}");
    let transverse = sub(d, scale(run, dot(d, run)));
    assert!((transverse[2] - 0.025).abs() < 1e-15 && transverse[0] == 0.0 && transverse[1] == 0.0, "{transverse:?}");
    assert_eq!(v.scope, vec![COMPONENT_WEIGHT_SCOPE; FIXTURE_CASES.len()]);
    let wpl = |pipe: &str| {
        let section = fixture["pipe_segments"].as_array().unwrap().iter().find(|p| p["id"] == pipe).unwrap()["section_ref"].as_str().unwrap();
        weight_per_length(section)
    };
    for (case, old) in model["load_cases"].as_array().unwrap().iter().zip(fixture["load_cases"].as_array().unwrap()) {
        let id = case["id"].as_str().unwrap();
        for key in ["id", "label", "kind", "status", "provenance", "pressure_regions"] {
            assert_eq!(case[key], old[key], "{id} {key} unchanged");
        }
        for key in ["contract", "reference_configuration_ref", "element_states", "support_states", "history", "provenance"] {
            assert_eq!(case["analysis_state"][key], old["analysis_state"][key], "{id} analysis_state.{key} unchanged");
        }
        let loads = case["primitive_loads"].as_array().unwrap();
        let ids: Vec<&Value> = loads.iter().map(|l| &l["id"]).collect();
        let sources: Vec<&Value> = case["analysis_state"]["load_sources"].as_array().unwrap().iter().map(|s| {
            assert_eq!(s["factor"], 1.0);
            &s["source_ref"]
        }).collect();
        assert_eq!(sources, ids, "{id}: every regenerated primitive is a source, factor 1");
        let payload = |l: &Value| {
            let mut l = l.clone();
            l.as_object_mut().unwrap().remove("provenance");
            l
        };
        let captured: Vec<Value> = old["primitive_loads"].as_array().unwrap().iter().map(payload).collect();
        let body_load = format!("load:self-weight:{}:{id}:{}:{BODY}", id.len(), BODY.len());
        let is_r1 = |l: &Value| l["target"]["type"] == "node" && l["id"].as_str().unwrap().contains(R1);
        assert!(captured.iter().all(|l| l["id"] != body_load.as_str()), "{id}: the fixture's W carries no distributed weight on RS-P150");
        let (component, others): (Vec<&Value>, Vec<&Value>) = loads.iter().partition(|l| is_r1(l));
        if reducer == Reducer::Without {
            assert!(component.is_empty(), "{id}: no RS-R1 load without RS-R1");
            let (body, rest): (Vec<&Value>, Vec<&Value>) = others.iter().partition(|l| l["id"] == body_load.as_str());
            assert_eq!(body.len(), 1, "{id}: RS-P150 weighs as a plain member without RS-R1");
            let w = wpl(BODY);
            assert!((-body[0]["magnitude"]["value"].as_f64().unwrap() - w).abs() <= EQ * w, "{id}: RS-P150's weight per length");
            let kept: Vec<Value> = captured.iter().filter(|l| !is_r1(l)).cloned().collect();
            assert_eq!(rest.iter().map(|l| payload(l)).collect::<Vec<_>>(), kept, "{id}: the rest of W is the fixture's");
            continue;
        }
        // Payloads: the fixture's captured W, the product generator's output on this model.
        assert_eq!(loads.iter().map(payload).collect::<Vec<_>>(), captured, "{id}: the regenerated W is the fixture's captured W");
        let force = [0.0, 0.0, -R1_WEIGHT_N];
        let moment = cross(R1_COG, force);
        let mut expected = vec![("z", force[2])];
        for (k, axis) in ["x", "y", "z"].into_iter().enumerate() {
            if moment[k] != 0.0 {
                expected.push((axis, moment[k]));
            }
        }
        assert_eq!(component.len(), expected.len(), "{id}: {component:#?}");
        for (l, (axis, value)) in component.iter().zip(&expected) {
            assert_eq!(l["target"]["node"], N);
            assert_eq!(l["category"], "weight");
            assert!(l["direction"].as_str().unwrap().ends_with(axis), "{l}");
            assert!((l["magnitude"]["value"].as_f64().unwrap() - value).abs() <= 1e-12 * value.abs(), "{id}: {l} vs {value}");
        }
        assert!((moment[0] - 60.0).abs() < 1e-12 && moment[1] == 0.0 && moment[2] == 0.0, "{moment:?}");
        for l in loads {
            let evidence: Value = serde_json::from_str(l["provenance"].as_str().unwrap()).unwrap();
            assert_eq!(evidence["source_model_hash"], v.source_hash.as_str(), "the provenance binds the variant's input");
            if l["target"]["type"] == "element" {
                assert_eq!(evidence["method"], GENERATED_METHOD);
                let pipe = l["target"]["pipe"].as_str().unwrap();
                assert_ne!(pipe, BODY, "the body's distributed weight is replaced");
                let w = wpl(pipe);
                assert!((-l["magnitude"]["value"].as_f64().unwrap() - w).abs() <= EQ * w, "{pipe}: independent weight per length");
            } else {
                assert_eq!(evidence["method"], COMPONENT_WEIGHT_METHOD);
            }
        }
    }
}

/// The adopted record's totals are the tranche-1 record's less RS-P150's
/// distributed weight plus RS-R1's 300 N at its centre of gravity (both frozen
/// independently; their generator checks this exactly, this checks the copy).
fn check_weight_records(model: &Value) {
    let (adopted, tranche1): (&Value, Value) = (weight_references(), serde_json::from_str(TRANCHE1_REFERENCES).unwrap());
    let p150 = tranche1["members"].as_array().unwrap().iter().find(|m| m["member"] == BODY).unwrap();
    let cog = add(position(model, N), R1_COG);
    let value = |v: &Value| v["value"].as_f64().unwrap();
    let w = value(&tranche1["key_values"]["W_total_N"]) - value(&p150["weight_N"]) + R1_WEIGHT_N;
    assert!((value(&adopted["key_values"]["W_total_N"]) - w).abs() <= 1e-12 * w, "W_total");
    for k in 0..3 {
        let s = value(&tranche1["key_values"]["weight_first_moment_N_m"][k]) - value(&p150["first_moment_N_m"][k]) + R1_WEIGHT_N * cog[k];
        assert!((value(&adopted["key_values"]["weight_first_moment_N_m"][k]) - s).abs() <= 1e-12 * s.abs(), "first moment {k}");
    }
    assert!(adopted["members"].as_array().unwrap().iter().any(|m| m["member"] == "RS-P150" && m["by"] == R1), "RS-R1 replaces RS-P150's weight");
}

/// EQ-1, EQ-2 (each case) and EQ-5 (RS-dSAM) against the independent record
/// of the fixture with RS-R1 and RS-CE1: RS-R1's 300 N at its CoG in place of
/// RS-P150's distributed weight; RS-CE1 one support action, counted once.
fn check_eq(model: &Value, rows: &Rows, label: &str) -> f64 {
    check_weight_records(model);
    let key = &weight_references()["key_values"];
    let weight = key["W_total_N"]["value"].as_f64().unwrap();
    let first: Vec<f64> = (0..3).map(|k| key["weight_first_moment_N_m"][k]["value"].as_f64().unwrap()).collect();
    let mut worst: f64 = 0.0;
    let supports = model["supports"].as_array().unwrap();
    let resultant = |basis: &str| {
        let (mut force, mut moment, mut fs, mut ms) = ([0.0; 3], [0.0; 3], 0.0f64, 0.0f64);
        for s in supports {
            let id = s["id"].as_str().unwrap();
            let get = |c: &str| rows.get("support_reaction_component_v2", id, basis, None, Some(c), "");
            let f = [get("Fx"), get("Fy"), get("Fz")];
            let m = [get("Mx"), get("My"), get("Mz")];
            let lever = cross(position(model, s["node"].as_str().unwrap()), f);
            for k in 0..3 {
                force[k] += f[k];
                moment[k] += m[k] + lever[k];
                fs = fs.max(f[k].abs());
                ms = ms.max(m[k].abs());
            }
        }
        (force, moment, fs, ms)
    };
    let mut check = |what: String, observed: f64, expected: f64, zero_scale: f64| {
        let tol = EQ * if expected != 0.0 { expected.abs() } else { zero_scale };
        assert!((observed - expected).abs() <= tol, "{label} {what}: observed {observed:e}, expected {expected:e}, tolerance {tol:e}");
        worst = worst.max((observed - expected).abs() / tol);
    };
    for case in CASES {
        let (force, moment, fs, ms) = resultant(case);
        check(format!("EQ-1 {case} sum Fz"), force[2], weight, fs);
        check(format!("EQ-2 {case} sum Fx"), force[0], 0.0, fs);
        check(format!("EQ-2 {case} sum Fy"), force[1], 0.0, fs);
        // The reaction moment about the origin is minus the weight's, (-S_y, S_x, 0).
        for (k, expected) in [first[1], -first[0], 0.0].into_iter().enumerate() {
            check(format!("EQ-2 {case} M{k}"), moment[k], expected, ms);
        }
    }
    let (force, moment, fs, ms) = resultant("combination:RS-dSAM");
    for k in 0..3 {
        check(format!("EQ-5 F{k}"), force[k], 0.0, fs);
        check(format!("EQ-5 M{k}"), moment[k], 0.0, ms);
    }
    worst
}

/// The body's station statics and section relations on both bases, from the
/// product's own station actions (no distributed load acts on the body).
fn check_body_sections(model: &Value, rows: &Rows, case: &str, end_j: [f64; 6], scales: (f64, f64), label: &str) -> f64 {
    let [_, body, _] = neighbourhood();
    let (length, _) = frame(model, &body);
    let (_, nu, _) = member_state(model, case, BODY);
    let sec = section(model, BODY, nu);
    let p = case_pressure(model, case);
    let (force_bound, moment_bound) = scales;
    let mut worst: f64 = 0.0;
    let mut close = |what: String, observed: f64, expected: f64, size: f64| {
        let tol = LOCAL * size;
        assert!((observed - expected).abs() <= tol, "{label} {what}: observed {observed:e}, expected {expected:e}, tolerance {tol:e}");
        worst = worst.max((observed - expected).abs() / tol);
    };
    for (station, xi) in STATIONS {
        // The j-side action: the end_i row is the node-on-member action, its negation.
        let sign = if station == "end_i" { -1.0 } else { 1.0 };
        let row = |kind: &str| sign * rows.get(kind, BODY, case, Some(station), None, "");
        let (vy, vz, t, my, mz) = (row("element_local_shear_force_y"), row("element_local_shear_force_z"), row("element_local_torsional_moment"),
            row("element_local_bending_moment_y"), row("element_local_bending_moment_z"));
        let nw = rows.get("pipe_wall_axial_force_v2", BODY, case, Some(station), None, "");
        let a = (1.0 - xi) * length;
        close(format!("{station} N_w"), nw, end_j[0], force_bound);
        close(format!("{station} S"), rows.get("pipe_effective_axial_force_v2", BODY, case, Some(station), None, ""), nw - p * sec.ai, force_bound + p * sec.ai);
        close(format!("{station} V_y"), vy, end_j[1], force_bound);
        close(format!("{station} V_z"), vz, end_j[2], force_bound);
        close(format!("{station} T"), t, end_j[3], moment_bound);
        close(format!("{station} M_y"), my, end_j[4] - a * end_j[2], moment_bound + a * force_bound);
        close(format!("{station} M_z"), mz, end_j[5] + a * end_j[1], moment_bound + a * force_bound);
        for basis in BASES {
            let ri = if basis == "nominal_section" { sec.ri_nominal } else { sec.ri_reduced };
            let ro = sec.ro;
            let pi = std::f64::consts::PI;
            let area = pi * (ro * ro - ri * ri);
            let inertia = pi / 4.0 * (ro.powi(4) - ri.powi(4));
            let z = inertia / ro;
            let hoop = p * (ri * ri + ro * ro) / (ro * ro - ri * ri);
            let size = nw.abs() / area + (my.abs() + mz.abs()) / z + t.abs() * ro / (2.0 * inertia) + hoop;
            let mpa = |kind: &str, component: Option<&str>| 1e6 * rows.get(kind, BODY, case, Some(station), component, basis);
            let sm = rows.get("pipe_axial_membrane_stress_v2", BODY, case, Some(station), None, basis);
            let (sy, sz) = (my / z, mz / z);
            close(format!("{station} [{basis}] membrane"), sm, nw / area, size);
            close(format!("{station} [{basis}] bending y"), mpa("element_local_bending_normal_stress_y", None), sy, size);
            close(format!("{station} [{basis}] bending z"), mpa("element_local_bending_normal_stress_z", None), sz, size);
            close(format!("{station} [{basis}] torsion"), mpa("element_local_torsional_shear_stress", None), t * ro / (2.0 * inertia), size);
            let bending = (sy * sy + sz * sz).sqrt();
            close(format!("{station} [{basis}] sigma+"), mpa("element_local_normal_stress_extreme", Some("sigma_plus")), sm + bending, size);
            close(format!("{station} [{basis}] sigma-"), mpa("element_local_normal_stress_extreme", Some("sigma_minus")), sm - bending, size);
            for (kind, component, expected) in [
                ("pipe_lame_radial_stress_v2", "lame_inner_radial_stress", -p),
                ("pipe_lame_radial_stress_v2", "lame_outer_radial_stress", 0.0),
                ("pipe_lame_hoop_stress_v2", "lame_inner_hoop_stress", hoop),
                ("pipe_lame_hoop_stress_v2", "lame_outer_hoop_stress", 2.0 * p * ri * ri / (ro * ro - ri * ri)),
            ] {
                close(format!("{station} [{basis}] {component}"), rows.get(kind, BODY, case, Some(station), Some(component), basis), expected, size);
            }
        }
    }
    worst
}

/// DEC-045 / W-15 slice d: every stress row of a mapped rigid-family body
/// (RS-R1 at s = 2, the valve and flanges at 10), and only those, carries the
/// reference-section record; no headline lies on a body.
fn check_body_records(model: &Value, envelope: &Value, label: &str) {
    let bodies: BTreeMap<&str, Value> = model["components"].as_array().unwrap().iter()
        .filter(|c| c["geometry"]["rigid_pipe_ref"].is_string())
        .map(|c| (c["geometry"]["rigid_pipe_ref"].as_str().unwrap(),
            json!({"component_ref": c["id"], "stiffness_scale": c["modifiers"]["stiffness_scaling_user_value"]["value"], "section_role": "reference_pipe_section"})))
        .collect();
    assert_eq!(bodies.len(), 4);
    let mut on_r1 = 0;
    for r in envelope["results"].as_array().unwrap() {
        let expected = bodies.get(r["entity_ref"].as_str().unwrap()).filter(|_| stress_kind(r["kind"].as_str().unwrap()));
        assert_eq!(r.get("component_body"), expected, "{label}: {}", r["id"]);
        on_r1 += usize::from(r["entity_ref"] == BODY && expected.is_some());
    }
    assert!(on_r1 > 0, "{label}");
    for key in ["max_open_formula_stress_nominal_section", "max_open_formula_stress_reduced_section"] {
        let location = envelope["summary"][key]["location_ref"].as_str().unwrap();
        assert!(!bodies.contains_key(location), "{label}: {key} on {location}");
    }
}

/// The published formation evidence: the body takes the contract's beam
/// theory (with kappa_E under Timoshenko), realized bends stay Euler-Bernoulli,
/// and RG-R's caps and Poisson pair are formed on the actual chord, unscaled.
fn check_evidence(model: &Value, envelope: &Value, shear: &str, label: &str) {
    let [p140, body, p160] = neighbourhood();
    let evidence = &envelope["contract_evidence"];
    for case in CASES {
        let exact = evidence["exact_cases"].as_array().unwrap().iter().find(|c| c["load_case_id"] == case).unwrap();
        let mut arcs = 0;
        for s in exact["pipe_sections"].as_array().unwrap() {
            let theory = &s["beam_theory"];
            if s["member_kind"] == "realized_arc" {
                arcs += 1;
                assert_eq!(theory, &json!({"model": EB}), "{label} {case} {}: realized bends are Euler-Bernoulli under either model", s["pipe_id"]);
            } else {
                assert_eq!(theory["model"], shear, "{label} {case} {}", s["pipe_id"]);
            }
            if s["pipe_id"] == BODY && shear == TIMO {
                let (_, nu, _) = member_state(model, case, BODY);
                let kappa = section(model, BODY, nu).kappa;
                assert!((theory["shear_factor"].as_f64().unwrap() - kappa).abs() <= 1e-12 * kappa, "{label} {case}: kappa_E {theory} vs {kappa}");
            }
        }
        assert_eq!(arcs, 3, "{label} {case}");
        let p = case_pressure(model, case);
        let (_, nu, _) = member_state(model, case, BODY);
        let ai = section(model, BODY, nu).ai;
        let region = |name: &str| {
            let short = case.trim_start_matches("load:");
            evidence["pressure"].as_array().unwrap().iter().find(|r| r["load_case_id"] == case && r["region_id"] == format!("region:{short}-{name}").as_str()).unwrap()
        };
        let rgr = region("RG-R");
        assert_eq!(rgr["member_pipe_ids"], json!([BODY]));
        let applied = &rgr["applied_loads"].as_array().unwrap()[0];
        let (_, r) = frame(model, &body);
        let close3 = |what: &str, observed: &Value, expected: [f64; 3], size: f64| {
            for k in 0..3 {
                let o = observed[k].as_f64().unwrap();
                assert!((o - expected[k]).abs() <= LOCAL * size, "{label} {case} {what}: {observed} vs {expected:?}");
            }
        };
        close3("RG-R local x (the chord, not the run axis)", &applied["local_x_global"], r[0], 1.0);
        let pair = [applied["eigenload_pair_local_n"][0].as_f64().unwrap(), applied["eigenload_pair_local_n"][1].as_f64().unwrap()];
        assert!((pair[0] - 2.0 * nu * p * ai).abs() <= LOCAL * p * ai && pair[1] == -pair[0], "{label} {case}: the Poisson pair is unscaled, {pair:?}");
        for (name, m, node) in [("RG-R", &body, F), ("RG-R", &body, N), ("RG-3", &p140, F), ("RG-4", &p160, N)] {
            let terminal = region(name)["terminals"].as_array().unwrap().iter().find(|t| t["node_ref"] == node).unwrap();
            assert_eq!(terminal["closure_transfer"], "transfers_to_wall");
            close3(&format!("{name} cap at {node}"), &terminal["closure_pressure_load_global_n"], cap(model, case, m, node), p * ai);
        }
    }
}

const MUTANTS: [Mutant; 6] = [Mutant::BodyUnscaled, Mutant::PoissonScaled, Mutant::ReferenceModulus, Mutant::HotModulus, Mutant::NoThermalStrain, Mutant::BodyKeepsPipeWeight];

/// Whether a mutant departs from `case`'s own state: the modulus mutants in the
/// one case each names, the missing strain in the two thermal cases.
fn mutant_applies(mutant: Mutant, case: &str) -> bool {
    match mutant {
        Mutant::ReferenceModulus => case == "load:RS-OPE",
        Mutant::HotModulus => case == "load:RS-OPE-REF",
        Mutant::NoThermalStrain => matches!(case, "load:RS-OPE" | "load:RS-OPE-REF"),
        _ => true,
    }
}

/// One overlaid, solved configuration: every local and global check; returns
/// the worst fraction of an allowance used per family, and the smallest miss
/// (in allowances) of any mutant.
fn check_configuration(o: &Variant, envelope: &Value, shear: &str, label: &str) -> (BTreeMap<&'static str, f64>, f64) {
    let model = &o.model;
    let rows = Rows::new(envelope);
    let mut worst: BTreeMap<&'static str, f64> = BTreeMap::new();
    let mut weakest = f64::INFINITY;
    let mut note = |family: &'static str, used: f64| {
        let w = worst.entry(family).or_insert(0.0);
        *w = w.max(used);
    };
    note("EQ-1/EQ-2/EQ-5 (1e-9)", check_eq(model, &rows, label));
    for case in CASES {
        let members = neighbourhood();
        let recs = members.map(|m| recover(model, &rows, case, shear, &m, Mutant::None));
        for (m, rec) in members.iter().zip(&recs) {
            let miss = recovery_miss(&rows, case, m, rec);
            assert!(miss <= 1.0, "{label} {case} {}: recovery misses its allowance by {miss:e}", m.pipe);
            note(if m.pipe == BODY { "body recovery" } else { "neighbour recovery" }, miss);
        }
        for node in [F, N] {
            let miss = equilibrium_miss(&rows, case, node, &recs, external(model, case, node));
            assert!(miss <= 1.0, "{label} {case} {node}: equilibrium misses its allowance by {miss:e}");
            note("nodal equilibrium", miss);
        }
        // The j-end block bounds of the body's recovery bound its station actions.
        let end_j = rows.local_end(BODY, case, "end_j");
        note("body sections", check_body_sections(model, &rows, case, end_j, (recs[1].bound[2], recs[1].bound[3]), label));
        // The checks discriminate: each mutant misses by orders of magnitude.
        for mutant in MUTANTS {
            if !mutant_applies(mutant, case) {
                continue;
            }
            let rec = recover(model, &rows, case, shear, &members[1], mutant);
            let miss = recovery_miss(&rows, case, &members[1], &rec);
            assert!(miss > 1e3, "{label} {case} {mutant:?}: the body recovery check does not discriminate ({miss:e})");
            weakest = weakest.min(miss);
        }
        // A p·A·e moment at N, or N's body cap turned to the run axis, breaks equilibrium.
        let p = case_pressure(model, case);
        let ai = section(model, BODY, member_state(model, case, BODY).1).ai;
        let mut extra = external(model, case, N);
        extra[3] += p * ai * 0.025;
        let pae = equilibrium_miss(&rows, case, N, &recs, extra);
        let mut averaged = external(model, case, N);
        let body_cap = cap(model, case, &members[1], N);
        let run_cap = scale([0.0, 1.0, 0.0], p * ai);
        for k in 0..3 {
            averaged[k] += run_cap[k] - body_cap[k];
        }
        let axis = equilibrium_miss(&rows, case, N, &recs, averaged);
        assert!(pae > 1e3 && axis > 1e3, "{label} {case}: equilibrium does not discriminate (pAe {pae:e}, run-axis cap {axis:e})");
        weakest = weakest.min(pae.min(axis));
    }
    // Combinations: RS-EXP = RS-OPE-REF - RS-SUS and RS-dSAM = RS-SAM - RS-SUS
    // on the neighbourhood's motions and end wrenches (the combinations' algebra).
    for (combination, minuend) in [("combination:RS-EXP", "load:RS-OPE-REF"), ("combination:RS-dSAM", "load:RS-SAM")] {
        let record = model["combinations"].as_array().unwrap().iter().find(|c| c["id"] == combination).unwrap();
        assert_eq!((&record["minuend_id"], &record["subtrahend_id"]), (&json!(minuend), &json!("load:RS-SUS")), "{label} {combination}");
        let mut pairs = Vec::new();
        for node in ["node:RS-140", F, N, "node:RS-170"] {
            let (c, a, b) = (rows.motion(node, combination), rows.motion(node, minuend), rows.motion(node, "load:RS-SUS"));
            pairs.extend((0..6).map(|k| (c[k], a[k], b[k])));
        }
        for m in neighbourhood() {
            for location in ["end_i", "end_j"] {
                let (c, a, b) = (rows.global_end(m.pipe, combination, location), rows.global_end(m.pipe, minuend, location), rows.global_end(m.pipe, "load:RS-SUS", location));
                pairs.extend((0..6).map(|k| (c[k], a[k], b[k])));
            }
        }
        for (c, a, b) in pairs {
            assert!((c - (a - b)).abs() <= LOCAL * (a.abs() + b.abs()), "{label} {combination}: {c:e} vs {a:e} - {b:e}");
        }
    }
    (worst, weakest)
}

// ------------------------------------------------------------------ tests

/// The fixture, with its RS-R1 and W regenerated, solves through PP's public
/// entry under both shear models and both solver modes, with RS-R1 realized at
/// scale 2, nothing refused or omitted, the reader's verdict clean, and every
/// local, equilibrium and weight relation above.
#[test]
fn the_fixtures_rs_r1_forms_and_recovers_the_actual_step_on_the_full_reference_system() {
    for shear in [EB, TIMO] {
        let o = variant(shear, Reducer::Fixture);
        check_variant(&o, shear, Reducer::Fixture);
        let baseline = variant(shear, Reducer::Without);
        check_variant(&baseline, shear, Reducer::Without);
        for mode in MODES {
            let label = format!("{shear} {mode:?}");
            let envelope = solve(&o.model, mode);
            assert_eq!(envelope["status"]["mechanics"], "MECHANICS_SOLVED", "{label}: {:#?}", blocking(&envelope));
            assert!(blocking(&envelope).is_empty(), "{label}: {:#?}", blocking(&envelope));
            let verdict = reader_verdict::validate("pressure", &envelope, Some(&o.model), None);
            assert_eq!(verdict["ok"], true, "{label}: {verdict:#?}");
            // RS-R1 realized and scaled, by name.
            let realized = with_code(&envelope, "RIGID_COMPONENT_ECCENTRIC_OFFSET_REALIZED");
            assert_eq!(realized.len(), 1, "{label}");
            assert_eq!(realized[0]["affected_refs"], json!([R1]));
            let scaled: Vec<_> = with_code(&envelope, "RIGID_COMPONENT_STIFFNESS_SCALING_APPLIED").into_iter().filter(|d| d["affected_refs"].as_array().unwrap().contains(&json!(R1))).collect();
            assert_eq!(scaled.len(), 1, "{label}");
            assert!(scaled[0]["message"].as_str().unwrap().contains("scale 2 to mapped member pipe:RS-P150"), "{label}: {}", scaled[0]["message"]);
            // Against the fixture without RS-R1 solved alike: RS-R1 adds
            // exactly those two records, drops one preview-mapping warning per
            // case (RS-P150's replaced distributed weight, five cases) and
            // nothing else, and publishes the same rows.
            let base = solve(&baseline.model, mode);
            assert_eq!(base["status"]["mechanics"], "MECHANICS_SOLVED", "{label} baseline");
            let (with, without) = (code_counts(&envelope), code_counts(&base));
            let mut delta: BTreeMap<(String, String), i64> = BTreeMap::new();
            for key in with.keys().chain(without.keys()) {
                let d = with.get(key).copied().unwrap_or(0) - without.get(key).copied().unwrap_or(0);
                if d != 0 {
                    delta.insert(key.clone(), d);
                }
            }
            let expected: BTreeMap<(String, String), i64> = [
                (("LOAD_CATEGORY_PREVIEW_MAPPED", "warning"), -(FIXTURE_CASES.len() as i64)),
                (("RIGID_COMPONENT_ECCENTRIC_OFFSET_REALIZED", "info"), 1),
                (("RIGID_COMPONENT_STIFFNESS_SCALING_APPLIED", "info"), 1),
            ].into_iter().map(|((c, s), d)| ((c.to_string(), s.to_string()), d)).collect();
            assert_eq!(delta, expected, "{label}");
            let ids = |e: &Value| e["results"].as_array().unwrap().iter().map(|r| r["id"].as_str().unwrap().to_string()).collect::<std::collections::BTreeSet<_>>();
            assert_eq!(ids(&envelope), ids(&base), "{label}: the same rows are published");
            let quality = |e: &Value| e["numerical_quality"]["cases"].as_array().unwrap().iter()
                .map(|c| (c["basis_ref"]["ref_id"].as_str().unwrap().to_string(), c["solve_quality"].as_str().unwrap().to_string())).collect::<Vec<_>>();
            assert_eq!(quality(&envelope), quality(&base), "{label}: the same integrity screens");
            assert_eq!(envelope["numerical_quality"]["status"], base["numerical_quality"]["status"], "{label}");
            eprintln!("{label}: numerical quality {} {:?} (the fixture's without RS-R1)", envelope["numerical_quality"]["status"], quality(&envelope));
            let rows = Rows::new(&envelope);
            for case in CASES.iter().chain(&["combination:RS-EXP", "combination:RS-dSAM"]) {
                assert!(rows.by.keys().any(|(kind, _, basis)| *kind == "support_reaction_component_v2" && basis == case), "{label}: {case}");
            }
            check_body_records(&o.model, &envelope, &label);
            check_evidence(&o.model, &envelope, shear, &label);
            let (worst, weakest) = check_configuration(&o, &envelope, shear, &label);
            eprintln!("RS-R1 full system {label}: largest fraction of allowance used {worst:?}; smallest mutant miss {weakest:e} allowances");
        }
    }
}

/// Negative control: the fixture with RS-R1 but the W generated without it.
/// The component changes which loads the selection generates, so the solve
/// refuses each case's RS-P150 distributed weight as stale and publishes
/// nothing; W must be generated on the model it is solved with.
#[test]
fn rs_r1_with_a_weight_generated_without_it_is_refused_as_stale() {
    let mut model = fixture();
    check_fixture_r1(&model);
    model["load_cases"] = variant(EB, Reducer::Without).model["load_cases"].clone();
    let envelope = solve(&model, PreviewSolverMode::SparseInteractive);
    assert_ne!(envelope["status"]["mechanics"], "MECHANICS_SOLVED");
    let refused: Vec<&Value> = diagnostics(&envelope).iter().filter(|d| d["severity"] == "blocking").collect();
    assert_eq!(refused.len(), FIXTURE_CASES.len(), "{refused:#?}");
    for (d, case) in refused.iter().zip(FIXTURE_CASES) {
        assert_eq!(d["code"], "SELF_WEIGHT_INPUTS_STALE", "{d}");
        let load = format!("load:self-weight:{}:{case}:{}:{BODY}", case.len(), BODY.len());
        assert_eq!(d["affected_refs"], json!([case, load]), "{d}");
    }
    assert!(envelope["results"].as_array().is_none_or(|r| r.is_empty()));
}

/// The eight generated records of RS-R1's weight in the committed fixture, by
/// their exact identities: in each of RS-SUS, RS-OPE, RS-SAM and RS-OPE-REF, its force
/// along Z and its moment about X (r x F with r = (0, -0.2, 0.0125) m and
/// F = (0, 0, -W): only M_x is nonzero). Their values are EQ-1/EQ-2's; this
/// test is freshness only, through the public applied-self-weight check.
const R1_RECORDS: [(&str, &str, &str); 10] = [
    ("load:RS-SUS", "force", "load:self-weight:11:load:RS-SUS:component:15:component:RS-R1:force:z"),
    ("load:RS-SUS", "moment", "load:self-weight:11:load:RS-SUS:component:15:component:RS-R1:moment:x"),
    ("load:RS-OPE", "force", "load:self-weight:11:load:RS-OPE:component:15:component:RS-R1:force:z"),
    ("load:RS-OPE", "moment", "load:self-weight:11:load:RS-OPE:component:15:component:RS-R1:moment:x"),
    ("load:RS-SAM", "force", "load:self-weight:11:load:RS-SAM:component:15:component:RS-R1:force:z"),
    ("load:RS-SAM", "moment", "load:self-weight:11:load:RS-SAM:component:15:component:RS-R1:moment:x"),
    ("load:RS-OPE-REF", "force", "load:self-weight:15:load:RS-OPE-REF:component:15:component:RS-R1:force:z"),
    ("load:RS-OPE-REF", "moment", "load:self-weight:15:load:RS-OPE-REF:component:15:component:RS-R1:moment:x"),
    ("load:RS-HYD", "force", "load:self-weight:11:load:RS-HYD:component:15:component:RS-R1:force:z"),
    ("load:RS-HYD", "moment", "load:self-weight:11:load:RS-HYD:component:15:component:RS-R1:moment:x"),
];

/// Each of RS-R1's ten records is fresh in the committed fixture, and is
/// stale, with an in-place refresh and a blocking SELF_WEIGHT_INPUTS_STALE, after
/// the smallest change of the one input its value is formed from: the force
/// after the entered weight (300 to 301 N, F_z = -W), the moment after the
/// entered centre of gravity's Y (-0.2 to -0.21 m, M_x = -W r_y). A
/// component's force and moment record one shared set of consumed inputs
/// (weight, centre of gravity, node, mapped member, kind, consumption), and the
/// check compares that whole set, so either change also stales the sibling
/// record; each record's status is asserted on its own in both controls. Neither
/// change alters which loads the selection generates (r_x stays 0, so no M_y
/// appears), so each stale record keeps a single in-place refresh. Every other
/// generated record of the fixture stays fresh, so the controls are not met by
/// a check that stales everything.
#[test]
fn each_rs_r1_weight_record_is_fresh_and_its_own_input_change_stales_it() {
    let fixture = fixture();
    // The eight identities are the generator's: case, component, wrench part and axis.
    for (case, part, id) in R1_RECORDS {
        assert_eq!(component_load_id(case, R1, part, if part == "force" { "z" } else { "x" }), id);
    }
    let hash_of = |model: &Value, case: &str, id: &str| -> String {
        let case = model["load_cases"].as_array().unwrap().iter().find(|c| c["id"] == case).unwrap();
        let load = case["primitive_loads"].as_array().unwrap().iter().find(|l| l["id"] == id).unwrap();
        let e: Value = serde_json::from_str(load["provenance"].as_str().unwrap()).unwrap();
        e["source_model_hash"].as_str().unwrap().to_string()
    };
    // (case, load id) -> (state, diagnostic codes and severities, replacement id and target)
    type Seen = HashMap<(String, String), (AppliedSelfWeightState, Vec<(String, String, String)>, Option<(Value, Value)>)>;
    let inspect = |model: &Value, hash: Option<&str>| -> Seen {
        let typed: PreviewModel = serde_json::from_value(model.clone()).unwrap();
        let mut seen: Seen = HashMap::new();
        for status in inspect_applied_self_weight(&typed, hash) {
            let case = typed.load_cases.iter().find(|c| c.id == status.case_id).unwrap();
            let id = case.primitive_loads[status.primitive_index].id.clone();
            let diagnostics = status.diagnostics.iter().map(|d| (d.code.clone(), d.severity.clone(), d.message.clone())).collect();
            let replacement = status.replacement.as_ref().map(|r| (r["id"].clone(), r["target"].clone()));
            assert!(seen.insert((status.case_id.clone(), id), (status.state, diagnostics, replacement)).is_none(), "one status per record");
        }
        seen
    };
    // Each named record is in the fixture once, with RS-R1's component lineage
    // of its part and axis, targets RS-160, and is checked.
    let mut held = 0;
    for (case, part, id) in R1_RECORDS {
        let loads = fixture["load_cases"].as_array().unwrap().iter().find(|c| c["id"] == case).unwrap()["primitive_loads"].as_array().unwrap();
        let found: Vec<&Value> = loads.iter().filter(|l| l["id"] == id).collect();
        assert_eq!(found.len(), 1, "{id}");
        let e: Value = serde_json::from_str(found[0]["provenance"].as_str().unwrap()).unwrap();
        assert_eq!((e["method"].as_str(), e["component_id"].as_str(), e["wrench_part"].as_str(), e["wrench_axis"].as_str()),
            (Some(COMPONENT_WEIGHT_METHOD), Some(R1), Some(part), Some(if part == "force" { "z" } else { "x" })), "{id}");
        assert_eq!(found[0]["target"], json!({"type": "node", "node": N}), "{id}");
        held += 1;
    }
    assert_eq!(held, R1_RECORDS.len());
    let baseline = inspect(&fixture, None);
    for (case, _, id) in R1_RECORDS {
        let (state, diagnostics, _) = &baseline[&(case.to_string(), id.to_string())];
        assert_eq!(*state, AppliedSelfWeightState::Fresh, "{case} {id}: {diagnostics:?}");
        assert!(diagnostics.is_empty(), "{case} {id}: {diagnostics:?}");
    }
    let others: Vec<&(String, String)> = baseline.keys().filter(|k| !R1_RECORDS.iter().any(|(c, _, i)| k.0 == *c && k.1 == *i)).collect();
    assert!(!others.is_empty());
    assert!(others.iter().all(|k| baseline[*k].0 == AppliedSelfWeightState::Fresh), "every generated record of the fixture is fresh");

    // The two controls: the force's own input, then the moment's.
    let at = fixture["components"].as_array().unwrap().iter().position(|c| c["id"] == R1).unwrap();
    let controls: [(&str, Box<dyn Fn(&mut Value)>); 2] = [
        ("force:z, entered weight 300 -> 301 N", Box::new(|c: &mut Value| {
            assert_eq!(c["geometry"]["weight"], json!({"value": 300, "unit": "N"}));
            c["geometry"]["weight"]["value"] = json!(301);
        })),
        ("moment:x, entered centre of gravity y -0.2 -> -0.21 m", Box::new(|c: &mut Value| {
            assert_eq!(c["geometry"]["center_of_gravity"]["y"].as_f64(), Some(-0.2));
            assert_eq!(c["geometry"]["center_of_gravity"]["unit"], "m");
            c["geometry"]["center_of_gravity"]["y"] = json!(-0.21);
        })),
    ];
    for (control, edit) in &controls {
        let mut model = fixture.clone();
        edit(&mut model["components"][at]);
        let hash = hash_of(&model, CASES[0], R1_RECORDS[0].2);
        for seen in [inspect(&model, None), inspect(&model, Some(&hash))] {
            for (case, _, id) in R1_RECORDS {
                let (state, diagnostics, replacement) = &seen[&(case.to_string(), id.to_string())];
                assert_eq!(*state, AppliedSelfWeightState::Stale, "{control}: {case} {id}");
                assert_eq!(diagnostics.len(), 1, "{control}: {case} {id}: {diagnostics:?}");
                let (code, severity, message) = &diagnostics[0];
                assert_eq!((code.as_str(), severity.as_str()), ("SELF_WEIGHT_INPUTS_STALE", "blocking"), "{control}: {case} {id}");
                // An in-place refresh, not a changed selection.
                assert!(message.contains("explicitly refresh this generated load"), "{control}: {case} {id}: {message}");
                if let Some((replacement_id, target)) = replacement {
                    assert_eq!((replacement_id, target), (&json!(id), &json!({"type": "node", "node": N})), "{control}: {case} {id}");
                }
            }
            for key in &others {
                assert_eq!(seen[*key].0, AppliedSelfWeightState::Fresh, "{control}: {key:?} stays fresh");
            }
        }
        // With the source hash supplied, each stale record offers its replacement.
        let seen = inspect(&model, Some(&hash));
        for (case, _, id) in R1_RECORDS {
            assert!(seen[&(case.to_string(), id.to_string())].2.is_some(), "{control}: {case} {id}: an in-place refresh");
        }
    }
}

/// Product consistency control (not a mathematical reference): a `rigid`
/// component with the same body, scale, weight and CoG and no offset takes the
/// ordinary in-region rigid-family path, not the reducer branch; every
/// published row is bit-identical. The reducer branch therefore adds no load
/// and forms the same member; RS-R1's offset enters only W-15c's check.
#[test]
fn a_rigid_surrogate_of_rs_r1_publishes_bit_identical_rows() {
    let values = |e: &Value| e["results"].as_array().unwrap().iter()
        .map(|r| (r["id"].as_str().unwrap().to_string(), r["value"].as_f64().unwrap().to_bits())).collect::<BTreeMap<_, _>>();
    for shear in [EB, TIMO] {
        let reducer = variant(shear, Reducer::Fixture);
        let rigid = variant(shear, Reducer::Surrogate);
        check_variant(&rigid, shear, Reducer::Surrogate);
        let mode = PreviewSolverMode::DenseScrutiny;
        let (a, b) = (solve(&reducer.model, mode), solve(&rigid.model, mode));
        assert!(blocking(&b).is_empty(), "{shear}: {:#?}", blocking(&b));
        assert!(with_code(&b, "RIGID_COMPONENT_ECCENTRIC_OFFSET_REALIZED").is_empty());
        assert_eq!(values(&a), values(&b), "{shear}");
    }
}


/// Every length of every pipe section and shared section re-authored in m at
/// the exact normalized binary64 value of its authoring (densities are already
/// kg/m^3): the same physical model, whose generated records then keep metres.
fn to_metres(model: &mut Value) {
    let to = canonical_unit(Dimension::Length).unwrap();
    let convert = |q: &mut Value| {
        let from = unit_by_symbol(q["unit"].as_str().unwrap(), Dimension::Length).unwrap();
        let value = convert_for_dimension(q["value"].as_f64().unwrap(), Dimension::Length, from, to).unwrap();
        *q = json!({"value": value, "unit": to.definition().symbol});
    };
    for pipe in model["pipe_segments"].as_array_mut().unwrap() {
        for key in ["outside_diameter", "wall_thickness", "mill_tolerance", "corrosion_allowance", "insulation_thickness"] {
            if pipe["section"].get(key).is_some_and(Value::is_object) {
                convert(&mut pipe["section"][key]);
            }
        }
    }
    for section in model["sections"].as_array_mut().unwrap() {
        for key in ["outside_diameter", "wall_thickness"] {
            convert(&mut section["properties"][key]);
        }
    }
}

/// The fixture without its one nonlinear support, the lift-off RS-LO1 (spec
/// §6), and RS-LO1's support state in every case: the no-nonlinear system the
/// RT-S3 test below examines. Nothing else changes; W does not depend on the
/// supports.
fn without_lift_off(mut model: Value) -> Value {
    const LO1: &str = "support:RS-LO1";
    let supports = model["supports"].as_array_mut().unwrap();
    let nonlinear: Vec<String> = supports.iter().filter(|s| s.get("nonlinear").is_some()).map(|s| s["id"].as_str().unwrap().to_string()).collect();
    assert_eq!(nonlinear, [LO1], "the fixture's one nonlinear support is RS-LO1");
    supports.retain(|s| s["id"] != LO1);
    for case in model["load_cases"].as_array_mut().unwrap() {
        let states = case["analysis_state"]["support_states"].as_array_mut().unwrap();
        let before = states.len();
        states.retain(|s| s["support_ref"] != LO1);
        assert_eq!(states.len() + 1, before, "{}: one RS-LO1 support state", case["id"]);
    }
    model
}

/// The RT-S3 model below: the fixture, which holds RS-R1 and RS-CE1, without
/// RS-LO1 (`without_lift_off`); with `metre`, its sections re-authored in m
/// (`to_metres`) and W regenerated on the result.
fn ce_model(metre: bool) -> Value {
    const CE: &str = "support:RS-CE1";
    let model = fixture();
    check_fixture_r1(&model);
    let mut model = without_lift_off(model);
    assert!(model["supports"].as_array().unwrap().iter().all(|s| s.get("nonlinear").is_none()));
    let ce: Vec<&Value> = model["supports"].as_array().unwrap().iter().filter(|s| s["id"] == CE).collect();
    assert_eq!(ce.len(), 1, "the fixture carries RS-CE1 once");
    assert_eq!((&ce[0]["family"], &ce[0]["node"], &ce[0]["restraints"]), (&json!("constant_effort_support"), &json!(CE1_NODE), &json!(["UZ"])));
    assert_eq!(ce[0]["hanger"]["constant_load"], q(CE1_LOAD_N, "N"));
    for c in model["load_cases"].as_array().unwrap() {
        assert_eq!(c["analysis_state"]["support_states"].as_array().unwrap().iter().filter(|s| s["support_ref"] == CE).count(), 1);
    }
    if !metre {
        return model;
    }
    to_metres(&mut model);
    let model = regenerate(model).model;
    for c in model["load_cases"].as_array().unwrap() {
        for load in c["primitive_loads"].as_array().unwrap() {
            let evidence: Value = serde_json::from_str(load["provenance"].as_str().unwrap()).unwrap();
            if evidence["method"] == GENERATED_METHOD {
                assert_eq!(evidence["mass_inputs"]["outside_diameter"]["unit"], "m", "the generated pipe-weight record keeps the authored unit");
            }
        }
    }
    let mut original = without_lift_off(fixture());
    to_metres(&mut original);
    for key in ["nodes", "pipe_segments", "sections", "materials", "components", "supports", "reference_configurations", "combinations", "pressure_contract"] {
        assert_eq!(model[key], original[key], "the metre twin preserves {key}");
    }
    model
}

/// RT-S3 F-CE: ordinary/no-NL reproduction on main 00832d746. The former
/// fallback published CE Fz=0 although the ledger and applied row consumed the
/// entered load (then 9000 N at RS-100; now 9300 N at RS-120). The fixture now
/// holds the lift-off RS-LO1; `ce_model` removes it, so the test still
/// examines the ordinary, no-nonlinear publication.
///
/// Its numerical standing is fixed by unit equivalence, not by the repaired
/// check: the metre twin of the same model (`ce_model(true)`) publishes each
/// case NUMERICAL_INTEGRITY_CHECKS_PASSED, and the formation check read a
/// metre-authored record correctly before and after the self-weight units
/// repair; the millimetre model must publish the same verdict. This test
/// formerly pinned NUMERICAL_INTEGRITY_SENSITIVE ("no standing promotion"),
/// which stated the state then, not a requirement: the check was re-forming
/// the generated weight from the record's millimetres read as metres.
#[test]
fn rt_s3_consumed_constant_effort_is_published_on_the_no_nonlinear_reference_system() {
    const CE: &str = "support:RS-CE1";
    let model = ce_model(false);
    let twin = ce_model(true);
    for mode in MODES {
        let envelope = solve(&twin, mode);
        assert_eq!(envelope["status"]["mechanics"], "MECHANICS_SOLVED", "metre twin {mode:?}: {:?}", blocking(&envelope));
        for case in STANDING_CASES {
            let id = format!("diagnostic:numerical-integrity:{case}");
            let integrity: Vec<_> = diagnostics(&envelope).iter().filter(|d| d["id"] == id).collect();
            assert_eq!(integrity.len(), 1);
            assert_eq!(integrity[0]["code"], "NUMERICAL_INTEGRITY_CHECKS_PASSED", "metre twin {mode:?} {case}: {}", integrity[0]["message"]);
        }
    }
    let mut checked = Vec::new();
    for mode in MODES {
        let label = format!("RT-S3 no-NL {mode:?}");
        let envelope = solve(&model, mode);
        assert_eq!(envelope["status"]["mechanics"], "MECHANICS_SOLVED", "{label}: {:?}", blocking(&envelope));
        assert_eq!(envelope["producer"]["semantic_contract_id"], "openpipestress.result_semantics/0.3.0/pressure-3");
        assert!(with_code(&envelope, "SOURCE_BLOCK_RECOVERY_SELECTED").is_empty(), "{label}: ordinary publication");
        for case in STANDING_CASES {
            let id = format!("diagnostic:numerical-integrity:{case}");
            let integrity: Vec<_> = diagnostics(&envelope).iter().filter(|d| d["id"] == id).collect();
            assert_eq!(integrity.len(), 1);
            // The metre twin's verdict, above.
            assert_eq!(integrity[0]["code"], "NUMERICAL_INTEGRITY_CHECKS_PASSED", "{label} {case}: {}", integrity[0]["message"]);
        }
        assert_eq!(reader_verdict::validate("pressure", &envelope, Some(&model), None)["ok"], true, "{label}: model-bound reader");
        assert_eq!(reader_verdict::validate("pressure", &envelope, None, None)["ok"], true, "{label}: standalone reader");
        let rows = Rows::new(&envelope);
        for case in CASES {
            assert_eq!(rows.get("constant_effort_support_applied_load", CE, case, None, None, ""), CE1_LOAD_N);
            for (k, component) in ["Fx", "Fy", "Fz", "Mx", "My", "Mz"].iter().enumerate() {
                let got = rows.get("support_reaction_component_v2", CE, case, None, Some(component), "");
                checked.push((label.clone(), case, *component, got, if k == 2 { CE1_LOAD_N } else { 0.0 }));
            }
        }
        // Uses the frozen independent weight/first-moment record of the fixture
        // with RS-R1 and RS-CE1. Every support action, including CE, enters
        // once; no applied-row substitution can hide a bad publication.
        check_eq(&model, &rows, &label);
    }
    for (label, case, component, got, expected) in checked {
        assert_eq!(got.to_bits(), expected.to_bits(), "{label} {case} {component}");
    }
}
