"""Origins for the complete set of non-package dispositions, keyed by disposition()."""
from .evidence import original, PP, REF, RF, DEMO, FORMATION

OUTSIDE = {}
PRE = "fixtures/product_preview/"
B7B = PP + "src/b7b_admission_tests.rs"


def family(reason, *evidence):
    OUTSIDE[reason] = original(reason, evidence)


def tests(file, lo, hi):
    return (PP + "tests/" + file + ".rs", lo, hi)


def src(file, lo, hi):
    return (PP + "src/" + file + ".rs", lo, hi)


family("Combination certificate checks under CON-03",
       tests("combination_certificate", 22, 22), tests("combination_certificate", 50, 50))
family("Operand standing control outside the carried OP1B differences",
       tests("op1a_operand_standing", 83, 90))
family("Report export witness built from the silent_zero fixture with its own two cases",
       tests("exact_route_limitations", 16, 18), tests("exact_route_limitations", 753, 757), DEMO)
family("Retained source recovery controls outside the carried references",
       tests("pressure_source_join", 6, 12),
       (PRE + "pressure_source/load_reference_source/n05.request.json", 26, 26),
       (PRE + "pressure_source/physics_source/mixed.request.json", 23, 23),
       tests("exact_route_limitations", 16, 18), src("f1b_tests", 1, 4))
family("Connected straight-pipe preview or load-state fixture",
       (PP + "tests/fixtures/exact_pressure_connected_request.json", 34, 34),
       (PRE + "pressure/load_reference/pressure.request.json", 34, 34))
family("Product preview loop fixture outside the reference reversal test",
       (PRE + "invented_demo_model.json", 10, 13), (PRE + "invented_preview_model.json", 10, 13),
       ("core/model_operations/operation_applier/tests/model_checks.rs", 50, 55), src("lib", 16269, 16274))
family("W7 end-action control separate from the W9 L frame",
       tests("global_end_actions_runtime", 14, 14), tests("global_end_actions_runtime", 34, 34))
family("Standalone model-check diagnostics corpus",
       tests("model_checks_runtime", 1, 8), tests("model_checks_runtime", 40, 49),
       tests("model_checks_runtime", 189, 192), tests("model_checks_runtime", 218, 228))
family("Pressure-free Timoshenko references excluded by CON-02",
       (REF + "pf_timoshenko/README.md", 13, 16), tests("model_checks_runtime", 220, 225))
family("Deliberately unreadable model-check input", tests("model_checks_runtime", 194, 196))
family("Arc recovery guard control without a T4-O13 exact_rows comparison",
       src("s11g_tests/arc_recovery", 12, 14), src("s11g_tests", 8, 13))
family("Fixed-load or admission controls on preview fixtures without the W16B reference factors",
       tests("silent_zero_guard_runtime", 16, 17), (PRE + "pressure/load_reference/connected.request.json", 34, 34), DEMO)
family("Inline support-law gate probes without a carried reference",
       src("support_law_review_tests", 1, 5), src("support_law_review_tests", 38, 58),
       src("support_law_review_tests", 449, 449), src("support_law_gate_tests", 17, 17),
       tests("support_law_gate", 148, 150))
family("F1B solver selection controls", src("f1b_tests", 1, 4))
family("Reader-only unavailable-notice controls on preview and milestone copies",
       src("retained_notice_reader_tests", 1, 10), src("retained_notice_reader_tests", 16, 19),
       src("retained_notice_reader_tests", 88, 101), (PP + "tests/fixtures/preview_physics_invented_model.json", 10, 13),
       (FORMATION, 6, 10), RF)
family("Held-status controls for the retired support rule",
       (REF + "op_mf_held_status/README.md", 8, 11), src("corrected_displacement_tests", 555, 559),
       src("corrected_displacement_tests", 577, 577), src("support_law_gate_tests", 487, 490))
family("Temperature-dependent modulus control from the DEC092 preview fixture",
       (PRE + "invented_dec092_temperature_g_request.json", 35, 37), src("f1b_tests", 1, 4))
family("Contract parser controls built by b7b_admission_tests",
       (B7B, 1, 24), (B7B, 42, 51), (B7B, 68, 79), (B7B, 83, 98), (B7B, 282, 294))
family("Component-body reader model outside the W15 benchmarks", ("tests/test_w15_component_body_readers.py", 21, 21))
family("RT-L2 straight-pipe switch control", tests("pressure_elongation_switch", 72, 83))
family("Independent runtime or section controls outside the committed I8 inputs",
       tests("pressure_runtime", 75, 75), tests("pressure_runtime", 84, 84),
       tests("pressure_section_geometry", 98, 103))
family("Inverse norm witnesses excluded by CON-03",
       (REF + "inverse_norm_witness/README.md", 3, 5), tests("support_law_gate", 59, 60))
family("Inline offset checks separate from the models built by common/w15c_bench.rs",
       tests("w15c_eccentric_reducer", 1, 10))
family("Generated identifier reader controls from result_export",
       ("core/reporting/result_export/tests/fixtures/generated_identities.json", 36, 36),
       tests("w16_exact_equivalent_static", 45, 45))
family("Kinked REF-B1-TANGENCY warning control without a U4A comparison",
       tests("preview_physics_runtime", 75, 81), tests("preview_physics_runtime", 1052, 1056))
