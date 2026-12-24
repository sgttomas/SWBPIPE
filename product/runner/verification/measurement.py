"""Measure what each certifying step supplies: solve every carried request with the step on and off.

Needs two builds: the product's, and one from `prepare.compile_measure`, whose steps `SWBPIPE_OFF`
turns off. Removes nothing and judges nothing.
"""
import argparse
from collections import Counter
from concurrent.futures import ThreadPoolExecutor
import json
import os
from pathlib import Path
import subprocess

from product.reference.archive import encode, inventory
from product.reference.raw.sources import MODES
from product.reference.translator import translate
from . import support_states
from .expected.population import require

STEPS = "abcd"


def solve(profile, data, mode, off=None):
    env = dict(os.environ) if off is None else dict(os.environ, SWBPIPE_OFF=off)
    raw = subprocess.check_output([profile / "value", mode], input=data, env=env)
    return raw, json.loads(raw)[1]


def difference(on, off, label):
    """What one reply loses or changes: the outcome, the standing, values and support states."""
    one, other = support_states.solved(on), support_states.solved(off)
    if one is None or other is None:
        return dict(outcome=[one is not None, other is not None]) if (one is None) != (other is None) else {}
    old, new = ({r["id"]: r for r in reply["results"]} for reply in (one, other))
    largest = {}
    for key in old.keys() & new.keys():
        a, b = old[key]["value"], new[key]["value"]
        if a != b and abs(a - b) > largest.get(old[key]["unit"], (0,))[0]:
            largest[old[key]["unit"]] = abs(a - b), key, a, b
    codes = [Counter(d["code"] for d in reply["diagnostics"]) for reply in (one, other)]
    found = dict(changed=sum(old[k]["value"] != new[k]["value"] for k in old.keys() & new.keys()),
                 lost=len(old.keys() - new.keys()), gained=len(new.keys() - old.keys()), largest=largest,
                 quality=[reply["numerical_quality"]["status"] for reply in (one, other)],
                 codes={c: [codes[0][c], codes[1][c]] for c in codes[0] | codes[1] if codes[0][c] != codes[1][c]},
                 states=support_states.changes(on, off, label))
    if found["quality"][0] == found["quality"][1]:
        del found["quality"]
    return {k: v for k, v in found.items() if v}


def measure(product, switched, rows, trials, workers=1):
    """Each request in both modes: identical with every step on, then with each trial's steps off."""
    def one(job):
        row, mode = job
        data, label = encode(translate(row["request"])), f"{row['id']} {mode}"
        raw, on = solve(product, data, mode)
        require(solve(switched, data, mode, "")[0] == raw, label + " differs with every step on")
        return dict(id=row["id"], mode=mode, packages=row.get("packages"), solved=support_states.solved(on) is not None,
                    off={trial: difference(on, solve(switched, data, mode, trial)[1], f"{label} without {trial}") for trial in trials})
    with ThreadPoolExecutor(workers) as pool:
        return list(pool.map(one, ((row, mode) for row in rows for mode in MODES.values())))


def summary(report, trials):
    for trial in trials:
        found = [r["off"][trial] for r in report if r["off"][trial]]
        yield trial, dict(replies=len(report), different=len(found), values=sum("changed" in f for f in found),
                          rows_lost=sum("lost" in f for f in found), outcomes=sum("outcome" in f for f in found),
                          states=sum(len(f.get("states", ())) for f in found), quality=sum("quality" in f for f in found))


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("product", type=Path, help="release folder of the product build")
    parser.add_argument("switched", type=Path, help="release folder of the build with switches")
    parser.add_argument("output", type=Path)
    parser.add_argument("--part", default="0/1", help="which part of how many, as 0/3")
    parser.add_argument("--workers", type=int, default=1)
    args = parser.parse_args()
    part, parts = map(int, args.part.split("/"))
    selected = [r for r in inventory() if r.get("reason") != "typed only"][part::parts]
    trials = [*STEPS, STEPS]
    result = measure(args.product, args.switched, selected, trials, args.workers)
    args.output.write_text(json.dumps(result))
    for name, counts in summary(result, trials):
        print(name, json.dumps(counts))
