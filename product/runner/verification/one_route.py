"""Compare the fixed engineering base with the product and the isolated test driver."""
import argparse
from collections import Counter
from concurrent.futures import ProcessPoolExecutor, ThreadPoolExecutor
import json
import multiprocessing
import os
from pathlib import Path
import tempfile

from product.checks.changeset import commit
from product.reference.archive import encode, identity, inventory
from product.reference.translator import translate
from . import numerical, prepare, preservation, replay, route_bindings, route_inventory, route_replay
from .expected import annular, dry_sections, generate, live, plane_factors, source_dry, supplemental
from .expected.__main__ import FAMILIES, run
from .expected.current import CurrentReport
from .expected.population import freeze, require
from .programs import enforce
from .route_history import BASE


class Observations(CurrentReport):
    """Retain the actual contributors before normalization as well as SI readings."""

    def __init__(self, selected):
        super().__init__()
        self.selected = selected
        self.readings = {}

    def compare(self, entry, expected, actual):
        decision = super().compare(entry, expected, actual)
        if expected["request"] in self.selected:
            key = preservation.group(self.cases[-1])
            self.readings[key] = {v["id"]: v for v in actual["values"]}
        return decision


def observe(tool, prepared):
    os.chdir(tool.root)
    inputs = freeze()
    collector = Observations({r["id"] for r in inputs["requests"] if r.get("group") in {"none", "G4"}})
    report = run(inputs, (tool,), FAMILIES, prepared=prepared, observer=collector)
    return report, collector.readings


def dry(tool, rows):
    """Admission and production must be exercised even for a deferred kind."""
    assignments = rows["outside_con01"]
    for row in inventory():
        key = row["id"]
        if key not in assignments:
            continue
        entry = assignments[key]
        body = translate(row["request"])
        require(identity(body) == key, "changed material or input " + key)
        check, output = json.loads(tool.invoke("value", data=encode(body)))
        env = output["Ok"]
        admission = [d["code"] for part in check["Ok"] for d in part if d["severity"] == "blocking"]
        stops = [d["code"] for d in env["diagnostics"] if d["severity"] == "blocking"]
        entry.update(admission=admission, refusals=stops, outcome=env["status"]["mechanics"])
        if entry["deferred"]:
            reasons = {"motion": "EXACT_IMPOSED_DISPLACEMENT_PRIMITIVE_UNSUPPORTED",
                       "skew": "SUPPORT_DIRECTION_SKEW_EXACT_UNSUPPORTED",
                       "difference": "LOAD_COMBINATION_DIFFERENCE_BASIS_EXACT_UNSUPPORTED",
                       "condition": "LOAD_CASE_CONDITION_USE_EXACT_UNSUPPORTED"}
            named = {reasons[k] for k in entry["kinds"] if k in reasons}
            require(named.intersection(stops) and named.intersection(admission) and not env["results"],
                    key + " lost deferred refusal")
            continue
        route_replay.exact(env, key)
        require(not admission and not stops, key + " admission disagrees with solve")
        cases = env["contract_evidence"]["exact_cases"]
        require([c["load_case_id"] for c in cases] == entry["cases"], key + " missing case")
        ids = [r["id"] for r in env["results"]]
        require(len(set(ids)) == len(ids), key + " duplicate result")
        entry["source_recovery"] = [c["load_case_id"] for c in cases
                                    if c.get("recovery_method") == "retained_source_blocks_exact_v1"]
    require(all("outcome" in r for r in assignments.values()), "unexamined input")


def section_trials(tool):
    """Measure the effect of an entered deduction separately from the declaration."""
    from copy import deepcopy

    observations = []
    for item in inventory():
        if item["id"] not in {
            "0d8f3ee59c77374527bd0177699f8040dfc8b50a84eaa366a6a892582600188a",
            "a4941d8d2ae6aa83875983824a9a012d8521bdbd2cadda2a72aa2113974c2b9d",
        } or item.get("group") != "none":
            continue
        for mode in ("sparse_interactive", "dense_scrutiny"):
            original = None
            for loss in (None, 0., .00025, .0006):
                body = deepcopy(item["request"])
                model = body["model"]
                for pipe in model["pipe_segments"]:
                    section = pipe["section"]
                    require("corrosion_allowance" not in section and section["mill_tolerance"]["value"] > 0,
                            "wrong mill trial input")
                    if loss is not None:
                        section["corrosion_allowance"] = dict(unit="m", value=loss)
                raw = tool.invoke("value", mode, data=encode(body))
                admission, solved = json.loads(raw)
                require(not any(d["severity"] == "blocking" for group in admission["Ok"] for d in group),
                        "dry bending input refused")
                env = solved["Ok"]
                route_replay.exact(env, item["id"])
                model["pressure_contract"] = dict(version="3.0.0", mode="exact_pressure_v3", shear_model="euler_bernoulli")
                for case in model["load_cases"]:
                    case["pressure_regions"] = []
                replay.same(tool.invoke("value", mode, data=encode(body)), raw, "empty declaration")
                readings = {r["id"]: r["value"] for r in env["results"]}
                if original is None:
                    original = readings
                common = sorted(original.keys() & readings.keys())
                changed = {k: [original[k], readings[k]] for k in common
                           if not preservation.identical(original[k], readings[k])}
                observations.append(dict(request=item["id"], mode=mode, allowance_m=loss,
                                         common=len(common), changed=changed, summary=env["summary"],
                                         sections=env["contract_evidence"]["exact_cases"][0]["pipe_sections"]))
    require(len(observations) == 16, "incomplete mill sensitivity grid")
    return observations


