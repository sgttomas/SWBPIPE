"""DEL-02-02 VER-014. Run from the repository root with python3 -m product.reference.frozen.verify."""

from collections import Counter
import csv
import json
from pathlib import Path

from product.reference.archive import DATA, encode, lines
from product.reference.raw.sources import CE_TEST, MODES

from . import BASE, CE, PACKAGES, PINS, SNUBBER, inventory


def check_inventory(index, packages=None, data=DATA):
    """Read the complete populations from their own sources, independently of the index."""
    packages = PACKAGES if packages is None else packages
    census, = lines(data / "sources.jsonl.gz")
    cases = census["t3_r1"]["cases"]
    if set(index["j7"]) != set(cases):
        raise ValueError("lost or invented J7 refusal")
    # Traverse the independent call log to check mode and entry linkage even
    # when two cases have identical values or identical gate messages.
    expected_modes = {(case, mode) for case in cases for mode in MODES}
    effort_inputs = {"typed": {}, "value": {}}
    for call in lines(data / "calls.jsonl.gz"):
        if call["test"] == CE_TEST:
            effort_inputs[call["entry"]][call["mode"]] = call["input"]
        elif call["request"] is None and call.get("source", {}).get("package") == "t3_r1":
            name, mode = call["source"]["id"], call["mode"]
            item = index["j7"][name]
            if ((name, mode) not in expected_modes or item["input"] != call["input"]
                    or item["original_value_refusals"].get(mode) != call["outcome"]["error"]):
                raise ValueError(f"{name} mismatched {mode} refusal")
            expected_modes.remove((name, mode))
    if expected_modes:
        raise ValueError(f"missing J7 modes {sorted(expected_modes)}")
    checked = 0
    for name, case in cases.items():
        item = index["j7"][name]
        if set(item["original_value_refusals"]) != set(MODES):
            raise ValueError(f"{name} missing original refusal mode")
        rows = item["rows"]
        if len(rows) != len(case["expected"]):
            raise ValueError(f"{name} missing or extra quantity")
        for row in case["expected"]:
            key = row[0]
            entry = rows.get(key)
            if entry is None or encode(entry["source_row"]) != encode(row):
                raise ValueError(f"{name} missing or changed {key}")
            checked += 1

    ce = index.get(CE, {})
    original = census[CE]
    if ce.get("original_inputs") != effort_inputs:
        raise ValueError("missing or mispaired constant-effort case 10 combination 8")
    for key in ("model", "case", "label", "inputs", "combination"):
        if encode(ce.get(key)) != encode(original[key]):
            raise ValueError("missing or changed constant-effort case 10 combination 8")
    if ce.get("stated") != {k: v for k, v in original["stated"].items() if k != "gate"}:
        raise ValueError("changed large-factor combination or retained obsolete gate")
    checked += 1

    source = json.loads((packages / SNUBBER / "references.json").read_bytes())
    uses = index[SNUBBER]
    if encode(index["snubber_model"]) != encode(source["model"]):
        raise ValueError("changed snubber model")
    if set(uses) != {"SL-1", "SN-BEAR", "SN-LIFT"}:
        raise ValueError("wrong snubber case population")
    for case in source["cases"]:
        target = uses[case["id"]]
        if encode(target["loads"]) != encode(case["loads"]) or target["model"] != case["model"]:
            raise ValueError(f"{case['id']} changed load or support model")
        variants = target["variants"]
        if set(variants) != {"V1", "V2", "V3", "V4", "V-ALL"}:
            raise ValueError(f"{case['id']} missing or unexpected snubber variant")
        for variant in case["variants"]:
            name = variant["id"]
            use = variants[name]
            ids = variant["expected disclosure"]["snubbers named"]
            devices = {key: source["snubbers"][key] for key in ids}
            if (use.get("marked") is not False or use.get("blocking") is not False
                    or encode(use.get("snubbers")) != encode(devices)
                    or encode(use.get("acted")) != encode(dict.fromkeys(ids, False))
                    or encode(use.get("expected")) != encode(case[BASE])):
                raise ValueError(f"{case['id']} {name} must retain the unmarked answer and disclose inaction")
            checked += 1
    return checked


def classification():
    required = {"t3_r1": ("REQ-030", "REQ-031", "REQ-034"), CE: ("REQ-020", "REQ-011"),
                SNUBBER: ("REQ-021",)}
    with Path("execution/_Decomposition/ReferenceClassification.csv").open() as stream:
        found = [r for r in csv.DictReader(stream)
                 if r["Location"] in {f"validation/references/{p}" for p in required}]
    if Counter(row["Location"].split("/")[-1] for row in found) != Counter(required.keys()):
        raise ValueError("missing or duplicate frozen classification")
    for row in found:
        package = row["Location"].split("/")[-1]
        if row["CON02"] != "carries" or set(row["BearsOn"].split("; ")) != set(required[package]):
            raise ValueError(f"changed classification for {package}")
    return len(found)


def main():
    total = classification()
    index = inventory()
    total += len(PINS) + check_inventory(index)
    print(json.dumps({"passed": total, "failed": 0, "skipped": 0}))


if __name__ == "__main__":
    main()
