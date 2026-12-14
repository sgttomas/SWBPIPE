"""Read friction reversal, preload and one-way normal reference cases."""

import json
import subprocess

from product.reference.archive import inventory
from product.reference.capture.replay import Runner

from ..live import bins, lookup, roots
from .base import (
    FINAL,
    NAMES,
    NORMAL,
    SUP,
    Case,
    displacement,
    model,
    num,
    read,
    tag,
    unit,
)


def dense_pair(r):
    pair = []
    for i in range(2):
        args = [bins[i] / "openpipestress-runner", "solve", "--input", "-", "--solver-mode", "dense_scrutiny"]
        if not i:
            args.append("--explicit-local-private-intent")
        data = json.dumps(
            dict(request=Runner(roots[0]).metadata, solve={"preview_model": r["request"]})
        ).encode()
        run = subprocess.run(args, cwd=roots[i], input=data, capture_output=True, timeout=100)
        obj = json.loads(run.stdout)
        pair.append((obj if i else obj["payload"])["mechanics_envelope"])
    if pair[0] != pair[1]:
        raise ValueError("different dense outputs")
    return pair


def demo_cases(items):
    name = NAMES[6]
    ds = {
        "spring": read(name, "staged/frozen_expected_table.json")["transcription"],
        "variable_spring_hanger": read(name, name + ".json")["rows"],
    }
    refs = {(family, x["variant"], x["case"]): x for family, table in ds.items() for x in table}
    for r in items:
        m = model(r)
        envs = lookup(r)
        (family,) = [s["family"] for s in m["supports"] if s["id"] == "support:SH-140"]
        for c in m["load_cases"]:
            v = [num(l["magnitude"]) for l in c["primitive_loads"]]
            variant = "ReverseAll" if v[1] < 0 else "ReverseZ" if v[0] > 0 else "Original"
            x = refs.pop((family, variant, c["id"]))
            if v[1] != x["applied_y_n"]:
                raise ValueError("unexpected applied force")
            case = Case(name, family + "/" + variant, r, c["id"], envs)
            stop = "support:NL-140"
            fric = "support:NL-130-FRIC"
            slip = "nonlinear_support_final_displacement"
            case.expect["states"] = {stop: "active" if x["stop_active"] else "inactive", fric: "sliding"}
            case.add("stop/uy", "m", x["stop_uy_mm"] / 1000, (slip, stop, None, "uy"))
            case.add("slip", "m", x["slip_mm"] / 1000, (slip, fric, None, "uz"))
            case.add("stop", "N", x["stop_reaction_n"], (FINAL, stop, None, "uy"))
            case.add("friction", "N", x["friction_n"], (FINAL, fric, None, "uz"))
            case.add("normal", "N", x["normal_n"], (NORMAL, fric))
            case.add("S130/Fy", "N", x["s130_fy_n"], (SUP, "support:S-130", "Fy"))
            case.add("SH140/Fz", "N", x["sh140_fz_n"], (SUP, "support:SH-140", "Fz"))
            case.add("anchor/Fy", "N", 0, (SUP, "support:S-100", "Fy"))
            case.add(
                "balance",
                "N",
                -v[1],
                lambda t: t.get("N", SUP, "support:S-130", "Fy") + t.get("N", FINAL, stop),
            )
            yield case
    if refs:
        raise ValueError(("missing demo readings", refs.keys()))


one = "support:one-way-S"
fric = "support:friction-S"
anchor = "support:anchor-A"


def extra(r, loads, coefficient):
    case = Case(NAMES[5], "special/" + r["id"][:10], r, "case:main", lookup(r))
    if coefficient == 0.9:
        assert loads == (0.5, -1.0)
        case.expect["states"] = {one: "active", fric: "sticking"}
        case.add("N", "N", 1, (SUP, one, "Fy"))
        case.add("T", "N", -0.5, (SUP, fric, "Fx"))
        for a in ("UX", "UY"):
            case.add(a, "m", 0, (displacement(a), "node:S"))
    elif coefficient == 0.795309008021:
        assert loads == (8000, -10000)
        case.expect["states"] = {one: "active", fric: "sticking"}
        case.add("N", "N", 207318599962000 / 20691869929, (SUP, one, "Fz"))
        case.add("T", "N", -164882350080000 / 20691869929, (SUP, fric, "Fx"))
        case.add("UX", "m", 0, (displacement("UX"), "node:S"))
    elif coefficient == 0:
        assert loads == (1024,)
        case.expect["states"] = {fric: "sliding", fric + "2": "sliding"}
        for sid in case.expect["states"]:
            case.add(sid, "N", 0, (SUP, sid, "Fx"))
        case.add("UX", "m", 1, (displacement("UX"), "node:S"))
    elif coefficient == 0.5:
        assert loads == (100, 50)
        case.expect["states"] = {one: "inactive", fric: "inactive"}
        for sid, k in ((one, "Fy"), (fric, "Fx")):
            case.add(sid, "N", 0, (SUP, sid, k))
        for key, x in zip(("Fx", "Fy"), loads):
            case.add(key, "N", -x, (SUP, anchor, key))
        if not all((t.get("m", displacement("UY"), "node:S") > 0 for t in case.rows)):
            raise ValueError("seat did not lift")
    else:
        raise ValueError("unmapped variant")
    return case


