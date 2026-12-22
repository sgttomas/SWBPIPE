"""Two-stage snubber action and balance, from free cantilever flexibility."""
import json
from math import dist, fsum, hypot, pi


A, P = (1, 2, -1), (-2, 1, 3)
X, Y, Z = (1, 0, 0), (0, 1, 0), (0, 0, 1)
ZERO = (0, 0, 0)
L, E, OD, ID = 2, 2e11, .2, .16
area = pi * (OD**2 - ID**2) / 4
inertia = pi * (OD**4 - ID**4) / 64
axial, bending = E*area/L, 3*E*inertia/L**3
DEVICES = {
    "B": {"direction": (2, 3, 6), "N_per_m": "rigid"},
    "C": {"direction": (-3, 6, 2), "N_per_m": 2e6},
}
OFFSETS = {"B": (L, 0, 0), "C": (-L, 0, 0), "D": (0, L, 0),
           "E": (0, 0, L), "F": (0, -L, 0)}
CONTACTS = {"D": "gap", "E": "rest", "F": "friction"}
ORDINARY = {"B": (1700, -2450, 850), "C": (-1000, -850, -1300)}
OCCASIONAL = {"B": (750, 2000, -4000), "C": (1600, 3200, 1600)}


def add(*vectors):
    return tuple(map(fsum, zip(*vectors, strict=True)))


def times(k, v):
    return tuple(k*x for x in v)


def dot(a, b):
    return fsum(x*y for x, y in zip(a, b, strict=True))


def cross(a, b):
    x, y, z = a
    u, v, w = b
    return y*w-z*v, z*u-x*w, x*v-y*u


def unit(v):
    return times(1/hypot(*v), v)


def displacement(force):
    x, y, z = force
    return x/axial, y/bending, z/bending


def reaction(direction, stiffness, increment):
    n = unit(direction)
    flexibility = dot(n, displacement(n))
    compliance = 0 if stiffness == "rigid" else 1/stiffness
    return times(-dot(n, displacement(increment))/(flexibility + compliance), n)


def effect(actual, wrong, scale):
    assert any(abs(x-y) >= 100*(1e-4 + max(1e-6*abs(x), 1e-8*scale))
               for x, y in zip(actual, wrong, strict=True)), (actual, wrong)


def about(node, f):
    return cross(add(A, OFFSETS[node], times(-1, P)), f)


