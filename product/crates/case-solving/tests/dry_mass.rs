//! Check historical mass conventions and the native nominal mechanical wall.
#![cfg(not(swbpipe_replay))]

use open_pipe_stress_product_physics::{
    run_linear_static_preview_value_with_mode,
    self_weight::{
        generate_self_weight_operations, inspect_applied_self_weight, AppliedSelfWeightState,
        SelfWeightGravity, SelfWeightRequest, EXACT_MASS_METHOD, STABLE_MASS_METHOD,
    },
    LinearStaticPreviewRequest, PreviewSolverMode,
};
use serde_json::{json, Value};
use std::f64::consts::PI;

const DIAMETER: f64 = 0.25;
const WALL: f64 = 0.012;
const MILL: f64 = 0.0015;
const STEEL: f64 = 7850.;
const WATER: f64 = 1000.;
const GRAVITY: f64 = -9.81;

fn document(mill: f64, allowance: Option<f64>, contents: bool) -> Value {
    with_basis(mill, allowance, contents, false)
}

fn with_basis(mill: f64, allowance: Option<f64>, contents: bool, nominal: bool) -> Value {
    let mut section = json!({
        "outside_diameter":{"value":DIAMETER,"unit":"m"},
        "wall_thickness":{"value":WALL,"unit":"m"},
        "material_density":{"value":STEEL,"unit":"kg/m^3"},
        "mill_tolerance":{"value":mill,"unit":"m"}
    });
    if nominal {
        section["mechanical_wall"] = json!("nominal");
    }
    if let Some(value) = allowance {
        section["corrosion_allowance"] = json!({"value":value,"unit":"m"});
    }
    if contents {
        section["contents_density"] = json!({"value":WATER,"unit":"kg/m^3"});
    }
    let mut model = json!({
        "schema_version":"0.9.0","document_kind":"openpipestress.product_preview.model",
        "project":{"id":"mass","units":{"length":"m","force":"N","angle":"rad","pressure":"Pa","stress":"Pa","temperature":"degC"}},
        "analysis_status":{"mechanics":"not_run","rule_check":"not_run","professional_acceptance":"not_requested"},
        "nodes":[{"id":"root","position":{"x":0,"y":0,"z":0},"provenance":"invented"},
                 {"id":"tip","position":{"x":3,"y":0,"z":0},"provenance":"invented"}],
        "pipe_segments":[{"id":"span","from":"root","to":"tip","material":"steel",
            "section":section,"y_reference":{"x":0,"y":1,"z":0},"provenance":"invented"}],
        "supports":[{"id":"anchor","node":"root","family":"anchor","restraints":["UX","UY","UZ","RX","RY","RZ"],"provenance":"invented"}],
        "materials":[{"id":"steel","elastic_modulus":{"value":2e11,"unit":"Pa"},"shear_modulus":{"value":8e10,"unit":"Pa"},"provenance":"invented"}],
        "load_cases":[]
    });
    let request = SelfWeightRequest {
        case_id: "weight".into(),
        label: "dry weight".into(),
        pipe_refs: vec!["span".into()],
        gravity: SelfWeightGravity {
            value: GRAVITY,
            unit: "m/s^2".into(),
            axis: "global_y".into(),
        },
        provenance: "invented".into(),
        source_model_hash: format!("sha256:{}", "0".repeat(64)),
    };
    let plan =
        generate_self_weight_operations(&serde_json::from_value(model.clone()).unwrap(), &request)
            .unwrap();
    let mut case: Value = serde_json::from_str(&plan.changes[0].after).unwrap();
    case["primitive_loads"] =
        json!([serde_json::from_str::<Value>(&plan.changes[1].after).unwrap()]);
    model["load_cases"] = json!([case,{"id":"seismic","primitive_loads":[],"provenance":"invented",
        "equivalent_static":{"provenance":"invented","seismic":{"gravity_acceleration":{"value":-GRAVITY,"unit":"m/s^2"},
            "g_factor_y":{"value":-1.0,"unit":"1"}}}}]);
    json!({"model":model,"materials":[]})
}

fn primitive(request: &mut Value) -> &mut Value {
    &mut request["model"]["load_cases"][0]["primitive_loads"][0]
}

fn mass(wall: f64, bore_wall: f64, contents: bool) -> f64 {
    let metal = PI * wall * (DIAMETER - wall) * STEEL;
    let radius = DIAMETER / 2. - bore_wall;
    if contents {
        metal + PI * radius * radius * WATER
    } else {
        metal
    }
}

