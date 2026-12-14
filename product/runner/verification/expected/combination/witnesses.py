"""Compare the additional operand trials without crediting a product subtraction."""

from collections import Counter
from fractions import Fraction
import math

from product.reference.archive import identity
from product.reference.comparison import compare_expected

from ..population import require
from ..supplemental import solved
from .check import KIND, reference
from .operands import MODES, observe
from .witness_model import PACKAGE, SIDES, cases, requests

CONTROL = "EA*u/B/UX (formed loads)"
RECIPE = "consistent force at B, exact recipe difference"
STRAIN = "free strain increment"
FIXED = "axial/AB/N on a fixed-fixed bar of the shared W section"
REFUSALS = {("K1", "O"): "MODULUS_BASIS_UNRESOLVED", ("X4", "O"): "LOAD_INPUT_MISSING",
            ("X4", "S"): "LOAD_INPUT_MISSING"}


def rigidity():
    inputs = reference(PACKAGE)["inputs"]["shared_w"]
    radius = Fraction(inputs["outside_diameter_m"]) / 2
    bore = radius - Fraction(inputs["wall_m"])
    area = radius ** 2 - bore ** 2
    ea = Fraction(inputs["E_Pa"]) * area
    require(bore == Fraction(inputs["inner_radius_m"]) and inputs["wall_area_m2"] == f"{area}*pi"
            and inputs["EA_N"] == f"{ea}*pi", "wrong section or stiffness for scaling")
    return float(ea) * math.pi


def strain(operand):
    if not operand["member_states"]:
        return Fraction()
    state, = operand["member_states"]
    values = state["operands"]
    law = values["expansion_law"]
    alpha, datum = Fraction(law["constant"]), Fraction(law["datum"])
    installed = 1 + alpha * (Fraction(values["installation_temperature"]) - datum)
    operating = 1 + alpha * (Fraction(values["operating_temperature"]) - datum)
    fit = state["fit"]
    require(fit["kind"] in {"none", "fit_strain"}, "unexpected fit")
    factor = 1 if fit["kind"] == "none" else 1 + Fraction(fit["strain"])
    return factor * operating / installed - 1


def recipe(body):
    model = body["model"]
    case, = model["load_cases"]
    pipe, = model["pipe_segments"]
    wind = case["equivalent_static"]["wind"]
    require(wind["exposed_pipe_refs"] == [pipe["id"]] and wind["direction"] == "global_x"
            and not case["primitive_loads"], "wrong W8 wind extent or action")
    pressure, shape, diameter = wind["pressure"], wind["shape_factor"], pipe["section"]["outside_diameter"]
    require((pressure["unit"], shape["unit"], diameter["unit"]) == ("Pa", "1", "m"), "wrong W8 units")
    p, c, d = pressure["value"], shape["value"], diameter["value"]
    require(p * c * d == c * d * p == p * d * c == 0.25, "W8 rounded intensities differ")
    start, end = model["nodes"]
    length = Fraction(end["position"]["x"]) - Fraction(start["position"]["x"])
    require(length == 1 and end["id"] == "B", "wrong W8 span")
    return Fraction(p) * Fraction(c) * Fraction(d) * length / 2


def refusal(key, admission, reply):
    code = REFUSALS[key]
    envelope = reply["Ok"]
    blocked = [d for d in envelope["diagnostics"] if d["severity"] == "blocking"]
    endpoint = key[0] == "K1"
    affected = ["invented_steel_points_300_700"] if endpoint else ["load_cases"]
    require(envelope["status"]["mechanics"] == "MODEL_INCOMPLETE" and not envelope["results"]
            and [(r["code"], r["affected_refs"]) for r in blocked] == [(code, affected)]
            and admission == {"Ok": [[] if endpoint else blocked, []]}, "wrong original refusal " + str(key))
    return code