def case(marked, base_factor, pulse_factor):
    ordinary = {key: times(base_factor, v) for key, v in ORDINARY.items()}
    ordinary.update({key: times(200, unit(OFFSETS[key])) for key in CONTACTS})
    pulse = {key: times(pulse_factor, v) for key, v in OCCASIONAL.items()}
    sources, supports, states, movements = {}, {}, {}, {}
    for kind, loads in (("ordinary", ordinary), ("occasional", pulse)):
        for node, force in loads.items():
            sources[kind + "." + node] = dict(point_m=add(A, OFFSETS[node]), F_N=force,
                couple_Nm=ZERO, M_P_Nm=about(node, force), resisted=marked and kind == "occasional")
    for node in CONTACTS:
        # Positive outward axial force, no closure even on the first step.
        u = times(1/axial, ordinary[node])
        assert dot(u, OFFSETS[node]) > 0
        movements[node] = u
        states[node] = {"gap": "open", "rest": "lifted", "friction": "out of contact"}[CONTACTS[node]]
        supports[node] = dict(F_N=ZERO, couple_Nm=ZERO, M_P_Nm=ZERO)
    for node, device in DEVICES.items():
        k = device["N_per_m"]
        n = unit(device["direction"])
        e3 = unit(cross(n, Y))
        frame = n, cross(e3, n), e3
        r = reaction(device["direction"], k, pulse[node]) if marked else ZERO
        u = displacement(add(ordinary[node], pulse[node], r))
        start = displacement(ordinary[node])
        if marked:
            assert abs(dot(n, start)) > 1e-6
            extension = dot(n, add(u, times(-1, start)))
            assert abs(extension + (0 if k == "rigid" else dot(n, r)/k)) < 1e-15
        else:
            assert u == displacement(add(ordinary[node], pulse[node]))
        movements[node] = u
        states[node] = "acted" if marked else "did not act"
        supports[node] = dict(F_N=r, local_F_N=tuple(dot(e, r) for e in frame),
                              magnitude_N=hypot(*r), couple_Nm=ZERO, local_couple_Nm=ZERO,
                              M_P_Nm=about(node, r))
        if marked:
            supports[node]["start_m"] = start

    # Transfer the NET force of each loaded arm to its clamp, independently
    # of the list of applied actions and their reported points.
    net = {n: add(ordinary[n], pulse.get(n, ZERO), supports[n]["F_N"]) for n in OFFSETS}
    root = times(-1, add(*net.values()))
    couple = times(-1, add(*(cross(OFFSETS[n], f) for n, f in net.items())))
    supports["A"] = dict(F_N=root, couple_Nm=couple,
                         M_P_Nm=add(couple, cross(add(A, times(-1, P)), root)))
    sums = {}
    for field in ("F_N", "M_P_Nm"):
        applied = add(*(row[field] for row in sources.values()))
        total = add(*(row[field] for row in supports.values()))
        assert dist(applied, times(-1, total)) < 1e-9
        sums[field] = dict(applied=applied, support=total)
    assert set(states) == set(DEVICES) | set(CONTACTS)
    assert set(supports) == set(states) | {"A"}
    if marked:
        scale = max(1, *(hypot(*s["F_N"]) for s in supports.values()),
                    hypot(*sums["F_N"]["support"]), hypot(*sums["F_N"]["applied"]))
        moment_scale = max(*(hypot(*s["M_P_Nm"]) for s in supports.values()),
                           hypot(*couple), hypot(*sums["M_P_Nm"]["support"]))
        for node, device in DEVICES.items():
            r, m = supports[node]["F_N"], supports[node]["M_P_Nm"]
            d, k = device["direction"], device["N_per_m"]
            effect(r, ZERO, scale)
            effect(r, reaction(d, k, add(ordinary[node], pulse[node])), scale)
            effect(r, reaction(Z if node == "B" else Y, k, pulse[node]), scale)
            if k != "rigid":
                effect(r, reaction(d, "rigid", pulse[node]), scale)
            for factor in (-1, 0, 2):
                effect(m, times(factor, m), moment_scale)
            effect(m, cross(OFFSETS[node], r), moment_scale)
    return dict(marked=marked, sources=sources, supports=supports, states=states,
                movement_m=movements, sums=sums)


def export(obj):
    if isinstance(obj, dict):
        return {k: export(v) for k, v in obj.items()}
    if isinstance(obj, tuple):
        return list(map(export, obj))
    if isinstance(obj, float):
        return float(format(obj, ".13g")) if abs(obj) > 1e-12 else 0
    return obj


model = dict(fixed_A_m=A, offsets_from_A_m=OFFSETS, OD_m=OD, ID_m=ID, E_Pa=E, nu=.25,
             up="+Y", snubbers=DEVICES, contact=CONTACTS, normal_and_tangent_N_per_m=1e9,
             gap_m=.001, mu=.25, point_P_m=P)
cases = {"marked": case(True, 1, 1), "reverse": case(True, -2, -.5),
         "unmarked": case(False, 1, 1)}
assert cases["marked"]["movement_m"]["B"] != cases["unmarked"]["movement_m"]["B"]
with open("expected.json", "w", encoding="utf-8") as stream:
    json.dump(export(dict(model=model, cases=cases, subjects=["c", "i"],
                          basis="PRD CON-02, XYZ, support on pipe, right-handed moments")),
              stream, indent=2, allow_nan=False)
    stream.write("\n")
