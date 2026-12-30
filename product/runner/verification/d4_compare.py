"""Compare every product reply byte for byte between two committed revisions.

The reference capture fixes the inputs, typed controls and raw refusals.
contact_change pins the value solves measured at 27e83168cc,
ffb5f4be19 and 5e2298865e, and the separate typed solves at 5e2298865e.
Check the extra sparse solve against the overhang's independent statics.
Retire this command after D-4 removal merges.
"""
import argparse
from collections import Counter
from concurrent.futures import ThreadPoolExecutor
from hashlib import sha256
import json
from pathlib import Path
from tempfile import TemporaryDirectory

from product.checks.changeset import commit, git
from product.reference.archive import encode, identity
from product.reference.raw.sources import MODES
from product.reference.translator import translate, typed_only
from . import contact_bytes, contact_change, numerical, overhang, prepare, replay
from .expected.population import require
from .product_source import ProductBuild

POPULATION = dict(value=9220, typed=9220, nonfinite=12, raw=195)
ENTRIES = ("value", "typed", "openpipestress-runner")


def historical(root, base, head):
    """Both revisions must already belong to the history of the pre-repair base."""
    return not git(root, "rev-list", "-1", base, head, "--not", contact_change.BASE)


def account(calls, historical):
    """Count successes only after checking the full request and mode lists for each entry."""
    totals = {}
    for entry, count, digest in (("value", 7632, contact_change.ORIGINAL), ("typed", 7684, contact_change.TYPED)):
        pairs = [(pair, solved) for source, pair, solved in calls if source == entry]
        require(identity(sorted(pair for pair, _ in pairs)) == contact_change.INPUTS, entry + " changed calls")
        solves = {pair for pair, solved in pairs if solved}
        require((contact_change.ADDED in solves) == (not historical), entry + " wrong sparse contact outcome")
        originals = solves - {contact_change.ADDED}
        require(len(originals) == count and identity(sorted(originals)) == digest, entry + " changed original solves")
        totals["solved" if entry == "value" else "typed_solved"] = len(solves)
    return totals


def solved(reply, entry):
    if entry == "value":
        admission, result = reply
        if "Err" in result:
            error = result["Err"]
            require(isinstance(error, str) and error and admission == result == {"Err": error}, "bad refusal")
            return None
        require(admission.keys() == result.keys() == {"Ok"} and isinstance(admission["Ok"], list)
                and len(admission["Ok"]) == 2
                and all(isinstance(group, list) for group in admission["Ok"]), "bad admission")
        reply = result["Ok"]
    status = reply["status"]["mechanics"]
    require(isinstance(reply["results"], list) and isinstance(reply["diagnostics"], list), "invalid envelope")
    if status == "MODEL_INCOMPLETE":
        require(not reply["results"], "refusal published results")
        return None
    require(status == "MECHANICS_SOLVED" and reply["results"], "missing solve or refusal")
    return reply


def same(key, entry, data, args, builds):
    label = f"{key} {args[0]} {entry}"
    require(sha256(data).hexdigest() == key, label + " changed input")
    before, after = (build.call(entry, data, *args) for build in builds)
    require(before and before == after, label + ": changed reply")
    try:
        reply = json.loads(before, object_pairs_hook=contact_change.unique)
        envelope = solved(reply, entry)
        if (key, args[0]) == contact_change.ADDED and envelope is not None:
            request = json.loads(data)
            contact_bytes.inspect(request, args[0], envelope)
            statics, contact = overhang.compare(request, envelope)
            require(statics.passed and not contact, "failed overhang statics")
    except (ValueError, TypeError, AttributeError, KeyError, IndexError) as error:
        raise ValueError(f"{label}: invalid reply, {error}") from error
    return entry, (key, args[0]), envelope is not None


def check(row, models, builds, calls=None):
    key, request = row["id"], row["request"]
    found = Counter()
    if key == contact_change.TIE:
        require(not row.get("group") and not row["packages"] and row["reason"] == "no carried package",
                key + " contact trial must remain unbound")
    if row.get("reason") == "typed only":
        name, bits = typed_only.marker(request)
        for mode in row["replay"]:
            _, _, success = same(key, "typed", encode(request), (MODES[mode], bits, name), builds)
            require(not success, f"{key} {mode} lost nonfinite refusal")
            found["nonfinite"] += 1
        return found
    data = encode(models[key] if row["packages"] else translate(request))
    for mode in MODES.values():
        for entry in ("value", "typed"):
            trial = same(key, entry, data, (mode,), builds)
            if calls is not None:
                calls.append(trial)
            found[entry] += 1
            if entry == "value":
                found["solved"] += trial[2]
    return found


def compare(builds, jobs=3, *, historical=False):
    base, head = builds = tuple(ProductBuild(b) for b in builds)
    require(base.root != head.root, "one export compared with itself")
    for entry in (*ENTRIES, "weight"):
        require(not (base.profile / entry).samefile(head.profile / entry), "one build compared with itself")
    require(MODES == dict(SparseInteractive="sparse_interactive", DenseScrutiny="dense_scrutiny"),
            "changed capture modes")
    rows = list(replay.population(base.root))
    replay.same(rows, list(replay.population(head.root)), "request population")
    models = replay.models(base.root, rows, base)
    replay.same(models, replay.models(head.root, rows, head), "generated reference models")
    counts = Counter(raw=replay.raw_refusals(builds))
    calls = []

    def observe(row):
        trials = []
        return check(row, models, builds, trials), trials

    with ThreadPoolExecutor(max_workers=jobs) as pool:
        for found, trials in pool.map(observe, rows):
            counts.update(found)
            calls.extend(trials)
    totals = account(calls, historical)
    require(counts == dict(POPULATION, solved=totals["solved"]), f"incomplete comparison {dict(counts)}")
    return {**counts, **totals}


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--base", required=True)
    parser.add_argument("--head", required=True)
    args = parser.parse_args()
    revisions = [commit(prepare.ROOT, r) for r in (args.base, args.head)]
    require(revisions[0] != revisions[1], "need two revisions")
    original = historical(prepare.ROOT, *revisions)
    with TemporaryDirectory(prefix="d4-compare-") as tmp, ThreadPoolExecutor(max_workers=1) as compiler:
        # Why: Each side is exported from its commit and built here, so neither can come from the wrong sources.
        tools = numerical.compile_pair(compiler, prepare.ROOT, Path(tmp).resolve(), *revisions)
        builds = tuple(replay.Build(t.root, t.bin, False) for t in tools)
        programs = {e: [sha256((b.profile / e).read_bytes()).hexdigest() for b in builds] for e in ENTRIES}
        counts = compare(builds, historical=original)
        print(json.dumps(dict(base=revisions[0], head=revisions[1], programs=programs, **counts), sort_keys=True))


if __name__ == "__main__":
    main()
