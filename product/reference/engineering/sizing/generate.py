"""Independent rigid, loaded and installed hanger calculations, DEL-02-03 (j)."""
import json
from math import isclose, isfinite, pi
from pathlib import Path


VERTICAL = (0, 1, 0)
INCLINED = (0, 0.8, 0.6)
LARGE = 2**44
SIGN = "Model XYZ, +Y up. Positive hanger force acts on pipe along H. R acts on pipe along +Y."
RULE = "PRD/CON-02"
CRITERIA = {
    "load_case": "W", "travel_cases": ["W", "O"], "design": "cold",
    "variation_reference": "rigid load", "variation_limit_ratio": 0.3,
    "travel_allowance_m": 0.001, "family": "variable spring",
    "selection": "sole candidate within limits",
}


def model(axis, scale=1, rest=False):
    # Columns give the applied point force at midspan and at H respectively.
    forces = ({"W": (-2000, [0, -1500, 0]), "O": (1000, [0, 100, 0])} if rest
              else {"W": (0, [0, -2000, 0]), "O": (0, [0, -1100, 600])})
    return {
        "root_fixed_xyz_m": [0, 0, 0],
        "section": {"E_Pa": 24000000000*scale, "nu": 0.25, "OD_m": 0.1, "ID_m": 0.08},
        "H": {"tip_xyz_m": [1, 0, 0], "direction_xyz": axis},
        "initial_H_N": 750*scale,
        "R": {"xyz_m": [0.5, 0, 0], "rate_N_per_m": 8e6} if rest else None,
        "hardware": {"rate_N_per_m": 45000*scale, "cold_setting": "rigid load",
                     "load_band_N": [500*scale, 3000*scale], "stroke_m": 0.025},
        "loads": {case: {"midspan_Fy_N": p*scale, "tip_xyz_N": [f*scale for f in vector]}
                  for case, (p, vector) in forces.items()},
    }


def beam(inputs):
    section = inputs["section"]
    inertia = pi * (section["OD_m"]**4 - section["ID_m"]**4) / 64
    length = inputs["H"]["tip_xyz_m"][0]
    c = length**3 / (3 * section["E_Pa"] * inertia)
    return c/8, 5*c/16, c  # midspan, mutual and tip flexibilities


def applied(inputs, case):
    loads = inputs["loads"][case]
    axis = inputs["H"]["direction_xyz"]
    return loads["midspan_Fy_N"], sum(n*p for n, p in zip(axis, loads["tip_xyz_N"]))


def solve(inputs, case, *, omit=False, rigid=False, cold=0, rate=0):
    """Find the unique admissible contact branch, with no state guess from another solve."""
    mid, tip = applied(inputs, case)
    a, b, c = beam(inputs)
    rest = inputs["R"]
    candidates = [0, rest["rate_N_per_m"]] if rest and not omit else [0]
    solutions = []
    for k in candidates:
        # Eliminate the rest in this branch, leaving unit tip flexibility C.
        B = b/(1 + a*k)
        C = c - b*k*B
        held = -tip - B*mid/C
        if rigid:
            load = held
            y = 0
        else:
            y = C*(cold-held)/(1+C*rate)
            load = cold - rate*y
        row = {"H_position_m": y, "H_force_N": load}
        if rest:
            u = (a*mid + b*(tip+load))/(1+a*k)
            if not omit and (u < 0) != bool(k):
                continue
            if omit:
                row["R"] = {"state": "left out", "y_m": u}
            else:
                row["R"] = {"state": "resting" if k else "lifted off",
                            "y_m": u, "Fy_N": -k*u if k else 0}
            # Check the uncondensed equations including the rest reaction.
            assert isclose(y, b*(mid-k*u) + c*(tip+load), abs_tol=1e-16), case
        solutions.append(row)
    assert len(solutions) == 1, (case, solutions)
    return solutions[0]


def schedule(inputs, dependent=False):
    source = None
    omitted = []
    if dependent:
        # Source uses the stated initial H as designed, before sizing.
        source = solve(inputs, "O", cold=inputs["initial_H_N"])
        if source["R"]["state"] == "lifted off":
            omitted.append("R")
    held = solve(inputs, "W", omit=bool(omitted), rigid=True)
    load = held["H_force_N"]
    rate = inputs["hardware"]["rate_N_per_m"]
    stages = {}
    for stage, stiffness in (("constant_load", 0), ("installed", rate)):
        stages[stage] = {
            case: solve(inputs, case, omit=case == "W" and bool(omitted), cold=load, rate=stiffness)
            for case in CRITERIA["travel_cases"]
        }
    positions = [row["H_position_m"] for row in stages["constant_load"].values()]
    forces = [row["H_force_N"] for row in stages["installed"].values()]
    result = {
        "W_source": "O" if dependent else None, "W_omitted_rests": omitted,
        "rigid_W": held, **stages,
        "travel_m": max(positions) - min(positions),
        "variation_ratio": (max(forces) - min(forces))/load,
    }
    if source:
        result["source_O"] = source
    return result


