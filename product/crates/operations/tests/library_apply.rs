//! W-17 library apply:
//! `apply_library_record` on materials, sections and components, the
//! `provenance_record` carriage of the create kinds, and real solves of a
//! model holding an inserted E/nu/G material on the exact and pressure-free
//! routes. Every value here is invented.
use open_pipe_stress_canonical_json::document_validator::{has_blocking, validate_historical_slots};
use open_pipe_stress_operation_applier::{
    apply_operation, apply_operation_batch, canonical_json, sha256_hex,
    validate_operation,
};
use open_pipe_stress_product_physics::{
    run_linear_static_preview_with_mode, LinearStaticPreviewRequest, PreviewSolverMode,
};
use serde_json::{json, Value};

const E_PA: f64 = 2.0e11;
const NU: f64 = 0.3;
/// A stored G deliberately unequal to E/(2(1+nu)), so the route that uses it
/// is visible in the solve.
const STORED_G_PA: f64 = 7.0e10;
const TORQUE_N_M: f64 = 400.0;

fn exact_fixture() -> Value {
    serde_json::from_str(include_str!(
        "../../../../fixtures/model_operations/exact_pressure_authoring_model.json"
    ))
    .unwrap()
}

/// Removes the pressure elongation setting, which needs a pressure contract, and an
/// emptied `model_settings`: a pressure-free document carries neither.
fn without_pressure_elongation(model: &mut Value) {
    let object = model.as_object_mut().unwrap();
    let emptied = object.get_mut("model_settings").and_then(Value::as_object_mut).is_some_and(|settings| {
        settings.remove("pressure_elongation");
        settings.is_empty()
    });
    if emptied {
        object.remove("model_settings");
    }
}

/// The same document on the pressure-free (non-exact) route.
fn pressure_free_fixture() -> Value {
    let mut model = exact_fixture();
    model.as_object_mut().unwrap().remove("pressure_contract");
    without_pressure_elongation(&mut model);
    for case in model["load_cases"].as_array_mut().unwrap() {
        case.as_object_mut().unwrap().remove("pressure_regions");
    }
    // A corrosion allowance needs a pressure contract; the original material
    // needs its own G off the exact route.
    for pipe in model["pipe_segments"].as_array_mut().unwrap() {
        pipe["section"].as_object_mut().unwrap().remove("corrosion_allowance");
    }
    model["materials"][0]["shear_modulus"] = json!({"value":7.7e10,"unit":"Pa"});
    model
}

fn claim(model: &Value) -> Value {
    json!({"algorithm":"sha256","canonicalization":"rfc8785_jcs","payload_scope":"model_payload","value":format!("sha256:{}",sha256_hex(&canonical_json(model)))})
}

#[allow(clippy::too_many_arguments)]
fn intent(operation_kind: &str, change_kind: &str, object: &str, id: &str, path: &str, before: &str, after: &str, unit: &str, dimension: &str) -> Value {
    json!({"operation_id":format!("op:library:{change_kind}:{id}"),"operation_kind":operation_kind,"operation_status":"proposed","author_type":"user",
      "target":{"object_type":object,"ref":id},
      "change":{"change_id":format!("change:library:{change_kind}:{id}"),"change_kind":change_kind,"field_label":"Library record","field_path":path,"before":before,"after":after,"unit":unit,"dimension":dimension,"source_note":"library:material:invented-lib#invented-record"},
      "validation":{"schema_validation":"not_run","constraint_validation":"not_run","unit_validation":"not_run","diff_preview_status":"not_generated","application_status":"not_applied"},
      "rationale":"Invented library apply fixture",
      "audit_boundary":{"mutation_route":"structured_operations_only","direct_model_mutation_allowed":false,"requires_user_acceptance":true,"mutates_accepted_model_state":false},
      "professional_boundary":{"human_review_required":true,"software_makes_compliance_claim":false,"software_makes_certification_claim":false,"software_makes_sealing_claim":false,"software_makes_approval_claim":false,"software_makes_authentication_claim":false}})
}

/// `apply_library_record`: before is the current value of every named member
/// that exists.
fn apply_intent(model: &Value, object: &str, collection: &str, id: &str, after: &Value) -> Value {
    let entity = model[collection].as_array().unwrap().iter().find(|e| e["id"] == id).unwrap();
    let before: serde_json::Map<String, Value> = after
        .as_object()
        .unwrap()
        .keys()
        .filter_map(|path| {
            path.split('.').try_fold(entity, |v, s| v.get(s)).map(|v| (path.clone(), v.clone()))
        })
        .collect();
    intent("modify", "apply_library_record", object, id, "library_record", &canonical_json(&Value::Object(before)), &canonical_json(after), "none", "dimensionless")
}

fn applied(model: &Value, op: &Value) -> (Value, Vec<String>) {
    let hash = claim(model);
    let preview = validate_operation(model, op, Some(&hash));
    assert!(preview.applied_model.is_none());
    let outcome = apply_operation(model, op, Some(&hash));
    assert_eq!(
        serde_json::to_value(&preview.diff_preview).unwrap(),
        serde_json::to_value(&outcome.diff_preview).unwrap()
    );
    let next = outcome.applied_model.unwrap_or_else(|| panic!("{:?}", outcome.diagnostics));
    assert!(!has_blocking(&validate_historical_slots(&next)), "{:?}", validate_historical_slots(&next));
    (next, outcome.diff_preview.iter().map(|row| format!("{}:{}", row.entity_ref, row.field_path)).collect())
}

fn refused(model: &Value, op: &Value) -> Vec<String> {
    let outcome = apply_operation(model, op, Some(&claim(model)));
    assert!(outcome.applied_model.is_none(), "applied unexpectedly");
    outcome.diagnostics.iter().filter(|d| d.severity == "blocking").map(|d| d.code.clone()).collect()
}

fn record(library_kind: &str) -> Value {
    json!({"source_name":"Invented private library","source_location":"local store","redistribution_status":"private_only","review_status":"pending",
        "verification_note":"shear_modulus: derived from E and ν (isotropic), G = E/(2(1+ν))",
        "library_ref":{"library_kind":library_kind,"library_id":"invented-lib","library_version":format!("sha256:{}", "a".repeat(64)),"record_id":"invented-record"}})
}

fn derived_g(e: f64, nu: f64) -> f64 {
    open_pipe_stress_operation_applier::derived_shear_modulus_pa(e, "Pa", nu).unwrap()
}

/// The inserted material: E, nu and G with the exact basis (the HELP_HUMAN
/// E/nu rule: ν is never discarded; G is stored or derived).
fn inserted_material(id: &str, g: f64) -> Value {
    json!({"id":id,"label":"Invented library steel","constitutive_basis":"homogeneous_isotropic_E_nu_v1",
        "elastic_modulus":{"value":E_PA,"unit":"Pa"},"poisson_ratio":{"value":NU,"unit":"1"},"shear_modulus":{"value":g,"unit":"Pa"},
        "provenance":"library:material:invented-lib#invented-record","provenance_record":record("material")})
}

