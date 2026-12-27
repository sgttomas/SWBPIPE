"""Reconcile nested comparisons by entry and input, keeping both sides' independent readings."""
from collections import Counter
from fractions import Fraction
import struct

from product.reference.archive import identity
from .expected import annular, supplemental
from .expected.population import require
from .preservation import index


def by(rows, *fields):
    return index(rows, lambda row: tuple(row[key] for key in fields))


def engineering(data, off):
    records = data["records"]
    stops = data["stops"]
    require(set(stops) == set(annular.MODES), "engineering modes")
    for mode in annular.MODES:
        rows = [row for row in records if row["mode"] == mode]
        require(len(rows) == 122 and len(stops[mode]) == 52, mode + " incomplete engineering population")
        count = 0
        for row in rows:
            missing = set()
            if "c" in off and row["reference"] == "engineering/stress" and row["entry"] in ("value", "typed"):
                missing = {section + "/" + kind + suffix for section in ("nominal", "reduced")
                           for kind in ("pipe_stress_extrema", "intensified_measures") for suffix in ("", "/place")}
            require(len(row["missing"]) == len(missing) and set(row["missing"]) == missing,
                    "unaccounted engineering maximum")
            count += row["measurements"] + len(missing)
            require(row["largest"] and row["measurements"] > 0, "missing engineering reading")
            worst = row["largest"]
            if Fraction(worst["error"]) * 10 > Fraction(worst["limit"]):
                require(worst["result"] in {m["result"] for m in row["above_tenth"]}, "lost engineering referral")
        require(count == 1633, mode + " engineering quantity count")
    return by(records, "entry", "request", "case", "mode", "reference")


def wind(trace, witnesses):
    observations = supplemental.wind_results(witnesses["wind"])
    readings = by(trace, "mode")
    require(set(readings) == {(mode,) for mode in annular.MODES}, "W8 modes")
    for (mode,), row in readings.items():
        left, right = row["pair"]
        require((left["side"], right["side"]) == ("O", "S") and
                Fraction(left["exact_force"]) - Fraction(right["exact_force"]) == -Fraction(1, 2**57),
                "W8 recipe difference")
        for side, (published,) in zip((left, right), observations["W8", mode]["publications"], strict=True):
            require(side["published_mm"] == published["binary64"], "W8 publication trace")
            require(side["intensity"] == struct.pack(">d", .25).hex() and
                    len(side["ordinary"]) == len(side["force"]) == 12, "W8 stage dimensions")
        require(left["force"] == right["force"] and left["ordinary"] == right["ordinary"], "W8 ordinary change")


def check(enabled, disabled):
    supplemental.reconcile(enabled["details"]["supplemental"], disabled["details"]["supplemental"], False)
    for key in ("annular", "original"):
        annular.reconcile(*(side["details"]["annular"] if key == "annular" else side["original"]["frames"]
                            for side in (enabled, disabled)), transfer=False)
    positions = [side["details"]["loads"]["positions"] for side in (enabled, disabled)]
    require(len(positions[0]) == len(positions[1]) == 44 and
            {tuple(r[:-1]) for r in positions[0]} == {tuple(r[:-1]) for r in positions[1]} and
            all(r[-1] is not None for r in positions[0]) and all(r[-1] is None for r in positions[1]),
            "incomplete wind station inventory")
    for side in (enabled, disabled):
        details = side["details"]
        engineering(side["engineering"], side["off"])
        original = side["original"]
        require(not original["coverage_gaps"] and len(original["cases"]) == 28 and
                sum(original["measurements"].values()) == 894 and len(original["largest_use"]) == 14,
                "missing original contact observation")
        witness = details["supplemental"]["witnesses"]
        require(len(by(witness["readings"], "name", "mode", "key")) == 248, "missing operand reading")
        stops = by(witness["unavailable"], "name", "mode")
        require({k: len(r["targets"]) for k, r in stops.items()} ==
                {(name, mode): n for name, n in (("K1", 3), ("X4", 1)) for mode in annular.MODES},
                "missing operand deferral")
        wind(side["wind_trace"], witness)
        for group in (side, original):
            counted = Counter()
            for row in group["cases"]:
                counted[row["reference"]] += row["current_count"]
            require({k: n for k, n in counted.items() if n} ==
                    {k: v["measurements"] for k, v in group["largest_use"].items()}, "missing reference maximum")
    require(enabled["engineering"]["stops"] == disabled["engineering"]["stops"], "changed engineering stops")
    require(enabled["original"]["input_census"] == disabled["original"]["input_census"], "contact census")
    require(enabled["details"]["supplemental"]["witnesses"]["unavailable"] ==
            disabled["details"]["supplemental"]["witnesses"]["unavailable"], "changed operand deferrals")


