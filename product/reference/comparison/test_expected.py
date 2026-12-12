"""DEL-02-01 VER-019, VER-020 and VER-022."""

import json
import math
import tempfile
import unittest
from pathlib import Path
from unittest.mock import patch

from product.reference import comparison
from product.reference.comparison import compare_change, compare_expected, compare_recorded


def row(value, key="member", kind="force", **fields):
    return dict(id=key, kind=kind, value=value, required=True) | fields


def case(*values, **fields):
    return dict(reference="span", request="load", case="A", values=list(values),
                states={}, solved=True, rcond=1.0) | fields


class ExpectedTests(unittest.TestCase):
    def check(self, expected, actual, passed):
        report = compare_expected(expected, actual)
        self.assertEqual(report.passed, passed, report)

    def test_refusal_and_missing(self):
        expected = case(row(10))
        self.check(expected, expected, True)
        self.check(expected, case(solved=False), False)
        self.check(expected, case(), False)
        self.check(case(row(10, required=False)), case(), True)
        self.check(case(row(10, required=False)), case(row(12)), False)
        self.check(expected, case(row(float("nan"))), False)

    def test_inclusive_boundaries_and_scales(self):
        # Expected SI numbers and endpoints derived independently of the comparison.
        for kind, unit, value, largest, endpoint in (
            ("force", "N", 100, -101, 100.0002),
            ("force", "N", 1, -100000, 1.0011),
            ("ratio", None, 0, 0, 1e-9),
            ("stiffness", "N/m", 0, -1000, 1e-5),
        ):
            with self.subTest(kind=kind, value=value):
                other = row(largest, "other", kind, unit=unit)
                expected = case(row(value, kind=kind, unit=unit), other)
                for direction, passed in ((math.inf, False), (endpoint, True), (0, True)):
                    trial = row(math.nextafter(endpoint, direction), kind=kind, unit=unit)
                    self.check(expected, case(trial, other), passed)

        # Uncompared, missing and unrelated values cannot loosen the test.
        huge = row(1e10, "support")
        self.check(case(row(1)), case(row(1.1), huge), False)
        self.check(case(row(1), huge | {"required": False}), case(row(1.1)), False)
        ratio = row(0, kind="ratio", unit=None)
        other = row(1e8, "other", "factor", unit=None)
        self.check(case(ratio, other), case(ratio | {"value": 1e-8}, other), False)

    def test_case_and_combination_are_local(self):
        first = case(row(1), row(1e8, "other"))
        second = case(row(1), row(100, "other"), case="B")
        self.check(first, case(row(1.1), row(1e8, "other")), True)
        self.check(second, case(row(1.1), row(100, "other"), case="B"), False)
        self.check(case(row(1), combination=True), case(row(1.1), combination=True), False)
        self.check(first, second, False)

    def test_states_loads_and_totals_must_admit_one_whole_reading(self):
        def reading(state, load, total):
            return dict(states={"rest": state, "gap": "open"},
                        values=[row(load, "rest"), row(total, "total")])

        attached = reading("attached", 10, 20)
        lifted = reading("lifted", 0, 0)
        expected = case(readings=[attached, lifted])
        self.check(expected, case(**attached), True)
        self.check(expected, case(**lifted), True)
        self.check(expected, case(**reading("unknown", 0, 0)), False)
        self.check(expected, case(**reading("attached", 0, 0)), False)
        self.check(expected, case(**reading("attached", 10, 0)), False)
        self.check(expected, case(**lifted) | {"states": {"rest": "lifted"}}, False)
        # Two admissible readings can have the same final states.
        extra = reading("attached", 4, 8)
        self.check(case(readings=[attached, extra]), case(**extra), True)

    def test_range_ends(self):
        def check(limits, value, passed):
            expected = case(readings=[dict(states={"A": "open"},
                                           values=[row(None, range=limits)])])
            self.check(expected, case(row(value), states={"A": "open"}), passed)

        for x, ok in ((15, True), (20.00012, True), (20.00011, True),
                      (20.000121, False), (9.99989, True), (9.999889, False)):
            check([10, 20], x, ok)
        check([None, 20], -1000, True)
        check([10, None], 1000, True)
        check([0, 1e8], -0.5, True)  # the other end is a compared expected force

    def test_preserved_criteria(self):
        # At 100 N the general allowance is 0.0002 N.
        for origin, loose, tight in (("solved", False, True),
                                     ("without_solve", True, False),
                                     ("supplied_cases", True, False)):
            with self.subTest(origin=origin):
                flags = dict(combination=origin == "supplied_cases")
                self.check(case(row(100, origin=origin, criterion=1), **flags),
                           case(row(100.01), **flags), loose)
                self.check(case(row(100, origin=origin, criterion=0.00001), **flags),
                           case(row(100.0001), **flags), tight)
                self.check(case(row(100, origin=origin), **flags),
                           case(row(100.01), **flags), False)
                self.check(case(row(100, origin=origin), **flags),
                           case(row(100.0001), **flags), True)

        stress = row(10, "bending", "stress")
        place = row(2, "station", "distance", unit="m", origin="stress_place")
        trial = case(stress | {"value": 10.05}, place | {"value": 2.000001})
        self.check(case(stress, place | {"criterion": 1e-8}), trial, False)
        self.check(case(stress, place | {"criterion": lambda x, y: x <= y <= x+1}), trial, True)
        with self.assertRaises(ValueError):
            compare_expected(case(stress, place), trial)

    def test_carried_statement_and_unchanged_reference(self):
        expected = case(row(100), carried=True, no_accuracy="This fixture asserts no accuracy.")
        with tempfile.TemporaryDirectory() as temp:
            path = Path(temp, "reference.json")
            path.write_text(json.dumps(expected))
            before = path.read_bytes()
            loaded = json.loads(before)
            trial = case(row(101))
            self.check(loaded, trial, True)
            self.assertEqual(compare_expected(loaded, trial).no_accuracy, loaded["no_accuracy"])
            self.check(loaded | {"no_accuracy": ""}, trial, False)
            self.check(loaded | {"no_accuracy": True}, trial, False)
            self.check(loaded | {"carried": False}, trial, False)
            self.assertEqual(loaded, expected)
            self.assertEqual(path.read_bytes(), before)

    def test_change_reads_the_owner_list(self):
        expected = case(row(10))
        self.assertTrue(compare_change(expected, expected, expected).passed)


