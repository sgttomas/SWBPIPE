"""Build the successor's additional operand trials from the recorded case definitions."""

from collections import defaultdict
from copy import deepcopy
from fractions import Fraction
import math
import struct

from ..population import require
from .check import reference
from .operands import NAME, SOURCE as FRAME_SOURCE, quantity, xyz

PACKAGE = NAME + "_completed"
SOURCE = "invented_completed_operand"
SIDES = ("operating", "sustained")
PAIRED = {"W3", "W4", "W9"}


def cases():
    source = reference(PACKAGE)
    items = source["added"] + source["builder_witnesses"]
    rows = {x["id"]: x for x in items}
    require(len(source["added"]) == 16 and len(rows) == len(items) == 21, "wrong additional witnesses")
    return rows


def number(v):
    return float(Fraction(v))


def binary(record, field="value"):
    value, = struct.unpack(">d", bytes.fromhex(record[field + "_bits"]))
    exact = record[field]
    check = number(exact[:-3]) * math.pi if exact.endswith("*pi") else number(exact)
    require(value == check and math.isfinite(value), "inconsistent binary input for " + field)
    return value


def material(name, basis, inputs):
    mat = dict(id=basis["material"], constitutive_basis="homogeneous_isotropic_E_nu_v1",
               temperature_points=[], provenance=SOURCE)
    selection = basis["selection_record"]
    temperature = selection["selection_temperature"]
    points = {temperature: basis}
    if name == "K1":
        points = inputs["frozen"]["points"]
    elif name in ("W10", "W11"):
        points = inputs[name.lower() + "_material"]["points"]
    require(selection["kind"] == basis["selection_kind"] and selection["selected_E"] == basis["E"]
            and selection["selected_nu"] == basis["nu"] and points[temperature]["E"] == basis["E"],
            "wrong additional material selection")
    for temp, point in points.items():
        nu = Fraction(point.get("nu", basis["nu"]))
        if "G" in point:
            require(Fraction(point["E"]) == 2 * Fraction(point["G"]) * (1 + nu), "inconsistent shear modulus")
        values = dict(elastic_modulus=quantity(number(point["E"]), "Pa"), poisson_ratio=quantity(float(nu), "1"))
        if "alpha" in point:
            values["thermal_expansion_coefficient"] = quantity(number(point["alpha"]), "1/degC")
        if not mat["temperature_points"]:
            mat.update(values)
        mat["temperature_points"].append(dict(**values, id="point" + temp, temperature=quantity(number(temp), "K"),
                                              provenance=SOURCE))
    return mat


def supports(rows):
    groups = defaultdict(list)
    for row in rows:
        if row["participation"] == "active":
            groups[row["identity"]].append(row)
        else:
            require(row["law"] == "free" and row["participation"] is None, "unrecognised support participation")
    for name, group in groups.items():
        first = group[0]
        family, node = first["support"].split(":")
        require(all(row["support"] == first["support"] and row["law"] == first["law"] for row in group),
                "mixed device identity")
        support = dict(id=name, node=node, family=family, restraints=[r["dof"] for r in group], provenance=SOURCE)
        if first["law"] == "spring":
            stiffness = binary(first["parameters"], "stiffness")
            support["stiffness"] = dict(dof=first["dof"], value=quantity(stiffness, "N/m"))
        else:
            require(first["law"] == "rigid", "unknown support law")
        yield support


