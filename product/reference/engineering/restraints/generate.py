"""DEL-02-03(i). Tip flexibility and rigid-body equilibrium, in SI."""

import json
import math
from fractions import Fraction


X, Y, Z = ((1, 0, 0), (0, 1, 0), (0, 0, 1))
ZERO = (0, 0, 0)
A, B = (2, -3, 6), (6, 2, -3)
LOAD = (200, 450, -800)
L, E, OD, ID = 1, 1e11, .1, .08
KA = E * math.pi * (OD**2 - ID**2) / (4 * L)
KB = 3 * E * math.pi * (OD**4 - ID**4) / (64 * L**3)
K = (KA, KB, KB)
TIPS = {
    "anchor": [{"kind": "anchor", "direction": A}],
    "guide": [{"kind": "guide", "direction": A}],
    "stop": [{"kind": "stop", "direction": A}],
    "linear": [{"kind": "linear", "direction": A, "rate_N_m": 1e6}],
    "variable": [{"kind": "variable", "direction": A, "rate_N_m": 1e6, "cold_N": 250}],
    "constant": [{"kind": "constant", "direction": A, "cold_N": 250}],
    "gap": [{"kind": "gap", "direction": A, "rate_N_m": 1e6, "clearance_m": .0002}],
    "rest": [{"kind": "rest", "direction": A, "rate_N_m": 1e6}],
    "friction": [{"kind": "friction", "direction": A, "rate_N_m": 1e6,
                  "tangent_N_m": 5e5, "mu": .5}],
    "pair": [{"kind": "stop", "direction": A}, {"kind": "stop", "direction": B}],
    "imposed": [{"kind": "stop", "direction": A, "motion_m": -.0002}],
    "prescribed": [{"kind": "stop", "direction": A},
                   {"kind": "prescribed", "direction": X, "motion_m": .00002}],
    "unmarked": [{"kind": "snubber", "direction": A, "marked": False}],
}
CONTACT = {"gap": ("open", "closed"), "rest": ("lifted", "resting"),
           "friction": ("out_of_contact", "holding")}


def require(condition, message):
    if not condition:
        raise ValueError(message)


def add(*vectors):
    return tuple(map(math.fsum, zip(*vectors, strict=True)))


def mul(c, v):
    return tuple(c * a for a in v)


def dot(a, b):
    return math.fsum(x*y for x, y in zip(a, b, strict=True))


def cross(a, b):
    x, y, z = a
    i, j, k = b
    return (y*k-z*j, z*i-x*k, x*j-y*i)


def unit(v):
    return mul(1 / math.hypot(*v), v)


def local(n, v):
    e3 = unit(cross(n, Y))
    axes = n, cross(e3, n), e3
    parts = tuple(dot(e, v) for e in axes)
    back = add(*(mul(t, e) for t, e in zip(parts, axes, strict=True)))
    require(math.dist(back, v) < 1e-9, "support frame")
    return parts


def movement(p, rate=0):
    return tuple(f / (k + rate) for f, k in zip(p, K, strict=True))


def stops(records):
    """Apply one or two unit-load flexibilities to satisfy exact tip constraints."""
    axes = [unit(r["direction"]) for r in records]
    rhs = [r.get("motion_m", 0) - dot(n, movement(LOAD))
           for n, r in zip(axes, records, strict=True)]
    a = dot(axes[0], movement(axes[0]))
    if len(records) == 1:
        return [mul(rhs[0]/a, axes[0])]
    b = dot(axes[0], movement(axes[1]))
    c = dot(axes[1], movement(axes[1]))
    det = a*c - b*b
    h, j = rhs
    return [mul((c*h-b*j)/det, axes[0]), mul((a*j-b*h)/det, axes[1])]


def flexible(r, n):
    """Normal spring or preload with optional tangential elastic stick."""
    kn, kt = r.get("rate_N_m", 0), r.get("tangent_N_m", 0)
    shift = r.get("clearance_m", 0)
    cold = r.get("cold_N", 0)
    alpha = dot(n, movement(n, kt))
    un = (dot(n, movement(LOAD, kt)) + alpha*(cold-kn*shift)) / (1 + alpha*(kn-kt))
    normal = cold - kn*(un + shift)
    u = movement(add(LOAD, mul(normal + kt*un, n)), kt)
    tangent = mul(-kt, add(u, mul(-un, n)))
    if r["kind"] in CONTACT:
        require(normal > 0, "expected compression")
        if kt:
            require(0 < math.hypot(*tangent) < r["mu"]*normal, "outside stick cone")
    return add(mul(normal, n), tangent)


