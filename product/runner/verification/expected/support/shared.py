"""Bind every authored route and starting tuple to one simultaneous support reading."""

from fractions import Fraction

from ..live import lookup
from .base import (
    FINAL,
    NAMES,
    NORMAL,
    SUP,
    Case,
    displacement,
    indexed,
    model,
    num,
    reaction,
    read,
    tag,
    unit,
)

NAME = NAMES[0]


def spec(c):
    return (
        tuple(
            (
                (
                    s["id"],
                    s.get("behavior", s.get("family")),
                    s["node"],
                    s.get("dof"),
                    num(s.get("gap")),
                    s.get("active_when"),
                    s.get("contact_when"),
                    s.get("closes_when"),
                    num(s.get("friction_coefficient")),
                    num(s.get("normal_reaction")),
                )
                for s in c["supports"]
            )
        ),
        tuple(((l["node"], l["component"], float(Fraction(l["exact"]))) for l in c["loads"])),
    )


def inputs(m):
    supports = []
    for s in m["supports"]:
        if s["family"] == "anchor":
            continue
        n = s.get("nonlinear", {})
        supports.append(
            (
                s["id"][8:],
                n.get("behavior", s["family"]),
                s["node"][5:],
                n.get("dof", s["restraints"][0] if s["family"] == "guide" else None),
                num(n.get("gap")),
                n.get("active_when"),
                n.get("contact_when"),
                n.get("closes_when"),
                num(n.get("friction_coefficient")),
                num(n.get("normal_reaction")),
            )
        )
    return (
        tuple(supports),
        tuple(
            (
                (l["target"]["node"][5:], "F" + l["direction"][-1].upper(), num(l["magnitude"]))
                for l in m["load_cases"][0]["primitive_loads"]
            )
        ),
    )


def start(m):
    return {s["id"][8:]: s["nonlinear"]["initial_state"] for s in m["supports"] if s.get("nonlinear")}


def signatures():
    j = read(NAME)
    expected = {}
    for c in j["cases"]:
        for s in c["starts"]["each"]:
            for route in (False, True):
                key = (spec(c), tuple(sorted(s.items())), route)
                indexed(key, expected)
                expected[key] = c
    return expected


def key(m):
    return (inputs(m), tuple(sorted(start(m).items())), bool(m.get("pressure_contract")))


