"""Single-build controls for reference identity, failures and population parity."""

import unittest
from concurrent.futures import Future, ThreadPoolExecutor
from copy import deepcopy
from fractions import Fraction
from hashlib import sha256
from io import StringIO
from threading import Event
from unittest.mock import Mock, patch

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
    def test_each_complete_population_checks_the_reader_probe_through_the_suite(self):
        from . import loads
        from .__main__ import run

        families = ("components", "loads", "hanger", "fittings")
        inputs = dict(requests=[], direct=[], affiliations=[], locations=[], obligations={}, criteria={})
        tool = Mock(earlier=False)
        tool.invoke.side_effect = AssertionError("bypassed the reader pool")
        pool = Mock()
        failed = Future()
        failed.set_exception(ValueError("reader probe failed"))
        pool.submit.return_value = failed
        with (
            patch.multiple(live, builds=[], roots=[], bins=[], observed={}, reader_pool=None,
                           work=None, report=None, create=True),
            patch.object(loads, "initialize"),
            patch("sys.stderr", new=StringIO()),
        ):
            report = run(inputs, (tool,), families, reader_pool=pool)
        failures = [gap["source"] for gap in report["coverage_gaps"] if gap["reason"] == "reader probe failed"]
        self.assertEqual(failures, list(families))
        self.assertEqual(pool.submit.call_count, len(families))
        self.assertFalse(report["passed"])

    def test_reader_checks_complete_sets_in_order_without_reading_past_a_single_sample(self):
        requests = [{"model": {"project": {"id": name}}} for name in ("one", "two", "three")]
        items = [dict(id=identity(r), request=r, group="G1", packages=["example"]) for r in requests]
        inventory = [dict(items[0], group=None), items[0], dict(items[1], packages=["other"]), *items[1:]]
        replies = [encode([{}, {"Ok": {"key": r["id"], "status": {"mechanics": "MECHANICS_SOLVED"}}}])
                   for r in items]
        release = Event()
        completed = []
        submissions = []

        class Probes(ThreadPoolExecutor):
            def submit(pool, task, *args, **kwargs):
                submissions.append(len(live.observed))
                return super().submit(task, *args, **kwargs)

        def invoke(command, *, data):
            self.assertEqual(command, "value")
            index = [encode(request) for request in requests].index(data)
            if index == 0:
                self.assertTrue(release.wait(5))
            completed.append(index)
            if index == 1:
                release.set()
            return replies[index]

        tool = Mock(earlier=False)
        tool.invoke.side_effect = invoke
        with (
            patch.object(live, "inventory", return_value=inventory),
            patch.object(live, "translate", side_effect=lambda raw: raw),
            patch.object(live, "builds", [tool]),
            patch.object(live, "observed", {}),
            Probes(max_workers=2) as pool,
            patch.object(live, "reader_pool", pool),
        ):
            values = list(live.all_pairs({"example"}))
            self.assertEqual(completed, [1, 0, 2])
            self.assertEqual(submissions[:2], [0, 0])
            self.assertGreaterEqual(submissions[2], 1)
            self.assertEqual(list(live.observed), [item["id"] for item in items])
            self.assertEqual([(item["id"], value["key"]) for item, value in values],
                             [(item["id"], item["id"]) for item in items])
            self.assertEqual(live.observed, {item["id"]: sha256(reply).hexdigest()
                                             for item, reply in zip(items, replies, strict=True)})
            completed.clear()
            sample, reading = next(live.pairs({"example"}))
            self.assertEqual((sample, reading["key"]), (items[0], items[0]["id"]))
        self.assertEqual(completed, [0])
        self.assertEqual(len(submissions), 3)

    def test_application_and_two_build_runs_keep_their_ordinary_lookups(self):
        item = dict(id="chosen", group="G2", packages=["example"])
        with (
            patch.object(live, "inventory", return_value=[item]),
            patch.object(live, "lookup", return_value=["base", "head"]) as lookup,
            patch.object(live, "reader_pool", None),
            patch.object(live, "builds", []),
        ):
            self.assertEqual(list(live.all_pairs({"example"})), [(item, "base", "head")])
            lookup.assert_called_once_with(item)
            with self.assertRaisesRegex(ValueError, "single reader build"):
                live.start((Mock(), Mock()), Mock(), None, probes=Mock())

    def test_reader_cannot_skip_a_failed_or_unsolved_probe(self):
        items = [dict(id=str(i), group="G1", packages=["example"]) for i in range(3)]
        good = encode([{}, {"Ok": {"status": {"mechanics": "MECHANICS_SOLVED"}}}])
        bad = encode([{}, {"Ok": {"status": {"mechanics": "MODEL_INCOMPLETE"}}}])
        for failure, message in ((ValueError("probe failed"), "probe failed"), (bad, "1 no longer solves")):
            with (
                self.subTest(message=message),
                patch.object(live, "inventory", return_value=items),
                patch.object(live, "regenerate", side_effect=lambda item, side: item["id"]),
                patch.object(live, "observed", {}),
                patch.object(live, "builds", [Mock()]) as builds,
                ThreadPoolExecutor(max_workers=2) as pool,
                patch.object(live, "reader_pool", pool),
            ):
                def invoke(command, *, data):
                    if data == encode("1"):
                        if isinstance(failure, Exception):
                            raise failure
                        return failure
                    return good
                builds[0].invoke.side_effect = invoke
                with self.assertRaisesRegex(ValueError, message):
                    list(live.all_pairs({"example"}))
                self.assertEqual(list(live.observed), ["0"])

    def test_reader_stops_submitting_on_a_known_failure_and_joins_an_unfinished_sibling(self):
        class ControlledReply(Future):
            def result(self):
                return super().result(timeout=0)

        items = [dict(id=str(i), group="G1", packages=["example"]) for i in range(3)]
        for sibling in (False, True):
            first, pending = ControlledReply(), ControlledReply()
            if not sibling:
                first.set_exception(ValueError("first failed"))
            submitted = []

            def submit(*args, data):
                submitted.append(data)
                if len(submitted) == 1:
                    return first
                first.set_exception(ValueError("first failed"))
                return pending

            def finish(jobs):
                self.assertEqual(jobs, [pending] if sibling else [])
                for job in jobs:
                    job.set_result(b"unused")

            with (
                self.subTest(sibling=sibling),
                patch.object(live, "inventory", return_value=items),
                patch.object(live, "regenerate", side_effect=lambda item, side: item["id"]),
                patch.object(live, "builds", [Mock()]),
                patch.object(live, "reader_pool", Mock(submit=submit)),
                patch.object(live, "wait", side_effect=finish),
            ):
                with self.assertRaisesRegex(ValueError, "first failed"):
                    list(live.all_pairs({"example"}))
                self.assertEqual(submitted, [encode("0"), encode("1")] if sibling else [encode("0")])
                self.assertEqual(pending.done(), sibling)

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
