"""DEL-03-13 VER-003 mechanics and VER-011 condition pressure at the value entry."""

from copy import deepcopy
import json
import struct

from product.reference.archive import encode, identity
from product.reference.criteria.effects import EFFECTS, measure
from product.reference.raw.sources import MODES
from product.reference.translator import translate

from .expected.current import evaluate
from .expected.fittings.check import digest, population
from .expected.fittings.common import input_rows, reference
from .expected.fittings.special import bind_g5
from .expected.population import requests, require
from .route_replay import exact

PACKAGE = "rt_g5_s2_conditions"
VETO = "LOAD_CASE_CONDITION_USE_EXACT_UNSUPPORTED"
USES = {
    "restrained_thermal": ("temperature", "OPE"),
    "free_expansion": ("temperature", "OPE"),
    "added_weight_cantilever": ("added_weight", True),
    "wind_cantilever": ("wind_exposure", True),
}

# The other eleven requests in model_document_0_9_0_s2 have relational
# assertions or publication checks, not independent numerical expectations.
# Prefixes select from the pinned inventory, with full IDs in the report.
VARIANTS = {
    "f728d2225ceb": "authored",
    "5100bb2c0560": "twin",
    "7fc0138aada1": "prepended",
    "fae9296c4e22": "reversed",
    "2e1870a36c20": "spare",
    "e5752f5e8e6f": "no_weight",
    "9dcae4c28c8e": "no_weight_twin",
    "3c5a23aefc4e": "unused",
    "896565e1e19d": "bare",
    "f19371889b20": "without_wind",
    "da43956a8dba": "inclined",
}


def declared(request):
    body = translate(request)
    model = body["model"]
    case, = model["load_cases"]
    model["pressure_contract"] = dict(version="3.0.0", mode="exact_pressure_v3", shear_model="euler_bernoulli")
    case["pressure_regions"] = []
    for pipe in model["pipe_segments"]:
        pipe["section"]["corrosion_allowance"] = dict(unit="m", value=0.0)
    return body


def inputs():
    tests = input_rows()
    variants, pairs, callers, sources = {}, {}, {}, {}
    for item in requests():
        if item.get("group") != "none" or PACKAGE not in item["packages"]:
            continue
        key = item["id"]
        if key[:12] in VARIANTS:
            variants[VARIANTS[key[:12]]] = translate(item["request"])
            continue
        body = declared(item["request"])
        model = body["model"]
        case, = model["load_cases"]
        test, = (t for binary, t in tests[key] if binary == "model_document_0_9_0_s2")
        name, = (n for n in USES if test.startswith("mechanics_" + n + "_"))
        use, value = USES[name]
        form = "condition" if model["condition_sets"] else "twin"
        if form == "condition":
            require(case["condition_use"] == {use: value} and not case["primitive_loads"],
                    name + " must use only " + use)
        require((name, form) not in pairs, "duplicate mechanics input " + name)
        pairs[name, form] = body
        trial = identity(body)
        callers[trial] = tests[key]
        sources[trial] = key
    require(set(variants) == set(VARIANTS.values()) and len(pairs) == len(callers) == 8,
            "missing condition input or explicit twin")
    return pairs, callers, variants, sources


def observe(tool, body, mode):
    admission, result = json.loads(tool.invoke("value", mode, data=encode(body)))
    formation, generation = admission["Ok"]
    env = result["Ok"]

    def stops(rows):
        return [(r["code"], r["id"], r["affected_refs"]) for r in rows if r["severity"] == "blocking"]

    return stops(formation), stops(generation), stops(env["diagnostics"]), env


def solved(tool, body, mode, label):
    formation, generation, refusals, env = observe(tool, body, mode)
    exact(env, label)
    require(not (formation or generation or refusals), f"{label} admission or solve refused")
    cases = [c["id"] for c in body["model"]["load_cases"]]
    require([c["load_case_id"] for c in env["contract_evidence"]["exact_cases"]] == cases,
            label + " missing exact case")
    return env


def refused(tool, body, mode, label, *, pressure=False):
    formation, generation, refusals, env = observe(tool, body, mode)
    require(env["status"]["mechanics"] == "MODEL_INCOMPLETE" and not env["results"],
            label + " expected refusal without results")
    require(formation == refusals and not generation and formation and formation[0][0] == VETO
            and formation[0][2] == ["L"], f"{label} wrong admission or solve refusal {formation} {refusals}")
    # Without the condition plan the old solve can also find no explicit loads.
    if pressure:
        require(len(formation) == 1, "condition pressure must be the only refusal")
    return [code for code, _, _ in formation]


def pressure_control(tool, pairs):
    # An ordinary applied load makes the otherwise identical control solvable.
    body = deepcopy(pairs["added_weight_cantilever", "condition"])
    model = body["model"]
    case, = model["load_cases"]
    twin = pairs["added_weight_cantilever", "twin"]
    case["primitive_loads"] = twin["model"]["load_cases"][0]["primitive_loads"]
    del case["condition_use"]
    condition, = model["condition_sets"]
    del condition["added_weight"]
    condition["conditions"] = [dict(key="OPE1", pressure=dict(value=1.5, unit="MPa"))]
    invalid = deepcopy(body)
    invalid["model"]["load_cases"][0]["condition_use"] = dict(pressure="OPE1")
    for mode in MODES.values():
        solved(tool, body, mode, "unused pressure")
        codes = refused(tool, invalid, mode, "condition pressure", pressure=True)
    return dict(request=identity(invalid), control=identity(body), case="L", condition="OPE1", before_formation=codes)


