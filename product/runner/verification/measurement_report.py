"""Reconcile the enabled and disabled populations before reporting changes or later availability."""
import argparse
import json
from pathlib import Path

from . import measurement, measurement_controls, preservation
from .expected.population import require
from .numerical import CENSUS


def changes(before, after):
    result = []
    for key, old in before.items():
        new = after[key]
        for support in sorted(old["states"].keys() | new["states"].keys()):
            first, last = old["states"].get(support), new["states"].get(support)
            if first != last:
                result.append(dict(address=key, support=support, before=first, after=last))
    return result


def quantities(report):
    missing = {(r["reference"], r["request"], r["case"], value["id"])
               for r in report["unpublished"] for value in r["expected"]}
    for r in report["omitted_fields"]:
        missing.add((r["reference"], r["request"], r["case"], r["reason"].removesuffix(" missing")))
    return missing


def pair(enabled, disabled):
    require(enabled["off"] == "" and disabled["off"] == measurement.STEPS, "wrong measurement sides")
    before, base_misses, _ = preservation.observation(enabled, CENSUS)
    require(not disabled["coverage_gaps"] and disabled["observed_requests"] == 3147,
            "incomplete disabled population")
    after = preservation.index(disabled["cases"], preservation.group)
    require(before.keys() == after.keys(), "unaccounted comparison groups")
    for key, row in before.items():
        require(row["obligation"] == after[key]["obligation"] and row["alternatives"] == after[key]["alternatives"],
                f"changed obligations for {key}")
    missed = preservation.index(disabled["misses"], preservation.miss)
    states = changes(before, after)
    for section, fields in (("original", ("entry", "request", "case")),
                            ("engineering", ("entry", "request", "case", "mode", "reference"))):
        collection = "cases" if section == "original" else "records"
        one, two = (preservation.index(s[section][collection], lambda r: tuple(r[k] for k in fields))
                    for s in (enabled, disabled))
        require(one.keys() == two.keys(), f"{section} population differs")
        states.extend(changes(one, two))
    return dict(states=states, issues=disabled["issues"], missing=sorted(quantities(disabled)),
                previous_missing=sorted(quantities(enabled)), new_misses=[missed[k] for k in missed if k not in base_misses],
                changed_misses=[missed[k] for k in missed if k in base_misses and
                                missed[k]["current_binary64"] != base_misses[k]["current_binary64"]],
                largest_use=disabled["largest_use"], referrals=disabled["above_tenth"])


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("enabled", type=Path)
    parser.add_argument("disabled", type=Path)
    parser.add_argument("requests", nargs="+", type=Path)
    args = parser.parse_args()
    counts = measurement_controls.census(args.requests)
    result = pair(json.loads(args.enabled.read_bytes()), json.loads(args.disabled.read_bytes()))
    print(json.dumps(dict(counts, **result), allow_nan=False))


if __name__ == "__main__":
    main()