fn solve(request: &Value) -> Value {
    let check = LinearStaticPreviewRequest::solve_input_checks_value(request.clone()).unwrap();
    let checked = check.findings();
    assert!(
        !checked.iter().any(|d| d.severity == "blocking"),
        "{checked:?}"
    );
    let result = run_linear_static_preview_value_with_mode(
        request.clone(),
        PreviewSolverMode::SparseInteractive,
    )
    .unwrap();
    assert_eq!(
        result.status.mechanics, "MECHANICS_SOLVED",
        "{:?}",
        result.diagnostics
    );
    let out = serde_json::to_value(result).unwrap();
    assert_eq!(
        out["numerical_quality"]["status"], "checks_passed",
        "{}",
        out["diagnostics"]
    );
    out
}

#[test]
fn metal_and_contents_use_their_own_walls_in_both_generators() {
    let trial = |mill, allowance: Option<f64>, contents| {
        let mut request = document(mill, allowance, contents);
        let evidence: Value =
            serde_json::from_str(primitive(&mut request)["provenance"].as_str().unwrap()).unwrap();
        let method = if allowance.is_some() {
            EXACT_MASS_METHOD
        } else {
            STABLE_MASS_METHOD
        };
        assert_eq!(evidence["mass_method"], method);
        for key in ["mass_inputs", "normalized_dependencies"] {
            assert_eq!(
                evidence[key].get("corrosion_allowance").is_none(),
                allowance.is_none()
            );
        }
        let bore_wall = match allowance {
            Some(loss) => WALL - mill - loss,
            None => WALL - mill,
        };
        let metal_wall = if allowance.is_some() {
            WALL
        } else {
            WALL - mill
        };
        assert_eq!(
            evidence["mass_kg_per_m"].as_f64(),
            Some(mass(metal_wall, bore_wall, contents))
        );
        let solved = solve(&request);
        assert_eq!(
            solved["contract_evidence"]["exact_cases"][1]["equivalent_static"]["mass_method"],
            method
        );
        let forces = solved["results"]
            .as_array()
            .unwrap()
            .iter()
            .filter(|r| {
                r["kind"] == "support_reaction_component_v2" && r["metadata"]["component"] == "Fy"
            })
            .map(|r| r["value"].as_f64().unwrap())
            .collect::<Vec<_>>();
        assert_eq!(forces.len(), 2);
        assert!(forces[0] > 0.);
        assert_eq!(forces[0], forces[1]);
        let warnings: Vec<_> = solved["diagnostics"]
            .as_array()
            .unwrap()
            .iter()
            .filter(|d| d["code"] == "MASS_MILL_SECTION")
            .collect();
        if allowance.is_none() {
            assert_eq!(warnings.len(), 2);
            let effect = if mill > 0. {
                "even a zero allowance switches metal mass to the nominal wall"
            } else {
                "entering zero leaves the mass unchanged"
            };
            assert!(warnings.iter().all(|d| d["message"].as_str().unwrap().contains(effect)));
            for (case, load) in [("weight", "self-weight"), ("seismic", "seismic")] {
                assert!(warnings.iter().any(|d| d["severity"] == "warning"
                    && d["affected_refs"] == json!([case, "span", "corrosion_allowance"])
                    && d["message"].as_str().unwrap().contains(load)));
            }
        } else {
            assert!(warnings.is_empty());
        }
        forces[0]
    };
    for contents in [false, true] {
        let nominal = trial(0., None, contents);
        let mill_only = trial(MILL, None, contents);
        let zero = trial(MILL, Some(0.), contents);
        let first = trial(MILL, Some(0.001), contents);
        let second = trial(MILL, Some(0.002), contents);
        assert!(mill_only < nominal && mill_only < zero);
        if contents {
            assert!(nominal < zero && zero < first && first < second);
        } else {
            assert_eq!([zero, first, second], [nominal; 3]);
        }
    }
}

// Why: An imported load was generated from a single wall for metal and contents.
fn imported() -> Value {
    let mut request = document(MILL, None, true);
    let p = primitive(&mut request);
    let mut record: Value = serde_json::from_str(p["provenance"].as_str().unwrap()).unwrap();
    let old_mass = mass(WALL - MILL, WALL - MILL, true);
    record["request_provenance"] = json!("invented independent weight selection");
    record["source_model_hash"] = json!(format!("sha256:{}", "f".repeat(64)));
    record["mass_method"] = json!(STABLE_MASS_METHOD);
    record["mass_kg_per_m"] = json!(old_mass);
    for key in ["mass_inputs", "normalized_dependencies"] {
        record[key]
            .as_object_mut()
            .unwrap()
            .remove("corrosion_allowance");
    }
    p["magnitude"]["value"] = json!(old_mass * GRAVITY);
    record["generated_payload"]["magnitude"] = p["magnitude"].clone();
    p["provenance"] = json!(record.to_string());
    request
}

