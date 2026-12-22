"""Independent weight plan and equivalent static loads on an invented cantilever."""
from itertools import combinations
import json
from math import isclose, pi

L = 5
G = 9.6
UP = -1  # signed Y
SEISMIC = 2.4  # equivalent load per kg along +Z
WALL = (0.12, 0.15, 7200)  # inner radius, outer radius, density
LAYERS = {"lining": (0.006, 2460), "coating": (0.003, 1740),
          "insulation": (0.04, 120)}  # thickness, density
COMPONENT = 41  # kg at B
FILLS = {"empty": 0, "light": 310, "heavy": 860, "test": 1120}
# Each input has both the wall and one imported value. Record the choice.
BASES = {
    "mass": {"import_kg_per_m": 84, "choice": "import"},
    "force": {"import_N_per_m": 806.4, "choice": "import"},
    "section": {"import_kg_per_m": 84, "choice": "wall"},
}
SOURCES = ("bare", "lining", "coating", "insulation", "contents", "component")
MODES = {"gravity": (-UP*G, 0), "seismic": (0, SEISMIC), "both": (-UP*G, SEISMIC)}
Q = (1, 2, -3)


def ring(inner, outer, density):
    return pi * (outer**2 - inner**2) * density


def masses(basis, fill, layers=LAYERS):
    inner, outer, _ = WALL
    lining, liner_density = layers["lining"]
    coating, coat_density = layers["coating"]
    insulation, ins_density = layers["insulation"]
    if basis["choice"] == "wall":
        bare = ring(*WALL)
    elif "import_N_per_m" in basis:
        bare = basis["import_N_per_m"] / G
    else:
        bare = basis["import_kg_per_m"]
    skin = outer + coating
    bore = inner - lining
    return {
        "bare": L * bare,
        "lining": L * ring(bore, inner, liner_density),
        "coating": L * ring(outer, skin, coat_density),
        "insulation": L * ring(skin, skin + insulation, ins_density),
        "contents": L * ring(0, bore, fill),
        "component": COMPONENT,
    }


def station(source):
    return L if source == "component" else L/2


def balance(parts, acceleration, about=Q):
    ay, az = acceleration
    mass = sum(parts.values())
    x1 = sum(station(s)*m for s, m in parts.items())
    x, y, z = about
    fy, fz = mass*ay, mass*az
    moment = (z*fy - y*fz, -(x1 - x*mass)*az, (x1 - x*mass)*ay)
    # Sum moments at the anchor directly, then transfer its reaction to Q.
    my, mz = x1 * az, -x1 * ay
    support = (y*fz - z*fy, my - x*fz, mz + x*fy)
    assert all(isclose(a, -b, abs_tol=1e-9) for a, b in zip(moment, support))
    line = (mass - parts["component"]) / L
    return {
        "applied_YZ_N": {s: (m*ay, m*az) for s, m in parts.items()},
        "AB_q_YZ_N_per_m": (line*ay, line*az),
        "sum_F_N": (0, fy, fz), "sum_M_about_Q_Nm": moment,
        "A_on_pipe_F_N": (0, -fy, -fz), "A_on_pipe_couple_Nm": (0, my, mz),
        "support_M_about_Q_Nm": support,
    }


def require_change(values, other, factor, label):
    # Same CON-02 allowance for force and moment, with separate SI scales.
    scale = max(map(abs, values))
    if not any(abs(v - w) >= factor * (1e-4 + max(1e-6*abs(v), 1e-8*scale))
               for v, w in zip(values, other, strict=True)):
        raise ValueError(f"undetectable {label}")


