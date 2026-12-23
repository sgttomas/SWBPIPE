"""Check lift-off, gap and pressurized friction inputs without a stored product response."""

from collections import Counter
from copy import deepcopy
from fractions import Fraction
import json

from product.reference.archive import encode, identity
from product.reference.comparison import compare_expected

from .. import accounting, alternate, live
from ..binding import published
from ..population import require
from .base import FINAL, NORMAL, SUP, Rows, displacement, read, tag, value
from .contact_model import ANCHOR, CASE, DOFS, GAP, LIFT, PRESSURE, REST, SHOE, request, support_id

COUNTS = {LIFT: (3, 98, 6), GAP: (11, 349, 27), PRESSURE: (5, 225, 10)}
READING_KEYS = "e6e13dcbcec483d2f3b2dc75414ae0fdb4a6b2f59483406ebdbbf5a355da31ac"
STROKE = "nonlinear_support_final_displacement"


def answers(body, mode, exact, *, builds=None):
    results = []
    item = dict(request=body, reason="direct reference")
    metadata = live.metadata()
    for build in live.builds if builds is None else builds:
        output = build.invoke("value", mode, data=encode(body))
        admission, result = json.loads(output)
        require("Ok" in admission and "Ok" in result, "contact request rejected")
        envelope = result["Ok"]
        require(not any(d["severity"] == "blocking" for d in envelope["diagnostics"]), "contact blocked")
        require(encode(envelope) == alternate.replay(item, build, mode, metadata), "contact runner differs")
        contract = "pressure-3" if exact else "preview-physics-2"
        require(envelope["producer"]["semantic_contract_id"] == "openpipestress.result_semantics/0.3.0/" + contract,
                "wrong contact solve route")
        basis, = [r["metadata"]["basis"] for r in envelope["results"] if r["kind"] == "linear_solver_mode_basis"]
        require("solver_mode=" + mode + ";" in basis and "dense_fallback=false;" in basis, "wrong contact mode")
        results.append(output)
    require(live.agreed(results), "contact admission or solve changed during transfer")
    return [Rows(json.loads(raw)[1]["Ok"], CASE) for raw in results]


def deciding(row, case, supports, get):
    name = row["quantity"]
    who = support_id(row["support"])
    if name.startswith(("open margin", "contact force")):
        gap = supports[who]
        sign = 1 if gap["closes_when"] == "positive_displacement" else -1
        if name.startswith("open margin"):
            return gap["gap"]["value"] - sign * get("m", STROKE, who)
        return -sign * get("N", FINAL, who)
    sense = case.get("rest S bearing sense s", 1)
    if name == "contact reaction s*R":
        return sense * get("N", FINAL, REST)
    if name == "separation s*u":
        return sense * get("m", STROKE, REST)
    if name.startswith("normal N"):
        return get("N", NORMAL, SHOE)
    if name == "stick margin mu*N - |T|":
        return float(Fraction(case["inputs"]["mu"])) * get("N", NORMAL, SHOE) - abs(get("N", FINAL, SHOE))
    if name in {"slip d*u (d = +1)", "slip d*u (d = -1)"}:
        return (1 if "+1" in name else -1) * get("m", STROKE, SHOE)
    if name.startswith("derived-normal sign"):
        return {"b+": 1, "b-": -1}[case["derived-normal sign beta"]] * get("N", FINAL, REST)
    raise ValueError(name)


def state_set(states):
    return {support_id(k): tag(v) for k, v in states.items()}


def measurements(name, case, body, results):
    address = dict(reference="validation/references/" + name + "/" + case["id"], case=CASE, request=identity(body))
    expected = dict(**address, values=[], reference_assertion=case["assertion"])
    actual = [dict(**address, solved=True, states=r.states, values=[]) for r in results]
    supports = {s["id"]: s["nonlinear"] for s in body["model"]["supports"] if "nonlinear" in s}
    require(all(row.states.keys() == supports.keys() for row in results), "missing or unexpected contact state")
    seen = set()

    def add(key, unit, target, read_value, reading=None):
        (expected if reading is None else reading)["values"].append(value(key, unit, target))
        if key in seen:
            require(reading is not None, "duplicate contact quantity")
            return
        seen.add(key)
        for rows, output in zip(results, actual, strict=True):
            sources = []

            def get(u, *locator):
                sources.append(published(rows.row(*locator)))
                return rows.get(u, *locator)

            observed = read_value(get)
            require(sources, "missing contact publication")
            output["values"].append(value(key, unit, observed, published=sources))

    # Why: The pressure reference specifies zero out of plane in its README, outside the tabulated rows.
    for node, items in case["displacements"].items():
        for dof in DOFS:
            unit = "m" if dof.startswith("U") else "rad"
            require(dof in items or name == PRESSURE and dof in ("UY", "RX", "RZ"), "missing displacement")
            add(node + "/" + dof, unit, items.get(dof, 0.0), lambda get: get(unit, displacement(dof), "node:" + node))
    for entity, items in case["reactions"].items():
        if entity == "anchor A":
            for dof in ("FX", "FY", "FZ", "MX", "MY", "MZ"):
                unit = "N" if dof.startswith("F") else "N*m"
                require(dof in items or name == PRESSURE and dof in ("FY", "MX", "MZ"), "missing reaction")
                add("anchor/" + dof, unit, items.get(dof, 0.0), lambda get: get(unit, SUP, ANCHOR, dof.capitalize()))
        else:
            who = support_id(entity)
            add(entity + "/slot", "N", items, lambda get: get("N", SUP, who, items["component"].capitalize()))
            add(entity + "/reaction", "N", items, lambda get: get("N", FINAL, who))
    if "normal N" in case:
        add("normal", "N", case["normal N"], lambda get: get("N", NORMAL, SHOE))
        add("tangential", "N", case["tangential T"], lambda get: get("N", FINAL, SHOE))
    alternatives = case["states"] is None
    if alternatives:
        require(case["assertion"] == "asserted not established", "unidentified weak state")
        expected["readings"] = []
    else:
        expected["states"] = state_set(case["states"])
    for alternative in case["deciding quantities by weak combination"] if alternatives else [case]:
        reading = None
        if alternatives:
            reading = dict(states=state_set(alternative["states"]), values=[])
            expected["readings"].append(reading)
        for item in alternative["deciding quantities"]:
            key = support_id(item["support"]) + "/" + item["quantity"]
            add(key, item["unit"], item, lambda get: deciding(item, case, supports, get), reading)
    return expected, actual


