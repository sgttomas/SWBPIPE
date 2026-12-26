"""Challenge the measurement through the value entry, including held replay and W8."""
from copy import deepcopy
import json
import os
from pathlib import Path
import subprocess
import struct

from product.reference.archive import encode, identity
from product.reference.raw.sources import MODES
from . import measurement, recovery, support_states
from .expected.combination import witnesses
from .expected.population import require

ROOT = Path("product/reference")


def wind(profile, off):
    items = witnesses.cases()
    result = []
    for mode in MODES.values():
        pair = []
        for side, body in witnesses.requests(items["W8"], items):
            data = encode(body)
            run = subprocess.run([profile / "value", mode], input=data, check=True, capture_output=True,
                                 env=dict(os.environ, SWBPIPE_OFF=off, SWBPIPE_WIND_TRACE="1"))
            trace = dict(line.split(" ", 1) for line in run.stderr.decode().splitlines())
            require(trace.keys() == {"intensity", "force", "ordinary"}, "incomplete W8 observation")
            require(trace["intensity"] == struct.pack(">d", 0.25).hex(), "W8 intensity")
            rows = json.loads(run.stdout)[1]["Ok"]["results"]
            value, = [r["value"] for r in rows if r["id"] == "result:disp:B:ux" and r["unit"] == "mm"]
            pair.append(dict(side=side, exact_force=str(witnesses.recipe(body)), intensity=trace["intensity"],
                             force=json.loads(trace["force"]), ordinary=json.loads(trace["ordinary"]),
                             published_mm=struct.pack(">d", value).hex()))
        first, second = pair
        require(first["exact_force"] != second["exact_force"] and first["force"] == second["force"]
                and first["ordinary"] == second["ordinary"], "unexpected first W8 difference")
        result.append(dict(mode=mode, pair=pair))
    return result


def guard_trial(product, switched):
    """The edited three-pipe control has a tip force and no independent packet of its own."""
    from .expected.population import requests
    from .expected.systems.t3 import control_reason

    key = "97e26f7dc8aaecf0965d77366f009917eae2a69067db253cf50ee668ea2a392e"
    item, = [row for row in requests() if row["id"] == key]
    require(item["packages"] == ["t3_r1"] and control_reason(item), "wrong soft-branch control")
    data = encode(item["request"])
    for mode in MODES.values():
        for route in ("product", "replay"):
            left, right = (p if route == "product" else p.parent / "historical/release" for p in (product, switched))
            _, on = measurement.solve(left, data, mode)
            _, certificate = measurement.solve(right, data, mode, "a")
            _, guard = measurement.solve(right, data, mode, "g")
            _, together = measurement.solve(right, data, mode, "ag")
            require(measurement.exact_publication(on) == measurement.exact_publication(certificate),
                    f"{key} {mode} {route} certificate changed values")
            require(measurement.difference(on, guard, key).get("changed") and
                    measurement.exact_publication(guard) == measurement.exact_publication(together),
                    f"{key} {mode} {route} did not isolate the guard")


def challenge_publication(reply):
    """Exercise the real response with one altered bit, case outcome, warning or state identity."""
    original = measurement.exact_publication(reply)
    for fault in ("value", "case", "warning", "support", "text"):
        changed = deepcopy(reply)
        envelope = changed["Ok"]
        if fault == "value":
            import math
            row = envelope["results"][0]
            row["value"] = math.nextafter(row["value"], math.inf)
        if fault == "case":
            envelope["numerical_quality"]["cases"][0]["solve_quality"] = "changed"
        if fault == "warning":
            envelope["diagnostics"].append(dict(severity="warning", code="additional", affected_refs=["case"]))
        if fault == "support":
            state = next(r for r in envelope["results"] if r["kind"] == support_states.STATE[0])
            state["entity_ref"] += "-different"
        if fault == "text":
            envelope["diagnostics"][0]["message"] = "other wording"
        require((original == measurement.exact_publication(changed)) == (fault == "text"), fault + " control")


