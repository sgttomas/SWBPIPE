"""DEL-02-01. Compare one normalized SI case at a time, without running a solver.

Both paths match request, case and full result id from the records adapter.
Provide all final support states and a solved flag (successful formation for
a quantity computed without a solve). Use combination=True on both sides for
a combination. Each value has an id, kind and SI value. For CON-02, mark a
quantity no requirement asks for with required=False. Outside the five
standard kinds, kind is the quantity name and unit is its SI unit or None.

An independent expected case names its reference. Give shared values in
values and optional alternative readings as a list of {states, values}.
Supply ranged loads with range=[low, high], either end optionally None.
Use origin='stress_place', 'without_solve' or 'supplied_cases' for quantities
that retain their own criterion (absolute SI allowance or a predicate taking
expected and actual). Only a carried reference can supply its explicit
no_accuracy statement. Review of the reference establishes its provenance.
"""

import json
import math
import re
from dataclasses import dataclass, field
from fractions import Fraction
from pathlib import Path

# docs/PRD.md, CON-01 and CON-02. Use the reported decimal numbers as given,
# including at equality. There is no additional floating-point tolerance.
_ABSOLUTE = {
    "displacement": Fraction("1e-12"),
    "rotation": Fraction("1e-12"),
    "force": Fraction("1e-4"),
    "moment": Fraction("1e-4"),
    "stress": Fraction("0.1"),
}
_SCALE = Fraction("1e-8")
_RELATIVE = Fraction("1e-6")
_OWNER_LIST = Path(__file__).with_name("owner_misses.json")


def _number(value):
    return Fraction(str(value))


@dataclass(frozen=True)
class Measurement:
    result: str
    rule: str
    criterion: str
    actual: float
    error: Fraction
    allowance: Fraction

    @property
    def passed(self):
        return self.error <= self.allowance


@dataclass
class Report:
    request: str
    case: str
    reference: str
    issues: list[str] = field(default_factory=list)
    measurements: list[Measurement] = field(default_factory=list)
    no_accuracy: str | None = None

    @property
    def failures(self):
        return self.issues + [m for m in self.measurements if not m.passed]

    @property
    def passed(self):
        return not self.failures


def _index(rows):
    result = {}
    for row in rows:
        key = row["id"]
        if not key or key in result:
            raise ValueError(f"Missing or duplicate result id {key!r}")
        result[key] = row
    return result


def _finite(value):
    return type(value) in (float, int) and math.isfinite(value)


def _same_case(report, later, combination):
    if later is None or later.get("solved") is not True:
        report.issues.append("Case did not solve")
    elif (later["request"], later["case"], later.get("combination", False)) != (
        report.request, report.case, combination
    ):
        report.issues.append("Wrong request, case or combination")
    return not report.issues


def _observed(row, actual, report):
    key = row["id"]
    found = actual.get(key)
    if found is None:
        if row.get("required", True):
            report.issues.append(f"{key} missing")
    elif (found.get("kind"), found.get("unit")) != (row["kind"], row.get("unit")):
        report.issues.append(f"{key} kind or unit changed")
    elif not _finite(found.get("value")):
        report.issues.append(f"{key} invalid value")
    else:
        return found["value"]


def _released(record, later, rows, releases, report):
    allowed = set()
    for release in releases:
        key = release.get("result")
        evidence = release.get("expected")
        if not (
            key in rows and rows[key]["required"] and key not in allowed
            and release.get("request") == record["request"]
            and release.get("case") == record["case"]
            and re.fullmatch(r"(PRD/)?REQ-[0-9]{3}", release.get("requirement") or "")
            and evidence and evidence.get("reference")
            and evidence.get("case") == record["case"]
            and evidence.get("request") == record["request"]
            and "values" in evidence
        ):
            report.issues.append(f"Invalid release for {key}")
            continue
        check = compare_expected(evidence, later)
        if check.passed and any(m.result == key and m.rule == "CON-02" for m in check.measurements):
            allowed.add(key)
        else:
            report.issues.append(f"{key} lacks independent agreement")
    return allowed


def compare_recorded(record, later, releases=()):
    """CON-01. Only the recorded case sets the scale and condition exemption.

    Each reviewed release supplies request, case, result id (result), PRD
    requirement and an independent CON-02 case (expected). The check verifies
    the named result's agreement. The release review verifies the stated
    requirement changes that computation and the evidence is independent.
    """
    report = Report(record["request"], record["case"], "CON-01")
    if record.get("combination", False):
        return report
    if not _same_case(report, later, False):
        return report
    if record["solved"] is not True or not _finite(record["rcond"]) or record["rcond"] < 0:
        raise ValueError("Expected a solved record with a reciprocal condition estimate")
    if later.get("states") != record["states"]:
        report.issues.append(f"Support states {later.get('states')} differ from {record['states']}")

    rows = _index(record["values"])
    actual = _index(later.get("values", []))
    released = _released(record, later, rows, releases, report)
    largest = dict.fromkeys(_ABSOLUTE, 0)
    for row in rows.values():
        kind, value = row["kind"], row["value"]
        if not _finite(value) or type(row["required"]) is not bool:
            raise ValueError(f"Invalid recorded result {row['id']}")
        largest[kind] = max(largest[kind], abs(value))

    # The usual replay is identical. Only allocate measurements for differences.
    allowances = {}
    for key, row in rows.items():
        if not row["required"] or key in released:
            continue
        observed = _observed(row, actual, report)
        if observed is None or observed == row["value"] or record["rcond"] < 1.5e-8:
            continue
        kind = row["kind"]
        if kind not in allowances:
            allowances[kind] = _ABSOLUTE[kind] + _SCALE * _number(largest[kind])
        allowance = allowances[kind]
        error = abs(_number(observed) - _number(row["value"]))
        criterion = f"CON-01 {kind} {row['value']} ± {allowance}"
        report.measurements.append(Measurement(key, "CON-01", criterion, observed, error, allowance))
    return report