def account(side):
    details = side["details"]
    supplemental_rows = details["supplemental"]
    witnesses = supplemental_rows["witnesses"]
    referrals = [r for r in witnesses["readings"] if Fraction(r["error"]) * 10 > Fraction(r["allowance"])]
    return dict(off=side["off"], wind_stations=details["loads"]["positions"],
                largest_use=side["largest_use"], above_tenth=side["above_tenth"], misses=side["misses"],
                unmeasured=side["unpublished"], missing=side["omitted_fields"], issues=side["issues"],
                support_readings=[r for r in side["cases"] if r["alternatives"] or r["states"]],
                original=side["original"], annular=details["annular"], engineering=side["engineering"],
                supplemental=supplemental_rows, operand_referrals=referrals, wind_trace=side["wind_trace"],
                operands=details["operands"], combinations=details["combination"], alternate=details["alternate"])


LISTS = ("misses", "omitted_fields", "issues", "unpublished", "above_tenth")


def inventory(report):
    """Bind the producer's detail to the report, including failures with the same case but different uses."""
    return {key: identity(report[key]) for key in LISTS}


def losses(report, before, after, census):
    """Reconcile the retained failures to the actual comparison groups and the frozen obligations."""
    from .expected import accounting, deferred
    from .preservation import group, miss

    require(report["mode"] == "current" and report["input_census"] == census and
            accounting.population(report["cases"], report["unpublished"]) == census,
            "incomplete input or unpublished inventory")
    for row in report["unpublished"]:
        deferred.validate(row, row["current"])
    misses = index(report["misses"], miss)
    referrals = index(report["above_tenth"], miss)
    require(all(m["rule"] == "CON-02" and Fraction(m["error"]) * 10 > Fraction(m["limit"])
                for m in referrals.values()), "invalid above-tenth use")
    require(all(k in referrals and referrals[k]["error"] == m["error"] and referrals[k]["limit"] == m["limit"]
                for k, m in misses.items() if m["criterion"].startswith("CON-02 ")), "missing miss referral")
    omitted = index(report["omitted_fields"], lambda row: (*group(row), row["reason"]))
    failed = {group(r) for r in (*misses.values(), *omitted.values())}
    missing = Counter()
    for row in omitted.values():
        key = group(row)
        require(key in after and row["reason"].endswith(" missing"), "unidentified omission")
        if row["reason"].removesuffix(" missing") not in after[key].get("missing_predicates", []):
            missing[key] += 1
    for row in report["issues"]:
        if row["entry"] != "RS/algebra":
            failed.add(group(row))
    require(failed == {k for k, row in after.items() if not row["current_passed"]},
            "failed comparison groups and reported losses differ")
    counts = Counter()
    for key, row in after.items():
        require(before[key]["current_count"] - row["current_count"] == missing[key],
                f"{key} omitted measurements not reconciled")
        counts[row["entry"]] += row["current_count"]
    require(counts == report["measurements"], "inconsistent measurement counts")
    require(report["passed"] == (not failed and not report["issues"] and not report["unpublished"]),
            "inconsistent measurement verdict")
    expected = report.get("evidence", {})
    for name, digest in inventory(report).items():
        require(expected.get(name) == digest, f"changed {name} evidence")
    return misses


def recorded_uses(report, failures):
    """Trace each failed RS subtraction input to the sparse product scan, including reused operands."""
    from .expected.population import requests

    required = set()
    cases = {r["request"] for r in report["cases"] if r["entry"] == "RS/algebra"}
    for item in requests():
        key = item["id"]
        if key not in cases:
            continue
        ids = {"combination:RS-EXP"}
        if "reference_system_full" in item["packages"]:
            ids.update("combination:RS-dEQ" + axis for axis in "XYZ")
        for combo in item["request"]["model"]["combinations"]:
            if combo["id"] in ids:
                for name in ("minuend_id", "subtrahend_id"):
                    case = combo[name]
                    if case in failures.get(key, {}):
                        required.add((key, case, combo["id"]))
    observed = by([r for r in report["issues"] if r["entry"] == "RS/algebra"], "request", "case", "difference")
    require(observed.keys() == required, "missing or unrelated recorded operand use")
    for (key, case, _), row in observed.items():
        require(row["failures"] == failures[key][case] and row["contributing"],
                f"{key} {case} changed recorded operand evidence")