def publication_controls(profile):
    """Check the named straight members, both reaction views and nonzero reference loads."""
    from .expected.population import requests

    selected = {
        "a779bb8dc9": {"pipe:nbrF"},
        "238f27f103": {"pipe:1", "pipe:2"},
        "2a2dca5a06": set(),
        "22a4638b44": set(),
    }
    for row in requests():
        if row["id"][:10] not in selected:
            continue
        pipes = selected.pop(row["id"][:10])
        data = encode(row["request"])
        for trial in ("c", measurement.WITH_SEARCH, measurement.DISABLED):
            _, answer = measurement.solve(profile, data, "sparse_interactive", trial)
            envelope = support_states.solved(answer)
            require(envelope, row["id"] + " lost a reference load or member")
            measurement.verify_disabled(answer, trial, row["id"])
            if pipes and trial == "c":
                try:
                    measurement.verify_disabled(answer, measurement.DISABLED, row["id"])
                except ValueError as error:
                    require("retained a certified maximum" in str(error), "wrong rejection for surviving peak")
                else:
                    raise ValueError("accepted diagnostic peak in the disabled run")
            if trial != measurement.DISABLED:
                peaks = {r["entity_ref"] for r in envelope["results"] if r["kind"] == "pipe_elastic_normal_stress_maximum_v2"}
                require(pipes <= peaks, row["id"] + " point-input search lost a straight peak")
    require(not selected, "missing publication controls")


def switches(product, switched):
    guard_trial(product, switched)
    publication_controls(switched)
    controls = {}
    mode = "sparse_interactive"
    for name in ("c1", "c1_gap"):
        path = ROOT / "validation/references/rt_a3_s6/requests" / (name + ".json")
        data = encode(json.loads(path.read_bytes()))
        raw, on = measurement.solve(product, data, mode)
        require(raw == measurement.solve(switched, data, mode, "")[0], "enabled " + name)
        if name == "c1_gap":
            challenge_publication(on)
        for trial in ("c", measurement.DISABLED):
            _, answer = measurement.solve(switched, data, mode, trial)
            diff = measurement.difference(on, answer, name)
            require(support_states.solved(on) and support_states.solved(answer), "lost " + name)
            if name == "c1":
                values = {r["id"]: r["value"] for r in answer["Ok"]["results"]}
                require(values["result:support-action:11:load:VACUUM:13:support:GUIDE:Fx"] ==
                        values["result:loadcase:load-VACUUM:nonlinear-support:support-GUIDE:ux-reaction"],
                        "conflicting GUIDE reaction publications")
            if name == "c1" or trial == "c":
                require(bool(diff.get("changed")) == (name == "c1"), "wrong publication for " + name)
            controls[name, trial] = diff
    for item in recovery.requests(ROOT / "baseline"):
        data = encode(item["request"])
        _, on = measurement.solve(product, data, mode)
        off = measurement.solve(switched, data, mode, measurement.DISABLED)[1]
        require(on["Ok"].get("source_block_recovery") and support_states.solved(off)
                and not off["Ok"].get("source_block_recovery"), "source recovery still active")
        controls[item["id"], measurement.DISABLED] = measurement.difference(on, off, item["id"])
        try:
            measurement.verify_disabled(on, measurement.DISABLED, item["id"])
        except ValueError as exc:
            require("retained source recovery" in str(exc), "wrong cause for rejected source answer")
        else:
            raise ValueError("a surviving source answer escaped the control")
    return {"/".join(key): value for key, value in controls.items()}


