"""Compare the physics-audit assertions at the value and both typed entries."""

import csv
import json
import math
import subprocess
from collections import Counter, defaultdict
from copy import deepcopy
from dataclasses import dataclass
from pathlib import Path

from product.reference.archive import DATA, encode, identity, inventory, lines
from product.reference.comparison import compare_change

from . import live

NAME = "physics_audit_regression"
LOCATION = "validation/benchmarks/" + NAME
SOURCES = {
    "src/lib.rs": "c976742acfae0c7bfe0870615b143d4b68078f1a",
    "tests/authored_units_product.rs": "2071fcca264856f3b0bef9a0c67b46b8339c7365",
}
PROFILE = {"SparseInteractive": "sparse_interactive", "DenseScrutiny": "dense_scrutiny"}
THERMAL = {
    "authored_canonical_temperature_reaches_product_solver": ("degC", "degC", 100.0, "Pa"),
    "authored_legacy_temperature_reaches_product_solver_without_rewriting_storage": ("C", "C", 100.0, "Pa"),
    "authored_fahrenheit_interval_and_gpa_reach_product_solver": ("degC", "degF", 180.0, "GPa"),
}
TESTS = {
    "actual_cantilever_recovery_and_force_norm": ("P",),
    "pure_moment_does_not_become_force": ("M",),
    "inactive_gap_preserves_parallel_spring_and_its_action": ("S",),
    "closed_axial_stop_selects_same_state_for_nodes_and_elements": ("G",),
    "axial_and_torsion_fields_are_constant": ("C",),
    "opposite_signed_sum_recomputes_magnitudes": ("P", "N"),
    "tiny_primitive_retains_precision_until_combination_publication": ("TINY", "DIRECT"),
    "derived_links_resolve_to_the_owning_primitive_case": ("FIRST", "SECOND"),
    "full_distributed_load_assembly_and_cut_recovery": ("U",),
    "partial_wind_assembly_and_cut_recovery": ("W",),
}
EXPECTED_COUNT = {
    "P": 9,
    "M": 8,
    "S": 8,
    "G": 8,
    "C": 6,
    "U": 8,
    "W": 8,
    "SUM": 3,
    "SCALED": 1,
    "DIRECT": 1,
    "load:thermal": 2,
}
GAP = {"S": {"support:gap": 0}, "G": {"support:gap": 1}}
SCALE = {
    "mm": ("displacement", "m", 1e-3),
    "N": ("force", "N", 1.0),
    "N*m": ("moment", "N*m", 1.0),
    "MPa": ("stress", "Pa", 1e6),
}
FORCE = "support_reaction_force_magnitude_v2"
AXIAL = "element_local_axial_force"
SHEAR = "element_local_shear_force_y"
BEND = "element_local_bending_moment_z"
TIP = "node:tip"
ROOT = "support:root"
G = "support:gap"
X = "global_nodal_displacement_x"
Y = "global_nodal_displacement_y"
STATE = "nonlinear_support_active_set_state_code"
LOC = [("quarter_1", 0.5), ("midspan", 1.0), ("quarter_3", 1.5)]
I = math.pi * (0.168**4 - 0.154**4) / 64
EI = 200e9 * I


def require(ok, detail):
    if not ok:
        raise ValueError(detail)


def frozen():
    with Path("execution/_Decomposition/ReferenceClassification.csv").open() as f:
        (row,) = (r for r in csv.DictReader(f) if r["Location"] == LOCATION)
    require(row["CON02"] == "carries" and row["Undeclared"] == "14/17", "classification drift")
    for source, blob in SOURCES.items():
        path = LOCATION + "/" + source
        actual = subprocess.check_output(
            ["git", "hash-object", "product/reference/" + path], text=True
        ).strip()
        before = subprocess.check_output(
            ["git", "--no-replace-objects", "-C", live.roots[0], "rev-parse", "a47e75ffc9:" + path], text=True
        ).strip()
        require(actual == blob == before, path)
    by_id = defaultdict(dict)
    for call in lines(DATA / "calls.jsonl.gz"):
        if NAME not in call["packages"]:
            continue
        key, mode = call["request"], call["mode"]
        require(
            call["entry"] == "typed" and mode in PROFILE and mode not in by_id[key], "invalid original call"
        )
        require(call["outcome"] == {"blocking": [], "mechanics": "MECHANICS_SOLVED"}, "historical outcome")
        test = call["test"].removeprefix("tests::")
        binary, site = (
            ("authored_units_product", "tests/authored_units_product.rs:64")
            if test in THERMAL
            else ("open_pipe_stress_physics_audit_regression", "src/lib.rs:74")
        )
        require(call["binary"] == binary and call["site"] == site, "incorrect original entry")
        by_id[key][mode] = test
    require(len(by_id) == 14, "missing original requests")
    for key, calls in by_id.items():
        require(calls.keys() == PROFILE.keys() and len(set(calls.values())) == 1, key)
    return {key: calls["SparseInteractive"] for key, calls in by_id.items()}


