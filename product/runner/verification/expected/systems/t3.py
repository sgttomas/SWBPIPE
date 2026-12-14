"""Map T3 source rows to published results, distinct from the direct kernel RF benchmark."""

from decimal import Decimal, localcontext
from math import fsum, hypot

from .system_common import compare, one, quantity, require

TYPE = {
    "translation": "displacement",
    "rotation": "rotation",
    "extension": "displacement",
    "twist": "rotation",
    "force": "force",
    "moment": "moment",
}


def expected(case):
    rows = case["expected_represented" if case["basis"] == "represented" else "expected"]
    for key, value, cls, *_ in rows:
        kind = TYPE[cls.partition("@")[0]]
        small = (
            kind == "displacement"
            and case["units"]["length"] == "mm"
            or kind == "moment"
            and case["units"]["moment"] == "N*mm"
        )
        with localcontext() as ctx:
            ctx.prec = 90
            exact = Decimal(value).scaleb(-3 if small else 0)
        yield quantity(key, kind, exact)


def observation(e, case, model, key):
    token, entity, *tail = key.split(".")
    if token in ("u", "th"):
        return e.disp(case, entity, tail[0])
    if token == "R":
        dof = tail[0]
        return e.reaction(case, "rigid:" + entity, ("F" if dof[0] == "U" else "M") + dof[-1].lower())
    if token == "S":
        return e.reaction(case, "spring:" + entity + ":" + tail[0], tail[1].capitalize())
    if token in ("N", "T"):
        name = "axial_force" if token == "N" else "torsional_moment"
        return e.read(
            case, "element_local_" + name, entity, "force" if token == "N" else "moment", location="end_j"
        )
    if token == "Mb":
        location = {"i": "end_i", "j": "end_j", "mid": "midspan"}[tail[0]]
        return hypot(
            *(
                e.read(case, "element_local_bending_moment_" + axis, entity, "moment", location=location)
                for axis in "yz"
            )
        )
    require(token in ("tw", "ext"), key)
    member = one((p for p in model["pipe_segments"] if p["id"] == entity), key)
    nodes = {n["id"]: n["position"] for n in model["nodes"]}
    a, b = member["from"], member["to"]
    line = [nodes[b][axis] - nodes[a][axis] for axis in "xyz"]
    length = hypot(*line)
    diff = [
        e.disp(case, b, dof) - e.disp(case, a, dof)
        for dof in (("RX", "RY", "RZ") if token == "tw" else ("UX", "UY", "UZ"))
    ]
    return fsum(l * d for l, d in zip(line, diff)) / length


def cases(item, envs, table):
    m = item["request"]["model"]
    ident = m["project"]["id"].rsplit(":", 1)[1]
    reference = table[ident]
    rows = list(expected(reference))
    states = {s["id"]: "inactive" for s in m["supports"] if s.get("nonlinear")}
    require(set(states) <= {"support:kd5-open-gap"}, "unexpected nonlinear variant")
    for load in m["load_cases"]:
        case = load["id"]

        def reader(obs):
            return [
                obs.observed(r["id"], r["kind"], lambda source: observation(source, case, m, r["id"]))
                for r in rows
            ]

        yield compare(item, "t3_r1/" + ident, case, rows, reader, states, envs)


def control_reason(item):
    # Why: Five edited controls retain the source project ID despite having different loads.
    m = item["request"]["model"]
    loads = m["load_cases"]
    if len(loads) != 1:
        return
    case = loads[0]
    if case["id"] == "case:weight":
        require(
            m["project"]["id"] == "invented:t3-s11f:RF-CANCEL-UDL-W1e8"
            and len(case["primitive_loads"]) == 2
            and all(
                l["id"].startswith("load:self-weight:") and l["magnitude"]["value"] < 0
                for l in case["primitive_loads"]
            ),
            item["id"],
        )
        return "d5_mass_product_tests.rs:427–467 generated weight only; no R1 UDL or moment input"
    if any(l["id"] == "load:f1a:w" for l in case["primitive_loads"]):
        require(any(l["id"].startswith("load:f1a:cancel:") for l in case["primitive_loads"]), item["id"])
        return "f1a_tests.rs:300–330 adds a large uniform load and nodal cancellation noise"
    if m["project"]["id"] == "invented:t3-s11f:RF-CANCEL-UDL-W1e8" and len(m["pipe_segments"]) == 3:
        require(
            any(p["id"] == "C" for p in m["pipe_segments"])
            and any(
                l["id"] == "load:tip" and l["magnitude"]["value"] == 2e-6 for l in case["primitive_loads"]
            ),
            item["id"],
        )
        return "f1a_tests.rs:680–721 adds a third member and a tip force"