/// Insert the material and point the span at it, as one batch.
fn insert_and_use(model: &Value, material: &Value) -> Value {
    let id = material["id"].as_str().unwrap();
    let create = intent("create", "create_material", "Material", id, "materials", "not_present", &canonical_json(material), "Pa", "stress");
    let mut use_it = intent("modify", "set_field", "Element", "pipe:fixture-span", "material", "material:fixture-isotropic", id, "none", "dimensionless");
    use_it["operation_id"] = json!("op:library:use");
    use_it["change"]["change_id"] = json!("change:library:use");
    let batch = json!({"batch_id":"batch:library-insert","operations":[create, use_it]});
    let outcome = apply_operation_batch(model, &batch, Some(&claim(model)));
    let next = outcome["applied_model"].clone();
    assert!(next.is_object(), "{}", outcome["diagnostics"]);
    assert!(!has_blocking(&validate_historical_slots(&next)));
    next
}

fn tip_rotation_x(model: &Value) -> (f64, Vec<String>) {
    let request: LinearStaticPreviewRequest = serde_json::from_value(json!({"model":model,"materials":[]})).unwrap();
    let result = run_linear_static_preview_with_mode(request, PreviewSolverMode::DenseScrutiny);
    assert_eq!(result.status.mechanics, "MECHANICS_SOLVED", "{:?}", result.diagnostics);
    let row = result
        .results
        .iter()
        .find(|r| {
            r.basis_ref.as_ref().is_some_and(|b| b.ref_id == "case:six-component-load")
                && r.entity_ref == "node:fixture-tip"
                && r.kind == "global_nodal_rotation_x"
        })
        .expect("tip rotation row");
    let radians = match row.unit.as_str() {
        "rad" => row.value,
        "deg" => row.value.to_radians(),
        other => panic!("unexpected rotation unit {other}"),
    };
    (radians, result.diagnostics.iter().map(|d| d.code.clone()).collect())
}

/// theta = T L / (G J) for the fixture's 1 m cantilever (OD 0.12 m, wall 0.01 m).
fn torsion_rotation(g: f64) -> f64 {
    let j = std::f64::consts::PI / 2.0 * (0.06_f64.powi(4) - 0.05_f64.powi(4));
    TORQUE_N_M * 1.0 / (g * j)
}

fn close(actual: f64, expected: f64) {
    assert!((actual - expected).abs() <= expected.abs() * 1e-9, "{actual} vs {expected}");
}

#[test]
fn create_material_and_section_carry_provenance_record() {
    let model = pressure_free_fixture();
    let material = inserted_material("material:library-steel", derived_g(E_PA, NU));
    let op = intent("create", "create_material", "Material", "material:library-steel", "materials", "not_present", &canonical_json(&material), "Pa", "stress");
    let (next, _) = applied(&model, &op);
    let created = next["materials"].as_array().unwrap().iter().find(|m| m["id"] == "material:library-steel").unwrap();
    assert_eq!(created, &material, "the inserted material carries E, nu, G, the basis and the record unchanged");
    // A malformed record is the validator's refusal.
    let mut bad = material.clone();
    bad["provenance_record"]["library_ref"]["payload"] = json!({"record":"snapshot"});
    let op = intent("create", "create_material", "Material", "material:library-steel", "materials", "not_present", &canonical_json(&bad), "Pa", "stress");
    assert!(refused(&model, &op).contains(&"MODEL-PROVENANCE-RECORD-INVALID".to_string()));

    let section = json!({"id":"section:library","name":"Invented library pipe","section_type":"pipe",
        "properties":{"outside_diameter":{"value":0.12,"unit":"m"},"wall_thickness":{"value":0.01,"unit":"m"}},
        "provenance":"library:section:invented-lib#invented-record","provenance_record":record("section")});
    let op = intent("create", "create_section", "Section", "section:library", "sections", "not_present", &canonical_json(&section), "m", "length");
    let (next, _) = applied(&model, &op);
    assert_eq!(next["sections"][0], section);
}

#[test]
fn apply_to_material_authors_absent_members_and_refuses_stale_mismatched_or_required_removals() {
    let mut model = pressure_free_fixture();
    // A legacy E/G material receiving an E/nu record: the basis and nu are
    // absent members the apply creates; G is carried as before.
    model["materials"][0] = json!({"id":"material:fixture-isotropic","label":"old","elastic_modulus":{"value":1.9e11,"unit":"Pa"},
        "shear_modulus":{"value":7.3e10,"unit":"Pa"},"thermal_expansion_coefficient":{"value":1.1e-5,"unit":"1/degC"},"provenance":"invented old source"});
    let after = json!({"label":"Invented library steel","constitutive_basis":"homogeneous_isotropic_E_nu_v1",
        "elastic_modulus":{"value":E_PA,"unit":"Pa"},"poisson_ratio":{"value":NU,"unit":"1"},"shear_modulus":{"value":STORED_G_PA,"unit":"Pa"},
        "provenance":"library:material:invented-lib#invented-record","provenance_record":record("material")});
    let op = apply_intent(&model, "Material", "materials", "material:fixture-isotropic", &after);
    let before: Value = serde_json::from_str(op["change"]["before"].as_str().unwrap()).unwrap();
    assert!(before.get("poisson_ratio").is_none() && before["shear_modulus"]["value"] == 7.3e10);
    let (next, rows) = applied(&model, &op);
    let material = &next["materials"][0];
    assert_eq!(material["shear_modulus"]["value"].as_f64().unwrap().to_bits(), STORED_G_PA.to_bits());
    assert_eq!(material["poisson_ratio"], json!({"value":NU,"unit":"1"}));
    assert_eq!(material["thermal_expansion_coefficient"]["value"], 1.1e-5, "an unwritten member is kept");
    assert_eq!(rows.len(), 7, "{rows:?}");

    // Stale before.
    let mut stale = op.clone();
    stale["change"]["before"] = json!(canonical_json(&json!({"elastic_modulus":{"value":1.0e11,"unit":"Pa"},"label":"old","provenance":"invented old source","shear_modulus":{"value":7.3e10,"unit":"Pa"}})));
    assert_eq!(refused(&model, &stale), vec!["OP-STALE-BEFORE-VALUE"]);
    // Dimension mismatch: a length unit on a modulus.
    let op = apply_intent(&model, "Material", "materials", "material:fixture-isotropic", &json!({"elastic_modulus":{"value":2.0,"unit":"m"}}));
    assert_eq!(refused(&model, &op), vec!["OP-LIBRARY-APPLY-VALUE-INVALID"]);
    // E is never removed.
    let op = apply_intent(&model, "Material", "materials", "material:fixture-isotropic", &json!({"elastic_modulus":null}));
    assert_eq!(refused(&model, &op), vec!["OP-LIBRARY-APPLY-REQUIRED-MEMBER"]);
    // nu without the exact basis is not a valid material.
    let op = apply_intent(&model, "Material", "materials", "material:fixture-isotropic", &json!({"poisson_ratio":{"value":NU,"unit":"1"}}));
    assert_eq!(refused(&model, &op), vec!["OP-LIBRARY-APPLY-MATERIAL-INVALID"]);
    // No hash, no apply.
    let op = apply_intent(&model, "Material", "materials", "material:fixture-isotropic", &after);
    assert!(apply_operation(&model, &op, None).applied_model.is_none());
    // Only listed members are writable.
    let op = apply_intent(&model, "Material", "materials", "material:fixture-isotropic", &json!({"density":{"value":7800,"unit":"kg/m^3"}}));
    assert_eq!(refused(&model, &op), vec!["OP-LIBRARY-APPLY-MEMBER-INVALID"]);
}