#[test]
fn imported_weight_must_reproduce_current_mass_and_load() {
    let original = imported();
    let editor = serde_json::from_value(original["model"].clone()).unwrap();
    let status = inspect_applied_self_weight(&editor, None).remove(0);
    assert_eq!(status.state, AppliedSelfWeightState::Fresh);
    assert!(status.replacement.is_none());
    let original_source = original["model"]["load_cases"][0]["primitive_loads"][0]["provenance"]
        .as_str()
        .unwrap();
    assert_eq!(
        editor.load_cases[0].primitive_loads[0]
            .provenance
            .as_deref(),
        Some(original_source)
    );
    let projected = solve(&original);
    assert_eq!(
        projected["results"],
        solve(&document(MILL, None, true))["results"]
    );
    assert!(projected["diagnostics"]
        .as_array()
        .unwrap()
        .iter()
        .any(|d| d["code"] == "MASS_MILL_SECTION" && d["affected_refs"][0] == "weight"));
    for (fault, expected) in [
        ("density", "SELF_WEIGHT_INPUTS_STALE"),
        ("allowance", "SELF_WEIGHT_INPUTS_STALE"),
        ("load", "SELF_WEIGHT_GENERATED_LOAD_MODIFIED"),
        ("snapshot", "SELF_WEIGHT_INPUT_INVALID"),
    ] {
        let mut changed = original.clone();
        let section = &mut changed["model"]["pipe_segments"][0]["section"];
        match fault {
            "density" => section["material_density"]["value"] = json!(7800.),
            "allowance" => section["corrosion_allowance"] = json!({"value":0.,"unit":"m"}),
            "load" => primitive(&mut changed)["magnitude"]["value"] = json!(-1200.),
            _ => {
                let p = primitive(&mut changed);
                let mut record: Value =
                    serde_json::from_str(p["provenance"].as_str().unwrap()).unwrap();
                record["generated_payload"]["magnitude"]["value"] = json!(-1200.);
                p["provenance"] = json!(record.to_string());
            }
        }
        let checks = LinearStaticPreviewRequest::solve_input_checks_value(changed.clone())
            .unwrap()
            .findings();
        let result = run_linear_static_preview_value_with_mode(
            changed,
            PreviewSolverMode::SparseInteractive,
        )
        .unwrap();
        for findings in [&checks, &result.diagnostics] {
            assert!(
                findings
                    .iter()
                    .any(|d| d.severity == "blocking" && d.code == expected),
                "{fault} {findings:?}"
            );
        }
        assert!(result.results.is_empty());
    }
}

#[test]
fn disclosing_the_bore_preserves_seismic_weight_warnings() {
    let mut request = imported();
    request["model"]["load_cases"][1]["primitive_loads"] = json!([{
        "id":"extra","category":"weight","direction":"global_y",
        "target":{"type":"element","pipe":"span"},
        "magnitude":{"value":-1.0,"unit":"N/m"},"dimension":"force_per_length","provenance":"invented"
    }]);
    let warning = |findings: &[open_pipe_stress_product_physics::Diagnostic]| {
        assert!(
            findings.iter().any(
                |d| d.code == "EQUIVALENT_STATIC_SEISMIC_WEIGHT_LOAD_ENTERED"
                    && d.affected_refs == ["seismic", "extra"]
                    && d.severity == "warning"
            ),
            "{findings:?}"
        );
    };
    warning(
        &LinearStaticPreviewRequest::solve_input_checks_value(request.clone())
            .unwrap()
            .findings(),
    );
    let result =
        run_linear_static_preview_value_with_mode(request, PreviewSolverMode::SparseInteractive)
            .unwrap();
    assert_eq!(result.status.mechanics, "MECHANICS_SOLVED");
    warning(&result.diagnostics);
}