def loads(case, data):
    require(not data["fixed_loads"], "unmapped fixed loads")
    for i, row in enumerate(data["pressure_regions"]):
        require(not row["connector_members"], "unexpected connector")
        terminals = [dict(node_ref=t["node"], closure_transfer=t["closure_transfer"], provenance=SOURCE)
                     for t in row["terminals"]]
        case["pressure_regions"].append(dict(
            id=f"p{i}", terminals=terminals, member_pipe_ids=row["pipe_members"],
            pressure=quantity(binary(row, "pressure"), "Pa"), pressure_basis="internal_differential_zero_external_v1",
            provenance=SOURCE))
    for row in data["primitives"]:
        kind, name = row["target"].split(":")
        require(kind in ("node", "pipe"), "invalid primitive target")
        target = dict(type="node", node=name) if kind == "node" else dict(type="element", pipe=name)
        thermal = row["category"] == "thermal"
        require(not thermal or row["unit"] == "K", "unexpected temperature interval")
        case["primitive_loads"].append(dict(
            id=row["id"], category=row["category"], dimension=row["dimension"],
            direction="global_x" if thermal else row["direction"], target=target,
            magnitude=quantity(binary(row), "degC" if thermal else row["unit"]), provenance=SOURCE))
    if data["generated"]:
        row, = data["generated"]
        wind = row["inputs"]
        require(row["kind"] == "wind" and wind["exposed_diameter"] == "1/4", "wrong wind basis")
        settings = dict(pressure=quantity(binary(wind, "pressure"), "Pa"),
                        shape_factor=quantity(number(wind["shape_factor"]), "1"), direction=wind["direction"])
        if "extent" in row:
            start, end = (quantity(number(bound), "1") for bound in row["extent"])
            settings["exposed_spans"] = [dict(pipe_ref=row["target"], start_fraction=start, end_fraction=end)]
        else:
            settings["exposed_pipe_refs"] = [row["target"]]
        case["equivalent_static"] = dict(wind=settings, provenance=SOURCE)


def reference_member(pipe):
    return dict(pipe_ref=pipe, provenance=SOURCE, basis=dict(kind="direct_strain_reference"), fit=dict(kind="none"))


def analysis(model, case, key, members, elements, ledger):
    model["reference_configurations"] = [dict(id=key, label=key, member_references=members,
                                               geometry_ref=dict(kind="authored_model_geometry"), provenance=SOURCE)]
    devices = [dict(participation=dict(kind="active_model_device"), support_ref=s["id"]) for s in model["supports"]]
    case["analysis_state"] = dict(contract="openpipestress.load_reference_state/1.0.0",
                                  reference_configuration_ref=key, history=dict(kind="independent_equilibrium"),
                                  element_states=elements, support_states=devices, load_sources=ledger, provenance=SOURCE)


def selection(case, material_id):
    if "modulus_basis_temperature" in case:
        return dict(kind="temperature_interpolation", material_ref=material_id,
                    temperature=case["modulus_basis_temperature"], interpolation="piecewise_linear",
                    extrapolation="forbidden")
    return dict(kind="exact_point", material_ref=material_id, point_ref=case["modulus_basis_ref"])