/// Two pipes bound to one shared section, the second with a mill tolerance.
fn bound_section_model() -> Value {
    let mut model = pressure_free_fixture();
    model["nodes"].as_array_mut().unwrap().push(json!({"id":"node:fixture-far","position":{"x":2,"y":0,"z":0},"provenance":"invented","label":"far"}));
    let mut second = model["pipe_segments"][0].clone();
    second["id"] = json!("pipe:fixture-second");
    second["from"] = json!("node:fixture-tip");
    second["to"] = json!("node:fixture-far");
    second["section"]["mill_tolerance"] = json!({"value":0.005,"unit":"m"});
    model["pipe_segments"].as_array_mut().unwrap().push(second);
    for pipe in model["pipe_segments"].as_array_mut().unwrap() {
        pipe["section_ref"] = json!("section:shared");
    }
    model["sections"] = json!([{"id":"section:shared","name":"Invented shared","section_type":"pipe",
        "properties":{"outside_diameter":{"value":0.12,"unit":"m"},"wall_thickness":{"value":0.01,"unit":"m"}},"provenance":"invented old source"}]);
    // The load at the far node.
    for load in model["load_cases"][1]["primitive_loads"].as_array_mut().unwrap() {
        load["target"]["node"] = json!("node:fixture-far");
    }
    model
}

#[test]
fn section_apply_propagates_to_every_bound_pipe_or_refuses_the_whole_change() {
    let model = bound_section_model();
    let after = json!({"name":"Invented library pipe","properties.outside_diameter":{"value":0.14,"unit":"m"},
        "properties.wall_thickness":{"value":0.012,"unit":"m"},"provenance":"library:section:invented-lib#invented-record","provenance_record":record("section")});
    let op = apply_intent(&model, "Section", "sections", "section:shared", &after);
    let (next, rows) = applied(&model, &op);
    for pipe in next["pipe_segments"].as_array().unwrap() {
        assert_eq!(pipe["section"]["outside_diameter"], json!({"value":0.14,"unit":"m"}));
        assert_eq!(pipe["section"]["wall_thickness"], json!({"value":0.012,"unit":"m"}));
    }
    assert!(rows.contains(&"pipe:fixture-span:section".to_string()) && rows.contains(&"pipe:fixture-second:section".to_string()), "{rows:?}");
    // The solver finds no stale cache.
    let request: LinearStaticPreviewRequest = serde_json::from_value(json!({"model":next,"materials":[]})).unwrap();
    let result = run_linear_static_preview_with_mode(request, PreviewSolverMode::DenseScrutiny);
    assert!(result.diagnostics.iter().all(|d| d.code != "SECTION_REFERENCE_CACHE_STALE"));
    assert_eq!(result.status.mechanics, "MECHANICS_SOLVED", "{:?}", result.diagnostics);

    // A thinner wall that the second pipe's mill tolerance no longer fits: the
    // whole change is refused, and nothing is applied.
    let thin = json!({"properties.outside_diameter":{"value":0.14,"unit":"m"},"properties.wall_thickness":{"value":0.004,"unit":"m"}});
    let op = apply_intent(&model, "Section", "sections", "section:shared", &thin);
    assert_eq!(refused(&model, &op), vec!["OP-SECTION-BINDING-INVALID"]);
    // A wall over half the diameter is not a pipe section.
    let op = apply_intent(&model, "Section", "sections", "section:shared", &json!({"properties.wall_thickness":{"value":0.07,"unit":"m"}}));
    assert_eq!(refused(&model, &op), vec!["OP-SECTION-GEOMETRY-INVALID"]);
}

fn demo_components() -> Value {
    serde_json::from_str(include_str!("../../../../fixtures/product_preview/invented_demo_model.json")).unwrap()
}

/// The bundled demo with a test-local branch: the demo no longer declares the tee
/// component:C-120 (its node N-120 joins only two pipes, BRANCH_TOPOLOGY_INVALID), so
/// the branch family's required-member check runs on this copy of the removed record.
fn demo_components_with_branch() -> Value {
    let mut model = demo_components();
    let branch = json!({"id":"component:C-120","label":"Invented branch connection marker","kind":"branch","node":"node:N-120",
        "geometry":{"branch_header_pipe_ref":"pipe:P-120","branch_branch_pipe_ref":"pipe:P-110","branch_run_size":{"value":0.168,"unit":"m"},
            "branch_header_size":{"value":0.168,"unit":"m"},"branch_connection_angle":{"value":1.5707963268,"unit":"rad"},
            "branch_connection_type":"invented_unreinforced_tee_preview","branch_reinforcement_reference":"invented_user_entered_no_reinforcement_for_preview",
            "branch_geometry_source_reference":"invented_user_entered_branch_preview_geometry"},
        "modifiers":{"branch_header_sif_user_value":{"value":1.22,"unit":"none"},"branch_branch_sif_user_value":{"value":1.31,"unit":"none"},
            "flexibility_factor_user_value":{"value":1.05,"unit":"none"},"source_reference":"invented_user_entered_branch_modifiers_no_code_table"},
        "mechanics_interface":{"solver_consumption":"mechanics_geometry_only","rule_check_consumption":"user_rule_pack_inputs_only"},
        "completeness":[{"finding_id":"finding:C-120:branch-geometry","status":"complete","diagnostic_code":"BRANCH_RULE_INPUT_MISSING","missing_field_kinds":[]}],
        "provenance":"invented_example_user_entered_branch_values_no_code_table"});
    model["components"].as_array_mut().unwrap().insert(1, branch);
    model
}

#[test]
fn component_apply_checks_family_pair_and_required_members() {
    let model = demo_components();
    // Absent member authored on a rigid component; geometry string rewritten.
    let after = json!({"geometry.weight":{"value":1500,"unit":"N"},"geometry.rigid_component_source_reference":"prev; library:component:invented-lib#invented-record: weight",
        "provenance":"library:component:invented-lib#invented-record","provenance_record":record("component")});
    let op = apply_intent(&model, "Component", "components", "component:C-130", &after);
    let (next, _) = applied(&model, &op);
    let valve = next["components"].as_array().unwrap().iter().find(|c| c["id"] == "component:C-130").unwrap();
    assert_eq!(valve["geometry"]["weight"], json!({"value":1500,"unit":"N"}));
    assert!(valve["geometry"]["center_of_gravity"].is_object(), "unwritten members are kept");

    // Kind mismatch: bend geometry on a valve.
    let op = apply_intent(&model, "Component", "components", "component:C-130", &json!({"geometry.bend_radius":{"value":0.5,"unit":"m"}}));
    assert_eq!(refused(&model, &op), vec!["OP-LIBRARY-APPLY-KIND-MISMATCH"]);
    // Required members are never removed.
    let op = apply_intent(&model, "Component", "components", "component:C-110", &json!({"modifiers.flexibility_factor_user_value":null}));
    assert_eq!(refused(&model, &op), vec!["OP-LIBRARY-APPLY-REQUIRED-MEMBER"]);
    let branched = demo_components_with_branch();
    let op = apply_intent(&branched, "Component", "components", "component:C-120", &json!({"modifiers.flexibility_factor_user_value":null}));
    assert_eq!(refused(&branched, &op), vec!["OP-LIBRARY-APPLY-REQUIRED-MEMBER"]);
    // Placement references are not writable.
    let op = apply_intent(&model, "Component", "components", "component:C-130", &json!({"geometry.rigid_pipe_ref":null}));
    assert_eq!(refused(&model, &op), vec!["OP-LIBRARY-APPLY-MEMBER-INVALID"]);
    // The directional SIF pair needs a realized bend, and travels together.
    let pair = json!({"modifiers.sif_in_plane_user_value":{"value":1.2,"unit":"1"},"modifiers.sif_out_of_plane_user_value":{"value":1.1,"unit":"1"}});
    let op = apply_intent(&model, "Component", "components", "component:C-110", &pair);
    assert_eq!(refused(&model, &op), vec!["OP-LIBRARY-APPLY-SIF-PAIR"]);
    let op = apply_intent(&model, "Component", "components", "component:C-110", &json!({"modifiers.sif_in_plane_user_value":{"value":1.2,"unit":"1"}}));
    assert_eq!(refused(&model, &op), vec!["OP-LIBRARY-APPLY-SIF-PAIR"]);
    // An agent never writes the bend flexibility factor.
    let mut op = apply_intent(&model, "Component", "components", "component:C-110", &json!({"modifiers.flexibility_factor_user_value":{"value":1.2,"unit":"none"}}));
    op["author_type"] = json!("agent");
    assert!(refused(&model, &op).contains(&"OP-BEND-FLEXIBILITY-USER-ENTRY-REQUIRED".to_string()));
    // Nor any other modifier member, such as a SIF (RT-E1 M2-D1).
    let mut op = apply_intent(&model, "Component", "components", "component:C-110", &json!({"modifiers.sif_user_value":{"value":1.5,"unit":"1"}}));
    op["author_type"] = json!("agent");
    assert!(refused(&model, &op).contains(&"OP-COMPONENT-MODIFIER-USER-ENTRY-REQUIRED".to_string()));
    // Applying the same values again changes nothing and is refused as such.
    let op = apply_intent(&next, "Component", "components", "component:C-130", &after);
    assert_eq!(refused(&next, &op), vec!["OP-LIBRARY-APPLY-UNCHANGED"]);
}

