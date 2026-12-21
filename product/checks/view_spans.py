"""Compare a change of case on a spatial cantilever with cut equilibrium and the submitted scene."""
from copy import deepcopy
import json
import math
import struct

from product.reference.comparison import compare_expected
from .view_drawing import shape, single
from .view_readings import binary, displayed, require, sign
from .view_supports import in_profile, profile_context


NODES = tuple(f"n{i}" for i in range(6))
PIPES = tuple(f"p{i}" for i in range(1, 6))
POINTS = ((0, 0, 0), (.36, .48, .8), (1.16, 1.08, .8), (1.16, 1.88, 1.4),
          (1.76, 1.88, 2.2), (2.56, 1.28, 2.2))
LOADS = {"out": ((800, -530, 560), (-180, 450, -350)),
         "back": ((-540, 920, -760), (365, -540, 110))}
ACTIONS = ("Fx", "Fy", "Fz", "Mx", "My", "Mz")
PEAKS = {
    "global_nodal_rotation_x": ("rotation", "n3", "rad", 6),
    "element_local_axial_force": ("force", "p5", "N", 25),
    "element_local_bending_moment_y": ("moment", "p2", "N*m", 25),
    "element_local_normal_stress_extreme": ("stress", "p1", "Pa", 100),
}


def add(*vectors):
    return tuple(map(math.fsum, zip(*vectors, strict=True)))


def scale(amount, vector):
    return tuple(amount * x for x in vector)


def difference(left, right):
    return add(left, scale(-1, right))


def dot(left, right):
    return math.fsum(a * b for a, b in zip(left, right, strict=True))


def cross(left, right):
    x, y, z = left
    a, b, c = right
    return y*c - z*b, z*a - x*c, x*b - y*a


def independent(force, couple):
    """Integrate the free-side moment along each uniform span in global coordinates."""
    area = math.pi * (.2**2 - .18**2) / 4
    inertia = math.pi * (.2**4 - .18**4) / 64
    elastic = 200e9
    shear = elastic / (2 * 1.3)
    displacement = rotation = (0, 0, 0)
    translations = [displacement]
    rotations = [rotation]
    for start, end in zip(POINTS[:-1], POINTS[1:], strict=True):
        delta = difference(end, start)
        length = math.hypot(*delta)
        axis = scale(1 / length, delta)
        moment = add(couple, cross(difference(POINTS[-1], start), force))
        torsion = scale(dot(moment, axis), axis)
        curvature = add(scale(1 / (2 * shear * inertia), torsion),
                        scale(1 / (elastic * inertia), difference(moment, torsion)))
        gradient = scale(1 / (elastic * inertia), cross(force, axis))
        integral = add(scale(length, rotation), scale(length**2 / 2, curvature), scale(length**3 / 6, gradient))
        extension = scale(length * dot(force, axis) / (elastic * area), axis)
        displacement = add(displacement, cross(integral, axis), extension)
        rotation = add(rotation, scale(length, curvature), scale(length**2 / 2, gradient))
        translations.append(displacement)
        rotations.append(rotation)
    reaction = scale(-1, force) + scale(-1, add(couple, cross(POINTS[-1], force)))
    return translations, rotations, reaction


def check_inputs(view, *, guided=False):
    records = view["document"]["records"]
    project = view["document"]["project"]["fields"]
    for key, want in (("shear_model", "euler_bernoulli"), ("pressure_treatment", "exact_pressure_v3"), ("up", "+Z")):
        require(project[key]["entered"]["value"] == want, "five-span project " + key)
    fields = {row["id"]: {k: f["entered"]["value"] for k, f in row["fields"].items() if "entered" in f}
              for row in records}
    require(len(records) == len(fields) == (22 if guided else 20), "five-span input population")
    points = {point["id"]: tuple(point["metres"]) for point in view["geometry"]["points"]}
    require(points == dict(zip(NODES, POINTS, strict=True)), "five-span geometry")
    for i in range(5):
        span = fields[f"p{i+1}"]
        require((span["from_node"], span["to_node"], span["section"], span["material"]) ==
                (NODES[i], NODES[i+1], "section", "material"), "wrong span " + str(i+1))
    require(fields["clamp"] == dict(node="n0", family="anchor", restraints=["UX","UY","UZ","RX","RY","RZ"]),
            "five-span anchor")
    require(fields["material"]["elastic_modulus"] == dict(unit="GPa", value=200)
            and fields["material"]["poisson_ratio"] == dict(unit="1", value=.3), "five-span material")
    for label, value in (("outside_diameter", 200), ("wall_thickness", 10), ("corrosion_allowance", 0)):
        require(fields["section"][label] == dict(unit="mm", value=value), label)
    loads = dict(LOADS)
    if guided:
        loads["out"] = ((500, -530, 560), (-180, 450, -350))
        require(fields["hold"] == {**fields["clamp"], "node":"n5"}, "second anchor")
        require(fields["slide"] == dict(family="guide", node="n4", restraints=["UY","UZ"]), "guide")
    for name, actions in loads.items():
        case = fields[name]
        require(case["pressure_regions"] == [] and case["loads"] == [name+"-force", name+"-moment"], name)
        for kind, vector, unit in zip(("force", "moment"), actions, ("N","N*m"), strict=True):
            load = {kind+"_"+a: dict(unit=unit, value=v) for a, v in zip("xyz", vector, strict=True)}
            require(fields[name+"-"+kind] == dict(node="n2" if guided else "n5", axes="model", **load),
                    name + " " + kind)
    return loads


