"""Single-build controls for reference identity, failures and population parity."""

import unittest
from copy import deepcopy
from fractions import Fraction
from unittest.mock import patch

from product.reference import comparison
from product.reference.archive import encode, identity

from . import live
from .binding import direct
from .current import CurrentReport
from .report import Report


def reading(request, value):
    return dict(
        request=request,
        case="load",
        reference="invented",
        solved=True,
        states={"support": "active"},
        values=[direct(dict(id="tip", kind="force", unit="N", value=value))],
    )


class CurrentTests(unittest.TestCase):
    def test_no_history_or_decisions(self):
        expected = reading("id", 10)
        actual = reading("id", 10.3)
        with (
            patch.object(comparison, "_OWNER_LIST", None),
            patch.object(
                live, "compare_change", side_effect=AssertionError("unexpected baseline comparison")
            ),
        ):
            report = CurrentReport()
            verdict = report.compare("model", expected, actual)
            self.assertFalse(verdict.passed)
            self.assertFalse(hasattr(verdict, "base"))
            self.assertFalse(live.judge(expected, actual).passed)
            result = report.result()
        self.assertFalse(result["passed"])
        (miss,) = result["misses"]
        self.assertEqual(miss["result"], "tip")
        self.assertEqual(miss["unit"], "N")
        self.assertEqual(float.fromhex(miss["current_binary64"]), 10.3)
        self.assertEqual(Fraction(miss["exact_current"]), Fraction(10.3))
        self.assertEqual(Fraction(miss["error"]), Fraction("0.3"))
        self.assertFalse({"earlier", "classification", "decision", "exactly_preserved"}.intersection(miss))

    def test_equal_reading_population_across_modes(self):
        paired = Report()
        current = CurrentReport()
        for request, answer in (("A", 10.0), ("B", 12.0)):
            target = reading(request, 10.0)
            observed = reading(request, answer)
            paired.compare("model", target, reading(request, 9.0), observed)
            current.compare("model", target, observed)
        self.assertEqual(current.counts, paired.counts)
        self.assertEqual(current.addresses, paired.addresses)
        self.assertEqual(current.cases[0]["current_passed"], True)
        self.assertFalse(current.cases[1]["current_passed"])
        self.assertEqual(len(current.misses), 1)
        for key in ("entry", "reference", "request", "case", "result", "unit", "criterion", "error", "limit"):
            self.assertEqual(current.misses[0][key], paired.misses[-1][key])
        with self.assertRaisesRegex(ValueError, "duplicate comparison"):
            current.compare("model", target, observed)

    def test_joint_states_omissions_and_unpublished(self):
        expected = reading("A", 10.0)
        for mutation in (dict(states={}), dict(values=[]), dict(solved=False)):
            report = CurrentReport()
            report.compare("model", expected, dict(expected, **mutation))
            self.assertFalse(report.result()["passed"])
        report = CurrentReport()
        report.compare("model", expected, deepcopy(expected))
        self.assertTrue(report.result()["passed"])
        report.absent("source", "B", "case", expected["values"], {"status": "refusal"})
        self.assertFalse(report.result()["passed"])
        self.assertNotIn("earlier", report.unpublished[0])

    def test_single_invocation_and_no_copy_as_second_side(self):
        request = {"model": {"project": {"id": "invented"}}}
        item = dict(id=identity(request), request=request)
        calls = []

        class Tool:
            earlier = False

            def invoke(self, name, *, data):
                calls.append((name, data))
                return encode([{}, {"Ok": {"status": {"mechanics": "MECHANICS_SOLVED"}}}])

        with (
            patch.object(live, "builds", [Tool()]),
            patch.object(live, "observed", {}),
            patch.object(live, "translate", side_effect=lambda raw: raw),
            patch.object(live, "report", CurrentReport(), create=True),
        ):
            self.assertEqual(len(live.lookup(item)), 1)
            self.assertEqual(calls, [("value", encode(request))])
            with self.assertRaisesRegex(ValueError, "missing observation"):
                live.compare("model", reading("id", 1), reading("id", 2), reading("id", 2))
            with self.assertRaisesRegex(ValueError, "missing observation"):
                live.judge(reading("id", 1), reading("id", 2), reading("id", 2))
