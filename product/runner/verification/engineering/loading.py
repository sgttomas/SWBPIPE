"""Isolate scalar wind projection, inertia and the reactions to original distributed actions."""

import math

from ..expected import binding
from ..expected.population import require
from .judge import Reading
from .models import actions, model
from .published import Published, add, cross, scale


def wind_inputs(data):
    wind = data["wind"]["model"]
    for case, row in data["wind"]["cases"].items():
        for member in wind["full_span_exposure"]:
            start, end = (wind["nodes_m"][n] for n in member)
            require(start[1] == end[1], "wind exposure needs an elevation profile")
            level = row["up"][1] * start[1]
            yield f"wind/{case}/{member}", dict(
                generation="wind", index=wind["pipes"].index(member),
                pressure=wind["pressure_Pa_by_elevation_m"][str(level)],
                shape=wind["shape_factor"], diameter=wind["nominal"]["OD_m"])


def masses(w, source, density):
    """Supply per-source masses externally until the native layer resolver takes these inputs."""
    inside, outside, wall_density = w["nominal_radii_m_and_density_kg_per_m3"]
    layers = w["layer_thickness_m_and_density_kg_per_m3"]
    lining, coating, insulation = (layers[k] for k in ("lining", "coating", "insulation"))
    bare = w["bare_alternatives"][source]
    if source == "mass":
        basis = bare["import_kg_per_m"]
    elif source == "force":
        basis = bare["import_N_per_m"] / w["g_m_per_s2"]
    else:
        basis = math.pi * (outside-inside) * (outside+inside) * wall_density
    bore = inside - lining[0]
    surface = outside + coating[0]
    return dict(bare=basis, lining=math.pi * lining[0] * (inside+bore) * lining[1],
                coating=math.pi * coating[0] * (outside+surface) * coating[1],
                insulation=math.pi * insulation[0] * (2*surface+insulation[0]) * insulation[1],
                contents=math.pi * bore**2 * density)


def weights(data):
    w = data["weight"]["model"]
    for source in w["bare_alternatives"]:
        for fill, density in w["contents_kg_per_m3"].items():
            parts = masses(w, source, density)
            for case, (ay, az) in w["case_acceleration_YZ_m_per_s2"].items():
                yield f"{source}/{fill}/{case}", parts, ay, az


def inputs(data):
    yield from wind_inputs(data)
    gravity = data["weight"]["model"]["g_m_per_s2"]
    for name, parts, _, az in weights(data):
        for label, mass in parts.items():
            if mass and az:
                yield f"weight/{name}/{label}", dict(generation="seismic", g=gravity, factor=az/gravity, mass=mass)


def requests(data, generated):
    wind = data["wind"]["model"]
    pipe = wind["nominal"]
    for case, row in data["wind"]["cases"].items():
        loads = []
        gravity = scale(-wind["g_m_per_s2"] * pipe["imported_bare_kg_per_m"], row["up"])
        for member in wind["pipes"]:
            loads += actions(member + "/gravity", member, line=gravity)
            if member in wind["full_span_exposure"]:
                q = generated[f"wind/{case}/{member}"]
                loads += actions(member + "/wind", member, line=scale(q, wind["wind_direction"]))
        yield "wind", case, model(pipe, wind["nodes_m"], wind["pipes"], [wind["fixed"]], case, loads)
    w = data["weight"]["model"]
    inner, outer, _ = w["nominal_radii_m_and_density_kg_per_m3"]
    pipe = dict(OD_m=2*outer, ID_m=2*inner, E_Pa=w["E_Pa"], nu=w["nu"])
    for name, parts, ay, az in weights(data):
        loads = []
        for label, mass in parts.items():
            q = generated[f"weight/{name}/{label}"] if mass and az else 0
            loads += actions(label, "AB", line=[0, ay*mass, q])
        loads += actions("component", "B", force=scale(w["B_component_kg"], [0, ay, az]))
        yield "weight", name, model(pipe, dict(A=w["fixed_A_m"], B=w["B_m"]), ["AB"], ["A"], name, loads)


def reactions(pkg, key, data, request, env):
    rows = Published(env, key)
    if pkg == "wind":
        row = data["cases"][key]
        force, couple = row["A_on_pipe"]["F_N"], row["A_on_pipe"]["couple_Nm"]
        about = row["support_sum"]["M_about_Q_Nm"]
        origin, point = data["model"]["nodes_m"]["A"], data["about_Q_m"]
    else:
        source, fill, case = key.split("/")
        row = data["section" if source == "section" else "mass_and_force"][fill]["cases"][case]
        force, couple = row["A_on_pipe_F_N"], row["A_on_pipe_couple_Nm"]
        about = row["support_M_about_Q_Nm"]
        origin, point = data["model"]["fixed_A_m"], data["model"]["about_Q_m"]
    with binding.capture() as original:
        f, m = rows.components("fixed-A", "F"), rows.components("fixed-A", "M")
    evidence = dict(rows=original, inputs=request["model"]["load_cases"][0]["primitive_loads"])
    group = Reading(states=rows.rows.states)
    group.vector("A/force", "N", force, f, source=evidence)
    group.vector("A/couple", "N*m", couple, m, source=evidence)
    group.vector("Q/moment", "N*m", about, add(m, cross(add(origin, scale(-1, point)), f)), source=evidence)
    return group
