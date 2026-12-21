"""Check the cantilever against its independent hand calculation and submitted geometry."""
from copy import deepcopy
import json
import math
import struct

from product.reference.comparison import compare_expected


COLUMNS = ("UX", "UY", "UZ", "Fx", "Fy", "Fz", "Mx", "My", "Mz")
UNITS = ("m", "N", "N*m")
QUANTITIES = ("displacement", "force", "moment")
BASIS = {"ref_type": "load_case", "ref_id": "tip-load"}


def require(condition, reason):
    if not condition:
        raise ValueError(reason)


def calculation(document):
    hand = document["calculation"]
    length = hand["length_m"]
    diameter, wall, e = hand["outer_m"], hand["wall_m"], hand["E_Pa"]
    force = hand["applied_N"]
    require((length, diameter, wall, e, force) == (2, .2, .01, 200e9, [0, 1000, -400]), "hand inputs")
    inertia = math.pi * (diameter**4 - (diameter - 2 * wall)**4) / 64
    movement = [f * length**3 / (3 * e * inertia) for f in force]
    support = [-f for f in force]
    moment = [0, length * force[2], -length * force[1]]
    require(inertia == hand["I_m4"] and movement == hand["translation_m"], "section or translation")
    require(support == hand["support_on_pipe_N"] and moment == hand["support_on_pipe_Nm"], "support action")
    return movement + support + moment


def check_model(view):
    rows = view["document"]["records"]
    ids = {row["id"]: row["kind"] for row in rows}
    require(len(rows) == 8 and ids == dict(material="material", section="section", a="node", b="node",
            span="pipe", fixed="support", pull="point_load", **{"tip-load": "case"}), "cantilever identities")
    def entered(row):
        return {key: entry["entered"]["value"] for key, entry in row["fields"].items() if "entered" in entry}
    project = entered(view["document"]["project"])
    require(project == dict(up="+Z", pressure_treatment="exact_pressure_v3", shear_model="euler_bernoulli"),
            "pressure treatment, axes or shear model")
    records = {row["id"]: entered(row) for row in rows}
    require(records["material"]["elastic_modulus"] == dict(value=200, unit="GPa"), "modulus")
    require(records["section"] == {key: dict(value=n, unit="mm") for key, n in
            (("outside_diameter", 200), ("wall_thickness", 10), ("corrosion_allowance", 0))}, "section")
    require(view["geometry"]["points"] == [dict(id="a", metres=[0, 0, 0]), dict(id="b", metres=[2, 0, 0])],
            "model coordinates")
    span = records["span"]
    require([span[k] for k in ("from_node", "to_node", "material", "section")] ==
            ["a", "b", "material", "section"], "span")
    require(records["fixed"] == dict(family="anchor", node="a", restraints=["UX", "UY", "UZ", "RX", "RY", "RZ"]),
            "anchor")
    require(records["tip-load"]["pressure_regions"] == [] and records["tip-load"]["loads"] == ["pull"],
            "no-pressure case")
    require(records["pull"] == dict(node="b", axes="model", force_y=dict(unit="kN", value=1),
            force_z=dict(unit="N", value=-400)), "model-axis point force")


def binary(raw):
    return struct.unpack(">d", bytes(raw))[0]


def displayed(number):
    mantissa, exponent = format(number, ".5e").split("e")
    power = int(exponent)
    return format(number, f".{5 - power}f") if -4 <= power < 6 else mantissa + "e" + str(power)