def readings(events, case, identity, table):
    values, ids, labels = {}, {}, {}
    for event in events:
        array, kind = event["array"], event["kind"]
        require(event["current"] and array["identity"] == identity and array["combine"] == "signed_component",
                f"{case} stale or unsigned {kind}")
        support = kind == "support_reaction_component_v2"
        require(array["place"] == ("support" if support else "node") and len(array["entries"]) == 6, kind)
        for entry, (ordinal, original, converted) in zip(array["entries"], event["bits"], strict=True):
            row = entry["row"]
            meta = row["metadata"]
            require(row["kind"] == kind and ordinal == entry["ordinal"] and
                    row["basis_ref"] == dict(ref_type="load_case", ref_id=case), case + " " + row["id"])
            require(meta["coordinate_system"] == "global" and meta["location"] == "node", row["id"] + " axes")
            if support:
                key = meta["component"]
                require(key in ACTIONS and row["entity_ref"] == "clamp" and
                        meta["sign_convention"].startswith("support-on-pipe;"), "support action " + key)
                unit = "N" if key.startswith("F") else "N*m"
            else:
                axis = kind[-1]
                require(kind == "global_nodal_displacement_" + axis and axis in "xyz" and
                        meta["component"] == "nodal_displacement_" + axis, "translation axis")
                key, unit = row["entity_ref"] + "-" + axis, "mm"
            value, si = binary(original), binary(converted)
            label = displayed(value) + " " + unit
            require(key not in values and row["unit"] == unit and entry["si_unit"] == (unit if support else "m")
                    and si == (value if support else value * .001), case + " units or duplicate " + key)
            require(entry["shown"] == label == table[case+"-"+key+"-value"], case + " table " + key)
            values[key], ids[key], labels[key] = si, row["id"], label
    translations, _, reaction = independent(*LOADS[case])
    wanted = {node+"-"+axis: v for node, vector in zip(NODES, translations, strict=True)
              for axis, v in zip("xyz", vector, strict=True)}
    wanted.update(zip(ACTIONS, reaction, strict=True))
    require(wanted.keys() == values.keys() and len(set(ids.values())) == len(wanted), case + " row identities")

    def sample(numbers):
        kinds = {"F": ("force","N"), "M": ("moment","N*m"), "n": ("displacement","m")}
        return dict(reference="five spans", solved=True, states={}, request=identity["state"], case=case,
                    values=[dict(id=k, kind=kinds[k[0]][0], unit=kinds[k[0]][1], value=v) for k,v in numbers.items()])

    checked = compare_expected(sample(wanted), sample(values))
    require(checked.passed and len(checked.measurements) == len(wanted), f"{case} CON-02 {checked.failures}")
    return values, ids, labels


def nodes(scene, layer, role):
    found = {}
    for mesh in scene["meshes"]:
        if mesh["layer"] != layer or mesh["role"] != role:
            continue
        kind, node = json.loads(mesh["key"])
        if kind != "node":
            continue
        require(node not in found and not mesh["name"].endswith("-dimmed"), "duplicate or dimmed " + node)
        found[node] = mesh
    require(found.keys() == set(NODES), "incomplete " + role)
    return found


