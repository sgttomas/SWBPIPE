"""Independent statics for the captured planar cantilevers with one axial seat.

The closed set of requests is checked by identity before using these formulae.
The two sections in declared models have zero deductions. All loads act at
nodes, so every span has constant force and linear bending moment.
"""
from math import hypot, isfinite, pi

from product.reference.archive import identity
from product.reference.comparison import compare_expected
from .expected.population import require
from .expected.support.base import FINAL, STATE, SUP, displacement, value

STATIONS = ("end_i", "quarter_1", "midspan", "quarter_3", "end_j")
PEAK = "pipe_elastic_normal_stress_maximum_v2"
STROKE = "nonlinear_support_final_displacement"
AXES = ("Fx", "Fy", "Fz", "Mx", "My", "Mz")


def section(pipe):
    dimensions = pipe["section"]
    outer = dimensions["outside_diameter"]["value"] / 2
    inner = outer - dimensions["wall_thickness"]["value"]
    return outer, inner, pi * (outer**2 - inner**2), pi * (outer**4 - inner**4) / 4


def wrench(add, entity, x, y, moment, location="node"):
    for field, amount in zip(AXES, (x, y, 0, 0, 0, moment), strict=True):
        force = field.startswith("F")
        kind = "element_global_end_force_v1" if force else "element_global_end_moment_v1"
        add(entity, SUP if location == "node" else kind, field, location, "N" if force else "N*m", amount)
    if location == "node":
        add(entity, "support_reaction_force_magnitude_v2", "force_magnitude", location, "N", hypot(x, y))
        add(entity, "support_reaction_moment_magnitude_v2", "moment_magnitude", location, "N*m", abs(moment))


def member(add, pipe, poisson, axial, transverse, fx, fy, start, end):
    name = pipe["id"]
    wrench(add, name, -fx, -fy, -start, "end_i")
    wrench(add, name, fx, fy, end, "end_j")
    outer, inner, area, inertia = section(pipe)
    normal = axial / area
    shear = abs(transverse) * ((3 + 2 * poisson) * outer**2 + (1 + 2 * poisson) * inner**2)
    shear /= 4 * (1 + poisson) * inertia
    # With global Z as the reference, local y points out of plane and local z
    # points to the right of the member. Positive planar bending is then My.
    vertical = pipe["y_reference"]["z"] == 1
    for j, station in enumerate(STATIONS):
        moment = (start * (4 - j) + end * j) / 4
        my, mz = (moment, 0) if vertical else (0, moment)
        actions = (("axial_force", axial), ("shear_force_y", 0 if vertical else transverse),
                   ("shear_force_z", -transverse if vertical else 0), ("torsional_moment", 0),
                   ("bending_moment_y", my), ("bending_moment_z", mz))
        for field, action in actions:
            # The i-end action is opposite to the j-side cut used for stresses.
            add(name, "element_local_" + field, field, station, "N" if "force" in field else "N*m",
                -action if j == 0 else action)
        bending = abs(moment) * outer / inertia
        for field, stress in (("axial_normal_stress", normal), ("bending_normal_stress_y", my * outer / inertia),
                              ("bending_normal_stress_z", mz * outer / inertia), ("torsional_shear_stress", 0)):
            add(name, "element_local_" + field, field, station, "Pa", stress)
        add(name, "element_local_normal_stress_extreme", "sigma_plus", station, "Pa", normal + bending)
        add(name, "element_local_normal_stress_extreme", "sigma_minus", station, "Pa", normal - bending)
        add(name, "element_local_transverse_shear_stress_maximum", "tau_v_max", station, "Pa", shear)
    add(name, PEAK, "maximum_absolute_normal_stress", "governing_station", "Pa",
        abs(normal) + max(abs(start), abs(end)) * outer / inertia)


