"""Trace a47e75ffc9 solve calls to the models of carried packages.

A call supplies a candidate group. Only the sparse runner's result can
establish membership (DEL-02-01 REQ-003). In particular even a committed
declaration can be a refusal control.
"""
from __future__ import annotations

import json
import subprocess
from copy import deepcopy
from pathlib import Path

from ..archive import encode, identity
from ..raw.sources import frozen


def _documents(value):
    """A corpus can hold bare models or requests with separate materials."""
    if isinstance(value, list):
        for item in value:
            yield from _documents(item)
    elif isinstance(value, dict):
        model = value.get("model", value)
        if isinstance(model, dict) and {"project", "nodes", "load_cases"} <= model.keys():
            if model.get("pressure_contract") is not None:
                yield {"model": model, "materials": [] if model is value else value.get("materials", [])}
        else:
            for item in value.values():
                yield from _documents(item)


def _single_cases(request):
    """As rt_a3_s6_tests.rs::single_case, retain the case and its setting."""
    for case in request["model"]["load_cases"]:
        single = deepcopy(request)
        model = single["model"]
        model["load_cases"] = [case]
        settings = model.get("model_settings", {})
        if "pressure_elongation" in settings:
            named = settings["pressure_elongation"]["operating_load_cases"]
            named[:] = [name for name in named if name == case["id"]]
            if not named:
                del settings["pressure_elongation"]
                if not settings:
                    del model["model_settings"]
        yield single


# Compare complete inputs, including options, cases and request materials.
# For retired documents use the very same Rust helpers as the suites.
def _committed(checkout: Path):
    def requests(pattern):
        paths = sorted(checkout.glob(pattern))
        if not paths:
            raise FileNotFoundError(pattern)
        for path in paths:
            yield from _documents(json.loads(path.read_bytes()))

    # J7 inputs are committed in compact DAG form. Include the same inputs
    # when a pressure_source_join test or another consumer reuses them.
    for case in frozen(checkout)["j7_inputs"]["cases"]:
        yield dict(case["request"], reauthor=True)
    for pattern in (
        "fixtures/reference_system/reference_system.json",
        "fixtures/model_operations/pressure_v3_l_line_authoring.json",
        "fixtures/reports/invented/report_standing_witnesses/coupled_friction.request.json",
        "fixtures/results/hanger_sizing_input_ex_*.json",
        "fixtures/hydrostatic_test/four_span_*.json",
        "fixtures/results/rt_a3_s6_c1_correction_unavailable.json",
        "fixtures/results/pressure_v3_*_reader_corpus.json",
        "fixtures/results/combination_certificate_corpus.json",
        "fixtures/results/seismic_component_record_corpus.json",
        "core/runner/headless/tests/t4_u5b_requests/*.request.json",
        "core/product_physics/tests/fixtures/rt_a3_nonlinear/b1_loaded_inactive_reaction.json",
        "core/product_physics/tests/fixtures/u4b_l90_p_model.json",
    ):
        yield from requests(pattern)
    for request in requests("validation/references/rt_a3_s6/requests/*.json"):
        yield request
        yield from _single_cases(request)
    for pattern in (
        "t4_i7/u2_document_sketches.json",
        "t4_i8/rebuilt_reference_cases.json",
        "t4_i12/u3_reference_cases.json",
        "t4_u4a/requests.json",
        "t4_u5a/requests/*.json",
        "t4_u6/requests/*.json",
        "t4_u8/requests/*.json",
    ):
        for request in requests("validation/references/" + pattern):
            # The U2 and frozen-row tests name the pressurised cases of
            # pre-switch documents. An explicit switch change is a variant.
            name = pattern.split("/")[0] in {"t4_i7", "t4_i8", "t4_u4a", "t4_u6", "t4_u8"}
            yield dict(request, reauthor=True, name_elongation=name)


_committed_keys: set[str] = set()
_frames: dict[str, str] = {}


