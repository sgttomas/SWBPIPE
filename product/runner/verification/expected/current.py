"""Check one build against independent expectations, without a historical verdict."""

from collections import Counter
from dataclasses import dataclass
from fractions import Fraction

from product.reference.comparison import Report as Reading
from product.reference.comparison import compare_expected

from . import accounting, deferred
from .binding import sources, validate
from .population import require
from .report import Report


@dataclass(frozen=True)
class Current:
    head: Reading

    @property
    def passed(self):
        return self.head.passed


def evaluate(expected, actual):
    validate(expected, actual)
    return Current(compare_expected(expected, actual))


def use(measurement):
    """The share of its allowance that a difference takes. More than 1 is a miss."""
    if not measurement.error:
        return Fraction(0)
    # Why: Nothing may differ under an allowance of zero, so no share describes the difference.
    return measurement.error / measurement.allowance if measurement.allowance else None


def largest(measurements):
    """The measurement that takes most of its allowance, as the report states it."""
    if not measurements:
        return None
    shares = [use(m) for m in measurements]
    at = max(range(len(shares)), key=lambda i: (shares[i] is None, shares[i] or 0))
    m, share = measurements[at], shares[at]
    return dict(result=m.result, rule=m.rule, criterion=m.criterion, error=str(m.error), limit=str(m.allowance),
                share=None if share is None else str(share))


def rank(row):
    return row["share"] is None, Fraction(row["share"] or 0)


class CurrentReport(Report):
    def __init__(self):
        super().__init__()
        self.uses = {}
        self.referrals = []

    def absent(self, source, request, case, values, observation):
        self.unpublished.append(
            dict(
                reference=source,
                request=request,
                case=case,
                expected=values,
                current=observation,
                **deferred.assignment(source, case),
            )
        )

    def compare(self, entry, expected, actual):
        address = {k: expected[k] for k in ("reference", "request", "case")}
        combination = expected.get("combination", False)
        key = (entry, *address.values(), combination)
        require(key not in self.addresses, f"duplicate comparison {key}")
        self.addresses.add(key)
        assessment = evaluate(expected, actual)
        reading = assessment.head
        for problem in reading.issues:
            destination = self.omissions if problem.endswith(" missing") else self.issues
            destination.append(dict(**address, entry=entry, combination=combination, reason=problem))
        count = len(reading.measurements)
        require(
            len({(m.result, m.criterion) for m in reading.measurements}) == count,
            f"duplicate measurements for {key}",
        )
        self.counts[entry] += count
        facts = dict(
            entry=entry,
            **address,
            combination=combination,
            obligation=accounting.obligation(expected),
            compared=accounting.measured(reading),
            answers=accounting.answers(actual),
            expected_values=len(expected["values"]),
            states=actual.get("states", {}),
            alternatives=[
                dict(states=r["states"], values=len(r["values"])) for r in expected.get("readings", [])
            ],
            criteria=dict(Counter(r.get("origin", "solved") for r in expected["values"])),
            retained_criteria=dict(
                Counter(r.get("origin", "solved") for r in expected["values"] if "criterion" in r)
            ),
            current_count=count,
            current_passed=reading.passed,
        )
        if reading.no_accuracy:
            facts["no_accuracy"] = reading.no_accuracy
        if "reference_assertion" in expected:
            facts["reference_assertion"] = expected["reference_assertion"]
        if "formation" in expected:
            facts["formation"] = expected["formation"]
            facts["operands"] = expected["operands"]
        self.cases.append(facts)
        self.hold_use(entry, address, reading.measurements)
        rows = {r["id"]: r for r in expected["values"]}
        for option in expected.get("readings", []):
            if option["states"] == actual["states"]:
                rows.update((r["id"], r) for r in option["values"])
                break
        if reading.issues:
            facts["missing_predicates"] = [key for key, row in rows.items()
                                           if callable(row.get("criterion")) and key + " missing" in reading.issues]
        for m in reading.measurements:
            if m.rule == "CON-02" and m.error * 10 > m.allowance:
                self.referrals.append(dict(**address, entry=entry, combination=combination,
                                           observed=m.actual, **largest([m])))
            if m.passed:
                continue
            row = rows[m.result]
            value = m.actual
            self.misses.append(
                dict(
                    **address,
                    entry=entry,
                    combination=combination,
                    result=m.result,
                    criterion=m.criterion,
                    expected=row.get("value", row.get("range")),
                    unit=row["unit"],
                    current=value,
                    publication=sources(actual, m.result),
                    current_binary64=float(value).hex(),
                    exact_current=str(Fraction(value)),
                    error=str(m.error),
                    limit=str(m.allowance),
                )
            )
        return assessment

    def hold_use(self, entry, address, measurements):
        """Keep each reference's largest share, with the case that takes it."""
        found = largest(measurements)
        if found is None:
            return
        held = self.uses.get(address["reference"])
        count = len(measurements) + (held["measurements"] if held else 0)
        if held is None or rank(found) > rank(held):
            held = dict(request=address["request"], case=address["case"], entry=entry, **found)
        self.uses[address["reference"]] = dict(held, measurements=count)

    def result(self):
        passed = (
            bool(self.cases)
            and not (self.issues or self.omissions or self.gaps or self.unpublished)
            and all(c["current_passed"] for c in self.cases)
        )
        return dict(
            mode="current",
            passed=passed,
            input_census=accounting.population(self.cases, self.unpublished),
            measurements=dict(self.counts),
            cases=self.cases,
            misses=self.misses,
            largest_use=self.uses,
            above_tenth=self.referrals,
            coverage_gaps=self.gaps,
            unpublished=self.unpublished,
            issues=self.issues,
            omitted_fields=self.omissions,
            controls=self.controls,
        )


class PackageControls(CurrentReport):
    """Challenge one independent expectation in each restored package, retaining the real reading."""

    def __init__(self, selected):
        super().__init__()
        self.selected = selected
        self.exercised = {}

    def compare(self, entry, expected, actual):
        result = super().compare(entry, expected, actual)
        package = expected["reference"].split("/")[0]
        if package in self.selected and package not in self.exercised and result.passed:
            for index, row in enumerate(expected["values"]):
                if "value" not in row or row.get("criterion") is not None:
                    continue
                values = expected["values"].copy()
                values[index] = dict(row, value=1e30 + abs(row["value"]))
                changed = compare_expected(dict(expected, values=values), actual)
                require(any(f.result == row["id"] for f in changed.failures),
                        f"{package} accepted a perturbed expectation for {row['id']}")
                self.exercised[package] = dict(request=expected["request"], case=expected["case"],
                                               reference=expected["reference"], result=row["id"])
                break
        return result

    def result(self):
        return dict(super().result(), perturbed=self.exercised)
