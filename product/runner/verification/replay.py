"""Replay the complete earlier inventory on two independently built solver entries."""
import argparse
from collections import Counter, deque
from concurrent.futures import ThreadPoolExecutor
from copy import deepcopy
from dataclasses import dataclass
from functools import partial
from itertools import batched, groupby
import json
from operator import itemgetter
from pathlib import Path
import struct
import subprocess

from product.reference.archive import BOUND, attempts, encode, identity, recorded_cases
from product.reference.capture.replay import Runner
from product.reference.comparison import compare_recorded
from product.reference.raw.sources import MODES
from product.reference.records import extract
from product.reference.translator import translate, weight
from product.reference.translator.__main__ import STALE
from . import held, recovery
from .admission.cases import population
from .admission.probes import inputs, typed_refusal
from .schema_vocabulary import canonical_dimension_ids

STANDING = "result-envelope production failed structurally: CURRENT_NUMERICAL_INTEGRITY_NEEDS_RECOMPUTE"
# Why: Calls refused before a typed request exists do not appear in the request inventory.
RAW_REFUSAL_CENSUS = "ea7fc68b0694a79b395e310a216103d3dba3a8bac3c6767dad415dceda9f27ca"


@dataclass(frozen=True)
class Build:
    root: Path
    profile: Path
    original: bool

    def call(self, entry, data, *args):
        return subprocess.check_output([self.profile / entry, *args], cwd=self.root, input=data)

    def generate(self, model, request):
        return json.loads(self.call("weight", encode([model, request])))

    def command(self, verb, body, *options):
        argv = [self.profile / "openpipestress-runner", verb, "--input", "-", *options]
        if self.original:
            argv.append("--explicit-local-private-intent")
        data = body if isinstance(body, bytes) else encode(body)
        proc = subprocess.run(argv, input=data, stdout=subprocess.PIPE, cwd=self.root)
        if proc.returncode not in (0, 1, 2):
            proc.check_returncode()
        if self.original:
            # Why: Keep the complete original payload without loading its per-field export audit.
            data = proc.stdout.partition(b'\n  "decisions":')[0].rstrip()
            payload = json.loads(data.removesuffix(b",") + b"}")["payload"]
        else:
            payload = json.loads(proc.stdout)
        if not payload:
            raise ValueError(f"no response from {verb} in {self.root}")
        return proc.returncode, payload


def same(left, right, what):
    if left != right:
        raise ValueError(f"{what} changed")


def conversions(builds):
    """Compare the entire original catalogue on identical binary64 inputs in each direction."""
    samples = (-0.0, 0.0, 1.0, -1.0, 1 / 3, 15.625, 1e-20, 1e10)
    data = encode([int.from_bytes(struct.pack(">d", value), "big") for value in samples])
    tables = []
    dimensions = canonical_dimension_ids() - {"TBD"}
    for build in builds:
        table = {}
        for line in build.call("units", data).splitlines():
            name, dimension, si, pairs = json.loads(line)
            if (name in table or not name or dimension not in dimensions or not si or len(pairs) != len(samples)
                    or any(len(pair) != 2 or any(type(n) is not int or not 0 <= n < 2**64 for n in pair)
                           for pair in pairs)):
                raise ValueError(f"incomplete or duplicate unit {name}")
            table[name] = dimension, si, pairs
        if not table or not all(si in table for _, si, _ in table.values()):
            raise ValueError("missing unit catalogue or SI target")
        tables.append(table)
    original, candidate = tables
    # Why: A truncated probe can drop the same rows from both builds.
    same(len(original), 78, "earlier unit catalogue size")
    if changed := original.keys() ^ candidate.keys():
        raise ValueError(f"unit catalogue changed: {sorted(changed)}")
    for key, entry in original.items():
        same(entry, candidate[key], f"{key} unit or conversion bits")
    return Counter(units=len(original), conversions_per_direction=len(samples) * len(original))


def raw_refusals(builds):
    """Replay calls refused before typed capture in their original modes."""
    earlier, moved = builds
    calls = [row for row in attempts(moved.root / "product/reference/baseline") if row["request"] is None]
    keys = [(r["entry"], r["mode"], r["site"], r["test"], identity(r["input"])) for r in calls]
    same(identity(sorted(keys)), RAW_REFUSAL_CENSUS, "raw refusal population")
    for row, (entry, mode, site, test, key) in zip(calls, keys, strict=True):
        data = encode(row["input"])
        before = earlier.call(entry, data, MODES[mode])
        after = moved.call(entry, data, MODES[mode])
        label = f"{key} {site} {test} {mode}"
        same(before, after, f"{label} admission or solve")
        error = {"Err": row["outcome"]["error"]}
        same(json.loads(after), [error, error], f"{label} original refusal")
    return len(calls)