def materials(item, side, envelope, alternate):
    name, data = item["id"], item[side]
    case, = [c for c in envelope["contract_evidence"]["exact_cases"] if c["load_case_id"] == data["case_id"]]
    rows = case["pipe_materials"]
    require(case["profile_mode"] == "exact_pressure_v3" and len(rows) == len(data["basis"])
            and {r["pipe_id"] for r in rows} == data["basis"].keys(), "incomplete witness material evidence")
    for row in rows:
        basis = data["basis"][row["pipe_id"]]
        require(row["material_id"] == basis["material"] and row["nu"] == float(Fraction(basis["nu"]))
                and row["E_pa"] == float(Fraction(basis["E"])), "wrong member material")
        if name == "W10" or (name == "K1" and alternate):
            kind = "temperature_interpolation" if side == "operating" else "exact_point"
            require(row["material_selection_kind"] == kind, "wrong endpoint selection")
        if name == "K1" and alternate:
            require(row["G_pa"] == 76000000000 and row["resolved_eigenstrain"] == 1425 / 524288,
                    "wrong alternate K1 thermal or shear basis")
        if name in {"F2", "F2b", "X4"}:
            require(row["resolved_eigenstrain"] == float(strain(data)), "wrong fixed-bar free strain")


def operands(trials, item, bodies, mode):
    name = item["id"]
    observed, refusals = {}, {}
    for label, body in bodies.items():
        admission, result = trials.observe(f"witness/{name}/{label}", body, mode)
        if (name, label) in REFUSALS:
            refusals[label] = refusal((name, label), admission, result)
            continue
        envelope = solved(admission, result, body, mode)
        if label == "nodal":
            observed[label] = observe(body["model"], envelope, "O")
            continue
        alternate = label.startswith("alternative_")
        for side in SIDES:
            key = item[side]["case_id"]
            if label != "joint" and label.removeprefix("alternative_") != key:
                continue
            materials(item, side, envelope, alternate)
            readings = observe(body["model"], envelope, key)
            if name == "X4":
                companion = observe(body["model"], envelope, "companion_W3_O")
                require(companion["resultant/AB/1/N"]["value"] != 0 and readings["resultant/AB/1/N"]["value"] == 0,
                        "X4 companion substituted for zero-law case")
            observed[("alternative_" if alternate else "") + key] = readings
    require(refusals == {s: c for (n, s), c in REFUSALS.items() if n == name}, "original refusal not exercised")
    if name == "K1":
        first, second = observed["alternative_O"], observed["alternative_S"]
        require(len(first) == 84 and first.keys() == second.keys() == observed["S"].keys()
                and all(first[k]["value"] == second[k]["value"] == observed["S"][k]["value"] for k in first),
                "K1 alternative changed the common frame")
    return observed, refusals


def reading(record, key, unit):
    key = {"axial/AB/N": "resultant/AB/1/N", "spring/B/FX": "reaction/spring:K/FX"}.get(key, key)
    row = record[key]
    require(row["unit"] == unit and row["published"] and math.isfinite(row["value"]),
            key + ": missing or wrong witness operand")
    return row["value"]


def calculate(item, key, unit, bodies, observed):
    name = item["id"]
    if key == RECIPE:
        delta = recipe(bodies["O"]) - recipe(bodies["S"])
        require(name == "W8" and delta == Fraction(item["mechanical"]["values"][key]["exact"]),
                "wrong signed W8 recipe force")
        return float(delta)
    if key == STRAIN:
        delta = strain(item["operating"]) - strain(item["sustained"])
        require(delta == Fraction(item["mechanical"]["values"][key]["exact"]), "wrong free-strain increment")
        return float(delta)
    prefix = "alternative_" if name in ("K1", "X4") else ""
    left, right = (observed[prefix + side] for side in ("O", "S"))
    if key.startswith("EA*u/B/UX"):
        if key == "EA*u/B/UX (the minuend's nodal forces alone)":
            return rigidity() * reading(observed["nodal"], "u/B/UX", "m")
        require(key in ("EA*u/B/UX", CONTROL), "unknown scaled control")
        return rigidity() * (reading(left, "u/B/UX", "m") - reading(right, "u/B/UX", "m"))
    field = "axial/AB/N" if key == FIXED else key.split(" ")[0]
    a, b = reading(left, field, unit), reading(right, field, unit)
    if key.endswith("(minuend)"):
        return a
    if key.endswith("(subtrahend)"):
        return b
    if key.endswith("(each operand)"):
        require(a == b, "unequal W7b operands")
        return a
    return a - b


