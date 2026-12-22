"""Closed pipe with free axial expansion and a vertical prop at its tip."""
import json
from math import isclose, pi

L = 4
E = 2e11
NU = 0.25
OD, ID = 0.2, 0.16
INSTALLED = 300
G = 10
DENSITY = 7000
SPRING = 1e6
TIP_Z = -300
PIPE = {
    "fixed_A_m": (0, 0, 0), "B_m": (L, 0, 0), "up": "+Y", "g_m_per_s2": G,
    "nominal": {"OD_m": OD, "ID_m": ID, "E_Pa": E, "nu": NU, "kg_per_m3": DENSITY},
    "theory": "Euler-Bernoulli", "closed_ends": True, "pressure_lengthening": True,
    "installed_K": INSTALLED, "S_at_B_Y_N_per_m": SPRING,
    "F_at_B": {"rigid_normal": "+Z", "clearance_m": 0, "mu": 0.2},
    "tip_Fz_N": TIP_Z, "weight": "wall and contents",
}
FIELDS = ("temperature_K", "pressure_Pa", "contents_kg_per_m3")
COOL = dict(zip(FIELDS, (280, 1e6, 350)))
WARM = dict(zip(FIELDS, (380, 2e6, 600)))
TEST = dict(zip(FIELDS, (320, 7e6, 1100)))
OFF = dict(zip(FIELDS, (INSTALLED, 0, 0)))


def response(alpha, values, spring):
    delta = values["temperature_K"] - INSTALLED
    bore = pi * ID**2 / 4
    metal = pi * (OD**2 - ID**2) / 4
    inertia = pi * (OD**4 - ID**4) / 64
    membrane = values["pressure_Pa"] * bore / metal
    dx = L * (alpha * delta + (1 - 2*NU) * membrane / E)
    weight = G * (DENSITY * metal + values["contents_kg_per_m3"] * bore)
    flexibility = L**3 / (3*E*inertia)
    free_drop = weight * L**4 / (8*E*inertia)
    if spring == "locked":
        support_y, dy = free_drop / flexibility, 0
    else:
        assert spring == "acting"
        support_y = free_drop / (flexibility + 1/SPRING)
        dy = -support_y / SPRING
    assert isclose(dy, -free_drop + support_y * flexibility, abs_tol=1e-15)
    assert TIP_Z < 0
    return {
        "B_dx_m": dx, "B_dy_m": dy,
        "B_rz_rad": (support_y*L**2/2 - weight*L**3/6) / (E*inertia),
        "A_Fy_N": weight * L - support_y, "A_Mz_Nm": weight * L**2 / 2 - support_y * L,
        "S_Fy_N": support_y, "F_Fz_N": -TIP_Z, "F_Fx_N": 0, "F_Fy_N": 0,
    }


def require_change(expected, alternative, label):
    for key, value in expected.items():
        kind = key.split("_")[-1]
        base = {"m": 1e-12, "rad": 1e-12, "N": 1e-4, "Nm": 1e-4}[kind]
        scale = max(abs(x) for k, x in expected.items() if k.endswith("_" + kind))
        if abs(value - alternative[key]) >= 100 * (base + max(1e-6*abs(value), 1e-8*scale)):
            return
    raise ValueError("indistinguishable " + label)


def make_model(alpha, operating, tests):
    cases = {}
    for name, data in {**operating, **tests}.items():
        is_test = name in tests
        spring = "locked" if is_test else "acting"
        resolved = {}
        for key, source in data.items():
            resolved[key] = operating[source][key] if isinstance(source, str) else source
        thermal = "temperature_K" in resolved
        values = resolved if thermal else dict(resolved, temperature_K=INSTALLED)
        expected = response(alpha, values, spring)
        cases[name] = {
            "kind": "hydrostatic" if is_test else "operating",
            "thermal_load": thermal, "inputs_or_condition_name": data,
            "S": spring, "friction": False, "resolved": resolved,
            "final_states": {"S": spring, "F": {"in_contact": True, "friction": False}},
            "response": {k: float(format(v, ".13g")) for k, v in expected.items()},
        }
        opposite = "acting" if is_test else "locked"
        require_change(expected, response(alpha, values, opposite), name + " spring")
        # Why: Each explicit reuse case already substitutes operating inputs.
        if name.startswith("reuse"):
            continue
        for field in resolved:
            variants = {"omitted": OFF[field]}
            variants.update({other: condition[field] for other, condition in operating.items()
                             if other != name})
            for label, value in variants.items():
                altered = dict(values, **{field: value})
                require_change(expected, response(alpha, altered, spring),
                               f"{name} {field} {label}")
    return {"alpha_per_K": alpha, "cases": cases}