def shared_case(r, c, envs):
    m = model(r)
    label = c["id"]
    case = Case(NAME, label, r, "case:main", envs)
    dof, node = c["shared_dof"].split(" at node ")
    d = c["expected"] if c["unique"] else c["determined"]
    for k, v in d["anchor_A"].items():
        case.add("anchor/" + k, unit(k), v, (SUP, "support:anchor-A", k.capitalize()))
    nonlinear = {s["id"]: s["dof"] for s in c["supports"] if "behavior" in s}

    def contributions(forces, states, reading):
        if set(forces) != set((s["id"] for s in c["supports"])):
            raise ValueError(("force population", label, forces))
        for sid, x in forces.items():
            name = "support:" + sid
            dim = x.get("dof", nonlinear.get(sid, dof))
            case.add(name + "/slot", "N", x, (SUP, name, reaction(dim)), reading)
            if sid in nonlinear:
                case.add(name + "/final", "N", x, (FINAL, name), reading)
        if set(states) - {"spring"} != nonlinear.keys():
            raise ValueError(("states", states, nonlinear))

    total = lambda rows: sum(
        (
            rows.get("N", SUP, "support:" + s["id"], reaction(dof))
            for s in c["supports"]
            if s.get("dof", s.get("stiffness", {}).get("dof")) == dof
        )
    )
    if c["unique"]:
        case.expect["states"] = {"support:" + i: tag(t) for i, t in d["states"].items() if i in nonlinear}
        for k, x in d["displacement"].items():
            case.add(k, "m", x, (displacement(k[:2]), "node:" + k[3:-1]))
        if "every displacement and rotation of the model" in d:
            for point in m["nodes"]:
                for axis in ["UX", "UY", "UZ", "RX", "RY", "RZ"]:
                    case.add(
                        "zero/" + point["id"] + "/" + axis, unit(axis), 0, (displacement(axis), point["id"])
                    )
        contributions(d["support_forces"], d["states"], None)
        for member, margins in d["margins"].items():
            name = "support:" + member
            record = next((s for s in c["supports"] if s["id"] == member))
            sense = (
                1
                if next(
                    (record[k] for k in ("closes_when", "active_when", "contact_when") if k in record),
                    "positive",
                ).startswith("positive")
                else -1
            )
            slip = lambda rows: rows.get("m", "nonlinear_support_final_displacement", name)
            force = lambda rows: rows.get("N", FINAL, name)
            for criterion, x in margins.items():
                if criterion.startswith("bearing force"):
                    calc = lambda rows: (-1 if record["behavior"] == "gap" else 1) * sense * force(rows)
                elif criterion.startswith("remaining clearance"):
                    calc = lambda rows: num(record["gap"]) - sense * slip(rows)
                elif criterion.startswith("separation"):
                    calc = lambda rows: sense * slip(rows)
                elif criterion.startswith("stick margin"):
                    normal = (
                        (lambda z: num(record["normal_reaction"]))
                        if "normal_reaction" in record
                        else lambda z: z.get("N", NORMAL, name)
                    )
                    calc = lambda rows: num(record["friction_coefficient"]) * normal(rows) - abs(force(rows))
                elif criterion.startswith("slip in"):
                    calc = lambda rows: (1 if d["states"][member] == "slide+" else -1) * slip(rows)
                else:
                    raise ValueError(("unrecognized deciding quantity", criterion))
                case.add(name + "/" + criterion, x["unit"], x, calc)
        applied = lambda dim: sum((num(x) for x in c["loads"] if x["component"] == dim))
        anchor = lambda rows, component: rows.get("N", SUP, "support:anchor-A", component)
        case.add(
            "residual",
            "N",
            d["equilibrium"]["residual"],
            lambda rows: applied(reaction(dof).upper()) + total(rows) + anchor(rows, reaction(dof)),
        )
        vertical = "vertical: weight + rest + anchor FZ"
        if vertical in d["equilibrium"]:
            case.add(
                "vertical equilibrium",
                "N",
                d["equilibrium"][vertical],
                lambda rows: (
                    applied("FZ")
                    + anchor(rows, "Fz")
                    + sum(
                        (
                            rows.get("N", SUP, "support:" + s["id"], "Fz")
                            for s in c["supports"]
                            if s.get("dof") == "UZ"
                        )
                    )
                ),
            )
        case.add("sum", "N", d["equilibrium"]["sum of the supports' own forces on the DOF"], total)
    else:
        case.add("shared displacement", "m", d["displacement"], (displacement(dof), "node:" + node))
        case.add("sum", "N", d["sum of the nonlinear supports' forces on the DOF"], total)
        for variants in c["admissible"].values():
            for variant in variants:
                reading = case.reading({"support:" + i: tag(t) for i, t in variant["states"].items()})
                contributions(variant["forces"], variant["states"], reading)
                case.add(
                    "reading/u", "m", variant["displacement"], (displacement(dof), "node:" + node), reading
                )
                if "sum of the rigid restraints' forces" in variant:
                    ids = [
                        i
                        for i, t in variant["states"].items()
                        if t in ("stick", "active") and nonlinear[i] == dof
                    ]
                    case.add(
                        "rigid/" + "/".join(ids),
                        "N",
                        variant["sum of the rigid restraints' forces"],
                        lambda rows: sum((rows.get("N", FINAL, "support:" + i) for i in ids)),
                        reading,
                    )
    return case


def cases(items):
    sig = signatures()
    for r in items:
        code = key(model(r))
        c = sig.pop(code)
        yield shared_case(r, c, lookup(r))
    if sig:
        raise ValueError(("unmatched starts", len(sig)))
