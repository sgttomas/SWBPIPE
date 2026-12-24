"""Decide whether a change preserves independently checked results. Never grant product accuracy."""
from collections import Counter

from .expected import accounting, deferred
from .expected.population import require
from .expected.report import identical


def group(row):
    return tuple(row[k] for k in ("entry", "reference", "request", "case", "combination"))


def miss(row):
    return (*group(row), row["result"], row["criterion"])


def supplied_cases(row):
    """Only the registered reference-system identities use each build's own solved operands."""
    if row["entry"] != "RS/algebra":
        require("formation" not in row and "operands" not in row, "unexpected supplied-case formula")
        return False
    require(row["combination"] and (row["reference"], row["case"]) in {
        ("reference_system_ope_ref/EQ3", "combination:RS-EXP"),
        ("reference_system_full/EQ4", "combination:RS-EQ-SRSS"),
        ("reference_system_full/EQ4", "combination:RS-EQ-ABS"),
    }, "unknown reference-system combination")
    require(row.get("formation") and row.get("operands") and row["criteria"] == row["retained_criteria"]
            == {"supplied_cases": row["current_count"]}, "missing supplied-case formula or criterion")
    return True


def index(rows, key):
    by_id = {key(row): row for row in rows}
    require(len(by_id) == len(rows), "duplicate observation identity")
    return by_id


def attempts(report, unavailable):
    """Follow every unsuccessful retry, including distinct sparse and dense stops."""
    expected = {c["case"]: c for c in unavailable.values() if c["reference"] == deferred.RF}
    if not expected:
        return {}
    trials = index([row for row in report["details"]["robustness"] if row["result"] == "unresolved"],
                   lambda row: row["case"])
    require(trials.keys() == expected.keys(), "unreconciled robustness refusals")
    for name, row in trials.items():
        require(row["request"] == expected[name]["request"] and row["entry"] == "RF direct sparse",
                f"{name}: wrong direct entry")
        modes = set()
        if name not in deferred.LENGTHS:
            modes.add("scaled")
            if name not in deferred.LARGE:
                modes.add("dense")
        seen = row.get("supplementary", {})
        require(modes == seen.keys(), f"{name}: changed retries")
        for mode, results in seen.items():
            require(len(results) == 1 and results[0]["id"] == name and results[0]["status"] == "refusal",
                    f"{name}: unexpected {mode} observation")
    return trials


def observation(report, census):
    """Reject missing coverage even when the same adapter lost it in both builds."""
    require(report["mode"] == "current" and report["observed_requests"] == 3147,
            "incomplete request population")
    for name in ("coverage_gaps", "issues", "omitted_fields"):
        require(not report[name], f"{name}: {report[name][:2]}")
    groups = index(report["cases"], group)
    misses = index(report["misses"], miss)
    unavailable = index(report["unpublished"], lambda r: (r["reference"], r["request"], r["case"]))
    require(groups and accounting.population(report["cases"], report["unpublished"]) == census,
            "changed independent quantity population")
    require(report["passed"] is (not misses and not unavailable), "inconsistent numerical verdict")
    failed = {group(m) for m in misses.values()}
    require(failed == {key for key, c in groups.items() if not c["current_passed"]},
            "misses and failed cases disagree")
    counts = Counter()
    for row in groups.values():
        counts[row["entry"]] += row["current_count"]
    require(dict(counts) == report["measurements"], "inconsistent measurement counts")
    for row in unavailable.values():
        deferred.validate(row, row["current"])
    return groups, misses, unavailable


def compare_states(previous, row, replayed):
    """A newly admitted weak case has a first product state and an independently preserved replay state."""
    key = group(row)
    if previous["states"] == row["states"]:
        return
    proof = replayed.pop((row["request"], row["case"]), None)
    require(proof and row["entry"] == "combinations" and row["reference"] == "w16_nonlinear_motion"
            and not row["combination"] and previous["current_passed"] and row["current_passed"]
            and previous["states"] == proof["replay"] and row["states"] == proof["product"]
            and row["alternatives"] == proof["alternatives"], f"{key}: changed states")
    states = [r["states"] for r in row["alternatives"] if not r["values"]]
    require(len(states) == len(row["alternatives"]) == 2 and previous["states"] in states
            and row["states"] in states, f"{key}: unrecognized weak reading")


def assess(before, after, census, *, transfer, weak_boundaries=()):
    """For the initial move, even resolving an earlier discrepancy would change behaviour."""
    groups, misses, absent = observation(before, census)
    current, failures, missing = observation(after, census)
    require(groups.keys() == current.keys(), "comparison groups changed")
    require(not (transfer and weak_boundaries), "no new input kinds during transfer")
    replayed = index(weak_boundaries, lambda r: (r["request"], r["case"]))
    for key, row in current.items():
        previous = groups[key]
        compare_states(previous, row, replayed)
        for field in ("obligation", "current_count", "alternatives", "criteria", "retained_criteria"):
            require(previous[field] == row[field], f"{key}: changed {field}")
        require(previous.get("reference_assertion") == row.get("reference_assertion"), f"{key}: changed assertion")
        formed = supplied_cases(row)
        require(formed == supplied_cases(previous) and previous.get("formation") == row.get("formation"),
                f"{key}: changed combination rule or operands")
        if transfer or not formed or previous["operands"] == row["operands"]:
            require(previous["compared"] == row["compared"], f"{key}: changed criteria or expected values")
        if transfer and formed:
            require(previous["operands"] == row["operands"], f"{key}: changed signed operands at transfer")
    require(not replayed, "unmatched replay state")
    require(absent == missing, "direct inputs, expectations or refusal reasons changed")
    require(attempts(before, absent) == attempts(after, missing), "different direct attempts")
    if transfer:
        require(failures.keys() == misses.keys(), "changed miss population during the move")
    for key, failure in failures.items():
        require(key in misses, f"new miss {key}")
        previous = misses[key]
        require(failure["publication"], f"no original published quantities for {key}")
        require(identical(previous["current"], failure["current"]) and previous == failure,
                f"changed miss {key}: {previous['current']} -> {failure['current']}")
    if transfer:
        for key, row in current.items():
            require(row.get("answers") and row["answers"] == groups[key].get("answers"),
                    f"{key}: changed publication or SI value during transfer")
    return dict(
        requests=after["observed_requests"], groups=len(current), measured=sum(after["measurements"].values()),
        unchanged_misses=len(failures), resolved_misses=len(misses) - len(failures),
        unformed_inputs=len(missing), unavailable=sum(len(r["expected"]) for r in missing.values()),
        numerical_objective_met=after["passed"],
    )
