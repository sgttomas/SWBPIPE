"""Signed combination, componentwise unsigned sums and named extrema."""
from fractions import Fraction
import json
from math import fsum, hypot, pi


ZERO = (0, 0, 0)
FRAME = ((.6, .8, 0), (-.8, .6, 0), (0, 0, 1))
L, E, NU, OD, ID = 2, 2e11, .25, .2, .16
# Tip forces and free couples. Same cantilever in all cases.
INPUTS = {
    "east": ((0, -20, -40), (5, 3, -20)),
    "west": ((-25, 10, -60), (-3, 21, 12)),
    "north": ((-18, -15, -100), (10, 8, 6)),
    "outside": ((300, -700, -450), (51, 17, 93)),
}
SUMS = {
    "difference": ("algebraic", {"east": 1, "west": -1}),
    "signed": ("algebraic", {"difference": 1.5, "west": -.75}),
    "absolute": ("absolute", {"difference": 1.5, "west": -.75}),
    "rss": ("rss", {"difference": 1.5, "west": -.75}),
}
ENVELOPES = {"pair": ["east", "west"], "named": ["pair", "north"],
             "with_sums": ["named", *SUMS]}


def scale(c, v):
    return tuple(c*x for x in v)


def add(*vs):
    return tuple(map(fsum, zip(*vs, strict=True)))


def dot(a, b):
    return fsum(x*y for x, y in zip(a, b, strict=True))


def cross(a, b):
    x, y, z = a
    u, v, w = b
    return y*w-z*v, z*u-x*w, x*v-y*u


def project(frame, vector):
    return tuple(dot(axis, vector) for axis in frame)


def expand(frame, values):
    return add(*(scale(x, axis) for x, axis in zip(values, frame, strict=True)))


def row(v):
    return (*v, hypot(*v))


def beam(force, couple):
    axis = FRAME[0]
    area = pi*(OD**2-ID**2)/4
    ei = E*pi*(OD**4-ID**4)/64
    axial = scale(dot(force, axis), axis)
    transverse = add(force, scale(-1, axial))
    root = add(couple, scale(L, cross(axis, force)))
    torque = scale(dot(couple, axis), axis)
    bending = add(couple, scale(-1, torque))
    motion = add(scale(L/(E*area), axial), scale(L**3/(3*ei), transverse),
                 scale(L**2/(2*ei), cross(couple, axis)))
    rotation = add(scale(L*(1+NU)/ei, torque), scale(L/ei, bending),
                   scale(L**2/(2*ei), cross(axis, force)))
    values = {"B.u_m": row(motion), "B.rotation_rad": row(rotation)}
    for location, f, m in (("AB.i", force, root), ("AB.j", force, couple),
                           ("anchor.A", scale(-1, force), scale(-1, root))):
        for kind, v in (("F_N", f), ("M_Nm", m)):
            values[f"{location}.XYZ.{kind}"] = row(v)
            values[f"{location}.local.{kind}"] = row(project(FRAME, v))
    return values


def combine(rows, method, factors):
    operation = {"algebraic": fsum, "absolute": lambda v: fsum(map(abs, v)),
                 "rss": lambda v: hypot(*v)}[method]
    values = {}
    for key in rows[next(iter(factors))]:
        v = [operation([k*rows[source][key][i] for source, k in factors.items()])
             for i in range(4)]
        values[key] = row(v[:3]) if method == "algebraic" else tuple(v)
    return values


def envelope(table, previous, names):
    result = {}
    for key in table[next(iter(table))]:
        pairs = []
        for i in range(4):
            candidates = []
            for name in names:
                if name in previous:
                    candidates.extend(previous[name][key]["pairs"][i])
                else:
                    candidates.append([table[name][key][i], name])
            pairs.append([fn(candidates, key=lambda item: item[0]) for fn in (min, max)])
        mixed = [len({pair[j][1] for pair in pairs[:3]}) > 1 for j in (0, 1)]
        result[key] = dict(pairs=pairs, mixed=mixed)
    return result


def different(x, y, largest):
    assert abs(x-y) > 1e-4 + max(abs(x)*1e-6, largest*1e-8), (x, y)


def check_rows(table):
    keys = {"B.u_m", "B.rotation_rad"}
    keys.update(f"{place}.{axes}.{kind}" for place in ("anchor.A", "AB.i", "AB.j")
                for axes in ("XYZ", "local") for kind in ("F_N", "M_Nm"))
    assert set(table) == set(INPUTS) | set(SUMS)
    for name, values in table.items():
        assert set(values) == keys, (name, keys ^ set(values))
        for key, vector in values.items():
            assert len(vector) == 4, (name, key)
    assert set(SUMS) == {"difference", "signed", "absolute", "rss"}
    assert set(ENVELOPES) == {"pair", "named", "with_sums"}