def population(items, tests):
    counts = Counter()
    seen = set()
    for item in items:
        key = item["id"]
        require(identity(item["request"]) == key and key not in seen and key in tests, "request identity")
        require(
            item["group"] == "none" and item["packages"] == [NAME] and item["outcome"] == "MECHANICS_SOLVED",
            key,
        )
        seen.add(key)
        model = item["request"]["model"]
        test = tests[key]
        cases = tuple(c["id"] for c in model["load_cases"])
        expected_combo = {("P", "N"): ["SUM"], ("TINY", "DIRECT"): ["SCALED"]}.get(cases, [])
        require([c["id"] for c in model["combinations"]] == expected_combo, "combination identity")
        require(cases == (("load:thermal",) if test in THERMAL else TESTS[test]), key)
        if test in THERMAL:
            project, unit, magnitude, scale = THERMAL[test]
            require(model["project"]["id"] == "project:authored-unit-contract", "authored origin")
            require(model["project"]["units"]["temperature"] == project, "project spelling")
            (load,) = model["load_cases"][0]["primitive_loads"]
            require(
                load["provenance"] == "user_entered_local_preview"
                and load["dimension"] == "temperature_interval"
                and load["magnitude"] == {"unit": unit, "value": magnitude},
                "authored thermal load",
            )
            (material,) = model["materials"]
            factor = 1 if scale == "GPa" else 1.0e9
            for name, basis in (("elastic_modulus", 200), ("shear_modulus", 77)):
                require(material[name] == {"unit": scale, "value": basis * factor}, name)
        else:
            require(model["project"]["id"] == "project:physics-audit", "beam origin")
        if cases == ("C",):
            test += "-" + model["load_cases"][0]["primitive_loads"][0]["direction"]
        counts[test] += 1
    required = set(THERMAL) | set(TESTS)
    common = "axial_and_torsion_fields_are_constant"
    required.remove(common)
    required.update((common + "-global_x", common + "-RX"))
    require(seen == tests.keys() and counts == Counter(required), "omitted physics-audit input")


@dataclass(frozen=True)
class Target:
    entity: str
    kind: str
    unit: str
    expected: float
    location: str = ""
    component: str = ""
    magnitude: bool = False

    def matches(self, row):
        details = row.get("metadata") or {}
        return (
            row["kind"] == self.kind
            and row["entity_ref"] == self.entity
            and (not self.location or details.get("location") == self.location)
            and (not self.component or details.get("component") == self.component)
        )


def station(kind, unit, value, where, magnitude=True):
    return Target("pipe:beam", kind, unit, value, location=where, magnitude=magnitude)


