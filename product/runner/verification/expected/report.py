"""Preserve measured misses, owner dispositions, omitted results and scope gaps separately."""

from collections import Counter
import math
import struct

from product.reference.comparison import compare_change

from . import accounting, deferred
from .binding import sources, validate
from .population import require


def identical(left, right):
    """Compare the observed SI numbers, including the sign of a binary64 zero."""
    if type(left) is not type(right):
        return False
    if isinstance(left, float):
        return math.isfinite(left) and struct.pack(">d", left) == struct.pack(">d", right)
    return type(left) is int and left == right


class Report:
    def __init__(self):
        self.counts = Counter()
        self.cases = []
        self.misses = []
        self.gaps = []
        self.unpublished = []
        self.issues = []
        self.omissions = []
        self.controls = []
        self.addresses = set()

    def gap(self, source, reason, **fields):
        self.gaps.append(dict(source=source, reason=reason, **fields))

    def absent(self, source, request, case, values, earlier, moved):
        self.unpublished.append(
            dict(
                **deferred.assignment(source, case),
                reference=source,
                request=request,
                case=case,
                expected=values,
                earlier=earlier,
                moved=moved,
            )
        )

    def compare(self, entry, expected, before, after):
        validate(expected, before, after)
        address = {k: expected[k] for k in ("reference", "request", "case")}
        key = (entry, *address.values(), expected.get("combination", False))
        require(key not in self.addresses, f"duplicate comparison {key}")
        self.addresses.add(key)
        change = compare_change(expected, before, after)
        base, head = change.base, change.head
        for side, report in [("earlier", base), ("moved", head)]:
            for issue in report.issues:
                destination = self.omissions if issue.endswith(" missing") else self.issues
                destination.append(dict(**address, entry=entry, side=side, reason=issue))
        prior = {(m.result, m.criterion): m for m in base.measurements}
        later = {(m.result, m.criterion): m for m in head.measurements}
        require(len(prior) == len(base.measurements) and len(later) == len(head.measurements),
                f"duplicate measurements for {key}")
        facts = {
            "entry": entry,
            **address,
            "combination": expected.get("combination", False),
            "obligation": accounting.obligation(expected),
            "compared": accounting.measured(head),
            "expected_values": len(expected["values"]),
            "states": after.get("states", {}),
            "alternatives": [
                dict(states=r["states"], values=len(r["values"])) for r in expected.get("readings", [])
            ],
            "retained_criteria": dict(
                Counter(row.get("origin", "solved") for row in expected["values"] if "criterion" in row)
            ),
            "criteria": dict(Counter(row.get("origin", "solved") for row in expected["values"])),
            "earlier_count": len(prior),
            "moved_count": len(later),
            "earlier_passed": base.passed,
            "moved_passed": head.passed,
            "change_passed": change.passed,
        }
        if head.no_accuracy:
            facts["no_accuracy"] = head.no_accuracy
        if before.get("states") != after.get("states"):
            self.issues.append(dict(**address, entry=entry, reason="final state changed across exact move"))
        if accounting.answers(before) != accounting.answers(after):
            self.issues.append(dict(**address, entry=entry, reason="observed values changed across exact move"))
        self.counts[entry] += len(later)
        if "reference_assertion" in expected:
            facts["reference_assertion"] = expected["reference_assertion"]
        if "formation" in expected:
            facts["formation"] = expected["formation"]
            facts["operands"] = expected["operands"]
        self.cases.append(facts)
        for result, criterion in sorted(prior.keys() | later.keys()):
            first = prior.get((result, criterion))
            last = later.get((result, criterion))
            if first and last and first.passed and last.passed:
                continue
            if not first or not last:
                self.issues.append(
                    dict(
                        **address,
                        entry=entry,
                        result=result,
                        criterion=criterion,
                        reason="different comparison population",
                    )
                )
                continue
            if last.passed:
                kind = "improved"
            elif first.passed:
                kind = "new"
            elif last.error > first.error:
                kind = "worse"
            else:
                kind = "inherited"
            candidates = [v for v in expected["values"] if v["id"] == result]
            if not candidates:
                candidates = [
                    r
                    for reading in expected.get("readings", [])
                    if reading["states"] == after["states"]
                    for r in reading["values"]
                    if r["id"] == result
                ]
            original = sources(before, result)
            moved = sources(after, result)
            self.misses.append(
                dict(
                    **address,
                    entry=entry,
                    result=result,
                    criterion=criterion,
                    unit=candidates[0].get("unit") if candidates else None,
                    expected=candidates[0].get("value", candidates[0].get("range")) if candidates else None,
                    earlier=first.actual,
                    moved=last.actual,
                    earlier_error=str(first.error),
                    error=str(last.error),
                    limit=str(last.allowance),
                    classification=kind,
                    earlier_publication=original,
                    moved_publication=moved,
                    exactly_preserved=(kind == "inherited" and bool(original) and original == moved
                                       and identical(first.actual, last.actual)),
                    decision=change.decisions.get((result, criterion)),
                )
            )
        return change

    def result(self):
        passed = (
            bool(self.cases)
            and not self.issues
            and not self.omissions
            and not self.gaps
            and not self.unpublished
            and all(c["change_passed"] for c in self.cases)
        )
        return dict(
            passed=passed,
            measured_misses_identical=(
                bool(self.misses) and not (self.gaps or self.omissions or self.issues)
                and all(m["exactly_preserved"] for m in self.misses)
            ),
            input_census=accounting.population(self.cases, self.unpublished),
            measurements=dict(self.counts),
            cases=self.cases,
            misses=self.misses,
            coverage_gaps=self.gaps,
            unpublished=self.unpublished,
            issues=self.issues,
            omitted_fields=self.omissions,
            controls=self.controls,
        )
