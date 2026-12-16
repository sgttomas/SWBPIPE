"""Prove each comparison reads the native result and checks the response's revision."""
from io import BytesIO
from pathlib import Path
from queue import Queue
from types import SimpleNamespace
import unittest
from unittest.mock import Mock, patch
from contextlib import ExitStack

from product.reference.archive import encode
from . import numerical, replay, worker
from .expected import alternate
from .expected.runtime import Build


class NativeComparison(unittest.TestCase):
    def test_independent_reader_starts_before_join_and_every_report_is_required(self):
        reports = ({"details": {"annular": {}, "supplemental": {}, "suites": {"probe_digest": "same"}},
                    "response_digest": "same"}, {"requests": 3, "cases": 5, "values": 7})
        root, temp = Path("root"), Path("scratch")
        for change in ("none", "missing reader", "different population", "changed publication"):
            events = []

            def submit(task, tool, other):
                phase = tool.root.name
                events.append(("start", phase))
                self.assertIs(task, {"base": numerical.observe, "head": worker.observe,
                                     "reader": numerical.observe_reader}[phase])
                self.assertEqual(tool.bin, temp / (phase + "-build"))

                def result():
                    events.append(("join", phase))
                    if phase != "reader":
                        return reports
                    if change == "missing reader":
                        raise ValueError(change)
                    seen, count = reports
                    if change == "different population":
                        count = {**count, "values": 6}
                    if change == "changed publication":
                        seen = {**seen, "response_digest": "other"}
                    return seen, count, {"recorded": 3}

                return SimpleNamespace(result=result)

            with self.subTest(change=change), ExitStack() as stack:
                def stub(obj, name, **kwargs):
                    return stack.enter_context(patch.object(obj, name, **kwargs))
                pool = stub(numerical, "ProcessPoolExecutor")
                pool.return_value.__enter__.return_value.submit.side_effect = submit
                stub(numerical.extraction, "closing", return_value=False)
                stub(numerical.numbers, "introduced", return_value=False)
                stub(numerical.prepare, "export")
                stub(numerical.prepare, "compile_runner", side_effect=lambda _, output: output)
                desktop = stub(worker, "compile_app", return_value="desktop")
                stub(numerical.result_reader, "instrument", return_value=temp/"reader"/"trace")
                distinct = stub(numerical, "separate")
                assess = stub(numerical, "assess", return_value={})
                annular = stub(numerical.annular, "reconcile")
                supplemental = stub(numerical.supplemental, "reconcile")
                stub(numerical.straight, "run")
                stub(numerical.replay, "raw_refusals")
                stub(numerical.recovery, "compare")
                if change != "none":
                    error = {"missing reader": "missing reader", "different population": "reader population",
                             "changed publication": "solve response"}[change]
                    stack.enter_context(self.assertRaisesRegex(ValueError, error))
                answer = numerical.verify(root, temp, "base", "head", False, "fixed",
                                          through_worker=(False, True), read_results=True)
                self.assertEqual(answer["result_reader"], {"recorded": 3})
                self.assertEqual(events[:3], [("start", role) for role in ("base", "head", "reader")])
                self.assertCountEqual(events[3:], [("join", role) for role in ("base", "head", "reader")])
                self.assertEqual(pool.call_args.kwargs["max_tasks_per_child"], 1)
                self.assertEqual(pool.call_args.kwargs["mp_context"].get_start_method(), "spawn")
                desktop.assert_called_once_with(temp/"head", temp/"head-app")
                self.assertEqual(distinct.call_count, 2)
                for check in [annular, supplemental, assess]:
                    self.assertEqual(check.call_count, 2)

    def test_a_repeat_cannot_replace_a_different_request_or_solver_mode(self):
        sparse, dense = "sparse_interactive", "dense_scrutiny"
        rows = [
            dict(id="ordinary", group="G1", packages=[]),
            dict(id="dense", reason="dense only", packages=[]),
            dict(id="typed", reason="runner refusal", packages=[]),
            dict(id="audit", group="G2", packages=[worker.physics.NAME]),
        ]
        regular = {("ordinary", sparse), ("dense", dense), ("audit", sparse)}
        typed = {("typed", sparse), ("audit", dense), ("audit", sparse), ("typed", dense)}
        worker.check_entries(rows, regular, typed)
        for group, other in ((regular, typed), (typed, regular)):
            for item in group - {("typed", dense)}:
                limited = group - {item}
                sides = (limited, other) if group is regular else (other, limited)
                with self.assertRaisesRegex(ValueError, item[0]):
                    worker.check_entries(rows, *sides)

    def test_misbound_missing_and_duplicate_outputs_fail(self):
        programs = worker.Executables(Path("app"), Path("host"), Path("typed"))
        for answer in (b"", b"10 wrong", b"0 old", b"2 future"):
            with self.subTest(answer=answer), patch.object(worker.subprocess, "Popen") as start:
                process = start.return_value
                process.stdout = BytesIO(b"SWBPIPE_OBSERVATION " + answer + b"\n")
                process.stdin = BytesIO()
                process.wait.return_value = 0
                host = worker.Host(programs, False)
                with self.assertRaisesRegex(ValueError, "revision 1"):
                    host.solve(b'{"v":1.2e30}', "dense_scrutiny")
                self.assertEqual(process.stdin.getvalue(), b'[1,"dense_scrutiny",{"v":1.2e30}]\n')
                host.close()
        with patch.object(worker.subprocess, "Popen") as start:
            process = start.return_value
            process.stdout = BytesIO(b"SWBPIPE_OBSERVATION 1 ok\n" * 2)
            process.stdin = BytesIO()
            process.wait.return_value = 0
            host = worker.Host(programs, True)
            self.assertEqual(host.solve(b'{}', "sparse_interactive"), b"ok")
            with self.assertRaisesRegex(ValueError, "extra native"):
                host.close()

    def test_both_solve_entries_check_the_actual_worker_bytes(self):
        for command in ("typed", "value"):
            with self.subTest(command=command), patch.object(Build, "invoke", return_value=b"direct"):
                hosts = Mock()
                target = hosts.typed if command == "typed" else hosts
                entry = worker.Native(None, None, False, hosts)
                target.solve.return_value = b"other"
                with self.assertRaisesRegex(ValueError, "changed"):
                    entry.invoke(command, "dense_scrutiny", data=b'{}')
                target.solve.assert_called_once_with(b"{}", "dense_scrutiny")
                target.solve.return_value = b"direct"
                self.assertEqual(entry.invoke(command, data=b'{}'), b"direct")
                self.assertEqual(entry.invoke("units", data=b'{}'), b"direct")
                self.assertEqual(target.solve.call_count, 2)

    def test_a_missing_result_or_a_changed_support_state_fails_in_both_modes(self):
        hosts = object.__new__(worker.Workers)
        hosts.available = Queue()
        host = Mock()
        hosts.available.put(host)
        original = {"support": "lifted", "uy": 1.2}
        entry = worker.Recorded(None, None, False, hosts)
        native = worker.Native(None, None, False, hosts)
        model = {"id": "model"}
        body = {"solve": {"preview_model": model}}
        item = {"reason": "dense only", "request": model}
        with (patch.object(replay.Build, "command", return_value=(0, {"mechanics_envelope": original})),
              patch.object(Build, "runner_solve", return_value=original)):
            for observed in ({"support": "lifted"}, {**original, "support": "engaged"}, original):
                host.solve.return_value = encode([{}, {"Ok": observed}])
                for call, mode in ((lambda: entry.command("solve", body), "sparse_interactive"),
                                   (lambda: alternate.replay(item, native, "dense_scrutiny", {}), "dense_scrutiny")):
                    if observed != original:
                        with self.assertRaisesRegex(ValueError, "changed"):
                            call()
                    else:
                        self.assertIn(observed["support"], str(call()))
                    host.solve.assert_called_with(encode(model), mode)
                    self.assertEqual(hosts.available.qsize(), 1)

    def test_partial_activation_or_a_lost_worker_cannot_fall_back(self):
        with (patch.object(numerical.structure, "source"),
              patch.object(numerical.structure, "parse") as parse):
            for planned in (True, False):
                parts = {name: SimpleNamespace(planned=planned) for name in ("MOD-18", "MOD-19")}
                parse.return_value = parts, {}
                self.assertEqual(numerical.worker_build(None, "tip"), not planned)
                parts["MOD-18"].planned = not planned
                with self.assertRaisesRegex(ValueError, "incomplete application"):
                    numerical.worker_build(None, "tip")
        with (patch.object(numerical.extraction, "closing", return_value=True),
              self.assertRaisesRegex(ValueError, "lost at head")):
            numerical.verify(None, None, "old", "new", False, None, through_worker=(True, False))
