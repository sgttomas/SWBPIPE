//! The nonlinear support law gate through the product's value entry (DEL-04-07).
//!
//! Two kinds of test, said of each:
//! - **Untouched where right** (`committed_nonlinear_documents_publish_untouched`):
//!   every committed request with nonlinear supports that solves is published and
//!   carries no `NONLINEAR_SUPPORT_LAW_UNMET`.
//! - **LIM-048's shared-DOF arrangements** (`shared_dof_arrangements_publish_each_member_s_own_force`):
//!   nonlinear supports sharing a node and DOF (a group) publish each member's own
//!   force on both routes, with no withheld attribution; each arrangement publishes
//!   the one state the laws allow, with each member's force as hand statics gives it.
//!   A started state the laws do not allow settles to the lawful one before the gate.
//!
//! The refusal of each law on each route, on altered rows that need no defect of
//! the product, is in `src/support_law_gate_tests.rs`.
use open_pipe_stress_product_physics::{run_linear_static_preview_value_with_mode, PreviewSolverMode, MODEL_SCHEMA_VERSION, SUPPORT_LAW_PROBE};
use serde_json::{json, Value};

const MODES: [PreviewSolverMode; 2] = [PreviewSolverMode::SparseInteractive, PreviewSolverMode::DenseScrutiny];
const CODE: &str = "NONLINEAR_SUPPORT_LAW_UNMET";
const PROV: &str = "support_law_gate_test_invented";

fn solve(document: &Value, mode: PreviewSolverMode) -> Value {
    serde_json::to_value(run_linear_static_preview_value_with_mode(document.clone(), mode).expect("the entry accepts the document")).unwrap()
}

fn law_codes(envelope: &Value) -> Vec<&Value> {
    envelope["diagnostics"].as_array().unwrap().iter().filter(|d| d["code"] == CODE).collect()
}

/// The committed requests with nonlinear supports that the value entry admits
/// (an older document version is re-versioned as the reference tests do, and
/// nothing else is changed): (file, solved cases expected to carry state rows).
const COMMITTED: &[&str] = &[
    "validation/references/kd5_nonlinear/f1_request.json",
    "validation/references/kd5_nonlinear/f1_explicit_request.json",
    "validation/references/kd5_nonlinear/f1_mu0_request.json",
    "validation/references/kd5_nonlinear/f2_request.json",
    "validation/references/kd5_nonlinear/u1_request.json",
    "validation/references/kd5_nonlinear/u1_rx_request.json",
    "validation/references/kd5_nonlinear/u1_spring_request.json",
    "validation/references/kd5_nonlinear_preload/u1_preload_request.json",
    "validation/references/kd5_nonlinear_preload/u1_spring_twin_request.json",
    "validation/references/pf_timoshenko/requests/PFT-NL-FRICTION-EULER-BERNOULLI.request.json",
    "validation/references/pf_timoshenko/requests/PFT-NL-FRICTION-TIMOSHENKO.request.json",
    "validation/references/pf_timoshenko/requests/PFT-NL-GAP-EULER-BERNOULLI.request.json",
    "validation/references/pf_timoshenko/requests/PFT-NL-GAP-TIMOSHENKO.request.json",
    "validation/references/pf_timoshenko/requests/PFT-NL-ONEWAY-EULER-BERNOULLI.request.json",
    "validation/references/pf_timoshenko/requests/PFT-NL-ONEWAY-TIMOSHENKO.request.json",
    "validation/references/rt_a3_s6/requests/c1.json",
    "validation/references/rt_a3_s6/requests/c1_gap.json",
    "validation/references/rt_a3_s6/requests/c1_ls.json",
    "validation/references/rt_a3_s6/requests/c1_tied.json",
    "validation/references/rt_a3_s6/requests/c1_timoshenko.json",
    "validation/references/rt_a3_s6/requests/ls1_a1.json",
    "validation/references/rt_a3_s6/requests/ls1_c5.json",
    "validation/references/rt_a3_s6/requests/ls1_c5_timoshenko.json",
    "validation/references/rt_a3_s6/requests/ls1_d3.json",
    "validation/references/rt_a3_s6/requests/ls1_d3_timoshenko.json",
    "validation/references/inverse_norm_witness/requests/one_way_negative.request.json",
    "validation/references/inverse_norm_witness/requests/one_way_positive.request.json",
    "validation/references/w16_nonlinear_motion/requests/a2.json",
    "validation/references/w16_nonlinear_motion/requests/a2_translated.json",
    "validation/references/w16_nonlinear_motion/requests/a3.json",
    "validation/references/w16_nonlinear_motion/requests/b1.json",
    "validation/references/w16_nonlinear_motion/requests/b1_rot.json",
    "validation/references/w16_nonlinear_motion/requests/b1_spring.json",
    "validation/references/w16_nonlinear_motion/requests/b1_translated.json",
    "validation/references/w16_nonlinear_motion/requests/b2.json",
    "validation/references/w16_nonlinear_motion/requests/b2_negative_clearance.json",
    "validation/references/w16_nonlinear_motion/requests/b2_positive.json",
    "validation/references/w16_nonlinear_motion/requests/b2_translated.json",
    "validation/references/w16_nonlinear_motion/requests/b3.json",
    "validation/references/w16_nonlinear_motion/requests/b3_explicit.json",
    "validation/references/w16_nonlinear_motion/requests/b3_px.json",
    "validation/references/w16_nonlinear_motion/requests/b3_translated.json",
    "validation/references/w16_nonlinear_motion/requests/c5.json",
    "validation/references/w16_nonlinear_motion/requests/c5_translated.json",
    "validation/references/w16_nonlinear_motion/requests/c7.json",
    "validation/references/w16_nonlinear_motion/requests/d1.json",
    "validation/references/w16_nonlinear_motion/requests/d1_translated.json",
    "validation/references/w16_nonlinear_motion/requests/d2.json",
    "validation/references/w16_nonlinear_motion/requests/d3.json",
    "fixtures/results/modal_state_friction_sliding.request.json",
    "fixtures/results/modal_state_one_way_pressed.request.json",
    "fixtures/results/rt_a3_s6_c1_correction_unavailable.json",
];

