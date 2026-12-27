"""The single comparison adding the tee sentence and the missing inclined reactions.

Derive the required insertions from the captured input and the base's ordinary
case rows. No candidate output enters this calculation. Remove after the merge.
"""
from collections import Counter
from fractions import Fraction
import json
import re

from product.checks.changeset import git
from product.reference.archive import identity
from .expected.population import require
from .expected.systems.identities import rounded_root

BASE = "03be675472fe795ee529f539fb00121e7754cca3"
PARTS = "3b07af85b89ef7c72a85bc9d427bc48ecbfb31a5"
TEE = "6a320b18216449fd31c391566a9f7eaba93ad3b94359e62e36fb8026647862b9"
ROWS = {
    "ab7fc825e5fbb3771ea48f04999405faad026eeed90703d8dcfe52353140194b": 2,
    "da43956a8dbaaac3377ea217d035ad2e48e907a55ca965f4a01992fac98cd66d": 2,
    "e80e4894c26bb782a884abc96110d087e7b64356d58a7805f39a310e8c0bb54e": 10,
    "eb6a01d0ebdaf77e7aae3fb2f06b5c944a7b3734b2cc9a8cfc99be26a1bdbfa7": 1,
}
INPUTS = frozenset(ROWS) | {TEE}
ALONG = "support_reaction_along_direction_v1"


def crossing(root, old, new):
    return old == BASE and PARTS.encode() in git(root, "rev-list", f"{old}..{new}").splitlines()


def population(wire, modes):
    require(sorted(modes) == ["dense_scrutiny", "sparse_interactive"], "wrong readiness modes")
    found = Counter(row["id"] for row, _ in wire if row["id"] in INPUTS)
    require(found == Counter(INPUTS), "incomplete or duplicate readiness inputs")


def write(value):
    return json.dumps(value, ensure_ascii=False, separators=(",", ":"), allow_nan=False).encode()


def replace(raw, old, new):
    require(raw.count(old) == 1, f"missing or ambiguous base location: {old[:100]}")
    return raw.replace(old, new)


def tee(model, env, raw):
    warning, = [d for d in env["diagnostics"] if d["code"] == "BRANCH_TOPOLOGY_INVALID"]
    component, = [c for c in model["components"] if c["id"] == warning["affected_refs"][0]]
    cases = env["contract_evidence"]["exact_cases"]
    require(cases and [c["load_case_id"] for c in cases] == [c["id"] for c in model["load_cases"]], "missing tee case")
    sides = []
    for role in ("header", "branch"):
        pipe = component["geometry"][f"branch_{role}_pipe_ref"]
        factor = component["modifiers"][f"branch_{role}_sif_user_value"]["value"]
        for case in cases:
            measure, = [m for m in case["intensified_measures"] if m["component_id"] == component["id"]
                        and m["factor_role"] == "branch_" + role]
            row, = [r for r in env["results"] if r["id"] == measure["result_id"]]
            require(measure["sif"] == factor > 0 and measure["pipe_id"] == row["entity_ref"] == pipe
                    and row["kind"] == "branch_intensified_bending_stress_v1"
                    and row["basis_ref"] == dict(ref_type="load_case", ref_id=case["load_case_id"]),
                    "missing applied tee factor")
        sides.append(f"{role} SIF to {pipe}")
    suffix = "; its branch stress factors are still applied (" + ", ".join(sides) + ")"
    # Why: The admission copy of this same warning must keep its original words.
    prefix, marker, body = raw.rpartition(b'"diagnostics":[')
    require(marker, "missing solve diagnostics")
    return prefix + marker + replace(body, write(warning), write(dict(warning, message=warning["message"] + suffix)))


def combine(combo, sources):
    """Only the five forms used here, each on the published binary64 operands."""
    basis = combo["basis"]
    if basis == "result_state_subtraction":
        names = [combo["minuend_id"], combo["subtrahend_id"]]
        return names, sources[names[0]]["value"] - sources[names[1]]["value"]
    if basis == "range_envelope":
        require(combo["mode"] == "max", "unexpected envelope")
        names = sorted(combo["operand_ids"])
        return names, max(sources[k]["value"] for k in names)
    names = [term["load_case"] for term in combo["terms"]]
    products = [Fraction(sources[k]["value"]) * Fraction(term["factor"])
                for k, term in zip(names, combo["terms"], strict=True)]
    if basis == "srss":
        return names, rounded_root(sum(Fraction(float(v)) ** 2 for v in products))
    require(basis in ("mechanics", "absolute_sum"), "unexpected algebra")
    return names, float(sum(map(abs, products)) if basis == "absolute_sum" else sum(products))