class ChangeTests(unittest.TestCase):
    def setUp(self):
        self.expected = case(row(100))
        self.base = case(row(101))
        self.criterion = compare_expected(self.expected, self.base).failures[0].criterion
        self.entry = dict(reference="span", request="load", case="A", result="member",
                          criterion=self.criterion, decision="Example owner's decision")
        temp = tempfile.TemporaryDirectory()
        self.addCleanup(temp.cleanup)
        self.path = Path(temp.name, "owner_misses.json")
        mock = patch.object(comparison, "_OWNER_LIST", self.path)
        mock.start()
        self.addCleanup(mock.stop)

    def check(self, base, head, entries, allowed, recorded=()):
        self.path.write_text(json.dumps(entries))
        change = compare_change(self.expected, base, head, recorded=recorded)
        self.assertEqual(change.passed, allowed, change)
        self.assertFalse(change.head.passed)
        for trial, report in ((base, change.base), (head, change.head)):
            if trial is None:
                self.assertTrue(report.issues)
                continue
            self.assertEqual(report.measurements[0].actual, trial["values"][0]["value"])
            self.assertEqual(report.measurements[0].result, "member")
        self.assertEqual(json.loads(self.path.read_text()), entries)

    def test_new_and_larger(self):
        self.check(self.expected, self.base, [self.entry], False)
        self.check(self.base, case(row(102)), [self.entry], False)
        self.check(self.base, case(row(98)), [self.entry], False)
        self.check(None, self.base, [self.entry], False)
        for key in ("reference", "request", "case"):
            unrelated = self.base | {key: "different"}
            self.assertFalse(compare_change(self.expected, unrelated, self.base).passed)

    def test_inherited(self):
        for head in (self.base, case(row(100.5))):
            self.check(self.base, head, [self.entry], True)
            self.check(self.base, head, [], False)
            for key in self.entry:
                entry = self.entry.copy()
                if key == "decision":
                    del entry[key]
                else:
                    entry[key] += "2"
                self.check(self.base, head, [entry], False)

    def test_concurrent_recorded_failure_and_state_failure(self):
        recorded = compare_recorded(self.expected, self.base)
        self.check(self.base, self.base, [self.entry], False, recorded=(recorded,))
        wrong = self.base | {"states": {"B": "open"}}
        self.assertFalse(compare_change(self.expected, wrong, wrong).passed)
        readings = [{"states": s, "values": []} for s in ({}, wrong["states"])]
        self.assertFalse(compare_change(self.expected | {"readings": readings}, self.base, wrong).passed)
