"""Prove each comparison reads the native result and checks the response's revision."""
from collections import Counter
from concurrent.futures import Future, ThreadPoolExecutor
from contextlib import ExitStack, redirect_stderr, redirect_stdout
from io import BytesIO, StringIO, TextIOWrapper
import os
from pathlib import Path
from queue import Empty, Queue
import signal
import subprocess
import sys
from tempfile import TemporaryDirectory
from threading import Barrier, Event
from types import SimpleNamespace
import unittest
from unittest.mock import Mock, call, patch

from product.reference.archive import encode
from . import numerical, product_source, replay, worker
from .expected import alternate, generate, live, robustness
from .expected.runtime import Build


def binaries(target):
    release = target / "release"
    release.mkdir(parents=True)
    files = [release / name for name in ("swbpipe-app", "host", "typed")]
    for file in files:
        file.write_bytes(b"built")
    return worker.Executables(*files)


class NativeComparison(unittest.TestCase):
    def test_independent_reader_starts_before_join_and_every_report_is_required(self):
        reports = {role: {"details": {"annular": {"origin": role}, "supplemental": {"origin": role},
                                     "suites": {"probe_digest": "same"}}, "response_digest": "same"}
                   for role in ("base", "head", "reader")}
        population = {"requests": 3, "cases": 5, "values": 7}
        root = Path("root")
        for change in ("none", "not selected", "head ready", "base ready", "missing reader", "different population",
                       "changed publication", "changed transfer", "shared binary"):
            selected = change != "not selected"
            transfer = change not in ("head ready", "base ready", "shared binary")
            events = []
            temp = Path(self.enterContext(TemporaryDirectory()))
            if change == "shared binary":
                (temp / "common").touch()
            applications = {}
            observed = {role: Event() for role in reports}

            def submit(task, tool, other, models=None):
                self.assertEqual(models, temp / "inputs" / "large")
                phase = tool.root.name
                events.append(("start", phase))
                self.assertIs(task, {"base": numerical.observe if transfer else worker.observe, "head": worker.observe,
                                     "reader": numerical.observe_reader}[phase])
                self.assertEqual(tool.bin, temp / (phase + "-build"))
                if task is worker.observe:
                    self.assertIs(other, applications[phase])
                elif task is numerical.observe_reader:
                    self.assertEqual(other, temp / "reader" / "trace")
                else:
                    self.assertIs(other, False)
                observed[phase].set()

                def result():
                    events.append(("join", phase))
                    if change == "changed transfer" and phase == "base":
                        return {**reports[phase], "response_digest": "different"}, None
                    if phase != "reader":
                        return reports[phase], population if phase == "head" else None
                    if change == "missing reader":
                        raise ValueError(change)
                    seen, count = reports[phase], population
                    if change == "different population":
                        count = {**count, "values": 6}
                    if change == "changed publication":
                        seen = {**seen, "response_digest": "other"}
                    return seen, count, {"recorded": 3}

                return SimpleNamespace(result=result)

            with self.subTest(change=change), ExitStack() as stack:
                def stub(obj, name, **kwargs):
                    return stack.enter_context(patch.object(obj, name, **kwargs))

                head_ready = Event()

                def runner(source, target, *, jobs=None):
                    if source == temp / "base":
                        self.assertTrue(head_ready.wait(5))
                    if source == temp / "head":
                        head_ready.set()
                    return target

                def application(source, target):
                    if selected and change in ("none", "head ready", "base ready"):
                        slow = "base" if change == "head ready" else "head"
                        if source.name == slow:
                            self.assertTrue(observed["reader"].wait(5))
                            self.assertTrue(observed["head" if slow == "base" else "base"].is_set())
                    applications[source.name] = binaries(target)
                    if change == "shared binary":
                        host = applications[source.name].host
                        host.unlink()
                        host.hardlink_to(temp / "common")
                    return applications[source.name]

                threads = stub(numerical, "ThreadPoolExecutor", wraps=ThreadPoolExecutor)
                generated = stub(generate, "generate", return_value=temp / "inputs" / "large")
                pool = stub(numerical, "ProcessPoolExecutor")
                pool.return_value.__enter__.return_value.submit.side_effect = submit
                stub(numerical.extraction, "closing", return_value=False)
                stub(numerical.numbers, "introduced", return_value=False)
                export = stub(numerical.prepare, "export")
                stub(numerical.prepare, "compile_runner", side_effect=runner)
                desktop = stub(worker, "compile_app", side_effect=application)
                instrument = stub(numerical.result_reader, "instrument", return_value=temp/"reader"/"trace")
                distinct = stub(numerical, "separate")
                assess = stub(numerical, "assess", return_value={})
                annular = stub(numerical.annular, "reconcile")
                supplemental = stub(numerical.supplemental, "reconcile")
                stub(numerical.straight, "run")
                refusals = stub(numerical.replay, "raw_refusals")
                recovery = stub(numerical.recovery, "compare")
                def run():
                    return numerical.verify(root, temp, "old", "new", False, "fixed",
                                            through_worker=(not transfer, True), read_results=selected)
                if change not in ("none", "not selected", "head ready", "base ready"):
                    error = {"missing reader": "missing reader", "different population": "reader population",
                             "changed publication": "solve response", "changed transfer": "solve response",
                             "shared binary": "shared worker executable"}[change]
                    with self.assertRaisesRegex(ValueError, error):
                        run()
                    if change in ("missing reader", "shared binary"):
                        assess.assert_not_called()
                    continue
                answer = run()
                roles = ["base", "head"] + (["reader"] if selected else [])
                self.assertCountEqual(events[:len(roles)], [("start", role) for role in roles])
                self.assertCountEqual(events[len(roles):], [("join", role) for role in roles])
                self.assertCountEqual(threads.call_args_list, [call(max_workers=2), call(max_workers=1)])
                self.assertEqual(pool.call_args.kwargs["max_workers"], len(roles))
                generated.assert_called_once_with(temp / "inputs")
                self.assertEqual(pool.call_args.kwargs["max_tasks_per_child"], 1)
                self.assertEqual(pool.call_args.kwargs["mp_context"].get_start_method(), "spawn")
                programs = ["head"] if transfer else ["base", "head"]
                self.assertCountEqual(desktop.call_args_list,
                                      [call(temp/role, temp/(role + "-app")) for role in programs])
                self.assertEqual(assess.call_args_list[0], call(reports["base"], reports["head"], "fixed", transfer=transfer))
                for check in [refusals, recovery]:
                    if transfer:
                        check.assert_called_once()
                        self.assertEqual([tool.root for tool in check.call_args.args[0]], [temp/"base", temp/"head"])
                    else:
                        check.assert_not_called()
                self.assertEqual([call.args for call in export.call_args_list],
                                 [(root, "old" if role == "base" else "new", temp/role) for role in roles])
                self.assertEqual([tuple(tool.root.name for tool in call.args) for call in distinct.call_args_list],
                                 list(zip(roles, roles[1:])))
                if selected:
                    instrument.assert_called_once_with(temp/"reader")
                    self.assertEqual(answer["result_reader"], {"recorded": 3})
                    assess.assert_called_with(reports["head"], reports["reader"], "fixed", transfer=True)
                    for check in [annular, supplemental]:
                        check.assert_called_with({"origin": "head"}, {"origin": "reader"}, True)
                else:
                    instrument.assert_not_called()
                    self.assertNotIn("result_reader", answer)
                for check in [annular, supplemental, assess]:
                    self.assertEqual(check.call_count, len(roles)-1)

    def test_worker_bytes_are_bound_before_host_start_and_checked_between_calls(self):
        for name in ("desktop", "host", "typed"):
            with self.subTest(name=name), TemporaryDirectory() as temp, patch.object(worker.subprocess, "Popen") as start:
                programs = binaries(Path(temp))
                binary = getattr(programs, name)
                proc = start.return_value
                proc.stdout = BytesIO(b"SWBPIPE_OBSERVATION 1 ok\n")
                proc.stdin = BytesIO()
                proc.wait.return_value = 0
                host = worker.Host(programs, False)
                with patch.object(product_source, "sha256", side_effect=AssertionError("unchanged bytes reread")):
                    self.assertEqual(host.solve(b"{}", "sparse_interactive"), b"ok")
                info = binary.stat()
                binary.write_bytes(b"other")
                os.utime(binary, ns=(info.st_atime_ns, info.st_mtime_ns))
                with self.assertRaisesRegex(ValueError, "changed worker binary"):
                    host.solve(b"{}", "dense_scrutiny")
                host.close()
                with self.assertRaisesRegex(ValueError, "changed worker binary"):
                    worker.Host(programs, True)
                start.assert_called_once()

    def test_each_worker_program_must_come_from_its_own_release_target(self):
        with TemporaryDirectory() as temp:
            base, head = Path(temp) / "base-app", Path(temp) / "head-app"
            first, second = binaries(base), binaries(head)
            used = set()
            worker.check_programs(first, base, used)
            with self.assertRaisesRegex(ValueError, "outside"):
                worker.check_programs(first, head, set())
            (head / "other").touch()
            for outside in (head / "other", head / "release" / ".." / "other"):
                misplaced = worker.Executables(outside, second.host, second.typed)
                with self.assertRaisesRegex(ValueError, "outside"):
                    worker.check_programs(misplaced, head, set())
            for name in ("desktop", "host", "typed"):
                file = getattr(second, name)
                file.unlink()
                with self.assertRaisesRegex(ValueError, "missing"):
                    worker.check_programs(second, head, set())
                file.mkdir()
                with self.assertRaisesRegex(ValueError, "missing"):
                    worker.check_programs(second, head, set())
                file.rmdir()
                file.hardlink_to(getattr(first, name))
                with self.assertRaisesRegex(ValueError, "shared"):
                    worker.check_programs(second, head, used.copy())
                file.unlink()
                file.touch()
            worker.check_programs(second, head, used)

    def test_finished_failures_stop_observation_and_reuse_of_a_build_slot(self):
        for together in (True, False):
            with self.subTest(together=together):
                base, head = Future(), Future()
                compiler = Mock()
                compiler.submit.side_effect = [base, head, Future()]
                jobs = [("base", worker.compile_app), ("head", worker.compile_app),
                        ("reader", numerical.compile_reader)]

                def finish(active, *, return_when):
                    if not base.done():
                        base.set_result("base program")
                        if together:
                            head.set_exception(ValueError("failed head"))
                    # Why: Visit success first to detect dispatch before the entire batch is checked.
                    return [job for job in active if job.done()], {job for job in active if not job.done()}

                with patch.object(numerical, "wait", side_effect=finish):
                    builds = numerical.completed_builds(compiler, jobs)
                    if not together:
                        self.assertEqual(next(builds), ("base", "base program"))
                        head.set_exception(ValueError("failed head"))
                    with self.assertRaisesRegex(ValueError, "failed head"):
                        next(builds)
                self.assertEqual(compiler.submit.call_count, 2)

    def test_each_pair_of_release_builds_can_overlap_and_no_failed_build_can_be_credited(self):
        root = Path("root")
        for failure in ("base-build", "head-build", "base-app", "head-app", "reader-build", "transfer-reader"):
            with self.subTest(failure=failure), ExitStack() as stack:
                temp = Path(stack.enter_context(TemporaryDirectory()))
                runners, applications = Barrier(2, timeout=5), Barrier(2, timeout=5)
                transfer = failure == "transfer-reader"
                failed = Event()

                class TracedExecutor(ThreadPoolExecutor):
                    def submit(self, *args, **kwargs):
                        result = super().submit(*args, **kwargs)
                        result.add_done_callback(lambda f: failed.set() if f.exception() else None)
                        return result

                def build(source, destination, *, jobs=None):
                    application = destination.name.endswith("-app")
                    if application or (transfer and source.name == "reader"):
                        applications.wait()
                    elif source.name != "reader":
                        runners.wait()
                    if destination.name == failure or (transfer and source.name == "reader"):
                        raise ValueError(f"failed {failure}")
                    if application:
                        if failure.endswith("-app") or transfer:
                            self.assertTrue(failed.wait(5))
                        return binaries(destination)
                    return destination

                def stub(obj, name, **kwargs):
                    return stack.enter_context(patch.object(obj, name, **kwargs))

                stub(numerical.prepare, "export")
                stub(numerical, "ThreadPoolExecutor", new=TracedExecutor)
                stub(numerical.prepare, "compile_runner", side_effect=build)
                stub(worker, "compile_app", side_effect=build)
                stub(generate, "generate", return_value=temp / "inputs" / "large")
                stub(numerical.extraction, "closing", return_value=False)
                stub(numerical.numbers, "introduced", return_value=False)
                stub(numerical, "separate")
                instrument = stub(numerical.result_reader, "instrument", return_value=temp / "reader" / "trace")
                pool = stub(numerical, "ProcessPoolExecutor")
                submit = pool.return_value.__enter__.return_value.submit
                assess = stub(numerical, "assess")
                with self.assertRaisesRegex(ValueError, f"failed {failure}"):
                    numerical.verify(root, temp, "old", "new", False, "fixed",
                                     through_worker=(not transfer, True), read_results=True)
                assess.assert_not_called()
                if failure not in ("reader-build", "transfer-reader"):
                    instrument.assert_not_called()
                    submit.assert_not_called()
                if transfer:
                    self.assertEqual([c.args[1].root.name for c in submit.call_args_list], ["base"])

    def test_the_two_runner_builds_leave_a_processor_for_the_input_generator(self):
        prepare = numerical.prepare
        with (TemporaryDirectory() as scratch,
              patch.object(prepare, "export"), patch.object(prepare, "check_bindings"),
              patch.object(prepare, "probes"), patch.object(numerical, "separate"),
              patch.object(prepare.product_source, "bind"), patch.object(prepare.subprocess, "run") as cargo,
              ThreadPoolExecutor(max_workers=2) as compiler):
            for index, (cpus, setting, jobs) in enumerate([
                (None, None, 1), (1, None, 1), (3, None, 1), (4, None, 1),
                (5, None, 2), (8, None, 3), (8, "2", None),
            ]):
                folder = Path(scratch) / str(index)
                folder.mkdir()
                cargo.reset_mock()
                with (self.subTest(cpus=cpus, setting=setting), patch.dict(os.environ),
                      patch.object(os, "process_cpu_count", return_value=cpus)):
                    os.environ.pop("CARGO_BUILD_JOBS", None)
                    if setting:
                        os.environ["CARGO_BUILD_JOBS"] = setting
                    numerical.compile_pair(compiler, Path("root"), folder, "old", "new")
                    expected = []
                    for role in ("base", "head"):
                        args = ["cargo", "build", "--locked", "--release", "--manifest-path",
                                folder / role / "product/runner/Cargo.toml", "--target-dir", folder / (role + "-build")]
                        if jobs is not None:
                            args.extend(["--jobs", str(jobs)])
                        expected.append(call(args, cwd=folder / role, check=True))
                    self.assertCountEqual(cargo.call_args_list, expected)

    def test_generation_overlaps_builds_and_its_failure_stops_the_comparison(self):
        barrier = Barrier(2, timeout=5)

        def generate_inputs(destination):
            barrier.wait()
            raise ValueError("incomplete generated inputs")

        def build(source, destination, *, jobs=None):
            if source.name == "base":
                barrier.wait()
            return destination

        with (patch.object(numerical.extraction, "closing", return_value=False),
              patch.object(numerical.numbers, "introduced", return_value=False),
              patch.object(numerical.prepare, "export"),
              patch.object(numerical.prepare, "compile_runner", side_effect=build),
              patch.object(worker, "compile_app") as applications,
              patch.object(numerical, "compile_reader") as reader,
              patch.object(numerical, "separate"),
              patch.object(generate, "generate", side_effect=generate_inputs),
              patch.object(numerical, "ProcessPoolExecutor") as observations,
              self.assertRaisesRegex(ValueError, "incomplete generated inputs")):
            numerical.verify(Path("repo"), Path("work"), "base", "head", False, "census",
                             through_worker=(True, True), read_results=True)
        applications.assert_not_called()
        reader.assert_not_called()
        observations.assert_not_called()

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

    def test_the_session_route_is_checked_separately_from_result_bytes(self):
        programs = binaries(Path(self.enterContext(TemporaryDirectory())))
        for typed, route, allowed in [
            (False, "session", True), (False, "reopened", True), (False, "refusal", True), (True, "typed", True),
            (True, "reopened", False),
            (True, "session", False), (False, "typed", False), (False, "other", False),
        ]:
            with self.subTest(route=route, typed=typed), patch.object(worker.subprocess, "Popen") as start:
                proc = start.return_value
                proc.stdout = BytesIO(f"SWBPIPE_OBSERVATION 1 {route}\t".encode() + b'{"v":-0.0}\n')
                proc.stdin = BytesIO()
                proc.wait.return_value = 0
                host = worker.Host(programs, typed)
                if allowed:
                    self.assertEqual(host.solve(b"{}", "sparse_interactive"), b'{"v":-0.0}')
                    self.assertEqual(host.routes, {route: 1})
                else:
                    with self.assertRaisesRegex(ValueError, "invalid worker route"):
                        host.solve(b"{}", "sparse_interactive")
                    self.assertFalse(host.routes)
                host.close()

    def test_only_reopened_project_rows_can_answer_a_project_call(self):
        programs = binaries(Path(self.enterContext(TemporaryDirectory())))
        for route in (b"", b"session", b"reopened", b"refusal", b"typed", b"project"):
            with self.subTest(route=route), patch.object(worker.subprocess, "Popen") as start:
                proc = start.return_value
                proc.stdout = BytesIO(b"SWBPIPE_OBSERVATION 1 " + (route + b"\t" if route else b"") + b"{}\n")
                proc.stdin = BytesIO()
                proc.wait.return_value = 0
                host = worker.Host(programs, False)
                host.project = True
                if route == b"project":
                    self.assertEqual(host.solve(b"{}", "sparse_interactive"), b"{}")
                    self.assertEqual(host.routes, {"project": 1})
                else:
                    with self.assertRaisesRegex(ValueError, "missing project readback"):
                        host.solve(b"{}", "sparse_interactive")
                    self.assertFalse(host.observed)
                self.assertEqual(proc.stdin.getvalue(), b'project\t[1,"sparse_interactive",{}]\n')
                host.close()

    def test_bound_project_replay_checks_each_input_and_requires_the_control_receipt(self):
        programs = binaries(Path(self.enterContext(TemporaryDirectory())))
        items = [i for i in worker.inventory() if i["id"] == worker.PROJECT_CONTROL
                 or i["id"].startswith(("a0258ae800fc", "ccedc38c5c52"))]
        control, second, third = sorted(items, key=lambda i: i["id"])
        self.assertEqual(control["id"], worker.PROJECT_CONTROL)
        tool = Build(Path("head"), Path("bin"), False)

        def observe(requests, receipt=b"project-check"):
            def play(build, metadata, jobs):
                for item in requests:
                    build.workers.regular[0].solve(encode(item["request"]), "sparse_interactive")
                return {"requests": 2}

            with (patch.object(worker.subprocess, "Popen") as start,
                  patch.object(worker, "inventory", return_value=[control, second]),
                  patch.object(product_source, "verify", return_value=()),
                  patch.object(replay, "recorded", side_effect=play)):
                proc = start.return_value
                proc.stdin = BytesIO()
                proc.stdout = BytesIO(b"".join(
                    b"SWBPIPE_OBSERVATION %d %s\t{}\n" % (i, receipt if item is control else b"project")
                    for i, item in enumerate(requests, 1)))
                proc.wait.return_value = 0
                host = worker.Host(programs, False)
                try:
                    _, routes, projects = worker.recorded_sessions(tool, Mock(regular=[host]))
                    self.assertTrue(projects)
                    self.assertEqual(routes, {"project": 2})
                    self.assertTrue(proc.stdin.getvalue().startswith(b"project-check\t"))
                finally:
                    host.close()

        observe([control, second])
        for inputs in ([control], [control, control], [control, third], [control, second, second]):
            with self.assertRaisesRegex(ValueError, "bound project request"):
                observe(inputs)
        with self.assertRaisesRegex(ValueError, "missing project readback"):
            observe([control], receipt=b"project")
        for bound in (Counter(project=1), Counter(reopened=2), Counter(project=1, reopened=1)):
            with self.assertRaisesRegex(ValueError, "project route evidence"):
                worker.session_report("head", {"requests": 2}, bound, Counter(project=2),
                                      reopens=True, projects=True)

    def test_a_route_without_a_payload_cannot_become_an_untagged_reply(self):
        programs = binaries(Path(self.enterContext(TemporaryDirectory())))
        for typed, route in [(False, b"session"), (False, b"reopened"), (False, b"refusal"), (True, b"typed")]:
            for ending in (b"\t\n", b"\t \r\n"):
                with self.subTest(route=route, ending=ending), patch.object(worker.subprocess, "Popen") as start:
                    proc = start.return_value
                    proc.stdout = BytesIO(b"SWBPIPE_OBSERVATION 1 " + route + ending)
                    proc.stdin = BytesIO()
                    proc.wait.return_value = 0
                    host = worker.Host(programs, typed)
                    with self.assertRaisesRegex(ValueError, "invalid worker route"):
                        host.solve(b"{}", "sparse_interactive")
                    self.assertFalse(host.routes)
                    host.close()

    def test_an_untagged_reply_has_no_session_or_reopen_evidence(self):
        programs = binaries(Path(self.enterContext(TemporaryDirectory())))
        with patch.object(worker.subprocess, "Popen") as start:
            proc = start.return_value
            proc.stdout = BytesIO(b'SWBPIPE_OBSERVATION 1 {"v":-0.0}\n')
            proc.stdin = BytesIO()
            proc.wait.return_value = 0
            host = worker.Host(programs, False)
            self.assertEqual(host.solve(b"{}", "sparse_interactive"), b'{"v":-0.0}')
            self.assertEqual(host.routes, {"legacy": 1})
            host.close()

    def test_a_direct_or_untagged_recorded_request_cannot_count_as_a_session_solve(self):
        recorded = dict(requests=2, cases=5)
        clean = Counter(session=2)
        total = Counter(session=6, refusal=3, typed=8)
        with TemporaryDirectory() as path, redirect_stdout(StringIO()) as output:
            summary = Path(path) / "summary"
            with patch.dict(os.environ, GITHUB_STEP_SUMMARY=str(summary)):
                worker.session_report("base", recorded, Counter(legacy=2), Counter(legacy=4), reopens=False)
                self.assertFalse(summary.exists())
                for route in [Counter(legacy=2), Counter(session=1, refusal=1), Counter(session=1, typed=1),
                              Counter(session=1), Counter(session=3)]:
                    with self.assertRaisesRegex(ValueError, "outside the required session route"):
                        worker.session_report("head", recorded, route, total, reopens=False)
                with self.assertRaisesRegex(ValueError, "mixed"):
                    worker.session_report("base", recorded, Counter(legacy=2), total, reopens=False)
                with self.assertRaisesRegex(ValueError, "missing application"):
                    worker.session_report("head", recorded, clean, Counter(session=1), reopens=False)
                self.assertFalse(summary.exists())
                worker.session_report("head", recorded, clean, total, reopens=False)
            self.assertEqual(output.getvalue().strip(), summary.read_text().strip())
            self.assertIn("all 2 recorded requests (5 cases)", summary.read_text())
            self.assertIn("4 in sessions without a file round trip, 3 direct input refusals and 8 at the typed entry",
                          summary.read_text())

    def test_an_in_memory_or_refused_recorded_input_cannot_replace_a_file_round_trip(self):
        recorded = dict(requests=2, cases=5)
        total = Counter(reopened=6, refusal=3, typed=8)
        with redirect_stdout(StringIO()) as output, patch.dict(os.environ, GITHUB_STEP_SUMMARY=""):
            for side in ("base", "head"):
                for bound in [Counter(session=2), Counter(legacy=2), Counter(reopened=1, session=1),
                              Counter(reopened=1, refusal=1), Counter(reopened=1, typed=1)]:
                    with self.assertRaisesRegex(ValueError, "outside the required reopened route"):
                        worker.session_report(side, recorded, bound, total, reopens=True)
                with self.assertRaisesRegex(ValueError, "outside the required session route"):
                    worker.session_report(side, recorded, Counter(reopened=2), total, reopens=False)
                with self.assertRaisesRegex(ValueError, "missing application route evidence"):
                    worker.session_report(side, recorded, Counter(reopened=2), total + Counter(session=1), reopens=True)
                worker.session_report(side, recorded, Counter(reopened=2), total, reopens=True)
        self.assertEqual(output.getvalue().count("all 2 recorded requests (5 cases) in native sessions after saving "
                                                  "and reopening each input"), 2)

    def test_misbound_missing_and_duplicate_outputs_fail(self):
        programs = binaries(Path(self.enterContext(TemporaryDirectory())))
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

    def test_native_cleanup_preserves_the_first_failure_and_child_diagnostics(self):
        programs = binaries(Path(self.enterContext(TemporaryDirectory())))
        children = []
        spawn = subprocess.Popen

        def launch(argv, **kwargs):
            program = """
import sys
command = sys.stdin.buffer.readline()
if command:
    sys.stderr.buffer.write(b"input rejected: "+bytes([255])+b"\\n")
    sys.exit(101)
sys.exit(2)
"""
            child = spawn([sys.executable, "-B", "-c", program], **kwargs)
            children.append(child)
            return child

        def start(build, *args, **kwargs):
            build.workers.solve(b"{}", "sparse_interactive")

        with (patch.object(worker.subprocess, "Popen", side_effect=launch),
              patch.object(product_source, "verify", return_value=()),
              patch.object(worker.os, "chdir"), patch.object(replay, "recorded", side_effect=start),
              TextIOWrapper(BytesIO()) as diagnostics, redirect_stderr(diagnostics)):
            with self.assertRaisesRegex(ValueError, "no worker answer for revision 1") as caught:
                worker.observe(Build(Path("base"), Path("bin"), False), programs)
            notes = "\n".join(caught.exception.__notes__)
            self.assertIn("input rejected:", notes)
            self.assertIn("exit status 101", notes)
            self.assertIn("typed", notes)
            self.assertIn("base ordinary 2", notes)
            self.assertEqual(diagnostics.buffer.getvalue(), b"input rejected: \xff\n")
        self.assertEqual([child.returncode for child in children], [101, 2, 2])

    def test_a_cleanup_failure_still_fails_an_otherwise_successful_observation(self):
        hosts = [Mock(), Mock(), Mock()]
        hosts[2].close.side_effect = ValueError("extra reply")
        with patch.object(worker, "Host", side_effect=hosts):
            with self.assertRaisesRegex(ValueError, "typed.*extra reply"):
                with ExitStack() as stack:
                    worker.Workers(None, stack)
        for host in hosts:
            host.close.assert_called_once_with()

    def test_clean_exit_without_a_response_is_not_an_empty_success(self):
        programs = binaries(Path(self.enterContext(TemporaryDirectory())))
        with patch.object(worker.subprocess, "Popen") as start:
            process = start.return_value
            process.stdout, process.stdin = BytesIO(), BytesIO()
            process.wait.return_value = 0
            host = worker.Host(programs, False)
            with self.assertRaisesRegex(ValueError, "no worker answer for revision 1"):
                host.solve(b"{}", "sparse_interactive")
            with self.assertRaisesRegex(ValueError, "missing native comparison"):
                host.close()

    def test_writing_to_a_dead_host_keeps_its_first_revision_and_exit_status(self):
        programs = binaries(Path(self.enterContext(TemporaryDirectory())))
        for code in ((0, 101, -signal.SIGTERM) if os.name == "posix" else (0, 101)):
            script = "import os, signal; os.kill(os.getpid(), signal.SIGTERM)" if code < 0 else f"raise SystemExit({code})"
            with self.subTest(code=code), subprocess.Popen(
                [sys.executable, "-B", "-c", script], stdin=subprocess.PIPE, stdout=subprocess.PIPE,
            ) as process:
                self.assertEqual(process.wait(timeout=10), code)
                with patch.object(worker.subprocess, "Popen", return_value=process):
                    host = worker.Host(programs, False)
                with self.assertRaises(BrokenPipeError):
                    host.solve(b"{}", "sparse_interactive")
                with self.assertRaisesRegex(ValueError, "revision 1"):
                    host.solve(b"{}", "sparse_interactive")
                self.assertEqual(host.revision, 1)
                message = f"exit status {code}" if code else "missing native comparison"
                with self.assertRaisesRegex(ValueError, message):
                    host.close()

    def test_idle_and_timed_out_hosts_still_fail(self):
        programs = binaries(Path(self.enterContext(TemporaryDirectory())))
        for idle in (False, True):
            with self.subTest(idle=idle), patch.object(worker.subprocess, "Popen") as start:
                process = start.return_value
                process.stdout, process.stdin = BytesIO(), BytesIO()
                process.wait.return_value = 0
                host = worker.Host(programs, False)
                if not idle:
                    with (patch.object(host.replies, "get", side_effect=Empty) as get,
                          self.assertRaisesRegex(ValueError, "timed out at revision 1")):
                        host.solve(b"{}", "dense_scrutiny")
                    get.assert_called_once_with(timeout=620)
                with self.assertRaisesRegex(ValueError, "missing native comparison"):
                    host.close()

    def test_forwarding_cannot_displace_a_worker_error(self):
        for broken in (False, True):
            with self.subTest(broken=broken), redirect_stderr(StringIO()) as stream:
                if broken:
                    stream.write = Mock(side_effect=BrokenPipeError("cannot forward"))
                host = Mock(revision=3)
                host.close.side_effect = ValueError("exit status 101")
                issue = ValueError("missing worker answer")
                worker.finish_host(host, "ordinary", BytesIO(b"native detail\n"), ValueError, issue, None)
                self.assertIn("exit status 101", issue.__notes__[0])
                if broken:
                    self.assertIn("cannot forward", issue.__notes__[-1])
                else:
                    self.assertEqual(stream.getvalue(), "native detail\n")

    def hosts(self):
        stack = self.enterContext(ExitStack())
        with patch.object(worker, "Host", side_effect=[Mock(), Mock(), Mock()]):
            return worker.Workers(None, stack)

    def test_independent_s6_needs_its_own_sparse_value_replies_including_caller_only_inputs(self):
        inputs = worker.freeze()
        items = list(live.requests({"rt_a3_s6"}))
        self.assertEqual(len(items), 64)
        caller = next(item for item in items if item["id"].startswith("20b97635e641"))
        rest = [item for item in items if item is not caller]
        tool = Build(Path("head"), Path("bin"), False)
        programs = binaries(Path(self.enterContext(TemporaryDirectory())))

        def trial(calls, *, route=b"s6-value", changed=False):
            with (patch.object(worker.subprocess, "Popen") as start, patch.object(live, "observed", {}),
                  patch.object(Build, "invoke", return_value=b"-0.0"), redirect_stdout(StringIO()),
                  patch.dict(os.environ, GITHUB_STEP_SUMMARY="")):
                proc = start.return_value
                proc.stdin = BytesIO()
                proc.stdout = BytesIO(b"".join(b"SWBPIPE_OBSERVATION %d %s\t-0.0\n" % (n, route)
                                               for n in range(1, len(calls) + 1)))
                proc.wait.return_value = 0
                host = worker.Host(programs, False)
                pool = self.hosts()
                pool.regular = [host]
                pool.available = Queue()
                pool.available.put(host)
                try:
                    with worker.independent_sessions(tool, pool, inputs) as native:
                        for item in calls:
                            reply = native.invoke("value", data=encode(live.translate(item["request"])))
                            live.record_response(item["id"], b"0.0" if changed and item is caller else reply)
                    self.assertEqual(proc.stdin.getvalue().count(b"s6-value\t"), 64)
                    self.assertFalse(host.routes)
                finally:
                    host.close()

        trial(items)
        for wrong in ([*rest], [*rest, rest[0]], [*items, caller]):
            with self.assertRaisesRegex(ValueError, "S6 project value reply"):
                trial(wrong)
        with self.assertRaisesRegex(ValueError, "S6 project value reply"):
            trial(items, changed=True)
        for route in (b"project", b"reopened", b"typed"):
            with self.assertRaisesRegex(ValueError, "missing project readback"):
                trial([caller], route=route)

    def test_s6_value_routing_leaves_the_original_base_and_other_entries_alone(self):
        item = next(live.requests({"rt_a3_s6"}))
        data = encode(item["request"])
        pool = self.hosts()
        with patch.object(Build, "invoke", return_value=b"reply"):
            pool.solve = Mock(return_value=b"reply")
            pool.typed.solve.return_value = b"reply"
            with worker.independent_sessions(Build(Path("base"), Path("bin"), False), pool,
                                             worker.freeze()) as native:
                native.invoke("value", data=data)
                pool.solve.assert_called_once_with(data, "sparse_interactive")
            head = worker.Native(None, None, False, pool, frozenset({item["id"]}))
            head.invoke("typed", data=data)
            pool.typed.solve.assert_called_once_with(data, "sparse_interactive")
            head.invoke("value", "dense_scrutiny", data=data)
            pool.solve.assert_called_with(data, "dense_scrutiny")

    def test_a_failed_worker_still_joins_its_direct_call(self):
        for typed in (False, True):
            with self.subTest(typed=typed):
                hosts = self.hosts()
                host = hosts.typed if typed else hosts.regular[0]
                host.solve.side_effect = ValueError("worker failed")
                direct = Mock()
                with (patch.object(hosts.direct, "submit") as submit,
                      self.assertRaisesRegex(ValueError, "worker failed")):
                    hosts.pair(b"{}", "sparse_interactive", direct, typed=typed)
                submit.assert_called_once_with(direct)
                submit.return_value.result.assert_called_once_with()
                self.assertEqual(hosts.available.qsize(), len(hosts.regular))
                self.assertCountEqual([hosts.available.get_nowait() for _ in hosts.regular], hosts.regular)

    def test_a_failed_direct_call_does_not_hide_a_native_failure(self):
        hosts = self.hosts()
        hosts.regular[0].solve.side_effect = ValueError("native refusal")
        with self.assertRaisesRegex(ValueError, "native refusal") as caught:
            hosts.pair(b"{}", "sparse_interactive", Mock(side_effect=ValueError("direct refusal " + "x" * 2000)))
        self.assertIn("direct refusal", "\n".join(caught.exception.__notes__))
        self.assertLess(len(caught.exception.__notes__[0].encode()), 512)

    def test_both_regular_slots_can_compare_different_inputs_at_once(self):
        hosts = self.hosts()
        direct = Barrier(2, timeout=5)
        native = Barrier(2, timeout=5)

        def run(raw):
            def read():
                direct.wait()
                return raw
            return hosts.pair(raw, "sparse_interactive", read)

        def respond(raw, mode):
            native.wait()
            return raw

        for host in hosts.regular:
            host.solve.side_effect = respond
        inputs = [b'{"case":1}', b'{"case":2}']
        with ThreadPoolExecutor(max_workers=2) as calls:
            self.assertEqual(list(calls.map(run, inputs)), [(raw, raw) for raw in inputs])
        self.assertEqual(hosts.available.qsize(), 2)
        for host in hosts.regular:
            host.solve.assert_called_once()
        hosts.typed.solve.assert_not_called()

    def test_application_pairs_overlap_and_still_check_replies_in_order(self):
        models = [dict(id=key, request={"example": i}, group="G3")
                  for i, key in enumerate((worker.PROJECT_CONTROL, "second"))]
        programs = binaries(Path(self.enterContext(TemporaryDirectory())))
        ready = Barrier(2, timeout=5)
        hosts = [Mock(observed={(r["id"], "sparse_interactive")}, routes=Counter(project=1)) for r in models]
        hosts.append(Mock(observed=set(), routes=Counter()))
        completed = Event()
        reported = []

        def solve(raw, mode):
            self.assertEqual(mode, "sparse_interactive")
            ready.wait()
            if raw == encode(models[0]["request"]):
                self.assertTrue(completed.wait(timeout=5))
            else:
                completed.set()
            return raw

        def inspect(inputs, tools, families, *, prepared, reader_pool=None):
            self.assertIsNotNone(reader_pool)
            # Why: Both request threads can be waiting for their own direct comparisons.
            self.assertIsNot(reader_pool, tools[0].workers.direct)
            with (patch.object(live, "requests", return_value=iter(models)),
                  patch.object(live, "regenerate", side_effect=lambda item, _: item["request"]),
                  patch.object(live, "readings_for", side_effect=lambda item, rows: rows),
                  patch.multiple(live, builds=tools, reader_pool=reader_pool)):
                reported.extend(live.all_pairs({"example"}))

        for host in hosts[:2]:
            host.solve.side_effect = solve
        with (redirect_stdout(StringIO()), patch.object(worker.os, "chdir"), patch.object(worker, "Host", side_effect=hosts),
              patch.object(worker, "run", side_effect=inspect),
              patch.object(worker, "freeze", return_value={"requests": [], "affiliations": {}}),
              patch.object(worker, "inventory", side_effect=[models, []]),
              patch.object(worker.structure, "read", return_value=({"MOD-14": SimpleNamespace(planned=False)}, set())),
              patch.object(product_source, "verify", return_value=()),
              patch.object(replay, "recorded", return_value=dict(requests=2, cases=5)),
              patch.dict(os.environ, GITHUB_STEP_SUMMARY=""),
              patch.object(Build, "invoke", side_effect=lambda verb, *, data, timeout: data)):
            worker.observe(Build(Path("head"), Path("bin"), False), programs)
            self.assertFalse(any(host.project for host in hosts[:2]))
        self.assertEqual(reported, [(item, encode(item["request"])) for item in models])
        for host in hosts[:2]:
            host.solve.assert_called_once()
        hosts[2].solve.assert_not_called()

    def test_both_observers_forward_the_prepared_inputs_to_the_kernel_reader(self):
        class AtCopy(Exception):
            pass

        models = Path("inputs") / "large"
        for observer, entry in ((worker, None), (numerical, False)):
            with self.subTest(observer=observer.__name__):
                # Why: A reader diagnostic on the line of unittest dots invalidates the external test count.
                with (redirect_stderr(StringIO()) as progress, patch.object(observer.os, "chdir"),
                      patch.object(product_source, "verify"),
                      patch.object(worker, "Host", side_effect=[
                          Mock(observed={(worker.PROJECT_CONTROL, "sparse_interactive")}, routes=Counter(project=1)),
                          Mock(observed=set(), routes=Counter()), Mock(observed=set(), routes=Counter())]),
                      patch.object(replay, "recorded", return_value={"requests": 1}),
                      patch.object(worker, "inventory", return_value=[{"id": worker.PROJECT_CONTROL, "group": "G3"}]),
                      patch.object(observer, "freeze", return_value={"direct": [], "requests": [], "affiliations": {}}),
                      patch.object(observer, "FAMILIES", ("robustness",)), patch.object(live, "start") as start,
                      patch.object(robustness, "build"),
                      patch.object(robustness, "private_models", side_effect=AtCopy) as copy,
                      self.assertRaises(AtCopy)):
                    observer.observe(Build(Path("head"), Path("bin"), False), entry, models)
                start.assert_called_once()
                probes = start.call_args.kwargs.get("probes")
                if observer is worker:
                    self.assertIsInstance(probes, ThreadPoolExecutor)
                    with self.assertRaises(RuntimeError):
                        probes.submit(lambda: None)
                else:
                    self.assertIsNone(probes)
                self.assertEqual(progress.getvalue().splitlines(), ["checking robustness"])
                copy.assert_called_once()
                self.assertEqual(copy.call_args.args[1], models)

    def test_direct_and_worker_need_the_same_input_and_must_both_finish(self):
        hosts = self.hosts()
        joined = Barrier(2, timeout=5)
        original = {"response": "actual"}
        wire = encode([{}, {"Ok": original}])
        request = {"id": "frame"}
        data = encode(request)
        sparse, dense = "sparse_interactive", "dense_scrutiny"

        def direct(*args, **kwargs):
            joined.wait()
            if args[0] == "solve":
                return 0, {"mechanics_envelope": original}
            if args[0] == request:
                return original
            return wire

        def child(raw, mode):
            joined.wait()
            return wire

        hosts.solve = Mock(side_effect=child)
        hosts.typed.solve.side_effect = child
        ordinary = worker.Native(None, None, False, hosts)
        recorded = worker.Recorded(None, None, False, hosts)
        body = {"solve": {"preview_model": request}}
        with (patch.object(Build, "invoke", side_effect=direct) as command,
              patch.object(Build, "runner_solve", side_effect=direct) as runner,
              patch.object(replay.Build, "command", side_effect=direct) as bound):
            self.assertEqual(ordinary.invoke("value", data=data), wire)
            self.assertEqual(ordinary.invoke("typed", dense, data=data, timeout=23), wire)
            self.assertEqual(ordinary.runner_solve(request, dense, {"case": 3}), original)
            self.assertEqual(recorded.command("solve", body), (0, {"mechanics_envelope": original}))
        self.assertEqual(command.call_args_list, [
            call("value", data=data, timeout=600), call("typed", dense, data=data, timeout=23)])
        runner.assert_called_once_with(request, dense, {"case": 3})
        bound.assert_called_once_with("solve", body)
        self.assertEqual(hosts.solve.call_args_list, [call(data, sparse), call(data, dense), call(data, sparse)])
        hosts.typed.solve.assert_called_once_with(data, dense)
        for source in ("direct", "worker"):
            def side(role):
                joined.wait()
                if role == source:
                    raise ValueError(source)
                return b"same"

            with (self.subTest(source=source),
                  patch.object(Build, "invoke", side_effect=lambda *a, **k: side("direct")),
                  patch.object(hosts, "solve", side_effect=lambda *a: side("worker")),
                  self.assertRaisesRegex(ValueError, source)):
                ordinary.invoke("value", data=data)

    def test_both_solve_entries_check_the_actual_worker_bytes(self):
        for command in ("typed", "value"):
            with self.subTest(command=command), patch.object(Build, "invoke", return_value=b"direct"):
                hosts = self.hosts()
                hosts.solve = Mock()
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
        hosts = self.hosts()
        self.assertIs(hosts.available.get_nowait(), hosts.regular[0])
        host = hosts.regular[1]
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