def one_way_cases(items):
    name = NAMES[5]
    refs = {
        tuple(((l["node"], l["component"], num(l["value"])) for l in c["primitive_loads"])): c
        for c in read(name)["cases"]
    }
    dense = [r for r in inventory() if r.get("reason") == "dense only" and name in r["packages"]]
    if len(dense) != 1:
        raise ValueError("changed dense-only population")
    for r in [*items, *dense]:
        m = model(r)
        (mu,) = [num(s["nonlinear"]["friction_coefficient"]) for s in m["supports"] if s["id"] == fric]
        loads = tuple(
            (
                (
                    l["target"]["node"].removeprefix("node:"),
                    "F" + l["direction"][-1].upper(),
                    num(l["magnitude"]),
                )
                for l in m["load_cases"][0]["primitive_loads"]
            )
        )
        if mu != 0.375:
            yield extra(r, tuple((x[-1] for x in loads)), mu)
            continue
        c = refs.pop(loads)
        case = Case(name, c["id"], r, "case:main", lookup(r) if r.get("group") else dense_pair(r))

        def states(pair):
            return {one: tag(pair["one-way S"]), fric: tag(pair["friction S"])}

        if isinstance(c["states"], dict):
            case.expect["states"] = states(c["states"])
        else:
            for k, combos in c["classification"].items():
                if k.startswith("pairs consistent"):
                    for pair in combos:
                        case.reading(states(pair))
        for node in ("B", "S"):
            for key in ("UX", "UY", "UZ", "RX", "RY", "RZ"):
                case.add(
                    node + "/" + key,
                    unit(key),
                    c["displacements"][node].get(key, 0),
                    (displacement(key), "node:" + node),
                )
        for key in ("FX", "FY", "FZ", "MX", "MY", "MZ"):
            case.add(
                "anchor/" + key,
                unit(key),
                c["reactions"]["anchor A"].get(key, 0),
                (SUP, anchor, key.capitalize()),
            )
        for label, sid, k in [("one-way S", one, "FZ"), ("friction S", fric, "FX")]:
            case.add(label, "N", c["reactions"][label][k], (SUP, sid, k.capitalize()))
        for pipe, i, j in [("riser", "A", "B"), ("run", "B", "S")]:
            for node, end in [(i, "end_i"), (j, "end_j")]:
                for key in ("FX", "FY", "FZ", "MX", "MY", "MZ"):
                    kind = "element_global_end_" + ("force" if key[0] == "F" else "moment") + "_v1"
                    case.add(
                        pipe + "/" + node + "/" + key,
                        unit(key),
                        c["member_end_actions"][pipe][node].get(key, 0),
                        (kind, pipe, key.capitalize(), end),
                    )
            case.add(
                pipe + "/axial",
                "N",
                c["member_axial_force_tension_positive"][pipe],
                ("element_local_axial_force", pipe, None, "end_j"),
            )
        normal = lambda rows: rows.get("N", NORMAL, fric)
        capacity = lambda rows: mu * normal(rows)
        tangential = lambda rows: rows.get("N", SUP, fric, "Fx")
        deciding = {
            "normal N (one-way reaction)": normal,
            "tangential T (friction reaction)": tangential,
            "mu*N": capacity,
            "one-way contact reaction (> 0)": (SUP, one, "Fz"),
            "one-way separation u_z(S) (> 0)": (displacement("UZ"), "node:S"),
            "stick margin mu*N - |T| (> 0)": lambda rows: capacity(rows) - abs(tangential(rows)),
            "slip u_x(S), sign = slide direction": (displacement("UX"), "node:S"),
        }
        for name_in_ref, x in c["deciding_quantities"].items():
            case.add(name_in_ref, x["unit"], x, deciding[name_in_ref])
        yield case
    if refs:
        raise ValueError(("missing contact oracle", refs.keys()))
