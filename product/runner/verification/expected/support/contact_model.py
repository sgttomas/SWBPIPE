"""Construct the three uncaptured contact families from their independent physical inputs."""

from fractions import Fraction
import math

from ..population import require

LIFT = "friction_lift_off_normal"
GAP = "kd5_gap"
PRESSURE = "rt_a3_friction_pressure"
CASE = "case:main"
DOFS = ("UX", "UY", "UZ", "RX", "RY", "RZ")
PROVENANCE = "invented_support_reference"
REST = "support:rest-S"
SHOE = "support:shoe-S"
ANCHOR = "support:anchor-A"


def support_id(name):
    return "support:" + name.replace(" ", "-")


def quantity(value, unit):
    return dict(value=value, unit=unit)


def number(record, unit):
    require(record["unit"] == unit and float(Fraction(record["exact"])) == record["value"],
            "inconsistent contact input")
    return record["value"]


def physical_data(name, fixture, case):
    if name == PRESSURE:
        model = fixture["model"]
        nodes = {key: (float(Fraction(x)), 0.0, float(Fraction(z)))
                 for key, (x, z) in model["nodes (x, z) in m"].items()}
        require(model["anchor"] == "A, all DOF" and model["pressure"] ==
                "one region over every member, transfers_to_wall at A and at C", "O-1 constraints")
        require(model["members"] == [
            "A->B1 riser (straight)", "B1->B2 realized 90-degree bend, center (0.3, 1), R = 0.3 m, k = 2",
            "B2->S run (straight)", "S->C run to the cap (straight)",
        ], "O-1 geometry")
        members = [("A", "B1"), ("B1", "B2"), ("B2", "S"), ("S", "C")]
        section, material = model["section"], model["material"]
        require(section["corrosion allowance and mill tolerance"] == "0", "O-1 section")
        diameter, wall = [float(Fraction(section[k].removesuffix(" m"))) for k in ("D", "t")]
        modulus = float(Fraction(material["E"].removesuffix(" Pa")))
        poisson = float(Fraction(material["nu"]))
    else:
        model = fixture["model"] if name == LIFT else fixture["models"][case["set"]]
        require(name in (LIFT, GAP) and model["anchor"] == "A", "unexpected contact layout")
        nodes, members = model["nodes"], model["members"]
        constants = fixture["constants"]
        section = constants["section"]
        diameter = number(section["D" if name == LIFT else "outside diameter"], "m")
        wall = number(section["t" if name == LIFT else "wall"], "m")
        modulus = number(constants["E"], "Pa")
        poisson = float(Fraction(constants["nu"])) if name == LIFT else modulus / (2 * number(constants["G"], "Pa")) - 1
    return model["supports"], nodes, members, diameter, wall, modulus, poisson


def support(item, case):
    inputs = case["inputs"]
    kind = item.get("kind", "gap")
    law = dict(behavior=kind, dof=item["dof"])
    if kind == "gap":
        clearance = number(inputs["c_" + item["node"]], "m")
        direction = inputs.get("closing sense", "positive")
        require(direction in {"positive", "negative"}, "gap sense")
        law.update(closes_when=direction + "_displacement", gap=quantity(clearance, "m"), initial_state="inactive")
    elif kind in {"one_way", "lift_off"}:
        sense = case.get("rest S bearing sense s", item.get("s", 1))
        require(sense in (-1, 1), "invalid rest sense")
        law["active_when" if kind == "one_way" else "contact_when"] = (
            "positive_reaction" if sense == 1 else "negative_reaction")
        law["initial_state"] = "active"
    elif kind == "friction":
        require(inputs["mu"] == item["mu"] and item.get("source", item.get("normal source")) == "rest S",
                "invalid friction inputs")
        law.update(friction_coefficient=quantity(float(Fraction(item["mu"])), "1"),
                   normal_reaction_source=dict(support_ref=REST, dof="UZ"), initial_state="sticking")
    else:
        raise ValueError(kind)
    return dict(id=support_id(item["id"]), node="node:" + item["node"], restraints=[],
                family="nonlinear", nonlinear=law, provenance=PROVENANCE)


