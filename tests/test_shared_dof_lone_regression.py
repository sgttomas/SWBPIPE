"""DEL-04-04: a model without two nonlinear supports on one node and DOF is untouched
by the shared-DOF repair, so its solve is the same, row for row and diagnostic for
diagnostic, in both solver modes, whether or not it has a nonlinear support.

The comparison needs two headless runners, one built from the repair's base and
one from the head under test, named by `SHARED_DOF_BASE_RUNNER` and
`SHARED_DOF_HEAD_RUNNER`; without them the test is skipped (it is evidence for the
repair's review, run on the runner, not an ordinary suite member). The corpus is
every committed model (`supports` beside `nodes` and `load_cases`), on whichever
route it states, solved as committed. A model with a shared nonlinear pair is
listed and not compared: that is the repair's change.

Added to it, each on both routes (the pressure-free cantilever and its exact twin):
- the two models of the pressure-free runtime test as it builds them from the
  frozen records (`core/product_physics/tests/fixtures/preview_physics/
  references.stdout.txt`, revision 2): REF-M05-SPRING-GAP, a spring and a gap on one
  DOF, which publishes both devices; and REF-ATTR, a rigid guide and a one-way
  support on one DOF, refused before solving (`SUPPORT_LINEAR_NONLINEAR_DOF_CONFLICT`);
- every other pair of records of two kinds on one node and DOF: a spring beside a
  rigid restraint (as `validation/references/w16_nonlinear_motion` c6 and c7), a
  spring beside a spring, a variable spring hanger and a consuming constant-effort
  support each beside a rigid restraint, and a snubber beside one.

`SHARED_DOF_REPORT`, when set, names a file for the counts: models and solves
compared, the models listed as shared, and those not solved as stored with their
blocking codes.
"""

from __future__ import annotations

import json
import os
import subprocess
from pathlib import Path

import pytest

REPO = Path(__file__).resolve().parents[1]
ROOTS = ("fixtures", "validation", "tests", "examples", "core", "apps")
BASE = os.environ.get("SHARED_DOF_BASE_RUNNER")
HEAD = os.environ.get("SHARED_DOF_HEAD_RUNNER")
MODES = ("sparse_interactive", "dense_scrutiny")


def _models():
    tracked = subprocess.run(["git", "ls-files", "*.json"], cwd=REPO, capture_output=True, text=True, check=True).stdout.split()
    seen = set()
    for rel in tracked:
        if not rel.startswith(ROOTS):
            continue
        try:
            document = json.loads((REPO / rel).read_text())
        except (OSError, ValueError):
            continue
        stack = [document]
        while stack:
            node = stack.pop()
            if isinstance(node, dict):
                supports = node.get("supports")
                if isinstance(supports, list) and "nodes" in node and "load_cases" in node:
                    key = json.dumps(node, sort_keys=True)
                    if key not in seen:
                        seen.add(key)
                        yield rel, node
                    continue
                stack.extend(node.values())
            elif isinstance(node, list):
                stack.extend(node)


M05 = REPO / "core/product_physics/tests/fixtures/preview_physics/references.stdout.txt"