#[test]
fn inserted_e_nu_g_material_solves_with_the_route_specific_g() {
    let g_derived = derived_g(E_PA, NU);
    // Independent check of the derivation's arithmetic: 2e11 / 2.6.
    assert!((g_derived - 76_923_076_923.076_92).abs() < 1e-3);

    // Exact route: the solver derives G from the selected E/nu pair and
    // ignores a retained G, with a warning (pressure_material.rs).
    let exact = exact_fixture();
    let (stored_exact, codes) = tip_rotation_x(&insert_and_use(&exact, &inserted_material("material:library-steel", STORED_G_PA)));
    close(stored_exact, torsion_rotation(g_derived));
    assert!(codes.contains(&"EXACT_PRESSURE_REDUNDANT_G_IGNORED".to_string()), "{codes:?}");
    let (derived_exact, codes) = tip_rotation_x(&insert_and_use(&exact, &inserted_material("material:library-steel", g_derived)));
    close(derived_exact, torsion_rotation(g_derived));
    assert!(codes.contains(&"EXACT_PRESSURE_REDUNDANT_G_IGNORED".to_string()), "a derived G is retained too, and also ignored");

    // Pressure-free route: the stored G is the stiffness G; nu and the basis
    // are carried and unused for torsion.
    let free = pressure_free_fixture();
    let (stored_free, codes) = tip_rotation_x(&insert_and_use(&free, &inserted_material("material:library-steel", STORED_G_PA)));
    close(stored_free, torsion_rotation(STORED_G_PA));
    assert!(!codes.contains(&"EXACT_PRESSURE_REDUNDANT_G_IGNORED".to_string()));
    let (derived_free, _) = tip_rotation_x(&insert_and_use(&free, &inserted_material("material:library-steel", g_derived)));
    close(derived_free, torsion_rotation(g_derived));
    // With a derived G the two routes agree.
    assert!((derived_free - derived_exact).abs() <= derived_exact.abs() * 1e-12);
}

/// A verbatim port of the dyadic `Scaled` arithmetic of
/// `core/product_physics/src/pressure_exact.rs` (private to that crate), used
/// to state the exact route's G derivation independently of the applier.
mod solver_scaled {
    #[derive(Clone, Copy)]
    pub struct Scaled { mantissa: f64, exponent: i32 }
    impl Scaled {
        pub fn from_f64(value: f64) -> Self {
            if value == 0.0 { return Self { mantissa: value, exponent: 0 }; }
            let bits = value.to_bits();
            let sign = bits & (1u64 << 63);
            let biased = ((bits >> 52) & 0x7ff) as i32;
            let fraction = bits & ((1u64 << 52) - 1);
            if biased != 0 {
                Self { mantissa: f64::from_bits(sign | (1022u64 << 52) | fraction), exponent: biased - 1022 }
            } else {
                let highest_bit = 63 - fraction.leading_zeros() as i32;
                let magnitude = (fraction as f64) / power_of_two(highest_bit + 1);
                Self { mantissa: magnitude.copysign(value), exponent: highest_bit + 1 - 1074 }
            }
        }
        fn from_parts(mantissa: f64, exponent: i32) -> Self {
            let normalized = Self::from_f64(mantissa);
            if normalized.mantissa == 0.0 { normalized } else { Self { mantissa: normalized.mantissa, exponent: normalized.exponent + exponent } }
        }
        pub fn add(self, other: Self) -> Self {
            if self.mantissa == 0.0 { return other; }
            if other.mantissa == 0.0 { return self; }
            let exponent = self.exponent.max(other.exponent);
            let left = align_mantissa(self.mantissa, self.exponent - exponent);
            let right = align_mantissa(other.mantissa, other.exponent - exponent);
            Self::from_parts(left + right, exponent)
        }
        pub fn mul(self, other: Self) -> Self {
            if self.mantissa == 0.0 || other.mantissa == 0.0 { return Self::from_f64(self.mantissa * other.mantissa); }
            Self::from_parts(self.mantissa * other.mantissa, self.exponent + other.exponent)
        }
        pub fn div(self, other: Self) -> Option<Self> {
            if other.mantissa == 0.0 { return None; }
            if self.mantissa == 0.0 { return Some(Self::from_f64(self.mantissa / other.mantissa)); }
            Some(Self::from_parts(self.mantissa / other.mantissa, self.exponent - other.exponent))
        }
        pub fn to_f64(self) -> f64 {
            if self.mantissa == 0.0 { return self.mantissa; }
            if self.exponent > 1024 { return f64::INFINITY.copysign(self.mantissa); }
            if self.exponent == 1024 { return (self.mantissa * power_of_two(1023)) * 2.0; }
            if self.exponent < -1074 { return 0.0f64.copysign(self.mantissa); }
            self.mantissa * power_of_two(self.exponent)
        }
    }
    fn align_mantissa(mantissa: f64, exponent_shift: i32) -> f64 {
        if exponent_shift < -1074 { 0.0f64.copysign(mantissa) } else { mantissa * power_of_two(exponent_shift) }
    }
    fn power_of_two(exponent: i32) -> f64 {
        if exponent >= -1022 { f64::from_bits(((exponent + 1023) as u64) << 52) } else { f64::from_bits(1u64 << (exponent + 1074)) }
    }
    /// `IsotropicENu::new(e_pa, nu)`'s G: (2 × (1 + ν)), then E / that.
    pub fn exact_route_g(e_pa: f64, nu: f64) -> Option<f64> {
        if !e_pa.is_finite() || !nu.is_finite() || e_pa <= 0.0 || nu <= -1.0 || nu >= 0.5 { return None; }
        let denominator = Scaled::from_f64(2.0).mul(Scaled::from_f64(1.0).add(Scaled::from_f64(nu)));
        let g = Scaled::from_f64(e_pa).div(denominator)?.to_f64();
        (g.is_finite() && g > 0.0).then_some(g)
    }
}

