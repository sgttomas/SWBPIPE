"""Compare a supplied cantilever, the native result pages and the labelled window readings."""
from copy import deepcopy
from decimal import Decimal, localcontext
from hashlib import sha256
import json
import math


def require(condition, message):
    if not condition:
        raise ValueError(f"Supplied cantilever: {message}")


def components(model):
    """Derive the nine readings from the entered loads on the fixed straight-pipe exercise."""
    def entered(record):
        return {k: entry["entered"]["value"] for k, entry in record["fields"].items()}

    records = {(row["kind"], row["id"]): entered(row) for row in model["records"]}
    require(len(records) == len(model["records"]) == 8, "wrong cantilever record population")
    require(entered(model["project"]) == dict(up="+Z", shear_model="euler_bernoulli",
                                             pressure_treatment="exact_pressure_v3"), "wrong beam assumptions")
    require(records["case", "tip-load"] == dict(category="Invented static check", loads=["pull"], pressure_regions=[])
            and records["support", "fixed"] == dict(family="anchor", node="a",
                                                    restraints=["UX", "UY", "UZ", "RX", "RY", "RZ"]),
            "wrong case or support")
    require(records["pipe", "span"] == dict(from_node="a", to_node="b", material="material", section="section",
                                            local_y_x=dict(value=0, unit="1"), local_y_y=dict(value=1, unit="1"),
                                            local_y_z=dict(value=0, unit="1")), "wrong member, properties or local axes")
    force = records["point_load", "pull"]
    require(set(force) == {"node", "axes", "force_y", "force_z"} and force["node"] == "b" and force["axes"] == "model",
            "unexpected force components or target")

    def quantity(row, key, unit):
        value = row[key]
        require(value["unit"] == unit and type(value["value"]) in (int, Decimal), f"wrong unit or number for {key}")
        return Decimal(value["value"])

    def point(name):
        return tuple(quantity(records["node", name], axis, "m") for axis in "xyz")

    length, y, z = point("b")
    require(point("a") == (0, 0, 0) and (length, y, z) == (2, 0, 0), "wrong span or model axes")
    section = records["section", "section"]
    material = records["material", "material"]
    diameter = quantity(section, "outside_diameter", "mm") / 1000
    thickness = quantity(section, "wall_thickness", "mm") / 1000
    modulus = quantity(material, "elastic_modulus", "GPa") * 10**9
    require((diameter, thickness, modulus) == (Decimal(".20"), Decimal(".01"), 200_000_000_000)
            and quantity(section, "corrosion_allowance", "mm") == 0
            and material["constitutive_basis"] == "homogeneous_isotropic_E_nu_v1"
            and quantity(material, "poisson_ratio", "1") == Decimal(".3"), "wrong elastic properties")
    fy, fz = (quantity(force, "force_" + axis, "N") for axis in "yz")
    require((fy, fz) == (1000, -400), "wrong signed tip forces")
    with localcontext() as context:
        context.prec = 50
        pi = Decimal("3.1415926535897932384626433832795028841971693993751")
        inertia = pi * (diameter**4 - (diameter - 2 * thickness)**4) / 64
        movement = length**3 * 1000 / (3 * modulus * inertia)
        for axis, load in zip("xyz", [0, fy, fz]):
            yield "nodal_displacement_" + axis, "b", movement * load, "mm"
        # Why: The support acts on the pipe. Its moment balances the load's moment about a.
        for axis, reaction in zip(("Fx", "Fy", "Fz", "Mx", "My", "Mz"), (0, -fy, -fz, 0, length * fz, -length * fy)):
            yield axis, "fixed", Decimal(reaction), "N" if axis.startswith("F") else "N*m"


def display(value):
    return f"{value:.{5 - value.adjusted()}f}" if value else "0.00000"


def challenge(sample, steps, product):
    """Prove the reader checks the binding, unit choice and expected reading independently."""
    for change in ("revision", "selection", "display", "binding", "unit", "body", "expected"):
        altered = deepcopy(sample)
        actions = deepcopy(steps)
        lookup = {step["id"]: step for step in actions}
        if change == "revision":
            altered["page"]["identity"]["revision"] = True
        elif change == "selection":
            lookup["Mz-si"]["select"]["text"] = "Stored"
        elif change == "display":
            lookup["Mz-si-choice"]["expect"] = "Stored"
        elif change == "binding":
            altered["si"]["identity"]["solve"] += "-other"
        elif change == "unit":
            altered["stored"]["rows"][1]["cells"][7] = "m"
        elif change == "body":
            lookup["Fy-sign"]["expect"] = "The pipe acts on the support."
        else:
            lookup["nodal_displacement_y-stored"]["expect"] = "-0.493647 mm"
        try:
            verify(altered, actions, product)
        except ValueError:
            continue
        raise ValueError(f"Supplied result passed after changing {change}")


def columns(mode):
    return [["quantity", "Quantity"], ["entity", "Entity"], ["case", "Case"], ["station", "Location"],
            ["frame", "Frame"], ["component", "Component"], ["value", "Value"],
            ["si_unit" if mode == "si" else "unit", "Unit"], ["source_value", "Entered source"],
            ["kind", "Kind"], ["id", "ID"], ["sign_convention", "Sign convention"]]