def _frame(model):
    # The M4 and B1 builders reproduce the fixture geometry and change
    # cases, actions or supports. Labels and source notes can differ.
    return identity({
        "nodes": [(n["id"], n["position"]) for n in model["nodes"]],
        "members": [(p["id"], p["from"], p["to"]) for p in model["pipe_segments"]],
    })


def index(checkout: Path) -> None:
    """Build the G1 lookup once from the pinned checkout before classifying."""
    serializer = checkout / "core/runner/headless/target/release/serialize-requests"
    lines = [encode(request) for request in _committed(checkout)]
    output = subprocess.run(
        [serializer], input=b"\n".join(lines) + b"\n", stdout=subprocess.PIPE, check=True
    ).stdout.splitlines()
    if len(output) != len(lines):
        raise ValueError("missing committed request serializations")
    _committed_keys.clear()
    _frames.clear()
    for line, result in zip(lines, output):
        typed = json.loads(result)
        if typed is None:
            raise ValueError(f"cannot index {json.loads(line)['model']['project']['id']}")
        _committed_keys.add(identity(typed))
        model = typed["model"]
        project = model["project"]["id"]
        if project in {"project:rt-a3-nonlinear", "project:hydrostatic-four-span"}:
            _frames[project] = _frame(model)


# Single-package integration tests and benchmark programs. The mixed suites
# below use the model builder as well as the test name.
_SUITES = {
    "friction_reversal_stop_release_runtime": "demo_friction_reversal_preload",
    "friction_one_way_normal_source": "friction_one_way_normal",
    "rt_a3_constant_effort_references": "rt_a3_constant_effort",
    "rt_a3_nonlinear_references": "rt_a3_nonlinear",
    "rt_a3_reducer_references": "rt_a3_reducer",
    "rt_a3_reducer_2b_references": "rt_a3_reducer_2b",
    "rt_a3_reducer_2b_pf_controls": "rt_a3_reducer_2b",
    "rt_a3_tee_references": "rt_a3_tee",
    "seismic_component_weight": "seismic_component_weight",
    "shared_dof_supports_references": "shared_dof_supports",
    "skew_restraints_references": "skew_restraints",
    "w15_component_weight_benchmarks": "w15_component_weight",
    "w15_rigid_scaling_benchmarks": "w15_rigid_scaling",
    "w15c_eccentric_reducer_benchmarks": "w15c_eccentric_reducer",
    "w15c_offset_convention": "w15c_eccentric_reducer",
    "w16_imposed_motion": "w16_imposed_motion",
    "w9_solver_benchmarks": "w9_benchmarks",
    "agent_w9a_journey": "w9_benchmarks",
    "open_pipe_stress_stress_benchmarks": "stress",
    "open_pipe_stress_physics_audit_regression": "physics_audit_regression",
    "authored_units_product": "physics_audit_regression",
    "piping_numerical_integrity_observer": "numerical_integrity",
    "test_friction_one_way_normal_reader": "friction_one_way_normal",
    "test_rt_a3_nonlinear_reader": "rt_a3_nonlinear",
    "test_rt_a4_exact_constant_effort_seam": "rt_a4_combinations",
    "test_rt_a4_pf_reader_tampers": "rt_a4_combinations",
}


B1_ARC = "b1_arc_signed_rows_frames_and_arc_maximum"