/// A committed request that main refuses in one mode for a reason of its own (the
/// sparse loop does not converge): the gate is not reached there and adds nothing.
const REFUSED_BEFORE_THE_GATE: &[(&str, PreviewSolverMode)] = &[("validation/references/rt_a3_s6/requests/ls1_a1.json", PreviewSolverMode::SparseInteractive)];

#[test]
fn committed_nonlinear_documents_publish_untouched() {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let mut published = 0;
    for file in COMMITTED {
        let text = std::fs::read_to_string(root.join(file)).unwrap_or_else(|e| panic!("{file}: {e}"));
        let mut request: Value = serde_json::from_str(&text).unwrap();
        if request.get("request").is_some() {
            request = request["request"].clone();
        }
        let mut document = json!({"model": request["model"].clone(), "materials": request.get("materials").cloned().unwrap_or(json!([]))});
        document["model"]["schema_version"] = json!(MODEL_SCHEMA_VERSION);
        for mode in MODES {
            let envelope = solve(&document, mode);
            assert!(law_codes(&envelope).is_empty(), "{file} [{mode:?}]: {:?}", law_codes(&envelope));
            if REFUSED_BEFORE_THE_GATE.contains(&(*file, mode)) {
                assert!(envelope["diagnostics"].as_array().unwrap().iter().any(|d| d["code"] == "NONLINEAR_SUPPORT_NONCONVERGENCE"), "{file} [{mode:?}]");
                continue;
            }
            assert_eq!(envelope["status"]["mechanics"], "MECHANICS_SOLVED", "{file} [{mode:?}]");
            let states = envelope["results"].as_array().unwrap().iter().filter(|r| r["kind"] == "nonlinear_support_active_set_state_code").count();
            assert!(states > 0, "{file} [{mode:?}]: the gate judged no support");
            published += 1;
        }
    }
    assert_eq!(published, 2 * COMMITTED.len() - REFUSED_BEFORE_THE_GATE.len());
}

