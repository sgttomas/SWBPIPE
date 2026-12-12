"""Source evidence for carried requests and unassigned test controls, from a47e75ffc9 only.

Line pairs are inclusive. Consumers retain the actual call and case identities.
No source inputs, record bytes or original metadata are replaced.
"""

PIN = "a47e75ffc95ea9b33458f3a2d47c8d9e4ffa95e1"
PROJECT = "SWBPIPE project (OpenPipeStress)"
MIT = "Project-original invented test data under MIT, LICENSE at a47e75ffc9 (copyright 2026 Chirality AI Ltd.)"
NOTICE = ("LICENSE", 1, 21)
PP = "core/product_physics/"
HT = "core/analysis/hanger_sizing/"
REF = "validation/references/"
BENCH = "validation/benchmarks/"
RS = ("fixtures/reference_system/SPECIFICATION.md", 17, 22)
RSG = ("fixtures/reference_system/generate_reference_system.py", 80, 91)
KD = (REF + "kd5_nonlinear/reference.py", 1, 7)
ARC = (REF + "t4_i7/_run_records/u2_generate.py", 757, 757)
DEMO = (REF + "t4_i12/generators/u3_reference.py", 1094, 1094)
RF = (REF + "t3_r1/REFERENCES/references.py", 3, 10)
W16 = (REF + "w16_nonlinear_motion/README.md", 11, 15)
JOINT = (REF + "t4_u5b/README.md", 100, 107)
EVIDENCE = {}


def original(name, evidence, *, license=MIT, contributor=PROJECT, limitation=""):
    return {
        "source_name": name,
        "source_location": evidence[0][0],
        "source_license": license,
        "contributor": contributor,
        "contributor_certification": (
            "Generated from the cited project-original invented inputs and project test code. "
            "No data from protected standards, commercial examples or private projects was added in the capture."
        ),
        "redistribution_status": "public_permissive",
        "review_status": "pending",
        "evidence": [*evidence, NOTICE],
        "limitations": limitation or "Applies to these test inputs and their generated records only. Source and rights review remain pending.",
    }


def ref(key, name, start, end, *extra, file="README.md", **kwargs):
    EVIDENCE[key] = original(name, [(REF + key + "/" + file, start, end), *extra], **kwargs)


def bench(key, name, *evidence, **kwargs):
    folder = BENCH + key + "/"
    EVIDENCE[key] = original(name, [*evidence, (folder + "Cargo.toml", 1, 6)], **kwargs)


ref("demo_friction_reversal_preload", "Invented demo model, friction reversal under hanger preload", 189, 189,
    (REF + "demo_friction_reversal_preload/README.md", 37, 41))
ref("exact_load_state_equivalent_static", "Invented equivalent-static load and reference-state controls", 16, 20)
ref("exact_load_state_generated_interactions", "Invented generated load interactions", 18, 22)
EVIDENCE["fixtures/reference_system"] = original("Invented reference-system model and authoring data", [RS, RSG])
ref("friction_one_way_normal", "Invented friction and one-way normal support frame", 20, 24,
    ("tests/test_friction_one_way_normal_reader.py", 105, 108), license="project invented. " + MIT)
ref("hanger_sizing", "Invented hanger sizing, support laws, derived frames and applied-model tests", 31, 34,
    (REF + "hanger_sizing/generate_ex_sizing.py", 10, 13), (REF + "hanger_sizing/generate_preload.py", 13, 15),
    (REF + "hanger_sizing/generate_preload_directed.py", 18, 20),
    (HT + "Cargo.toml", 1, 6), (HT + "tests/publication.rs", 1, 5),
    limitation="The six applied_agreement raw inputs also require the two pinned four-span fixture triples.")
ref("hydrostatic_test", "Invented test pressure, contents and support cases", 16, 20,
    ("tests/test_hydrostatic_test_readers.py", 59, 62), license="project invented. " + MIT)
EVIDENCE["kd5_nonlinear"] = original("Invented K-D5 nonlinear active-set requests", [KD])
ref("kd5_nonlinear_preload", "K-D5 invented one-way frame and its spring preload twins", 3, 9, KD,
    (REF + "kd5_nonlinear_preload/reference_preload.py", 8, 12))
bench("numerical_integrity", "Original synthetic SI numerical integrity fixtures",
      (BENCH + "numerical_integrity/README.md", 3, 3), (BENCH + "numerical_integrity/src/main.rs", 12, 14))
ref("op1b_difference_basis", "Invented operating and sustained state subtraction controls", 10, 12, W16,
    (REF + "rt_g5_s2_conditions/README.md", 20, 23))
bench("physics_audit_regression", "Original analytical regression models and authored unit operation tests",
      (BENCH + "physics_audit_regression/src/lib.rs", 45, 46),
      (BENCH + "physics_audit_regression/tests/authored_units_product.rs", 1, 2),
      (BENCH + "physics_audit_regression/tests/authored_units_product.rs", 9, 23),
      limitation="The test writes user_entered_local_preview into its own analytical model. That tag grants no publication clearance.")