def _source(suite, test, model, committed):
    project = model["project"]["id"]
    # Both consumers rename the project after loading a carried input.
    # combined_connector_export.rs:42–65 adds a case to the J3-3 request.
    # exact_route_limitations.rs:255–271 extends both I7 L-line sketches.
    if suite == "combined_connector_export" and project == "project:invented-issue-441-combined-connector":
        return "t4_u5a", "G2"
    if suite == "exact_route_limitations" and project == "project:w11-arc-connector":
        return "t4_i7", "G2"
    # preview_physics_runtime.rs:993–1054 compares both B1 variants to
    # U4A, then checks a kinked control against a different oracle.
    if suite == "preview_physics_runtime" and test == B1_ARC and project == "project:t0r":
        modifiers = model["components"][0]["modifiers"]
        if ("sif_user_value" in modifiers
                and modifiers["flexibility_factor_user_value"]["value"] in (2, 4)):
            return "t4_u4a", "none"
    # W15C's raw offset controls are refused before typed capture on
    # both routes. Its solved benchmarks use common/w15c_bench.rs.
    if (suite == "w15c_eccentric_reducer"
            and test == "an_unknown_key_in_the_offset_is_refused_by_name_and_path"):
        return "w15c_eccentric_reducer", "G3"
    if suite == "exact_load_state_generated_references":
        if test.startswith("equivalent_static_"):
            return "exact_load_state_equivalent_static", "G3"
        return "exact_load_state_generated_interactions", "G3"

    # Both kd5_nonlinear/u1_spring_request and the preload package's
    # u1_spring_twin_request use u1s. Only the latter has a plain spring.
    # rt_a3_nonlinear_k1_twins.rs uses the latter even when control 5
    # subsequently deletes support:SH-C.
    if project.startswith("project:kd5-nl-"):
        twin = project == "project:kd5-nl-u1s" and (
            suite == "rt_a3_nonlinear_k1_twins" or any(s["family"] == "spring" for s in model["supports"])
        )
        if twin or project == "project:kd5-nl-u1p":
            return "kd5_nonlinear_preload", "G4"
        return "kd5_nonlinear", "G4"
    if suite == "op1b_difference_basis" and project in {
        "project:op1b", "project:w16nl-a1", "invented:rt-g5-s2",
    }:
        return "op1b_difference_basis", "G3"
    if project.startswith("project:w16nl-"):
        return "w16_nonlinear_motion", "none"
    if project.startswith("invented:rt-g5-s2"):
        return "rt_g5_s2_conditions", "G3"

    # derived_solves.rs uses the same Rust model_builder::request (and
    # project id) for its own spans and the R125 reference records.
    if project.startswith("project:hanger-sizing-exs-"):
        return "hanger_sizing", "G2"
    if project == "project:spring-preload":
        return "hanger_sizing", "G4"
    # The held-status preload reference has its own closed forms
    # (spring_preload_paths.rs). The force-scaling refusals in
    # directed_hanger.rs::tiny_model use a separate invented frame.
    if (suite, project) in {
        ("spring_preload_paths", "project:spring-preload-paths"),
        ("directed_hanger", "invented:skew-force-scaled"),
    }:
        return "hanger_sizing", "G3"
    if project == "project:hanger-sizing-test":
        if test == "derived_solves_reproduce_the_closed_form_references_r1_r2_r5":
            return "hanger_sizing", "G4"
        return "hanger_sizing", "G3"
    if project == "project:hydrostatic-four-span":
        return "hydrostatic_test", "G2"
    if project == "project:hydrostatic-test":
        # hydrostatic_test_case.rs::skeleton builds the same M4 from
        # references.json. Only its shorter frames lack committed models.
        four_span = _frame(model) == _frames.get("project:hydrostatic-four-span")
        return "hydrostatic_test", "G2" if four_span else "G3"
    # Rust and Python inclined_gap_document() reproduce the geometry
    # of the committed loaded B1 witness with a different load.
    if project == "project:rt-a3-nonlinear" and _frame(model) == _frames.get(project):
        return "rt_a3_nonlinear", "G2"
    # The same binary also exercises gates on the silent_zero connector
    # and the product preview connected fixture, neither an RT-A4 model.
    if suite == "rt_a4_combinations" and project.startswith("project:rt-a4"):
        return "rt_a4_combinations", "G3"

    if project == "project:RS":
        if suite == "test_reference_system_full":
            return "reference_system_full", "G2"
        if suite == "rt_a3_s6_reference_system":
            return "reference_system_arrangement", "G2"
        if committed and len(model["load_cases"]) == 5:
            return "fixtures/reference_system", "G1"
        return "reference_system", "G2"
    if project.startswith("project:invented-rt-a3-s6-"):
        return "rt_a3_s6", "G2"
    if project in {"invented:o13:p1", "invented:t3-s11g:invented:o13:r1:5",
                   "invented:t3-s11g:invented:o13:r1:8"}:
        # s11g_tests/arc_recovery.rs calls exact_rows only on these inputs.
        return "t4_o13", "none"
    # formation_check_runtime.rs embeds both R1 detection models and
    # the five T4-I6 displacement vectors checked in suites.py.
    if suite == "formation_check_runtime" and project.startswith("invented:k-d5:"):
        return "t4_i6", "none"
    if project.startswith("invented:t3-p1:RF-") and suite != "retained_notice_reader_tests":
        return "t3_r1", "none"
    # s11f/rf_cancel_cases.json and s11g/rb_controls.json both pin the
    # R1 references.json SHA. Their original models and edits are distinct
    # from the declared J7 requests. arc_recovery.rs:229,436 also reuses
    # rf_request under new project ids for the P1, P4 and P6 controls.
    if project.startswith(("invented:t3-s11f:RF-CANCEL-", "invented:t3-s11g:RF-LARGE-")):
        return "t3_r1", "G4"
    if suite == "s11g_tests" and project in {"invented:o13:p4", "invented:o13:p6"}:
        return "t3_r1", "G4"
    if project.startswith("invented:j7-census:"):
        return "t3_r1", "G2"
    if project == "project:skew":
        return "skew_restraints", "G3"
    if project.startswith("project:u4a-"):
        return "t4_u4a", "G2"
    if project.startswith("project:u4b-") or project == "invented:u4b:g-above-e":
        # pressure_elongation_switch.rs edits the directional document
        # of pressure_v3_arc_reader_corpus. The L90 model also has a file.
        variant = project in {"project:u4b-l90-p", "project:u4b-arc-directional"}
        return "t4_u4b", "G2" if variant else "G3"
    if project.startswith("project:invented-t4-u5a-"):
        return "t4_u5a", "G2"
    if project.startswith("project:invented-t4-u5b-"):
        # Includes both millimetre edits of AS-F (tie_rod_tests.rs:450).
        return "t4_u5b", "G2"
    if project.startswith("project:invented-t4-u6-"):
        return "t4_u6", "G2"
    if project.startswith("project:t4-u8-"):
        return "t4_u8", "G2"
    if project == "project:invented-loop-01-v3-connector":
        # two_node builds a new model. It borrows the connector calibration
        # and project id from the demo but replaces the entire frame.
        if suite == "connector_pp_paths" and len(model["nodes"]) == 3:
            return "t4_i12", "G3"
        return "t4_i12", "G2"
    if project.startswith("project:t4-i8-") or (
        project in {"project:pressure-oracle", "project:section-oracle"}
        and (committed or suite == "t4_u2_pressure_references")
    ):
        return "t4_i8", "G2"
    # The wind suites' arc_document edits the committed I7 L-line's
    # density, shear setting or cases. The remaining W16C/T models are
    # built from reference data. A retained-source companion or a reader
    # identity fixture in those binaries is not one of those models.
    if suite in {"w16_exact_equivalent_static", "w16_timoshenko_partial_wind"}:
        if project == "project:u2-l-anch-ptw-k2":
            return suite, "G2"
        if project in {"project:w16c", "project:w16t"}:
            return suite, "G3"
        return None
    if suite == "w16_exact_combinations" and project == "project:u2-l-anch-ptw-k2":
        return suite, "G2"
    if project.startswith(("project:u2-", "project:mech-curved-bend-exact-pressure-arc-", "project:t4-u2-")):
        return "t4_i7", "G2"

    if project == "project:w7-w9":
        return "w9_benchmarks", "G3"
    if project == "project:w16b":
        return "w16_exact_combinations", "G3"
    # w16_exact_combinations/README.md also names the connector (tested
    # with the reference factor sets) and load/reference-state cases.
    # Both edit committed requests. Skip the retained-source-only control.
    if suite == "w16_exact_combinations" and project in {
        "project:silent-zero", "project:load-reference-connected",
    }:
        return suite, "G2"
    if suite in _SUITES:
        return _SUITES[suite], "G3"
    return None


