"""Resolve S-K1 and axis support cases, including the typed-only large directions."""

import json
import subprocess

from product.reference.archive import inventory

from ..live import bins, lookup, roots
from .base import NAMES, SUP, Case, model, num, read, unit

NAME = NAMES[1]


def typed(r):
    result = [
        subprocess.check_output(
            [folder / "typed", "sparse_interactive"],
            input=json.dumps(r["request"]).encode(),
            cwd=root,
            timeout=60,
        )
        for folder, root in zip(bins, roots)
    ]
    if result[0] != result[1]:
        raise ValueError("typed mismatch " + r["id"])
    return list(map(json.loads, result))


def reference_shape(m, lc):
    support = m["supports"][2:]
    if not support:
        return None
    if lc["id"] != "case:skew":
        return None
    s = support[-1]
    ids = [x["id"] for x in support]
    direction = tuple((s.get("direction", {}).get(k, 0) for k in "xyz"))
    if ids == ["stop_B", "spring_B"]:
        return "P_RS_stop_and_spring"
    if ids == ["guide_uz_B", "stop_B"]:
        return "P_R4_guide_plus_stop"
    if ids == ["ux_B", "uz_B", "stop_B"]:
        return "P_R4_full_fix" if direction == (3, 4, 0) else "P_R4_tiny_restricted_direction"
    if ids == ["spring_1", "spring_2"]:
        return "P_S2_spring_pair"
    if len(ids) != 1:
        raise ValueError(("unknown record", ids))
    x, y, z = direction
    if not x or not y:
        return (
            "P_AX_axis_y_direction"
            if y or (not x and s["restraints"] == ["UY"])
            else "P_AX_axis_neg_x_direction"
        )
    if x == y:
        return None
    if s["family"] == "spring":
        return "P_S1_spring_scaled_2m600" if x == 3 * 2 ** (-600) else "P_S1_spring"
    if x == 1:
        return "P_R3_stop_plane_13"
    if x < 0:
        return "P_R1_stop_negative"
    if x == 9:
        return "P_R1_stop_times_3"
    if x == 3 * 2**600:
        return "P_R1_stop_scaled_2p600"
    return "P_R1_stop_scaled_2m600" if x == 3 * 2 ** (-600) else "P_R1_stop"


def cases(items, unused):
    refs = {v["name"]: v for v in read(NAME)["product"]["cases"]}
    covered = set()
    typed_set = [
        r
        for r in inventory()
        if NAME in r["packages"] and r.get("typed") == "MECHANICS_SOLVED" and (not r.get("group"))
    ]
    if len(typed_set) != 3:
        raise ValueError("unexpected typed-only skew tests")
    for r in [*items, *typed_set]:
        m = model(r)
        obs = typed(r) if not r.get("group") else lookup(r)
        for lc in m["load_cases"]:
            k = reference_shape(m, lc)
            if not k:
                unused.append((r["id"], lc["id"], "axis scaling or altered boundary conditions"))
                continue
            f = refs[k]
            e = f["expect"]
            load = [0.0, 0.0, 0.0]
            for l in lc["primitive_loads"]:
                load["xyz".index(l["direction"][-1])] += num(l["magnitude"])
            if load != list(map(num, f["load_at_B"])):
                raise ValueError((k, load))
            c = Case(NAME, k, r, lc["id"], obs)
            covered.add(k)
            for a, v in zip("xyz", e["u_B_translations"], strict=True):
                c.add("B/" + a, "m", v, ("global_nodal_displacement_" + a, "B"))
            for sid, record in e["records"].items():
                name = sid
                if m["supports"][-1]["id"] == "r_B" and sid in ("stop_B", "spring_B"):
                    name = "r_B"
                if record["kind"] in ("skew_stop", "skew_spring"):
                    for component, x in zip(["Fx", "Fy", "Fz"], record["global_force"], strict=True):
                        c.add(name + "/" + component, "N", x, (SUP, name, component))
                    c.add(
                        name + "/along",
                        "N",
                        record["along_direction"],
                        ("support_reaction_along_direction_v1", name, "along_direction"),
                    )
                elif record["kind"] == "rigid_axis_rows":
                    components = {
                        "anchor_A": ["Fx", "Fy", "Fz", "Mx", "My", "Mz"],
                        "rot_B": ["Mx", "My", "Mz"],
                        "guide_uz_B": ["Fz"],
                        "uz_B": ["Fz"],
                        "ux_B": ["Fx"],
                        "stop_B": ["Fy" if k == "P_AX_axis_y_direction" else "Fx"],
                    }[sid]
                    for component, v in zip(components, record["components"], strict=True):
                        c.add(sid + "/" + component, unit(component), v, (SUP, sid, component))
                else:
                    raise ValueError("unexpected skew record")
            yield c
    required = {
        k
        for k, f in refs.items()
        if f["slice"] in ("today", "S-K1") and "code" not in f["expect"] and (k != "P_S2_axis_twin")
    }
    if required != covered:
        raise ValueError(("skew cases", required ^ covered))
