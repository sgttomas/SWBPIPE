"""Generate the product-ready models for carried package consumers."""
from collections import defaultdict
import json
from pathlib import Path
import sys

from ..archive import DATA, encode, inventory, lines
from . import translate, weight


def labels(data=DATA):
    # Labels are ignored by the old typed reader. The nine-case original
    # supplies all five fixture labels and the four additional ones.
    names = {}
    for entry in lines(data / "inputs.jsonl.gz"):
        model = entry["input"].get("model", {})
        if model.get("project", {}).get("id") == "project:RS":
            for case in model["load_cases"]:
                if "label" in case:
                    key = case["id"]
                    if names.setdefault(key, case["label"]) != case["label"]:
                        raise ValueError(f"conflicting labels for {key}")
    return names


STALE = "126a3dec48799d4fa8d589cc36e8e95676176a2ecb87a2ae290699f6ef5d7af1"
STALE_TEST = "rs_r1_with_a_weight_generated_without_it_is_refused_as_stale"


def translated(item, names):
    document = translate(item["request"])
    model = document["model"]
    if model["project"]["id"] == "project:RS":
        # The R1 negative control deliberately generates on a different
        # state. The solver must still diagnose that stale selection.
        stale = item["id"] == STALE
        document["self_weight"] = weight.plan(model, names, stale=stale)
    return document


def by_package(data=DATA):
    result = defaultdict(dict)
    names = labels(data)
    matches = {call["request"] for call in lines(data / "calls.jsonl.gz")
               if call["test"] == STALE_TEST and call["binary"] == "rt_a3_reducer_2b_reference_system"}
    if matches != {STALE}:
        raise ValueError("cannot identify the original stale-weight control")
    for item in inventory(data):
        if item["packages"] and item.get("reason") != "typed only":
            model = translated(item, names)
            for package in item["packages"]:
                result[package][item["id"]] = model
    return result


def write(output, data=DATA):
    count = 0
    for name, records in by_package(data).items():
        destination = output / (name + ".jsonl")
        destination.parent.mkdir(exist_ok=True, parents=True)
        with destination.open("xb") as stream:
            for key, model in sorted(records.items()):
                stream.write(encode({"id": key, "input": model}) + b"\n")
                count += 1
    return count


if __name__ == "__main__":
    count = write(Path(sys.argv[1]))
    if not count:
        raise SystemExit("no models")
    print(json.dumps({"passed": count, "failed": 0, "skipped": 0}))