def colours(step, case, axis, values, palette):
    require(step["colour"] == f"Nodal displacement {axis.upper()} · load_case:{case}", "wrong colour key")
    meshes = nodes(step["scene"], "model", "node")
    order = sorted(NODES, key=lambda n: values[n+"-"+axis])
    rgb = [meshes[node]["colour"] for node in order]
    for theme in ("light", "dark"):
        ends = [int(palette["result.scale." + k][theme][1:], 16) for k in ("1","7")]
        if [rgb[0], rgb[-1]] != ends:
            continue
        # Why: The green channel is strictly ordered across both themes of this scale.
        green = [(value >> 8) & 255 for value in rgb]
        require(len(set(green)) == len(NODES) and green == sorted(green, reverse=theme=="light"),
                f"{case} {axis} colour order")
        return
    raise ValueError(f"{case} {axis} colour endpoints")


def shape_of_case(step, view, values, ids):
    scene, applied = step["scene"], step["deformation"]
    require(not scene["leaders"], "stale reaction attachment on displaced shape")
    profile_context(scene, None, ["clamp"], PIPES)
    require(scene["calls"] > 0 and scene["width"] > 0 and scene["height"] > 0, "no submitted frame")
    shape(scene,view)
    factor = applied["factor"]
    require(math.isfinite(factor) and factor > 0 and applied["phase"] == 1, "invalid magnification")
    for key in ("offsets", "positions", "sources"):
        require(set(applied[key]) == set(NODES), "incomplete " + key)
    model = nodes(scene, "model", "node")
    moved = nodes(scene, "result", "deformedShape")
    ratios, readings, offsets = {}, {}, {}
    for node, point in zip(NODES, POINTS, strict=True):
        require(applied["sources"][node] == [ids[node+"-"+axis] for axis in "xyz"], "wrong source " + node)
        for i, axis in enumerate("xyz"):
            key = node + "-" + axis
            offset = applied["offsets"][node][axis]
            coordinate = applied["positions"][node][axis]
            require(offset == factor * values[key] and coordinate == point[i] + offset, "wrong factor " + key)
            origin = scene["origin"][axis]
            original = model[node]["matrix"][12+i]
            displaced = moved[node]["matrix"][12+i]
            require(displaced == single(coordinate - origin), "drawn coordinate " + key)
            delta = displaced - original
            require(sign(delta) == sign(values[key]), "drawn direction " + key)
            if node == "n0":
                require(offset == delta == 0, "anchor moved")
            else:
                require(values[key] != 0, "missing direction " + key)
                readings[key] = abs(values[key])
                offsets[key] = abs(delta)
                ratios[key] = (original, displaced, delta / values[key])
    require(len(set(readings.values())) == len(set(offsets.values())) == 15, "ambiguous component order")
    require(sorted(readings,key=readings.get) == sorted(offsets,key=offsets.get), "different displacement order")
    return ratios


def arrows(step, values):
    require("Support on pipe · global axes" in step["bodies"], "missing support action convention")
    for name, keys in [("force", ACTIONS[:3]), ("moment", ACTIONS[3:])]:
        vector = [values[key] for key in keys]
        for part, count in [("shaft",1), ("head",2 if name == "moment" else 1)]:
            label = "viewport-reaction-" + name + "-" + part
            meshes = [m for m in step["scene"]["meshes"] if m["layer"] == "result" and m["name"] == label]
            require(len(meshes) == count, label)
            for mesh in meshes:
                require(json.loads(mesh["key"]) == ["support","clamp"], label + " placement")
                direction = mesh["matrix"][4:7]
                lower, upper = 0, math.inf
                for key, d, v in zip(keys, direction, vector, strict=True):
                    require(v and sign(d) == sign(v) and single(d) == d, "wrong arrow sign or precision " + key)
                    # Why: One positive length must explain all three directions after Float32 rounding.
                    bits = int.from_bytes(struct.pack(">f", abs(d)), "big")
                    below, above = [struct.unpack(">f", i.to_bytes(4, "big"))[0] for i in (bits-1, bits+1)]
                    lower = max(lower, (below + abs(d)) / (2 * abs(v)))
                    upper = min(upper, (above + abs(d)) / (2 * abs(v)))
                    require(lower <= upper, "wrong arrow direction " + key)


def reject(function, *arguments):
    try:
        function(*arguments)
    except ValueError:
        return
    raise ValueError("a broken five-span witness passed " + function.__name__)


