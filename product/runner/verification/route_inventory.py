"""Fix the undeclared population by input before invoking either solver.

Run as a module for the review list. The old trial recorded only package totals.
The report gives all reproduced IDs and their callers for each difference.
"""
from collections import defaultdict
import csv
import json

from product.reference.archive import DATA, identity, lines
from product.reference.capture import counts
from product.reference.direct.inventory import REFERENCE
from product.reference.translator import translate
from .expected.population import requests, require

DEFERRED = frozenset({"motion", "condition", "skew", "difference"})
# Why: Pin the pre-change assignments at 1a090f69a5 so equal totals cannot hide a swap.
ASSIGNMENTS = "cbfcb8edeb7e7cacc8fe7d8174dccf9f61fa1eff838ebfd4dfa12043c8b2a259"


def is_deferred(kinds):
    return not DEFERRED.isdisjoint(kinds)


def lifted_family(component):
    if "objective_connector" in component:
        return False
    kind = component["kind"]
    use = component.get("mechanics_interface", {}).get("solver_consumption")
    if kind in ("bend", "elbow"):
        return use != "curved_bend_macro_element"
    if kind == "expansion_joint":
        return use == "not_solver_consumed"
    return kind not in {"valve", "flange", "reducer", "branch", "tee", "branch_connection", "rigid", "specialty"}


def classify(model):
    """Inspect the original records, never an outcome or a caller's package."""
    cases = model["load_cases"]
    loads = [load for case in cases for load in case["primitive_loads"]]
    kinds = set()
    if any(lifted_family(c) for c in model["components"]):
        kinds.add("family")
    if any(load["category"] == "imposed_displacement" and load["target"]["type"] == "support" for load in loads):
        kinds.add("motion")
    if any("condition_use" in c for c in cases):
        kinds.add("condition")
    if any("difference_basis" in c for c in model["combinations"]):
        kinds.add("difference")
    if any(sum(x != 0 for x in s.get("direction", {}).values()) >= 2 for s in model["supports"]):
        require(not any(s.get("nonlinear") for s in model["supports"]), "nonlinear inclined support")
        kinds.add("skew")
    if "shear_model" in model.get("model_settings", {}):
        kinds.add("shear")
    # Why: Component weights and manual overrides also use the generated load prefix.
    if any(
        load["id"].startswith("load:self-weight:")
        and json.loads(load["provenance"]).get("mass_method") == "source_od_effective_wall_areas/v1"
        for load in loads
    ):
        kinds.add("weight")
    if len({c["id"].replace(":", "-") for c in cases}) != len(cases):
        kinds.add("collision")
    return frozenset(kinds or {"missing"})


def inputs():
    """Bind each translated input (including both material lists) to its complete original."""
    members = {}
    links = set()
    for row in requests():
        if row.get("group") != "none":
            continue
        key, request = row["id"], row["request"]
        model = request["model"]
        require("pressure_contract" not in model and identity(translate(request)) == key,
                f"{key}: changed undeclared translation")
        cases = model["load_cases"]
        members[key] = dict(packages=row["packages"], project=model["project"]["id"],
                            cases=[c["id"] for c in cases], digests=[identity(c) for c in cases],
                            kinds=sorted(classify(model)))
        links.update((p, key) for p in row["packages"])
    require(len(members) == 1222 and sum(len(m["cases"]) for m in members.values()) == 1480,
            "undeclared request or case missing")
    check_assignments(members)
    generated = REFERENCE / "models/generated"
    for path in generated.rglob("*.jsonl"):
        package = path.relative_to(generated).with_suffix("").as_posix()
        with path.open() as stream:
            for line in stream:
                item = json.loads(line)
                key = item["id"]
                if key in members:
                    require((package, key) in links and identity(item["input"]) == key,
                            f"{package}/{key}: unexpected or changed package input")
                    links.remove((package, key))
    require(not links, f"missing package inputs {sorted(links)}")
    return members


