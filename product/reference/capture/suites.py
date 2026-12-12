"""Recreate the two builds from the pinned Git objects, outside the repository."""
from concurrent.futures import ThreadPoolExecutor
import os
from pathlib import Path
import subprocess

from .. import raw
from . import instrument
from .python_suites import run_python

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
s11g_tests::arc_recovery:: skew::tests:: source_recovery::j7_rf_census:: spring_preload::tests::
support_law_gate_tests:: support_law_review_tests:: tie_rod_tests:: timoshenko_product_tests::
u4a_tests:: u4b_tests:: w16_nonlinear_motion_tests::
""".split()
TARGETS = {
    "core/product_physics": """
combination_certificate connector_pp_paths connector_readers connector_system_references
directed_hanger exact_load_state_generated_references
friction_one_way_normal_source friction_reversal_stop_release_runtime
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
        # produced_lists() is a OnceLock. Its first caller owns 17 shared
        # solves, so preserve the test name by fixing the actual call order.
        run("test", *common, "--test", "exact_route_limitations", "--", "--test-threads=1")
    if crate in TARGETS:
        targets = [arg for suite in TARGETS[crate] for arg in ("--test", suite)]
    else:
        targets = ["--tests"]
    run("test", *common, *targets)


def capture(checkout, logs):
    with ThreadPoolExecutor(1) as pool:
        python = pool.submit(run_python, checkout, logs / "python")
        for crate in CRATES:
            run_rust(checkout, logs / crate, crate)
        python.result()