def _suite(event):
    if event["python"]:
        return Path(event["python"].split("::")[0]).stem
    if event["binary"] == "open_pipe_stress_product_physics":
        return event["test"].split("::")[0]
    return event["binary"]


def classify(event) -> dict[str, str]:
    request = event["request"]
    # Raw refusals also pass here. model_checks_runtime deliberately hands
    # the entry an object with no project, unrelated to any reference.
    model = request.get("model") if isinstance(request, dict) else None
    if not isinstance(model, dict) or not isinstance(model.get("project"), dict):
        return {}
    if not isinstance(model["project"].get("id"), str):
        return {}
    suite = _suite(event)
    declared = model.get("pressure_contract") is not None
    committed = declared and identity(request) in _committed_keys
    source = _source(suite, event["test"], model, committed)
    if source is None:
        return {}
    package, group = source
    if not declared:
        group = "none"
    elif committed:
        group = "G1"
    packages = {package: group}
    # Section 11's two-case MO-F is in the committed W16B reader corpus.
    # Keep both package links on the single complete input.
    if suite == "w16_exact_combinations" and package == "t4_u5b":
        packages[suite] = group
    if package == "t4_o13" and model["project"]["id"] == "invented:o13:p1":
        packages["t3_r1"] = group
    return packages


# Mixed suites also solve unrelated documents. State the builder and its
# consumers together so a new model or an unexpected consumer stops capture.
# A repeated project name alone does not establish where a model came from.
_OUTSIDE = (
    ("l5_tests corrected_displacement_tests kd5_nonlinear_tests rt_a3_nonlinear_k1_twins "
     "model_checks model_checks_runtime exact_route_limitations f1b_tests",
     "project:invented-demo-loop-01 project:invented-loop-01",
     "Product preview loop fixture outside the reference reversal test"),
    ("retained_notice_reader_tests", "project:invented-loop-01 invented:t3-p1:RF-SKEW-T-CANT-OFF-122-r1e-04",
     "Reader-only unavailable-notice controls on preview and milestone copies"),
    ("combination_certificate", "project:cert", "Combination certificate checks under CON-03"),
    ("op1a_operand_standing combination_certificate", "project:op1a",
     "Operand standing control outside the carried OP1B differences"),
    ("corrected_displacement_tests support_law_gate support_law_gate_tests",
     "project:op-mf project:held", "Held-status controls for the retired support rule"),
    ("b7b_admission_tests", "project:b7b", "Contract parser controls built by b7b_admission_tests"),
    ("f1b_tests", "invented:t3-f1b:chain-7 invented:t3-f1b:elbow invented:t3-f1b:mechanism",
     "F1B solver selection controls"),
    ("f1b_tests u4b_tests", "project:invented-dec092-temperature-g-torsion",
     "Temperature-dependent modulus control from the DEC092 preview fixture"),
    ("model_checks_runtime", "project:checks project:missing-data-use-case project:shared-terminal "
     "project:lr-constant-alpha-interval", "Standalone model-check diagnostics corpus"),
    ("model_checks_runtime support_law_gate",
     "invented:pf-timoshenko:PFT-SB-L1-CM0-TIMOSHENKO "
     "invented:pf-timoshenko:PFT-SKEW-SPRING-EULER-BERNOULLI invented:pf-timoshenko:PFT-SKEW-SPRING-TIMOSHENKO "
     "invented:pf-timoshenko:PFT-NL-FRICTION-EULER-BERNOULLI invented:pf-timoshenko:PFT-NL-FRICTION-TIMOSHENKO "
     "invented:pf-timoshenko:PFT-NL-GAP-EULER-BERNOULLI invented:pf-timoshenko:PFT-NL-GAP-TIMOSHENKO "
     "invented:pf-timoshenko:PFT-NL-ONEWAY-EULER-BERNOULLI invented:pf-timoshenko:PFT-NL-ONEWAY-TIMOSHENKO",
     "Pressure-free Timoshenko references excluded by CON-02"),
    ("support_law_gate", "project:inverse-norm-witness-one-way-negative project:inverse-norm-witness-one-way-positive",
     "Inverse norm witnesses excluded by CON-03"),
    ("support_law_gate support_law_gate_tests support_law_review_tests",
     "project:law project:g project:held-s7 project:r1 review-657",
     "Inline support-law gate probes without a carried reference"),
    ("global_end_actions_runtime", "project:w7", "W7 end-action control separate from the W9 L frame"),
    ("pressure_runtime pressure_grouping_limits pressure_section_geometry",
     "project:pressure-oracle project:section-oracle",
     "Independent runtime or section controls outside the committed I8 inputs"),
    ("pressure_export pressure_grouping_limits pressure_elongation_on_path exact_route_limitations",
     "project:exact-pressure-connected-fixture project:load-reference-pressure",
     "Connected straight-pipe preview or load-state fixture"),
    ("pressure_elongation_switch", "project:rt-l2", "RT-L2 straight-pipe switch control"),
    ("pressure_source_join exact_route_limitations global_end_actions_runtime f1b_tests "
     "model_document_0_9_0_s2 op1b_difference_basis spring_preload_readers timoshenko_product_tests "
     "w16_exact_combinations w16_exact_equivalent_static w16_timoshenko_partial_wind",
     "synthetic:physics-source:n05 synthetic:physics-source:n05_units synthetic:physics-source:n06 "
     "synthetic:physics-source:mixed synthetic:physics-source:mixed_units synthetic:physics-source:fields "
     "synthetic:physics-source:unicode synthetic:load-reference-join synthetic:w11-source-family-guard "
     "synthetic:rf-source-method:order-four-sensitive",
     "Retained source recovery controls outside the carried references"),
    ("silent_zero_guard_runtime rt_a4_combinations f1b_tests",
     "project:load-reference-connected project:silent-zero",
     "Fixed-load or admission controls on preview fixtures without the W16B reference factors"),
    ("exact_route_limitations", "project:invented-connector-combinations",
     "Report export witness built from the silent_zero fixture with its own two cases"),
    ("w16_exact_equivalent_static", "project:generated-identity-components project:generated-identity-connector "
     "project:generated-identity-converted-offset project:generated-identity-frame",
     "Generated identifier reader controls from result_export"),
    ("test_w15_component_body_readers", "project:w15-slice-d",
     "Component-body reader model outside the W15 benchmarks"),
    ("w15c_eccentric_reducer", "project:w15c",
     "Inline offset checks separate from the models built by common/w15c_bench.rs"),
)


