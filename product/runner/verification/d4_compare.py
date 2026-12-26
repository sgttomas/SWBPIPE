"""VER-020 comparisons for the live base driver, using separately recorded release builds.

Use before_removal on the preserved inputs before deletion. Run trace_original only on
the live base's historical build. Run compare_products on ordinary builds on either side.
These checks supplement the independent references, admission and CON-01 comparisons.
"""

import argparse
from collections import Counter
from concurrent.futures import ThreadPoolExecutor
from contextlib import contextmanager
import gzip
import json
import os
from pathlib import Path
import subprocess
from tempfile import TemporaryDirectory

from product.reference.archive import encode
from product.reference.raw.sources import MODES
from product.reference.translator import translate, typed_only
from . import held, measurement_controls, measurement_inventory, measurement_report
from . import programs, replay, route_replay, support_states
from .expected.population import require
from .product_source import ProductBuild

# Why: The gate on the original request prevents a derived operand on this control only.
NO_DERIVATION = "3622c7eaf461afc523a4ec5e2282221e14e880a07159d2d0b97f9f3bb185422a"
# Why: Dropping an observer site must not also shorten the required trace.
HELD_STEPS = ("dispatch", "target", "held", "iteration", "derive", "standing")


def _open(path):
    return gzip.open(path) if path.suffix == ".gz" else path.open("rb")


class Scan:
    """Collect the original outcomes from the same lines that pass the full census."""

    def __init__(self, path, outcomes):
        self.path = path
        self.outcomes = outcomes

    def lines(self, stream):
        for line in stream:
            yield line
            row = json.loads(line)
            if row["route"] == "product":
                self.outcomes[row["id"], row["mode"]] = row["solved"]

    @contextmanager
    def open(self):
        with _open(self.path) as stream:
            yield self.lines(stream)


def before_removal(enabled, disabled, paired, slices):
    """Reconcile the original measurement and every request, including refusals, without solving again."""
    def read(path):
        with _open(path) as stream:
            return json.load(stream, object_pairs_hook=measurement_controls.unique_fields)

    on, off = read(enabled), read(disabled)
    outcomes = {}
    scans = [Scan(path, outcomes) for path in slices]
    counts = measurement_controls.census(scans)
    require(counts["build"] == off["build"], "different measurement builds")
    comparison = measurement_report.pair(on, off)
    measurement_inventory.recorded_uses(off, counts["recorded_failures"])
    require(encode(dict(counts, **comparison)) == encode(read(paired)), "changed pre-removal report")
    return counts["held"], outcomes


def held_inputs(rows):
    """Use original model fields, including the two calls which must yield no derivation."""
    cases = {}
    for row in rows:
        model = row["request"]["model"]
        for combo in model["combinations"]:
            if combo.get("subtrahend_support_state") != "minuend_final":
                continue
            names = {case["id"] for case in model["load_cases"]}
            require({combo["minuend_id"], combo["subtrahend_id"]} <= names, "unknown held operands")
            require("pressure_contract" not in model and row["id"] not in cases, "unexpected held input")
            cases[row["id"]] = (encode(row["request"]), combo)
    require(len(cases) == 7 and NO_DERIVATION in cases, "incomplete D-4 inputs")
    return cases


def compare_held_reply(key, mode, combo, measured, answer, observed, steps):
    """Require the observed reply, original operands, execution trace and measured standing together."""
    label = f"{key} {mode}"
    replay.same(answer, observed, label + " observed replay")
    env = support_states.solved(json.loads(answer)[1])
    require(env is not None, f"{label}: no original solve")
    records = (env.get("contract_evidence") or {}).get("held_status_derivation")
    if key == NO_DERIVATION:
        require(records is None and measured is None and steps == ["dispatch"], f"{label}: unexpected held derivation")
        return
    require(tuple(steps) == HELD_STEPS, f"{label}: incomplete held route {steps}")
    require(records and len(records) == 1, f"{label}: missing held record")
    record = records[0]
    require(record["combination_id"] == combo["id"]
            and record["subtrahend_support_state"] == "minuend_final"
            and record["source"]["load_case_id"] == combo["minuend_id"]
            and record["target"]["load_case_id"] == combo["subtrahend_id"]
            and record["source"]["solver_mode"] == mode and record["held_solve"]
            and record["standing"]["kind"], f"{label}: wrong held operands or standing")
    replay.same(records, measured, label + " measured derivation")


def trace_original(build, measured):
    """Reproduce the complete original held population, including the deliberately skipped-call trial."""
    rows = list(replay.population(build.root))
    cases = held_inputs(rows)
    found = programs.locate(build.profile / "value")
    require(found and found[1] == "historical/release/value" and found[2]["root"] == str(build.root.resolve()),
            "expected the original replay build of the base")
    for name in programs.ENTRIES:
        programs.check(build.profile / name)
        route_replay.symbols(build.profile / name, True)
    expected = {(key, mode) for key in cases for mode in MODES.values()}
    observed = {(row["request"], row["mode"]): row["trials"]["on"] for row in measured}
    require(len(measured) == len(expected) and observed.keys() == expected, "incomplete measured held pairs")
    with TemporaryDirectory() as folder:
        observer = held.instrument(build, Path(folder), isolated=True)
        for (key, mode), original in observed.items():
            data, combo = cases[key]
            answer = build.call("value", data, mode)
            run = subprocess.run([observer, mode], cwd=build.root, input=data, capture_output=True, check=True)
            compare_held_reply(key, mode, combo, original, answer, run.stdout, held.trace(run))
            if key != NO_DERIVATION:
                skipped = subprocess.run([observer, mode], cwd=build.root, input=data, capture_output=True,
                                         env=dict(os.environ, VER001_SKIP_HELD="1"), check=True)
                require(held.trace(skipped) == ["dispatch", "target"] and skipped.stdout != answer,
                        f"{key} {mode}: skipped held solve escaped detection")
    return len(expected)


