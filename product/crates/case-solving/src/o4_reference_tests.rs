//! O4's route-free checks, kept from `o4_m3_judging_tests.rs` when R-1 removed the retained-precision
//! route and, with it, that file's route-E (W1-E) judging. What stays reads only ordinary product code
//! and retained-source recovery (C7, `pressure-source-1`):
//! - the binding of the frozen O4 package `validation/references/o4_retained_source/` (SHA-256 of every
//!   frozen file), the ordinary `CapturedInvocation::parse` of every re-authored request (the 172
//!   judged documents and the 104 source twins, in both modes) and the double-double reader's
//!   reproduction of every written reference value's binary64;
//! - Agent 0's two ignored censuses of the C7 source route's work on generated single members and
//!   small frames (measurement only, through the ordinary captured run);
//! - R-A's gating test of C7's `j7_rf_census::ra_gating::gate` on the Z-hinge inputs.
//! Each is the base file's text, with only what the removed route needed taken out: the W1 driver,
//! W1's test-path trigger body (`augment`) and its augmented requests, the double-double judge and
//! the byte limit. Standard claim fence applies (F-PIP-2; claims taxonomy per DEC-081).
//! Every model is invented.
use super::*;
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use std::sync::OnceLock;

#[path = "../../results/tests/support/retained_precision_corpus.rs"]
mod storage;

const SUMS: &str = include_str!("../../../../validation/references/o4_retained_source/SHA256SUMS");
const CASES: &str = include_str!("../../../../validation/references/o4_retained_source/cases.json");
const ORACLE: &str = include_str!("../../../../validation/references/o4_retained_source/oracle.json");
const TWIN_CASES: &str = include_str!("../../../../validation/references/o4_retained_source/source_twins_cases.json");
const TWIN_ORACLE: &str = include_str!("../../../../validation/references/o4_retained_source/source_twins_oracle.json");
const J2: [(&str, &str); 11] = [
    ("fixtures/product_preview/pressure_source/physics_source/n05.request.json", include_str!("../../../../fixtures/product_preview/pressure_source/physics_source/n05.request.json")),
    ("fixtures/product_preview/pressure_source/physics_source/n06.request.json", include_str!("../../../../fixtures/product_preview/pressure_source/physics_source/n06.request.json")),
    ("fixtures/product_preview/pressure_source/physics_source/n05_unicode.request.json", include_str!("../../../../fixtures/product_preview/pressure_source/physics_source/n05_unicode.request.json")),
    ("fixtures/product_preview/pressure_source/physics_source/n05_units.request.json", include_str!("../../../../fixtures/product_preview/pressure_source/physics_source/n05_units.request.json")),
    ("fixtures/product_preview/pressure_source/physics_source/fields.request.json", include_str!("../../../../fixtures/product_preview/pressure_source/physics_source/fields.request.json")),
    ("fixtures/product_preview/pressure_source/physics_source/mixed.request.json", include_str!("../../../../fixtures/product_preview/pressure_source/physics_source/mixed.request.json")),
    ("fixtures/product_preview/pressure_source/physics_source/mixed_units.request.json", include_str!("../../../../fixtures/product_preview/pressure_source/physics_source/mixed_units.request.json")),
    ("fixtures/product_preview/pressure_source/load_reference_source/n05.request.json", include_str!("../../../../fixtures/product_preview/pressure_source/load_reference_source/n05.request.json")),
    ("fixtures/product_preview/pressure_source/load_reference_source/n06.request.json", include_str!("../../../../fixtures/product_preview/pressure_source/load_reference_source/n06.request.json")),
    ("fixtures/product_preview/pressure_source/load_reference_source/fields.request.json", include_str!("../../../../fixtures/product_preview/pressure_source/load_reference_source/fields.request.json")),
    ("fixtures/product_preview/pressure_source/load_reference_source/mixed.request.json", include_str!("../../../../fixtures/product_preview/pressure_source/load_reference_source/mixed.request.json")),
];
const RF_INPUTS: &str = include_str!("../../../../fixtures/results/j7_rf_census_inputs.json");
const RF_INPUTS_PATH: &str = "fixtures/results/j7_rf_census_inputs.json";

const MODES: [PreviewSolverMode; 2] = [PreviewSolverMode::SparseInteractive, PreviewSolverMode::DenseScrutiny];
const PROVENANCE: &str = "invented_o4_m3_judging_no_library_data";

fn sha(bytes: &[u8]) -> String { format!("{:x}", Sha256::digest(bytes)) }

