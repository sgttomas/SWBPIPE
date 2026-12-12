"""Recreate the two builds from the pinned Git objects, outside the repository."""
from concurrent.futures import ThreadPoolExecutor
import json
import os
import re
from pathlib import Path
import subprocess

from .. import raw
from . import instrument
from .python_suites import PYTHON_SUITES, run_python

REVISION = "a47e75ffc95ea9b33458f3a2d47c8d9e4ffa95e1"
ROOT = Path(__file__).resolve().parents[3]
# No exchange fixtures or evaluation trees are inputs to this capture.
SOURCES = (
    "core", "validation/benchmarks", "validation/references", "validation/hand_calcs",
    "fixtures", ":!fixtures/caepipe_*", "schemas", "tests", "tools", "requirements-dev.txt",
    "apps/desktop/src-tauri/src", "apps/desktop/src-tauri/resources",
)
CRATES = (
    "core/product_physics", "core/analysis/hanger_sizing", "core/runner/headless",
    "core/model_operations/operation_applier", "validation/benchmarks/physics_audit_regression",
    "validation/benchmarks/stress", "validation/benchmarks/numerical_integrity",
)


def export(checkout: Path):
    if checkout.resolve().is_relative_to(ROOT):
        raise ValueError("use a fresh directory outside the repository")
    checkout.mkdir()
    with subprocess.Popen(["git", "archive", REVISION, *SOURCES], cwd=ROOT,
                          stdout=subprocess.PIPE) as archive:
        subprocess.run(["tar", "-xf", "-", "-C", checkout], stdin=archive.stdout, check=True)
        if archive.wait():
            raise ValueError(f"cannot export {REVISION}")


def instrumented(checkout: Path):
    export(checkout)
    instrument.install(checkout)
    raw.install(checkout)
    subprocess.run(["cargo", "build", "--release", "--locked", "--bins",
                    "--manifest-path", "core/runner/headless/Cargo.toml"], cwd=checkout, check=True)


# Discovery at the pin: public solve consumers of carried references and
# their variants, including tests in another package. The fixture-only
# tests:: module in lib.rs uses the unrelated preview/demo models.
LIB = """
b7b_admission_tests:: corrected_displacement_tests:: f1b_tests::f1b_no_automatic_dense_fallback
hydrostatic_certificate_tests:: kd5_nonlinear_tests:: kd5_pressure_closure_tests:: rt_a3_s6_tests::
d5_mass_product_tests::a_generated_self_weight_formed_wrong_is_still_flagged_in_every_unit
f1a_tests::f1a_kd5_demoted_ f1a_tests::f1a_non_demoted_ f1a_tests::f1a_case_demoted_
l5_tests::append_combination_results_guard_keeps_combination_bytes
retained_notice_reader_tests::u3_r2_base_readers_accept_the_unavailable_notice
s11f_tests::f1_f11_f12_
s11g_tests::t1_udl_ s11g_tests::t2_udl_ s11g_tests::t3_udl_ s11g_tests::t4_nodal_cancellation_
s11g_tests::t11_inplane_ s11g_tests::t12_accurate_small_moment_ s11g_tests::t16_formation_rows_
s11g_tests::arc_recovery:: skew::tests:: source_recovery::j7_rf_census:: spring_preload::tests::
support_law_gate_tests:: support_law_review_tests:: tie_rod_tests:: timoshenko_product_tests::
u4a_tests:: u4b_tests:: w16_nonlinear_motion_tests::
""".split()
TARGETS = {
    "core/product_physics": """
combination_certificate combined_connector_export connector_pp_paths connector_readers connector_system_references
directed_hanger exact_load_state_generated_references
formation_check_runtime friction_one_way_normal_source friction_reversal_stop_release_runtime
global_end_actions_runtime hydrostatic_test_case model_checks_runtime
model_document_0_9_0_s2 op1a_operand_standing op1b_difference_basis pressure_arc_readers
pressure_elongation_on_path pressure_elongation_switch pressure_grouping_limits
pressure_runtime pressure_section_geometry pressure_source_join
reference_system_generated_weight_standing report_standing_witnesses
rt_a3_constant_effort_references rt_a3_nonlinear_k1_twins rt_a3_nonlinear_references
rt_a3_reducer_2b_pf_controls rt_a3_reducer_2b_reference_system rt_a3_reducer_2b_references
rt_a3_reducer_references rt_a3_s6_reference_system rt_a3_tee_references rt_a4_combinations
seismic_component_weight shared_dof_supports_references silent_zero_guard_runtime
skew_restraints_references spring_preload_law spring_preload_paths spring_preload_readers
spring_preload_references support_law_gate t4_u2_pressure_references t4_u6_section_bases
t4_u8_timoshenko_references w15_component_weight_benchmarks w15_rigid_scaling_benchmarks
w15c_eccentric_reducer w15c_eccentric_reducer_benchmarks w15c_offset_convention w16_exact_combinations
w16_exact_equivalent_static w16_imposed_motion w16_timoshenko_partial_wind
w9_solver_benchmarks
""".split(),
    "core/runner/headless": [
        "objective_connector", "pressure_export", "tied_joint_references",
        "untied_joint_pressure_references", "size_hangers_cli",
    ],
    "core/model_operations/operation_applier": [
        "agent_catalog_reach", "agent_w9a_journey", "hydrostatic_four_span_journey",
        "l_line_authoring", "model_checks",
    ],
}