/// A frictionless or all but frictionless slider with a bearing normal is the
/// friction law's own answer, published as today (round two, C, Agent 0's
/// decision: no law refuses a zero capacity): the held-status reader corpus's
/// `h15c_zero_limit` (a coefficient of 5e-324 on an entered 0.25 N, sliding with
/// zero force), a desktop fixture; kd5 `f1_mu0` (a coefficient of 0) is among
/// `COMMITTED` above.
#[test]
fn a_slider_of_zero_capacity_on_a_bearing_normal_publishes() {
    let corpus: Value = serde_json::from_str(include_str!("../../../fixtures/results/preview_physics_held_status_corpus.json")).unwrap();
    let entry = corpus["documents"].as_array().unwrap().iter().find(|d| d["name"] == "h15c_zero_limit").unwrap();
    let document = json!({"model": entry["model"].clone(), "materials": json!([])});
    let state = |envelope: &Value, case: &str| {
        envelope["results"].as_array().unwrap().iter().find(|r| r["kind"] == "nonlinear_support_active_set_state_code" && r["entity_ref"] == "support:t" && r["basis_ref"]["ref_id"] == case).map(|r| r["value"].as_f64().unwrap())
    };
    for mode in MODES {
        let envelope = solve(&document, mode);
        assert!(law_codes(&envelope).is_empty(), "[{mode:?}]: {:?}", law_codes(&envelope));
        assert_eq!(envelope["status"]["mechanics"], "MECHANICS_SOLVED", "[{mode:?}]");
        for case in ["case:S", "case:O"] {
            assert_eq!(state(&envelope, case), state(&entry["document"], case), "{case} [{mode:?}]");
        }
    }
}

fn q(value: f64, unit: &str) -> Value {
    json!({"value": value, "unit": unit})
}

/// An invented 1 m cantilever, its nonlinear supports at the tip (as in the unit
/// tests), on either route.
fn document(exact: bool, span: f64, supports: Vec<Value>, loads: &[(&str, f64)]) -> Value {
    let mut section = json!({"outside_diameter": q(0.12, "m"), "wall_thickness": q(0.01, "m")});
    let mut material = json!({"id": "material:m", "elastic_modulus": q(200e9, "Pa"), "provenance": PROV});
    if exact {
        section["mill_tolerance"] = q(0.0, "m");
        section["corrosion_allowance"] = q(0.0, "m");
        material["constitutive_basis"] = json!("homogeneous_isotropic_E_nu_v1");
        material["poisson_ratio"] = q(0.25, "1");
    } else {
        material["shear_modulus"] = q(80e9, "Pa");
    }
    let mut all = vec![json!({"id": "support:root", "node": "node:0", "family": "anchor", "restraints": ["UX", "UY", "UZ", "RX", "RY", "RZ"], "provenance": PROV})];
    all.extend(supports.into_iter().map(|spec| json!({"id": spec["id"], "node": "node:1", "family": "nonlinear", "restraints": [], "provenance": PROV, "nonlinear": spec["nonlinear"]})));
    let loads: Vec<Value> = loads.iter().enumerate().map(|(i, (axis, f))| json!({"id": format!("load:{i}"), "category": "concentrated_force",
        "target": {"type": "node", "node": "node:1"}, "direction": format!("global_{axis}"), "magnitude": q(*f, "N"), "dimension": "force", "provenance": PROV})).collect();
    let mut case = json!({"id": "case:c", "primitive_loads": loads, "provenance": PROV});
    let mut model = json!({"schema_version": MODEL_SCHEMA_VERSION, "document_kind": "openpipestress.product_preview.model",
        "project": {"id": "project:law", "units": {"length": "m", "force": "N", "angle": "rad", "pressure": "Pa", "stress": "Pa", "temperature": "degC"}},
        "analysis_status": {"mechanics": "ready_for_preview_diagnostics", "rule_check": "not_performed_user_rule_inputs_missing", "professional_acceptance": "not_provided"},
        "nodes": [{"id": "node:0", "position": {"x": 0.0, "y": 0.0, "z": 0.0}, "provenance": PROV}, {"id": "node:1", "position": {"x": span, "y": 0.0, "z": 0.0}, "provenance": PROV}],
        "pipe_segments": [{"id": "pipe:0-1", "from": "node:0", "to": "node:1", "section": section, "material": "material:m", "y_reference": {"x": 0.0, "y": 1.0, "z": 0.0}, "provenance": PROV}],
        "materials": [material], "supports": all, "components": [], "load_cases": [], "combinations": []});
    if exact {
        model["pressure_contract"] = json!({"version": "3.0.0", "mode": "exact_pressure_v3", "shear_model": "euler_bernoulli"});
        case["pressure_regions"] = json!([]);
    }
    model["load_cases"] = json!([case]);
    json!({"model": model, "materials": []})
}