/// The model version the frozen unit pinned J2's committed requests at (model 0.6.0). Model 0.7.0
/// re-authored those committed requests by their
/// version token alone, so a request binds to its frozen pin with that one token restored: the
/// frozen files are not edited, and any other byte change still fails the pin.
const J2_FROZEN_MODEL_VERSION: &str = "0.6.0";
fn j2_as_frozen(path: &str, text: &str) -> String {
    let current = format!("\"schema_version\": \"{}\"", crate::MODEL_SCHEMA_VERSION);
    assert_eq!(text.matches(&current).count(), 1, "{path}: one current model version token");
    let text = text.replace(&current, &format!("\"schema_version\": \"{J2_FROZEN_MODEL_VERSION}\""));
    // RT-L2 (DEL-04-07): a pressurised J2 request now states
    // `model_settings.pressure_elongation` naming every pressurised case (today's mechanics); the
    // frozen bytes predate the member, so its block is removed before hashing.
    const SETTING: &str = "\n    \"model_settings\": {\n      \"pressure_elongation\": {\n        \"operating_load_cases\": [\n";
    const SETTING_END: &str = "        ]\n      }\n    },";
    let Some(start) = text.find(SETTING) else { return text };
    let end = start + text[start..].find(SETTING_END).expect("the setting block ends") + SETTING_END.len();
    let block: Value = serde_json::from_str(&format!("{{{}}}", &text[start..end - 1])).expect("the setting block parses");
    assert_eq!(block["model_settings"].as_object().map(|s| s.len()), Some(1), "{path}: the setting is the only model setting");
    format!("{}{}", &text[..start], &text[end..])
}

/// The frozen files, each bound by the unit's SHA256SUMS; `cases_sha256` binds each oracle to its cases.
struct Frozen { cases: Value, oracle: Value, twins: Value, twin_oracle: Value }
fn frozen() -> &'static Frozen {
    static F: OnceLock<Frozen> = OnceLock::new();
    F.get_or_init(|| {
        for (name, text) in [("cases.json", CASES), ("oracle.json", ORACLE), ("source_twins_cases.json", TWIN_CASES), ("source_twins_oracle.json", TWIN_ORACLE)] {
            let line = SUMS.lines().find(|l| l.ends_with(&format!("  {name}"))).unwrap_or_else(|| panic!("{name} in SHA256SUMS"));
            assert_eq!(sha(text.as_bytes()), line.split_whitespace().next().unwrap(), "{name}: the frozen bytes");
        }
        let f = Frozen { cases: serde_json::from_str(CASES).unwrap(), oracle: serde_json::from_str(ORACLE).unwrap(),
            twins: serde_json::from_str(TWIN_CASES).unwrap(), twin_oracle: serde_json::from_str(TWIN_ORACLE).unwrap() };
        assert_eq!(f.oracle["cases_sha256"], json!(sha(CASES.as_bytes())));
        assert_eq!(f.twin_oracle["cases_sha256"], json!(sha(TWIN_CASES.as_bytes())));
        for (path, text) in J2 {
            assert_eq!(f.twins["inputs"][path], json!(sha(j2_as_frozen(path, text).as_bytes())), "{path}: the pinned J2 input");
        }
        assert_eq!(f.twins["inputs"][RF_INPUTS_PATH], json!(sha(RF_INPUTS.as_bytes())), "the pinned RF census inputs");
        f
    })
}

// ------------------------------------------------------------------ binding: requests

fn length(value: f64) -> Value { json!({"unit": "m", "value": value}) }
fn direction(kind: &str, axis: &str) -> &'static str {
    match (kind, axis) {
        ("force", "x") => "global_x", ("force", "y") => "global_y", ("force", "z") => "global_z",
        ("moment", "x") => "rotation_x", ("moment", "y") => "rotation_y", ("moment", "z") => "rotation_z",
        other => panic!("load direction {other:?}"),
    }
}