def models(moved, rows, build):
    """Derive the population from the captured inputs, including every shared use."""
    remaining = {(p, r["id"]) for r in rows if r.get("reason") != "typed only" for p in r["packages"]}
    result = {}
    generated = set()
    authored, _ = weight.settings()
    folder = moved / "product/reference/models/generated"
    for file in sorted(folder.rglob("*.jsonl")):
        package = file.relative_to(folder).with_suffix("").as_posix()
        for line in file.read_bytes().splitlines():
            row = json.loads(line)
            key, document = row["id"], row["input"]
            if (package, key) not in remaining:
                raise ValueError(f"unexpected or duplicate input {package} {key}")
            remaining.remove((package, key))
            request = translate(weight.materialize(document, build.generate))
            same(identity(request), key, f"{package} {key} input")
            if "self_weight" in document:
                generated.add(key)
                for plan in document["self_weight"]["requests"]:
                    same(plan["pipe_refs"], authored["pipe_refs"], f"{key} self-weight selection")
                    same(plan["gravity"], authored["gravity"], f"{key} gravity")
            if package == "fixtures/reference_system":
                cases = request["model"]["load_cases"]
                same([c["id"] for c in cases], authored["cases"], "reference system case order")
                for case in cases:
                    loads = case["primitive_loads"]
                    same(Counter(v["dimension"] for v in loads), {"force_per_length": 21, "force": 4, "moment": 4},
                         f"{key} component forces and couples")
                    same(case["analysis_state"]["load_sources"],
                         [{"source_ref": v["id"], "factor": 1.0} for v in loads], f"{key} load-state links")
            result[key] = request
    if remaining:
        raise ValueError(f"missing generated inputs {sorted(remaining)}")
    same(generated, {r["id"] for r in rows if r["request"]["model"]["project"]["id"] == "project:RS"},
         "reference system generation population")
    return result


def suites(builds, metadata):
    for name in ("mechanics", "stress", "nonlinear"):
        verb = "run-regression" if name == "nonlinear" else "run-benchmark"
        op = verb.replace("-", "_")
        request = dict(metadata, operation=op, operation_ref={"ref_type": "api_operation", "ref_id": op})
        body = {"request": request, verb[4:]: {"suite": name}}
        reports = []
        for build in builds:
            code, response = build.command(verb, body)
            suite = response["suite_run"]
            if not suite["whole_suite_default_applied"] or not suite["requested_case_count"]:
                raise ValueError(f"incomplete default suite {name}")
            reports.append((code, encode(suite)))
        same(*reports, name)
        print(name, suite["requested_case_count"], "requested,", suite["blocked"], "blocked", flush=True)


def check_case(record, observed):
    result = compare_recorded(record, observed)
    if not result.passed:
        raise ValueError(f'{record["case"]} failed the recorded comparison: {result.failures[:3]}')


def negative_controls(record):
    """Require the serialized value and the independent case check to detect a perturbation."""
    changed = deepcopy(record)
    value = next(row for row in changed["values"] if row["required"])
    value["value"] = 2.0 * max(1.0, max(abs(r["value"]) for r in changed["values"]))
    for check in (lambda: same(encode(record), encode(changed), "trial bytes"),
                  lambda: check_case(record, changed)):
        try:
            check()
        except ValueError:
            continue
        raise ValueError("perturbed result went undetected")


def case_groups(root):
    """The archive stores the cases of one request together."""
    records = recorded_cases(data=root / "product/reference/baseline")
    for key, group in groupby(records, itemgetter("request")):
        cases = {}
        for record in group:
            if record["case"] in cases or record.get("combination"):
                raise ValueError(f'duplicate or non-case record {record["case"]}')
            cases[record["case"]] = record
        yield key, cases


def bound_ids(rows):
    return {r["id"] for r in rows if r.get("group") in BOUND}