def reference(product):
    """Build the expected observations without using the candidate's steps or the window output."""
    fixtures = product / "app/tests/fixtures"
    fixture = json.loads((fixtures / "supplied-cantilever.json").read_bytes())
    model = (fixtures / "supplied-model.json").read_bytes()
    require(fixture["state"] == sha256(model).hexdigest(), "input file changed")
    steps = []
    tables = {"stored": [], "si": []}

    def observe(name, part, label, expected, *, reading=False, **action):
        steps.append(dict(id=name, items=[dict(item="SOW-104", part=part)],
                          requirements=["REQ-040"] if reading else [], read=label, expect=expected, **action))

    observe("first-view", "open the supplied cantilever", "Revision", "1")
    observe("panels", "locate the results panel", "Revision", "1", click="Panels")
    observe("table", "open the table of supplied results", "Table status", "Current revision", click="Results")
    calculated = components(json.loads(model, parse_float=Decimal))
    for i, (component, entity, value, unit) in enumerate(calculated):
        row = fixture["rows"][i]
        meta = row["metadata"]
        require(meta["component"] == component and row["entity_ref"] == entity
                and meta["coordinate_system"] == "global" and meta["location"] == "node"
                and row["basis_ref"] == {"ref_type": "load_case", "ref_id": "tip-load"}, f"wrong place {component}")
        actual = row["value"]
        require(type(actual) in (int, float) and math.isclose(actual, float(value), rel_tol=1e-14)
                and math.copysign(1, actual) == math.copysign(1, value) and row["unit"] == unit,
                f"wrong signed value or unit {component}")
        kind = "global_" + component if entity == "b" else "support_reaction_component_v2"
        definition = json.loads((product / "crates/results/kinds" / f"{kind}.json").read_bytes())
        require(row["kind"] == definition["kind"] == kind and unit in definition["units"]
                and definition["axes"] == "model" and definition["combine"] == "signed_component"
                and definition["place"] == ("node" if entity == "b" else "support"), f"wrong declaration {component}")
        observe(f"{component}-find", f"select {component}", "Result rows", "1–1 of 1",
                enter={"label": "Search results", "text": row["id"]})
        labels = {"Quantity": definition["label"], "Entity": entity, "Case": "load_case:tip-load",
                  "Frame": "global", "Component": component, "Location": "node"}
        for label, expected in labels.items():
            observe(f"{component}-{label.lower()}", f"{label} of {component}", label, expected)
        observe(f"{component}-sign", f"Sign convention for {component}", "Sign convention", definition["sign"],
                scroll="Sign convention")
        source = f"{Decimal(str(actual)).normalize():f} {unit}"
        for mode, choice in (("stored", "Stored"), ("si", "SI")):
            number, symbol = (value / 1000, "m") if unit == "mm" and mode == "si" else (value, unit)
            cells = [definition["label"], entity, "load_case:tip-load", "node", "global", component,
                     display(number), symbol, source, kind, row["id"], definition["sign"]]
            tables[mode].append(dict(ordinal=i, value=actual, sign=definition["sign"], sources=[], cells=cells))
            name = f"{component}-{mode}"
            observe(name, f"{component} in {choice} units", "Shown value", f"{cells[6]} {symbol}", reading=True,
                    select={"label": "Display units", "text": choice})
            observe(name + "-choice", f"display unit selection for {name}", "Display units", choice)
    observe("bound", "return to the identity of the preview", "Table status", "Current revision", scroll="Table status")
    require(len(fixture["rows"]) == 9, "wrong fixture population")
    return fixture, steps, tables


def same_number(actual, expected):
    # Why: Python equality identifies a boolean with 0 or 1 and treats the two signs of zero as equal.
    return type(actual) in (int, float) and float(actual).hex() == float(expected).hex()


def verify(sample, steps, product):
    fixture, expected, tables = reference(product)
    require(len(steps) == len(expected), "missing or additional steps")
    for step, required in zip(steps, expected):
        require(step == required, f"wrong action, reading or attribution for {required['id']}")
    require(isinstance(sample, dict) and isinstance(sample.get("visible"), str) and sample["visible"], "missing visible job")
    job = sample["visible"]
    identity = dict(solve=job, state=fixture["state"], revision=1)
    require(sample["identity"] == identity and type(sample["identity"]["revision"]) is int, "wrong model or job")
    status = sample["status"]
    report = status["report"]
    require(type(status["revision"]) is int and type(report["revision"]) is int
            and status["current"] is True and status["solve"] == report["job_id"] == job
            and status["revision"] == report["revision"] == 1 and report["state"] == "completed"
            and report["result_available"] is True and report["resource"].get("worker_pid", False) is None
            and report["resource"]["received"] is False, "expected supplied results without a worker")
    for mode in ("page", "stored", "si"):
        page = sample[mode]
        require(page["identity"] == identity and type(page["identity"]["revision"]) is int
                and page["current"] is True and type(page["offset"]) is int and page["offset"] == 0
                and type(page["total"]) is int and page["total"] == len(page["rows"]) == 9,
                f"wrong {mode} binding or population")
        if mode != "page":
            require(page["columns"] == columns(mode), f"wrong {mode} columns")
    drawn = []
    for i, row in enumerate(fixture["rows"]):
        record = sample["page"]["rows"][i]
        require(type(record["ordinal"]) is int and record == dict(ordinal=i, row=row)
                and same_number(record["row"]["value"], row["value"]), f"changed native row {i}")
        for mode, rows in tables.items():
            shown = sample[mode]["rows"][i]
            require(type(shown["ordinal"]) is int and shown == rows[i] and same_number(shown["value"], row["value"]),
                    f"changed {mode} table row {i}")
            drawn.append(dict(id=f"{row['metadata']['component']}-{mode}", job=job, rounding="6 significant digits",
                              columns=columns(mode), cells=rows[i]["cells"]))
    require(sample.get("drawn") == drawn, "displayed grid, job or rounding differs from the expected readings")