#[test]
fn derived_g_is_bit_identical_to_the_exact_route_derivation_across_a_sweep() {
    use open_pipe_stress_operation_applier::derived_shear_modulus_pa;
    use open_pipe_stress_units::{canonical_unit, convert_for_dimension, unit_by_symbol, Dimension};
    let moduli = [2.0e11, 2.07e11, 1.9999999999999998e11, 193e9, 7.5e10, 1.0, 3.0e-300, 1.0e300, 1.7976931348623157e308, 123456789.123456789, 0.1 + 0.2];
    let ratios = [0.3, 0.1 + 0.2, 0.29, 1.0 / 3.0, 0.49999999999999994, 0.0, -0.0, 1e-17, -1e-17, 5e-324, -0.5, -0.9999999999999999, 0.2928, 0.27];
    let units = ["Pa", "kPa", "MPa", "GPa", "psi", "ksi"];
    let mut compared = 0;
    for unit in units {
        for &e in &moduli {
            for &nu in &ratios {
                // The solver's normalize_quantity path for E.
                let from = unit_by_symbol(unit, Dimension::Stress).unwrap();
                let Ok(e_pa) = convert_for_dimension(e, Dimension::Stress, from, canonical_unit(Dimension::Stress).unwrap()) else { continue };
                let reference = solver_scaled::exact_route_g(e_pa, nu);
                match derived_shear_modulus_pa(e, unit, nu) {
                    Ok(g) => {
                        assert_eq!(Some(g.to_bits()), reference.map(f64::to_bits), "E={e} {unit}, nu={nu}");
                        compared += 1;
                    }
                    // Refused only where the exact route has no normal positive G either.
                    Err(_) => assert!(reference.is_none_or(|g| !g.is_normal()), "E={e} {unit}, nu={nu}: {reference:?}"),
                }
            }
        }
    }
    assert!(compared > 300, "{compared}");
}

/// Every `G_pa` the solve result publishes for `pipe_id` (the exact route's
/// per-member material evidence: the G that built stiffness).
fn published_g(value: &Value, pipe_id: &str, found: &mut Vec<f64>) {
    match value {
        Value::Object(map) => {
            if map.get("pipe_id").and_then(Value::as_str) == Some(pipe_id) {
                if let Some(g) = map.get("G_pa").and_then(Value::as_f64) {
                    found.push(g);
                }
            }
            map.values().for_each(|child| published_g(child, pipe_id, found));
        }
        Value::Array(items) => items.iter().for_each(|child| published_g(child, pipe_id, found)),
        _ => {}
    }
}

#[test]
fn desktop_derived_g_equals_the_g_the_exact_route_builds_stiffness_with_bit_for_bit() {
    use open_pipe_stress_operation_applier::derived_shear_modulus_pa;
    // Public product_physics API: the exact route publishes, per member, the
    // G that built its stiffness (`pipe_materials[].G_pa`).
    for (e, unit, nu) in [(207.0, "GPa", 0.29), (2.0e11, "Pa", 0.3), (193000.0000001, "MPa", 0.1 + 0.2), (29000.0, "ksi", 1.0 / 3.0), (69.0, "GPa", -0.9999999999999999)] {
        let g = derived_shear_modulus_pa(e, unit, nu).unwrap();
        let material = json!({"id":"material:library-steel","label":"Invented library steel","constitutive_basis":"homogeneous_isotropic_E_nu_v1",
            "elastic_modulus":{"value":e,"unit":unit},"poisson_ratio":{"value":nu,"unit":"1"},"shear_modulus":{"value":g,"unit":"Pa"},
            "provenance":"library:material:invented-lib#invented-record","provenance_record":record("material")});
        let model = insert_and_use(&exact_fixture(), &material);
        let request: LinearStaticPreviewRequest = serde_json::from_value(json!({"model":model,"materials":[]})).unwrap();
        let result = serde_json::to_value(run_linear_static_preview_with_mode(request, PreviewSolverMode::DenseScrutiny)).unwrap();
        let mut found = Vec::new();
        published_g(&result, "pipe:fixture-span", &mut found);
        assert!(!found.is_empty(), "the exact route publishes the member's G");
        for published in found {
            assert_eq!(published.to_bits(), g.to_bits(), "E={e} {unit}, nu={nu}");
        }
    }
}

#[test]
fn emission_golden_library_version_is_the_records_rfc8785_sha256() {
    // The record the desktop emission golden inserts (desktopEmission.golden.test.ts),
    // restated here: the digest the webview computed must equal the native one.
    let provenance = json!({"source_name":"Invented emission handbook","source_location":"invented://emission/handbook","source_license":"invented-permissive",
        "contributor":"Invented contributor","contributor_certification":"invented-attestation","redistribution_status":"public_permissive","review_status":"pending"});
    let property = |kind: &str, magnitude: f64, unit_id: &str| json!({"property_id":format!("mat.invented.emission.{kind}"),"property_kind":kind,
        "value_status":"provided","required_for":"mechanics_solve","provenance":provenance,"review_status":"pending",
        "value":{"magnitude":magnitude,"unit_ref":{"ref_type":"UnitDefinition","ref_id":unit_id},"dimension_id":"stress","quantity_kind":"unit_bearing",
            "unit_required":true,"missing_unit_behavior":"diagnostic_blocking","provenance":provenance}});
    let record = json!({"material_id":"mat.invented.emission","name":"Invented emission steel","material_family":"invented_example","privacy_class":"public_permissive",
        "redistribution_status":"public_permissive","properties":[property("elastic_modulus",2.0e11,"unit:pascal"),property("poisson_ratio",0.3,"unit:one")],
        "allowables":[],"completeness":[],"provenance":provenance,"review_status":"pending"});
    let golden: Value = serde_json::from_str(include_str!("../../../../fixtures/model_document/desktop_emitted.json")).unwrap();
    let entry = golden["entries"].as_array().unwrap().iter().find(|e| e["path"] == "library_material_insert").unwrap();
    let material = entry["document"]["materials"].as_array().unwrap().iter().find(|m| m["id"] == "material:library-emission").unwrap();
    assert_eq!(
        material["provenance_record"]["library_ref"]["library_version"],
        json!(format!("sha256:{}", sha256_hex(&canonical_json(&record))))
    );
    // Cleanup C1: the golden's document is exact-route, where a library material is applied by E and nu with its
    // basis and no G is stored (the route derives G; the test above holds that derivation to the native bits).
    assert_eq!(material["constitutive_basis"], json!("homogeneous_isotropic_E_nu_v1"));
    assert_eq!(material["poisson_ratio"], json!({"value": 0.3, "unit": "1"}));
    assert!(material.get("shear_modulus").is_none(), "no G is stored on an exact-route document: {material}");
}