ref("reference_system", "Invented reference-system model variants", 18, 20, RS, RSG)
ref("reference_system_arrangement", "Invented reference-system arrangement and hydrotest controls", 28, 31, RS, RSG)
ref("reference_system_full", "Invented full reference-system case controls", 18, 21, RS, RSG,
    ("tests/test_reference_system_full.py", 67, 67))
ref("rt_a3_constant_effort", "Invented constant-effort supports and combinations", 27, 30,
    (REF + "rt_a3_constant_effort/generators/rt_a3_constant_effort_reference.py", 1061, 1074))
ref("rt_a3_nonlinear", "Invented nonlinear support reference frames", 57, 60,
    ("tests/test_rt_a3_nonlinear_reader.py", 157, 160), license="project invented. " + MIT)
ref("rt_a3_reducer", "Invented collinear concentric reducer models and joint controls", 15, 18, DEMO)
ref("rt_a3_reducer_2b", "Invented reference-system neighbourhood, eccentric reducers and controls", 63, 67, RS,
    (PP + "tests/rt_a3_reducer_2b_pf_controls.rs", 16, 21),
    (PP + "tests/rt_a3_reducer_2b_references.rs", 43, 43),
    (PP + "tests/common/pressure_elongation.rs", 213, 229))
ref("rt_a3_s6", "Invented guide and connector cases and load-state twins of the W16 models", 3, 8,
    (REF + "rt_a3_s6/README.md", 16, 22), W16)
ref("rt_a3_tee", "Invented tee and pressure-junction models", 12, 15,
    (PP + "tests/common/pressure_elongation.rs", 213, 229))
ref("rt_a4_combinations", "Invented combination kernel and cantilever controls", 12, 15,
    (PP + "tests/rt_a4_combinations.rs", 36, 36),
    (REF + "rt_a4_combinations/v5/generators/rt_a4_v5_reference.py", 8, 10))
ref("rt_g5_s2_conditions", "Invented condition and temperature controls", 20, 24)
ref("seismic_component_weight", "Invented component-weight and seismic controls", 49, 52)
ref("shared_dof_supports", "Invented nonlinear support cases on a shared degree of freedom", 12, 15)
ref("skew_restraints", "Invented skewed restraints and model-check controls", 13, 16,
    (PP + "tests/model_checks_runtime.rs", 218, 220), (PP + "tests/model_checks_runtime.rs", 235, 252))
bench("stress", "OpenPipeStress original stress recovery benchmark",
      (BENCH + "stress/src/lib.rs", 116, 125), (BENCH + "stress/src/lib.rs", 1, 6),
      (BENCH + "stress/src/lib.rs", 1813, 1814), (BENCH + "stress/src/lib.rs", 2195, 2205),
      contributor="OpenPipeStress agentic development workflow",
      license="project-original-public-content. " + MIT,
      limitation="The benchmark's own fixture disposition is historical only. This capture remains pending review.")
EVIDENCE["t3_r1"] = original("T3 R1 synthetic frames, test variants, J7 census inputs and outcomes",
    [RF, ("tools/fixtures/j7_rf_census_inputs.py", 2, 15), (PP + "src/source_recovery/j7_rf_census.rs", 1, 14)])
EVIDENCE["t4_i12"] = original("Invented demo, re-authored connector and test-built two-node controls",
    [DEMO, (REF + "t4_i12/generators/u3_round02.py", 259, 259), (PP + "tests/connector_pp_paths.rs", 135, 135)])
EVIDENCE["t4_i7"] = original("Invented T4 pressure bend inputs and flexibility controls", [ARC,
    (REF + "t4_i7/_run_records/u2_generate.py", 780, 780)])
ref("t4_i8", "Invented rebuilt straight pressure and section controls", 524, 524,
    (REF + "t4_i8/_run_records/derive_rebuilt_references.py", 1375, 1376), file="_run_records/derive_rebuilt_references.py")
EVIDENCE["t4_o13"] = original("Invented arc recovery controls derived in the S11g tests",
    [(PP + "src/s11g_tests/arc_recovery.rs", 12, 14), (PP + "src/s11g_tests/arc_recovery.rs", 313, 313), RF])
ref("t4_u4a", "Invented arc frames and sign controls", 6, 15)
ref("t4_u4b", "Invented arc stress models and directional intensification controls", 115, 118, ARC,
    (PP + "src/u4b_tests.rs", 17, 17), (PP + "src/u4b_tests.rs", 1242, 1249))
ref("t4_u5a", "Invented untied-joint pressure controls", 43, 45,
    ("core/runner/headless/tests/untied_joint_pressure_references.rs", 49, 52), license="project invented. " + MIT)
EVIDENCE["t4_u5b"] = original("Invented joint, tie rods and load controls", [JOINT,
    (REF + "t4_u5a/README.md", 43, 45), ("core/runner/headless/tests/tied_joint_references.rs", 45, 48)],
    license="project invented. " + MIT)