def _ends(row):
    if "range" not in row:
        return [("value", _number(row["value"]))]
    low, high = row["range"]
    if (low is None and high is None) or (None not in (low, high) and low > high):
        raise ValueError(f"Invalid range for {row['id']}")
    return [(side, _number(x)) for side, x in (("low", low), ("high", high)) if x is not None]


def _reading(report, rows, actual):
    largest = {}
    comparisons = []
    for key, row in _index(rows).items():
        observed = _observed(row, actual, report)
        if observed is None:
            continue
        origin = row.get("origin", "solved")
        if origin not in ("solved", "stress_place", "without_solve", "supplied_cases"):
            raise ValueError(f"Unknown origin for {key}")
        if origin == "stress_place" and "criterion" not in row:
            raise ValueError(f"{key} needs its reference's criterion for the peak location")
        if origin != "solved" and "criterion" in row:
            criterion = row["criterion"]
            if callable(criterion):
                if not criterion(row["value"], observed):
                    report.issues.append(f"{key} failed its reference criterion at {observed}")
            else:
                error = abs(_number(observed) - _number(row["value"]))
                quantity = f"{row['kind']} {row.get('unit') or ''}".strip()
                name = f"{origin} {quantity} {row['value']} ± {criterion}"
                report.measurements.append(
                    Measurement(key, origin, name, observed, error, _number(criterion))
                )
            continue

        kind = row["kind"]
        if kind not in _ABSOLUTE and "unit" not in row:
            raise ValueError(f"{key} needs a unit or an explicit null for a unitless quantity")
        for side, expected in _ends(row):
            largest[kind] = max(largest.get(kind, 0), abs(expected))
            comparisons.append((key, kind, row.get("unit"), observed, side, expected))

    for key, kind, unit, observed, side, expected in comparisons:
        absolute = _ABSOLUTE.get(kind, 0 if unit else Fraction("1e-9"))
        allowance = absolute + max(_RELATIVE * abs(expected), _SCALE * largest[kind])
        delta = _number(observed) - expected
        if side == "low":
            error = max(-delta, 0)
        elif side == "high":
            error = max(delta, 0)
        else:
            error = abs(delta)
        quantity = f"{kind} {unit or ''}".strip()
        criterion = f"CON-02 {quantity} {side} {expected} ± {allowance}"
        report.measurements.append(Measurement(key, "CON-02", criterion, observed, error, allowance))
    return report


def compare_expected(expected, later):
    """CON-02. Each reading admits a complete set of states, loads and totals."""
    report = Report(expected["request"], expected["case"], expected["reference"])
    if not _same_case(report, later, expected.get("combination", False)):
        return report
    if later.get("reference", report.reference) != report.reference:
        report.issues.append("Result belongs to a different reference")
        return report
    actual = _index(later.get("values", []))
    readings = expected.get("readings", [{"states": expected.get("states", {}), "values": []}])
    failed = []
    for reading in readings:
        if reading["states"] != later.get("states"):
            continue
        statement = expected.get("no_accuracy")
        if expected.get("carried") is True and isinstance(statement, str) and statement.strip():
            report.no_accuracy = statement
            return report
        trial = Report(report.request, report.case, report.reference)
        _reading(trial, [*expected["values"], *reading["values"]], actual)
        if trial.passed:
            return trial
        failed.append(trial)
    if failed:
        return failed[0]
    report.issues.append(f"No reading admits support states {later.get('states')}")
    return report


@dataclass
class Change:
    base: Report
    head: Report
    recorded: tuple[Report, ...]
    decisions: dict[tuple[str, str], str] = field(default_factory=dict)

    @property
    def passed(self):
        return (
            all(r.passed for r in self.recorded)
            and not self.head.issues
            and all(m.passed or (m.result, m.criterion) in self.decisions
                    for m in self.head.measurements)
        )


def compare_change(expected, base, head, *, recorded=()):
    """Judge the change against one fixed reference, preserving both verdicts.

    Pass the concurrent compare_recorded reports in recorded. Decisions can
    excuse only matched numerical misses, never states or absent results.
    Each owner_misses.json entry contains reference, request, case, result,
    criterion (the exact Measurement string) and the owner's decision.
    Change.head.passed remains false for any miss, even when Change.passed
    is true. Both reports retain their measured values and allowances.
    """
    before = compare_expected(expected, base)
    after = compare_expected(expected, head)
    change = Change(before, after, tuple(recorded))
    entries = json.loads(_OWNER_LIST.read_text(encoding="utf-8"))
    if base is None or head is None or base.get("states") != head.get("states"):
        return change
    prior = {(m.result, m.criterion): m for m in before.measurements if not m.passed}
    for m in after.measurements:
        key = (m.result, m.criterion)
        if m.passed or key not in prior or m.error > prior[key].error:
            continue
        for entry in entries:
            decision = entry.get("decision")
            if (
                entry.get("reference") == after.reference
                and entry.get("request") == after.request
                and entry.get("case") == after.case
                and entry.get("result") == m.result
                and entry.get("criterion") == m.criterion
                and isinstance(decision, str) and decision.strip()
            ):
                change.decisions[key] = decision
                break
    return change
