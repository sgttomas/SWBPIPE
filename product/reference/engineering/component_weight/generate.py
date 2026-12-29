"""Straight pipe and an eccentric valve under weight or equivalent static loads."""
from fractions import Fraction as Q
import json

PI = Q("3.1415926535897932384626433832795028841971693993751")
LENGTH = {"AB": Q("2.25"), "BC": Q("0.60"), "CD": Q("1.75")}
R, WALL, MILL, INSULATION = Q(".13"), Q(".012"), Q(".0015"), Q(".075")
METAL, CONTENTS, COVER = 7810, 870, 130
E, NU = 197_000_000_000, Q(".28")
G = E / (2 * (1 + NU))
WEIGHT, SCALE = 2350, 3
OFFSET = (Q("-.175"), Q(".12"), Q(".125"))
GRAVITY = Q("9.79")
KX, KY, KZ = Q(".30"), Q(".35"), Q(".40")
LOADS = {
    "WEIGHT-NZ": (GRAVITY, (0, 0, -1)),
    "SEISMIC-X": (GRAVITY, (KX, 0, 0)),
    "SEISMIC-Y": (GRAVITY, (0, KY, 0)),
    "SEISMIC-Z": (GRAVITY, (0, 0, KZ)),
    "SEISMIC-XYZ": (GRAVITY, (KX, KY, KZ)),
    "SEISMIC-XYZ-G10": (10, (KX, KY, KZ)),
}
ZERO = (Q(0),) * 6
ACTION = "Fx_N Fy_N Fz_N Mx_Nm My_Nm Mz_Nm".split()
MOTION = "ux_m uy_m uz_m rx_rad ry_rad rz_rad".split()


def add(a, b):
    return tuple(x + y for x, y in zip(a, b, strict=True))


def transport(wrench, arm):
    """Refer a wrench to a point arm metres to the left."""
    x, y, z, t, my, mz = wrench
    return x, y, z, t, my - arm*z, mz + arm*y


def end_actions(q, valve, reaction_d):
    ends = {}
    right = reaction_d
    for member, length in reversed(LENGTH.items()):
        if member == "BC":
            right = add(right, valve)
        ends[member + ".j"] = right
        line = tuple(length*v for v in q[member]) + (0, 0, 0)
        right = add(transport(right, length), transport(line, length/2))
        ends[member + ".i"] = tuple(-v for v in right)
    return ends


def movements(q, ends, rigidities, scale):
    nodes = {"A": ZERO}
    for member, length in LENGTH.items():
        factor = scale if member == "BC" else 1
        ea, gj, ei = (r*factor for r in rigidities)
        u, v, w, rx, ry, rz = nodes[member[0]]
        x, y, z, torque, my, mz = ends[member + ".j"]
        a, b, c = q[member]

        def bend(shift, slope, moment, force, intensity):
            turn = (moment*length + force*length**2/2 + intensity*length**3/6) / ei
            drift = (moment*length**2/2 + force*length**3/3 + intensity*length**4/8) / ei
            return shift + length*slope + drift, slope + turn

        v, rz = bend(v, rz, mz, y, b)
        w, minus_ry = bend(w, -ry, -my, z, c)
        nodes[member[1]] = (u + (x*length + a*length**2/2)/ea, v, w,
                            rx + torque*length/gj, -minus_ry, rz)
    return nodes


def restrain(free, rigidities, scale):
    """Cancel each free displacement and rotation at D by end actions there."""
    ea, gj, ei = rigidities
    a, b, c = (Q(0),) * 3
    d = 0
    for member, length in reversed(LENGTH.items()):
        factor = scale if member == "BC" else 1
        a += length/factor
        b += ((d + length)**2 - d**2)/(2*factor)
        c += ((d + length)**3 - d**3)/(3*factor)
        d += length

    def pair(shift, slope):
        det = c*a - b*b
        return ei*(b*slope - a*shift)/det, ei*(b*shift - c*slope)/det

    u, v, w, rx, ry, rz = free
    y, mz = pair(v, rz)
    z, minus_my = pair(w, -ry)
    return -ea*u/a, y, z, -gj*rx/a, -minus_my, mz


