"""Compare a supplied cantilever, the native result pages and the labelled window readings."""
from decimal import Decimal, localcontext
from hashlib import sha256
import json
import math


def require(condition, message):
    if not condition:
        raise ValueError(f"Supplied cantilever: {message}")


def components():
    """An invented two-metre straight pipe on global X with Y and Z tip forces in newtons."""
    with localcontext() as context:
        context.prec = 50
        pi = Decimal("3.1415926535897932384626433832795028841971693993751")
        inertia = pi * (Decimal(".20") ** 4 - Decimal(".18") ** 4) / 64
        movement = Decimal(2) ** 3 * 1000 / (3 * Decimal("200e9") * inertia)
        for axis, force in zip("xyz", [0, 1000, -400]):
            yield "nodal_displacement_" + axis, "b", movement * force, "mm"
        for axis, reaction in zip(["Fx", "Fy", "Fz", "Mx", "My", "Mz"], [0, -1000, 400, 0, -800, -2000]):
            yield axis, "fixed", Decimal(reaction), "N" if axis.startswith("F") else "N*m"


def display(value):
    return f"{value:.{5 - value.adjusted()}f}" if value else "0.00000"


def verify(sample, steps, product):
    fixtures = product / "app/tests/fixtures"
    fixture = json.loads((fixtures / "supplied-cantilever.json").read_bytes())
    state = sha256((fixtures / "supplied-model.json").read_bytes()).hexdigest()
    require(fixture["state"] == state, "input file changed")
    require(isinstance(sample, dict) and isinstance(sample.get("visible"), str) and sample["visible"], "missing visible job")
    job = sample["visible"]
    identity = dict(solve=job, state=state, revision=1)
    require(sample["identity"] == identity, "wrong model or job")
    status = sample["status"]
    report = status["report"]
    require(status["current"] is True and status["solve"] == report["job_id"] == job
            and status["revision"] == report["revision"] == 1 and report["state"] == "completed"
            and report["result_available"] is True and report["resource"]["worker_pid"] is None
            and report["resource"]["received"] is False, "expected supplied results without a worker")
    for units in ["page", "stored", "si"]:
        page = sample[units]
        require(page["identity"] == identity and page["current"] is True and page["offset"] == 0
                and page["total"] == len(page["rows"]) == 9, f"wrong {units} binding or population")
    require(not any(set(step) & {"call", "solve", "choose", "restart"} or step.get("click") == "Solve"
                    for step in steps), "unexpected solve or other setup")
    requests = {step["id"]: step for step in steps}
    require(len(requests) == len(steps), "duplicated observation")
    for ordinal, (component, entity, value, unit) in enumerate(components()):
        source = fixture["rows"][ordinal]
        record = sample["page"]["rows"][ordinal]
        require(record == dict(ordinal=ordinal, row=source), f"changed native row {component}")
        row = record["row"]
        require(row["metadata"]["component"] == component and row["entity_ref"] == entity
                and row["metadata"]["coordinate_system"] == "global" and row["metadata"]["location"] == "node"
                and row["basis_ref"] == {"ref_type": "load_case", "ref_id": "tip-load"}, f"wrong place {component}")
        require(type(row["value"]) in (int, float) and math.isclose(row["value"], float(value), rel_tol=1e-14)
                and row["unit"] == unit, f"wrong signed value or unit {component}")
        kind = "global_" + component if entity == "b" else "support_reaction_component_v2"
        definition = json.loads((product / "crates/results/kinds" / f"{kind}.json").read_bytes())
        require(row["kind"] == definition["kind"] == kind and unit in definition["units"]
                and definition["axes"] == "model" and definition["combine"] == "signed_component"
                and definition["place"] == ("node" if entity == "b" else "support"), f"wrong declaration {component}")
        locate = requests[f"{component}-find"]
        require(locate["enter"] == {"label": "Search results", "text": row["id"]}
                and locate["expect"] == "1–1 of 1", f"wrong search {component}")
        labels = {"Quantity": definition["label"], "Entity": entity, "Frame": "global", "Location": "node",
                  "Component": component, "Case": "load_case:tip-load"}
        for label, expected in labels.items():
            step = requests[f"{component}-{label.lower()}"]
            require(step["read"] == label and step["expect"] == expected, f"wrong {component} {label}")
        for units in ["stored", "si"]:
            shown = sample[units]["rows"][ordinal]
            cells = shown["cells"]
            number, symbol = (value / 1000, "m") if unit == "mm" and units == "si" else (value, unit)
            require(shown["ordinal"] == ordinal and shown["value"] == row["value"] and shown["sign"] == definition["sign"]
                    and cells[:8] == [definition["label"], entity, "load_case:tip-load", "node", "global",
                                      component, display(number), symbol]
                    and cells[9:] == [kind, row["id"]], f"changed {component} {units} table")
            step = requests[f"{component}-{units}"]
            require(step["read"] == "Shown value" and step["expect"] == f"{cells[6]} {cells[7]}"
                    and step["requirements"] == ["REQ-040"]
                    and any(part.get("item") == "SOW-104" for part in step["items"]), f"wrong {component} {units} reading")