/// A case document (`cases.json` `document`) as one model 0.9.0 product request (README "Binding" 1).
fn judged_request(doc: &Value, project_id: &str) -> Value {
    let mat = &doc["material"];
    let loads: Vec<Value> = doc["loads"].as_array().unwrap().iter().map(|l| {
        let kind = l["kind"].as_str().unwrap();
        json!({"category": format!("concentrated_{kind}"), "dimension": kind, "direction": direction(kind, l["direction"].as_str().unwrap()),
            "id": l["id"], "magnitude": {"unit": l["unit"], "value": l["value"]}, "provenance": PROVENANCE,
            "target": {"node": l["node"], "type": "node"}})
    }).collect();
    let supports: Vec<Value> = doc["supports"].as_array().unwrap().iter().map(|s| match s["kind"].as_str().unwrap() {
        "rigid" => json!({"family": "anchor", "id": s["id"], "node": s["node"], "provenance": PROVENANCE, "restraints": s["restraints"]}),
        "spring" => json!({"family": "spring", "id": s["id"], "node": s["node"], "provenance": PROVENANCE, "restraints": [s["dof"]],
            "stiffness": {"dof": s["dof"], "value": {"unit": s["unit"], "value": s["stiffness"]}}}),
        other => panic!("support kind {other}"),
    }).collect();
    json!({"materials": [], "model": {
        "analysis_status": {"mechanics": "ready_for_preview_diagnostics", "professional_acceptance": "not_provided",
            "rule_check": "not_performed_user_rule_inputs_missing"},
        "combinations": [], "components": [], "diagnostics": [],
        "data_boundary": {"private_data_policy": "no_private_project_data",
            "professional_boundary": "technical_preview_requires_human_engineering_review",
            "protected_source_policy": "no_bundled_protected_owner_or_standards_data",
            "public_examples_policy": "invented_or_cleared_data_only"},
        "document_kind": "openpipestress.product_preview.model",
        "load_cases": [{"id": "case", "kind": "primitive_user_load", "label": project_id, "pressure_regions": doc["pressure_regions"],
            "primitive_loads": loads, "provenance": PROVENANCE, "status": "user_entered"}],
        "materials": [{"constitutive_basis": "homogeneous_isotropic_E_nu_v1",
            "elastic_modulus": {"unit": "Pa", "value": mat["elastic_modulus_Pa"]}, "id": mat["id"], "label": "Invented material",
            "poisson_ratio": {"unit": "1", "value": mat["poisson_ratio"]}, "provenance": PROVENANCE}],
        "nodes": doc["nodes"].as_array().unwrap().iter().map(|n| json!({"id": n["id"], "label": "Invented node", "provenance": PROVENANCE,
            "position": {"x": n["xyz_m"][0], "y": n["xyz_m"][1], "z": n["xyz_m"][2]}})).collect::<Vec<_>>(),
        "pipe_segments": doc["members"].as_array().unwrap().iter().map(|m| json!({"from": m["from"], "id": m["id"], "label": "Invented member",
            "material": mat["id"], "provenance": PROVENANCE, "to": m["to"],
            "section": {"outside_diameter": length(m["outside_diameter_m"].as_f64().unwrap()), "wall_thickness": length(m["wall_thickness_m"].as_f64().unwrap()),
                "mill_tolerance": length(m["mill_tolerance_m"].as_f64().unwrap()), "corrosion_allowance": length(m["corrosion_allowance_m"].as_f64().unwrap())},
            "y_reference": {"x": m["y_reference"][0], "y": m["y_reference"][1], "z": m["y_reference"][2]}})).collect::<Vec<_>>(),
        "pressure_contract": {"mode": "exact_pressure_v3", "shear_model": doc["shear_model"], "version": "3.0.0"},
        "project": {"description": "Invented O4 M3-O4 judged document; no external project or library data.", "id": project_id, "name": project_id,
            "units": {"angle": "rad", "force": "N", "length": "m", "pressure": "Pa", "stress": "Pa", "temperature": "degC"}},
        "schema_version": "0.9.0",
        "supports": supports,
    }})
}

const THEORY: [(&str, &str); 2] = [("eb", "euler_bernoulli"), ("timo", "timoshenko_annulus_energy_v1")];
fn theory_token(theory: &str) -> &'static str { THEORY.iter().find(|(t, _)| *t == theory).unwrap().1 }
fn to_m(unit: &str) -> f64 { match unit { "m" => 1.0, "mm" => 0.001, "cm" => 0.01, other => panic!("length unit {other}") } }

