"""Check revision binding, comparison coverage and application failures across hosted jobs."""
from concurrent.futures import Future, ThreadPoolExecutor
from contextlib import ExitStack
from copy import deepcopy
from decimal import Decimal
from fractions import Fraction
from pathlib import Path
from tempfile import TemporaryDirectory
import unittest
from unittest.mock import Mock, call, patch

from tools.software_workflow import numerical_outputs
from . import numerical, worker


def result(side):
    return ({"response_digest": side, "cases": [{"value": -3.5, "unit": "mm"}],
             "details": {"annular": {}, "supplemental": {}, "suites": {"probe_digest": "original"}}},
            {"requests": 3, "cases": 5, "values": 7})


class HostedObservers(unittest.TestCase):
    def test_exact_values_cannot_alias_rounded_or_textual_answers(self):
        def digest(number):
            report, recorded = result("base")
            report["cases"][0]["value"] = number
            return numerical.fingerprint("a", "b", "base", (report, recorded), "census")

        exact = Fraction(2**55 + 1, 2**55)
        self.assertEqual(float(exact), 1.0)
        values = [exact, Fraction(1), float(exact), 1, True, "1", str(exact), Decimal(1),
                  ["fraction", exact.numerator, exact.denominator], -0.0, 0.0]
        with patch.object(numerical, "observation"):
            self.assertEqual(len(set(map(digest, values))), len(values))
            self.assertEqual(digest(exact), digest(Fraction(exact.numerator * 2, exact.denominator * 2)))
            self.assertEqual(digest({"a":1, "b":2}), digest({"b":2, "a":1}))
            self.assertNotEqual(digest([1,2]), digest([2,1]))
            for invalid in (float("inf"), float("nan"), Decimal("-Infinity"), Decimal("NaN")):
                with self.assertRaises(ValueError):
                    digest(invalid)
            with self.assertRaises(TypeError):
                digest(object())

    def test_comparison_uses_the_worker_route_for_transfer_and_matches_the_clean_results_by_side(self):
        for route in [(False, False), (False, True), (True, True)]:
            for move in (False, True):
                with self.subTest(route=route, move=move), ExitStack() as stack:
                    root, folder = Path("repo"), Path("work")
                    clean = {}
                    checks = {side: Mock() for side in ("base", "head", "reader")}
                    for side in ("base", "head"):
                        checks[side].result.return_value = result(side)
                    checks["reader"].result.return_value = "instrumented"
                    tools = [numerical.Build(folder / side, folder / (side + "-build"), False)
                             for side in ("base", "head")]

                    def stub(owner, name, value=None):
                        return stack.enter_context(patch.object(owner, name, return_value=value))

                    stub(numerical.extraction, "closing", move)
                    stub(numerical.numbers, "introduced", False)
                    stub(numerical.record_move, "audit")
                    stub(numerical.generate, "generate", "verified")
                    stub(numerical, "compile_pair", tools)
                    start = stub(numerical, "start_checks", checks)
                    extracted = {"cases": 7, "requests": 4, "values": 8}
                    compare = stub(numerical.extraction, "compare", extracted)
                    stub(numerical, "observation")
                    assess = stub(numerical, "assess", {})
                    publications = stub(numerical, "check_publications")
                    refusals = stub(numerical.replay, "raw_refusals")
                    recovery = stub(numerical.recovery, "compare")
                    annular = stub(numerical.annular, "reconcile")
                    extra = stub(numerical.supplemental, "reconcile")
                    straight = stub(numerical.straight, "run")
                    reader = stub(numerical, "verify_reader")
                    outcome = numerical.verify(root, folder, "a", "b", False, "census", through_worker=route,
                                               read_results=True, clean_reports=clean)
                    self.assertTrue(start.call_args.kwargs["clean_only"])
                    self.assertEqual(start.call_args.kwargs["through_worker"], route)
                    transfer = move or route == (False, True)
                    base, head = result("base")[0], result("head")[0]
                    assess.assert_called_once_with(base, head, "census", transfer=transfer)
                    for check in (publications, refusals, recovery):
                        self.assertEqual(check.call_count, int(transfer))
                    self.assertEqual(compare.call_count, int(move))
                    for check in (annular, extra):
                        check.assert_called_once_with({}, {}, transfer)
                    straight.assert_called_once()
                    reader.assert_called_once_with("instrumented", head, outcome["recorded"], "census")
                    self.assertEqual(outcome["recorded"], extracted if move else result("head")[1])
                    for side, required in zip(("base", "head"), route, strict=True):
                        digest = numerical.fingerprint("a", "b", side, result(side), "census")
                        self.assertEqual(clean[side], digest if required else numerical_outputs.NO_WORKER)

    def test_every_input_to_the_comparison_matters_to_the_match(self):
        def digest(reading, base="a", head="b", side="base"):
            return numerical.fingerprint(base, head, side, reading, "census")

        reading = result("base")
        with patch.object(numerical, "observation") as check:
            original = digest(reading)
            check.assert_called_once_with(reading[0], "census")
            self.assertEqual(original, digest(deepcopy(reading)))
            for key in ("base", "head", "side"):
                self.assertNotEqual(original, digest(reading, **{key:"different"}))
            for path, value in [
                ((0,"cases",0,"value"), -3.5000000000000004),
                ((0,"cases",0,"unit"), "m"),
                ((0,"details","suites","probe_digest"), "other"),
                ((0,"response_digest"), "other"),
                ((1,"requests"), 2), ((1,"cases"), 4), ((1,"values"), 6),
            ]:
                edited = deepcopy(reading)
                item = edited
                for key in path[:-1]:
                    item = item[key]
                item[path[-1]] = value
                self.assertNotEqual(original, digest(edited), path)
            with self.assertRaisesRegex(ValueError, "missing recorded"):
                digest((reading[0], None))
            for category in ("requests", "cases", "values"):
                for invalid in (None, True, 0, -1, 1.5):
                    with self.assertRaisesRegex(ValueError, "missing recorded"):
                        digest((reading[0], {**reading[1], category:invalid}))
            check.side_effect = ValueError("incomplete reference")
            with self.assertRaisesRegex(ValueError, "incomplete reference"):
                digest(reading)

    def test_the_clean_job_retains_its_reader_and_repeats_the_same_recorded_groups(self):
        for route in [(False, False), (False, True), (True, True)]:
            for move in (False, True):
                with self.subTest(route=route, move=move), ExitStack() as stack:
                    root, folder = Path("repo"), Path("work")
                    tools = [numerical.Build(folder / key, folder / (key + "-build"), False)
                             for key in ("base","head")]
                    submitted = []

                    def submit(task, tool, parameter, inputs):
                        submitted.append((task, tool, parameter, inputs))
                        return Future()

                    compiler = stack.enter_context(ThreadPoolExecutor(max_workers=2))
                    pool = Mock(submit=submit)
                    reader = numerical.Build(folder / "reader", folder / "reader-build", False)
                    trace = folder / "trace"
                    compile_reader = stack.enter_context(patch.object(numerical, "compile_reader", return_value=(reader, trace)))
                    app = stack.enter_context(patch.object(worker, "compile_app"))
                    checks = numerical.start_checks(compiler, pool, root, folder, "b", tools, "verified",
                        through_worker=route, read_results=True, records_move=move, clean_only=True)
                    app.assert_not_called()
                    compile_reader.assert_called_once_with(root, folder, "b", tools[1])
                    self.assertEqual(set(checks), {"base","head","reader"})
                    self.assertEqual(submitted, [(numerical.observe, tools[0], route[0], "verified"),
                        (numerical.observe, tools[1], route[1] or not move, "verified"),
                        (numerical.observe_reader, reader, trace, "verified")])

    def test_neither_application_job_starts_if_the_worker_was_removed(self):
        for side in ("base", "head"):
            with (self.subTest(side=side), patch.object(numerical, "worker_build", side_effect=[True, False]),
                  patch.object(numerical.generate, "generate") as generate,
                  patch.object(numerical.prepare, "export", side_effect=AssertionError("unexpected export")) as export):
                with self.assertRaisesRegex(ValueError, "solve process lost at head"):
                    numerical.application(Path("root"), Path("work"), "a", "b", side, "census")
                export.assert_not_called()
                generate.assert_not_called()

    def test_the_application_job_uses_its_own_release_and_propagates_every_failure(self):
        root = Path("repository")
        for side, revision in [("base","a"),("head","b")]:
            for fault in ("none", "inputs", "runner", "application", "binding", "observe", "planned"):
                with self.subTest(side=side, fault=fault), ExitStack() as stack:
                    folder = Path(stack.enter_context(TemporaryDirectory()))
                    source, target = folder / side, folder / (side + "-app")
                    profile = folder / (side + "-build") / "release"
                    programs = object()
                    operations = []

                    def stub(owner, name, step, value):
                        def execute(*args, **kwargs):
                            operations.append(step)
                            if fault == step:
                                raise ValueError("broken " + step)
                            return value
                        return stack.enter_context(patch.object(owner, name, side_effect=execute))

                    planned = stub(numerical, "worker_build", "route", fault != "planned")
                    exported = stub(numerical.prepare, "export", "export", None)
                    built = stub(numerical.prepare, "compile_runner", "runner", profile)
                    stub(numerical.generate, "generate", "inputs", folder / "large")
                    app = stub(worker, "compile_app", "application", programs)
                    binding = stub(worker, "check_programs", "binding", None)
                    stub(numerical, "observation", "validate", None)
                    pool = stack.enter_context(patch.object(numerical, "ProcessPoolExecutor"))
                    submit = pool.return_value.__enter__.return_value.submit
                    response = result(side)
                    stub(submit.return_value, "result", "observe", response)

                    def run():
                        return numerical.application(root, folder, "a", "b", side, "census")

                    if fault == "planned":
                        self.assertEqual(run(), numerical_outputs.NO_WORKER)
                        self.assertEqual(operations, ["route", "route"])
                        continue
                    if fault != "none":
                        with self.assertRaisesRegex(ValueError, "broken " + fault):
                            run()
                        self.assertNotIn("validate", operations)
                        if fault in ("runner","inputs"):
                            app.assert_not_called()
                        if fault != "observe":
                            submit.assert_not_called()
                        continue
                    self.assertEqual(run(), numerical.fingerprint("a", "b", side, response, "census"))
                    self.assertEqual(planned.call_args_list, [call(root,"a"), call(root,"b")])
                    exported.assert_called_once_with(root, revision, source)
                    self.assertEqual(built.call_args.args, (source, folder / (side + "-build")))
                    app.assert_called_once_with(source, target)
                    binding.assert_called_once_with(programs, target, set())
                    self.assertEqual(pool.call_args.kwargs["mp_context"].get_start_method(), "spawn")
                    self.assertEqual(pool.call_args.kwargs["max_tasks_per_child"], 1)
                    submit.assert_called_once_with(worker.observe,
                                                   numerical.Build(source, profile, False, revision=(root, revision)),
                                                   programs, folder / "large")