def adverse(step, view, values, ids, case, axis, palette):
    changed = deepcopy(step)
    changed["deformation"]["offsets"]["n3"]["y"] *= 2
    reject(shape_of_case, changed, view, values, ids)
    changed = deepcopy(step)
    changed["deformation"]["sources"]["n1"].reverse()
    reject(shape_of_case, changed, view, values, ids)
    changed = deepcopy(step)
    moved = nodes(changed["scene"], "result", "deformedShape")
    moved["n2"]["matrix"][12] = moved["n4"]["matrix"][12]
    reject(shape_of_case, changed, view, values, ids)
    changed = deepcopy(step)
    marks = nodes(changed["scene"], "model", "node")
    marks["n2"]["colour"], marks["n4"]["colour"] = marks["n4"]["colour"], marks["n2"]["colour"]
    reject(colours, changed, case, axis, values, palette)
    reject(arrows, dict(step, bodies=[]), values)
    reject(arrows, step, dict(values, Fy=-values["Fy"]))
    reject(arrows, step, dict(values, Mz=2*values["Mz"]))


def expected_peak(case, quantity):
    """Resolve the free-side wrench at the specified section, with end actions in their stated senses."""
    force, couple = LOADS[case]
    if quantity == "rotation":
        return independent(force, couple)[1][3][0]
    if quantity == "force":
        return dot(force, difference(POINTS[5], POINTS[4]))
    if quantity == "moment":
        # Why: Member two's local Y is global Z. The i-end is the opposite face of the quarter cut.
        station = POINTS[1] if case == "out" else (.56, .63, .8)
        moment = add(couple, cross(difference(POINTS[5], station), force))
        return -moment[2] if case == "out" else moment[2]
    require(quantity == "stress", quantity)
    axis = POINTS[1]
    area = math.pi * (.2**2 - .18**2) / 4
    inertia = math.pi * (.2**4 - .18**4) / 64
    moment = add(couple, cross(POINTS[5], force))
    bending = difference(moment, scale(dot(moment,axis), axis))
    return dot(force, axis) / area + math.hypot(*bending) * .1 / inertia


def check_peak(event, case, kind, identity, steps, table, palette):
    quantity, place, unit, count = PEAKS[kind]
    tag = case + "-peak-" + quantity
    array = event["array"]
    require(event["kind"] == kind and event["current"] and array["identity"] == identity, tag + " source")
    entries = array["entries"]
    require(len(entries) == count == len({r["row"]["id"] for r in entries}), tag + " rows")
    values = {}
    for entry, (index, stored, si) in zip(entries, event["bits"], strict=True):
        row = entry["row"]
        require(row["kind"] == kind and row["basis_ref"] == dict(ref_type="load_case", ref_id=case), tag + " case")
        require(entry["ordinal"] == index and entry["si_unit"] == unit, tag + " units")
        require(entry["shown"] == displayed(binary(stored)) + " " + row["unit"], tag + " display")
        values[row["id"]] = binary(si)
    maximum = max(values.values())
    places = {r["row"]["entity_ref"] for r in entries if values[r["row"]["id"]] == maximum}
    require(places == {place}, tag + " maximum")
    source = steps[tag+"-value"]["rowId"]
    require(values.get(source) == maximum, tag + " result identity")
    selected = next(r for r in entries if r["row"]["id"] == source)
    step = steps[tag+"-place-frame"]
    require(not step["scene"]["leaders"], "stale reaction attachment on " + tag)
    require(step["colour"] == array["quantity"] + " · load_case:" + case, tag + " legend")
    require(table[tag+"-quantity"] == array["quantity"] and table[tag+"-entity"] == table[tag+"-place-frame"] == place,
            tag + " table")
    label = table[tag+"-value"]
    require(selected["shown"] == label and table[tag+"-case"] == "load_case:" + case, tag + " reading")
    metadata = selected["row"]["metadata"]
    require(metadata["component"] == table[tag+"-axis"] and
            metadata["coordinate_system"] == table[tag+"-frame"], tag + " axes")
    if quantity == "stress":
        require(maximum == max(map(abs,values.values())) and step["scale"] == ["0 MPa", "|"+label+"|"], tag)
    else:
        require(table[tag+"-maximum"] == label, tag + " displayed maximum")
    role = "node" if quantity == "rotation" else "pipe"
    locations = [m for m in step["scene"]["meshes"] if m["layer"] == "model" and m["role"] == role]
    require(len(locations) == (6 if role=="node" else 5), tag + " positions")
    meshes = {json.loads(m["key"])[1]: m for m in locations}
    require(set(meshes) == {r["row"]["entity_ref"] for r in entries}, tag + " drawn places")
    require(not any(m["name"].endswith("-dimmed") for m in locations), tag + " dimmed")
    ends = {int(palette["result.scale.7"][theme][1:],16) for theme in ("light","dark")}
    require({key for key,m in meshes.items() if m["colour"] in ends} == {place}, tag + " colour")

    def sample(value):
        return dict(reference="five spans", solved=True, states={}, request=identity["state"], case=case,
                    values=[dict(id=tag, kind=quantity, unit=unit, value=value)])

    result = compare_expected(sample(expected_peak(case,quantity)), sample(maximum))
    require(result.passed and len(result.measurements) == 1, f"{tag} CON-02 {result.failures}")
    return place


