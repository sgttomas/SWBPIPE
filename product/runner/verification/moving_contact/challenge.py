"""Adverse comparisons on the actual crossing. Never alter a request or the retained reply."""

import json
from copy import deepcopy

from ..expected.population import require
from . import A1, BOTH, BOUNDARY, DENSE, S6, SINGLE, SPARSE, proof, wire


def reject(check, *args):
    try:
        check(*args)
    except ValueError:
        return
    raise ValueError(f"moving-contact adverse check missed by {check.__name__}")


def challenge(data, left, right, earlier, current, flips):
    require(set(flips) == {(k, m) for k in (BOTH, SINGLE) for m in (SPARSE, DENSE)}, "missing release probe")
    for slot, names in flips.items():
        key, mode = slot
        old, new = left[slot][1], right[slot][1]
        control = left[BOTH, mode][1]
        seq = {
            side: proof.traces(t[slot])[BOUNDARY] for side, t in [(proof.BEFORE, earlier), (proof.AFTER, current)]
        }
        doc = json.loads(data[slot][1])
        rows = {r["id"]: r for r in new["results"]}
        for name in names:
            row = rows[name]
            # Exercise the parsed-envelope equality and the separate lexical check
            # on each changed zero. A full-envelope mutation follows below.
            wrong = dict(row, value=-0.0)
            reject(wire.exact, row, wrong, name)
            mutated = dict(new, results=[wrong if r is row else r for r in new["results"]])
            reject(proof.lift, key, mode, doc, old, control, mutated, seq)
            raw = wire.render(row).encode()
            require(raw.count(b'"value":0.0,') == 1, name + " missing positive zero")
            reject(wire.load, raw.replace(b'"value":0.0,', b'"value":0e0,'), name)
        for field in ("uz-displacement", "uz-relative-displacement"):
            damaged = deepcopy(new)
            (row,) = [
                r
                for r in damaged["results"]
                if r["id"].endswith("support-LIFT:" + field) and r["basis_ref"]["ref_id"] == BOUNDARY
            ]
            row["metadata"]["basis"] = row["metadata"]["basis"].replace(
                "final_state=inactive", "final_state=active"
            )
            reject(proof.lift, key, mode, doc, old, control, damaged, seq)
    for key, case, kind in [
        (A1, BOUNDARY, "nonlinear_support_final_reaction"),
        (S6, "load:ROT-BOUNDARY", "global_nodal_rotation_y"),
        (S6, "load:LIFTED", "nonlinear_support_free_dof_work_residual"),
    ]:
        slot = key, SPARSE
        changed = deepcopy(right[slot][1])
        row = next(r for r in changed["results"] if r["kind"] == kind and r["basis_ref"]["ref_id"] == case)
        row["value"] += 1.0
        reject(
            proof.prop,
            key,
            json.loads(data[slot][1]),
            left[slot][1],
            left[key, DENSE][1],
            changed,
            proof.traces(earlier[slot]),
            proof.traces(earlier[key, DENSE]),
            proof.traces(current[slot]),
        )