def oracle(item):
    """Source criteria in SI. Points are signed unless the original selects a magnitude."""
    model = item["request"]["model"]
    cases = tuple(c["id"] for c in model["load_cases"])
    point = 350.0 * 2**3 / (3 * EI)
    if cases == ("load:thermal",):
        return {"load:thermal": [Target(TIP, X, "mm", 0.0072), Target("support:anchor", FORCE, "N", 0.0)]}
    if cases == ("P",):
        specs = [
            Target(TIP, Y, "mm", point),
            Target(ROOT, FORCE, "N", 350.0),
            station(BEND, "N*m", 700.0, "end_i"),
        ]
        for k, x in LOC:
            specs.extend([station(BEND, "N*m", 350.0 * (2.0 - x), k), station(SHEAR, "N", 350.0, k)])
        return {"P": specs}
    if cases == ("M",):
        specs = [Target(ROOT, FORCE, "N", 0.0), station(BEND, "N*m", 100.0, "midspan")]
        specs.extend(
            Target(
                ROOT,
                "support_reaction_component_v2",
                "N" if k[0] == "F" else "N*m",
                -100.0 if k == "Mz" else 0.0,
                component=k,
            )
            for k in ("Fx", "Fy", "Fz", "Mx", "My", "Mz")
        )
        return {"M": specs}
    if cases == ("S",):
        u = 350.0 / (3 * EI / 2**3 + 1.0e6)
        remain = 350.0 - 1.0e6 * u
        return {
            "S": [
                Target(TIP, Y, "mm", u),
                Target("support:spring", FORCE, "N", 1.0e6 * u),
                Target(ROOT, FORCE, "N", remain),
                station(BEND, "N*m", remain, "midspan"),
                Target(G, "nonlinear_support_final_displacement", "mm", u),
                Target(G, "nonlinear_support_final_reaction", "N", 0.0),
                station(SHEAR, "N", remain, "end_j", False),
            ]
        }
    if cases == ("G",):
        return {
            "G": [
                Target(G, "nonlinear_support_final_displacement", "mm", 0.0),
                Target(G, "nonlinear_support_final_reaction", "N", -350.0),
                Target(TIP, X, "mm", 0.0),
                Target(TIP, "displacement_magnitude", "mm", 0.0),
                *[station(AXIAL, "N", 0.0, k, False) for k, x in LOC],
            ]
        }
    if cases == ("C",):
        direction = model["load_cases"][0]["primitive_loads"][0]["direction"]
        if direction == "global_x":
            force, unit, stress = AXIAL, "N", "element_local_axial_normal_stress"
            sigma = 350.0 / (math.pi * (0.168**2 - 0.154**2) / 4)
        else:
            require(direction == "RX", "wrong torsion fixture")
            force, unit, stress = (
                "element_local_torsional_moment",
                "N*m",
                "element_local_torsional_shear_stress",
            )
            sigma = 350.0 * 0.084 / (2 * I)
        return {
            "C": [
                t for k, x in LOC for t in (station(force, unit, 350.0, k), station(stress, "MPa", sigma, k))
            ]
        }
    if cases == ("P", "N"):
        return {
            "SUM": [
                Target(TIP, Y, "mm", 0.0),
                Target(TIP, "displacement_magnitude", "mm", 0.0),
                Target(ROOT, FORCE, "N", 0.0),
            ]
        }
    if cases == ("TINY", "DIRECT"):
        return {k: [Target(TIP, Y, "mm", point)] for k in ("DIRECT", "SCALED")}
    if cases == ("FIRST", "SECOND"):
        return {}
    require(cases in (("U",), ("W",)), "unrecognized physics-audit case")
    a, b = (0.0, 2.0) if cases == ("U",) else (0.5, 1.5)
    tip = 100.0 * (2.0 * (b**3 - a**3) - (b**4 - a**4) / 4.0) / (6 * EI)
    specs = [Target(TIP, Y, "mm", tip), Target(ROOT, FORCE, "N", 100.0 * (b - a))]
    for k, x in LOC:
        specs.extend([station(SHEAR, "N", 100.0 * (b - x), k), station(BEND, "N*m", 50.0 * (b - x) ** 2, k)])
    return {cases[0]: specs}


def one(rows, spec):
    matches = [r for r in rows if spec.matches(r)]
    require(len(matches) == 1 and matches[0]["unit"] == spec.unit, f"missing, repeated or wrong unit {spec}")
    return matches[0]


