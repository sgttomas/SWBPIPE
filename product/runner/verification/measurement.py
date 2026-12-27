"""Measure the effect of each switch against the same product and the frozen sparse cases."""
import argparse
from collections import Counter, deque
from concurrent.futures import ThreadPoolExecutor
from dataclasses import asdict
import json
import os
from pathlib import Path
import subprocess

from product.reference.archive import encode, identity
from product.reference.comparison import compare_recorded
from product.reference.raw.sources import MODES
from product.reference.records import extract
from product.reference.translator import translate
from . import programs, replay, support_states
from .expected.population import requests, require

STEPS = "abcde"
WITH_SEARCH = STEPS + "g"
DISABLED = WITH_SEARCH + "p"
TRIALS = (*STEPS, "g", WITH_SEARCH, DISABLED)


def build_identity(profile):
    """Keep both product and replay executables bound to every slice and reference reading."""
    return identity([programs.digest(profile.parent / release / entry)
                     for release in programs.RELEASES for entry in programs.ENTRIES])


def solve(profile, data, mode, off=None):
    env = dict(os.environ, SWBPIPE_OFF=off if off is not None else DISABLED)
    raw = subprocess.check_output([profile / "value", mode], input=data, env=env)
    return raw, json.loads(raw)[1]


def exact_publication(reply):
    """Compare result identities, published bits and outcomes without the diagnostic text."""
    if "Err" in reply:
        return reply
    envelope = reply["Ok"]
    quality = envelope["numerical_quality"]
    cases = [(c["basis_ref"], c["structural_status"], c["solve_quality"]) for c in quality["cases"]]
    findings = [(d["code"], d["severity"], d.get("affected_refs", [])) for d in envelope["diagnostics"]
                if d["severity"] in ("warning", "blocking")]
    rows = [(r["id"], r["kind"], r["entity_ref"], r.get("basis_ref"), r["unit"], float(r["value"]).hex())
            for r in envelope["results"]]
    return (envelope["status"]["mechanics"], quality["status"], cases, findings, support_states.states(envelope), rows)


def verify_disabled(reply, trial, label):
    """Reject a surviving certified contribution in the actual value reply."""
    envelope = support_states.solved(reply)
    if not envelope:
        return
    evidence = envelope.get("contract_evidence") or {}
    if "a" in trial:
        require("combination_certificate" not in evidence, label + " retained combination certificate")
    if "b" in trial:
        require(not envelope.get("source_block_recovery") and
                not envelope["producer"]["semantic_contract_id"].endswith("/pressure-source-1"),
                label + " retained source recovery")
    if "p" in trial:
        require(not any(r["kind"] in ("pipe_elastic_normal_stress_maximum_v2",
                                      "curved_bend_directional_intensified_bending_maximum_v1")
                        for r in envelope["results"]), label + " retained a certified maximum")
        require(not any(v for k, v in envelope["summary"].items() if k.startswith("max_open_formula_stress")),
                label + " retained a maximum headline")
        for case in evidence.get("exact_cases", []) + evidence.get("preview_cases", []):
            require(not case.get("pipe_stress_extrema") and not any("station_fraction" in r
                    for r in case.get("intensified_measures", [])), label + " retained a governing station")
    if "c" in trial or "d" in trial:
        for held in evidence.get("held_status_derivation", []):
            require(held["standing"]["kind"] != "established" and held["source"]["standing"] != "confirmed",
                    label + " retained held confirmation")


def publications(envelope):
    """A replay ID can recur in several cases or more than once in one basis."""
    rows, seen = {}, Counter()
    for row in envelope["results"] if envelope else ():
        basis = row.get("basis_ref") or {}
        key = row["id"], basis.get("ref_type", ""), basis.get("ref_id", "")
        seen[key] += 1
        rows[(*key, seen[key])] = row
    return rows


def rejection(reply):
    return reply.get("Err") or [d for d in reply["Ok"]["diagnostics"] if d["severity"] == "blocking"]


def difference(on, off, label):
    """Retain each missing publication even when the entire solve was lost."""
    one, other = support_states.solved(on), support_states.solved(off)
    if one is None and other is None:
        before, after = rejection(on), rejection(off)
        return {} if before == after else dict(refusal=[before, after])
    old, new = publications(one), publications(other)
    counts = Counter(k[0] for k in old.keys() | new.keys())

    def name(key):
        return key[0] if counts[key[0]] == 1 else list(key)

    found = dict(lost=[name(k) for k in sorted(old.keys() - new.keys())],
                 gained=[name(k) for k in sorted(new.keys() - old.keys())])
    if one is None or other is None:
        return dict(found, outcome=[one is not None, other is not None], reason=rejection(off if other is None else on))
    repeated = []
    largest, changed = {}, Counter()
    for key in sorted(old.keys() & new.keys()):
        a, b = old[key]["value"], new[key]["value"]
        unit = old[key]["unit"]
        require(unit == new[key]["unit"], f"{label} {key} changed unit")
        if a != b or (a == 0 and float(a).hex() != float(b).hex()):
            changed[unit] += 1
            if counts[key[0]] > 1:
                repeated.append([name(key), a, b])
            if unit not in largest or abs(a - b) > largest[unit][0]:
                largest[unit] = abs(a - b), name(key), a, b
    codes = [Counter(d["code"] for d in reply["diagnostics"]) for reply in (one, other)]
    found.update(changed=changed, repeated=repeated, largest=largest, quality=[reply["numerical_quality"]["status"] for reply in (one, other)],
                 codes={c: [codes[0][c], codes[1][c]] for c in codes[0] | codes[1] if codes[0][c] != codes[1][c]},
                 states=support_states.changes(on, off, label))
    if found["quality"][0] == found["quality"][1]:
        del found["quality"]
    return {k: v for k, v in found.items() if v}


