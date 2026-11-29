"""DEL-04-04: a model without two nonlinear supports on one node and DOF takes the
loop's path unchanged by the shared-DOF repair, so its solve is the same, row for
row and diagnostic for diagnostic, in both solver modes.

The comparison needs two headless runners, one built from the repair's base and
one from the head under test, named by `SHARED_DOF_BASE_RUNNER` and
`SHARED_DOF_HEAD_RUNNER`; without them the test is skipped (it is evidence for the
repair's review, run on the runner, not an ordinary suite member). The corpus is
every committed model with a nonlinear support (the admissibility sweep's scan:
`supports` with a `nonlinear` record beside `nodes` and `load_cases`), solved as
committed. A model with a shared pair is reported separately and not compared.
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
                    if any(isinstance(s, dict) and isinstance(s.get("nonlinear"), dict) for s in supports):
                        key = json.dumps(node, sort_keys=True)
                        if key not in seen:
                            seen.add(key)
                            yield rel, node
                    continue
                stack.extend(node.values())
            elif isinstance(node, list):
                stack.extend(node)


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


@pytest.mark.skipif(not (BASE and HEAD), reason="needs SHARED_DOF_BASE_RUNNER and SHARED_DOF_HEAD_RUNNER")
def test_a_model_without_a_shared_pair_solves_identically_to_the_base():
    compared, shared, differing = 0, [], []
    for rel, model in _models():
        if _shared(model):
            shared.append(rel)
            continue
        for mode in MODES:
            base, head = _solve(BASE, model, mode), _solve(HEAD, model, mode)
            compared += 1
            if base != head and _content(base) != _content(head):
                differing.append(f"{rel} {mode}")
    assert compared > 0
    assert not shared, f"committed models with a shared pair (the scan expects none): {shared}"
    assert not differing, f"{len(differing)} of {compared} solves differ:\n" + "\n".join(differing)