fn nl(id: &str, spec: Value) -> Value {
    json!({"id": id, "nonlinear": spec})
}

/// THE REASON the withheld linear source's guard is UNREACHABLE THROUGH THE MODEL BUILD
/// TODAY. The guard (core/reporting/result_export/src/support_law.rs:
/// a second rigid or nonlinear holder on the source's degree of freedom is a case the
/// check cannot judge, and is refused) is reachable by no model while the model build
/// refuses both arrangements that would give it. This pins both refusals through the
/// product, on both routes and in both modes, so that if validation ever admits either
/// a test fails and the guard's reach is known: two rigid guides on one degree of
/// freedom (SUPPORT_INPUT_INVALID, "restrained DOF ... is repeated"), and a rigid guide
/// beside a one-way support on it (SUPPORT_LINEAR_NONLINEAR_DOF_CONFLICT), each with a
/// friction support whose normal is derived from the guide.
#[test]
fn the_model_build_refuses_what_the_linear_source_guard_judges() {
    let shoe = nl("support:shoe", json!({"behavior": "friction", "dof": "UX", "initial_state": "sticking", "friction_coefficient": q(0.3, "1"), "normal_reaction_source": {"support_ref": "support:guide-1", "dof": "UY"}}));
    let rest = nl("support:rest", json!({"behavior": "one_way", "dof": "UY", "initial_state": "active", "active_when": "positive_reaction"}));
    let guide = |id: &str| json!({"id": id, "node": "node:1", "family": "guide", "restraints": ["UY"], "provenance": PROV});
    let loads = [("y", -1000.0), ("x", 100.0)];
    for exact in [false, true] {
        for mode in MODES {
            let codes = |doc: &Value| -> Vec<(String, String)> {
                let out = solve(doc, mode);
                assert_ne!(out["status"]["mechanics"], "MECHANICS_SOLVED", "{doc}");
                out["diagnostics"].as_array().unwrap().iter().filter(|d| d["severity"] == "blocking").map(|d| (d["code"].as_str().unwrap().to_string(), d["message"].as_str().unwrap().to_string())).collect()
            };
            let mut two = document(exact, 1.0, vec![shoe.clone()], &loads);
            two["model"]["supports"].as_array_mut().unwrap().extend([guide("support:guide-1"), guide("support:guide-2")]);
            let found = codes(&two);
            assert!(found.iter().any(|(c, m)| c == "SUPPORT_INPUT_INVALID" && m.contains("is repeated")), "two guides [exact {exact}, {mode:?}]: {found:?}");
            let mut beside = document(exact, 1.0, vec![shoe.clone(), rest.clone()], &loads);
            beside["model"]["supports"].as_array_mut().unwrap().push(guide("support:guide-1"));
            let found = codes(&beside);
            assert!(found.iter().any(|(c, _)| c == "SUPPORT_LINEAR_NONLINEAR_DOF_CONFLICT"), "a guide beside a one-way [exact {exact}, {mode:?}]: {found:?}");
        }
    }
}

/// The kinds of `fixtures/model_document/friction_normal_source_kinds.json`, the one
/// table the desktop's `normalSourceDofs` test reads too.
const SOURCE_KINDS: &str = include_str!("../../../fixtures/model_document/friction_normal_source_kinds.json");

