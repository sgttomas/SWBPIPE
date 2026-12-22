"""Translate only authored actions and properties into exact-route requests."""

from ..expected.population import require

ZERO = (0, 0, 0)
FIXED = "UX UY UZ RX RY RZ"


def vector(xyz):
    return dict(zip("xyz", xyz, strict=True))


def quantity(value, unit):
    return dict(value=value, unit=unit)


def record(key, **fields):
    return dict(id=key, provenance="invented", **fields)


def support(key, node, family="anchor", axes=FIXED, **fields):
    return record(key, node=node, family=family, restraints=axes.split(), **fields)


def stop(node, direction, name="stop"):
    axis = "UX" if direction[1] == 0 else "UY"
    return support(name, node, "line_stop", axis, direction=vector(direction))


def actions(key, node, force=ZERO, moment=ZERO, line=ZERO):
    rows = []
    for values, category, dimension, unit, axis, target in (
        (force, "concentrated_force", "force", "N", "global_", dict(type="node", node=node)),
        (moment, "concentrated_moment", "moment", "N*m", "rotation_", dict(type="node", node=node)),
        (line, "distributed_force", "force_per_length", "N/m", "global_", dict(type="element", pipe=node)),
    ):
        for component, value in zip("xyz", values, strict=True):
            if value:
                direction = axis + component
                rows.append(record(key + ":" + direction, category=category, target=target, direction=direction,
                                   dimension=dimension, magnitude=quantity(value, unit)))
    return rows


def model(pipe, nodes, edges, fixed, case, loads, devices=(), reference=None):
    diameter = pipe["OD_m"]
    wall = pipe.get("wall_m")
    if wall is None:
        wall = (diameter - pipe.get("ID_m", pipe.get("bore_m"))) / 2
    section = dict(outside_diameter=quantity(diameter, "m"), wall_thickness=quantity(wall, "m"))
    for key, field in (("mill_m", "mill_tolerance"), ("corrosion_m", "corrosion_allowance")):
        if key in pipe:
            section[field] = quantity(pipe[key], "m")
    members = []
    for start, end in edges:
        along_y = all(nodes[start][i] == nodes[end][i] for i in (0, 2))
        y = reference or ((1, 0, 0) if along_y else (0, 1, 0))
        members.append(record(start + end, **{"from": start}, to=end, section=section,
                              y_reference=vector(y), material="material"))
    material = record("material", constitutive_basis="homogeneous_isotropic_E_nu_v1",
                      elastic_modulus=quantity(pipe["E_Pa"], "Pa"),
                      poisson_ratio=quantity(pipe.get("nu", pipe.get("poisson")), "1"))
    units = dict(length="m", force="N", angle="rad", pressure="Pa", stress="Pa", temperature="degC")
    return dict(materials=[], model=dict(
        schema_version="0.9.0", document_kind="openpipestress.product_preview.model",
        project=dict(id="invented", units=units),
        analysis_status=dict(mechanics="not_run", rule_check="not_run", professional_acceptance="not_requested"),
        pressure_contract=dict(version="3.0.0", mode="exact_pressure_v3", shear_model="euler_bernoulli"),
        materials=[material], nodes=[record(n, position=vector(x)) for n, x in nodes.items()],
        pipe_segments=members, supports=[support("fixed-" + n, n) for n in fixed] + list(devices),
        load_cases=[record(case, pressure_regions=[], primitive_loads=loads)]))


def cancellation(data):
    for name, case in data["cases"].items():
        geometry = data["models"][case["model"]]
        nodes = {n: [x, 0, 0] for n, x in geometry["nodes_x_m"].items()}
        holds = [support("hold", n, axes="UX UY UZ") for n in geometry.get("fixed_translations", [])]
        entered = case["actions"]
        if case["model"] == "tip":
            blocks = {x: actions(f"P{j}", "B", [0, x, 0]) for j, x in enumerate(entered["B.Fy_N"])}
        else:
            moment = entered["B.Mz_Nm"]
            blocks = {moment: actions("couple", "B", moment=[0, 0, moment])}
            for member, sign in (("AB", -1), ("BC", 1)):
                loads = entered["full_span_qy_N_per_m"][member]
                blocks[sign * 1e80] = [row for j, q in enumerate(loads)
                                      for row in actions(member + str(j), member, line=[0, q, 0])]
        for order in ("order", "cancelling_first"):
            require(sorted(blocks) == sorted(case[order]), f"{name} action order")
            loads = [row for term in case[order] for row in blocks[term]]
            yield "cancellation", name + "/" + order, model(
                geometry["pipe"], nodes, ["AB", "BC"] if holds else ["AB"], geometry["fixed"], name, loads, holds)