def resolve(records):
    if not records:
        return []
    r = records[0]
    n = unit(r["direction"])
    kind = r["kind"]
    if kind == "anchor":
        return [mul(-1, LOAD)]
    if kind == "guide":
        kn = tuple(k*t for k, t in zip(K, n, strict=True))
        return [add(mul(dot(n, LOAD)/dot(n, kn), kn), mul(-1, LOAD))]
    if kind in ("stop", "prescribed"):
        return stops(records)
    if kind == "snubber":
        require(r["marked"] is False, "only the unmarked case here")
        return [ZERO]
    return [flexible(r, n)]


def auxiliary():
    """The other three arms see outward axial loads and no closing action."""
    result = {}
    for label, kind, axis, load in (("C", "rest", Y, 90), ("D", "gap", (-1, 0, 0), 140),
                                    ("E", "friction", Z, 240)):
        u = mul(load/KA, axis)
        require(dot(u, axis) > 0, label)
        result[label] = {"kind": kind, "axis": axis, "applied_N": mul(load, axis),
                         "u_m": u, "rotation_rad": ZERO, "reaction_N": ZERO,
                         "state": CONTACT[kind][0]}
    return result


def tip(records, torque=0):
    reactions = resolve(records)
    net = add(LOAD, *reactions)
    u = movement(net)
    twist = 0 if records and records[0]["kind"] == "anchor" else torque
    # J = 2 I and G = E / (2(1+nu)), nu = 0.25.
    rotation = add(mul(1.5/L, cross(X, u)), mul(3.75*twist/(KB*L**2), X))
    rows = {}
    for i, (r, force) in enumerate(zip(records, reactions, strict=True)):
        kind = r["kind"]
        n = unit(r["direction"])
        moment = mul(twist - torque, X)
        # Respect exact free directions rather than publishing roundoff as a load.
        f1, f2, f3 = local(n, force)
        if kind == "guide":
            f1 = 0
        elif kind not in ("anchor", "friction"):
            require(abs(f2) + abs(f3) < 1e-9, kind + " force off axis")
            f2 = f3 = 0
        row = {"input": r, "reaction_N": force, "local_N": (f1, f2, f3),
               "moment_Nm": moment, "local_Nm": local(n, moment)}
        if kind in CONTACT:
            row["state"] = CONTACT[kind][1]
        if kind == "snubber":
            row["acted"] = False
        if kind in ("stop", "prescribed"):
            require(abs(dot(n, u) - r.get("motion_m", 0)) < 1e-14, kind)
            require(math.hypot(*force) > 0, "missing constraint force")
        if kind == "guide":
            require(math.hypot(*cross(n, u)) < 1e-14 and abs(dot(n, force)) < 1e-9, kind)
        rows[f"B{i+1}"] = row
    return {"applied_Nm": mul(torque, X), "u_m": u, "rotation_rad": rotation, "supports": rows,
            "O_reaction_N": mul(-1, add(net, *(s["applied_N"] for s in auxiliary().values()))),
            "O_moment_Nm": add(mul(-L, cross(X, net)), mul(-twist, X))}


def distinguish(name, ref, changed):
    # All compared translations of this case, including the other three arms.
    peak = max(abs(x) for row in (ref, *auxiliary().values()) for x in row["u_m"])
    require(any(abs(v-w) >= 100*(1e-12 + max(1e-6*abs(v), 1e-8*peak))
                for v, w in zip(ref["u_m"], changed["u_m"], strict=True)), name)