/// HELP_HUMAN, 2026-10-23: "Each refusal must tell the user how to proceed".
/// Each applier-side library-apply refusal names its cause and the way
/// forward; the texts are pinned here.
fn refusal_messages() -> Vec<(String, String)> {
    let message = |model: &Value, op: &Value| -> (String, String) {
        let outcome = apply_operation(model, op, Some(&claim(model)));
        assert!(outcome.applied_model.is_none());
        let d = outcome.diagnostics.iter().find(|d| d.severity == "blocking").unwrap();
        (d.code.clone(), d.message.clone())
    };
    let mut out = Vec::new();
    let mut material_model = pressure_free_fixture();
    material_model["materials"][0] = json!({"id":"material:fixture-isotropic","label":"old","elastic_modulus":{"value":1.9e11,"unit":"Pa"},
        "shear_modulus":{"value":7.3e10,"unit":"Pa"},"provenance":"invented old source"});
    let id = "material:fixture-isotropic";
    out.push(message(&material_model, &apply_intent(&material_model, "Material", "materials", id, &json!({"density":{"value":7800,"unit":"kg/m^3"}}))));
    out.push(message(&material_model, &apply_intent(&material_model, "Material", "materials", id, &json!({"elastic_modulus":{"value":2.0,"unit":"m"}}))));
    out.push(message(&material_model, &apply_intent(&material_model, "Material", "materials", id, &json!({"elastic_modulus":null}))));
    out.push(message(&material_model, &apply_intent(&material_model, "Material", "materials", id, &json!({"poisson_ratio":{"value":0.3,"unit":"1"}}))));
    let mut stale = apply_intent(&material_model, "Material", "materials", id, &json!({"label":"new"}));
    stale["change"]["before"] = json!("{\"label\":\"older\"}");
    out.push(message(&material_model, &stale));
    out.push(message(&material_model, &apply_intent(&material_model, "Material", "materials", id, &json!({"label":"old"}))));
    let sections = bound_section_model();
    out.push(message(&sections, &apply_intent(&sections, "Section", "sections", "section:shared", &json!({"properties.outside_diameter":{"value":0.14,"unit":"m"},"properties.wall_thickness":{"value":0.004,"unit":"m"}}))));
    out.push(message(&sections, &apply_intent(&sections, "Section", "sections", "section:shared", &json!({"properties.wall_thickness":{"value":0.07,"unit":"m"}}))));
    let demo = demo_components();
    out.push(message(&demo, &apply_intent(&demo, "Component", "components", "component:C-130", &json!({"geometry.bend_radius":{"value":0.5,"unit":"m"}}))));
    out.push(message(&demo, &apply_intent(&demo, "Component", "components", "component:C-110", &json!({"modifiers.sif_in_plane_user_value":{"value":1.2,"unit":"1"}}))));
    let mut absent = apply_intent(&material_model, "Material", "materials", id, &json!({"label":"new"}));
    absent["target"]["ref"] = json!("material:absent");
    out.push(message(&material_model, &absent));
    let mut shape = apply_intent(&material_model, "Material", "materials", id, &json!({"label":"new"}));
    shape["change"]["field_path"] = json!("label");
    out.push(message(&material_model, &shape));
    let mut payload = apply_intent(&material_model, "Material", "materials", id, &json!({"label":"new"}));
    payload["change"]["after"] = json!("[]");
    out.push(message(&material_model, &payload));
    out
}

#[test]
fn every_applier_library_refusal_names_its_cause_and_the_way_forward() {
    let expected = [
        ("OP-LIBRARY-APPLY-MEMBER-INVALID", "`density` is not a member a library record can write on a Material. Prepare the apply again from the Library Manager, which builds this change."),
        ("OP-LIBRARY-APPLY-VALUE-INVALID", "`elastic_modulus` unit `m` is not an accepted DEC-018 stress unit; nothing is converted. Correct the value or its unit in the library, re-import it, and prepare the apply again."),
        ("OP-LIBRARY-APPLY-REQUIRED-MEMBER", "`elastic_modulus` is required for this Material and is never removed by a library apply. Keep the member (choose \"keep them\"), or apply a record that supplies it."),
        ("OP-LIBRARY-APPLY-MATERIAL-INVALID", "The applied material would be invalid: E/nu authoring requires homogeneous_isotropic_E_nu_v1. Choose the other material mode, or a record with a complete E/ν or E/G set, and prepare the apply again."),
        ("OP-STALE-BEFORE-VALUE", "The change's before no longer matches the current members of `material:fixture-isotropic` ({\"label\":\"old\"}). The model changed after the apply was prepared; prepare it again."),
        ("OP-LIBRARY-APPLY-UNCHANGED", "Every member already holds the library value; `material:fixture-isotropic` is unchanged. There is nothing to apply; choose a different record or leave the entity as it is."),
        ("OP-SECTION-BINDING-INVALID", "Mill tolerance must be nonnegative and leave a positive effective wall. Adjust the bound pipes' mill tolerance or corrosion allowance, or detach them from the section, then apply again."),
        ("OP-SECTION-GEOMETRY-INVALID", "Section `section:shared` requires type pipe and accepted length quantities with 0 < wall < outside diameter / 2. Choose a record whose wall thickness is less than half its outside diameter."),
        ("OP-LIBRARY-APPLY-KIND-MISMATCH", "`geometry.bend_radius` belongs to the bend/elbow families; component `component:C-130` is a `valve`. Choose a record for this component's kind, or select a component of the record's kind."),
        ("OP-LIBRARY-APPLY-SIF-PAIR", "The in-plane and out-of-plane SIF values are written together or not at all. Supply both directional SIF values, and apply them only to a bend realized as the curved-bend macro element."),
        ("OP-TARGET-NOT-FOUND", "Material `material:absent` was not found in the current model. Select an entity that is in the model and prepare the apply again."),
        ("OP-LIBRARY-APPLY-SHAPE-INVALID", "`apply_library_record` carries field_path `library_record`, unit none and dimension dimensionless. Prepare the apply again from the Library Manager, which builds this change."),
        ("OP-LIBRARY-APPLY-PAYLOAD-INVALID", "The change's after must be a non-empty JSON object of member paths. Prepare the apply again from the Library Manager, which builds this change."),
    ];
    let actual = refusal_messages();
    assert_eq!(actual.len(), expected.len());
    for ((code, message), (expected_code, expected_message)) in actual.iter().zip(expected) {
        assert_eq!(code, expected_code);
        assert_eq!(message, expected_message);
    }
}

#[path = "support/editor.rs"]
mod held;
#[path = "support/requests.rs"]
mod requests;

mod held_records {
    use super::{held, requests::*};
    use open_pipe_stress_canonical_json::model::{Author, Model, Origin};
    use open_pipe_stress_operation_applier::editor::{Editor, Sources};
    use serde_json::{json, Value};

    const SOURCE: &str = "opened-library.json";
    const DIGEST: &str = "dd73404cea137a9bd088ecde0088f7f6ada5f67c83dabef804bc6d14f416f049";

    fn original() -> Vec<u8> {
        let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("tests/fixtures")
            .join(SOURCE);
        std::fs::read(path).unwrap()
    }
    fn select(target: &str, entry: &str) -> Value {
        json!({"operation":"apply_library_record","id":format!("select-{target}"),
            "arguments":{"target":target,"provider":"sample","entry":entry}})
    }
    fn valve() -> Value {
        let q = |n, unit: &str| json!({"value":n,"unit":unit});
        let mut body = create(
            "insert_component_symbol",
            "valve",
            0,
            json!({
                "from_node":"origin","to_node":"end","geometry_source":"Invented size",
                "stiffness_behaviour_reference":"Invented behaviour",
                "rigid_body_length":q(2.,"m"),"end_a_size":q(200.,"mm"),"end_b_size":q(100.,"mm"),
                "component_weight":q(500.,"N"),"centre_of_gravity_x":q(1.,"m"),
                "centre_of_gravity_y":q(-5.,"mm"),"centre_of_gravity_z":q(0.,"in")
            }),
        );
        body["arguments"]["record"] = json!("valve");
        body
    }
    fn confirm(id: &str, field: &str) -> Value {
        json!({"operation":"confirm_value","id":"approve-field","arguments":{"target":id,"field":field}})
    }