def typed_calls(root, rows):
    """Cover every original typed call and both modes of the alternate refusal controls."""
    calls = route_replay.entries(root, rows)
    selected = {(key, MODES[mode]) for key, items in calls.items() for entry, mode in items if entry == "typed"}
    controls = {(row["id"], mode) for row in rows for mode in MODES.values()
                if row.get("reason") == "runner refusal" and "pressure_contract" not in row["request"]["model"]}
    require((len(selected), len(controls), len(selected | controls)) == (581, 52, 587), "typed census changed")
    return selected | controls


def identical(label, before, after):
    """No restatement of a diagnostic or conversion of units may hide a changed byte."""
    require(before and before == after, f"{label}: changed exact-route bytes")


def compare_value_reply(label, before, after, expected_solve):
    """Compare complete admission and solve replies and retain the measured outcome for this entry."""
    identical(label, before, after)
    solved = support_states.solved(json.loads(before)[1])
    require((solved is not None) == expected_solve, label + " changed since measurement")
    if solved is not None:
        route_replay.exact(solved, label)
    return solved is not None


def compare_products(base, head, outcomes, *, jobs=2):
    """Check the whole product population across D-4, independently of replay and of solve success."""
    require(1 <= jobs <= 3 and not base.root.samefile(head.root), "need two source trees and 1–3 workers")
    left, right = ProductBuild(base), ProductBuild(head)
    for name in programs.ENTRIES:
        require(not (base.profile / name).samefile(head.profile / name), "reused " + name)
        for build in (base, head):
            programs.check(build.profile / name)
            route_replay.symbols(build.profile / name, False)
    rows = list(replay.population(base.root))
    replay.same(rows, list(replay.population(head.root)), "D-4 input population")
    expected = {(row["id"], mode) for row in rows if row.get("reason") != "typed only" for mode in MODES.values()}
    require(outcomes.keys() == expected, "missing or unexpected measured product trial")
    typed = typed_calls(base.root, rows)
    old = replay.models(base.root, rows, left)
    replay.same(old, replay.models(head.root, rows, right), "translated inputs")
    for build in (left, right):
        route_replay.paired(build, old[route_replay.CANTILEVER])
    counts = Counter(raw=replay.raw_refusals((left, right)))

    def check(row):
        key, request = row["id"], row["request"]
        found = Counter()
        if row.get("reason") == "typed only":
            tag, bits = typed_only.marker(request)
            for source_mode in row["replay"]:
                args = ("typed", encode(request), MODES[source_mode], bits, tag)
                before = left.call(*args)
                identical(f"{key} {source_mode} typed refusal", before, right.call(*args))
                env = json.loads(before)
                require(not env["results"] and env["status"]["mechanics"] == "MODEL_INCOMPLETE"
                        and any(d["severity"] == "blocking" for d in env["diagnostics"]), key + " published")
                found["nonfinite"] += 1
            return found
        data = encode(old[key] if row["packages"] else translate(request))
        for mode in MODES.values():
            label = f"{key} {mode}"
            before = left.call("value", data, mode)
            after = right.call("value", data, mode)
            found["solved"] += compare_value_reply(label, before, after, outcomes[key, mode])
            found["value"] += 1
            if (key, mode) in typed:
                identical(label + " typed", left.call("typed", data, mode), right.call("typed", data, mode))
                found["typed"] += 1
        return found

    with ThreadPoolExecutor(max_workers=jobs) as pool:
        for count in pool.map(check, rows):
            counts.update(count)
    require(counts == dict(value=9220, typed=587, nonfinite=12, raw=195, solved=7632),
            f"incomplete product comparison {counts}")
    return dict(counts)


def recorded_build(target, release):
    """Locate the compiled caller and the source tree registered with that caller."""
    profile = target.resolve() / release
    found = programs.locate(profile / "value")
    require(found and found[0] == target.resolve() and found[1] == release + "/value",
            f"unrecorded {release} build at {target}")
    return replay.Build(Path(found[2]["root"]), profile, False)


def main(argv=None):
    """Run either check on existing builds. The live base owns the only historical entry."""
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("check", choices=("held", "products"))
    parser.add_argument("--base-target", type=Path, required=True)
    parser.add_argument("--head-target", type=Path)
    parser.add_argument("--jobs", type=int, choices=(1, 2, 3), default=2)
    for name in ("enabled", "disabled", "paired"):
        parser.add_argument("--" + name, type=Path, required=True)
    parser.add_argument("slices", type=Path, nargs="+")
    args = parser.parse_args(argv)
    if (args.check == "products") != bool(args.head_target):
        parser.error("provide --head-target only for products")
    release = "historical/release" if args.check == "held" else "release"
    base = recorded_build(args.base_target, release)
    originals, outcomes = before_removal(args.enabled, args.disabled, args.paired, args.slices)
    programs.enforce()
    if args.check == "held":
        print(json.dumps(dict(held_pairs=trace_original(base, originals))))
    else:
        head = recorded_build(args.head_target, "release")
        print(json.dumps(compare_products(base, head, outcomes, jobs=args.jobs), sort_keys=True))


if __name__ == "__main__":
    main()