def beam_results():
    table = {case: beam(*loads) for case, loads in INPUTS.items()}
    force = "anchor.A.XYZ.F_N"
    for name, (method, factors) in SUMS.items():
        current = combine(table, method, factors)
        largest = max(v[-1] for k, v in current.items() if k.endswith("_N"))
        if method == "algebraic":
            wrong = fsum(k*table[s][force][3] for s, k in factors.items())
            different(current[force][3], wrong, largest)
        else:
            wrong = project(FRAME, current[force][:3])
            different(current["anchor.A.local.F_N"][1], wrong[1], largest)
            different(current[force][0], table["signed"][force][0], largest)
        table[name] = current
    different(table["rss"][force][0], table["absolute"][force][0], 1000)
    check_rows(table)
    env = {}
    flat = []
    for name, operands in ENVELOPES.items():
        env[name] = envelope(table, env, operands)
        flat.extend(s for s in operands if s in table)
        assert env[name] == envelope(table, {}, flat)
        assert all(len(v) == 4 for s in flat for v in table[s].values())
    named = env["named"][force]
    assert named["mixed"] == [True, True]
    x, y, z, _ = named["pairs"]
    assert x[0] == [0, "east"] and x[1][1] == "west" and z[1][1] == "north"
    assert sum(v[1] == "north" for pair in (x, y, z) for v in pair) == 1
    different(x[0][0], table["north"][force][0], 100)
    different(x[0][0], table["outside"][force][0], 100)
    return dict(inputs_F_N_M_Nm=INPUTS, frame=FRAME, L_m=L, E_Pa=E, nu=NU, OD_m=OD, ID_m=ID,
                operations=SUMS, operands=ENVELOPES, rows=table, envelopes=env)


def large():
    cases = {
        "adjacent": ([1 + 2.**-52, 1], [2**53, -(2**53)]),
        "cancelling": ([1, 1, 1], [2**53, 1, -(2**53)]),
    }
    rows = {}
    for name, (forces, factors) in cases.items():
        net = sum(Fraction(f)*k for f, k in zip(forces, factors, strict=True))
        different(float(net), 0, abs(net))
        rows[name] = dict(operands_Fx_N=forces, factors=factors, algebraic_Fx_N=int(net))
    return rows


def supplied():
    # Independently resolve the same original inputs as the contact and
    # snubber packages. No answers are loaded from another package.
    frame = (scale(1/7, (2, 3, 6)), scale(1/(7*40**.5), (-6, 40, -18)),
             scale(1/40**.5, (-6, 0, 2)))
    stiffness = 2*E*pi*(.1**2-.08**2)/(4*L) + 48*E*pi*(.1**4-.08**4)/(64*L**3)
    ratio = 1e9/(1e9+stiffness)
    contact = {}
    for name, (p, q, r) in {"slide": (-14000, 6000, -8000), "hold": (-10500, -500, 600)}.items():
        normal = -ratio*p
        traction = -min(ratio, .25*normal/hypot(q, r))
        contact[name] = {}
        for label, f in (("N", (normal, 0, 0)), ("T", (0, traction*q, traction*r))):
            contact[name][label+".local.F_N"] = row(f)
            contact[name][label+".XYZ.F_N"] = row(expand(frame, f))
    snubber = {}
    for name, factor in (("marked", 1), ("reverse", -.5)):
        snubber[name] = {}
        for node, d, k, pulse in (("B", (2, 3, 6), None, (750, 2000, -4000)),
                                  ("C", (-3, 6, 2), 2e6, (1600, 3200, 1600))):
            n = scale(1/7, d)
            a = 4*L/(E*pi*(OD**2-ID**2))
            b = 64*L**3/(3*E*pi*(OD**4-ID**4))
            projection = (n[0]*a, n[1]*b, n[2]*b)
            load = -factor*dot(projection, pulse)/(dot(n, projection) + (1/k if k else 0))
            snubber[name][node+".local.F_N"] = row((load, 0, 0))
            snubber[name][node+".XYZ.F_N"] = row(scale(load, n))
    results = {}
    for model, cases in (("contact", contact), ("snubber", snubber)):
        first, second = cases
        terms = {first: 1.5, second: -.75}
        for method in ("algebraic", "absolute", "rss"):
            cases[method] = combine(cases, method, terms)
            for key, v in cases[method].items():
                if ".XYZ." in key:
                    local = cases[method][key.replace("XYZ", "local")]
                    different(v[0], local[0], 1e5)
                    different(v[3], 2*v[3], 1e5)
        results[model] = dict(factors=terms, rows=cases,
                              envelope_operands=list(cases), envelope=envelope(cases, {}, cases))
    return results


def clean(x):
    if isinstance(x, dict):
        return {k: clean(v) for k, v in x.items()}
    if isinstance(x, (list, tuple)):
        return [clean(v) for v in x]
    if isinstance(x, float):
        return float(format(x, ".13g"))
    return x


def render(value, indent=""):
    if not isinstance(value, dict):
        return json.dumps(value, allow_nan=False)
    child = indent + "  "
    lines = [child + json.dumps(k) + ": " + render(v, child) for k, v in value.items()]
    return "{\n" + ",\n".join(lines) + "\n" + indent + "}"


data = dict(criterion="PRD CON-02", basis="nominal, support on pipe, right-hand moments",
            columns=["x", "y", "z", "magnitude"],
            beam=clean(beam_results()), supplied=clean(supplied()), large=large(),
            exclusions={f"springs.{case}.{kind}{index}": "left out"
                        for case, index in (("maintenance", 2), ("reversed", 1))
                        for kind in ("L", "C", "V")})
assert data["criterion"] == "PRD CON-02" and data["basis"] and len(data["columns"]) == 4
assert len(data["exclusions"]) == 6
with open("expected.json", "w", encoding="utf-8") as out:
    out.write(render(data))
    out.write("\n")
