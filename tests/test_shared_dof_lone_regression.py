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

Every model is classified by kind (no nonlinear support; nonlinear supports, no two
on one node and DOF; two records on one node and DOF that are not a nonlinear pair)
and by route (exact when it states the exact pressure contract, else pressure-free).
A model stored at an older schema version that the base refuses is re-authored to
0.9.0 and compared at that version. The comparison must be capable of failing: for
each kind and route, at least the floor below of models solve on at least one side.
Models refused on both sides are compared and reported apart.

The corpus is bounded by model size: a model with more than `MAX_NODES` nodes is not
solved here (it is listed apart). The bound keeps out
`apps/desktop/e2e/ui-foundation/fixtures/ui-foundation-10000.model.json` (10,000 nodes,
some 466 s and 68 GB resident on main), whose solve belongs to the desktop's own
performance lane; every model under the bound, the 1,000-node foundation fixture
included, solves inside the watchdog. Each runner process is watched: killed past
8 GiB resident or 120 s, the model named apart (a kill on one side only is a
difference). Replies go to files, compared by size and streaming digest, and are
never parsed above 300 MB.

`SHARED_DOF_REPORT`, when set, names a file for the counts: models and solves
compared by kind and route, re-authored models, the models listed as shared, those
refused on both sides with their blocking codes, those beyond the bound and those
killed.
"""

from __future__ import annotations

import hashlib
import json
import os
import subprocess
import tempfile
import time
from collections import Counter, defaultdict
from concurrent.futures import ThreadPoolExecutor
from pathlib import Path

import pytest

REPO = Path(__file__).resolve().parents[1]
ROOTS = ("fixtures", "validation", "tests", "examples", "core", "apps")
BASE = os.environ.get("SHARED_DOF_BASE_RUNNER")
HEAD = os.environ.get("SHARED_DOF_HEAD_RUNNER")
MODES = ("sparse_interactive", "dense_scrutiny")
MAX_NODES = 2000
RSS_LIMIT = 8 * 2**30
SECONDS_LIMIT = 120
# Solved on at least one side, per kind and route: the counts at the head that set them
# (main 68ff7e780c against cf68bd1bd6, 919 models compared, 0 differing, 0 killed); a
# corpus that shrinks below them makes the comparison vacuous, so the test fails instead.
FLOORS = {
    ("no nonlinear support", "exact"): 181,
    ("no nonlinear support", "pressure-free"): 228,
    ("nonlinear, no shared pair", "exact"): 16,
    ("nonlinear, no shared pair", "pressure-free"): 67,
    ("two records on one DOF, not a nonlinear pair", "exact"): 7,
    ("two records on one DOF, not a nonlinear pair", "pressure-free"): 16,
}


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


def _records_per_dof(model):
    by = defaultdict(list)
    for support in model.get("supports", []):
        if not isinstance(support, dict):
            continue
        nonlinear = support.get("nonlinear")
        if isinstance(nonlinear, dict) and nonlinear.get("dof"):
            by[(support.get("node"), nonlinear["dof"].upper())].append(("nonlinear", support.get("id")))
        for restraint in support.get("restraints") or []:
            if isinstance(restraint, str):
                by[(support.get("node"), restraint.upper())].append(("linear", support.get("id")))
        for stiffness in (support.get("stiffness"), (support.get("hanger") or {}).get("stiffness")):
            if isinstance(stiffness, dict) and stiffness.get("dof"):
                by[(support.get("node"), stiffness["dof"].upper())].append(("linear", support.get("id")))
    return by


def _kind(model) -> str:
    multi = [records for records in _records_per_dof(model).values() if len({i for _, i in records}) > 1]
    if any(all(k == "nonlinear" for k, _ in records) for records in multi):
        return "shared nonlinear pair"
    if multi:
        return "two records on one DOF, not a nonlinear pair"
    if any(isinstance(s, dict) and isinstance(s.get("nonlinear"), dict) for s in model.get("supports", [])):
        return "nonlinear, no shared pair"
    return "no nonlinear support"


def _route(model) -> str:
    return "exact" if (model.get("pressure_contract") or {}).get("mode") == "exact_pressure_v3" else "pressure-free"


def _solve(runner: str, model, mode: str) -> bytes:
    rid = "shared-dof-lone-regression"
    project = (model.get("project") or {}).get("id", "project:invented")
    request = {"request": {
        "request_id": rid, "operation": "solve", "operation_ref": {"ref_type": "api_operation", "ref_id": "solve"},
        "project_ref": {"ref_type": "project", "ref_id": project}, "model_ref": {"ref_type": "model", "ref_id": rid},
        "unit_system_ref": {"ref_type": "unit_system", "ref_id": "invented-si"},
        "load_basis_refs": [{"ref_type": "load_case", "ref_id": c["id"]} for c in model.get("load_cases", []) if isinstance(c, dict) and "id" in c],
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
    out = tempfile.NamedTemporaryFile(prefix="shared-dof-lone-", suffix=".json", delete=False)
    with out:
        process = subprocess.Popen([runner, "solve", "--explicit-local-private-intent", "--input", "-", "--solver-mode", mode],
                                   stdin=subprocess.PIPE, stdout=out, stderr=subprocess.DEVNULL)
        process.stdin.write(json.dumps(request).encode())
        process.stdin.close()
        start, killed = time.monotonic(), None
        while process.poll() is None:
            time.sleep(0.02)
            rss = subprocess.run(["ps", "-o", "rss=", "-p", str(process.pid)], capture_output=True, text=True).stdout.strip()
            if rss and int(rss) * 1024 > RSS_LIMIT:
                killed = b"KILLED: resident beyond 8 GiB"
            elif time.monotonic() - start > SECONDS_LIMIT:
                killed = b"KILLED: beyond 120 s"
            if killed:
                process.kill()
        process.wait()
    if killed:
        os.unlink(out.name)
        return killed
    return Path(out.name)


PARSE_LIMIT = 300 * 2**20


def _digest(path: Path) -> str:
    h = hashlib.sha256()
    with open(path, "rb") as f:
        for chunk in iter(lambda: f.read(1 << 22), b""):
            h.update(chunk)
    return h.hexdigest()


def _same(left, right) -> bool:
    """Two replies compared as files: by size and streaming digest; below the parse bound, by
    content (everything but the producer's own build identity) where the bytes differ."""
    if isinstance(left, bytes) or isinstance(right, bytes):
        return left == right
    if left.stat().st_size == right.stat().st_size and _digest(left) == _digest(right):
        return True
    if max(left.stat().st_size, right.stat().st_size) > PARSE_LIMIT:
        return False
    return _content(left.read_bytes()) == _content(right.read_bytes())


def _status(reply):
    """`_standing` of a reply file; above the parse bound only the first status is read."""
    if isinstance(reply, bytes):
        return "KILLED", []
    if reply.stat().st_size > PARSE_LIMIT:
        with open(reply, "rb") as f:
            head = f.read(1 << 20).decode(errors="replace")
        at = head.find('"mechanics": "')
        return (head[at + 14:head.find('"', at + 14)] if at >= 0 else "UNREAD_LARGE"), []
    return _standing(reply.read_bytes())


def _drop(*replies):
    for reply in replies:
        if isinstance(reply, Path):
            reply.unlink(missing_ok=True)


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
        payload = json.loads(raw)["payload"]
    except (ValueError, KeyError, TypeError):
        return "NO_ENVELOPE", []
    envelope = payload.get("mechanics_envelope") if isinstance(payload, dict) else None
    if not isinstance(envelope, dict):
        codes = sorted({d.get("code") for d in (payload.get("diagnostics") or []) if isinstance(d, dict)} - {None}) if isinstance(payload, dict) else []
        return "NO_ENVELOPE", codes
    return envelope["status"]["mechanics"], sorted({d["code"] for d in envelope["diagnostics"] if d["severity"] == "blocking"})


def _compare(item):
    rel, model = item
    nodes = len(model.get("nodes", []))
    if nodes > MAX_NODES:
        return {"rel": rel, "beyond_bound": nodes}
    row = {"rel": rel, "kind": _kind(model), "route": _route(model), "reauthored": False}
    if row["kind"] == "shared nonlinear pair":
        return row
    base = _solve(BASE, model, MODES[0])
    if _status(base)[0] != "MECHANICS_SOLVED" and model.get("schema_version") != "0.9.0":
        upgraded = dict(model, schema_version="0.9.0")
        upgraded_base = _solve(BASE, upgraded, MODES[0])
        if _status(upgraded_base)[0] == "MECHANICS_SOLVED":
            _drop(base)
            model, base, row["reauthored"] = upgraded, upgraded_base, True
        else:
            _drop(upgraded_base)
    row["differing"], row["killed"], solved = [], [], False
    refused = _status(base)
    for mode in MODES:
        left = base if mode == MODES[0] else _solve(BASE, model, mode)
        right = _solve(HEAD, model, mode)
        for side, reply in (("base", left), ("head", right)):
            if isinstance(reply, bytes):
                row["killed"].append(f"{side} {mode}: {reply.decode()}")
        if not _same(left, right):
            row["differing"].append(mode)
        solved |= "MECHANICS_SOLVED" in (_status(left)[0], _status(right)[0])
        _drop(left, right)
    row["solved"] = solved
    if not solved:
        row["refused"] = refused
    return row


@pytest.mark.skipif(not (BASE and HEAD), reason="needs SHARED_DOF_BASE_RUNNER and SHARED_DOF_HEAD_RUNNER")
def test_a_model_without_a_shared_pair_solves_identically_to_the_base():
    with ThreadPoolExecutor(4) as pool:
        rows = list(pool.map(_compare, [*_models(), *_constructed()]))
    compared = [r for r in rows if "solved" in r]
    solved = Counter((r["kind"], r["route"]) for r in compared if r["solved"])
    differing = [f"{r['rel']} {mode}" for r in compared for mode in r["differing"]]
    report = {
        "models compared": len(compared),
        "solves compared": 2 * len(compared),
        "solved on at least one side, by kind and route": {f"{k} | {route}": n for (k, route), n in sorted(solved.items())},
        "re-authored to 0.9.0": sorted(r["rel"] for r in compared if r["reauthored"]),
        "refused on both sides (compared, apart)": {r["rel"]: r["refused"] for r in compared if not r["solved"]},
        "shared nonlinear pair (listed, not compared)": sorted(r["rel"] for r in rows if r.get("kind") == "shared nonlinear pair"),
        "beyond the node bound (not solved)": {r["rel"]: r["beyond_bound"] for r in rows if "beyond_bound" in r},
        "killed": {r["rel"]: r["killed"] for r in compared if r["killed"]},
        "differing": differing,
    }
    if os.environ.get("SHARED_DOF_REPORT"):
        Path(os.environ["SHARED_DOF_REPORT"]).write_text(json.dumps(report, indent=1))
    short = {f"{k} | {route}": (solved[(k, route)], floor) for (k, route), floor in FLOORS.items() if solved[(k, route)] < floor}
    assert not short, f"fewer solved models than the floor (solved, floor): {short}"
    assert not differing, f"{len(differing)} of {2 * len(compared)} solves differ:\n" + "\n".join(differing)
    one_sided = {rel: kills for rel, kills in report["killed"].items() if len({k.split()[0] for k in kills}) == 1}
    assert not one_sided, f"killed on one side only: {one_sided}"