def _m05_models():
    """The two pairs as `preview_physics_runtime.rs` builds them (`cantilever`)."""
    frozen = json.loads(M05.read_text())["revision_2"]
    def cantilever(extra, loads):
        prov = "t0r"
        return {
            "schema_version": "0.9.0", "document_kind": "openpipestress.product_preview.model",
            "project": {"id": "project:t0r", "units": {"length": "m", "force": "N", "angle": "rad", "pressure": "Pa", "stress": "Pa", "temperature": "degC"}},
            "analysis_status": {"mechanics": "ready_for_preview_diagnostics", "rule_check": "not_performed_user_rule_inputs_missing", "professional_acceptance": "not_provided"},
            "nodes": [{"id": "node:a", "position": {"x": 0.0, "y": 0.0, "z": 0.0}, "provenance": prov},
                      {"id": "node:b", "position": {"x": 1.0, "y": 0.0, "z": 0.0}, "provenance": prov}],
            "pipe_segments": [{"id": "pipe:a-b", "from": "node:a", "to": "node:b",
                               "section": {"outside_diameter": {"value": 0.12, "unit": "m"}, "wall_thickness": {"value": 0.01, "unit": "m"}},
                               "material": "material:m", "y_reference": {"x": 0.0, "y": 1.0, "z": 0.0}, "provenance": prov}],
            "supports": [{"id": "support:a", "node": "node:a", "family": "anchor", "restraints": ["UX", "UY", "UZ", "RX", "RY", "RZ"], "provenance": prov}] + extra,
            "components": [],
            "materials": [{"id": "material:m", "elastic_modulus": {"value": 200e9, "unit": "Pa"}, "shear_modulus": {"value": 76.923076923e9, "unit": "Pa"},
                           "thermal_expansion_coefficient": {"value": 1.2e-5, "unit": "1/degC"},
                           "temperature_points": [{"id": "point:hot", "temperature": {"value": 300.0, "unit": "degC"}, "elastic_modulus": {"value": 180e9, "unit": "Pa"}, "shear_modulus": {"value": 69.2e9, "unit": "Pa"}}],
                           "provenance": "t0r_invented_test_values"}],
            "load_cases": [{"id": loads[0], "primitive_loads": [{"id": "f", "category": "concentrated_force", "target": {"type": "node", "node": "node:b"},
                                                                 "direction": "global_y", "magnitude": {"value": loads[1], "unit": "N"}, "dimension": "force", "provenance": prov}],
                            "provenance": prov}],
            "combinations": [],
        }
    gap = dict(frozen["REF-M05-SPRING-GAP"]["gap_support_json"], id="support:gap", node="node:b", provenance="t0r")
    spring = {"id": "support:k", "node": "node:b", "family": "spring", "restraints": [], "stiffness": {"dof": "UY", "value": {"value": 1e6, "unit": "N/m"}}, "provenance": "t0r"}
    yield "REF-M05-SPRING-GAP", cantilever([spring, gap], ("case:s", 350.0))
    one_way = dict(frozen["REF-ATTR"]["one_way_support_json"], id="support:oneway", node="node:b", provenance="t0r")
    guide = {"id": "support:guide", "node": "node:b", "family": "anchor", "restraints": ["UY"], "provenance": "t0r"}
    yield "REF-ATTR", cantilever([guide, one_way], ("case:attr", -1000.0))
    # Two records of other kinds on node:b UY, the load on UY.
    spring2 = dict(spring, id="support:k2", stiffness={"dof": "UY", "value": {"value": 2e6, "unit": "N/m"}})
    hanger = {"id": "support:vsh", "node": "node:b", "family": "variable_spring_hanger", "restraints": [], "provenance": "t0r",
              "hanger": {"hanger_type": "variable_spring_hanger", "stiffness": {"dof": "UY", "value": {"value": 42000, "unit": "N/m"}},
                         "installed_load": {"value": 460, "unit": "N"}, "cold_load": {"value": 430, "unit": "N"}, "hot_load": {"value": 390, "unit": "N"},
                         "travel_range": {"value": 0.045, "unit": "m"}, "manufacturer_reference": "invented_no_catalog",
                         "source_reference": "invented_no_catalog", "load_side_review_reference": "invented_review_only",
                         "mechanics_consumption": "linear_spring_primitive_user_stiffness"}}
    constant = {"id": "support:ce", "node": "node:b", "family": "constant_effort_support", "restraints": ["UY"], "provenance": "t0r",
                "hanger": {"hanger_type": "constant_effort_support", "constant_load": {"value": 375, "unit": "N"},
                           "travel_range": {"value": 0.04, "unit": "m"}, "manufacturer_reference": "invented_no_catalog",
                           "source_reference": "invented_no_catalog", "load_side_review_reference": "invented_review_only",
                           "mechanics_consumption": "load_side_review_only_no_global_solve_consumption"}}
    snubber = {"id": "support:sn", "node": "node:b", "family": "snubber", "restraints": ["UY"], "provenance": "t0r",
               "stiffness": {"dof": "UY", "value": {"unit": "N/m", "value": 1e7}}}
    yield "PAIR-RIGID-SPRING", cantilever([guide, spring], ("case:p", 350.0))
    yield "PAIR-SPRING-SPRING", cantilever([spring, spring2], ("case:p", 350.0))
    yield "PAIR-RIGID-HANGER", cantilever([guide, hanger], ("case:p", 350.0))
    yield "PAIR-RIGID-CONSTANT-EFFORT", cantilever([guide, constant], ("case:p", 350.0))
    yield "PAIR-RIGID-SNUBBER", cantilever([guide, snubber], ("case:p", 350.0))


def _exact(model):
    """The exact-route twin of a pressure-free cantilever: the same geometry, loads and supports."""
    twin = json.loads(json.dumps(model))
    twin["pressure_contract"] = {"version": "3.0.0", "mode": "exact_pressure_v3", "shear_model": "euler_bernoulli"}
    for pipe in twin["pipe_segments"]:
        pipe["section"].update({"mill_tolerance": {"value": 0.0, "unit": "m"}, "corrosion_allowance": {"value": 0.0, "unit": "m"}})
    twin["materials"] = [{"id": "material:m", "constitutive_basis": "homogeneous_isotropic_E_nu_v1",
                          "elastic_modulus": {"value": 200e9, "unit": "Pa"}, "poisson_ratio": {"value": 0.3, "unit": "1"}, "provenance": "t0r"}]
    for case in twin["load_cases"]:
        case["pressure_regions"] = []
    return twin


