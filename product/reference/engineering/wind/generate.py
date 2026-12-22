"""Wind on two exposed runs. All inputs are invented."""
import json
from math import dist, isclose

NODES = {"A": (1, 1, 0), "B": (4, 1, 0), "C": (4, 4, 0), "D": (8, 4, 0)}
PROFILE = {-4: 200, -1: 360, 0: 400, 1: 500, 4: 840}
UP = {"+Y": (0, 1, 0), "-Y": (0, -1, 0)}
MODEL = {
    "nodes_m": NODES, "fixed": "A", "pipes": ["AB", "BC", "CD"],
    "nominal": {"OD_m": 0.2, "ID_m": 0.16, "E_Pa": 2e11, "nu": 0.25,
                "imported_bare_kg_per_m": 16},
    "full_span_exposure": ["AB", "CD"], "pressure_Pa_by_elevation_m": PROFILE,
    "shape_factor": 1.25, "wind_direction": (0, 0, 1), "g_m_per_s2": 9.5,
}
ABOUT = (2, -1, 1)


def times(k, v):
    return tuple(k * x for x in v)


def add(*vectors):
    return tuple(map(sum, zip(*vectors, strict=True)))


def arm(point, force, about):
    x, y, z = add(point, times(-1, about))
    a, b, c = force
    return (y*c - z*b, z*a - x*c, x*b - y*a)


def case(up, constant=None, gravity_up=None):
    rows = {}
    for pipe in MODEL["pipes"]:
        i, j = map(NODES.get, pipe)
        length = dist(i, j)
        point = times(0.5, add(i, j))
        weights = MODEL["nominal"]["imported_bare_kg_per_m"] * MODEL["g_m_per_s2"]
        loads = {"gravity": times(-weights, gravity_up or up)}
        if pipe in MODEL["full_span_exposure"]:
            elevation = sum(h*u for h, u in zip(point, up))
            p = PROFILE[elevation] if constant is None else constant
            width = MODEL["nominal"]["OD_m"] * MODEL["shape_factor"]
            loads["wind"] = times(p * width, MODEL["wind_direction"])
        for source, q in loads.items():
            f = times(length, q)
            row = {"point_m": point, "q_N_per_m": q, "F_N": f, "couple_Nm": (0, 0, 0),
                   "M_about_Q_Nm": arm(point, f, ABOUT)}
            if source == "wind":
                row.update(elevation_m=elevation, pressure_Pa=p)
            rows[pipe + "/" + source] = row

    force = add(*(r["F_N"] for r in rows.values()))
    moment = add(*(r["M_about_Q_Nm"] for r in rows.values()))
    root = NODES["A"]
    reaction = times(-1, force)
    couple = times(-1, add(*(arm(r["point_m"], r["F_N"], root) for r in rows.values())))
    support = add(arm(root, reaction, ABOUT), couple)
    assert all(isclose(a, -b, abs_tol=1e-10) for a, b in zip(moment, support))
    return {"up": up, "applied": rows,
            "applied_sum": {"F_N": force, "M_about_Q_Nm": moment},
            "A_on_pipe": {"F_N": reaction, "couple_Nm": couple},
            "support_sum": {"F_N": reaction, "M_about_Q_Nm": support}}


def distinguish(reference, other):
    # CON-02 physical-effect measure on a solved support component.
    for quantity, total in (("F_N", "F_N"), ("couple_Nm", "M_about_Q_Nm")):
        groups = [reference["A_on_pipe"][quantity], reference["support_sum"][total]]
        groups.extend(row[total] for row in reference["applied"].values())
        scale = max(abs(x) for vector in groups for x in vector)
        for value, variant in zip(reference["A_on_pipe"][quantity], other["A_on_pipe"][quantity]):
            if abs(variant - value) >= 100 * (1e-4 + max(1e-6 * abs(value), 1e-8 * scale)):
                return
    raise ValueError("wind or signed up indistinguishable at A")


def generate():
    cases = {name: case(up) for name, up in UP.items()}
    assert set(cases) == {"+Y", "-Y"}
    for name, actual in cases.items():
        rows = actual["applied"]
        assert set(rows) == {"AB/wind", "CD/wind", "AB/gravity", "BC/gravity", "CD/gravity"}
        for source, row in rows.items():
            assert set(row) == ({"q_N_per_m", "point_m", "F_N", "couple_Nm", "M_about_Q_Nm"} |
                                ({"elevation_m", "pressure_Pa"} if source.endswith("wind") else set()))
        for pressure in PROFILE.values():
            distinguish(actual, case(UP[name], pressure))
        for wrong in (times(-1, UP[name]), (0, 0, 1)):
            distinguish(actual, case(wrong, gravity_up=UP[name]))
            distinguish(actual, case(UP[name], gravity_up=wrong))
    return {"model": MODEL, "about_Q_m": ABOUT, "cases": cases,
            "basis": "nominal, model XYZ, loads on pipe, right-hand moments, PRD/CON-02"}


def validate(result):
    for token in ("nominal", "model XYZ", "on pipe", "right-hand", "PRD/CON-02"):
        assert token in result["basis"], token
    assert result["about_Q_m"] == ABOUT
    for name, row in result["cases"].items():
        assert row["up"] == UP[name], name
        for key in ("support_sum", "applied_sum"):
            assert set(row[key]) == {"F_N", "M_about_Q_Nm"}, (name, key)
        assert set(row["A_on_pipe"]) == {"F_N", "couple_Nm"}, name


if __name__ == "__main__":
    result = generate()
    validate(result)
    with open("expected.json", "w", encoding="utf-8") as output:
        json.dump(result, output, indent=2, allow_nan=False)
        output.write("\n")
