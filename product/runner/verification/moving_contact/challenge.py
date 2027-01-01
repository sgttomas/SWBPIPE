"""Adverse comparisons on the actual crossing. Never alter a request or the retained reply."""

import json
import math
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
        for suffix, field, replacement in [
            ("integrity:load:BOUNDARY", "code", "NUMERICAL_INTEGRITY_CHECKS_PASSED"),
            ("integrity:load:BOUNDARY", "severity", "info"),
            ("integrity:load:BOUNDARY", "message", "contact force sign established"),
            ("load-BOUNDARY:loop", "message", "completed 2 iterations"),
            ("load-BOUNDARY:support-LIFT:state", "message", "ended in inactive state"),
        ]:
            damaged = deepcopy(old)
            (diag,) = [d for d in damaged["diagnostics"] if d["id"].endswith(suffix)]
            diag[field] = replacement
            reject(proof.lift, key, mode, doc, damaged, control, new, seq)
        for offset, wrong in [(1, 2.0), (2, 1.0), (3, 0.0), (7, 0.0)]:
            damaged = deepcopy(old)
            damaged["results"][-119 + offset]["value"] = wrong
            reject(proof.lift, key, mode, doc, damaged, control, new, seq)
        rows = {r["id"]: r for r in new["results"]}
        for name in names:
            row = rows[name]
            # Why: Numeric equality alone misses negative zero and alternative number spellings.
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
    for key, case, kind, entity, component, delta in [
        (A1, BOUNDARY, "nonlinear_support_final_reaction", None, None, 1.0),
        (S6, "load:ROT-BOUNDARY", "global_nodal_rotation_y", None, None, 1.0),
        (S6, "load:LIFTED", "nonlinear_support_free_dof_work_residual", None, None, 1.0),
        (A1, BOUNDARY, "support_reaction_component_v2", "support:ANCHOR", "Fx", 5e-5),
        (S6, "load:ACTIVE", "global_nodal_displacement_x", "node:T", None, 1e-13),
        (S6, "load:LIFTED", "support_reaction_component_v2", "support:PROP", "Fz", 5e-5),
    ]:
        changed = deepcopy(right[key, SPARSE][1])
        row = next(
            r for r in changed["results"]
            if r["kind"] == kind and r["basis_ref"]["ref_id"] == case
            and (entity is None or r["entity_ref"] == entity)
            and (component is None or r["metadata"]["component"] == component)
        )
        row["value"] += delta
        reject_prop(key, changed, data, left, earlier, current)

    # Why: The midpoint, global upper and gap can agree even when the interval is wrong.
    for case, member, extra in [
        ("load:ACTIVE", "pipe:AM", None),
        ("load:ACTIVE", "pipe:AM", 1.0),
        (BOUNDARY, "pipe:MT", 0.05),
    ]:
        changed = deepcopy(right[S6, SPARSE][1])
        evidence = changed["contract_evidence"]["exact_cases"]
        (case_data,) = [c for c in evidence if c["load_case_id"] == case]
        extremum = next(e for e in case_data["pipe_stress_extrema"] if e["pipe_id"] == member)
        lo = extremum["value_lower_pa"]
        hi = lo if extra is None else extremum["value_upper_pa"] + extra
        extremum["global_upper_bound_pa"] = extremum["value_upper_pa"] = hi
        extremum["certified_gap_pa"] = math.nextafter(hi - lo, math.inf)
        (row,) = [r for r in changed["results"] if r["id"] == extremum["result_id"]]
        row["value"] = lo + (hi - lo) / 2
        reject_prop(S6, changed, data, left, earlier, current)


def reject_prop(key, changed, data, left, earlier, current):
    slot = key, SPARSE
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