def recorded(item, request, reply, cases):
    """Only the original case defines the condition exemption, scale and required rows."""
    envelope = support_states.solved(reply)
    readings = extract(item, request, envelope) if envelope else []
    actual = {r["case"]: r for r in readings}
    require(not envelope or actual.keys() == cases.keys(), item + " case roster changed")
    failures = {}
    for key, case in cases.items():
        result = compare_recorded(case, actual.get(key))
        if not result.passed:
            failures[key] = [m if isinstance(m, str) else asdict(m) for m in result.failures]
    return failures


def measure(product, switched, items, trials, workers=1):
    build = build_identity(switched)
    baseline = build_identity(product)
    require(build != baseline, "measurement and ordinary builds must differ")

    def one(job):
        row, cases, mode, route = job
        key = row["id"]
        historical = route == "replay"
        request = row["request"] if historical else translate(row["request"])
        data, label = encode(request), f"{key} {mode} {route}"
        left, right = ((p.parent / "historical/release" if historical else p) for p in (product, switched))
        raw, on = solve(left, data, mode)
        require(solve(right, data, mode, "")[0] == raw, label + " differs with every step on")
        result = dict(id=key, mode=mode, route=route, build=build, baseline=baseline, project=request["model"]["project"]["id"],
                      packages=row["packages"], solved=support_states.solved(on) is not None, off={})
        if historical and any(c.get("subtrahend_support_state") == "minuend_final"
                              for c in request["model"]["combinations"]):
            result["held"] = {"on": (on.get("Ok", {}).get("contract_evidence") or {}).get("held_status_derivation")}
        if cases:
            require(not recorded(key, request, on, cases), label + " fails with machinery enabled")
            result.update(cases=len(cases), values=sum(len(c["values"]) for c in cases.values()))
        for trial in trials:
            _, answer = solve(right, data, mode, trial)
            verify_disabled(answer, trial, label)
            if trial == "a":
                require(exact_publication(on) == exact_publication(answer), label + " step (a) changed publication")
            if "held" in result:
                held = result["held"]
                held[trial] = (answer.get("Ok", {}).get("contract_evidence") or {}).get("held_status_derivation")
                if trial == "c" and held["on"]:
                    for previous, current in zip(held["on"], held[trial], strict=True):
                        require(previous["combination_id"] == current["combination_id"], label + " held identity")
                        if previous["standing"]["kind"] == "established":
                            require(current["standing"]["kind"] == "not_established" and
                                    "certified publication is switched off" in current["standing"]["reason"],
                                    label + " missing publication withdrawal reason")
            diff = difference(on, answer, f"{label} without {trial}")
            if cases and (failed := recorded(key, request, answer, cases)):
                diff["recorded"] = failed
            result["off"][trial] = diff
        return result

    def jobs():
        for row, cases in items:
            for mode in MODES.values():
                yield row, cases if mode == "sparse_interactive" else None, mode, "product"
                if "pressure_contract" not in row["request"]["model"]:
                    yield row, None, mode, "replay"

    with ThreadPoolExecutor(workers) as pool:
        # Why: The frozen record contains over a million values. Limit the decoded cases in memory.
        pending = deque()
        for job in jobs():
            pending.append(pool.submit(one, job))
            if len(pending) >= workers:
                yield pending.popleft().result()
        while pending:
            yield pending.popleft().result()


def population(part, parts):
    rows = {r["id"]: r for r in requests() if r.get("reason") != "typed only"}
    chosen = set(list(rows)[part::parts])
    for key, cases in replay.checked_groups(Path.cwd(), replay.bound_ids(rows.values())):
        row = rows.pop(key)
        if key in chosen:
            yield row, cases
    for key, row in rows.items():
        if key in chosen:
            yield row, None


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("product", type=Path)
    parser.add_argument("switched", type=Path)
    parser.add_argument("output", type=Path)
    parser.add_argument("--part", default="0/1", help="which part of how many, as 0/3")
    parser.add_argument("--workers", type=int, default=1, choices=(1, 2, 3))
    args = parser.parse_args()
    part, parts = map(int, args.part.split("/"))
    require(0 <= part < parts, "invalid slice")
    for profile in (args.product, args.switched):
        programs.product(Path.cwd(), profile)
    from .measurement_controls import switches
    switches(args.product, args.switched)
    with args.output.open("x") as out:
        for row in measure(args.product, args.switched, population(part, parts), TRIALS, args.workers):
            payload = json.loads(json.dumps(row, default=str, allow_nan=False))
            print(json.dumps(dict(payload, observation=identity(payload))), file=out, flush=True)


if __name__ == "__main__":
    main()