def inspect(item, envelope):
    require(envelope["status"]["mechanics"] == "MECHANICS_SOLVED", "not solved")
    model = item["request"]["model"]
    keys = {("load_case", case["id"]) for case in model["load_cases"]}
    keys.update(("combination", combo["id"]) for combo in model["combinations"])
    by_id, by_case = {}, defaultdict(list)
    for r in envelope["results"]:
        require(type(r["value"]) in (float, int) and math.isfinite(r["value"]), "nonfinite")
        require(r["id"] not in by_id, "duplicate result")
        by_id[r["id"]] = r
        basis = r.get("basis_ref") or {}
        if basis.get("ref_type") in ("combination", "load_case"):
            by_case[basis["ref_type"], basis["ref_id"]].append(r)
    require(by_case.keys() == keys, "case inventory")
    edges = []
    if ("load_case", "SECOND") in keys:
        for r in by_case["load_case", "SECOND"]:
            for ref in r.get("source_result_refs", []):
                if ref.startswith("result:"):
                    require(
                        ref in by_id and by_id[ref]["basis_ref"] == r["basis_ref"],
                        "dangling or cross-case edge",
                    )
                    edges.append((r["id"], ref))
        require(edges and len(set(edges)) == len(edges), "derived case link loss")
    return by_case, sorted(edges)


def row(key, kind, unit, value):
    return dict(id=key, kind=kind, unit=unit, value=value)


def actual(reference, key, case, combo, specs, rows):
    observations, required, states = [], [], {}
    for r in rows:
        if r["kind"] == STATE:
            entity = r["entity_ref"]
            require(
                entity not in states and r["unit"] == "state_code" and r["value"] in (0.0, 1.0), "bad state"
            )
            states[entity] = int(r["value"])
    for spec in specs:
        r = one(rows, spec)
        kind, unit, scale = SCALE[spec.unit]
        value = abs(r["value"]) if spec.magnitude else r["value"]
        observations.append(row(r["id"], kind, unit, value * scale))
        required.append(row(r["id"], kind, unit, spec.expected))
    if case == "S":
        end = one(rows, station(SHEAR, "N", 0.0, "end_j"))
        observations.append(
            row("equilibrium:tip:FY", "force", "N", 350.0 - end["value"] - 1.0e6 * specs[0].expected)
        )
        required.append(row("equilibrium:tip:FY", "force", "N", 0.0))
    if case == "G":
        end = one(rows, station(AXIAL, "N", 0.0, "end_j"))
        reaction = one(rows, Target(G, "nonlinear_support_final_reaction", "N", 0.0))
        observations.append(row("equilibrium:tip:FX", "force", "N", 350.0 + reaction["value"] - end["value"]))
        required.append(row("equilibrium:tip:FX", "force", "N", 0.0))
    require(len(required) == EXPECTED_COUNT[case], "incomplete reference mapping")
    shared = dict(request=key, case=case, reference=reference, combination=combo)
    return (
        dict(shared, values=required, states=GAP.get(case, {})),
        dict(shared, values=observations, states=states, solved=True),
    )


def must_reject(action, reason):
    try:
        action()
    except ValueError:
        return
    raise AssertionError("accepted " + reason)