def disposition(event) -> str:
    """Explain a call outside the carried packages or stop on an unknown source."""
    suite = _suite(event)
    model = event["request"]["model"]
    project = model.get("project", {}).get("id", "")
    test = event["test"]
    if suite == "model_checks_runtime" and test == "a_request_the_solve_refuses_is_refused_with_the_same_text":
        if model == {"nodes": "not a list"}:
            return "Deliberately unreadable model-check input"
    if suite == "preview_physics_runtime" and test == B1_ARC and project == "project:t0r":
        if model["pipe_segments"][1]["y_reference"] == {"x": 0.0, "y": 0.0, "z": 1.0}:
            return "Kinked REF-B1-TANGENCY warning control without a U4A comparison"
    if suite == "s11g_tests" and test.startswith("s11g_tests::arc_recovery::"):
        if project.startswith((
            "invented:t3-s11g:invented:o13:p2:", "invented:t3-s11g:invented:o13:p5:",
            "invented:t3-s11g:invented:o13:p8", "invented:t3-s11g:invented:o13:r1:utm4",
            "invented:t3-s11g:invented:o13:r1:below", "invented:t3-s11g:invented:o13:r1:above",
        )):
            return "Arc recovery guard control without a T4-O13 exact_rows comparison"
    for suites, projects, reason in _OUTSIDE:
        if suite in suites.split() and project in projects.split():
            return reason
    raise ValueError(f"Unresolved solve source {suite} {test} {project}")