/// The gate's open case (PR 657) closed at input (DEL-04-04, Friction normal source):
/// a friction normal is drawn only from a support that rigidly restrains its degree of
/// freedom or from a one-way or lift-off support. A spring, a spring hanger, a variable
/// spring hanger, a constant-effort support or a snubber acts through the stiffness or
/// the loads, so the reaction at its degree of freedom is the solve's residual, not its
/// force; before this rule such a source was admitted and its case refused after the
/// solve by `NONLINEAR_SUPPORT_LAW_UNMET` (a derived normal of about zero against the
/// source's own force). Each kind of the table, as the source of a shoe on UX at the
/// middle node of an invented 2 m cantilever propped at its tip by the source: a
/// refused kind is refused before the solve by `NONLINEAR_FRICTION_NORMAL_SOURCE_INVALID`
/// with nothing published and the gate never reached; an admitted kind solves, passes the
/// gate and publishes a bearing derived normal. Both routes, both modes.
#[test]
fn a_friction_normal_is_drawn_only_from_a_rigid_or_bearing_source() {
    let table: Value = serde_json::from_str(SOURCE_KINDS).unwrap();
    let shoe = nl("support:shoe", json!({"behavior": "friction", "dof": "UX", "initial_state": "sticking", "friction_coefficient": q(0.3, "1"),
        "normal_reaction_source": {"support_ref": "support:source", "dof": "UZ"}}));
    let mut refused_kinds = std::collections::BTreeSet::new();
    for entry in table["kinds"].as_array().unwrap() {
        let kind = entry["kind"].as_str().unwrap();
        assert_eq!(entry["source_dof"], "UZ", "{kind}: this builder names the source on UZ");
        for exact in [false, true] {
            let mut doc = document(exact, 1.0, vec![shoe.clone()], &[("z", -1000.0), ("x", 10.0)]);
            let model = &mut doc["model"];
            model["nodes"].as_array_mut().unwrap().push(json!({"id": "node:2", "position": {"x": 2.0, "y": 0.0, "z": 0.0}, "provenance": PROV}));
            let mut span = model["pipe_segments"][0].clone();
            span["id"] = json!("pipe:1-2");
            span["from"] = json!("node:1");
            span["to"] = json!("node:2");
            model["pipe_segments"].as_array_mut().unwrap().push(span);
            let mut source = entry["record"].clone();
            source["id"] = json!("support:source");
            source["node"] = json!("node:2");
            source["provenance"] = json!(PROV);
            model["supports"].as_array_mut().unwrap().push(source);
            for mode in MODES {
                let at = format!("{kind} [exact {exact}, {mode:?}]");
                let envelope = solve(&doc, mode);
                assert!(law_codes(&envelope).is_empty(), "{at}: {:?}", law_codes(&envelope));
                let invalid: Vec<&Value> = envelope["diagnostics"].as_array().unwrap().iter().filter(|d| d["code"] == "NONLINEAR_FRICTION_NORMAL_SOURCE_INVALID").collect();
                if kind == "snubber" {
                    // Every static solve refuses a snubber first, before the model build
                    // (SNUBBER_DYNAMIC_ONLY_UNSUPPORTED), and so does the modal reader (the
                    // next test); only the engine's unit test reaches the rule's snubber arm.
                    assert!(invalid.is_empty(), "{at}: {invalid:?}");
                    assert!(envelope["diagnostics"].as_array().unwrap().iter().any(|d| d["code"] == "SNUBBER_DYNAMIC_ONLY_UNSUPPORTED"), "{at}");
                    assert!(envelope["results"].as_array().unwrap().is_empty(), "{at}: nothing is published");
                    refused_kinds.insert(kind.to_string());
                } else if entry["admitted"] == true {
                    assert!(invalid.is_empty(), "{at}: {invalid:?}");
                    assert_eq!(envelope["status"]["mechanics"], "MECHANICS_SOLVED", "{at}: {:#?}", envelope["diagnostics"]);
                    let normal = envelope["results"].as_array().unwrap().iter()
                        .find(|r| r["kind"] == "nonlinear_support_friction_normal_reaction_derived" && r["entity_ref"] == "support:shoe")
                        .unwrap_or_else(|| panic!("{at}: no derived normal"))["value"].as_f64().unwrap();
                    assert!(normal > 0.0, "{at}: the propped tip bears, normal {normal}");
                } else {
                    assert_eq!(invalid.len(), 1, "{at}: {:#?}", envelope["diagnostics"]);
                    assert_eq!(invalid[0]["severity"], "blocking", "{at}");
                    assert_eq!(invalid[0]["affected_refs"], json!(["support:shoe", "support:source"]), "{at}");
                    if entry["record"].get("nonlinear").is_none() {
                        let message = invalid[0]["message"].as_str().unwrap();
                        assert_eq!(message, format!("friction normal_reaction_source support:source is a {kind}, which acts on UZ through its stiffness or its load and carries no reaction there; a friction normal can be drawn only from a support that rigidly restrains the DOF (an anchor, guide, line stop or vertical support) or from a one-way or lift-off support"), "{at}");
                        refused_kinds.insert(kind.to_string());
                    }
                    assert_ne!(envelope["status"]["mechanics"], "MECHANICS_SOLVED", "{at}");
                    assert!(envelope["results"].as_array().unwrap().is_empty(), "{at}: nothing is published");
                }
            }
        }
    }
    // Agent 0's list, exactly: the kinds refused for acting through the stiffness or the loads.
    assert_eq!(refused_kinds.into_iter().collect::<Vec<_>>(), ["constant-effort support", "snubber", "spring", "spring hanger", "variable spring hanger"]);
}