def checked_groups(root, keys):
    remaining = set(keys)
    control = None
    for key, cases in case_groups(root):
        if key not in remaining:
            raise ValueError(f"unexpected or repeated bound request {key}")
        remaining.remove(key)
        if control is None:
            control = next((c for c in cases.values()
                            if any(v["required"] for v in c["values"]) and c["rcond"] >= 1.0), None)
        yield key, cases
    same(remaining, set(), "bound requests")
    if control is None:
        raise ValueError("no recorded value for the perturbation control")
    negative_controls(control)


def bound_records(root, rows):
    """The historical comparisons look up records in wire order."""
    return dict(checked_groups(root, bound_ids(rows)))


def check_bound(build, key, request, metadata, cases, *, solved=None, stored=None):
    body = {"request": metadata, "solve": {"preview_model": request}}
    if stored is not None:
        body = b'{"request":' + encode(metadata) + b',"solve":{"preview_model":' + stored + b'}}'
    envelope = build.command("solve", body)[1]["mechanics_envelope"]
    if solved is not None:
        same(encode(envelope), encode(solved), "runner and value entry")
    actual = extract(key, request, envelope)
    same(Counter(c["case"] for c in actual), Counter(cases.keys()), f"{key} recorded cases")
    for case in actual:
        check_case(cases[case["case"]], case)
    return Counter(cases=len(actual), values=sum(len(r["values"]) for r in actual))


def bound_models(build):
    rows = list(population(build.root))
    translated = models(build.root, rows, build)
    return {key: translated[key] for key in bound_ids(rows)}


def recorded(build, metadata, jobs):
    """Exercise the current public runner for all recorded cases, without an earlier executable."""
    if type(jobs) is not int or jobs < 1:
        raise ValueError("recorded replay needs a positive integer worker limit")
    requests = bound_models(build)
    # Why: Verify the whole census before solving without retaining a million decoded readings per observer.
    index = {key: tuple(map(identity, cases.values())) for key, cases in checked_groups(build.root, requests)}
    counts = Counter(requests=len(index))
    pending = deque()
    with ThreadPoolExecutor(jobs) as pool:
        for (expected, digests), (key, cases) in zip(index.items(), case_groups(build.root), strict=True):
            same(key, expected, "recorded request order")
            same(tuple(map(identity, cases.values())), digests, f"recorded cases for {key}")
            pending.append(pool.submit(check_bound, build, key, requests.pop(key), metadata, cases))
            while pending and (len(pending) == jobs or pending[0].done()):
                counts.update(pending.popleft().result())
        while pending:
            counts.update(pending.popleft().result())
    same(dict(counts), {"requests": 1839, "cases": 2155, "values": 1194056}, "bound population")
    return counts


def solve(row, request, builds, metadata, cases, *, stored=None):
    old, new = builds
    key, original = row["id"], row["request"]
    plain = encode(original)
    data = encode(request)
    same(data, plain, "translated request")
    earlier = old.call("value", plain)
    current = new.call("value", data)
    same(earlier, current, "ordered admission or solve bytes")
    if stored is not None:
        same(current, new.call("value", stored), "admission or solve after canonical encoding")
    _, solved = json.loads(current)
    counts = Counter(json_requests=1)
    if key == STALE:
        if "SELF_WEIGHT_INPUTS_STALE" not in {d["code"] for d in solved["Ok"]["diagnostics"]}:
            raise ValueError("stale generation no longer refused")
        counts["stale"] += 1
    if row.get("reason") == "runner refusal":
        left, right = [b.call("typed", data, "sparse_interactive") for b in builds]
        same(left, right, "typed solve")
        same(json.loads(right)["status"]["mechanics"], row["typed"], "typed status")
        counts["typed_alternatives"] += 1
    body = {"request": metadata, "solve": {"preview_model": request}}
    if row.get("reason") == "dense only":
        left, right = [b.command("solve", body, "--solver-mode", "dense_scrutiny")[1]["mechanics_envelope"]
                       for b in builds]
        same(encode(left), encode(right), "dense alternative")
        same(right["status"]["mechanics"], row["dense"], "dense status")
        counts["dense_alternatives"] += 1
    if row.get("group") in BOUND:
        counts.update(check_bound(new, key, request, metadata, cases, solved=solved["Ok"], stored=stored))
    return counts