def held_replay(row, model):
    combinations = {c["id"]: c for c in model["combinations"]
                    if c.get("subtrahend_support_state") == "minuend_final"}
    required = bool(combinations) and row["route"] == "replay"
    require(("held" in row) == required, f"{row['id']} missing or unexpected held replay")
    if not required:
        return None
    trials = row["held"]
    require(set(trials) == {"on", *measurement.TRIALS}, "incomplete held trials")
    control = row["id"] == "3622c7eaf461afc523a4ec5e2282221e14e880a07159d2d0b97f9f3bb185422a"
    for trial, records in trials.items():
        if control:
            require(records is None, "unexpected derivation on the held control")
            continue
        require(records and len(records) == len(combinations) and
                {r["combination_id"] for r in records} == combinations.keys(), f"{trial} missing held derivation")
        for record in records:
            combo = combinations[record["combination_id"]]
            require(record["source"]["load_case_id"] == combo["minuend_id"] and
                    record["target"]["load_case_id"] == combo["subtrahend_id"] and
                    record["source"]["solver_mode"] == row["mode"] and record["outcome"] and
                    record["standing"]["kind"], f"{trial} wrong held operands or outcome")
    return dict(request=row["id"], mode=row["mode"], trials=trials,
                lost={t: x["lost"] for t, x in row["off"].items() if x.get("lost")})


def unique_fields(pairs):
    result = dict(pairs)
    require(len(result) == len(pairs), "duplicate evidence field")
    return result


def census(paths):
    """Reconcile slices to the capture, including both original and restored undeclared models."""
    from collections import Counter
    from .expected.population import requests
    from .replay import bound_ids

    items = {row["id"]: row for row in requests() if row.get("reason") != "typed only"}
    remaining = {(key, mode, route) for key, row in items.items() for mode in MODES.values()
                 for route in (("product",) if "pressure_contract" in row["request"]["model"] else ("product", "replay"))}
    bound = bound_ids(items.values())
    counts = Counter()
    totals = {}
    builds = set()
    held = []
    recorded_failures = {}
    for path in paths:
        with path.open() as source:
            for line in source:
                row = json.loads(line, object_pairs_hook=unique_fields)
                builds.add((row.get("build"), row.get("baseline")))
                require(len(builds) == 1 and row.get("build") and row.get("baseline")
                        and row["build"] != row["baseline"], "unidentified or mixed builds")
                key = row["id"], row["mode"], row["route"]
                require(key in remaining, f"unexpected or duplicate reply {key}")
                remaining.remove(key)
                require(set(row["off"]) == set(measurement.TRIALS), f"missing switch {key}")
                counts[row["route"]] += 1
                record = row["id"] in bound and row["mode"] == "sparse_interactive" and row["route"] == "product"
                require(("cases" in row) == record and ("values" in row) == record, "wrong recorded entry or mode")
                if record:
                    counts.update(requests=1, cases=row["cases"], values=row["values"])
                replay = held_replay(row, items[row["id"]]["request"]["model"])
                if replay:
                    if not held:
                        for damaged in ({}, {"held": dict(list(row["held"].items())[1:])}):
                            trial = {k: v for k, v in row.items() if k != "held"}
                            try:
                                held_replay(dict(trial, **damaged), items[row["id"]]["request"]["model"])
                            except ValueError:
                                continue
                            raise ValueError("missing held evidence accepted")
                    held.append(replay)
                digest = row.pop("observation", None)
                require(digest == identity(row), f"changed scan evidence {key}")
                for trial, change in row["off"].items():
                    if "recorded" in change:
                        require(record and change["recorded"], "unexpected recorded failure")
                        if trial == measurement.DISABLED:
                            recorded_failures[row["id"]] = change["recorded"]
                    tally = totals.setdefault(row["route"] + "/" + trial, Counter())
                    tally.update(replies=1, solved=row["solved"], changed=bool(change.get("changed")),
                                 lost=bool(change.get("lost")), outcomes=bool(change.get("outcome")),
                                 supports=len(change.get("states", [])), quality="quality" in change,
                                 recorded=len(change.get("recorded", {})))
    require(not remaining, f"missing {len(remaining)} replies")
    require(len(held) == 14 and len({r["request"] for r in held}) == 7, "incomplete held replay population")
    require((counts["requests"], counts["cases"], counts["values"]) == (1839, 2155, 1194056), "recorded census")
    build, baseline = builds.pop()
    return dict(counts=counts, trials=totals, build=build, baseline=baseline,
                held=held, recorded_failures=recorded_failures)