def reaction(combo, support, sources, moment):
    names, value = combine(combo, sources)
    cid = combo["id"]
    parts = (cid, ALONG, "N", support, "node", "along_direction", "support_direction", "")
    key = "result:combination:" + "".join(f"{len(s.encode())}:{s}" for s in parts)
    refs = [sources[k]["id"] for k in names]
    # Why: The signed support components in this same combination already state its basis and sign rule.
    meta = dict(moment["metadata"], component="along_direction", coordinate_system="support_direction")
    row = dict(id=key, kind=ALONG, value=value, unit="N", entity_ref=support,
               basis_ref=dict(ref_type="combination", ref_id=cid), source_result_refs=refs, metadata=meta)
    evidence = dict(result_id=key, sources=[dict(load_case_id=k, result_id=sources[k]["id"]) for k in names])
    return row, evidence


def reactions(model, env, raw, count):
    combinations = {c["id"]: c for c in model["combinations"] if "difference_basis" not in c}
    supports = [s["id"] for s in model["supports"] if s.get("direction")]
    require(len(combinations) * len(supports) == count, "unexpected inclined reaction population")
    evidence = env["contract_evidence"]
    records = evidence["exact_combinations"]
    certificates = evidence["combination_certificate"]["combinations"]
    require([c["combination_id"] for c in certificates] == list(combinations), "unexpected certificate order")
    for record, certificate in zip(records, certificates, strict=True):
        cid = record["combination_id"]
        require(cid == certificate["combination_id"] and not record["gate"]["withheld"], "missing combination")
        for support in supports:
            rows = [r for r in env["results"] if r["entity_ref"] == support]
            inputs = {r["basis_ref"]["ref_id"]: r for r in rows if r["kind"] == ALONG
                      and r["basis_ref"]["ref_type"] == "load_case"}
            moment, = [r for r in rows if r["kind"] == "support_reaction_component_v2"
                       and r["basis_ref"] == dict(ref_type="combination", ref_id=cid)
                       and r["metadata"]["component"] == "Mz"]
            witness, = [r for r in record["rows"] if r["result_id"] == moment["id"]]
            row, link = reaction(combinations[cid], support, inputs, moment)
            for anchor, added in ((moment, row), (witness, link)):
                raw = replace(raw, write(anchor), write(anchor) + b"," + write(added))
        if certificate["assessment"] == "assessed":
            notice, = [d for d in env["diagnostics"] if d["code"] == "COMBINATION_ROWS_WITHIN_STATED_BOUND"
                       and d["affected_refs"] == [cid]]
            n = certificate["uncovered_row_count"]
            phrase = " of its rows are covered by no group"
            updated = replace(write(notice), f" {n}{phrase}".encode(), f" {n + len(supports)}{phrase}".encode())
            raw = replace(raw, write(notice), updated)
    # Why: Counts can repeat. Bind each occurrence in certificate order and keep every group byte.
    counts = iter(certificates)

    def increment(match):
        certificate = next(counts)
        n = certificate["uncovered_row_count"]
        require(match[1] == write(n), "wrong base count")
        return b'"uncovered_row_count":' + write(n + len(supports))

    raw, changed = re.subn(rb'"uncovered_row_count":([0-9]+)', increment, raw)
    require(changed == len(certificates), "missing uncovered count")
    return raw


def expected(key, request, before):
    require(identity(request) == key and "pressure_contract" not in request["model"], "wrong readiness input")
    value = json.loads(before)
    env = value[1]["Ok"] if isinstance(value, list) else value
    require(env["status"]["mechanics"] == "MECHANICS_SOLVED", key + " missing base solve")
    if key == TEE:
        return tee(request["model"], env, before)
    return reactions(request["model"], env, before, ROWS[key])