def mixed():
    result = {}
    for name, supports in TIPS.items():
        torque = 5 if name == "anchor" else 0
        ref = tip(supports, torque)
        for i, r in enumerate(supports):
            others = supports[:i] + supports[i+1:]
            if r["kind"] != "prescribed":
                d = r["direction"]
                peak = max(map(abs, d))
                axis = tuple(int(x/peak) for x in d)
                require(all(d) and dot(axis, axis) == 1, name)
            if name == "unmarked":
                require(ref["u_m"] == tip(others, torque)["u_m"] and
                        ref["supports"]["B1"]["reaction_N"] == ZERO, name)
                continue
            distinguish(name + " removed", ref, tip(others, torque))
            if "motion_m" in r:
                fixed = [dict(s, motion_m=0) if s is r else s for s in supports]
                distinguish(name + " omitted motion", ref, tip(fixed))
            if r["kind"] == "prescribed":
                continue
            aligned = tip([dict(s, direction=axis) if s is r else s for s in supports], torque)
            if name == "anchor":
                require(ref["u_m"] == aligned["u_m"] == ZERO and
                        ref["supports"]["B1"]["local_Nm"] !=
                        aligned["supports"]["B1"]["local_Nm"], name)
            else:
                distinguish(name + " aligned", ref, aligned)
        result[name] = ref
    return result


def direction_cases():
    # The four authored directions in skew_restraints direction_policy.
    largest = float.fromhex("0x1.fffffffffffffp+1023")
    cases = {
        "range_subnormal_component": ((1, 2.**-1023, 0), 1024, (0, 0, 450)),
        "range_scaled_underflow": ((2.**1000, 2.**-30, 0), 2.**-990, (0, 0, 450)),
        "range_max_finite": ((largest, 1, 0), 2.**-1014, (0, 0, 450)),
        "range_tiny_third": ((3, 4, 2.**-1074), 256, (400, -300, 0)),
    }
    result = {}
    for name, (d, scale, tangential) in cases.items():
        # A transverse pair perpendicular to d or axial force orthogonal to d.
        # Assemble original applied force exactly, then solve for support force.
        axis = tuple(map(Fraction, d))
        p = tuple(t - Fraction(scale)*a for t, a in zip(tangential, axis, strict=True))
        flex = tuple(Fraction(1, 1)/k for k in map(Fraction, (KB, KB, KA)))
        def work(f):
            return sum(i*j*c for i, j, c in zip(axis, f, flex, strict=True))
        multiplier = -work(p)/work(axis)
        force = mul(multiplier, axis)
        require(all(Fraction(float(t)) == t for t in (*p, *force)), name)
        net = add(p, force)
        require(net == tangential and work(map(Fraction, net)) == 0, name)
        u = tuple(f/k for f, k in zip(net, (KB, KB, KA), strict=True))
        result[name] = {"direction": d, "applied_N": tuple(map(float, p)),
                        "u_m": u, "rotation_rad": mul(1.5/L, cross(Z, u)),
                        "reaction_N": tuple(map(float, force)),
                        "local_N": (math.hypot(*force), 0, 0),
                        "O_reaction_N": mul(-1, net), "O_moment_Nm": mul(-L, cross(Z, net))}
    return result


