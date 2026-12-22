//! The variable spring preload (DEL-04-03 REQ-014; DEL-04-11 REQ-014 and
//! AC-014) against the frozen independent reference
//! `validation/references/hanger_sizing/preload.json` (P-A, P-B; generator
//! `generate_preload.py`, standard library only, imports no product code).
//! Nothing here derives an expectation from product code.
//!
//! Each unheld case (PA-WT, PA-EMPTY, PA-BASE, PA-B, PA-AB, PB-WT, PB-EMPTY,
//! PB-BASE) is authored as a one-case document from the reference's own inputs
//! and solved on the pressure-free route (PF) and the exact pressure route
//! (EX), in both solver modes. Compared, at 1e-9 relative with a 1e-12 absolute
//! floor (the hanger-sizing reference tests' tolerance): every node's UZ
//! displacement, every published support force along +Z (the force on the
//! pipe), and each hanger's published applied force. A moved base (PA-BASE
//! g = -4 mm, PB-BASE g = +3 mm) is a support-targeted imposed displacement on
//! PF and the support's `base_motion` on its stiffness axis on EX.
//!
//! The two test-condition cases, PA-HT (held `springs_and_constant_effort`:
//! SH-3 a rigid UZ restraint, no rate, no preload, and no applied force, whose
//! absence is the reference's expectation) and PA-HT-NONE (held `none`: SH-3
//! acts with its cold load), are solved on EX only, where a test case is
//! defined (on PF it is refused by name before any solve, DEL-05-01 REQ-014).
//! The test's case carries the reference's test water as its stored nodal loads
//! F-H1 and F-H2, so its selected contents density is zero. A test case must carry
//! a generated self-weight (`LOAD_CASE_TEST_SELF_WEIGHT_MISSING`) and a material
//! density must be positive, so the pipe's own weight is generated along global Y:
//! on this straight run along X, bending in the X-Y plane is uncoupled from
//! bending in the X-Z plane (the section is round and every load passes through
//! the axis), and Y is restrained at N1 and N5 by G-1 and G-5, so that weight moves
//! no UZ displacement and no Fz force the reference states. The 6 MPa pressure acts
//! on a run whose axial end (N5) is free, so it moves none of them either.
//!
//! The superposition block: the naive sum PA-WT + PA-B minus the direct PA-AB
//! equals PA-EMPTY, the cold load counted twice in the sum and once in the
//! direct solve.
//!
//! A mismatch is the product's to fix; the reference is never altered and the
//! tolerance never loosened.

use open_pipe_stress_product_physics::self_weight::{generate_self_weight_operations, SelfWeightGravity, SelfWeightRequest};
use open_pipe_stress_product_physics::{run_linear_static_preview_value_with_mode, PreviewModel, PreviewSolverMode, MODEL_SCHEMA_VERSION};
use serde_json::{json, Value};
use sha2::{Digest, Sha256};

#[path = "common/spring_preload_model.rs"]
mod model;
use model::*;

const MODES: [PreviewSolverMode; 2] = [PreviewSolverMode::SparseInteractive, PreviewSolverMode::DenseScrutiny];
const SUMS: &str = include_str!("../../../reference/validation/references/hanger_sizing/SHA256SUMS");

pub fn solve(document: &Value, mode: PreviewSolverMode) -> Value {
    serde_json::to_value(run_linear_static_preview_value_with_mode(document.clone(), mode).expect("the entry accepts the document")).unwrap()
}

pub fn solved(document: &Value, mode: PreviewSolverMode, what: &str) -> Value {
    let envelope = solve(document, mode);
    assert_eq!(envelope["status"]["mechanics"], "MECHANICS_SOLVED", "{what}: {:#?}", envelope["diagnostics"]);
    assert!(!envelope["diagnostics"].as_array().unwrap().iter().any(|d| d["severity"] == "blocking"), "{what}");
    envelope
}

