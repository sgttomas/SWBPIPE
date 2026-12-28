"""The two short stiff arms with an initially open stop at the joint."""
from math import sqrt

from product.reference.archive import identity
from .expected.population import require

# Why: Only the reviewed base and product commit can introduce this correction.
INTRODUCTION = ("e54058e2f63fbd5f13680cef52417944ea428556", "a5736e928d283d578fe23ee5c5184d2d8cbe0e5a")
INPUTS = "01bd1c79691b82543efc0a755dac65369465ff74325c72ef711a75edd9ae1f1a"
ARMS = {(10 + length / sqrt(1.04), 0.2 * length / sqrt(1.04)): wall
        for length, wall in ((0.009488369010721408, 0.249), (0.05, 0.05))}


def candidate(model):
    return (model["project"]["id"] == "project:law" and len(model["nodes"]) == 3
            and len(model["supports"]) == 2 and len(model["pipe_segments"]) == 2
            and (model["supports"][1].get("nonlinear") or {}).get("behavior") == "gap"
            and model["pipe_segments"][1]["section"]["outside_diameter"] == dict(unit="m", value=0.5))


def check(model):
    """Check the assumptions of the planar cut and return the stop distance and free thrust."""
    require(candidate(model) and model["project"]["units"]["length"] == "m"
            and not model["components"] and not model["combinations"], "wrong gap model")
    a, b, c = model["nodes"]
    root, seat = model["supports"]
    law = seat["nonlinear"]
    gap = law["gap"]["value"]
    require(root["family"] == "anchor" and root["node"] == a["id"] == "node:0"
            and root["id"] == "support:root" and not root.get("nonlinear")
            and root["restraints"] == ["UX", "UY", "UZ", "RX", "RY", "RZ"]
            and seat["node"] == b["id"] == "node:1" and seat["id"] == "support:s"
            and seat["family"] == "nonlinear" and not seat["restraints"]
            and gap in (0, 10) and law == dict(behavior="gap", closes_when="positive_displacement",
                                            dof="UX", gap=dict(unit="m", value=gap), initial_state="inactive"),
            "wrong clamp or axial gap")
    tip = c["position"]
    wall = ARMS.get((tip["x"], tip["y"]))
    require(a["position"] == dict(x=0, y=0, z=0) and b["position"] == dict(x=10, y=0, z=0)
            and c["id"] == "node:2" and tip["z"] == 0 and wall, "wrong overhang geometry")
    case, = model["load_cases"]
    material, = model["materials"]
    declared = "pressure_contract" in model
    if declared:
        require(model["pressure_contract"] == dict(mode="exact_pressure_v3", version="3.0.0",
                                                   shear_model="euler_bernoulli")
                and case.get("pressure_regions") == [] and material["poisson_ratio"] == dict(unit="1", value=0.25)
                and material["constitutive_basis"] == "homogeneous_isotropic_E_nu_v1",
                "wrong gap pressure declaration")
    else:
        require("pressure_regions" not in case and "poisson_ratio" not in material
                and material["shear_modulus"] == dict(unit="Pa", value=80e9), "wrong dry gap model")
    require(material["elastic_modulus"] == dict(unit="Pa", value=200e9), "wrong gap modulus")
    first, last = model["pipe_segments"]
    for pipe, start, end, diameter, thickness, axis in ((first, a, b, 0.12, 0.01, dict(x=0, y=1, z=0)),
                                                       (last, b, c, 0.5, wall, dict(x=0, y=0, z=1))):
        section = dict(outside_diameter=dict(unit="m", value=diameter), wall_thickness=dict(unit="m", value=thickness))
        if declared:
            section.update(corrosion_allowance=dict(unit="m", value=0), mill_tolerance=dict(unit="m", value=0))
        require(pipe["from"] == start["id"] and pipe["to"] == end["id"] and pipe["material"] == material["id"]
                and pipe["section"] == section and pipe["y_reference"] == axis, "wrong gap member")
    x, y = case["primitive_loads"]
    thrust = x["magnitude"]["value"]
    require(case["id"] == "case:c" and thrust in (0.001, 1000)
            and (x["direction"], y["direction"]) == ("global_x", "global_y")
            and y["magnitude"]["value"] == thrust / 10
            and all(load["category"] == "concentrated_force" and load["magnitude"]["unit"] == "N"
                    and load["target"] == dict(type="node", node=c["id"]) for load in (x, y)), "wrong tip loads")
    return gap, thrust


def population(wire):
    eligible = set()
    for row, request in wire:
        if candidate(request["model"]):
            require(not row.get("group") and not row["packages"] and row["reason"] == "no carried package",
                    row["id"] + " carried gap request")
            check(request["model"])
            require(row["id"] == identity(request) and row["id"] not in eligible, "changed or duplicate gap input")
            eligible.add(row["id"])
    require(identity(sorted(eligible)) == INPUTS, "missing or changed short-arm gap input")
    return eligible