#[test]
fn v1_import_requires_explicit_refresh_and_preserves_original_provenance() {
    let mut model: open_pipe_stress_product_physics::PreviewModel = serde_json::from_str(
        include_str!("../../self-weight-plan/tests/fixtures/applied_self_weight_v1.json"),
    )
    .unwrap();
    let original = model.load_cases[0].primitive_loads[0]
        .provenance
        .clone()
        .unwrap();
    let before = inspect_applied_self_weight(&model, None);
    assert_eq!(before[0].state, AppliedSelfWeightState::Stale);
    assert_eq!(
        before[0].diagnostics[0].code,
        "SELF_WEIGHT_METHOD_REFRESH_REQUIRED"
    );
    assert!(before[0].replacement.is_none());
    let hash = format!("sha256:{}", "b".repeat(64));
    let after = inspect_applied_self_weight(&model, Some(&hash));
    let load = after[0].replacement.as_ref().unwrap();
    let evidence: Value = serde_json::from_str(load["provenance"].as_str().unwrap()).unwrap();
    assert_eq!(evidence["legacy_generation_provenance"], original);
    assert_eq!(evidence["mass_method"], STABLE_MASS_METHOD);
    assert_eq!(evidence["source_model_hash"], hash);
    model.load_cases[0].primitive_loads[0] = serde_json::from_value(load.clone()).unwrap();
    assert_eq!(
        inspect_applied_self_weight(&model, None)[0].state,
        AppliedSelfWeightState::Fresh
    );
}

#[test]
fn mixed_seismic_masses_identify_which_member_uses_each_basis() {
    let mut request = document(MILL, None, true);
    let model = &mut request["model"];
    let mut end = model["nodes"][1].clone();
    end["id"] = json!("end");
    end["position"]["x"] = json!(6.);
    model["nodes"].as_array_mut().unwrap().push(end);
    let mut other = model["pipe_segments"][0].clone();
    other["id"] = json!("other");
    other["from"] = json!("tip");
    other["to"] = json!("end");
    other["section"]["corrosion_allowance"] = json!({"value":0.,"unit":"m"});
    model["pipe_segments"].as_array_mut().unwrap().push(other);
    let solved = solve(&request);
    let generation = &solved["contract_evidence"]["exact_cases"][1]["equivalent_static"];
    assert_eq!(generation["mass_method"], "member_section_areas/v1");
    assert_eq!(
        generation["mass_members"],
        json!([
            {"mass_method":STABLE_MASS_METHOD,"pipe_ids":["span"]},
            {"mass_method":EXACT_MASS_METHOD,"pipe_ids":["other"]}
        ])
    );
    assert!(solved["diagnostics"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|d| d["code"] == "MASS_MILL_SECTION")
        .all(|d| d["affected_refs"][1] == "span"));
}

#[test]
fn native_metal_mass_is_nominal_and_the_contents_use_only_entered_deductions() {
    use open_pipe_stress_product_physics::self_weight::NOMINAL_DRY_MASS_METHOD;
    for contents in [false, true] {
        let mut first = None;
        for allowance in [None, Some(0.), Some(0.001)] {
            let mut request = with_basis(MILL, allowance, contents, true);
            let evidence: Value =
                serde_json::from_str(primitive(&mut request)["provenance"].as_str().unwrap())
                    .unwrap();
            let method = if allowance.is_none() {
                NOMINAL_DRY_MASS_METHOD
            } else {
                EXACT_MASS_METHOD
            };
            assert_eq!(evidence["mass_method"], method);
            for key in ["mass_inputs", "normalized_dependencies"] {
                if allowance.is_none() {
                    assert_eq!(evidence[key]["mechanical_wall"], "nominal");
                    assert!(evidence[key].get("corrosion_allowance").is_none());
                }
            }
            let bore = match allowance {
                None => WALL - MILL,
                Some(loss) => WALL - MILL - loss,
            };
            let expected = mass(WALL, bore, contents);
            assert_eq!(evidence["mass_kg_per_m"].as_f64(), Some(expected));
            let solved = solve(&request);
            assert_eq!(
                solved["contract_evidence"]["exact_cases"][1]["equivalent_static"]["mass_method"],
                method
            );
            let reactions = solved["results"]
                .as_array()
                .unwrap()
                .iter()
                .filter(|r| {
                    r["kind"] == "support_reaction_component_v2"
                        && r["metadata"]["component"] == "Fy"
                })
                .map(|r| r["value"].as_f64().unwrap())
                .collect::<Vec<_>>();
            assert_eq!(reactions.len(), 2);
            assert_eq!(reactions[0], reactions[1]);
            assert!((reactions[0] - expected * (-GRAVITY) * 3.).abs() < 1e-8);
            if !contents || allowance == Some(0.) {
                assert_eq!(*first.get_or_insert(reactions[0]), reactions[0]);
            } else if allowance.is_none() {
                first = Some(reactions[0]);
            } else {
                assert!(reactions[0] > first.unwrap());
            }
        }
    }
}