def bar_state(model, case, data):
    mat, = model["materials"]
    chosen = selection(case, mat["id"])
    case.pop("modulus_basis_temperature", None)
    case.pop("modulus_basis_ref", None)
    state, = data["member_states"] or [{}]
    member = reference_member("AB")
    element = dict(pipe_ref="AB", material_selection=chosen,
                   thermal_state=dict(kind="unchanged_reference", provenance=SOURCE))
    if state:
        require(state["member"] == "AB", "unexpected state member")
        op = state["operands"]
        if state["kind"] == "constant_alpha_interval":
            element["thermal_state"] = dict(kind=state["kind"], coefficient=quantity(number(op["alpha"]), "1/degC"),
                                            temperature_change=quantity(number(op["interval"]), "degC"),
                                            coefficient_meaning="engineering_interval", provenance=SOURCE)
        else:
            law = op["expansion_law"]
            require(state["kind"] == "free_length_state" and law["definition"] == "secant_constant",
                    "unexpected thermal state")
            element["analysis_basis_override"] = dict(
                reason="The invented bar specifies the W point at 293 K independently of the thermal state.",
                provenance=SOURCE)
            mat["expansion_laws"] = [dict(id="law", definition="engineering_secant", provenance=SOURCE,
                                           data=dict(kind="constant", coefficient=quantity(number(law["constant"]), "1/K")),
                                           datum_temperature=quantity(number(law["datum"]), "K"))]
            member["basis"] = dict(kind="temperature_reference",
                                   installation_temperature=quantity(number(op["installation_temperature"]), "K"))
            if state["fit"]["kind"] == "fit_strain":
                member["fit"] = dict(kind="fit_strain", strain=quantity(number(state["fit"]["strain"]), "1"))
            element.update(operating_temperature=quantity(number(op["operating_temperature"]), "K"),
                           thermal_state=dict(kind="free_length_state", expansion_law_ref="law"))
    ledger = [dict(factor=binary(row, "factor"), source_ref=row["primitive"]) for row in data["ledger"] or ()]
    if not data["ledger"]:
        ledger = [dict(source_ref=row["id"], factor=1.0) for row in case["primitive_loads"]]
    analysis(model, case, state.get("reference_configuration", "ref"), [member], [element], ledger)
    for motion in data["motions"]:
        support, = [s for s in data["supports"] if s["support"] == motion["support"]]
        device, = [s for s in case["analysis_state"]["support_states"] if s["support_ref"] == support["identity"]]
        require(motion["dof"] == support["dof"] == "UX" and motion["authored"], "wrong motion")
        field = {"spring_base": "base_motion", "rigid_boundary": "boundary_motion"}[motion["field"]]
        device[field] = [dict(dof="UX", value=quantity(binary(motion), "m"),
                              meaning="absolute_reference_displacement")]


def construct(item, side):
    inputs = reference(PACKAGE)["inputs"]
    name, data = item["id"], item[side]
    frame = name in {"K1", "W11"}
    if frame:
        points = inputs["frozen"]["models"]["M1"]["nodes"]
    else:
        length = (inputs["frozen"]["models"]["M0"]["nodes"]["B"][0] if name == "F1"
                  else inputs["shared_w"]["length_m"])
        points = {n: [i * Fraction(length), 0, 0] for i, n in enumerate("ABC"[:len(data["basis"]) + 1])}
    nodes = [dict(id=n, position=xyz(map(number, point)), provenance=FRAME_SOURCE if frame else SOURCE)
             for n, point in points.items()]
    case = dict(id=data["case_id"], primitive_loads=[], pressure_regions=[], provenance=SOURCE)
    require(case["id"] == side[0].upper(), "wrong operand case")
    model = dict(document_kind="openpipestress.product_preview.model", schema_version="0.9.0",
                 project=dict(id=name, units=dict(length="m", angle="rad", force="N", temperature="degC",
                                                  stress="Pa", pressure="Pa")),
                 analysis_status=dict(mechanics="ready_for_preview_diagnostics", professional_acceptance="not_provided",
                                      rule_check="not_performed_user_rule_inputs_missing"),
                 nodes=nodes, pipe_segments=[], materials=[], supports=list(supports(data["supports"])),
                 components=[], sections=[], condition_sets=[], spectra=[], combinations=[], load_cases=[case],
                 pressure_contract=dict(version="3.0.0", mode="exact_pressure_v3", shear_model="euler_bernoulli"))
    if data["pressure_elongation"]:
        model["model_settings"] = dict(pressure_elongation=dict(operating_load_cases=[case["id"]]))
    materials = {}
    for pipe, basis in data["basis"].items():
        mat = material(name, basis, inputs)
        require(materials.setdefault(mat["id"], mat) == mat, "inconsistent material identity")
        temp = basis["selection_record"]["selection_temperature"]
        if basis["selection_kind"] in ("exact_basis_reference", "exact_point"):
            case["modulus_basis_ref"] = "point" + temp
        else:
            require(basis["selection_kind"] in ("solve_temperature", "temperature_interpolation"), "unknown basis")
            case["modulus_basis_temperature"] = quantity(int(temp) if name == "W10" else number(temp), "K")
        section = {key: quantity(number(basis["section"][field]), "m") for key, field in (
            ("wall_thickness", "wall"), ("outside_diameter", "outside_diameter"),
            ("mill_tolerance", "mill_tolerance"), ("corrosion_allowance", "corrosion_allowance"))}
        model["pipe_segments"].append(dict({"from": pipe[0]}, id=pipe, to=pipe[1], y_reference=xyz([0., 0., 1.]),
                                           section=section, material=mat["id"], provenance=SOURCE))
    model["materials"] = list(materials.values())
    loads(case, data)
    if data["member_states"] or data["ledger"] or name in PAIRED | {"X3", "W10", "X4"}:
        bar_state(model, case, data)
    return dict(model=model, materials=[])


