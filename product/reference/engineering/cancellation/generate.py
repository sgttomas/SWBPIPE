"""DEL-02-04 (j). Exact load arithmetic followed by beam flexibility."""
from fractions import Fraction as Q
import json
from math import pi

L = 2
E = 200_000_000_000
D, t = .2, .02
I = pi * (D**4 - (D - 2*t)**4) / 64
EI = E * I
GROSS = 10**80
PIPE = dict(length_m=L, OD_m=D, wall_m=t, E_Pa=E, nu=.25, axis="+X",
            bending="Euler-Bernoulli", pressure_Pa=0, route="exact", up="+Y")
MODELS = {
    "tip": dict(pipe=PIPE, nodes_x_m={"A": 0, "B": L}, fixed=["A"]),
    "joint": dict(pipe=PIPE, nodes_x_m={"A": 0, "B": L, "C": 2*L},
                  fixed=["A", "C"], fixed_translations=["B"]),
}


def tip(terms):
    force = sum(terms)
    return {"B.Fy_N": force, "B.uy_m": force * L**3 / (3*EI),
            "B.rz_rad": force * L**2 / (2*EI),
            "A.Ry_N": -force, "A.Rz_Nm": -force * L}


def equivalent(q):
    # Integrals of the two translation and two rotation shape functions.
    half = Q(q * L, 2)
    end = Q(q * L**2, 12)
    return half, end, half, -end


def joint(terms):
    moment = sum(terms)
    rotation = float(moment) * L / (8*EI)
    # One half of M enters each equal member. Retain exact end actions
    # through the equilibrium check before rounding them for transport.
    results = {"B.Mz_Nm": float(moment), "B.rz_rad": rotation}
    ends = {}
    for span, near in (("AB", False), ("BC", True)):
        load = [sum(c) for c in zip(*(equivalent(q) for q in UNIFORM[span]))]
        shear = Q(3, 4*L) * moment
        stiffness = [shear, moment / (2 if near else 4),
                     -shear, moment / (4 if near else 2)]
        ends[span] = [s - f for s, f in zip(stiffness, load)]
        for label, value in zip(("i.Fy_N", "i.Mz_Nm", "j.Fy_N", "j.Mz_Nm"), ends[span]):
            results[span + "." + label] = float(value)
    left, right = ends["AB"], ends["BC"]
    assert left[3] + right[1] == moment
    results.update({"A.Ry_N": float(left[0]), "B.Ry_N": float(left[2] + right[0]),
                    "C.Ry_N": float(right[2]), "A.Rz_Nm": float(left[1]),
                    "C.Rz_Nm": float(right[3])})
    return results


UNIFORM = {member: [GROSS] * 3 for member in ("AB", "BC")}
cases = {}
for kind, solve in (("tip", tip), ("joint", joint)):
    if kind == "joint":
        # Integrate each load independently. The joint is j on AB and i on BC.
        plus = sum(equivalent(q)[1] for q in UNIFORM["BC"])
        minus = sum(equivalent(q)[3] for q in UNIFORM["AB"])
        assert plus == GROSS and minus == -GROSS
    else:
        plus, minus = GROSS, -GROSS
    for sign in (1, -1):
        original = [plus, sign, minus]
        reordered = [plus, minus, sign]
        answer = solve(original)
        assert solve(reordered) == answer == solve([Q(sign)])
        # The only compared rotation in either case is B.rz.
        theta = answer["B.rz_rad"]
        error = 1e-12 + max(1e-6 * abs(theta), 1e-8 * abs(theta))
        assert abs(theta - solve([plus, minus])["B.rz_rad"]) > error
        if kind == "joint":
            # Independent check by virtual work. Unit joint rotation makes
            # each span's end curvature magnitude 4/L and work 4EI theta/L.
            assert abs(2 * 4 * EI * theta / L - sign) < 1e-14
            disturbed = solve([plus + GROSS // 10**15, sign, minus])
            assert abs(theta - disturbed["B.rz_rad"]) > error
            actions = {"full_span_qy_N_per_m": {span: list(map(float, loads))
                                              for span, loads in UNIFORM.items()}, "B.Mz_Nm": sign}
            formation = {"AB.j.Mz_Nm": float(minus), "BC.i.Mz_Nm": float(plus)}
        else:
            assert abs(2 * EI * theta / L**2 - sign) < 1e-14
            actions = {"B.Fy_N": list(map(float, original))}
            formation = {}
        cases[f"{kind}.{sign:+d}"] = dict(model=kind, actions=actions,
            equivalent_joint_loads=formation, order=list(map(float, original)),
            cancelling_first=list(map(float, reordered)), expected=answer)

# Check the published input identities separately from their arithmetic.
for row in cases.values():
    assert row["model"] in MODELS and MODELS[row["model"]]["pipe"]["length_m"] == 2
    if row["model"] == "tip":
        assert row["actions"]["B.Fy_N"] == row["order"]
    else:
        assert row["actions"]["full_span_qy_N_per_m"] == {"AB": [1e80]*3, "BC": [1e80]*3}
        assert row["actions"]["B.Mz_Nm"] == row["order"][1]
    assert row["order"][::2] == [1e80, -1e80]
    assert abs(row["order"][1]) == 1
    assert all(key.endswith((".Fy_N", ".Mz_Nm", ".Ry_N", ".Rz_Nm", ".uy_m", ".rz_rad"))
               for key in row["expected"])
assert len(cases) == 4 and all(c["expected"]["B.rz_rad"] for c in cases.values())
with open("expected.json", "w", encoding="utf-8") as stream:
    json.dump({"models": MODELS, "cases": cases}, stream, indent=2, allow_nan=False)
    stream.write("\n")