def document(key, old, new):
    before, after = json.loads(old), json.loads(new)
    for request, status, reason, source, digest in (before, after):
        same(request, key, "document identity")
        if bool(digest) == bool(reason) or (digest and (not source or status != "MECHANICS_SOLVED")):
            raise ValueError(f"{key} needs a document bound to a solved source or an explicit refusal")
    if before[2] != STANDING:
        same(old, new, f"{key} document or refusal")
    else:
        if before[1] != "MECHANICS_SOLVED" or not before[3] or before[4] or not after[4]:
            raise ValueError(f"missing solved source or document for {key}")
        same(after[:4], [key, before[1], None, before[3]], f"{key} source identity")
        return {"request": key, "source": before[3], "document": after[4]}
    return None


def documents(batch, builds, metadata, mode):
    """Compare ordinary publications and each request withheld solely by the earlier gate."""
    data = b"".join(encode([key, metadata, request]) + b"\n" for key, request in batch)
    left, right = [b.call("documents", data, mode).splitlines() for b in builds]
    counts = Counter()
    for (key, _), previous, current in zip(batch, left, right, strict=True):
        prior_mode, _, old = previous.partition(b" ")
        actual_mode, _, new = current.partition(b" ")
        same((prior_mode, actual_mode), (mode.encode(), mode.encode()), f"{key} document mode")
        restored = document(key, old, new)
        if restored:
            print(json.dumps(dict(restored, mode=mode)))
            counts["restored"] += 1
        counts["documents" if json.loads(new)[4] else "refusals"] += 1
    return counts


def publications(wire, builds, metadata, pool):
    counts = Counter()
    for mode, prefix in (("sparse_interactive", ""), ("dense_scrutiny", "dense_")):
        requests = ((row["id"], model) for row, model in wire)
        run = partial(documents, builds=builds, metadata=metadata, mode=mode)
        totals = Counter()
        for result in pool.map(run, batched(requests, 32)):
            totals.update(result)
        if not totals["restored"] or totals["documents"] + totals["refusals"] != len(wire):
            raise ValueError(f"incomplete document comparison in {mode}")
        counts.update({prefix + key: count for key, count in totals.items()})
    return counts


def requests(rows, builds, translated):
    """The nonfinite controls use original bits at the typed entry and cannot enter JSON."""
    typed = 0
    wire = []
    for row in rows:
        if row.get("reason") == "typed only":
            for mode in row["replay"]:
                typed_refusal(row, mode, [(b.root, b.profile / "typed") for b in builds])
                typed += 1
        else:
            model = translated[row["id"]] if row["packages"] else translate(row["request"])
            wire.append((row, model))
    return typed, wire


def compare(old, new, jobs):
    inputs(old.root, new.root)
    for name in ("openpipestress-runner", "value", "typed", "weight", "documents", "units"):
        if (old.profile / name).samefile(new.profile / name):
            raise ValueError(f"shared runner or probe: {name}")
    metadata = Runner(old.root).metadata
    rows = list(population(new.root))
    translated = models(new.root, rows, new)
    records = bound_records(new.root, rows)
    builds = old, new
    suites(builds, metadata)
    held.verify(rows, builds)
    counts = conversions(builds)
    counts["raw_refusals"] = raw_refusals(builds)
    for trial in recovery.compare(builds):
        print("Source-recovery comparison", json.dumps(trial, sort_keys=True))
        counts["recovery_pairs"] += 1
        counts["typed_misses_before_removal"] += len(trial["typed"]["misses"])
    counts["typed_controls"], wire = requests(rows, builds, translated)

    def replay(pair):
        row, request = pair
        try:
            key = row["id"]
            return solve(row, request, builds, metadata, records.get(key, {}))
        except Exception as error:
            raise ValueError(f'{row["id"]}: {error}') from error

    with ThreadPoolExecutor(max_workers=jobs) as pool:
        for result in pool.map(replay, wire):
            counts.update(result)
        if counts["json_requests"] != len(wire) or not counts["stale"]:
            raise ValueError("missing wire request or stale-generation control")
        print("solve", dict(counts), flush=True)
        counts.update(publications(wire, builds, metadata, pool))
    return counts


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    for arg in ("earlier", "moved", "earlier-bin", "moved-bin"):
        parser.add_argument("--" + arg, type=Path, required=True)
    parser.add_argument("--jobs", type=int, default=3)
    options = parser.parse_args()
    print(json.dumps(compare(Build(options.earlier.resolve(), options.earlier_bin.resolve(), True),
                             Build(options.moved.resolve(), options.moved_bin.resolve(), False),
                             options.jobs), sort_keys=True))