FILTERED = {"preview_physics_runtime": "b1_arc_signed_rows_frames_and_arc_maximum"}
SERIAL = ("exact_route_limitations",)


# Read the historical sources independently of TARGETS. A path can be
# mentioned by a test that reads a reference but never solves its model.
# These consumers were checked at the pinned revision.
_NO_REQUEST = {
    "exact_admission_seam": "S6 is cited in a comment; the solve uses X0 and Y0",
    "t4_u1_reference": "direct curved-element tests below the request entry",
    "joint_pressure_tests": "copies one calibration into an unrelated dormant-joint control",
    "source_recovery": "I7 and I12 are used below the public entry in source-family tests",
    "o4_reference_tests": "J7 is an input to receipt checks; the census solver tests are ignored",
    "document_validation_apply": "checks rejected identifier edits without a solve",
    "nonlinear_support_restraints": "checks authoring RS supports without a solve",
    "variable_spring_hanger_restraints": "the RS record is authored only; solves use PREVIEW_MODEL",
    "exact_source_binding": "checks existing hydrostatic output without solving",
    "handoff_package": "solves retired handoff models, not the milestone input",
    "numerical_health": "operation diagnostic checks on the unchanged P1 milestone copy",
    "pressure_free_byte_identity": "byte comparison of the unchanged P1 milestone copy",
    "g10_desktop_milestone_model": "display and byte comparison of the same P1 copy",
    "release_timing": "timing driver smoke test on the unchanged P1 milestone copy",
    "benchmark_binding": "runner benchmark dispatch, no test solve of a reference request",
    "test_shared_dof_lone_regression": "one-off comparison requiring separate base and head runners",
    "test_byte_compare_tool": "uses a stub runner in a synthetic repository",
    "reference_system_full_measure": "helper exercised by test_reference_system_full",
}


def check_consumers(checkout: Path, carried):
    """Identify source consumers by package, frozen input or source hash.

    Return the exclusions for inspection. A new candidate needs either a
    suite that actually runs it or an explanation of its other use.
    """
    needles = set(carried) | {
        "fixtures/hydrostatic_test/", "fixtures/results/hanger_sizing_input_ex_",
        "common/spring_preload_model.rs", "common/t4_u5b.rs", "common/w15c_bench.rs",
        "common/condition_twin.rs", "rf_cancel_cases.json", "rb_controls.json", "j7_rf_census_inputs.json",
        "rf_skew_t_cant_off_122_r1e-04.request.json", "rf_skew_t_cant_off_122_r1e-04.desktop_model.json",
        "7b176dbbf2296be02d8bca19c698ee56d0d5753751150a9175e0d3ad4cf89cc9",
        "t3_models[15]",  # formation_check_runtime embeds the I6 reference values
    }
    excluded = {}
    missing = []
    for pattern in ("core/**/*.rs", "validation/benchmarks/**/*.rs",
                    "apps/desktop/src-tauri/src/**/*.rs", "tests/**/*.py"):
        for path in checkout.glob(pattern):
            rel = path.relative_to(checkout)
            if "target" in rel.parts or any("caepipe" in part for part in rel.parts):
                continue
            text = re.sub(r"""['"]\s*/\s*['"]""", "/", path.read_text())
            if not any(token in text for token in needles):
                continue
            stem = path.stem
            if path.suffix == ".py":
                if str(rel) in PYTHON_SUITES:
                    continue
                if stem not in _NO_REQUEST and not re.search(r"""['"](?:solve|size-hangers)['"]|\.solve\(""", text):
                    excluded[str(rel)] = "Python data, verifier or generator with no runner solve"
                    continue
            elif "tests" in rel.parts and rel.parts[0] == "core":
                before, target = str(rel).split("/tests/", 1)
                stem = target.split("/")[0].removesuffix(".rs")
                if stem == "common":
                    excluded[str(rel)] = "test helper checked through its importing suites"
                    continue
                if before in CRATES:
                    if before not in TARGETS or stem in TARGETS[before]:
                        continue
                    if before == "core/product_physics":
                        if stem in SERIAL:
                            continue
                        if stem in FILTERED and f"fn {FILTERED[stem]}(" in text:
                            continue
                elif "run_linear_static_preview" not in text:
                    excluded[str(rel)] = "kernel, reader or other test without a request entry"
                    continue
            elif str(rel).startswith("core/product_physics/src/"):
                module = {"arc_recovery": "s11g_tests::arc_recovery", "skew_tests": "skew::tests",
                          "spring_preload_tests": "spring_preload::tests", "lib": "l5_tests",
                          "j7_rf_census": "source_recovery::j7_rf_census"}.get(stem, stem)
                if any(selector.startswith(module + "::") for selector in LIB):
                    continue
                if "modal" in rel.parts:
                    excluded[str(rel)] = "references used for modal checks, no static solve of those models"
                    continue
                if "run_linear_static_preview" not in text:
                    excluded[str(rel)] = "no request entry"
                    continue
            elif str(rel).startswith("apps/desktop/src-tauri/src/") and stem in {
                "lib", "handoff_package", "rule_check_handle_tests", "exact_source_binding", "policy",
            }:
                excluded[str(rel)] = "desktop persistence or delivery checks without a reference solve"
                continue
            elif any(str(rel).startswith(crate + "/") for crate in CRATES if crate not in TARGETS):
                continue
            elif "run_linear_static_preview" not in text:
                excluded[str(rel)] = "no request entry"
                continue
            if stem in _NO_REQUEST:
                excluded[str(rel)] = _NO_REQUEST[stem]
            else:
                missing.append(str(rel))
    if missing:
        raise ValueError(f"Unexamined consumers of carried references: {sorted(missing)}")
    return excluded