def bend(data):
    pipe, arc = data["pipe"], data["quarter_bend"]
    r = arc["radius_m"]
    request = model(pipe, dict(i=ZERO, j=[r, r, 0]), ["ij"], ["i"], arc["case"],
                    actions("tip", "j", moment=arc["tip_XYZ_Nm"]), reference=[1, -1, 0])
    request["model"]["components"] = [record(
        "elbow", kind="bend", node="i",
        geometry=dict(bend_geometry_source_reference="invented", bend_pipe_ref="ij", bend_radius=quantity(r, "m")),
        mechanics_interface=dict(solver_consumption="curved_bend_macro_element"),
        modifiers=dict(flexibility_factor_user_value=quantity(1, "1"), source_reference="invented",
                       sif_in_plane_user_value=quantity(pipe["factor_z"], "1"),
                       sif_out_of_plane_user_value=quantity(pipe["factor_y"], "1")))]
    return request


def frames(data):
    for name in ("parallel", "antiparallel", "up-X", "skew", "skew-down", "directed-anchor"):
        frame = data["models"][name]
        anchor = name == "directed-anchor"
        device = (support("root", "A", direction=vector(frame["direction"])) if anchor
                  else stop("B", frame["direction"]))
        yield "contact", name, model(
            data["beam"], dict(A=frame["root_m"], B=frame["tip_m"]), ["AB"], [] if anchor else ["A"],
            "tip", actions("tip", "B", frame["force_N"], frame["couple_Nm"]), [device])


def ranges(data):
    pipe = data["pipe"]
    length = pipe["length_m"]
    for name, example in data["range"].items():
        yield "restraints", name, model(
            pipe, dict(O=ZERO, B=[0, 0, length]), ["OB"], ["O"], data["case"],
            actions("point", "B", example["applied_N"]), [stop("B", example["direction"])])
    loads, devices = [], []
    for n in "BC":
        tip = data["overflow"][n]
        for j, force in enumerate([*tip["axial_actions_N"], tip["transverse_N"]]):
            loads.extend(actions(n + str(j), n, force))
        devices.extend(stop(n, row["direction"], n + key) for key, row in tip["supports"].items())
    yield "restraints", "overflow", model(
        pipe, dict(O=ZERO, B=[length, 0, 0], C=[-length, 0, 0]), ["OB", "OC"], ["O"], data["case"], loads, devices)


def requests(data):
    yield from cancellation(data["cancellation"])
    for name, case in data["balance"]["cases"].items():
        elbow = data["balance"]["models"][case["model"]]
        loads = [row for source, a in case["sources"].items()
                 for row in actions(source, a["node"], a["F_N"], a["couple_Nm"])]
        yield "balance", name, model(elbow["pipe"], elbow["nodes_m"], elbow["pipe"]["members"],
                                     [elbow["fixed"]], name, loads)
    yield from frames(data["contact"])
    yield "stress", "bend", bend(data["stress"])
    yield from ranges(data["restraints"])
    for name in ("vertical", "inclined", "large"):
        a = data["sizing"]["models"][name]
        yield "sizing", name, model(
            a["section"], dict(O=a["root_fixed_xyz_m"], H=a["H"]["tip_xyz_m"]), ["OH"], ["O"], "W",
            actions("weight", "H", a["loads"]["W"]["tip_xyz_N"]), [stop("H", a["H"]["direction_xyz"], "rigid-H")])
    beam = data["combinations"]["beam"]
    axis, y, _ = beam["frame"]
    for case, (force, moment) in beam["inputs_F_N_M_Nm"].items():
        yield "combinations", case, model(
            beam, dict(A=ZERO, B=[v * beam["L_m"] for v in axis]), ["AB"], [], case,
            actions("tip", "B", force, moment), [support("root", "A", direction=vector(axis))], reference=y)


def unilateral(node, name, rate, clearance=None):
    if clearance is None:
        law = dict(behavior="lift_off", contact_when="positive_reaction")
    else:
        law = dict(behavior="gap", closes_when="negative_displacement",
                   gap=quantity(clearance, "m"))
    return support(name, node, "nonlinear", "", nonlinear=dict(dof="UY", **law),
                   stiffness=dict(dof="UY", value=quantity(rate, "N/m")))