ref("t4_u6", "Invented section basis controls", 58, 60)
ref("t4_u8", "Invented Timoshenko member controls and T4-I8 twins", 1320, 1323,
    (REF + "t4_i8/_run_records/derive_rebuilt_references.py", 524, 524), file="generators/u8_reference.py")
ref("w15_component_weight", "Invented component weight and eccentricity controls", 10, 13)
ref("w15_rigid_scaling", "Invented component stiffness scaling controls", 12, 15)
ref("w15c_eccentric_reducer", "Invented eccentric reducer offsets and controls", 8, 11)
ref("w16_exact_combinations", "Invented combination models with bend and connector controls", 13, 16, ARC, DEMO, JOINT,
    (PP + "tests/w16_exact_combinations.rs", 40, 44),
    ("fixtures/product_preview/pressure/load_reference/connected.request.json", 34, 34))
ref("w16_exact_equivalent_static", "Invented equivalent-static controls and pressure arc variants", 12, 15, ARC)
ref("w16_imposed_motion", "Invented anchor movement frame", 11, 14)
EVIDENCE["w16_nonlinear_motion"] = original("Invented nonlinear motion cases", [W16,
    (REF + "w16_nonlinear_motion/generators/w16_nl_reference.py", 8, 10)])
ref("w16_timoshenko_partial_wind", "Invented partial-span wind controls and pressure arc variants", 13, 16, ARC)
ref("w9_benchmarks", "Invented frame solver benchmarks and end actions", 11, 14)

RAW_EVIDENCE = {
    "31ea759a0d667efbd9811a48a8ca27079770d567f0b1582136dc8fe521d09b32":
        original("Undeclared node member added to the invented demo", [
            ("core/model_operations/operation_applier/tests/model_checks.rs", 1, 10),
            ("core/model_operations/operation_applier/tests/model_checks.rs", 50, 55),
        ]),
    "0060ab865754bdacc055feb9755567dd67126fd4844dda0715e7749c148e4bb6":
        original("Undeclared node member added to the test-built cantilever", [
            (PP + "tests/model_checks_runtime.rs", 1, 8),
            (PP + "tests/model_checks_runtime.rs", 40, 69),
            (PP + "tests/model_checks_runtime.rs", 189, 192),
        ]),
}
FOUR_SPAN = original("Invented four-span application and verification fixtures, two triples and six raw inputs", [
    (HT + "tests/publication.rs", 56, 67), (HT + "tests/publication.rs", 204, 225),
    (HT + "tests/publication.rs", 251, 258), (HT + "Cargo.toml", 1, 6),
    ("apps/desktop/src/features/hanger-sizing/runApplication.fixture.test.ts", 1, 11),
    (HT + "tests/applied_agreement.rs", 45, 55), (HT + "tests/applied_agreement.rs", 117, 146),
    (HT + "tests/applied_agreement.rs", 155, 155), (HT + "tests/applied_agreement.rs", 178, 196),
], limitation="The test builds the library and its metadata, including the unknown source license and historical review fields. Those fields stay unchanged. Only the six inputs reconstructed from the pinned fixture triples are covered.")

FORMATION = PP + "tests/formation_check_runtime.rs"
EVIDENCE["t4_i6"] = original("Invented K-D5 large-coordinate elbow tests of T4-I6 references", [
    (FORMATION, 6, 13), (FORMATION, 191, 206), (FORMATION, 249, 252),
    (FORMATION, 310, 313), (FORMATION, 398, 404), (FORMATION, 460, 482),
])
EVIDENCE["t3_r1"]["evidence"].extend([
    (PP + "src/s11f_tests.rs", 1, 7), (PP + "src/s11g_tests.rs", 8, 13),
    (PP + "src/s11f_tests.rs", 371, 375), (PP + "src/s11g_tests.rs", 519, 523),
    (PP + "src/s11g_tests.rs", 1648, 1655), (PP + "src/s11g_tests/arc_recovery.rs", 12, 14),
    (PP + "src/s11g_tests/arc_recovery.rs", 381, 383), (PP + "src/s11g_tests/arc_recovery.rs", 435, 438),
    (FORMATION, 6, 13), (PP + "src/corrected_displacement_tests.rs", 172, 172),
    (PP + "src/lib.rs", 16259, 16268),
])
EVIDENCE["t4_u5a"]["evidence"].append((PP + "tests/combined_connector_export.rs", 22, 24))
EVIDENCE["t4_i7"]["evidence"].extend([
    (PP + "tests/exact_route_limitations.rs", 3, 5), (PP + "tests/exact_route_limitations.rs", 250, 258),
])
EVIDENCE["t4_u4a"]["evidence"].extend([
    (PP + "tests/preview_physics_runtime.rs", 75, 81), (PP + "tests/preview_physics_runtime.rs", 993, 1001),
])