def _constructed():
    for name, model in _m05_models():
        yield f"{name} (pressure-free)", model
        yield f"{name} (exact)", _exact(model)


def _shared(model) -> bool:
    by = {}
    for support in model["supports"]:
        nonlinear = support.get("nonlinear") if isinstance(support, dict) else None
        if isinstance(nonlinear, dict) and nonlinear.get("dof"):
            by.setdefault((support.get("node"), nonlinear["dof"]), []).append(support.get("id"))
    return any(len(ids) > 1 for ids in by.values())


def _solve(runner: str, model, mode: str) -> bytes:
    rid = "shared-dof-lone-regression"
    project = (model.get("project") or {}).get("id", "project:invented")
    request = {"request": {
        "request_id": rid, "operation": "solve", "operation_ref": {"ref_type": "api_operation", "ref_id": "solve"},
        "project_ref": {"ref_type": "project", "ref_id": project}, "model_ref": {"ref_type": "model", "ref_id": rid},
        "unit_system_ref": {"ref_type": "unit_system", "ref_id": "invented-si"},
        "load_basis_refs": [{"ref_type": "load_case", "ref_id": c["id"]} for c in model.get("load_cases", [])],
        "input_manifest_ref": {"ref_type": "audit_manifest", "ref_id": rid},
        "requested_outputs": ["result_envelope", "audit_manifest", "diagnostics"],
        "privacy": {"local_only": True, "telemetry_allowed": False, "private_payload_redacted": True, "classification": "public_metadata"},
        "provenance": {"source_name": "shared-DOF lone regression", "source_location": rid, "source_license": "project invented",
                       "contributor": "OpenPipeStress", "contributor_certification": "invented non-engineering example",
                       "redistribution_status": "invented_non_engineering_example", "review_status": "pending"},
        "professional_boundary": {"human_review_required": True, "software_makes_compliance_claim": False,
                                  "software_makes_certification_claim": False, "software_makes_sealing_claim": False,
                                  "software_makes_approval_claim": False, "software_makes_authentication_claim": False},
        "tbd_decisions": {"final_cli_command_syntax": "SETTLED_DEC_065", "package_scripts": "SETTLED_DEC_065",
                          "process_invocation": "SETTLED_DEC_065", "network_access": "SETTLED_DEC_065",
                          "filesystem_mutation_policy": "SETTLED_DEC_065", "ci_provider": "TBD", "release_matrix": "TBD",
                          "public_transport_protocol": "TBD", "external_adapter_formats": "TBD", "physical_project_container": "TBD"}},
        "solve": {"preview_model": {"model": model, "materials": []}}}
    run = subprocess.run([runner, "solve", "--explicit-local-private-intent", "--input", "-", "--solver-mode", mode],
                         input=json.dumps(request).encode(), capture_output=True, check=False, timeout=600)
    return run.stdout


def _content(raw: bytes):
    """The solve's content: everything but the producer's own build identity."""
    try:
        out = json.loads(raw)
    except ValueError:
        return raw
    def strip(node):
        if isinstance(node, dict):
            return {k: strip(v) for k, v in node.items() if k not in ("build_identity", "producer_build", "source_digest")}
        if isinstance(node, list):
            return [strip(v) for v in node]
        return node
    return strip(out)


def _standing(raw: bytes):
    """The mechanics status and the blocking codes of one solve."""
    try:
        envelope = json.loads(raw)["payload"]["mechanics_envelope"]
    except (ValueError, KeyError, TypeError):
        return "NO_ENVELOPE", []
    return envelope["status"]["mechanics"], sorted({d["code"] for d in envelope["diagnostics"] if d["severity"] == "blocking"})


@pytest.mark.skipif(not (BASE and HEAD), reason="needs SHARED_DOF_BASE_RUNNER and SHARED_DOF_HEAD_RUNNER")
def test_a_model_without_a_shared_pair_solves_identically_to_the_base():
    compared, models, shared, differing, unsolved = 0, 0, [], [], {}
    for rel, model in [*_models(), *_constructed()]:
        if _shared(model):
            shared.append(rel)
            continue
        models += 1
        for mode in MODES:
            base, head = _solve(BASE, model, mode), _solve(HEAD, model, mode)
            compared += 1
            if base != head and _content(base) != _content(head):
                differing.append(f"{rel} {mode}")
            status, blocking = _standing(base)
            if status != "MECHANICS_SOLVED" and mode == MODES[0]:
                unsolved[rel] = [status, blocking]
    if os.environ.get("SHARED_DOF_REPORT"):
        Path(os.environ["SHARED_DOF_REPORT"]).write_text(json.dumps(
            {"models": models, "solves_compared": compared, "shared_listed": shared, "differing": differing,
             "not_solved_as_stored": unsolved}, indent=1))
    assert compared > 0
    assert not differing, f"{len(differing)} of {compared} solves differ:\n" + "\n".join(differing)