/// The source twin's in-memory re-authoring of its pinned request (README "Binding" 4; the
/// generator's rule): the shear model, and the class's mill tolerance and allowance in the section's
/// own unit, each asserted equal to the frozen twin document's value. An RF census request (model
/// 0.3.0, no shear model, no allowances) is re-authored to model 0.9.0 with both explicit.
fn twin_request(twin: &Value) -> Value {
    let file = twin["source"]["file"].as_str().unwrap();
    let mut raw: Value = if file == RF_INPUTS_PATH {
        let census = storage::expand(serde_json::from_str(RF_INPUTS).unwrap());
        let name = twin["design"].as_str().unwrap().split('|').next().unwrap();
        census["cases"].as_array().unwrap().iter().find(|c| c["id"] == name).unwrap_or_else(|| panic!("{name}"))["request"].clone()
    } else {
        serde_json::from_str(J2.iter().find(|(p, _)| *p == file).unwrap().1).unwrap()
    };
    let (variant, theory) = (twin["variant"].as_str().unwrap(), twin["theory"].as_str().unwrap());
    let rf = file == RF_INPUTS_PATH;
    let model = &mut raw["model"];
    if rf {
        model["schema_version"] = json!("0.9.0");
        model["pressure_contract"] = json!({"mode": "exact_pressure_v3", "shear_model": theory_token(theory), "version": "3.0.0"});
    } else if variant == "zero" && theory == "eb" {
        return raw;
    } else {
        model["pressure_contract"]["shear_model"] = json!(theory_token(theory));
    }
    let members = twin["document"]["members"].as_array().unwrap();
    for pipe in model["pipe_segments"].as_array_mut().unwrap() {
        let pipe_id = pipe["id"].clone();
        let section = &mut pipe["section"];
        let unit = section["wall_thickness"]["unit"].as_str().unwrap().to_owned();
        let t_m = section["wall_thickness"]["value"].as_f64().unwrap() * to_m(&unit);
        let doc = members.iter().find(|m| m["id"] == pipe_id).unwrap_or_else(|| panic!("{pipe_id}"));
        let (cm, ca) = (doc["mill_tolerance_m"].as_f64().unwrap(), doc["corrosion_allowance_m"].as_f64().unwrap());
        // The generator's class rule, re-derived here and held to the frozen document.
        let want_cm = if matches!(variant, "mill" | "both") { 0.125 * t_m } else { 0.0 };
        let want_ca = if matches!(variant, "ca" | "both") { if t_m < 0.006 { 0.25 * t_m } else { 0.0015 } } else { 0.0 };
        assert_eq!((cm.to_bits(), ca.to_bits()), (want_cm.to_bits(), want_ca.to_bits()), "{}: allowances", twin["id"]);
        if rf || variant != "zero" {
            let scale = to_m(&unit);
            assert_eq!(((cm / scale) * scale).to_bits(), cm.to_bits(), "{}: exact in {unit}", twin["id"]);
            section["mill_tolerance"] = json!({"unit": unit, "value": cm / scale});
            section["corrosion_allowance"] = json!({"unit": unit, "value": ca / scale});
        }
    }
    raw
}

// ------------------------------------------------------------------ double-double arithmetic

/// A double-double: hi + lo, |lo| ≤ ulp(hi)/2 (about 106 bits). Used only to compare the product's
/// binary64 rows with the references' 40-digit decimals; every verdict keeps a 1e-6 margin.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Dd { hi: f64, lo: f64 }
fn two_sum(a: f64, b: f64) -> (f64, f64) { let s = a + b; let bb = s - a; (s, (a - (s - bb)) + (b - bb)) }
fn quick_two_sum(a: f64, b: f64) -> (f64, f64) { let s = a + b; (s, b - (s - a)) }
impl Dd {
    const ZERO: Dd = Dd { hi: 0.0, lo: 0.0 };
    fn from(x: f64) -> Dd { Dd { hi: x, lo: 0.0 } }
    fn add(self, o: Dd) -> Dd {
        let (s, e) = two_sum(self.hi, o.hi);
        let (t, f) = two_sum(self.lo, o.lo);
        let (s, e) = quick_two_sum(s, e + t);
        let (hi, lo) = quick_two_sum(s, e + f);
        Dd { hi, lo }
    }
    fn neg(self) -> Dd { Dd { hi: -self.hi, lo: -self.lo } }
    fn sub(self, o: Dd) -> Dd { self.add(o.neg()) }
    fn mul(self, o: Dd) -> Dd {
        let p = self.hi * o.hi;
        let e = self.hi.mul_add(o.hi, -p) + (self.hi * o.lo + self.lo * o.hi);
        let (hi, lo) = quick_two_sum(p, e);
        Dd { hi, lo }
    }
    fn div(self, o: Dd) -> Dd {
        let q1 = self.hi / o.hi;
        let r = self.sub(o.mul(Dd::from(q1)));
        let q2 = r.hi / o.hi;
        let r = r.sub(o.mul(Dd::from(q2)));
        let q3 = r.hi / o.hi;
        let (hi, lo) = quick_two_sum(q1, q2);
        Dd { hi, lo }.add(Dd::from(q3))
    }
    fn f(self) -> f64 { self.hi + self.lo }
    fn pow10(n: i32) -> Dd {
        let mut r = Dd::from(1.0);
        let mut k = n.unsigned_abs();
        while k > 0 { let step = k.min(22); r = r.mul(Dd::from(10f64.powi(step as i32))); k -= step; }
        if n < 0 { Dd::from(1.0).div(r) } else { r }
    }
    /// A reference decimal ("0", or "d.ddd…e±x" with up to 40 digits).
    fn parse(text: &str) -> Dd {
        let (neg, body) = match text.strip_prefix('-') { Some(b) => (true, b), None => (false, text) };
        let (mant, exp) = match body.split_once(['e', 'E']) { Some((m, e)) => (m, e.parse::<i32>().unwrap()), None => (body, 0) };
        let (int, frac) = mant.split_once('.').unwrap_or((mant, ""));
        let digits: String = format!("{int}{frac}");
        let mut acc = Dd::ZERO;
        for chunk in digits.as_bytes().chunks(15) {
            let c: u64 = std::str::from_utf8(chunk).unwrap().parse().unwrap();
            acc = acc.mul(Dd::from(10f64.powi(chunk.len() as i32))).add(Dd::from(c as f64));
        }
        let v = acc.mul(Dd::pow10(exp - frac.len() as i32));
        if neg { v.neg() } else { v }
    }
}


