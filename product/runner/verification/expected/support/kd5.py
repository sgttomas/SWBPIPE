"""Compare the original nonlinear reference groups, signed slots and preload cases."""

import json
import math
from functools import lru_cache
from hashlib import sha256

from ..live import lookup
from .base import (
    FINAL,
    NAMES,
    ROOT,
    SUP,
    Case,
    displacement,
    indexed,
    model,
    num,
    reaction,
    unit,
)

COMP = ["Fx", "Fy", "Fz", "Mx", "My", "Mz"]
DOF = ["UX", "UY", "UZ", "RX", "RY", "RZ"]
GROUPS = {
    "axial": ["axial_force"],
    "shear": ["shear_force_y", "shear_force_z"],
    "torsion": ["torsional_moment"],
    "bending": ["bending_moment_y", "bending_moment_z"],
}


@lru_cache
def refs():
    mapping = {}
    for n in NAMES[3:5]:
        for file in sorted((ROOT / n).glob("*_oracle.json")):
            j = json.loads(file.read_bytes())
            req = (file.parent / j["request"]).read_bytes()
            if sha256(req).hexdigest() != j["request_sha256"]:
                raise ValueError("wrong reference input " + str(file))
            if file.name == "u1_spring_oracle.json":
                continue
            m = json.loads(req)["model"]
            k = (m["project"]["id"], tuple(sorted(((s["id"], s["family"]) for s in m["supports"]))))
            indexed(k, mapping)
            mapping[k] = (n, file.name, j, m)
    return mapping


def reason(m, lc, frozen):
    if any((s.get("nonlinear", {}).get("behavior") == "gap" for s in m["supports"])):
        return "gap instead of one-way"
    if any(
        (
            a["section"]["wall_thickness"] != b["section"]["wall_thickness"]
            for a, b in zip(m["pipe_segments"], frozen["pipe_segments"], strict=True)
        )
    ):
        return "wall perturbation"

    def loads(row):
        return [
            (l["direction"], l["magnitude"], l["target"])
            for l in row["primitive_loads"]
            if not (l["dimension"] == "displacement" and (not num(l["magnitude"])))
        ]

    orig = next((l for l in frozen["load_cases"] if l["id"] == lc["id"]))
    if loads(lc) != loads(orig):
        return "changed loads"


def kdcase(r, envs, name, file, lc, record):
    c = Case(name, file, r, lc["id"], envs)
    if not record["strict_states"]:
        for states in record["weak_states"]:
            c.reading(states)
        if not c.expect.get("readings"):
            raise ValueError("missing weak state")
        c.state_only = True
        return c
    (st,) = record["strict_states"]
    c.expect["states"] = st["states"]
    for entity, locs in st["groups"].items():
        for loc, groups in locs.items():
            for key, v in groups.items():
                metric = entity + "/" + loc + "/" + key
                if key.startswith("support_"):
                    u = "N" if "force" in key else "N*m"
                    if key.endswith("magnitude"):
                        c.add(metric, u, v, (key.replace("support_", "support_reaction_") + "_v2", entity))
                    else:
                        cs = COMP[:3] if u == "N" else COMP[3:]
                        c.add(metric, u, v, lambda z: math.hypot(*(z.get(u, SUP, entity, k) for k in cs)))
                else:
                    u = "N" if key in ("axial", "shear") else "N*m"
                    # Why: Under the nodal loads here the end and cut norms coincide.
                    where = {"cut_i": "end_i", "cut_j": "end_j"}.get(loc, loc)
                    c.add(
                        metric,
                        u,
                        v,
                        lambda z: math.hypot(
                            *(z.get(u, "element_local_" + kind, entity, None, where) for kind in GROUPS[key])
                        ),
                    )
    for support, signed in st["signed"].items():
        for comp, x in zip(COMP, signed["components"], strict=True):
            c.add(support + "/" + comp, unit(comp), x, (SUP, support, comp))
        if "slot" in signed:
            u = unit(reaction(signed["slot"]))
            c.add(support + "/slot", u, signed["value"], (FINAL, support))
    for support, h in st.get("hanger_force", {}).items():
        c.add(support + "/hanger", "N", h["value"], (SUP, support, reaction(h["slot"])))
        lo, hi = st["applied_force"][support]["value"]
        if lo != hi:
            raise ValueError("applied interval is not exact")
        c.add(
            support + "/applied",
            "N",
            lo,
            ("variable_spring_hanger_applied_load", support),
            origin="without_solve",
            criterion=0,
        )
    for support, margin in st.get("margins", {}).items():
        if margin["measure"] == "lift":
            c.add(support + "/lift", "m", margin["value"], ("nonlinear_support_final_displacement", support))
        elif margin["measure"] == "reaction":
            c.add(support + "/bearing", "N", margin["value"], (FINAL, support))
        else:
            raise ValueError("unmapped KD5 support margin")
    for node, d in st.get("displacements", {}).items():
        for k, x in zip(DOF, d, strict=True):
            c.add(node + "/" + k, unit(k), x, (displacement(k), node))
    return c


def cases(items, unused):
    seen = set()
    for r in items:
        m = model(r)
        obs = lookup(r)
        k = (m["project"]["id"], tuple(sorted(((s["id"], s["family"]) for s in m["supports"]))))
        for lc in m["load_cases"]:
            if k not in refs():
                unused.append((r["id"], lc["id"], "changed support population"))
                continue
            name, file, j, frozen = refs()[k]
            why = reason(m, lc, frozen)
            if why:
                unused.append((r["id"], lc["id"], why))
                continue
            seen.add((file, lc["id"]))
            yield kdcase(r, obs, name, file, lc, j["cases"][lc["id"]])
    expected = {(f, k) for _, f, j, _ in refs().values() for k in j["cases"]}
    if seen != expected:
        raise ValueError(("missing KD5 reference", expected - seen))