def targets(item):
    return item["mechanical"]["rows" if item["id"] == "W11" else "values"]


def origin(name, key):
    if key in (STRAIN, RECIPE):
        return "input"
    return "alternative" if name in ("K1", "X4") else "operand"


def compare(item, bodies, observed, inputs):
    name, wanted = item["id"], targets(item)
    if name == "W11":
        require(observed["O"].keys() == observed["S"].keys() == wanted.keys() and len(wanted) == 84,
                "incomplete W11 frame")
    address = dict(reference=PACKAGE, request=identity(bodies), case=name, states={}, solved=True, combination=True)
    expected, actual = [], []
    for key, record in wanted.items():
        unit = record["unit"]
        kind = "energy" if key.startswith("EA*") else ("strain" if unit == "1" else KIND[unit])
        common = dict(id=key, unit=None if unit == "1" else unit, kind=kind)
        expected.append(dict(**common, value=record["value"]))
        amount = inputs[key] if key in (STRAIN, RECIPE) else calculate(item, key, unit, bodies, observed)
        actual.append(dict(**common, value=amount))
    result = compare_expected(dict(**address, values=expected), dict(**address, values=actual))
    require(not result.issues and len(result.measurements) == len(wanted), name + " incomplete witness comparison")
    for measurement in result.measurements:
        require(measurement.passed or (name == "W8" and measurement.result == CONTROL and measurement.allowance == 0),
                name + ": witness discrepancy " + measurement.result)
    return result.measurements


def check(trials):
    items = cases()
    counts, unavailable, wind, readings = Counter(), [], [], []
    for name, item in items.items():
        bodies = dict(requests(item, items))
        wanted = targets(item)
        inputs = {key: calculate(item, key, row["unit"], bodies, {})
                  for key, row in wanted.items() if key in (STRAIN, RECIPE)}
        for mode in MODES:
            observed, refused = operands(trials, item, bodies, mode)
            measurements = compare(item, bodies, observed, inputs)
            if refused:
                missing = {key: row for key, row in wanted.items() if key not in inputs}
                unavailable.append(dict(name=name, mode=mode, refusals=refused, targets=missing))
            for measurement in measurements:
                key = measurement.result
                source = origin(name, key)
                counts[source] += 1
                readings.append(dict(name=name, mode=mode, key=key, source=source, unit=wanted[key]["unit"],
                                     expected=wanted[key]["value"], observed=measurement.actual,
                                     error=str(measurement.error), allowance=str(measurement.allowance),
                                     met=measurement.passed))
            if name in ("W5", "W8"):
                a, b = (observed[s]["u/B/UX"] for s in ("O", "S"))
                key = CONTROL if name == "W8" else "EA*u/B/UX"
                scaled, = [m for m in measurements if m.result == key]
                wind.append(dict(name=name, mode=mode, displacement_m=a["value"] - b["value"],
                                 publications=[a["published"], b["published"]], scaled_N_m=scaled.actual,
                                 expected_N_m=item["mechanical"]["values"][key]["value"], met=scaled.passed))
    require(counts == {"operand": 232, "input": 8, "alternative": 8} and len(unavailable) == len(wind) == 4,
            "incomplete additional witness population")
    return dict(witnesses=len(items), controls=dict(counts), readings=readings, unavailable=unavailable, wind=wind,
                product_subtraction="DEL-04-01", fit_strain="outside first release")