def statics(request):
    model = request["model"]
    root, *seats = model["supports"]
    a, b, c = model["nodes"]
    first, last = model["pipe_segments"]
    material, = model["materials"]
    elastic = material["elastic_modulus"]["value"]
    poisson = (material["poisson_ratio"]["value"] if "poisson_ratio" in material
               else elastic / (2 * material["shear_modulus"]["value"]) - 1)
    case, = model["load_cases"]
    fx = fy = tip = 0
    for load in case["primitive_loads"]:
        amount = load["magnitude"]["value"]
        if load["direction"] == "global_y":
            fy += amount
        else:
            fx += amount
            if load["target"]["node"] == c["id"]:
                tip += amount

    length = b["position"]["x"]
    dx, dy = c["position"]["x"] - length, c["position"]["y"]
    arm = hypot(dx, dy)
    moment = dx * fy - dy * tip
    axial, transverse = (tip * dx + fy * dy) / arm, moment / arm
    _, _, area, inertia = section(first)
    _, _, tip_area, tip_inertia = section(last)

    # Cut just above the clamp. A bearing takes all the thrust or none.
    # At zero thrust the established dense reading has the rest seated.
    states, forces = {}, {}
    for seat in seats:
        law = seat["nonlinear"]
        sense = law.get("active_when", law.get("contact_when"))
        on = (sense == "positive_reaction" and fx <= 0) or (sense == "negative_reaction" and fx > 0)
        states[seat["id"]] = int(on)
        forces[seat["id"]] = -fx if on else 0
    pull = fx + sum(forces.values())
    bx = pull * length / (elastic * area)
    for seat in seats:
        law = seat["nonlinear"]
        if law["behavior"] == "gap":
            require(bx < law["gap"]["value"], "overhang no longer has an open gap")

    # Superpose the end shear and end couple on AB. Carry that rigid motion
    # to C before adding BC's own axial extension, flexure and rotation.
    by = (fy * length**3 / 3 + moment * length**2 / 2) / (elastic * inertia)
    angle = (fy * length**2 / 2 + moment * length) / (elastic * inertia)
    u = axial * arm / (elastic * tip_area)
    v = transverse * arm**3 / (3 * elastic * tip_inertia)
    cx = bx - dy * angle + (dx * u - dy * v) / arm
    cy = by + dx * angle + (dy * u + dx * v) / arm
    slope = angle + transverse * arm**2 / (2 * elastic * tip_inertia)

    targets = {}
    bases = ["nominal_section"]
    if "corrosion_allowance" in first["section"]:
        bases.append("reduced_section")

    def add(entity, kind, component, location, unit, amount):
        for basis in bases if unit == "Pa" else [""]:
            key = entity, kind, component, location, basis
            require(key not in targets, f"duplicate expectation {key}")
            targets[key] = unit, amount

    for node, x, y, rz in ((a, 0, 0, 0), (b, bx, by, angle), (c, cx, cy, slope)):
        add(node["id"], "displacement_magnitude", None, None, "m", hypot(x, y))
        for dof, amount in zip(("UX", "UY", "UZ", "RX", "RY", "RZ"), (x, y, 0, 0, 0, rz), strict=True):
            kind = displacement(dof)
            add(node["id"], kind, kind.removeprefix("global_"), "node", "m" if dof[0] == "U" else "rad", amount)
    wrench(add, root["id"], -pull, -fy, -fy * length - moment)
    for entity, force in forces.items():
        wrench(add, entity, force, 0, 0)
        add(entity, FINAL, FINAL, "ux", "N", force)
        add(entity, STROKE, STROKE, "ux", "m", bx)
    member(add, first, poisson, pull, fy, pull, fy, fy * length + moment, moment)
    member(add, last, poisson, axial, transverse, tip, fy, moment, 0)
    return targets, states


def deltas(request, envelope):
    """If the active set changed, compare the two equilibrium positions.

    Switching between opposing stops does not move the pipe. Releasing a
    single axial seat changes translation and axial restraint force alone.
    """
    targets, states = statics(request)
    x = abs(targets["node:1", "global_nodal_displacement_x", "nodal_displacement_x", "node", ""][1])
    force = abs(targets["support:root", SUP, "Fx", "node", ""][1])
    amounts = {"translation": ("m", x), "rotation": ("rad", 0),
               "force_reaction": ("N", force), "moment_reaction": ("N*m", 0)}
    iterations, = [r["value"] for r in envelope["results"] if r["kind"] == "nonlinear_support_active_set_iteration_count"]
    require(iterations in (1, 2), "unexpected overhang iteration count")
    expected, actual = [], []
    for row in envelope["results"]:
        prefix = "nonlinear_support_observed_max_"
        if not row["kind"].startswith(prefix):
            continue
        axis = row["kind"].removeprefix(prefix).removesuffix("_delta")
        unit, target = amounts.pop(axis)
        require(row["unit"] == ("mm" if unit == "m" else unit) and row["value"] >= 0, "invalid delta")
        expected.append(value(row["id"], unit, target))
        actual.append(value(row["id"], unit, row["value"] / 1000 if unit == "m" else row["value"]))
    require(len(actual) == 4 * (iterations - 1), "missing or extra iteration deltas")
    address = dict(request=identity(request), case="case:c", reference="movement between seat positions",
                   solved=True, states=states)
    return compare_expected(dict(**address, values=expected), dict(**address, values=actual))


def compare(request, envelope):
    """Keep the base's misses visible too. Only a complete head reading can pass."""
    targets, states = statics(request)
    case, = request["model"]["load_cases"]
    address = dict(request=identity(request), case=case["id"], reference="overhang statics")
    expected, observed, found, contact = [], [], {}, []
    for row in envelope["results"]:
        name, kind, entity = row["id"], row["kind"], row["entity_ref"]
        require(row["basis_ref"] == dict(ref_type="load_case", ref_id=case["id"]), name + " wrong load case")
        amount = row["value"]
        require(type(amount) in (float, int) and isfinite(amount), name + " invalid number")
        if kind == STATE:
            require(entity not in found and row["unit"] == "state_code", name + " invalid support state")
            found[entity] = amount
            continue
        if kind == "linear_solver_mode_basis" or entity == "nonlinear_supports":
            continue
        meta = row.get("metadata", {})
        basis = meta.get("basis", "").partition("; section_basis=")[2]
        key = entity, kind, meta.get("component"), meta.get("location"), basis
        require(key in targets, f"{name} unexpected or duplicate reading {key}")
        unit, target = targets.pop(key)
        wire, scale = {"m": ("mm", 0.001), "Pa": ("MPa", 1e6)}.get(unit, (unit, 1))
        if kind == PEAK:
            wire, scale = "Pa", 1
        require(row["unit"] == wire, name + " wrong unit")
        actual = amount * scale
        expected.append(value(name, unit, target))
        observed.append(value(name, unit, actual))
        # The general force allowance can hide a spurious reaction on an
        # unloaded seat. Also check the small signed extension on its own scale.
        if (entity in states or (kind == SUP and (target == 0 or meta["component"] == "Fx"))
                or (entity == "node:1" and kind == "global_nodal_displacement_x")):
            if abs(actual - target) > abs(target) * 1e-6:
                contact.append(dict(result=name, expected=target, observed=actual))
    require(not targets, f"missing overhang readings {list(targets)[:3]}")
    report = compare_expected(dict(**address, states=states, values=expected),
                              dict(**address, solved=True, states=found, values=observed))
    return report, contact