def differences(before, after):
    require(before.keys() == after.keys(), "changed reading population")
    for key, old in before.items():
        new = after[key]
        require(old.keys() == new.keys(), "lost measured quantity " + str(key))
        for name, row in old.items():
            candidate = new[name]
            if not preservation.identical(row["value"], candidate["value"]) or row["published"] != candidate["published"]:
                yield dict(group=key, result=name, before=row, after=candidate)


def accounting(rows, before, after):
    prior = preservation.index(before["misses"], preservation.miss)
    current = preservation.index(after["misses"], preservation.miss)
    counts = Counter()
    for row in after["cases"]:
        counts[row["request"]] += row["current_count"]
    for key, entry in rows["outside_con01"].items():
        entry["independent_measurements"] = counts[key]
    rows["outside_con01_g4"] = {r["id"]: counts[r["id"]] for r in inventory() if r.get("group") == "G4"}
    rows["new_misses"] = [v for k, v in current.items() if k not in prior]
    rows["inherited"] = [dict(before=v, after=current.get(k)) for k, v in prior.items()]
    rows["unpublished"] = dict(before=before["unpublished"], after=after["unpublished"])
    rows["coverage"] = {label: {k: r[k] for k in ("coverage_gaps", "omitted_fields", "issues", "observed_requests",
                                                    "input_census", "measurements", "passed")}
                        for label, r in (("base", before), ("head", after))}
    rows["additional_attempts"] = {label: [r for r in report["details"]["robustness"] if r["result"] == "unresolved"]
                                   for label, report in (("base", before), ("head", after))}


def compare(root, folder, old, new, output):
    # Why: The classification and references must be fixed before starting the first solve.
    rows = dict(base=old, head=new, **route_inventory.report())
    inputs = freeze()
    with ThreadPoolExecutor(max_workers=3) as compiler:
        models = compiler.submit(generate.generate, folder / "inputs")
        tools = numerical.compile_pair(compiler, root, folder, old, new)
        prepared = models.result()
    base, candidate = tools
    builds = tuple(replay.Build(t.root, t.bin, False) for t in (*tools, route_bindings.driver(candidate)))
    ctx = multiprocessing.get_context("spawn")
    with ProcessPoolExecutor(max_workers=2, mp_context=ctx, max_tasks_per_child=1, initializer=enforce) as pool:
        reports = [pool.submit(observe, t, prepared) for t in tools]
        rows["recorded"] = dict(replay.recorded(builds[1], live.present_metadata(), jobs=1))
        dry(candidate, rows)
        rows["annular_fit"] = plane_factors.check(candidate)
        rows["dry_sections"] = dry_sections.check(candidate)
        rows["mill_sensitivity"] = section_trials(candidate)
        rows["retained_source"] = source_dry.check(candidate)
        (before, old_readings), (after, new_readings) = [job.result() for job in reports]
    rows["entry_comparison"] = route_replay.compare(*builds)
    print("Entry comparison", rows["entry_comparison"], flush=True)
    rows["annular_reactions"] = annular.reconcile(before["details"]["annular"], after["details"]["annular"], True)
    supplemental.reconcile(before["details"]["supplemental"], after["details"]["supplemental"], True)
    rows["changed_quantities"] = list(differences(old_readings, new_readings))
    rows["criteria"] = inputs["criteria"]
    rows["not_held"] = ["hydrostatic_test/REFUSE-TEST-ON-PRESSURE-FREE-ROUTE",
                        "t4_i12/U3-SYS-DEMO-CONNECTOR-001/refusal_variants.annotation_only_joint_on_exact_route"]
    contacts = [{preservation.group(row): row for row in report["cases"] if row["entry"].startswith("contact ")}
                for report in (before, after)]
    require(contacts[0] and contacts[0] == contacts[1], "contact readings, states or coverage changed")
    accounting(rows, before, after)
    output.write_text(json.dumps(rows, default=str, ensure_ascii=False, allow_nan=False, indent=2))
    print("Report", output, "recorded", rows["recorded"], "new misses", len(rows["new_misses"]),
          "inherited", len(rows["inherited"]), "changed readings", len(rows["changed_quantities"]), flush=True)
    return preservation.assess(before, after, numerical.CENSUS, transfer=False)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--base", default=BASE)
    parser.add_argument("--head", default="HEAD")
    parser.add_argument("--output", type=Path, required=True)
    args = parser.parse_args()
    enforce()
    path = args.output.resolve()
    root = prepare.ROOT
    if path.is_relative_to(root) or path.exists() or not __debug__:
        parser.error("use a new output path outside the repository with Python assertions enabled")
    old, new = (commit(root, rev) for rev in (args.base, args.head))
    with tempfile.TemporaryDirectory(prefix="one-route-") as tmp:
        result = compare(root, Path(tmp).resolve(), old, new, path)
    print(result)


if __name__ == "__main__":
    main()