#[test]
fn the_reference_is_the_frozen_bytes() {
    let digest: String = Sha256::digest(REFERENCE.as_bytes()).iter().map(|b| format!("{b:02x}")).collect();
    let line = SUMS.lines().find(|l| l.ends_with("  preload.json")).expect("SHA256SUMS lists preload.json");
    assert_eq!(&line[..64], digest);
}

#[test]
fn the_preload_reference_agrees_on_both_routes_and_both_modes() {
    let reference = reference();
    for case_id in UNHELD {
        let (_, case) = model_of(&reference, case_id);
        for route in [#[cfg(swbpipe_replay)] Route::PressureFree, Route::Exact] {
            for mode in MODES {
                let what = format!("{case_id} {route:?} {mode:?}");
                let envelope = solved(&document(case_id, route, MODEL_SCHEMA_VERSION), mode, &what);
                compare_block(&envelope, &case["expected"], &what);
                // The retired warning is produced by no solve.
                assert!(!envelope["diagnostics"].as_array().unwrap().iter().any(|d| d["code"] == "SPRING_HANGER_LOAD_NOT_APPLIED_AS_PRELOAD"), "{what}");
            }
        }
    }
}

/// PA-EMPTY as the reference authors it: one case with no load of its own,
/// whose only load is SH-3's 6000 N cold load. It is solved alone (no other
/// case in the document) on both routes and in both modes, agrees with the
/// reference, and the two routes publish the same UZ, Fz and applied force.
#[test]
fn pa_empty_whose_only_load_is_the_cold_load_is_solved_alone_on_both_routes() {
    let reference = reference();
    let (model, case) = model_of(&reference, "PA-EMPTY");
    assert!(case["includes"].as_array().unwrap().is_empty() && case["spring_base_displacements"].as_array().unwrap().is_empty());
    let nodes: Vec<String> = model["nodes"].as_object().unwrap().keys().cloned().collect();
    for mode in MODES {
        let mut by_route = Vec::new();
        for route in ROUTES {
            let what = format!("PA-EMPTY alone {route:?} {mode:?}");
            let document = document("PA-EMPTY", route, MODEL_SCHEMA_VERSION);
            let cases = document["model"]["load_cases"].as_array().unwrap();
            assert_eq!(cases.len(), 1, "{what}");
            assert!(cases[0]["primitive_loads"].as_array().unwrap().is_empty(), "{what}");
            let envelope = solved(&document, mode, &what);
            compare_block(&envelope, &case["expected"], &what);
            by_route.push(envelope);
        }
        let (pf, ex) = (&by_route[0], &by_route[1]);
        let what = format!("PA-EMPTY PF against EX {mode:?}");
        for node in &nodes {
            assert_close(uz(pf, node), uz(ex, node), &format!("{what} u {node}"));
        }
        for support in ["SH-3", "S-1", "S-5"] {
            assert_close(fz(pf, support), fz(ex, support), &format!("{what} {support}"));
        }
        assert_eq!(applied(pf, "SH-3"), applied(ex, "SH-3"), "{what} applied force");
        // Control: the same document with no load case at all is still refused.
        for route in ROUTES {
            let mut document = document("PA-EMPTY", route, MODEL_SCHEMA_VERSION);
            document["model"]["load_cases"] = json!([]);
            let envelope = solve(&document, mode);
            let codes: Vec<&Value> = envelope["diagnostics"].as_array().unwrap().iter().map(|d| &d["code"]).collect();
            assert!(codes.contains(&&json!("LOAD_INPUT_MISSING")), "no case {route:?} {mode:?}: {codes:?}");
        }
    }
}