def support_requests(data):
    """Carry finite contact rates and leave absent hanger review inputs absent."""
    lifted = data["lifted"]
    devices, nodes = [], {"O": lifted["root_fixed_xyz_m"]}
    for node, a in lifted["contacts"].items():
        nodes[node] = a["tip_xyz_m"]
        clearance = a["clearance_m"] if a["kind"] == "gap" else None
        devices.append(unilateral(node, "s" + node, a["rate_N_per_m"], clearance))
    for case, key in (("source", "source"), ("own", "target")):
        loads = [row for n, f in lifted["tip_Fy_N"][key].items() for row in actions(n, n, [0, f, 0])]
        yield "lifted", case, model(lifted["section"], nodes, ["OA", "OB", "OC"], ["O"], case, loads, devices)

    contact = data["contact"]
    properties = contact["contact"]
    rate = properties["normal_N_per_m"]
    gap = contact["models"]["gap"]
    nodes = {"C": gap["hub_m"]}
    for i, axis in enumerate(gap["arm_directions"]):
        nodes[str(i)] = [x + y * contact["beam"]["length_m"] for x, y in zip(gap["hub_m"], axis, strict=True)]
    ends = list(nodes)[1:]
    stop_record = unilateral("C", "G", rate, gap["clearance_m"])
    stop_record["direction"] = vector(gap["direction"])
    for case, force in gap["force_N"].items():
        yield "contact", "gap/" + case, model(contact["beam"], nodes, ["C" + n for n in ends], ends,
                                             case, actions("hub", "C", force), [stop_record])
    confined = contact["models"]["confined"]
    for case in ("on", "lift"):
        loads, devices = [], []
        for n, force in confined["inputs"][case]["force_N"].items():
            loads.extend(actions(n, n, force))
            devices.extend([
                support("Z" + n, n, "line_stop", "UZ"),
                unilateral(n, "N" + n, rate),
                support("T" + n, n, "nonlinear", "",
                        nonlinear=dict(behavior="friction", dof="UX",
                                       friction_coefficient=quantity(properties["mu"], "1"),
                                       normal_reaction_source=dict(support_ref="N" + n, dof="UY")),
                        stiffness=dict(dof="UX", value=quantity(properties["tangent_N_per_m"], "N/m")))])
        nodes = dict(O=confined["root_m"], **confined["tips_m"])
        yield "contact", "confined/" + case, model(contact["beam"], nodes, ["OA", "OB"], ["O"], case, loads, devices)

    springs = data["springs"]
    loads, devices, nodes = [], [], {"O": springs["root_fixed_xyz_m"]}
    for n, arm in springs["arms"].items():
        nodes[n] = arm["tip_xyz_m"]
        loads.extend(actions(n, n, [0, arm["tip_Fy_N"], 0]))
        stiffness = dict(dof="UY", value=quantity(arm["rate_N_per_m"], "N/m"))
        cold = quantity(arm["cold_Fy_N"], "N")
        if arm["kind"] == "linear spring":
            devices.append(support("s" + n, n, "spring", "UY", stiffness=stiffness))
        else:
            variable = arm["kind"] == "variable spring"
            family = "variable_spring_hanger" if variable else "constant_effort_support"
            fields = dict(stiffness=stiffness, cold_load=cold) if variable else dict(constant_load=cold)
            hanger = dict(hanger_type=family, source_reference="invented", **fields)
            devices.append(support("s" + n, n, family, "UY", hanger=hanger))
    yield "springs", "service", model(springs["section"], nodes, [("O", n) for n in springs["arms"]],
                                      ["O"], "service", loads, devices)


def hanger_requests(data, rigid):
    """Use the actual rigid reaction and only the hardware fields given for that stage."""
    a = data["sizing"]["models"]["vertical"]
    for case, load in a["loads"].items():
        for stage, family in (("constant_load", "constant_effort_support"),
                              ("installed", "variable_spring_hanger")):
            hanger = dict(hanger_type=family, source_reference="invented")
            if stage == "installed":
                hardware = a["hardware"]
                hanger.update(cold_load=quantity(rigid, "N"), installed_load=quantity(rigid, "N"),
                              travel_range=quantity(hardware["stroke_m"], "m"),
                              stiffness=dict(dof="UY", value=quantity(hardware["rate_N_per_m"], "N/m")))
            else:
                hanger["constant_load"] = quantity(rigid, "N")
            device = support("hanger", "H", family, "UY", hanger=hanger)
            yield "sizing", f"vertical/{stage}/{case}", model(
                a["section"], dict(O=a["root_fixed_xyz_m"], H=a["H"]["tip_xyz_m"]), ["OH"], ["O"], case,
                actions(case, "H", load["tip_xyz_N"]), [device])