    #[test]
    fn apply_each_actual_record_and_keep_its_file_version_digest_and_row_separate_from_the_author()
    {
        let list = catalogue();
        let bytes = original();
        let document: Value = serde_json::from_slice(&bytes).unwrap();
        let steps = [
            select("fitting", "bend-factors"),
            select("original-factors", "directional"),
            select("valve", "valve-spring"),
            select("section", "section-size"),
            select("material", "material-elasticity"),
        ];
        for actor in AUTHORS {
            let mut sources = Sources::default();
            sources.add_library("sample", SOURCE, &bytes).unwrap();
            let mut editor = Editor::new(&list, held::document(), ())
                .unwrap()
                .with_sources(sources);
            apply(&mut editor, Author::Person, &valve());
            let prior = editor.model().clone();
            let mut single = editor.clone();
            let changes = apply(&mut editor, actor, &json!(steps));
            for (step, change) in steps.iter().zip(&changes) {
                apply(&mut single, actor, step);
                let name = step["arguments"]["entry"].as_str().unwrap();
                let expected = Origin::Library {
                    file: SOURCE.into(),
                    version: "trial-4".into(),
                    content_sha256: DIGEST.into(),
                    record: name.into(),
                };
                let fields = document["records"][name]["values"].as_object().unwrap();
                let after = editor.model().get(&change.target).unwrap();
                let before = prior.get(&change.target).unwrap();
                assert_eq!(after.source, before.source);
                assert_eq!(after.kept, before.kept);
                assert_eq!(&change.records[0].before.as_ref().unwrap().record, before);
                assert_eq!(&change.records[0].after.as_ref().unwrap().record, after);
                assert_eq!(change.entries.len(), fields.len());
                for (key, raw) in fields {
                    let expected_value = serde_json::from_value(raw.clone()).unwrap();
                    let entry = &change.entries[key];
                    assert_eq!(entry.value, expected_value, "{name}.{key}");
                    assert_eq!(entry.source.origin, expected, "{name}.{key}");
                    assert_eq!(entry.source.author, actor);
                    assert_eq!(entry.source.pending, actor == Author::Assistant);
                    assert_eq!(after.fields[key].entered.as_ref(), Some(entry));
                }
            }
            assert_eq!(single.model().stored(), editor.model().stored());
            let mut reopened =
                Editor::new(&list, Model::open(editor.model().stored()).unwrap(), ()).unwrap();
            let stored = reopened.model().stored().to_owned();
            reject(&mut reopened, actor, &steps[0]);
            for (id, field) in [
                ("fitting", "flexibility_in_plane"),
                ("original-factors", "out_of_plane"),
                ("valve", "linear_stiffness"),
            ] {
                apply(&mut reopened, Author::Assistant, &confirm(id, field));
            }
            assert_eq!(reopened.model().stored(), stored);
            let confirm = confirm("fitting", "flexibility_in_plane");
            apply(&mut reopened, Author::Person, &confirm);
            let row = reopened.model().get("fitting").unwrap();
            let chosen = &row.fields["flexibility_in_plane"]
                .entered
                .as_ref()
                .unwrap()
                .source;
            assert_eq!(
                chosen.origin,
                changes[0].entries["flexibility_in_plane"].source.origin
            );
            assert_eq!(chosen.confirmation.is_some(), actor == Author::Assistant);
            assert!(!chosen.pending);
            assert_eq!(
                row.fields["flexibility_out_of_plane"]
                    .entered
                    .as_ref()
                    .unwrap()
                    .source
                    .pending,
                actor == Author::Assistant
            );
        }
    }

    #[test]
    fn equal_file_names_and_versions_cannot_alias_distinct_library_bytes() {
        let list = catalogue();
        let bytes = original();
        let modified = std::str::from_utf8(&bytes).unwrap().replace("1.75", "1.95");
        let changed_digest = super::sha256_hex(&modified);
        assert_ne!(changed_digest, DIGEST);
        for actor in AUTHORS {
            let mut sources = Sources::default();
            sources.add_library("sample", SOURCE, &bytes).unwrap();
            sources
                .add_library("other", SOURCE, modified.as_bytes())
                .unwrap();
            assert!(sources
                .add_library("sample", SOURCE, modified.as_bytes())
                .is_err());
            let mut editor = Editor::new(&list, held::document(), ())
                .unwrap()
                .with_sources(sources);
            let step = select("fitting", "bend-factors");
            let first = apply(&mut editor, actor, &step);
            let mut second = step.clone();
            second["arguments"]["provider"] = json!("other");
            let next = apply(&mut editor, actor, &second);
            for (receipt, digest) in [(&first, DIGEST), (&next, changed_digest.as_str())] {
                assert_eq!(
                    receipt[0].entries["flexibility_in_plane"].source.origin,
                    Origin::Library {
                        file: SOURCE.into(),
                        version: "trial-4".into(),
                        content_sha256: digest.into(),
                        record: "bend-factors".into()
                    }
                );
            }
            assert_eq!(
                editor
                    .model()
                    .get("fitting")
                    .unwrap()
                    .quantity("flexibility_in_plane")
                    .unwrap()
                    .value,
                1.95
            );
            assert_eq!(
                first[0].entries["flexibility_out_of_plane"],
                next[0].entries["flexibility_out_of_plane"]
            );
            for bad in [
                select("fitting", "unknown"),
                select("fitting", "material-elasticity"),
                select("node", "bend-factors"),
            ] {
                reject(&mut editor, actor, &bad);
                let mut late = bad;
                late["id"] = json!("late");
                reject(&mut editor, actor, &json!([step, late]));
            }
        for (key, entry) in [
            ("", "record"),
            ("sample", " "),
            (" sample", "record"),
            ("sample", "record "),
        ] {
            let bad = json!({"id":"pick","operation":"apply_library_record",
                "arguments":{"target":"fitting","provider":key,"entry":entry}});
            assert!(reject(&mut editor, actor, &bad).contains("Arguments do not match"));
        }
            for key in [
                "origin",
                "file",
                "version",
                "content_sha256",
                "record",
                "kept",
                "values",
                "approval",
                "actor",
                "source",
            ] {
                let mut invalid = step.clone();
                invalid["arguments"][key] = json!("claimed");
                reject(&mut editor, actor, &invalid);
            }
        }
    }