def companion(body, operating):
    combined = deepcopy(body)
    model = combined["model"]
    other = operating["model"]
    for key in model.keys() - {"project", "materials", "load_cases", "reference_configurations"}:
        require(model[key] == other[key], "companion changes " + key)
    material, = model["materials"]
    require([{k: v for k, v in material.items() if k != "expansion_laws"}] == other["materials"],
            "companion changes material")
    if model["reference_configurations"] != other["reference_configurations"]:
        model["reference_configurations"].extend(deepcopy(other["reference_configurations"]))
    sibling, = deepcopy(other["load_cases"])
    if model["project"]["id"] == "X4":
        sibling["id"] = "companion_W3_O"
    model["load_cases"].append(sibling)
    return combined


def alternate_basis(body):
    trial = deepcopy(body)
    model = trial["model"]
    case, = model["load_cases"]
    mat, = model["materials"]
    members, elements = [], []
    for pipe in model["pipe_segments"]:
        key = pipe["id"]
        members.append(reference_member(key))
        thermal, = [r for r in case["primitive_loads"] if r["target"].get("pipe") == key]
        require(thermal["category"] == "thermal", "unexpected K1 member action")
        elements.append(dict(pipe_ref=key, material_selection=selection(case, mat["id"]), thermal_state=dict(
            kind="constant_alpha_interval", coefficient=mat["thermal_expansion_coefficient"],
            temperature_change=thermal["magnitude"], coefficient_meaning="engineering_interval", provenance=SOURCE)))
    case.pop("modulus_basis_ref", None)
    case.pop("modulus_basis_temperature", None)
    case["primitive_loads"] = [r for r in case["primitive_loads"] if r["category"] != "thermal"]
    ledger = [dict(factor=1.0, source_ref=r["id"]) for r in case["primitive_loads"]]
    analysis(model, case, "ref", members, elements, ledger)
    return trial


def requests(item, rows):
    name = item["id"]
    operating, sustained = (construct(item, side) for side in SIDES)
    if name in PAIRED:
        combined = deepcopy(operating)
        first, second = combined["model"], sustained["model"]
        require({key for key in first if first[key] != second[key]} == {"load_cases"}, "different pair models")
        first["load_cases"].extend(second["load_cases"])
        yield "joint", combined
    elif name == "X3":
        control = construct(rows["W3"], "sustained")
        require({k for k in sustained["model"] if sustained["model"][k] != control["model"][k]} == {"project"},
                "wrong X3 resting device")
        yield "O", operating
        yield "S", companion(sustained, construct(rows["W3"], "operating"))
    else:
        yield "O", operating
        yield "S", sustained
    if name == "W5":
        nodal = deepcopy(operating)
        case, = nodal["model"]["load_cases"]
        del case["equivalent_static"]
        yield "nodal", nodal
    if name in ("K1", "X4"):
        for key, body in (("alternative_O", operating), ("alternative_S", sustained)):
            yield key, alternate_basis(body) if name == "K1" else companion(body, construct(rows["W3"], "operating"))