def controls(basis, fill, parts):
    selected = BASES[basis]
    competing = "mass" if basis == "section" else "section"
    other = masses(BASES[competing], fill)
    variants = {
        "wrong bare": other,
        "two bare sources": dict(parts, bare=parts["bare"] + other["bare"]),
        "stale contents": masses(selected, FILLS["heavy"] if fill != FILLS["heavy"]
                                 else FILLS["light"]),
        "exchanged": masses(selected, fill, dict(LAYERS, lining=LAYERS["coating"],
                                                 coating=LAYERS["lining"])),
    }
    for layer in LAYERS:
        variants["removed " + layer] = masses(selected, fill, dict(LAYERS, **{layer: (0, 0)}))
    for name, m in parts.items():
        if m:
            variants["omitted " + name] = dict(parts, **{name: 0})
            variants["doubled " + name] = dict(parts, **{name: 2*m})
    if basis == "force":
        variants["force as mass"] = dict(parts, bare=parts["bare"]*G)
        variants["divided twice"] = dict(parts, bare=parts["bare"]/G)
    for mode, acceleration in MODES.items():
        result = balance(parts, acceleration)
        force = result["A_on_pipe_F_N"]
        for name, variant in variants.items():
            require_change(force, balance(variant, acceleration)["A_on_pipe_F_N"],
                           100, name)
        for i, a in enumerate(acceleration):
            if a:
                for multiplier in (0, 2, -1):
                    altered = list(acceleration)
                    altered[i] *= multiplier
                    require_change(force, balance(parts, altered)["A_on_pipe_F_N"],
                                   100, f"{mode} acceleration {i}")
        require_change(result["sum_M_about_Q_Nm"],
                       balance(parts, acceleration, (0, 0, 0))["sum_M_about_Q_Nm"],
                       2, "wrong point")


def reference(basis):
    forms = {}
    for name, fill in FILLS.items():
        parts = masses(BASES[basis], fill)
        assert tuple(parts) == SOURCES
        total = sum(parts.values())
        cg = sum(station(s) * m for s, m in parts.items()) / total
        controls(basis, fill, parts)
        cases = {mode: balance(parts, acceleration) for mode, acceleration in MODES.items()}
        for row in cases.values():
            assert set(row) == {"applied_YZ_N", "AB_q_YZ_N_per_m", "sum_F_N",
                                "sum_M_about_Q_Nm", "A_on_pipe_F_N", "A_on_pipe_couple_Nm",
                                "support_M_about_Q_Nm"}
            assert tuple(row["applied_YZ_N"]) == SOURCES
        forms[name] = {
            "plan_N": {s: m*G for s, m in parts.items()}, "weight_N": total*G,
            "CG_m": (cg, 0, 0), "cases": cases,
        }
    for first, second in combinations(forms.values(), 2):
        require_change((first["weight_N"],), (second["weight_N"],), 2, "wrong fill")
        x = first["CG_m"][0]
        assert abs(x - second["CG_m"][0]) > 1e-12 + 1e-6*x
    return forms


def rounded(value):
    if isinstance(value, dict):
        return {k: rounded(v) for k, v in value.items()}
    if isinstance(value, tuple):
        return [rounded(v) for v in value]
    return float(format(value, ".13g")) if isinstance(value, float) else value


def generate():
    assert set(FILLS) == {"empty", "light", "heavy", "test"}
    assert set(MODES) == {"gravity", "seismic", "both"}
    results = {basis: rounded(reference(basis)) for basis in BASES}
    assert results["mass"] == results["force"] != results["section"]
    return {
        "model": {
            "fixed_A_m": (0, 0, 0), "B_m": (L, 0, 0), "E_Pa": 2e11, "nu": 0.25,
            "nominal_radii_m_and_density_kg_per_m3": WALL,
            "layer_thickness_m_and_density_kg_per_m3": LAYERS,
            "B_component_kg": COMPONENT, "contents_kg_per_m3": FILLS,
            "up_Y": UP, "g_m_per_s2": G, "case_acceleration_YZ_m_per_s2": MODES,
            "bare_alternatives": BASES, "about_Q_m": Q,
            "point_X_m": {s: station(s) for s in SOURCES}, "each_free_couple_Nm": (0, 0, 0),
        },
        "basis": "nominal, model axes, loads on pipe, right-hand moments, PRD/CON-02",
        "mass_and_force": results["mass"], "section": results["section"],
    }


def validate(result):
    for token in ("nominal", "model axes", "on pipe", "right-hand", "PRD/CON-02"):
        assert token in result["basis"], token
    assert set(result["model"]["point_X_m"]) == set(SOURCES)
    assert result["model"]["about_Q_m"] == Q
    for group in ("mass_and_force", "section"):
        assert set(result[group]) == set(FILLS), group
        for fill, form in result[group].items():
            assert set(form) == {"plan_N", "weight_N", "CG_m", "cases"}, (group, fill)
            assert tuple(form["plan_N"]) == SOURCES, (group, fill)
            assert set(form["cases"]) == set(MODES), (group, fill)


if __name__ == "__main__":
    result = generate()
    validate(result)
    with open("expected.json", "w", encoding="utf-8") as output:
        json.dump(result, output, indent=2, allow_nan=False)
        output.write("\n")