/// The modal reader builds its state case's model through the same rule: the committed
/// `modal_state_friction_sliding` request (its shoe's normal drawn from the guide
/// `support:S-N` on UY) is not refused by it, and with that guide replaced by the table's
/// spring on UY it is refused by `NONLINEAR_FRICTION_NORMAL_SOURCE_INVALID`. A snubber
/// there is refused first by its own code (`SNUBBER_DYNAMIC_ONLY_UNSUPPORTED`), as in a
/// static solve, so on no solve route does a snubber source reach the rule; the rule
/// names it all the same, as the applier and the desktop form do.
#[test]
fn the_modal_reader_refuses_a_non_rigid_source() {
    let committed: Value = serde_json::from_str(include_str!("../../../fixtures/results/modal_state_friction_sliding.request.json")).unwrap();
    let table: Value = serde_json::from_str(SOURCE_KINDS).unwrap();
    // (code, message) of every refusal row the modal document carries, wherever it is.
    let codes = |document: &Value| -> Vec<(String, String)> {
        fn walk(v: &Value, out: &mut Vec<(String, String)>) {
            match v {
                Value::Object(o) => {
                    if let (Some(code), Some(message)) = (o.get("code").and_then(Value::as_str), o.get("message").and_then(Value::as_str)) {
                        out.push((code.to_string(), message.to_string()));
                    }
                    o.values().for_each(|w| walk(w, out));
                }
                Value::Array(a) => a.iter().for_each(|w| walk(w, out)),
                _ => {}
            }
        }
        let mut out = Vec::new();
        walk(document, &mut out);
        out
    };
    let modal = |request: &Value| codes(&open_pipe_stress_product_physics::modal_experimental_result_document(request));
    assert!(!modal(&committed).iter().any(|(c, _)| c == "NONLINEAR_FRICTION_NORMAL_SOURCE_INVALID"));
    for (kind, code) in [("spring", "NONLINEAR_FRICTION_NORMAL_SOURCE_INVALID"), ("snubber", "SNUBBER_DYNAMIC_ONLY_UNSUPPORTED")] {
        let entry = table["kinds"].as_array().unwrap().iter().find(|e| e["kind"] == kind).unwrap();
        let mut record: Value = serde_json::from_str(&entry["record"].to_string().replace("\"UZ\"", "\"UY\"")).unwrap();
        record["id"] = json!("support:S-N");
        record["node"] = json!("node:B");
        record["provenance"] = json!(PROV);
        let mut request = committed.clone();
        let supports = request["model"]["supports"].as_array_mut().unwrap();
        *supports.iter_mut().find(|s| s["id"] == "support:S-N").unwrap() = record;
        let found = modal(&request);
        let hits: Vec<&String> = found.iter().filter(|(c, _)| c == code).map(|(_, m)| m).collect();
        assert_eq!(hits.len(), 1, "{kind}: {found:?}");
        if code == "NONLINEAR_FRICTION_NORMAL_SOURCE_INVALID" {
            assert!(hits[0].starts_with(&format!("friction normal_reaction_source support:S-N is a {kind}, which acts on UY")), "{kind}: {found:?}");
        }
    }
}

