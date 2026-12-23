"""Put another build's files in the product's place, before each way of starting or linking them."""
import os
from pathlib import Path
import shutil
import subprocess
import sys
from tempfile import TemporaryDirectory
import unittest
from unittest.mock import patch

from product.reference.archive import encode
from . import programs, replay
from .expected.runtime import Build
from .product_source import ProductBuild

LIBRARY = "libopen_pipe_stress_product_physics-abc.rlib"


def start(*command, folder=None):
    """Announce a start as subprocess does, without running a compiler."""
    sys.audit("subprocess.Popen", command[0], list(command), folder, None)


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
