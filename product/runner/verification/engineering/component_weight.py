"""Exercise weight generation and seismic replacement on an entered, milled line."""

import json
import math

from product.reference.archive import encode, identity
from ..expected import binding
from ..expected.population import require
from ..expected.support.base import SUP
from .models import model, quantity, record, vector
from .published import Published


DATA = "3472bd34b2051c432e20d38de28a65f4307b127ba30fcd5bcf0cdc9a2be2d081"
REQUESTS = "aad6a1b8fe4b8223e784724fc822aa50743f3ec7e839e05af95b5faf9dd0a49a"


def component(kind, properties):
    geometry = dict(rigid_pipe_ref=properties["member"], weight=quantity(properties["weight_N"], "N"),
                    center_of_gravity=dict(**vector(properties["offset_m"]), unit="m"))
    part = record(kind, kind=kind, node=properties["node"], geometry=geometry,
                  mechanics_interface=dict(solver_consumption=properties["role"]))
    if "stiffness_scale" in properties:
        part["modifiers"] = dict(stiffness_scaling_user_value=quantity(properties["stiffness_scale"], "1"),
                                 source_reference="invented")
    return part


def inputs(data):
    """Pin the plan request before either build generates its own gravity actions."""
    p = data["model"]
    pipe = dict(p, wall_m=p["nominal_wall_m"], mill_m=p["mill_tolerance_m"])
    nodes = {"A": [0, 0, 0]}
    for edge in ("AB", "BC", "CD"):
        nodes[edge[1]] = [nodes[edge[0]][0] + p["length_m"][edge], 0, 0]
    for name, case in sorted(data["cases"].items()):
        request = model(pipe, nodes, ["AB", "BC", "CD"], case["anchors"], name, [])
        body = request["model"]
        del body["pressure_contract"]
        load, = body["load_cases"]
        del load["pressure_regions"]
        for member in body["pipe_segments"]:
            member["section"].update(mechanical_wall=p["mechanical_wall"],
                                     material_density=quantity(p["metal_kg_m3"], "kg/m^3"),
                                     contents_density=quantity(p["contents_kg_m3"], "kg/m^3"),
                                     insulation_density=quantity(p["insulation_kg_m3"], "kg/m^3"),
                                     insulation_thickness=quantity(p["insulation_m"], "m"))
        body["components"] = [component("valve", p["valve"])]
        if case["flange"]:
            body["components"].append(component("flange", p["flange_in_TWO"]))
        g = case["gravity_m_s2"]
        plan = None
        if name.endswith("WEIGHT-NZ"):
            plan = dict(case_id=name, label="invented", pipe_refs=["AB", "BC", "CD"],
                        gravity=dict(value=-g, unit="m/s^2", axis="global_z"),
                        provenance="invented", source_model_hash="sha256:" + identity(dict(body, load_cases=[])))
        else:
            seismic = dict(gravity_acceleration=quantity(g, "m/s^2"))
            for axis, factor in vector(case["factors_XYZ"]).items():
                if factor:
                    seismic["g_factor_" + axis] = quantity(factor, "1")
            load["equivalent_static"] = dict(seismic=seismic, provenance="invented")
        yield name, request, plan


def requests(build, data):
    trials = list(inputs(data))
    require(identity(trials) == REQUESTS, "changed component weight requests")
    for name, request, plan in trials:
        if plan:
            body = request["model"]
            raw = encode([dict(body, load_cases=[]), plan])
            body["load_cases"][0]["primitive_loads"] = json.loads(build.invoke("weight", data=raw))
        yield name, request


def readings(data, name, env):
    """Recover the applied loads by member and node equilibrium, as in the carried examples."""
    rows = Published(env, name)
    case = data["cases"][name]
    lengths = data["model"]["length_m"]

    def support(node, component):
        unit = "N" if component[0] == "F" else "N*m"
        return rows.rows.get(unit, SUP, "fixed-" + node, component, "node")

    def end(edge, side, component):
        unit = "N" if component[0] == "F" else "N*m"
        key = f"result:element-global-end:{edge}:end_{side}:{component.lower()}"
        row = rows.index[key]
        meta = row["metadata"]
        kind = "element_global_end_force_v1" if unit == "N" else "element_global_end_moment_v1"
        require(row["kind"] == kind and meta["coordinate_system"] == "global"
                and meta["location"] == "end_" + side and meta["component"] == component,
                f"{name} wrong member action at {key}")
        return rows.at(key, edge, unit)

    def observed(key, unit):
        group, place, *side, label = key.split(".")
        c = label[:2]
        if group == "motion":
            kind = "displacement" if c[0] == "u" else "rotation"
            component = "nodal_" + kind + "_" + c[1]
            return rows.rows.get(unit, "global_" + component, place, component, "node")
        if group == "support":
            return support(place, c)
        if group == "end":
            return end(place, side[0], c)
        if group == "load":
            if place == "C":
                return end("BC", "j", c) + end("CD", "i", c)
            force = "F" + c[1]
            return -(end(place, "i", force) + end(place, "j", force)) / lengths[place]
        require(group == "resultant" and place == "A", f"unexpected quantity {key}")
        total = sum(support(node, c) for node in case["anchors"])
        if "D" in case["anchors"] and c in ("My", "Mz"):
            arm = math.fsum(lengths.values())
            total += arm * (-support("D", "Fz") if c == "My" else support("D", "Fy"))
        return -total

    for key, expected in case["expected"].items():
        unit = "N/m" if key.endswith("_N_per_m") else key.split("_")[-1].replace("Nm", "N*m")
        with binding.capture() as sources:
            actual = observed(key, unit)
        origin = "without_solve" if key.startswith(("load.", "resultant.")) else "solved"
        rows.group.add(key, unit, expected, actual, source=sources, origin=origin)
    return rows.group
