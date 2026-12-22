"""Independent contact equilibria and support-axis projections, in SI."""

import json
from math import fsum, isclose, isfinite, pi, sqrt


X, Y, Z = XYZ = ((1, 0, 0), (0, 1, 0), (0, 0, 1))
ZERO = (0, 0, 0)
DIRECTION = (2, 3, 6)
P = (1, 1, -2)
C = (1, 2, 3)
L, E, OD, ID = 2, 200e9, .10, .08
AREA = pi * (OD**2 - ID**2) / 4
INERTIA = pi * (OD**4 - ID**4) / 64
AXIAL = E * AREA / L
FLEXURAL = 3 * E * INERTIA / L**3
HUB = 2 * AXIAL + 4 * (12 * E * INERTIA / L**3)
K, MU = 1e9, .25


def require(ok, what):
    if not ok:
        raise ValueError(what)


def times(s, a):
    return tuple(s * x for x in a)


def add(*vectors):
    return tuple(map(fsum, zip(*vectors, strict=True)))


def sub(a, b):
    return add(a, times(-1, b))


def dot(a, b):
    return fsum(x * y for x, y in zip(a, b, strict=True))


def length(v):
    return sqrt(dot(v, v))


def unit(v):
    return times(1 / length(v), v)


def cross(a, b):
    x, y, z = a
    u, v, w = b
    return y*w - z*v, z*u - x*w, x*v - y*u


def frame(direction, up):
    first = unit(direction)
    ref = up if length(cross(first, up)) else next(a for a in XYZ if dot(a, up) == 0)
    second = unit(sub(ref, times(dot(first, ref), first)))
    return first, second, cross(first, second)


def project(basis, vector):
    return tuple(dot(a, vector) for a in basis)


def expand(basis, components):
    return add(*(times(c, a) for a, c in zip(basis, components, strict=True)))


def same(a, b):
    return all(isclose(x, y, rel_tol=1e-12, abs_tol=1e-10)
               for x, y in zip(a, b, strict=True))


def vector_row(basis, v):
    local = project(basis, v)
    require(same(expand(basis, local), v), ("reconstruction", v))
    return dict(model=v, local=local, magnitude=length(v))


def reaction(at, axes, force, couple=ZERO):
    return dict(force_N=vector_row(axes, force),
                couple_Nm=vector_row(axes, couple),
                about_P_Nm=vector_row(axes, add(cross(sub(at, P), force), couple)))


def distinguish(name, original, variant, kind="force_N", axes="model"):
    """PRD CON-02 separation against the original case's full kind scale."""
    group = ("force_N",) if kind == "force_N" else ("couple_Nm", "about_P_Nm")
    rows = original["supports"]
    largest = max(r[q]["magnitude"] for r in rows.values() for q in group)
    for support, row in rows.items():
        left = row[kind][axes]
        right = variant[support]
        for a, b in zip(left, right, strict=True):
            if abs(a - b) >= 100 * (1e-4 + max(1e-6 * abs(a), 1e-8 * largest)):
                return
    raise ValueError(f"{name} indistinguishable")


def contact(force, direction, gap, split=False):
    """Solve a scalar normal equilibrium and a radial tangent return at C."""
    basis = frame(direction, Y)
    n, b, c = basis
    fn, f2, f3 = project(basis, force)
    normal = max(0, -fn - HUB * gap) * K / (K + HUB)
    support = "G" if gap else "N"
    forces = {support: times(normal, n)}
    if gap:
        states = {support: "closed" if normal else "open"}
    else:
        states = {support: "resting" if normal else "lifted off"}
    if not gap:
        trial = times(-K / (K + HUB), (f2, f3))
        cap = MU * normal
        if split:
            friction = tuple(max(-cap, min(t, cap)) for t in trial)
        elif length(trial) > cap:
            friction = times(cap, unit(trial))
        else:
            friction = trial
        forces["T"] = expand((b, c), friction)
        states["T"] = ("out of contact" if not normal else
                       "sliding" if length(trial) > cap else "holding")
    u = times(1 / HUB, add(force, *forces.values()))
    require(isclose(normal, K * max(0, -dot(n, u) - gap), abs_tol=1e-8), support)
    if not gap and not split:
        ut = sub(u, times(dot(u, n), n))
        traction = times(-K, ut) if K * length(ut) <= cap else times(-cap, unit(ut))
        require(same(forces["T"], traction), "friction law")
    return dict(states=states, movement_m={"C": u},
                supports={s: reaction(C, basis, v) for s, v in forces.items()})