def response(fixed, g, k, *, wall=WALL, bore=R-WALL+MILL, metal_wall=WALL,
             weight=WEIGHT, offset=OFFSET, scale=SCALE, body_load=False,
             metal=METAL, contents=CONTENTS, cover=COVER):
    area = PI*(R**2 - (R-wall)**2)
    inertia = PI*(R**4 - (R-wall)**4)/4
    rigidities = E*area, G*2*inertia, E*inertia
    mass = PI*(metal*(R**2 - (R-metal_wall)**2) + contents*bore**2
               + cover*((R+INSULATION)**2 - R**2))
    line = tuple(mass*g*i for i in k)
    q = {"AB": line, "BC": line if body_load else ZERO[:3], "CD": line}
    x, y, z = (weight*i for i in k)
    a, b, c = offset
    valve = (x, y, z, b*z - c*y, c*x - a*z, a*y - b*x)
    ends = end_actions(q, valve, ZERO)
    nodes = movements(q, ends, rigidities, scale)
    if fixed:
        reaction = restrain(nodes["D"], rigidities, scale)
        ends = end_actions(q, valve, reaction)
        nodes = movements(q, ends, rigidities, scale)
        assert nodes["D"] == ZERO

    expected = {}

    def record(place, quantities, values):
        for key, value in zip(quantities, values, strict=True):
            expected[place + "." + key] = float(value)

    for member in LENGTH:
        record("load." + member, ("qx_N_per_m", "qy_N_per_m", "qz_N_per_m"), q[member])
    record("load.C", ACTION, valve)
    applied = transport(valve, LENGTH["AB"] + LENGTH["BC"])
    station = 0
    for member, length in LENGTH.items():
        total = tuple(v*length for v in q[member]) + (0, 0, 0)
        applied = add(applied, transport(total, station + length/2))
        station += length
    record("resultant.A", ACTION, applied)
    assert add(add(applied, ends["AB.i"]), transport(ends["CD.j"], station)) == ZERO
    for node, motion in nodes.items():
        record("motion." + node, MOTION, motion)
    for end, actions in ends.items():
        record("end." + end, ACTION, actions)
    record("support.A", ACTION, ends["AB.i"])
    if fixed:
        record("support.D", ACTION, ends["CD.j"])
    return expected


def distinguish(answer, alternate, group):
    """Use the expected case scale of each kind, including all support components."""
    for key, value in answer.items():
        if not key.startswith(group + "."):
            continue
        unit = key.rsplit("_", 1)[1]
        floor = 1e-12 if unit in ("m", "rad") else 1e-4
        scale = max(abs(v) for name, v in answer.items()
                    if not name.endswith("_per_m") and name.endswith("_" + unit))
        if abs(value - alternate[key]) >= 100*(floor + max(1e-6*abs(value), 1e-8*scale)):
            return
    raise ValueError(f"no physical separation in {group}")


def controls(fixed, g, k, answer):
    for fault in (dict(wall=WALL-MILL), dict(scale=1)):
        distinguish(answer, response(fixed, g, k, **fault), "motion")
    for fault in (dict(metal_wall=WALL-MILL), dict(wall=WALL-MILL, metal_wall=WALL-MILL),
                  dict(bore=R-WALL),
                  dict(bore=R-WALL+MILL+Q(".0025")), dict(body_load=True),
                  dict(weight=0), dict(weight=2*WEIGHT), dict(offset=(0, 0, 0)),
                  dict(weight=0, body_load=True), dict(metal=0), dict(contents=0),
                  dict(cover=0)):
        alternate = response(fixed, g, k, **fault)
        for group in ("support", "end", "motion"):
            distinguish(answer, alternate, group)
    if g != GRAVITY:
        distinguish(answer, response(fixed, g, k, weight=WEIGHT*g/GRAVITY), "support")


basis = dict(rule="PRD CON-02", axes="model XYZ = local xyz",
             section="nominal mechanics and metal, mill deduction for contents",
             sign="support on pipe, node on member, right-handed moments and rotations")
model = dict(axis="+X", up="+Z", length_m=LENGTH, OD_m=2*R, nominal_wall_m=WALL,
             mill_tolerance_m=MILL, mechanical_wall="nominal", insulation_m=INSULATION,
             metal_kg_m3=METAL, contents_kg_m3=CONTENTS, insulation_kg_m3=COVER,
             E_Pa=E, nu=NU, bending="Euler-Bernoulli", pressure="absent",
             valve=dict(node="C", member="BC", role="mechanics_geometry_only",
                        weight_N=WEIGHT, offset_m=OFFSET, stiffness_scale=SCALE),
             flange_in_TWO=dict(node="B", member="AB", role="not_solver_consumed",
                                weight_N=640, offset_m=[.05, -.10, .075]))
cases = {}
for layout, fixed in (("CANT", False), ("FIXED", True)):
    for name, (g, k) in LOADS.items():
        answer = response(fixed, g, k)
        controls(fixed, g, k, answer)
        case = dict(anchors=["A", "D"] if fixed else ["A"], gravity_m_s2=g,
                    factors_XYZ=k, flange=False, expected=answer)
        prefix = f"SCW-{layout}-EX-"
        cases[prefix + name] = case
        if name in ("WEIGHT-NZ", "SEISMIC-XYZ"):
            cases[prefix + "TWO-" + name] = dict(case, flange=True)

with open("expected.json", "w", encoding="utf-8") as stream:
    json.dump(dict(basis=basis, model=model, cases=cases), stream,
              indent=2, default=float, allow_nan=False)
    stream.write("\n")