def compare(job, mode):
    report = evaluate(job.expected, *job.actual).head
    require(report.passed, f"{job.label} {job.expected['request']} {mode}: {report.failures}")
    return len(report.measurements)


def mechanics(tool, pairs, callers, document, base):
    credits = {e.case: e for e in EFFECTS if e.reference == PACKAGE}
    details = {}
    for name, (use, _) in USES.items():
        effect = credits.get(name)
        require(effect and effect.effect == "condition " + use.replace("_", " "), name + " uncredited " + use)
        measure(effect, document)
        details[name] = dict(use=use, response=effect.component, case="L", measurements=0, twin_measurements=0,
                             request=identity(pairs[name, "condition"]), twin=identity(pairs[name, "twin"]))
    for mode in MODES.values():
        observations = []
        for (name, form), body in pairs.items():
            if base and form == "condition":
                details[name]["before_formation"] = refused(tool, body, mode, name)
                continue
            env = solved(tool, body, mode, name)
            observations.append((dict(id=identity(body), request=body), env))
        if base:
            continue
        jobs = list(bind_g5(PACKAGE, observations, callers))
        population(PACKAGE, jobs)
        for job in jobs:
            case = details[job.label]
            field = "measurements" if job.expected["request"] == case["request"] else "twin_measurements"
            case[field] += compare(job, mode)
        results = {item["id"]: env["results"] for item, env in observations}
        for name, case in details.items():
            require(encode(results[case["request"]]) == encode(results[case["twin"]]), name + " twin differs")
    return details


def temperature_trials(tool, pairs, document, base):
    """Exercise the admitted E3 rows through a solve. The Rust E3 test checks the generated bits directly."""
    def from_bits(operand):
        return struct.unpack(">d", bytes.fromhex(operand["bits"]))[0]

    rows = {}
    mode = MODES["SparseInteractive"]
    for row in document["temperature_differences"]:
        name = row["id"]
        if name.startswith("refused_"):
            continue
        body = deepcopy(pairs["free_expansion", "condition"])
        twin = deepcopy(pairs["free_expansion", "twin"])
        condition, = body["model"]["condition_sets"]

        installation, temperature = row["installation"], row["temperature"]
        condition["installation_temperature"] = dict(value=from_bits(installation), unit=installation["unit"])
        condition["conditions"][0]["temperature"] = dict(value=from_bits(temperature), unit=temperature["unit"])
        for load in twin["model"]["load_cases"][0]["primitive_loads"]:
            load["magnitude"] = dict(value=from_bits(row["expected"]), unit="K")
        explicit = solved(tool, twin, mode, name + " explicit")
        rows[name] = dict(request=identity(body), twin=identity(twin))
        if base:
            rows[name]["before_formation"] = refused(tool, body, mode, name)
        else:
            result = solved(tool, body, mode, name)
            require(encode(result["results"]) == encode(explicit["results"]), name + " temperature twin differs")
    require(len(rows) == 31, "missing admitted temperature difference")
    return rows


def relationships(results):
    def readings(name, case):
        return [row for row in results[name] if row.get("basis_ref") == dict(ref_id=case, ref_type="load_case")]

    for left, right in (("authored", "twin"), ("authored", "prepended"), ("authored", "reversed"),
                        ("authored", "spare"), ("no_weight", "no_weight_twin"), ("unused", "bare")):
        require(encode(results[left]) == encode(results[right]), f"{left} differs from {right}")
    for case in ("PLAIN", "OPE"):
        using, plain = readings("without_wind", case), readings("unused", case)
        require(using and plain and (encode(using) == encode(plain)) == (case == "PLAIN"),
                case + " typed temperature control")
    require(any(row["kind"] == "support_reaction_along_direction_v1" and row["entity_ref"] == "spring"
                and row["basis_ref"]["ref_type"] == "load_case" for row in results["inclined"]),
            "inclined spring reaction missing")


def check(tool, *, base=False):
    digest(PACKAGE)
    document = reference(PACKAGE)
    pairs, callers, variants, sources = inputs()
    pressure = pressure_control(tool, pairs)
    cases = mechanics(tool, pairs, callers, document, base)
    temperatures = temperature_trials(tool, pairs, document, base)
    # VER-001 already observes the original refusals at the base.
    if not base:
        for mode in MODES.values():
            relationships({name: solved(tool, body, mode, name)["results"] for name, body in variants.items()})
    return dict(package=PACKAGE, modes=list(MODES.values()), pressure=pressure, mechanics=cases,
                sources=sources, temperature_differences=temperatures, temperature_mode=MODES["SparseInteractive"],
                variants={} if base else {k: identity(v) for k, v in variants.items()})