/// The judged documents of one set: (id, request, reference case).
struct Doc { id: String, raw: Value, reference: &'static Value }

fn judged_docs() -> Vec<Doc> {
    let f = frozen();
    f.cases["cases"].as_array().unwrap().iter().map(|c| {
        let id = c["id"].as_str().unwrap().to_owned();
        Doc { raw: judged_request(&c["document"], &format!("invented:o4-m3:{id}")), reference: &f.oracle["cases"][&id], id }
    }).collect()
}
fn twin_docs() -> Vec<Doc> {
    let f = frozen();
    f.twins["cases"].as_array().unwrap().iter().map(|c| {
        let id = c["id"].as_str().unwrap().to_owned();
        Doc { raw: twin_request(c), reference: &f.twin_oracle["cases"][&id], id }
    }).collect()
}

/// The binding's own checks: every frozen file is bound by SHA-256, every document builds and
/// parses as a product request, the source twins re-author their pinned requests with the frozen
/// allowances, and the double-double reader reproduces each reference value's binary64.
#[test]
fn o4_m3_binding_reproduces_the_frozen_documents() {
    let f = frozen();
    let (docs, twins) = (judged_docs(), twin_docs());
    assert_eq!((docs.len(), twins.len()), (172, 104));
    let mut parsed = 0;
    for d in docs.iter().chain(&twins) {
        assert!(d.reference.is_object(), "{}: its reference case", d.id);
        for mode in MODES { source_receipt::CapturedInvocation::parse(d.raw.clone(), mode).unwrap_or_else(|e| panic!("{}: {e:?}", d.id)); }
        parsed += 1;
    }
    let mut checked = 0;
    for oracle in [&f.oracle, &f.twin_oracle] {
        for (_, case) in oracle["cases"].as_object().unwrap() {
            let mut stack = vec![&case["readouts"]];
            while let Some(v) = stack.pop() {
                match v {
                    Value::Array(a) if a.len() == 2 && a[0].is_string() && a[1].is_number() => {
                        assert_eq!(Dd::parse(a[0].as_str().unwrap()).f().to_bits(), a[1].as_f64().unwrap().to_bits(), "{a:?}");
                        checked += 1;
                    }
                    Value::Array(a) => stack.extend(a),
                    Value::Object(o) => stack.extend(o.values()),
                    _ => {}
                }
            }
        }
    }
    assert_eq!(parsed, 276, "every re-authored request parses in both modes");
    println!("O4_M3_BINDING documents={} twins={} requests_parsed={parsed} reference_values_checked={checked}", docs.len(), twins.len());
    assert_eq!(checked, 111_636 + 24_944, "every written readout value");
}

// ------------------------------------------------------------------ Agent 0's census: the source work limit


/// Significant bits of a binary64's significand (53 less its trailing zero bits; 0 for zero).
fn significant_bits(x: f64) -> u32 {
    if x == 0.0 { return 0; }
    let bits = x.to_bits();
    let (e, m) = ((bits >> 52) & 0x7ff, bits & ((1u64 << 52) - 1));
    let m = if e == 0 { m } else { m | (1u64 << 52) };
    64 - m.leading_zeros() - m.trailing_zeros()
}
/// x rounded to `bits` significant bits (a short, dyadic significand).
fn dyadic(x: f64, bits: i32) -> f64 {
    if x == 0.0 { return 0.0; }
    let e = x.abs().log2().floor() as i32;
    let q = 2f64.powi(e - bits + 1);
    (x / q).round() * q
}
/// x rounded to `digits` significant decimal digits (an ordinary authored decimal).
fn decimal(x: f64, digits: usize) -> f64 { format!("{:.*e}", digits - 1, x).parse().unwrap() }
fn annular_phi(d: f64, t: f64, nu: f64, l: f64) -> f64 {
    let ro = d / 2.0;
    let m = (ro - t) / ro;
    let dk = (8.0 * nu * nu + 14.0 * nu + 7.0) * (1.0 - m * m).powi(2) + 48.0 * m * m * (1.0 + nu).powi(2);
    ro * ro * dk / ((1.0 + nu) * (1.0 + m * m) * l * l)
}

/// One generated census document (README-agnostic form) and its inputs' description.
fn census_document(layout: &str, section: (f64, f64), length: f64, ratio: f64, theory: &str, style: &str, allowance: &str) -> (Value, Value) {
    let dyad = style == "dyadic";
    let (mut d, mut t) = section;
    let (mut e, mut nu) = (2.03e11, 0.3);
    let mut l = length;
    if dyad { d = dyadic(d, 6); t = dyadic(t, 6); e = 1.5 * 2f64.powi(37); nu = 0.3125; l = dyadic(l, 8); }
    let ro = d / 2.0;
    let ri = ro - t;
    let g = e / (2.0 * (1.0 + nu));
    let j = std::f64::consts::PI / 2.0 * (ro.powi(4) - ri.powi(4));
    let k_exact = ratio * g * j / l;
    let k = if dyad { 2f64.powi(k_exact.log2().round() as i32) } else { decimal(k_exact, 3) };
    let (m1, m2) = if dyad { (2f64.powi((k.log2() - 4.0) as i32), 2f64.powi((k.log2() - 3.0) as i32)) } else { (decimal(0.0617 * k, 3), decimal(0.1234 * k, 3)) };
    let (cm, ca) = if allowance == "both" { (0.125 * t, if t < 0.006 { 0.25 * t } else { 0.0015 }) } else { (0.0, 0.0) };
    let member = |id: &str, from: &str, to: &str| json!({"id": id, "from": from, "to": to, "outside_diameter_m": d, "wall_thickness_m": t,
        "mill_tolerance_m": cm, "corrosion_allowance_m": ca, "y_reference": [0.0, 0.0, 1.0]});
    let rigid = |id: &str, node: &str, r: &[&str]| json!({"id": id, "node": node, "kind": "rigid", "restraints": r});
    let spring = |id: &str, node: &str, dof: &str| json!({"id": id, "node": node, "kind": "spring", "dof": dof, "stiffness": k, "unit": "N*m/rad"});
    let moment = |id: &str, node: &str, axis: &str, v: f64| json!({"id": id, "node": node, "kind": "moment", "direction": axis, "value": v, "unit": "N*m"});
    let node = |id: &str, x: f64, y: f64, z: f64| json!({"id": id, "xyz_m": [x, y, z]});
    let (nodes, members, supports, loads, member_count) = match layout {
        // RF PIN-OFF-345's layout: one (3,4,0) member, translations pinned at both ends, a soft RX spring at N0.
        "rf345" => (vec![node("N0", 0.0, 0.0, 0.0), node("N1", 0.6 * l, 0.8 * l, 0.0)], vec![member("M1", "N0", "N1")],
            vec![rigid("rigid:N0", "N0", &["UX", "UY", "UZ"]), spring("spring:N0", "N0", "RX"), rigid("rigid:N1", "N1", &["UX", "UY", "UZ"])],
            vec![moment("l0", "N1", "x", m1), moment("l1", "N1", "y", m2)], 1),
        // The declared-problem oracle's Z-hinge on a (1,2,2) member.
        "zhinge122" => (vec![node("N0", 0.0, 0.0, 0.0), node("N1", l / 3.0, 2.0 * l / 3.0, 2.0 * l / 3.0)], vec![member("M1", "N0", "N1")],
            vec![rigid("rigid:N0", "N0", &["UX", "UY", "UZ", "RX", "RY"]), spring("spring:N0", "N0", "RZ"), rigid("rigid:N1", "N1", &["UZ", "RX", "RY"])],
            vec![moment("l0", "N1", "z", m1)], 1),
        // A two-member run along (3,4,0): translations pinned at the ends and the middle, a soft RX spring at N0.
        "run2" => (vec![node("N0", 0.0, 0.0, 0.0), node("N1", 0.6 * l, 0.8 * l, 0.0), node("N2", 1.2 * l, 1.6 * l, 0.0)],
            vec![member("M1", "N0", "N1"), member("M2", "N1", "N2")],
            vec![rigid("rigid:N0", "N0", &["UX", "UY", "UZ"]), spring("spring:N0", "N0", "RX"), rigid("rigid:N1", "N1", &["UX", "UY", "UZ"]), rigid("rigid:N2", "N2", &["UX", "UY", "UZ"])],
            vec![moment("l0", "N2", "x", m1), moment("l1", "N2", "y", m2)], 2),
        // A planar L frame, (3,4,0) then (-4,3,0), translations pinned at the three nodes, a soft RX spring at N0.
        "lframe" => (vec![node("N0", 0.0, 0.0, 0.0), node("N1", 0.6 * l, 0.8 * l, 0.0), node("N2", 0.6 * l - 0.8 * l, 0.8 * l + 0.6 * l, 0.0)],
            vec![member("M1", "N0", "N1"), member("M2", "N1", "N2")],
            vec![rigid("rigid:N0", "N0", &["UX", "UY", "UZ"]), spring("spring:N0", "N0", "RX"), rigid("rigid:N1", "N1", &["UX", "UY", "UZ"]), rigid("rigid:N2", "N2", &["UX", "UY", "UZ"])],
            vec![moment("l0", "N2", "x", m1), moment("l1", "N2", "y", m2)], 2),
        other => panic!("layout {other}"),
    };
    let doc = json!({"shear_model": theory_token(theory), "material": {"id": "steel", "elastic_modulus_Pa": e, "poisson_ratio": nu},
        "nodes": nodes, "members": members, "supports": supports, "loads": loads, "pressure_regions": []});
    let inputs = [d, t, e, nu, k, m1, m2, l, 0.6 * l, 0.8 * l];
    let info = json!({"layout": layout, "D": d, "t": t, "L": l, "E": e, "nu": nu, "k": k, "ratio": ratio, "theory": theory, "style": style,
        "allowance": allowance, "members": member_count, "phi_annular": annular_phi(d, t, nu, l),
        "input_bits": inputs.iter().map(|x| significant_bits(*x)).sum::<u32>(), "max_input_bits": inputs.iter().map(|x| significant_bits(*x)).max()});
    (doc, info)
}

/// The ordinary exact run with the source route (captured), and what it charged.
fn source_outcome(raw: &Value, mode: PreviewSolverMode) -> Value {
    let (request, capture) = source_receipt::CapturedInvocation::parse(raw.clone(), mode).expect("parses");
    // At base this was `w1_budget(w1_route(..))`, which was always `SourceRecoveryBudget::default()`, and
    // `run_linear_static_preview_observed(.., None)`, the observed run with no observer: the captured run.
    let mut budget = SourceRecoveryBudget::default();
    let envelope = run_linear_static_preview_captured_once(request, mode, Some(&capture), &mut budget);
    let quality: Vec<String> = envelope.numerical_quality.cases.iter().map(|c| format!("{:?}", c.solve_quality)).collect();
    let receipt = envelope.source_block_recovery.as_ref();
    let selected_charge = receipt.and_then(|r| r["body"]["cases"].as_array()).and_then(|c| c.first()).map(|c| c["work"]["charged"].clone());
    let diagnostics: Vec<Value> = envelope.diagnostics.iter().filter(|d| d.code.starts_with("SOURCE_BLOCK_RECOVERY") || d.code.contains("INTEGRITY"))
        .map(|d| json!({"code": d.code, "message": d.message.chars().take(1500).collect::<String>()})).collect();
    json!({"mode": mode.as_str(), "quality": quality, "selected": receipt.is_some(), "selected_case_charge": selected_charge,
        "invocation_work": receipt.map(|r| r["body"]["invocation_work"].clone()),
        "budget": {"charged": budget.charged, "failed_charged": budget.failed_charged, "publication_charged": budget.publication_charged,
            "rejected": budget.rejected, "attempts": budget.attempts, "per_case_limit": budget.per_case_limit},
        "diagnostics": diagnostics})
}

fn census_sweep(name: &str, layouts: &[&str]) {
    // Ordinary authored decimal sections (invented; no standards table).
    let sections = [(0.168, 0.007), (0.219, 0.0082), (0.324, 0.0095), (0.114, 0.006), (0.273, 0.0093)];
    let out = std::env::var_os("O4_CENSUS_OUT").map(std::path::PathBuf::from);
    let mut rows = Vec::new();
    for layout in layouts {
        for &section in &sections {
            // phi = 2's length, rounded to an authored millimetre; and two ordinary lengths.
            let nu = 0.3;
            let lstar = (annular_phi(section.0, section.1, nu, 1.0) / 2.0).sqrt();
            for (lname, length) in [("near_phi2_mm", decimal_mm(lstar)), ("short", 0.75), ("long", 2.5)] {
                for ratio in [1e-8, 1e-12] {
                    for theory in ["eb", "timo"] {
                        for style in ["decimal", "dyadic"] {
                            for allowance in ["zero", "both"] {
                                let (doc, info) = census_document(layout, section, length, ratio, theory, style, allowance);
                                let raw = judged_request(&doc, &format!("invented:o4-census:{layout}:{lname}"));
                                let mode = PreviewSolverMode::SparseInteractive;
                                let outcome = source_outcome(&raw, mode);
                                println!("O4_CENSUS {name} {layout} {section:?} {lname} r={ratio:e} {theory} {style} {allowance} selected={} charge={}",
                                    outcome["selected"], outcome["selected_case_charge"]);
                                rows.push(json!({"length_class": lname, "info": info, "outcome": outcome}));
                            }
                        }
                    }
                }
            }
        }
    }
    if let Some(dir) = out { std::fs::write(dir.join(format!("{name}.json")), serde_json::to_vec(&rows).unwrap()).unwrap(); }
}
fn decimal_mm(x: f64) -> f64 { (x * 1000.0).round() / 1000.0 }


/// Agent 0's census (measurement only; the 8,000,000 source work limit is unchanged): the source
/// route's case charge, selection and fallback on representative sensitive layouts with ordinary
/// decimal inputs and their dyadic-rounded twins, both shear models (long: `#[ignore]`).
#[test]
#[ignore = "census: source work limit on single members (run with --ignored; O4_CENSUS_OUT)"]
fn o4_census_source_work_single_members() { census_sweep("single_members", &["rf345", "zhinge122"]); }
#[test]
#[ignore = "census: source work limit on small frames (run with --ignored; O4_CENSUS_OUT)"]
fn o4_census_source_work_small_frames() { census_sweep("small_frames", &["run2", "lframe"]); }


/// R-A's gating test on the Z-hinge inputs (DEL-04-08 Design `source-work-nondyadic-inputs.md`
/// §3.2): over a subset of O4's single-member census sweep (both sections' extremes, every
/// length, both shear models, both styles), every row equals the long evaluation's bit for bit,
/// and the coverage assertion holds: all 22 negated rows of the member take B1 (components 0–3
/// at every station, 4 and 5 at the i end), exact-zero rows included, and no other row does.
#[test]
fn ra_gating_zhinge_negated_rows_take_b1() {
    use crate::source_recovery::j7_rf_census::ra_gating::gate;
    use open_pipe_stress_frame_kernel::structural::exact_boundary::exact_operation_count::RowPath;
    let mut gated = 0;
    for section in [(0.168, 0.007), (0.114, 0.006)] {
        let lstar = (annular_phi(section.0, section.1, 0.3, 1.0) / 2.0).sqrt();
        for length in [decimal_mm(lstar), 0.75, 2.5] {
            for theory in ["eb", "timo"] {
                for style in ["decimal", "dyadic"] {
                    let (doc, _) = census_document("zhinge122", section, length, 1e-8, theory, style, "both");
                    let raw = judged_request(&doc, "invented:ra-gating:zhinge122");
                    let at = format!("{section:?} L={length} {theory} {style}");
                    let gate = gate(&raw, PreviewSolverMode::SparseInteractive).unwrap_or_else(|| panic!("{at}: no plan")).unwrap_or_else(|e| panic!("{at}: {e}"));
                    assert!(gate.mismatches.is_empty(), "{at}: rows {:?} differ from the long evaluation", gate.mismatches);
                    let b1: Vec<&str> = gate.paths.iter().zip(&gate.kinds).filter(|(p, _)| **p == RowPath::Negated).map(|(_, k)| k.as_str()).collect();
                    let expected: Vec<String> = [0.0, 0.25, 0.5, 0.75, 1.0].iter().flat_map(|s| (0..6).filter(move |&c| c < 4 || *s == 0.0).map(move |c| format!("section:{c}:{s}"))).collect();
                    let mut got = b1.clone();
                    got.sort_unstable();
                    let mut want: Vec<&str> = expected.iter().map(String::as_str).collect();
                    want.sort_unstable();
                    assert_eq!(got, want, "{at}: the 22 negated rows take B1, and only they do");
                    assert!(gate.b2_skipped() > 0, "{at}: B2 skips the zero-prescribed recipes");
                    gated += 1;
                }
            }
        }
    }
    assert_eq!(gated, 24);
}
