"""Put another build's files in the product's place, before each way of starting or linking them."""
from concurrent.futures import ProcessPoolExecutor
import multiprocessing
import os
from pathlib import Path
import shutil
import subprocess
import sys
from tempfile import TemporaryDirectory
import unittest
from unittest.mock import patch

from product.reference.archive import encode
from . import numerical, one_route, programs, replay, worker
from .expected.runtime import Build
from .product_source import ProductBuild

LIBRARY = "libopen_pipe_stress_product_physics-abc.rlib"


def start(*command, folder=None):
    """Announce a start as subprocess does, without running a compiler."""
    sys.audit("subprocess.Popen", command[0], list(command), folder, None)


def read(build, entry="value"):
    """Run in a spawned worker, whose interpreter shares nothing with this one."""
    return build.invoke(entry)


class Programs(unittest.TestCase):
    def setUp(self):
        folder = TemporaryDirectory()
        self.addCleanup(folder.cleanup)
        for name, value in (("_strict", False), ("_building", set()), ("_outputs", {})):
            change = patch.object(programs, name, value)
            change.start()
            self.addCleanup(change.stop)
        self.work = Path(folder.name)
        self.root, self.target = self.work / "head", self.work / "head-build"
        self.root.mkdir()
        for release in programs.RELEASES:
            deps = self.target / release / "deps"
            deps.mkdir(parents=True)
            for name in (*programs.ENTRIES, "weight", "units"):
                program = deps.parent / name
                program.write_text(f"#!/bin/sh\necho '{{\"source\":\"{release}\"}}'\n")
                program.chmod(0o755)
            (deps / LIBRARY).write_text(release)
        self.product, self.replay = (self.target / r for r in programs.RELEASES)

    def recorded(self):
        programs.record(self.root, self.target)
        return Build(self.root, self.product, False)

    def replace(self, name):
        shutil.copy(self.replay / name, self.product / name)

    def test_each_kind_of_start_refuses_a_replay_program_in_the_products_place(self):
        tool = self.recorded()
        direct = replay.Build(self.root, self.product, False)
        self.assertIn(b"release", tool.invoke("units"))
        for name in (*programs.ENTRIES, "weight", "units"):
            self.replace(name)
        starts = dict(
            value=lambda: tool.invoke("value"), typed=lambda: tool.invoke("typed"),
            suite=lambda: tool.suite("nonlinear", {}), benchmark=lambda: tool.suite("mechanics", {}),
            runner=lambda: tool.runner_solve({}, "dense_scrutiny", {}),
            call=lambda: direct.call("value", b""), generate=lambda: direct.generate({}, {}),
            command=lambda: direct.command("solve", {}),
            direct=lambda: subprocess.run([self.product / "value"]),
            opened=lambda: subprocess.Popen([str(self.product / "typed")]),
            relative=lambda: subprocess.check_output(["./units"], cwd=self.product),
            spawned=lambda: os.posix_spawn(self.product / "units", ["units"], {}),
            symbols=lambda: subprocess.check_output(["nm", self.product / "value"]),
        )
        for name, read in starts.items():
            with self.subTest(name), self.assertRaisesRegex(ValueError, "not the program recorded"):
                read()

    def test_no_probe_links_a_library_from_another_build(self):
        tool = self.recorded()
        deps = self.product / "deps"
        link = ("rustc", "probe.rs", "-o", self.work / "probe", "-L", f"dependency={deps}",
                "--extern", f"open_pipe_stress_product_physics={deps / LIBRARY}")
        start(*link)
        self.replace("deps/" + LIBRARY)
        with self.assertRaisesRegex(ValueError, "not the program recorded"):
            start(*link)
        with self.assertRaisesRegex(ValueError, "not the program recorded"):
            tool.probe(self.work / "probe.rs", ("open_pipe_stress_product_physics",), self.work / "probe")
        (deps / LIBRARY).write_text("release")
        (deps / "libopen_pipe_stress_product_physics-other.rlib").write_text("added")
        with self.assertRaisesRegex(ValueError, "other libraries"):
            start(*link)

    def test_a_compiled_probe_is_pinned_from_its_first_start(self):
        tool = self.recorded()
        probe = self.work / "probe"
        start("rustc", "probe.rs", "-o", "probe", folder=self.work)
        shutil.copy(self.product / "units", probe)
        self.assertIn(b"release", tool.invoke(probe))
        shutil.copy(self.replay / "units", probe)
        with self.assertRaisesRegex(ValueError, "changed after"):
            tool.invoke(probe)

    def test_only_the_products_own_release_can_answer_as_the_product(self):
        tool = self.recorded()
        body = encode(dict(model=dict(schema_version="0.9.0")))
        ProductBuild(tool)
        other = self.work / "base"
        other.mkdir()
        for build in (Build(self.root, self.replay, False), Build(other, self.product, False),
                      replay.Build(self.root, self.replay, False)):
            with self.assertRaisesRegex(ValueError, "not the product build"):
                ProductBuild(build).invoke("value", data=body)
        # Why: Once this process reads the product, a program it cannot trace could be anyone's.
        stray = self.work / "stray"
        shutil.copy(self.replay / "value", stray)
        with self.assertRaisesRegex(ValueError, "no recorded build"):
            subprocess.run([stray])
        self.assertEqual(subprocess.run([sys.executable, "-c", ""]).returncode, 0)

    def test_a_worker_checks_its_own_starts(self):
        tool = self.recorded()
        spawn = multiprocessing.get_context("spawn")

        def ask(build):
            with ProcessPoolExecutor(1, mp_context=spawn, max_tasks_per_child=1, initializer=programs.enforce) as pool:
                return pool.submit(read, build).result()

        self.assertIn(b"release", ask(tool))
        # Why: The record is read again here, after this process has already accepted the program.
        self.replace("value")
        with self.assertRaisesRegex(ValueError, "not the program recorded"):
            ask(tool)
        self.target.with_name(self.target.name + programs.SUFFIX).unlink()
        with self.assertRaisesRegex(ValueError, "no recorded build"):
            ask(tool)

    def test_every_comparison_process_enforces_the_check(self):
        for module, count in ((numerical, 2), (one_route, 1)):
            source = Path(module.__file__).read_text()
            self.assertEqual(source.count("ProcessPoolExecutor(max_workers"), count)
            self.assertEqual(source.count("initializer=enforce)"), count)
            with patch.object(module, "enforce", side_effect=ZeroDivisionError), \
                    patch.object(sys, "argv", ["compare", "--output", "x"] if count == 1 else ["compare"]), \
                    self.assertRaises(ZeroDivisionError):
                module.main()
        with patch.object(programs.sys, "audit"), self.assertRaisesRegex(ValueError, "not installed"):
            programs.enforce()

    def test_no_command_can_hide_a_start(self):
        self.recorded()
        value = str(self.product / "value")
        for hidden in (lambda: subprocess.run(value, shell=True), lambda: subprocess.run(["env", value]),
                       lambda: os.system(value), lambda: os.execv(value, [value]),
                       lambda: os.posix_spawn("/bin/sh", ["sh", "-c", value], {})):
            with self.assertRaisesRegex(ValueError, "could start any program"):
                hidden()
        with self.assertRaisesRegex(ValueError, "python was given"):
            subprocess.run([sys.executable, "-c", "", value])
        with patch.object(programs, "_strict", True), self.assertRaisesRegex(ValueError, "not a tool"):
            subprocess.run(["xargs", value])

    def test_the_host_checks_both_programs_it_starts_before_each_solve(self):
        self.recorded()
        desktop, typed = self.product / "value", self.product / "typed"
        for name in ("value", "typed"):
            with self.subTest(name), patch.object(worker.subprocess, "Popen") as start:
                start.return_value.stdout = []
                host = worker.Host(worker.Executables(desktop, self.product / "units", typed), False)
                kept = (self.product / name).read_bytes()
                self.replace(name)
                with self.assertRaisesRegex(ValueError, "not the program recorded"):
                    host.solve(b"{}", "sparse_interactive")
                with self.assertRaisesRegex(ValueError, "not the program recorded"):
                    worker.Host(worker.Executables(desktop, self.product / "units", typed), False)
                (self.product / name).write_bytes(kept)

    def test_a_record_needs_two_different_builds_and_is_written_once(self):
        self.replace("typed")
        with self.assertRaisesRegex(ValueError, "are the same"):
            self.recorded()
        shutil.copy(self.product / "value", self.product / "typed")
        self.recorded()
        with self.assertRaises(FileExistsError):
            self.recorded()

    def test_a_build_in_progress_can_link_its_own_probes(self):
        with patch.object(programs, "_strict", True):
            with self.assertRaisesRegex(ValueError, "no recorded build"):
                programs.check(self.product / "value")
            start("cargo", "build", "--target-dir", self.target)
            programs.check(self.product / "value")
            programs.record(self.root, self.target)
            self.assertFalse(programs._building)
            programs.check(self.product / "value")