def overflow():
    # Two opposing arms. Each tip has two bilateral stops and two axial loads.
    # Summing the axial loads at either tip in binary64 would produce infinity.
    p = 2.**1023
    require(math.isfinite(p) and math.isinf(p + p), "formation should overflow")
    result = {}
    for label, sign in (("B", 1), ("C", -1)):
        total = sign*2*int(p)
        supports = {}
        for tag, side in (("plus", 1), ("minus", -1)):
            direction = (2, side, 0)
            reaction = mul(-total//4, direction)
            supports[tag] = {"direction": direction, "reaction_N": tuple(map(float, reaction)),
                             "local_N": (-sign*math.hypot(*reaction), 0, 0)}
        for i, target in enumerate((-total, 0, 0)):
            require(sum(int(s["reaction_N"][i]) for s in supports.values()) == target,
                    f"force split at {label}")
        transverse = (0, 0, 600)
        u = mul(1/KB, transverse)
        result[label] = {"axial_actions_N": [mul(sign*p, X)]*2, "transverse_N": transverse,
                         "supports": supports, "u_m": u,
                         "rotation_rad": mul(1.5/L, cross(mul(sign, X), u))}
    result["O_reaction_N"] = mul(-2, transverse)
    result["O_moment_Nm"] = ZERO
    return result


def vector(value, label):
    require(len(value) == 3 and all(math.isfinite(x) for x in value), label)


def validate(data):
    require(data["case"] == "static" and data["rule"] == "CON-02"
            and data["axes"] == "XYZ, local e1 e2 e3"
            and data["action"] == "support on pipe", "quantity identification")
    required = {"anchor", "guide", "stop", "linear", "variable", "constant",
                "gap", "rest", "friction", "pair", "imposed", "prescribed", "unmarked"}
    require(set(data["mixed"]) == required, "mixed model population")
    for node, kind in (("C", "rest"), ("D", "gap"), ("E", "friction")):
        row = data["arms"].get(node, {})
        require(row.get("kind") == kind and row.get("state") == CONTACT[kind][0], node)
        for key in ("u_m", "rotation_rad", "reaction_N"):
            vector(row.get(key, ()), node + key)
    for name, row in data["mixed"].items():
        if name in ("pair", "imposed", "prescribed"):
            require(TIPS[name][0]["kind"] == "stop", name)
            if name == "imposed":
                require(TIPS[name][0]["motion_m"] != 0, name)
            elif name == "pair":
                require(TIPS[name][1]["kind"] == "stop", name)
            else:
                require(TIPS[name][1]["kind"] == "prescribed" and TIPS[name][1]["motion_m"] != 0, name)
        else:
            require(TIPS[name][0]["kind"] == ("snubber" if name == "unmarked" else name), name)
        for key in ("u_m", "rotation_rad", "O_reaction_N", "O_moment_Nm"):
            vector(row.get(key, ()), name + key)
        labels = {"B1", "B2"} if name in ("pair", "prescribed") else {"B1"}
        require(set(row.get("supports", {})) == labels, name + " " + str(sorted(labels)))
        for i, r in enumerate(TIPS[name]):
            label = f"B{i+1}"
            support = row["supports"][label]
            require(support["input"] == r, name + label)
            for key in ("reaction_N", "local_N", "moment_Nm", "local_Nm"):
                vector(support.get(key, ()), name + label + key)
            if r["kind"] in CONTACT:
                require(support.get("state") == CONTACT[r["kind"]][1], name + label)
            if r["kind"] == "snubber":
                require(support.get("acted") is False, name + label)
    require(set(data["range"]) == {"range_subnormal_component", "range_scaled_underflow",
                                    "range_max_finite", "range_tiny_third"}, "range population")
    for name, row in data["range"].items():
        for key in ("u_m", "rotation_rad", "reaction_N", "local_N", "O_reaction_N", "O_moment_Nm"):
            vector(row.get(key, ()), name + key)
    for node in ("B", "C"):
        row = data["overflow"][node]
        for key in ("u_m", "rotation_rad"):
            vector(row.get(key, ()), node + key)
        for tag in ("plus", "minus"):
            for key in ("reaction_N", "local_N"):
                vector(row["supports"][tag].get(key, ()), node + tag + key)
    for key in ("O_reaction_N", "O_moment_Nm"):
        vector(data["overflow"].get(key, ()), "overflow " + key)


def rounded(x):
    if isinstance(x, dict):
        return {k: v if k in ("direction", "applied_N", "input") else rounded(v)
                for k, v in x.items()}
    if isinstance(x, (tuple, list)):
        return [rounded(v) for v in x]
    # Preserve the exact binary64 range inputs, including the largest finite value.
    if isinstance(x, float) and 1e-100 < abs(x) < 1e10:
        return float(f"{x:.13g}")
    return x


def generate():
    data = {"subjects": ["i"], "case": "static", "rule": "CON-02", "axes": "XYZ, local e1 e2 e3",
            "action": "support on pipe", "up": Y,
            "pipe": {"length_m": L, "E_Pa": E, "nu": .25, "OD_m": OD, "ID_m": ID},
            "mixed_B_applied_N": LOAD, "arms": auxiliary(), "mixed": mixed(),
            "range": direction_cases(), "overflow": overflow()}
    validate(data)
    with open("expected.json", "w", encoding="utf-8") as stream:
        json.dump(rounded(data), stream, indent=2, allow_nan=False)
        stream.write("\n")


if __name__ == "__main__":
    generate()