    #[test]
    fn library_values_cannot_replace_placement_identity_or_half_a_directional_pair() {
        let mut sources = Sources::default();
        for key in ["", " ", " key", "key "] {
            assert!(sources.add_library(key, SOURCE, &original()).is_err());
        }
        for (name, data) in [
            (SOURCE, vec![255]),
            ("", original()),
            (" ", original()),
            (SOURCE, b"{".to_vec()),
            (
                SOURCE,
                br#"{"version":"v","version":"v2","records":{}}"#.to_vec(),
            ),
        ] {
            assert!(sources.add_library("slot", name, &data).is_err());
        }
        let q = |n, unit: &str| json!({"value":n,"unit":unit});
        for (kind, values) in [
            ("material", json!({"provenance":"Cannot supply an origin"})),
            ("bend", json!({"stiffness_scale":q(2.,"1"),"modifier_source":"Invalid family"})),
            ("unknown", json!({"name":"Unrecognized"})),
            ("section", json!({})),
            ("material", json!({"kept":true})),
            ("material", json!({"elastic_modulus":q(1.,"m")})),
            ("material", json!({"elastic_modulus":q(-1.,"GPa")})),
            ("section", json!({"material":"other"})),
            ("section", json!({"notes":"not a section property"})),
            ("intensification", json!({"place":"end"})),
            ("intensification", json!({"in_plane":q(1.5,"1")})),
            ("bend", json!({"from_node":"origin"})),
            ("bend", json!({"geometry_source":true})),
            ("valve", json!({"modifier_source":" "})),
            ("valve", json!({"linear_stiffness":q(0.,"N/m")})),
            ("pipe", json!({"to_node":"end"})),
            ("support", json!({"family":"guide"})),
            ("node", json!({"name":"Overwrite"})),
        ] {
            let raw = json!({"version":"v1","records":{"r":{"kind":kind,"values":values}}});
            assert!(
                sources
                    .add_library("slot", SOURCE, raw.to_string().as_bytes())
                    .is_err(),
                "{raw}"
            );
        }
        for raw in [
            json!({"version":"v1","records":{}}),
            json!({"version":" ","records":{"r":{"kind":"material","values":{"name":"Test"}}}}),
            json!({"version":"v1","records":{" r":{"kind":"material","values":{"name":"Test"}}}}),
            json!({"version":"v1","records":{"":{"kind":"material","values":{"name":"Test"}}}}),
            json!({"version":"v1","records":{"r":{"kind":"material","origin":"person","values":{"name":"Test"}}}}),
        ] {
            assert!(
                sources
                    .add_library("slot", SOURCE, raw.to_string().as_bytes())
                    .is_err(),
                "{raw}"
            );
        }
        sources.add_library("slot", SOURCE, &original()).unwrap();
    }

    #[test]
    fn property_selection_uses_the_carried_family_rules_and_editor_checks_the_result() {
        let q = |n, unit: &str| json!({"value":n,"unit":unit});
        let mut inputs = Sources::default();
        let valid = json!({"version":"v","records":{
            "elastic":{"kind":"material","values":{"name":"Invented material","expansion_coefficient":q(1e-5,"1/K")}},
            "section":{"kind":"section","values":{"name":"Invented section","outside_diameter":q(0.24,"m"),"wall_thickness":q(120.,"mm")}},
            "bend":{"kind":"bend","values":{"name":"Selection","geometry_source":"Invented dimensions","radius":q(1.,"m"),"angle":q(150.,"deg")}},
            "branch":{"kind":"branch","values":{"geometry_source":"Invented branch","header_size":q(100.,"mm"),"run_size":q(0.3,"m"),
                "connection_angle":q(60.,"deg"),"reinforcement_area":q(0.0001,"m^2"),"flexibility_factor":q(1.1,"1"),"modifier_source":"Stated factor"}},
            "rigid":{"kind":"reducer","values":{"geometry_source":"Invented reducer","rigid_body_length":q(200.,"mm"),
                "end_a_size":q(0.1,"m"),"end_b_size":q(0.08,"m"),"component_weight":q(120.,"N")}},
            "joint":{"kind":"expansion_joint","values":{"geometry_source":"Invented joint","effective_area":q(0.1,"m^2"),"movement_limit":q(30.,"mm")}}
        }});
        inputs
            .add_library("sample", SOURCE, valid.to_string().as_bytes())
            .unwrap();
        let list = catalogue();
        let mut base = Editor::new(&list, held::document(), ())
            .unwrap()
            .with_sources(inputs);
        for actor in AUTHORS {
            let mut editor = base.clone();
            let material = select("material", "elastic");
            let apply_section = select("section", "section");
            reject(&mut editor, actor, &apply_section);
            reject(&mut editor, actor, &json!([material, apply_section]));
            reject(&mut editor, actor, &select("fitting", "bend"));
            apply(&mut editor, actor, &material);
            assert_eq!(
                editor
                    .model()
                    .get("material")
                    .unwrap()
                    .quantity("expansion_coefficient")
                    .unwrap()
                    .value,
                1e-5
            );
        }
        reject(&mut base, Author::Person, &select("node", "branch"));
    }

    #[test]
    fn a_library_cannot_mix_modifiers_with_a_stale_source_or_give_a_body_weight_to_a_bend() {
        let q = |value, unit: &str| json!({"value":value,"unit":unit});
        let mut sources = Sources::default();
        let record = |kind: &str, values: Value| json!({"version":"v1","records":{"item":{"kind":kind,"values":values}}});
        for (kind, values) in [
            (
                "bend",
                json!({"flexibility_in_plane":q(2.4,"1"),"modifier_source":"Partial"}),
            ),
            (
                "bend",
                json!({"flexibility_out_of_plane":q(2.4,"1"),"modifier_source":"Partial"}),
            ),
            (
                "bend",
                json!({"flexibility_in_plane":q(1.25,"1"),"flexibility_out_of_plane":q(1.4,"1")}),
            ),
            ("branch", json!({"flexibility_factor":q(2.,"1")})),
            ("valve", json!({"linear_stiffness":q(20.,"N/m")})),
            ("flange", json!({"rotational_stiffness":q(30.,"N*m/rad")})),
            ("valve", json!({"stiffness_scale":q(2.,"1")})),
            ("valve", json!({"component_weight":q(-1.,"kg")})),
        ] {
            let spec = record(kind, values);
            assert!(
                sources
                    .add_library("trial", SOURCE, spec.to_string().as_bytes())
                    .is_err(),
                "{spec}"
            );
        }
        for kind in ["bend", "branch", "tee", "expansion_joint"] {
            let spec = record(kind, json!({"component_weight":q(50.,"N")}));
            assert!(
                sources
                    .add_library("trial", SOURCE, spec.to_string().as_bytes())
                    .is_err(),
                "{spec}"
            );
        }
    }

    #[test]
    fn rigid_weight_keeps_the_selected_mass_or_force_unit_and_scaling_source() {
        let list = catalogue();
        let mut sources = Sources::default();
        let data = json!({"version":"trial-2","records":{
            "mass":{"kind":"valve","values":{"component_weight":{"value":65.,"unit":"kg"},
                "stiffness_scale":{"value":1.5,"unit":"1"},"modifier_source":"Scale reference"}},
            "force":{"kind":"valve","values":{"component_weight":{"value":640.,"unit":"N"}}}
        }});
        sources
            .add_library("sample", SOURCE, data.to_string().as_bytes())
            .unwrap();
        let base = Editor::new(&list, held::document(), ())
            .unwrap()
            .with_sources(sources);
        for actor in AUTHORS {
            let mut editor = base.clone();
            apply(&mut editor, actor, &valve());
            for (id, value, unit) in [("mass", 65., "kg"), ("force", 640., "N")] {
                let change = apply(&mut editor, actor, &select("valve", id));
                let valve = editor.model().get("valve").unwrap();
                let weight = valve.quantity("component_weight").unwrap();
                assert_eq!((weight.value, weight.unit.as_str()), (value, unit));
                assert_eq!(valve.quantity("stiffness_scale").unwrap().value, 1.5);
                assert_eq!(valve.text("modifier_source"), Some("Scale reference"));
                assert_eq!(change[0].entries["component_weight"].source.author, actor);
                assert_eq!(
                    change[0].entries["component_weight"].source.pending,
                    actor == Author::Assistant
                );
            }
        }
    }
}
