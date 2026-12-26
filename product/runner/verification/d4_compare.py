"""Compare every product reply byte for byte between two committed revisions (DEL-03-02 VER-020).

It reads nothing that belongs to D-4, so it runs across the removal and names the revisions it built.
"""
import argparse
from collections import Counter
from concurrent.futures import ThreadPoolExecutor
from hashlib import sha256
import json
from pathlib import Path
from tempfile import TemporaryDirectory

from product.checks.changeset import commit
from product.reference.archive import encode
from product.reference.raw.sources import MODES
from product.reference.translator import translate, typed_only
from . import numerical, prepare, replay
from .expected.population import require

# Why: Fixed here, so an input or a solve lost on both sides still fails.
POPULATION = dict(value=9220, typed=9220, nonfinite=12, raw=195, solved=7632)
ENTRIES = ("value", "typed", "openpipestress-runner")


def same(found, label, entry, data, args, builds):
    """Count each entry where its two replies are compared, so a dropped comparison leaves the count short."""
    before, after = (build.call(entry, data, *args) for build in builds)
    require(before and before == after, f"{label} {entry}: changed reply")
    found[entry] += 1
    return json.loads(before)


def check(row, models, builds):
    key, request = row["id"], row["request"]
    found = Counter()
    if row.get("reason") == "typed only":
        name, bits = typed_only.marker(request)
        for mode in row["replay"]:
            same(found, f"{key} {mode}", "typed", encode(request), (MODES[mode], bits, name), builds)
        return Counter(nonfinite=found["typed"])
    data = encode(models[key] if row["packages"] else translate(request))
    for mode in MODES.values():
        _, reply = same(found, f"{key} {mode}", "value", data, (mode,), builds)
        found["solved"] += reply.get("Ok", {}).get("status", {}).get("mechanics") == "MECHANICS_SOLVED"
        same(found, f"{key} {mode}", "typed", data, (mode,), builds)
    return found


def compare(builds, jobs=3):
    base, head = builds
    require(not any((base.profile / e).samefile(head.profile / e) for e in ENTRIES), "one build compared with itself")
    rows = list(replay.population(base.root))
    replay.same(rows, list(replay.population(head.root)), "request population")
    models = replay.models(base.root, rows, base)
    replay.same(models, replay.models(head.root, rows, head), "generated reference models")
    counts = Counter(raw=replay.raw_refusals(builds))
    with ThreadPoolExecutor(max_workers=jobs) as pool:
        for found in pool.map(lambda row: check(row, models, builds), rows):
            counts.update(found)
    require(counts == POPULATION, f"incomplete comparison {dict(counts)}")
    return dict(counts)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--base", required=True)
    parser.add_argument("--head", required=True)
    args = parser.parse_args()
    revisions = [commit(prepare.ROOT, r) for r in (args.base, args.head)]
    require(revisions[0] != revisions[1], "need two revisions")
    with TemporaryDirectory(prefix="d4-compare-") as tmp, ThreadPoolExecutor(max_workers=1) as compiler:
        # Why: Each side is exported from its commit and built here, so neither can come from the wrong sources.
        tools = numerical.compile_pair(compiler, prepare.ROOT, Path(tmp).resolve(), *revisions)
        builds = tuple(replay.Build(t.root, t.bin, False) for t in tools)
        programs = {e: [sha256((b.profile / e).read_bytes()).hexdigest() for b in builds] for e in ENTRIES}
        print(json.dumps(dict(base=revisions[0], head=revisions[1], programs=programs, **compare(builds)), sort_keys=True))


if __name__ == "__main__":
    main()