#[test]
fn the_naive_sum_minus_the_direct_solve_is_the_unloaded_case() {
    let reference = reference();
    let block = &reference["superposition"];
    let (model, empty) = model_of(&reference, "PA-EMPTY");
    let nodes: Vec<String> = model["nodes"].as_object().unwrap().keys().cloned().collect();
    let supports = ["SH-3", "S-1", "S-5"];
    for route in ROUTES {
        for mode in MODES {
            let what = format!("superposition {route:?} {mode:?}");
            let a = solved(&document("PA-WT", route, MODEL_SCHEMA_VERSION), mode, &what);
            let b = solved(&document("PA-B", route, MODEL_SCHEMA_VERSION), mode, &what);
            let direct = solved(&document("PA-AB", route, MODEL_SCHEMA_VERSION), mode, &what);
            for node in &nodes {
                let naive = uz(&a, node) + uz(&b, node);
                assert_close(uz(&direct, node), block["direct_u_nodes_m"][node].as_f64().unwrap(), &format!("{what} direct u {node}"));
                assert_close(naive, block["naive_sum_u_nodes_m"][node].as_f64().unwrap(), &format!("{what} naive u {node}"));
                assert_close(naive - uz(&direct, node), empty["expected"]["u_nodes_m"][node].as_f64().unwrap(), &format!("{what} difference u {node}"));
            }
            for support in supports {
                let naive = fz(&a, support) + fz(&b, support);
                assert_close(fz(&direct, support), block["direct_published_support_force_n"][support].as_f64().unwrap(), &format!("{what} direct {support}"));
                assert_close(naive, block["naive_sum_published_support_force_n"][support].as_f64().unwrap(), &format!("{what} naive {support}"));
                assert_close(naive - fz(&direct, support), empty["expected"]["published_support_force_n"][support].as_f64().unwrap(), &format!("{what} difference {support}"));
            }
        }
    }
    assert_eq!(block["equals_case"], "PA-EMPTY");
}

/// The test-condition document of `case_id` (PA-HT or PA-HT-NONE) on EX: P-A's EX
/// document with the case declared a hydrostatic test, its contents selected from a
/// condition set of zero density, its self-weight generated along global Y, and one pressure
/// region at the test pressure over the run, both caps carried by the pipe.
fn test_document(case_id: &str) -> Value {
    let reference = reference();
    let (model, case) = model_of(&reference, case_id);
    let test = &case["test_condition"];
    // P-A's EX document for its loaded case, then re-pointed at this case.
    let mut document = document("PA-WT", Route::Exact, MODEL_SCHEMA_VERSION);
    let m = &mut document["model"];
    for pipe in m["pipe_segments"].as_array_mut().unwrap() {
        pipe["section"]["material_density"] = q(7850.0, "kg/m^3");
        for key in ["contents_density", "insulation_density"] {
            pipe["section"][key] = q(0.0, "kg/m^3");
        }
        pipe["section"]["insulation_thickness"] = q(0.0, "m");
        pipe["condition_set_ref"] = json!(SET);
    }
    m["condition_sets"] = json!([{"id": SET, "label": "Test contents (the test water is the stored nodal loads)", "provenance": PROV,
        "conditions": [{"key": KEY, "contents_density": q(0.0, "kg/m^3")}]}]);
    let typed: PreviewModel = serde_json::from_value(m.clone()).expect("the P-A document decodes");
    let pipes: Vec<String> = m["pipe_segments"].as_array().unwrap().iter().map(|p| p["id"].as_str().unwrap().to_string()).collect();
    let plan = generate_self_weight_operations(&typed, &SelfWeightRequest {
        case_id: case_id.into(), label: case_id.into(), pipe_refs: pipes.clone(),
        gravity: SelfWeightGravity { value: -9.80665, unit: "m/s^2".into(), axis: "global_y".into() },
        provenance: PROV.into(), source_model_hash: format!("sha256:{}", "0".repeat(64)),
    }).unwrap_or_else(|d| panic!("self-weight plan refused: {d:?}"));
    let mut loads: Vec<Value> = plan.changes[1..].iter().map(|change| serde_json::from_str(&change.after).unwrap()).collect();
    for include in case["includes"].as_array().unwrap() {
        let stored = model["stored_loads"].as_array().unwrap().iter().find(|l| l["id"] == include["load"]).unwrap();
        loads.push(primitive(stored, include["factor"].as_f64().unwrap()));
    }
    let terminal = |node: &str| json!({"node_ref": node, "closure_transfer": "transfers_to_wall", "provenance": PROV});
    m["load_cases"] = json!([{"id": case_id, "label": case_id, "kind": "primitive_user_load", "status": "draft", "provenance": PROV,
        "primitive_loads": loads,
        "pressure_regions": [{"id": format!("region:{case_id}"), "member_pipe_ids": pipes, "pressure_basis": "internal_differential_zero_external_v1",
            "pressure": q(test["test_pressure_pa"].as_f64().unwrap(), "Pa"), "terminals": [terminal("N1"), terminal("N5")], "provenance": PROV}],
        "test_condition": {"kind": "hydrostatic", "held_supports": test["held_supports"]},
        "condition_use": {"contents_density": KEY}}]);
    document
}