def trial(item, test, old, new, mode, counters, details):
    cases, edges = inspect(item, old)
    later, links = inspect(item, new)
    require(edges == links, "changed links")
    if links:
        for attack in ["dangling", "cross", "missing"]:
            bad = deepcopy(new)
            entry = next(r for r in bad["results"] if r["id"] == links[0][0])
            if attack == "missing":
                for r in bad["results"]:
                    r.pop("source_result_refs", None)
            elif attack == "dangling":
                entry["source_result_refs"][0] = "result:missing"
            else:
                entry["source_result_refs"][0] = cases["load_case", "FIRST"][0]["id"]
            must_reject(lambda: inspect(item, bad), attack)
            counters["link_controls"] += 1
        counters["case_qualified_links"] += len(edges)
    counters["solved_requests"] += 1
    counters["solved_cases"] += len(item["request"]["model"]["load_cases"])
    counters["combinations"] += len(item["request"]["model"]["combinations"])
    for key, rows in later.items():
        if key[0] == "load_case":
            bad = dict(new, results=[r for r in new["results"] if r not in rows])
            must_reject(lambda: inspect(item, bad), "omitted live load case")
            counters["load_case_controls"] += 1
    for case, specs in oracle(item).items():
        combo = case in ("SUM", "SCALED")
        group = ("combination" if combo else "load_case", case)
        reference = (
            LOCATION + ("/tests/authored_units_product.rs#" if test in THERMAL else "/src/lib.rs#") + test
        )
        arguments = (reference, item["id"], case, combo, specs)
        expected, base = actual(*arguments, cases[group])
        repeated, head = actual(*arguments, later[group])
        require(expected == repeated, "changed source selectors")
        change = live.compare("physics " + mode, expected, base, head)
        if not change.base.passed or not change.head.passed:
            raise ValueError((item["id"], mode, case, change.base.failures, change.head.failures))
        require(
            len(change.head.measurements) == len(expected["values"]) == len(change.base.measurements),
            "no comparison",
        )
        counters["numeric_groups"] += 1
        counters["values"] += len(change.head.measurements)
        counters["states"] += len(head["states"])
        if details:
            print(
                json.dumps(
                    {"test": test, "entry": mode, "expected": expected, "base": base, "head": head},
                    sort_keys=True,
                )
            )
        for i in range(len(expected["values"])):
            for attack in ("drop", "perturb-observed", "perturb-expected", "wrong-unit"):
                changed = deepcopy(expected if attack == "perturb-expected" else head)
                values = changed["values"]
                if attack == "drop":
                    values.pop(i)
                elif attack == "wrong-unit":
                    values[i]["unit"] = "different"
                else:
                    values[i]["value"] += max(1.0, abs(values[i]["value"]))
                result = (
                    compare_change(changed, base, head)
                    if attack == "perturb-expected"
                    else compare_change(expected, base, changed)
                )
                require(not result.passed and not result.head.passed, "accepted " + attack)
                counters[attack] += 1
        if head["states"]:
            for wrong in ({}, {G: 1 - head["states"][G]}):
                require(
                    not compare_change(expected, base, dict(head, states=wrong)).passed,
                    "accepted wrong state",
                )
                counters["state_controls"] += 1
        for attack in (
            dict(head, solved=False),
            dict(head, case="wrong"),
            dict(head, request="other"),
            dict(head, combination=not combo),
        ):
            require(not compare_change(expected, base, attack).passed, "accepted wrong invocation")
            counters["identity_controls"] += 1
        if case == "M":
            bad = deepcopy(later[group])
            one(bad, Target(ROOT, FORCE, "N", 0.0))["value"] = 100.0
            _, wrong = actual(*arguments, bad)
            require(not compare_change(expected, base, wrong).passed, "accepted force-plus-moment")
            counters["physical_controls"] += 1
        if case == "P":
            bad = deepcopy(later[group])
            one(bad, station(BEND, "N*m", 0.0, "midspan"))["value"] = 0.0
            _, wrong = actual(*arguments, bad)
            require(not compare_change(expected, base, wrong).passed, "accepted missing station recovery")
            counters["physical_controls"] += 1
        bad = [r for r in later[group] if not specs[0].matches(r)]
        must_reject(lambda: actual(*arguments, bad), "omitted live value")
        counters["raw_omissions"] += 1


def typed(item, mode):
    data = encode(item["request"])
    old, new = [
        subprocess.check_output([base / "typed", mode], cwd=root, input=data, timeout=30)
        for base, root in zip(live.bins, live.roots)
    ]
    require(old == new, f"typed envelopes differ {item['id']} {mode}")
    return json.loads(old), json.loads(new)


def check_all():
    tests = frozen()
    items = [r for r in inventory() if NAME in r["packages"]]
    population(items, tests)
    for i in range(len(items)):
        must_reject(lambda: population(items[:i] + items[i + 1 :], tests), "dropped request")
    counts = defaultdict(Counter)
    seen = set()
    for item, old, new in live.pairs({NAME}):
        key = item["id"]
        require(key in tests and key not in seen, "unexpected solved ID")
        seen.add(key)
        trial(item, tests[key], old, new, "value-sparse", counts["value-sparse"], False)
        for mode in PROFILE.values():
            before, after = typed(item, mode)
            if mode == "sparse_interactive":
                require(
                    old["results"] == before["results"] and new["results"] == after["results"],
                    "entry discrepancy",
                )
            trial(item, tests[key], before, after, mode, counts[mode], False)
    require(seen == tests.keys(), "missing live solve")
    required = dict(
        solved_requests=14, solved_cases=17, combinations=2, numeric_groups=14, values=72, states=2
    )
    for route in ("value-sparse", *PROFILE.values()):
        for name, total in required.items():
            require(counts[route][name] == total, f"{route} omitted {name}")
    return counts