def force_effect(expected, wrong, multiple):
    # Include the largest expected force from this W solve, including R.
    held = expected["rigid_W"]
    h = held["H_force_N"]
    maximum = max(abs(h), abs(held.get("R", {}).get("Fy_N", 0)))
    error = 1e-4 + max(1e-6 * abs(h), 1e-8 * maximum)
    assert abs(h - wrong) > multiple*error, (h, wrong)


def check(inputs, name, result):
    axis = inputs["H"]["direction_xyz"]
    assert axis[0] == 0 and isclose(sum(x*x for x in axis), 1), name
    if name in ("inclined", "large"):
        assert 0 < abs(axis[2]) < axis[1], name
    if inputs["R"]:
        assert axis == VERTICAL and inputs["R"]["xyz_m"] == [0.5, 0, 0], name
    assert result["W_omitted_rests"] == (["R"] if name == "dependent" else []), name
    if name == "dependent":
        assert result["W_source"] == "O" and result["source_O"]["R"]["state"] == "lifted off"
    else:
        assert result["W_source"] is None and "source_O" not in result
    hardware = inputs["hardware"]
    assert 0 < result["travel_m"] < hardware["stroke_m"] - CRITERIA["travel_allowance_m"], name
    assert 0 < result["variation_ratio"] < CRITERIA["variation_limit_ratio"], name
    assert set(result) == ({"W_source", "W_omitted_rests", "rigid_W", "constant_load",
                            "installed", "travel_m", "variation_ratio"}
                           | ({"source_O"} if name == "dependent" else set())), name
    assert result["rigid_W"]["H_position_m"] == 0, name
    load = result["rigid_W"]["H_force_N"]
    for case in CRITERIA["travel_cases"]:
        assert result["constant_load"][case]["H_force_N"] == load, (case, name)
        fitted = result["installed"][case]
        assert isclose(fitted["H_force_N"] + hardware["rate_N_per_m"]*fitted["H_position_m"], load), name
    rows = [("W", result["rigid_W"])]
    for stage in ("constant_load", "installed"):
        assert set(result[stage]) == {"W", "O"}, (name, stage)
        rows.extend(result[stage].items())
    if "source_O" in result:
        rows.append(("O", result["source_O"]))
    for case, row in rows:
        where = name, case, row
        assert set(row) == {"H_position_m", "H_force_N"} | ({"R"} if inputs["R"] else set()), where
        assert isfinite(row["H_position_m"]) and isfinite(row["H_force_N"]), where
        low, high = hardware["load_band_N"]
        assert low < row["H_force_N"] < high, where
        if not inputs["R"]:
            # Isotropic transverse compliance lets us project the two
            # independently deflected transverse components after loading.
            _, _, c = beam(inputs)
            applied_xyz = inputs["loads"][case]["tip_xyz_N"]
            projected = sum(n*c*(f + n*row["H_force_N"]) for n, f in zip(axis, applied_xyz))
            assert isclose(projected, row["H_position_m"], abs_tol=1e-16), where
        if inputs["R"]:
            rest = row["R"]
            if case == "W" and name == "dependent":
                assert rest["state"] == "left out" and set(rest) == {"state", "y_m"}, where
            else:
                assert set(rest) == {"state", "y_m", "Fy_N"}, where
                assert rest["state"] == ("resting" if case == "W" else "lifted off"), where
                assert (rest["Fy_N"] > 0) == (case == "W"), where
            assert isfinite(rest["y_m"]), where
    # The installed solution must be distinguishable from constant-load travel.
    y = result["installed"]["O"]["H_position_m"]
    assert abs(y-result["constant_load"]["O"]["H_position_m"]) > 100*(1e-12+1e-6*abs(y)), name


def clean(value):
    if isinstance(value, dict):
        return {k: clean(v) for k, v in value.items()}
    if isinstance(value, float):
        return value if value.is_integer() else float(format(value, ".14g"))
    return value


def main():
    inputs = {"inclined": model(INCLINED), "vertical": model(VERTICAL),
              "large": model(INCLINED, LARGE), "with_rest": model(VERTICAL, rest=True)}
    references = {}
    for name in ("inclined", "vertical", "large", "own", "dependent"):
        model_id = "with_rest" if name in ("own", "dependent") else name
        result = schedule(inputs[model_id], name == "dependent")
        check(inputs[model_id], name, result)
        references[name] = {"model": model_id, **result}
    base = references["inclined"]
    force_effect(base, references["vertical"]["rigid_W"]["H_force_N"], 100)
    force_effect(references["dependent"], references["own"]["rigid_W"]["H_force_N"], 100)
    large = references["large"]
    assert large["rigid_W"]["H_force_N"] == LARGE * base["rigid_W"]["H_force_N"] > 2**53
    assert large["travel_m"] == base["travel_m"]
    for clipped in (0, 2**53):
        force_effect(large, clipped, 1)
    data = {"subjects": ["j"], "sign": SIGN, "rule": RULE, "criteria": CRITERIA,
            "models": inputs, "schedules": references}
    assert data["subjects"] == ["j"] and data["sign"] and data["rule"] == "PRD/CON-02"
    assert set(references) == {"inclined", "vertical", "large", "own", "dependent"}
    assert set(r["model"] for r in references.values()) == set(inputs)
    Path("expected.json").write_text(json.dumps(clean(data), indent=2, allow_nan=False) + "\n")


if __name__ == "__main__":
    main()