def inclined(gap):
    # The applied vectors are fixed in model axes even in the control runs.
    components = ({"close": (-14000, 1000, 800), "clear": (-1000, 500, -300)}
                  if gap else {"slide": (-14000, 6000, -8000),
                               "hold": (-10500, -500, 600), "lift": (6000, 2000, 3000)})
    basis = frame(DIRECTION, Y)
    loads = {name: expand(basis, f) for name, f in components.items()}
    model = dict(up=Y, hub_m=C, arm_directions=XYZ + tuple(times(-1, a) for a in XYZ),
                 direction=DIRECTION, clearance_m=gap, force_N=loads,
                 supports={"G": "gap"} if gap else {"N": "rest", "T": "friction from N"})
    if not gap:
        model["friction_on"] = True
    cases = {name: contact(f, DIRECTION, gap) for name, f in loads.items()}
    name = "close" if gap else "slide"
    base = cases[name]
    nearest = max(XYZ, key=lambda a: dot(a, DIRECTION))
    require(sum(dot(a, DIRECTION) == dot(nearest, DIRECTION) for a in XYZ) == 1,
            "unique nearest axis")
    aligned = contact(loads[name], nearest, gap)
    require(all(DIRECTION), "inclination")
    for s in model["supports"]:
        compare_force("inclination " + s, base, s, aligned)
    if not gap:
        split = contact(loads[name], DIRECTION, gap, split=True)
        compare_force("separate limits", base, "T", split)
        require(base["states"]["T"] == "sliding" and
                all(abs(x) > 1 for x in base["supports"]["T"]["force_N"]["local"][1:]),
                "two tangents in sliding contact")
    return model, cases


def compare_force(name, base, target, variant):
    rows = dict(base["supports"])
    rows[target] = variant["supports"][target]
    distinguish(name, base, {s: r["force_N"]["model"] for s, r in rows.items()})


def confined():
    """Two independent cantilever tips share a fixed root at the origin."""
    tips = {"A": times(L, X), "B": times(-L, X)}
    loaded = {"A": (3000, -5200, 820), "B": (-800, -6000, -370)}
    inputs = {
        "on": (True, {}, loaded), "off": (False, {}, loaded),
        "override": (True, {"TA": False}, loaded),
        "lift": (True, {}, {**loaded, "A": (3000, 5200, 820)}),
    }
    kinds = {"N": "rest", "T": "friction", "Z": "stop"}
    model = dict(up=Y, root_m=ZERO, tips_m=tips, stop=Z, normal=Y, tangent=X,
                 supports={s + t: kind for t in tips for s, kind in kinds.items()},
                 inputs={})
    cases = {}
    for name, (enabled, overrides, loads) in inputs.items():
        model["inputs"][name] = dict(force_N=loads, friction_on=enabled, overrides=overrides)
        states, movements, rows = {}, {}, {}
        for t, (fx, fy, fz) in loads.items():
            active = overrides.get("T" + t, enabled)
            normal = max(0, -fy) * K / (K + FLEXURAL)
            trial = -fx * K / (K + AXIAL)
            cap = MU * normal
            friction = max(-cap, min(trial, cap)) if active else 0
            states["N" + t] = "resting" if normal else "lifted off"
            states["T" + t] = ("out of contact" if not normal else
                               "disabled in contact" if not active else
                               "sliding" if abs(trial) > cap else "holding")
            movements[t] = ((fx + friction) / AXIAL, (fy + normal) / FLEXURAL, 0)
            for s, direction, value in (("N", Y, normal), ("T", X, friction), ("Z", Z, -fz)):
                rows[s + t] = reaction(tips[t], XYZ, times(value, direction))
        cases[name] = dict(states=states, movement_m=movements, supports=rows)
    for t in tips:
        compare_force("friction off " + t, cases["off"], "T" + t, cases["on"])
    compare_force("no override", cases["override"], "TA", cases["on"])
    compare_force("both overridden", cases["override"], "TB", cases["off"])
    compare_force("lost normal", cases["off"], "NA", cases["lift"])
    require(cases["off"]["supports"]["NA"] == cases["on"]["supports"]["NA"],
            "normal lost when disabled")
    require(cases["off"]["supports"]["TA"] == cases["lift"]["supports"]["TA"],
            "disabled and lifted have zero friction")
    return model, cases


