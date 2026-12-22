"""Point force on a cantilever with and without shear flexibility."""
import json
from math import pi

L, a, P = 2, .75, -1200
R, b, E = .10, .08, 200e9
I = pi * (R**4 - b**4) / 4
G = E / 2
inverse_area = pi / (8*I**2) * (
    -(R**6 - b**6)/6 + 3*(R**2 + b**2)*(R**4 - b**4)/4
    + 3*R**2*b**2*(R**2 - b**2)/2)
compliance = inverse_area / G


def response(p, station, shear):
    theta = p * station**2 / (2*E*I)
    shift = p * station**3 / (3*E*I) + p * station * shear
    return {
        "A.uy_m": 0, "A.rz_rad": 0,
        "B.uy_m": shift + theta * (L - station), "B.rz_rad": theta,
        "A.Ry_N": -p, "A.Rz_Nm": -station*p,
        "applied.Fy_N": p, "applied.Mz_about_A_Nm": station*p,
        "AB.A+.Fy_N": p, "AB.A+.Mz_Nm": station*p,
        "AB.B-.Fy_N": 0, "AB.B-.Mz_Nm": 0,
        "AB.load-.Fy_N": p, "AB.load-.Mz_Nm": 0,
        "AB.load+.Fy_N": 0, "AB.load+.Mz_Nm": 0,
    }


def control(answer, alternate, key, floor):
    x = answer[key]
    scale = max(abs(v) for k, v in answer.items() if k.endswith("_" + key.split("_")[-1]))
    assert abs(x - alternate[key]) >= 100 * (floor + max(abs(x)*1e-6, scale*1e-8)), key


models, cases = {}, {}
for theory, shear in (("Euler-Bernoulli", 0), ("Timoshenko", compliance)):
    models[theory] = dict(axis="+X", A_m=[0, 0, 0], B_m=[L, 0, 0], fixed="A",
                          up="+Y", E_Pa=E, nu=0, OD_m=2*R, bore_m=2*b, route="exact",
                          pressure_Pa=0, bending=theory)
    answer = response(P, a, shear)
    assert 0 < a < L and answer["AB.load-.Fy_N"] - answer["AB.load+.Fy_N"] == P
    assert answer["A.Rz_Nm"] + answer["AB.A+.Mz_Nm"] == 0
    assert answer["A.Ry_N"] + answer["applied.Fy_N"] == 0
    assert all(key.endswith(("_N", "_Nm", "_rad", "_m")) for key in answer)
    for p, x in ((0, a), (P, 0), (P, L)):
        alt = response(p, x, shear)
        control(answer, alt, "B.uy_m", 1e-12)
        control(answer, alt, "A.Rz_Nm", 1e-4)
    if shear:
        control(answer, response(P, a, 0), "B.uy_m", 1e-12)
    cases[theory] = dict(model=theory, source="point", member="AB", x_from_A_m=a,
                         Fy_N=P, free_couple_Nm=[0, 0, 0], expected=answer)

assert set(cases) == {"Euler-Bernoulli", "Timoshenko"}
basis = dict(rule="PRD CON-02", axes="model XYZ", section="nominal",
             sign="forces on pipe, right-handed moments and rotations",
             member_sign="right acts on left, minus and plus denote limits from smaller and larger x")
with open("expected.json", "w", encoding="utf-8") as stream:
    json.dump(dict(basis=basis, models=models, cases=cases), stream, indent=2, allow_nan=False)
    stream.write("\n")