def check_assignments(members):
    population = {k: [m["packages"], m["digests"], m["kinds"]] for k, m in members.items()}
    require(identity(population) == ASSIGNMENTS, "undeclared inputs, cases, packages or kinds changed")


TRIAL = {
    "missing": "would solve on the exact route",
    "family": "are refused for an element family",
    "motion": "are refused for imposed support motion",
    "condition": "are refused for operating conditions",
    "skew": "are refused for a skewed or inclined support",
    "difference": "are refused for a declared difference basis",
    "weight": "not settled: they carry generated self-weight",
    "shear": "not settled: the shear model",
    "collision": "are refused for a result-identifier collision",
}


def trial_kinds(kinds):
    """The trial counted two generated-weight requests under motion and collision.
    Keep both flags on those inputs for the actual comparisons.
    """
    if kinds in (["motion", "weight"], ["collision", "weight"]):
        return kinds[:1]
    return kinds


def totals(rows):
    return len(rows), sum(len(r["cases"]) for r in rows)


def differences(members):
    packages = defaultdict(list)
    for member in members.values():
        for name in member["packages"]:
            packages[name].append(member)
    census = json.loads((DATA / "differences.json").read_text())
    changed = {}
    with counts.REGISTER.open() as stream:
        for row in csv.DictReader(stream):
            if row["Undeclared"] in ("", "0/0"):
                continue
            name = counts.package_name(row["Location"])
            rows = packages.pop(name)
            current = totals(rows)
            require(row["Undeclared"] == "%d/%d" % current, f"{name}: Undeclared disagrees")
            original = counts.figures(row["CON01"], "under every answer: " + counts.PAIR)
            for kind, phrase in TRIAL.items():
                previous = counts.figures(row["CON01"], counts.PAIR + " " + phrase)
                actual = totals([m for m in rows if kind in trial_kinds(m["kinds"])])
                if previous != actual:
                    changed.setdefault(name, {})[kind] = (previous, actual)
            if name in changed or current != original:
                require(census.get(name + "/none") == [list(original), list(current)],
                        f"{name}: trial change absent from DEL-02-01")
    require(not packages, f"missing classification {sorted(packages)}")
    # Why: A package total alone cannot justify a change of kind inside that package.
    require(changed == {
        "rt_a4_combinations": {"missing": ((34, 96), (27, 77))},
        "skew_restraints": {"skew": ((28, 29), (32, 33))},
        "t3_r1": {"missing": ((0, 0), (43, 44)), "weight": ((0, 0), (3, 3))},
        "t4_i6": {"missing": ((0, 0), (5, 5))},
        "t4_o13": {"missing": ((3, 3), (2, 2))},
        "t4_u4a": {"missing": ((12, 12), (14, 14))},
        "w15c_eccentric_reducer": {"missing": ((9, 9), (11, 11))},
    }, f"unexplained trial differences {changed}")
    return changed


def by_request():
    return {key: frozenset(m["kinds"]) for key, m in report()["outside_con01"].items()}


def report():
    members = inputs()
    changed = differences(members)
    sites = defaultdict(lambda: defaultdict(set))
    for call in lines(DATA / "calls.jsonl.gz"):
        if call["request"] in members:
            for name in call["packages"]:
                sites[call["request"]][name].add(f'{call["binary"]} {call["site"]} {call["test"]}')
    for key, m in members.items():
        require(set(m["packages"]) == sites[key].keys(), f"{key}: missing caller")
        m["callers"] = {p: sorted(s) for p, s in sites[key].items()}
        m["deferred"] = is_deferred(m["kinds"])
    groups = {k: totals([m for m in members.values() if k in m["kinds"]]) for k in TRIAL}
    require(groups["missing"][0] >= 910 and groups["family"][0] >= 10, "original trial shortfall")
    return dict(outside_con01=members, trial_differences=changed, by_kind=groups,
                deferred=totals([m for m in members.values() if m["deferred"]]))


if __name__ == "__main__":
    print(json.dumps(report(), sort_keys=True, indent=2))