def frame_model(up, direction, anchor=False):
    """Stopped cantilever, or the same cantilever with just a directed anchor."""
    a = (2, -1, 3)
    arm = times(L, X)
    b = add(a, arm)
    load, torque = (1600, -2400, 900), (240, -320, 510)
    axes = frame(direction, up)
    if direction == DIRECTION:
        sign = dot(up, Y)
        manual = (times(1/7, DIRECTION), times(sign/(7*sqrt(40)), (-6, 40, -18)),
                  times(sign/sqrt(40), (-6, 0, 2)))
    elif direction == X:
        manual = XYZ
    else:
        manual = (direction, X, times(-dot(direction, Y), Z))
    require(all(same(x, y) for x, y in zip(axes, manual)), "signed basis")
    stop = ZERO
    rows = {}
    model = dict(root_m=a, tip_m=b, up=up, supports={"A": "anchor"},
                 direction=direction, force_N=load, couple_Nm=torque)
    if not anchor:
        model["supports"]["B"] = "line stop"
        n = axes[0]

        def flexibility(v):
            return v[0] / AXIAL, v[1] / FLEXURAL, v[2] / FLEXURAL

        # Tip couple creates L²/(2EI) times (M × X) in transverse translation.
        free = add(flexibility(load), times(L**2/(2 * E * INERTIA), cross(torque, X)))
        stop = times(-dot(n, free) / dot(n, flexibility(n)), n)
        require(abs(dot(n, add(free, flexibility(stop)))) < 1e-14, "stop movement")
        rows["B"] = reaction(b, axes, stop)
    root = times(-1, add(load, stop))
    moment = sub(cross(arm, root), torque)
    rows["A"] = reaction(a, axes if anchor else XYZ, root, moment)
    result = dict(states={}, supports=rows)
    for quantity, applied in (("force_N", load), ("about_P_Nm", add(cross(sub(b, P), load), torque))):
        total = add(*(r[quantity]["model"] for r in rows.values()))
        require(same(total, times(-1, applied)), ("balance", quantity))
        result["applied_" + quantity] = applied
        result["support_" + quantity] = total
    if direction == DIRECTION:
        target = "A" if anchor else "B"
        for q in ("force_N", "about_P_Nm", "couple_Nm") if anchor else ("force_N", "about_P_Nm"):
            row = rows[target][q]
            require(all(abs(x - y) > 1 for x, y in zip(row["local"], row["model"])),
                    f"skew separation {target} {q}")
            wrong = {k: v[q]["local"] for k, v in rows.items()}
            wrong[target] = expand(axes, row["model"])
            distinguish("transpose", result, wrong, q, "local")
            require(same(project(axes, times(-1, row["model"])), times(-1, row["local"])),
                    "opposite body")
        for factor in (-1, 2, 0):
            wrong = {k: v["about_P_Nm"]["model"] for k, v in rows.items()}
            wrong[target] = times(factor, wrong[target]) if factor else rows[target]["couple_Nm"]["model"]
            distinguish("sense, duplicate or arm", result, wrong, "about_P_Nm")
    return model, {"tip": result}