def controls(expected, actual):
    changed = deepcopy(actual)
    changed["states"][next(iter(changed["states"]))] = "unknown"
    require(not compare_expected(expected, changed).passed, "invalid contact state accepted")
    lost = deepcopy(actual)
    lost["values"].pop(0)
    require(not compare_expected(expected, lost).passed, "missing contact row accepted")
    wrong = deepcopy(actual)
    wrong["values"][0]["value"] += 1
    require(not compare_expected(expected, wrong).passed, "wrong contact quantity accepted")


def coverage(targets):
    """Count a complete reading and the union across admissible readings separately."""
    cases = {}
    selected = distinct = 0
    for target in targets:
        name = target["reference"]
        require(name not in cases, "duplicate contact case")
        choices = {}
        for reading in target.get("readings", [target]):
            state = encode(reading["states"]).decode()
            common = target["values"] if "readings" in target else []
            keys = [v["id"] for v in common + reading["values"]]
            require(state not in choices and len(keys) == len(set(keys)), "duplicate contact reading or key")
            choices[state] = sorted(keys)
        sizes = {len(keys) for keys in choices.values()}
        require(len(sizes) == 1, "incomplete contact reading")
        selected += sizes.pop()
        distinct += len(set().union(*choices.values()))
        cases[name] = choices
    require(identity(cases) == READING_KEYS, "changed contact quantities or state assignment")
    return dict(distinct_cases=len(cases), quantities_per_reading=selected, distinct_quantities=distinct)


def inventory():
    """Enumerate every individual measurement group without invoking the product."""
    groups, targets = [], []
    for name, (cases, _, _) in COUNTS.items():
        fixture = read(name)
        require(len({c["id"] for c in fixture["cases"]}) == len(fixture["cases"]) == cases, "contact count")
        for case in fixture["cases"]:
            for exact in (True,) if name == PRESSURE else (True, False):
                body = request(name, fixture, case, exact)
                target, _ = measurements(name, case, body, [])
                if exact:
                    targets.append(target)
                for mode in ("sparse_interactive", "dense_scrutiny"):
                    groups.append(dict(
                        entry="contact " + ("declared " if exact else "undeclared ") + mode,
                        reference=target["reference"], request=target["request"], case=CASE, combination=False,
                        obligation=accounting.obligation(target), assertion=case["assertion"]))
    coverage(targets)
    return groups


def check():
    from ...route_bindings import direct_entries

    summary = {}
    totals = Counter()
    targets = []
    for name, (cases, values, states) in COUNTS.items():
        fixture = read(name)
        require(len({c["id"] for c in fixture["cases"]}) == len(fixture["cases"]) == cases, "contact count")
        for exact in (True,) if name == PRESSURE else (True, False):
            for mode in ("sparse_interactive", "dense_scrutiny"):
                entry = "contact " + ("declared " if exact else "undeclared ") + mode
                counts = Counter()
                observations = {}
                for case in fixture["cases"]:
                    body = request(name, fixture, case, exact)
                    routes = [(live.builds, True)] if exact else direct_entries(live.builds)
                    for builds, product in routes:
                        rows = answers(body, mode, product, builds=builds)
                        expected, actual = measurements(name, case, body, rows)
                        if len(routes) > 1 and not product:
                            require(compare_expected(expected, actual[0]).passed, "historical contact disagreement")
                    if exact and mode == "sparse_interactive":
                        targets.append(expected)
                    result = live.compare(entry, expected, *actual)
                    count = len(result.head.measurements)
                    counts.update(cases=1, values=count, states=len(rows[-1].states))
                    totals[case["assertion"]] += 1
                    totals["measurements"] += count
                    if case["assertion"] != "asserted":
                        totals["without_state_claim"] += count
                        observations[case["id"]] = dict(standing=case["standing"], states=rows[-1].states,
                                                        measurements=count)
                    if result.head.passed:
                        controls(expected, actual[-1])
                require(counts == dict(cases=cases, values=values, states=states), "contact coverage " + name)
                summary[name + " " + entry] = dict(counts, observations=observations)
    require(totals == {"asserted": 54, "observed": 8, "asserted not established": 4,
                       "measurements": 2238, "without_state_claim": 392}, "incorrect contact standing")
    return dict(**coverage(targets), runs=summary, totals=dict(totals))