/// PA-HT and PA-HT-NONE on EX, both modes: every node's UZ and every published support
/// force along +Z as the reference states them. Held, SH-3 publishes no applied force
/// (the reference's null, an expectation), the case's test-condition record names it
/// among the held supports, and its stiffness and cold-load review rows state that the
/// case holds it as a rigid restraint where neither its rate nor its cold load acts.
/// Held `none`, SH-3 applies its 6000 N as in any case.
#[test]
fn the_test_cases_hold_the_spring_rigid_without_preload_and_none_applies_it() {
    let reference = reference();
    for case_id in TEST_CASES {
        let (_, case) = model_of(&reference, case_id);
        let expected = &case["expected"];
        let held = case["test_condition"]["held_supports"] == "springs_and_constant_effort";
        for mode in MODES {
            let what = format!("{case_id} Exact {mode:?}");
            let envelope = solved(&test_document(case_id), mode, &what);
            for (node, u) in expected["u_nodes_m"].as_object().unwrap() {
                assert_close(uz(&envelope, node), u.as_f64().unwrap(), &format!("{what} u {node}"));
            }
            for (support, force) in expected["published_support_force_n"].as_object().unwrap() {
                assert_close(fz(&envelope, support), force.as_f64().unwrap(), &format!("{what} support force {support}"));
            }
            let mark = envelope["contract_evidence"]["exact_cases"].as_array().unwrap().iter()
                .find(|c| c["load_case_id"] == case_id).unwrap_or_else(|| panic!("{what}: no exact case"))["test_condition"].clone();
            for (support, force) in expected["published_applied_force_n"].as_object().unwrap() {
                if held {
                    assert!(force.is_null(), "{what}: the reference expects no applied force");
                    assert!(rows(&envelope, APPLIED, support, None).is_empty(), "{what}: a held spring publishes no applied force");
                    assert!(mark["held_support_refs"].as_array().unwrap().contains(&json!(support)), "{what}: {mark:#}");
                    for field in ["stiffness", "cold-load"] {
                        let review = envelope["results"].as_array().unwrap().iter()
                            .find(|r| r["kind"] == "spring_hanger_user_input_review" && r["entity_ref"] == json!(support)
                                && r["id"].as_str().unwrap().ends_with(&format!(":{field}")))
                            .unwrap_or_else(|| panic!("{what}: no {field} review row"));
                        let sign = review["metadata"]["sign_convention"].as_str().unwrap();
                        assert!(sign.contains("every load case holds the support as a rigid restraint"), "{what} {field}: {sign}");
                    }
                    assert!(!envelope["diagnostics"].as_array().unwrap().iter().any(|d| d["code"] == "SPRING_HANGER_COLD_LOAD_NOT_APPLIED"),
                        "{what}: a held spring's statement is the test-condition record and its review rows");
                } else {
                    assert_close(applied(&envelope, support), force.as_f64().unwrap(), &format!("{what} applied force {support}"));
                    assert!(mark["held_support_refs"].as_array().unwrap().is_empty(), "{what}: {mark:#}");
                }
            }
            assert!(!envelope["diagnostics"].as_array().unwrap().iter().any(|d| d["code"] == "SPRING_HANGER_LOAD_NOT_APPLIED_AS_PRELOAD"), "{what}");
        }
    }
}