def generate():
    tests = {"test": TEST, "reuse_all": dict.fromkeys(FIELDS, "warm")}
    for key in FIELDS:
        tests["reuse_" + key] = dict(TEST, **{key: "warm"})
    line = make_model(1e-5, {"warm": WARM, "cool": COOL}, tests)
    cases = line["cases"]
    standalone = make_model(1e-5, {}, {
        "test": TEST, "no_thermal": {k: TEST[k] for k in FIELDS[1:]},
    })
    wide = make_model(1e-63, {
        "high": dict(WARM, temperature_K=1e60),
        "lower": dict(COOL, temperature_K=2e59),
    }, {})
    assert standalone["cases"]["test"] == cases["test"]
    assert cases["reuse_all"]["resolved"] == WARM
    for key in FIELDS:
        assert cases["reuse_" + key]["resolved"] == dict(TEST, **{key: WARM[key]})
    models = {"line": line, "standalone": standalone, "wide": wide}
    for model in models.values():
        for name, case in model["cases"].items():
            assert set(case["response"]) == {
                "B_dx_m", "B_dy_m", "B_rz_rad", "A_Fy_N", "A_Mz_Nm", "S_Fy_N",
                "F_Fz_N", "F_Fx_N", "F_Fy_N",
            }, name
            assert set(case["final_states"]) == {"S", "F"}, name
            assert set(case["resolved"]) == set(FIELDS if case["thermal_load"] else FIELDS[1:])
    factors = {"test": 1, "warm": -1}
    difference = {k: sum(f*cases[n]["response"][k] for n, f in factors.items())
                  for k in cases["test"]["response"]}
    require_change(difference, cases["test"]["response"], "missing operating operand")
    negative_warm = {k: -v for k, v in cases["warm"]["response"].items()}
    require_change(difference, negative_warm, "missing test operand")
    line["test_minus_warm"] = {
        "method": "algebraic", "factors": factors,
        "response": {k: float(format(v, ".13g")) for k, v in difference.items()},
    }
    return {
        "pipe": PIPE, "models": models,
        "basis": "nominal, model axes, support on pipe, right-hand moments and rotations, PRD/CON-02",
    }


def validate(result):
    for token in ("nominal", "model axes", "on pipe", "right-hand", "PRD/CON-02"):
        assert token in result["basis"], token
    models = result["models"]
    for model in models.values():
        for key, case in model["cases"].items():
            inputs = case["resolved"]
            thermal = model["alpha_per_K"] * (inputs.get("temperature_K", INSTALLED) - INSTALLED)
            strain = case["response"]["B_dx_m"]/L - thermal
            thrust = inputs["pressure_Pa"] * pi * ID**2/4
            restored = E * strain * pi * (OD**2-ID**2)/4 / (1-2*NU)
            assert isclose(restored, thrust), key
    line = models["line"]
    assert set(line["cases"]) == {"warm", "cool", "test", "reuse_all",
                                  *("reuse_" + field for field in FIELDS)}
    assert set(models["standalone"]["cases"]) == {"test", "no_thermal"}
    assert set(models["wide"]["cases"]) == {"high", "lower"}
    combination = line["test_minus_warm"]
    assert combination["method"] == "algebraic"
    assert combination["factors"] == {"test": 1, "warm": -1}
    assert combination["response"].keys() == line["cases"]["test"]["response"].keys()


if __name__ == "__main__":
    result = generate()
    validate(result)
    with open("expected.json", "w", encoding="utf-8") as output:
        json.dump(result, output, indent=2, allow_nan=False)
        output.write("\n")
