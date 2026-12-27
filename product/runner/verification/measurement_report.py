"""Reconcile the enabled and disabled populations before reporting changes or later availability."""
import argparse
import json
from pathlib import Path

from . import measurement, measurement_controls, measurement_inventory, preservation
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
    require(enabled["off"] == "" and disabled["off"] == measurement.DISABLED, "wrong measurement sides")
    require(enabled.get("build") and enabled["build"] == disabled.get("build"), "mixed reference builds")
    before, base_misses, _ = preservation.observation(enabled, CENSUS)
    require(not disabled["coverage_gaps"] and disabled["observed_requests"] == 3147,
            "incomplete disabled population")
    after = preservation.index(disabled["cases"], preservation.group)
    require(before.keys() == after.keys(), "unaccounted comparison groups")
    for key, row in before.items():
        require(row["obligation"] == after[key]["obligation"] and row["alternatives"] == after[key]["alternatives"],
                f"changed obligations for {key}")
    measurement_inventory.losses(enabled, before, before, CENSUS)
    missed = measurement_inventory.losses(disabled, before, after, CENSUS)
    measurement_inventory.check(enabled, disabled)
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
                enabled=measurement_inventory.account(enabled), disabled=measurement_inventory.account(disabled))


def challenge(enabled, disabled):
    """Remove a replay answer, a withheld peak and a missing operand from actual reports."""
    before, after = (preservation.index(data["cases"], preservation.group) for data in (enabled, disabled))
    for name in measurement_inventory.LISTS:
        rows = disabled[name]
        if not rows:
            continue
        variants = [rows[:-1]]
        if len(rows) > 1:
            variants.append([*rows[:-1], rows[0]])
        for shortened in variants:
            try:
                measurement_inventory.losses(dict(disabled, **{name: shortened}), before, after, CENSUS)
            except ValueError:
                continue
            raise ValueError(f"missing or duplicated {name} accepted")
    for source, name, match in (
        (disabled["details"]["loads"]["positions"], "station", "incomplete wind station inventory"),
        (disabled["original"]["cases"], "contact", "missing original contact"),
        (next(r["missing"] for r in disabled["engineering"]["records"] if r["missing"]),
         "peak", "unaccounted engineering maximum"),
        (enabled["details"]["supplemental"]["witnesses"]["unavailable"], "operand", "missing operand deferral"),
        (enabled["wind_trace"], "wind", "W8 modes"),
    ):
        removed = source.pop()
        try:
            measurement_inventory.check(enabled, disabled)
        except ValueError as error:
            require(match in str(error), f"wrong rejection for {name}: {error}")
        else:
            raise ValueError(f"missing {name} accepted")
        finally:
            source.append(removed)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("enabled", type=Path)
    parser.add_argument("disabled", type=Path)
    parser.add_argument("requests", nargs="+", type=Path)
    args = parser.parse_args()
    counts = measurement_controls.census(args.requests)
    enabled, disabled = (json.loads(p.read_bytes(), object_pairs_hook=measurement_controls.unique_fields) for p in (args.enabled, args.disabled))
    require(counts["build"] == disabled.get("build"), "mixed scan and reference builds")
    result = pair(enabled, disabled)
    measurement_inventory.recorded_uses(disabled, counts["recorded_failures"])
    challenge(enabled, disabled)
    print(json.dumps(dict(counts, **result), allow_nan=False))


if __name__ == "__main__":
    main()