def check_i6_values(checkout: Path):
    """Verify every embedded I6 displacement and rotation against its independent value."""
    references = checkout / "validation/references/t4_i6/u1_reference_cases.json"
    data = json.loads(references.read_bytes())
    source = (checkout / "core/product_physics/tests/formation_check_runtime.rs").read_text()
    expected = {
        "PP-UTM-5E5-PHI2": data["t3_models"][15],
        "PP-UTM-5E6-PHI5": data["t3_models"][16],
        "PP-UTM-5E6-PHI2": data["t3_models"][17],
        "PP-UTM-7.3E6-PHI10": data["t3_models"][18],
        "K1-IP-1E-8-X5E6": next(row for row in data["m31b_kill_and_mutant"]
                                 if row["model"] == "K1-IP-1E-8-X5e6"),
    }
    rows = re.findall(r'const \w+: PpRouteElbow = PpRouteElbow \{\s*id: "(.*?)",.*?u_int: \[(.*?)\],', source, re.S)
    if len(rows) != 5 or set(dict(rows)) != set(expected):
        raise ValueError("Missing or extra I6 elbow")
    for name, body in rows:
        actual = [(i, float(v).hex()) for i, v in re.findall(r"\((\d+), ([0-9e.+-]+)\)", body)]
        row = expected[name]
        frozen = row["u_int_new"] if "u_int_new" in row else row["u_int"]
        if len(actual) != 9 or dict(actual) != {i: float(v).hex() for i, v in frozen.items()}:
            raise ValueError(f"Changed I6 free displacement or rotation for {name}")


def run_rust(checkout: Path, logs: Path, crate: str):
    logs.mkdir(parents=True)
    target = checkout / "core/runner/headless/target"
    env = dict(os.environ, CARGO_TARGET_DIR=str(target), SWB_CAPTURE=str(logs))
    common = ["--release", "--locked", "--manifest-path", crate + "/Cargo.toml"]

    def run(*args):
        subprocess.run(["cargo", *args], cwd=checkout, env=env, check=True)

    if crate.endswith("/numerical_integrity"):
        run("run", *common)
        return
    if crate == "core/product_physics":
        run("test", *common, "--lib", "--", *LIB)
        for name, test in FILTERED.items():
            run("test", *common, "--test", name, "--", "--exact", test)
        # produced_lists() is a OnceLock. Its first caller owns 17 shared
        # solves, so preserve the test name by fixing the actual call order.
        for name in SERIAL:
            run("test", *common, "--test", name, "--", "--test-threads=1")
    if crate in TARGETS:
        targets = [arg for suite in TARGETS[crate] for arg in ("--test", suite)]
    else:
        targets = ["--tests"]
    run("test", *common, *targets)


def capture(checkout, logs):
    from .counts import carried_locations
    check_consumers(checkout, carried_locations())
    check_i6_values(checkout)
    with ThreadPoolExecutor(1) as pool:
        python = pool.submit(run_python, checkout, logs / "python")
        for crate in CRATES:
            run_rust(checkout, logs / crate, crate)
        python.result()