def readings(rows, view, solve):
    actual = {}
    labels = {}
    identity = dict(solve=solve["job"], revision=view["revision"], state=view["state"])
    require(solve["native"]["current"] and solve["native"]["available"] and
            solve["native"]["solved"] == view["revision"], "wrong solved revision")
    require(len(rows) == 4, "expected three displacement arrays and one support array")
    for event in rows:
        array, kind = event["array"], event["kind"]
        require(event["current"] and array["identity"] == identity, "different solve " + kind)
        require(array["combine"] == "signed_component", "unsigned array " + kind)
        support = kind == "support_reaction_component_v2"
        require(array["place"] == ("support" if support else "node"), "wrong place " + kind)
        require(len(array["entries"]) == (6 if support else 2), "incomplete array " + kind)
        for entry, (ordinal, original, converted) in zip(array["entries"], event["bits"], strict=True):
            row = entry["row"]
            require(row["basis_ref"] == BASIS and row["kind"] == kind and ordinal == entry["ordinal"], "wrong basis or ordinal")
            meta = row["metadata"]
            require(meta["coordinate_system"] == "global" and meta["location"] == "node", row["id"] + " axes")
            source, si = binary(original), binary(converted)
            require(math.isfinite(si) and math.isfinite(source), row["id"] + " non-finite")
            if support:
                component = meta["component"]
                require(row["entity_ref"] == "fixed" and component in COLUMNS[3:], "wrong support component")
                require(meta["sign_convention"].startswith("support-on-pipe;"), "wrong reaction body")
                require(row["id"] == "result:support-action:8:tip-load:5:fixed:" + component, "wrong reaction source")
            else:
                axis = kind[-1]
                require(axis in "xyz" and kind == "global_nodal_displacement_" + axis and
                        meta["component"] == "nodal_displacement_" + axis, "wrong displacement axis")
                if row["entity_ref"] == "a":
                    require(si == 0, "displaced anchor")
                    continue
                component = "U" + axis.upper()
                require(row["entity_ref"] == "b" and row["id"] == "result:disp:b:u" + axis, "wrong tip source")
            i = COLUMNS.index(component)
            unit = UNITS[i // 3]
            require(component not in actual and entry["si_unit"] == unit, "duplicate component or wrong unit " + component)
            require(row["unit"] == (unit if support else "mm"), component + " display unit")
            require(si == (source if support else source * .001), component + " SI conversion")
            label = displayed(source) + " " + row["unit"]
            require(entry["shown"] == label, component + " native rounding")
            actual[component] = si
            labels[component] = label
    require(set(actual) == set(COLUMNS), "missing component")
    return [actual[name] for name in COLUMNS], labels


def compare(key, reference, actual):
    def sample(values):
        return dict(reference="signed desktop cantilever", solved=True, states={}, request=key, case="tip-load",
                    values=[dict(id=name, kind=QUANTITIES[i // 3], unit=UNITS[i // 3], value=number)
                            for i, (name, number) in enumerate(zip(COLUMNS, values, strict=True))])
    result = compare_expected(sample(reference), sample(actual))
    require(result.passed and len(result.measurements) == len(COLUMNS), f"CON-02 {result.failures}")


def sign(n):
    return int(n > 0) - int(n < 0)


def colour(frame, palette, *, low="a", high="b"):
    nodes = {}
    for mesh in frame["meshes"]:
        if mesh["layer"] != "model" or mesh["role"] != "node":
            continue
        kind, identifier = json.loads(mesh["key"])
        require(kind == "node" and identifier not in nodes, "ambiguous coloured node")
        require(not mesh["name"].endswith("-dimmed"), "colour was dimmed at " + identifier)
        nodes[identifier] = mesh["colour"]
    require(any(nodes == {node: int(palette["result.scale." + step][theme][1:], 16)
                          for node, step in [(low, "1"), (high, "7")]}
                for theme in ("light", "dark")), "node colours disagree with the scale")


def scene(frame, original):
    require(frame["calls"] > 0 and min(frame["height"], frame["width"]) > 0, "empty scene")
    origin = [frame["origin"][axis] for axis in "xyz"]
    def position(mesh):
        return [o + x for o, x in zip(origin, mesh["matrix"][12:15], strict=True)]
    shapes = [m for m in frame["meshes"] if m["layer"] == "result"]
    nodes = {json.loads(m["key"])[1]: position(m) for m in shapes
             if m["role"] == "deformedShape" and json.loads(m["key"])[0] == "node"}
    require(set(nodes) == {"a","b"} and nodes["a"] == [0,0,0], "missing shape or moved anchor")
    for i, x in enumerate(nodes["b"]):
        require(sign(x - [2,0,0][i]) == sign(original[i]), "drawn direction " + COLUMNS[i])
    for start, name in [(3, "force"),(6, "moment")]:
        for part, count in [("shaft", 1), ("head", 2 if name=="moment" else 1)]:
            label = "viewport-reaction-" + name + "-" + part
            items = [m for m in shapes if m["name"] == label]
            require(len(items) == count, label)
            for mesh in items:
                require(json.loads(mesh["key"]) == ["support","fixed"], label + " attachment")
                direction = mesh["matrix"][4:7]
                for i, axis in enumerate(direction):
                    require(sign(axis) == sign(original[start+i]), label + " " + COLUMNS[start+i])
                # Why: The arrow for a force arrives at the pipe and the couple points outwards.
                require(sign(sum(x*y for x,y in zip(position(mesh), direction, strict=True))) ==
                        (-1 if name == "force" else 1), label + " body")
    return shapes


def check(work, cases):
    document = json.loads((work / "product/checks/real-window/steps/DEL-10-03/cantilever.json").read_bytes())
    palette = json.loads((work / "product/window/shell/src/design/tokens.json").read_bytes())["color"]
    reference = calculation(document)
    workers = set()
    first = None
    passed = 0
    for tag, report, rows in cases:
        view = report["model"]
        check_model(view)
        steps = {row["id"]: row for row in report["steps"]}
        solve = steps[tag+"-solve"]["solve"]
        workers.add(solve["native"]["worker"])
        actual, labels = readings(rows, view, solve)
        compare(view["state"], reference, actual)
        if first is not None:
            require(first == actual, "signed values changed after reopen")
        first = actual
        for i, name in enumerate(COLUMNS):
            table_key = name.lower() if i < 3 else name
            table = steps[tag+"-"+table_key+"-signed"]["observed"][0]["value"]
            drawing = steps[tag+"-view-"+name]["observed"][0]["value"]
            require(table == drawing == labels[name], tag + " label " + name)
        for suffix, axis in [("-view-Mz","Y"),("-choose-z","Z"),("-range-z-end","Z"),("-range-y-end","Y")]:
            row = steps[tag+suffix]
            require(row["colour"] == "Nodal displacement " + axis + " · load_case:tip-load", "colour key")
            require(row["scene"]["revision"] == view["revision"], "wrong drawing revision")
            scene(row["scene"],reference)
            if suffix.startswith("-range"):
                prefix = tag+"-range-"+axis.lower()
                tip = labels["U"+axis]
                zero = "0.00000 mm"
                endpoints = [("a", zero), ("b", tip)]
                if reference["XYZ".index(axis)] < 0:
                    endpoints.reverse()
                (low, least), (high, greatest) = endpoints
                for field, value in [("low", least), ("low-at", low), ("high", greatest), ("end", high)]:
                    require(steps[prefix+"-"+field]["observed"][0]["value"] == value, "colour range " + axis)
                colour(row["scene"], palette, low=low, high=high)
            else:
                colour(row["scene"], palette)
            text = "\n".join(row["labels"])
            for i, name in enumerate(COLUMNS):
                if reference[i] != 0:
                    require(name + " " + labels[name] in text, "missing on-canvas label " + name)
        closed = steps[tag+"-view-close"]["scene"]
        require(not any(m["layer"]=="result" for m in closed["meshes"]), "results persisted on close")
        challenge(reference, actual, view, solve, rows, steps[tag+"-view-Mz"]["scene"], palette)
        passed += len(steps)
    require(len(workers) == 2, "expected separate solve workers")
    return passed


def challenge(reference, actual, view, solve, rows, frame, palette):
    def rejects(function, *args):
        try:
            function(*args)
        except ValueError:
            return
        raise ValueError(f"{function.__name__} missed altered evidence")
    wrong = deepcopy(rows)
    wrong[0]["array"]["identity"]["solve"] += "-other"
    rejects(readings,wrong,view,solve)
    for i, value in enumerate(actual):
        change = actual.copy()
        change[i] = -value if value else 1
        rejects(compare,view["state"],reference,change)
    removed = deepcopy(frame)
    removed["meshes"] = [m for m in removed["meshes"] if m["name"] != "viewport-reaction-force-head"]
    rejects(scene,removed,reference)
    reversed_moment = deepcopy(frame)
    for item in reversed_moment["meshes"]:
        if item["name"] == "viewport-reaction-moment-shaft":
            item["matrix"][5] *= -1
    rejects(scene,reversed_moment,reference)
    changed = deepcopy(frame)
    for mesh in changed["meshes"]:
        if mesh["role"] == "node":
            mesh["colour"] = 0
    rejects(colour,changed,palette)