def check_spans(work):
    report = json.loads((work / "five-spans.json").read_bytes())
    events = [json.loads(line) for line in (work / "five-spans.readings").read_bytes().splitlines()]
    require(len(events) == 17, "expected twelve vector arrays and five chosen quantities")
    palette = json.loads((work / "product/window/shell/src/design/tokens.json").read_bytes())["color"]
    view = report["model"]
    check_inputs(view)
    steps = {row["id"]:row for row in report["steps"]}
    table = {key:row["observed"][0]["value"] for key, row in steps.items()}
    solve = steps["solve-both"]["solve"]
    require(solve["native"]["current"] and solve["native"]["available"] and
            solve["native"]["solved"] == view["revision"], "wrong five-span solve")
    identity = dict(solve=solve["job"], revision=view["revision"], state=view["state"])
    extra = [event for event in events if event["kind"] in PEAKS]
    events = [event for event in events if event["kind"] not in PEAKS]
    require(len(events) == 12 and len(extra) == 5, "wrong result array population")
    previous, sources = {}, {}
    for index, (tag, case) in enumerate([("first","out"), ("other","back"), ("again","out")]):
        arrays = events[4*index:4*index+4]
        values, ids, labels = readings(arrays, case, identity, table)
        require(previous.setdefault(case, values) == values, "return to first case changed the solve")
        require(table[tag+"-case"] == "load_case:" + case, "wrong selected case")
        require(sources.setdefault(case, ids) == ids, "different source row for " + case)
        for node in NODES[1:]:
            vector = [values[node+"-"+axis] for axis in "xyz"]
            require(min(vector) < 0 < max(vector), "need both signs at " + node)
        for action in ACTIONS:
            require(table[tag+"-"+action] == labels[action], "wrong support value " + action)
        profile = steps[tag+"-submitted-reactions"]
        arrows(profile, values)
        in_profile(profile["scene"], "clamp")
        profile_context(profile["scene"], "clamp", ["clamp"], PIPES)
        for axis in "xyz":
            prefix = tag+"-"+axis.upper()
            require(table[tag+"-U"+axis.upper()] == labels["n5-"+axis], "wrong tip value " + axis)
            low, *_, high = sorted(NODES, key=lambda n: values[n+"-"+axis])
            for suffix, value in [("-low",labels[low+"-"+axis]), ("-start",low),
                                  ("-high",labels[high+"-"+axis]), ("-case-frame",high)]:
                require(table[prefix+suffix] == value, "wrong scale " + prefix + suffix)
            step = steps[prefix+"-case-frame"]
            ratios = shape_of_case(step, view, values, ids)
            stale = dict(step, scene=dict(step["scene"], leaders=profile["scene"]["leaders"]))
            reject(shape_of_case, stale, view, values, ids)
            colours(step, case, axis, values, palette)
            arrows(step, values)
            adverse(step, view, values, ids, case, axis, palette)
            if axis == "x":
                numbers = [v[2] for v in ratios.values()]
                spread = max(numbers) - min(numbers)
                print(f"{tag} {case} Float32 local coordinates before, after, ratio (spread {spread})", ratios)
    require(previous["out"] != previous["back"], "case change did not change results")
    places = {table["first-X-case-frame"]}
    expected = [("out", kind) for kind in PEAKS] + [("back", "element_local_bending_moment_y")]
    for event, (case, kind) in zip(extra, expected, strict=True):
        site = check_peak(event, case, kind, identity, steps, table, palette)
        if case == "out":
            places.add(site)
        key = case+"-peak-"+PEAKS[kind][0]+"-value"
        reject(check_peak, event, case, kind, identity, steps, {**table,key:"0"}, palette)
        frame = case+"-peak-"+PEAKS[kind][0]+"-place-frame"
        stale = deepcopy(steps[frame])
        stale["scene"]["leaders"] = steps["first-submitted-reactions"]["scene"]["leaders"]
        reject(check_peak, event, case, kind, identity, {**steps,frame:stale}, table, palette)
    require(len(places) == 5, "the five peak quantities must distinguish five places")
    reject(readings, events[4:8], "out", identity, table)
    reject(readings, events[:4], "out", identity, {**table, "out-n1-y-value": "0.00000 mm"})
    return len(steps)