def check_case(model, name, case):
    kinds = model["supports"]
    expected = {"states", "supports"}
    if "root_m" in model and "tip_m" in model:
        for side in ("support", "applied"):
            for kind in ("force_N", "about_P_Nm"):
                key = f"{side}_{kind}"
                expected.add(key)
                values = case[key]
                require(len(values) == 3 and all(map(isfinite, values)), (name, key))
    else:
        expected.add("movement_m")
        places = set(model["tips_m"]) if "tips_m" in model else {"C"}
        require(set(case["movement_m"]) == places, (name, "movement_m", places))
    require(set(case) == expected, (name, "unidentified result", set(case) ^ expected))
    require(set(case["supports"]) == set(kinds), (name, "support identities", set(kinds) ^ set(case["supports"])))
    changing = {s for s, k in kinds.items() if k.startswith(("rest", "friction", "gap"))}
    require(set(case["states"]) == changing, (name, "states", changing ^ set(case["states"])))
    for s, r in case["supports"].items():
        require(set(r) == {"force_N", "couple_Nm", "about_P_Nm"}, (name, s, "quantity/unit"))
        for q, vector in r.items():
            require(set(vector) == {"model", "local", "magnitude"}, (name, s, q, "axes"))
            for basis in ("model", "local"):
                values = vector[basis]
                require(len(values) == 3 and all(map(isfinite, values)) and
                        isclose(length(values), vector["magnitude"], abs_tol=1e-10),
                        (name, s, q, basis))
    for place, u in case.get("movement_m", {}).items():
        require(place and len(u) == 3 and all(map(isfinite, u)), (name, place, "movement_m"))


def rounded(value):
    if isinstance(value, dict):
        return {k: rounded(v) for k, v in value.items()}
    if isinstance(value, tuple):
        return tuple(map(rounded, value))
    if isinstance(value, float):
        # Only roundoff at theoretical projection zeros falls below this floor.
        return 0 if abs(value) < 1e-10 else float(format(value, ".13g"))
    return value


def main():
    models, cases = {}, {}
    groups = {"gap": inclined(10e-6), "inclined": inclined(0), "confined": confined(),
              "skew": frame_model(Y, DIRECTION), "skew-down": frame_model(times(-1, Y), DIRECTION),
              "parallel": frame_model(Y, Y), "antiparallel": frame_model(Y, times(-1, Y)),
              "up-X": frame_model(X, X),
              "directed-anchor": frame_model(times(-1, Y), DIRECTION, anchor=True)}
    for key, (model, answers) in groups.items():
        models[key], cases[key] = model, answers
        for name, case in answers.items():
            check_case(model, (key, name), case)
    for key, s, states in (("gap", "G", {"open", "closed"}),
                           ("inclined", "N", {"resting", "lifted off"}),
                           ("inclined", "T", {"holding", "sliding", "out of contact"}),
                           ("confined", "TA", {"sliding", "disabled in contact", "out of contact"}),
                           ("confined", "TB", {"holding", "disabled in contact"})):
        require({r["states"][s] for r in cases[key].values()} == states, (key, s, states))
    result = dict(subjects=["a", "b", "g", "h"], criterion="PRD CON-02",
                  signs="support on pipe, positive along axis, right-handed moments",
                  model_axes="X,Y,Z", local_axes="e1,e2,e3", P_m=P,
                  beam=dict(length_m=L, E_Pa=E, poisson=.3, OD_m=OD, bore_m=ID),
                  contact=dict(normal_N_per_m=K, tangent_N_per_m=K, mu=MU),
                  models=models, cases=cases)
    for key in ("criterion", "signs", "model_axes", "local_axes", "P_m"):
        require(result.get(key), key)
    require(result["criterion"] == "PRD CON-02", "criterion")
    with open("expected.json", "w", encoding="utf-8") as out:
        json.dump(rounded(result), out, sort_keys=True, indent=2, allow_nan=False)
        out.write("\n")


if __name__ == "__main__":
    main()