/// LIM-048's arrangements: a rest and a hold-down on one DOF; a two-sided
/// clearance (two opposed 1 mm gaps) with 50 kN across, as its entry gives it; and
/// a shoe beside a gap, the admissibility sweep's smallest wrong state, started
/// sticking and started sliding (a start the laws do not allow).
fn arrangements(exact: bool) -> Vec<(&'static str, Value)> {
    let rest_hold = vec![
        nl("support:rest", json!({"behavior": "one_way", "dof": "UY", "initial_state": "active", "active_when": "positive_reaction"})),
        nl("support:hold-down", json!({"behavior": "lift_off", "dof": "UY", "initial_state": "inactive", "contact_when": "negative_reaction"})),
    ];
    let guide = |dof: &str| vec![
        nl("support:guide-neg", json!({"behavior": "gap", "dof": dof, "initial_state": "inactive", "closes_when": "negative_displacement", "gap": q(0.001, "m")})),
        nl("support:guide-pos", json!({"behavior": "gap", "dof": dof, "initial_state": "inactive", "closes_when": "positive_displacement", "gap": q(0.001, "m")})),
    ];
    // The sweep's smallest wrong state: a 6 m cantilever, a 2 mm gap closing upward and
    // a shoe of 0.3 x 10 kN on UZ at its tip, 500 N up.
    let shoe = |start: &str| vec![
        nl("support:gap", json!({"behavior": "gap", "dof": "UZ", "initial_state": "inactive", "closes_when": "positive_displacement", "gap": q(0.002, "m")})),
        nl("support:shoe", json!({"behavior": "friction", "dof": "UZ", "initial_state": start, "friction_coefficient": q(0.3, "1"), "normal_reaction": q(10000.0, "N")})),
    ];
    vec![
        ("rest and hold-down", document(exact, 1.0, rest_hold, &[("y", 5000.0)])),
        ("two-sided clearance", document(exact, 1.0, guide("UZ"), &[("z", 50000.0)])),
        ("shoe beside a gap, started sticking", document(exact, 6.0, shoe("sticking"), &[("z", 500.0)])),
        ("shoe beside a gap, started sliding", document(exact, 6.0, shoe("sliding"), &[("z", 500.0)])),
    ]
}

/// Each arrangement, on both routes and in both modes, publishes the one state the
/// laws allow (the expected state and forces from hand statics of the invented
/// cantilever, not from the solver): the hold-down carries the 5 kN whole and the rest
/// is released; the positive gap closes and carries the load less the cantilever's own
/// stiffness over its 1 mm clearance (3 E I c / L^3), the negative one open; the shoe
/// sticks with the 500 N whole and the gap stays open, whether it was started sticking
/// or sliding. Nothing is withheld and the gate adds nothing.
#[test]
fn shared_dof_arrangements_publish_each_member_s_own_force() {
    let i = std::f64::consts::PI / 64.0 * (0.12f64.powi(4) - 0.10f64.powi(4));
    let clearance = -(50000.0 - 3.0 * 200e9 * i * 0.001 / 1.0f64.powi(3));
    let expected: [&[(&str, f64, f64)]; 4] = [
        &[("support:rest", 0.0, 0.0), ("support:hold-down", 1.0, -5000.0)],
        &[("support:guide-neg", 0.0, 0.0), ("support:guide-pos", 1.0, clearance)],
        &[("support:gap", 0.0, 0.0), ("support:shoe", 2.0, -500.0)],
        &[("support:gap", 0.0, 0.0), ("support:shoe", 2.0, -500.0)],
    ];
    for exact in [true, false] {
        for ((name, doc), want) in arrangements(exact).into_iter().zip(expected) {
            for mode in MODES {
                let envelope = solve(&doc, mode);
                let at = format!("{name} [exact {exact}, {mode:?}]");
                assert!(law_codes(&envelope).is_empty(), "{at}: {:?}", law_codes(&envelope));
                assert_eq!(envelope["status"]["mechanics"], "MECHANICS_SOLVED", "{at}");
                assert!(!envelope["diagnostics"].as_array().unwrap().iter().any(|d| d["code"] == "SUPPORT_ACTION_ATTRIBUTION_WITHHELD"), "{at}");
                let row = |kind: &str, id: &str| {
                    envelope["results"].as_array().unwrap().iter().find(|r| r["kind"] == kind && r["entity_ref"] == id).map(|r| r["value"].as_f64().unwrap()).unwrap_or_else(|| panic!("{at}: no {kind} for {id}"))
                };
                for (id, state, force) in want {
                    assert_eq!(row("nonlinear_support_active_set_state_code", id), *state, "{at}: {id}");
                    let published = row("nonlinear_support_final_reaction", id);
                    assert!((published - force).abs() <= 1e-9 * 50000.0, "{at}: {id} published {published}, hand statics {force}");
                }
            }
        }
    }
}

/// The reviewer entry `support_law_probe` is opt-in: no dev-dependency enables it,
/// so the ordinary test build has no way to alter what the gate reads. A probe run
/// (`--features support-law-probe`) does not run this test.
#[cfg(not(feature = "support-law-probe"))]
#[test]
fn support_law_probe_is_off_in_the_ordinary_test_build() {
    assert!(!SUPPORT_LAW_PROBE, "product_physics was compiled with the support law probe in an ordinary test build");
}