def pressure_region(model, load_case, case):
    bend = model["pipe_segments"][1]
    bend["id"] = "bend:B"
    bend["y_reference"] = dict(x=-0.15, y=0.0, z=(1.0 + 1.3) / 2 - 1.0)
    model["components"].append(dict(
        id="component:bend:B", kind="bend", node="node:B1", provenance=PROVENANCE,
        geometry=dict(bend_pipe_ref=bend["id"], bend_angle=quantity(math.pi / 2, "rad"),
                      bend_radius=quantity(0.3, "m"),
                      bend_plane_orientation="plane of the span chord and the pipe y_reference; the arc bows toward +y_reference"),
        modifiers=dict(flexibility_factor_user_value=quantity(2.0, "none")),
        mechanics_interface=dict(solver_consumption="curved_bend_macro_element")))
    model["model_settings"] = dict(pressure_elongation=dict(operating_load_cases=[CASE]))
    load_case["pressure_regions"] = [dict(
        id="region:all", member_pipe_ids=[p["id"] for p in model["pipe_segments"]],
        pressure=quantity(number(case["inputs"]["p"], "Pa"), "Pa"),
        pressure_basis="internal_differential_zero_external_v1", provenance=PROVENANCE,
        terminals=[dict(node_ref="node:" + end, closure_transfer="transfers_to_wall", provenance=PROVENANCE)
                   for end in ("A", "C")])]


def request(name, fixture, case, exact):
    supports, nodes, members, diameter, wall, modulus, poisson = physical_data(name, fixture, case)
    units = dict(angle="rad", force="N", length="m", pressure="Pa", stress="Pa", temperature="degC")
    material = dict(id="material:contact", elastic_modulus=quantity(modulus, "Pa"), provenance=PROVENANCE)
    section = dict(outside_diameter=quantity(diameter, "m"), wall_thickness=quantity(wall, "m"))
    load_case = dict(id=CASE, provenance=PROVENANCE, primitive_loads=[])
    model = dict(
        schema_version="0.9.0", document_kind="openpipestress.product_preview.model",
        analysis_status=dict(mechanics="ready_for_preview_diagnostics", professional_acceptance="not_provided",
                             rule_check="not_performed_user_rule_inputs_missing"),
        project=dict(id="project:" + name, units=units), materials=[material], combinations=[], components=[],
        nodes=[dict(id="node:" + key, position=dict(zip("xyz", xyz, strict=True)), provenance=PROVENANCE)
               for key, xyz in nodes.items()],
        pipe_segments=[{"id": "pipe:" + a + b, "material": material["id"], "section": section,
                        "y_reference": dict(x=0.0, y=1.0, z=0.0), "from": "node:" + a, "to": "node:" + b,
                        "provenance": PROVENANCE} for a, b in members],
        supports=[dict(id=ANCHOR, family="anchor", node="node:A", restraints=list(DOFS), provenance=PROVENANCE)],
        load_cases=[load_case])
    if exact:
        material.update(constitutive_basis="homogeneous_isotropic_E_nu_v1", poisson_ratio=quantity(poisson, "1"))
        section.update(mill_tolerance=quantity(0.0, "m"), corrosion_allowance=quantity(0.0, "m"))
        model["pressure_contract"] = dict(version="3.0.0", mode="exact_pressure_v3", shear_model="euler_bernoulli")
        load_case["pressure_regions"] = []
    else:
        require(name != PRESSURE, "pressure needs the declared route")
        material["shear_modulus"] = quantity(modulus / (2 * (1 + poisson)), "Pa")
    if name == PRESSURE:
        pressure_region(model, load_case, case)
    model["supports"].extend(support(item, case) for item in supports)
    for index, load in enumerate(case["primitive_loads"]):
        require(load["component"] in {"FX", "FY", "FZ"}, "unknown load direction")
        load_case["primitive_loads"].append(dict(
            id=f"load:{index}", category="concentrated_force", dimension="force",
            target=dict(type="node", node="node:" + load["node"]), direction="global_" + load["component"][1].lower(),
            magnitude=quantity(number(load, "N"), "N"), provenance=PROVENANCE))
    return dict(model=model, materials=[])
