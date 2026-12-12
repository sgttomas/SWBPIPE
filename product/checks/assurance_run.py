"""Run an unchanged control, coverage probes and single mutations in a clean build."""
from __future__ import annotations

import io
import json
import os
from pathlib import Path
import re
import signal
import subprocess
import tarfile
import time
import tomllib

from . import selection, verdict, workspace


class Commands:
    def __init__(self, budget=1200):
        self.deadline = time.monotonic() + budget

    def run(self, cwd, argv, *, limit=180):
        remaining = min(limit, self.deadline - time.monotonic())
        if remaining <= 0:
            raise ValueError("assurance time budget exhausted")
        env = dict(os.environ, NO_COLOR="1", CARGO_TERM_COLOR="never", CARGO_INCREMENTAL="1")
        for key in ("FORCE_COLOR", "CARGO_TARGET_DIR", "CARGO_BUILD_TARGET_DIR", "RUSTC_WRAPPER",
                    "RUSTC_WORKSPACE_WRAPPER", "RUSTC_BOOTSTRAP", "NODE_OPTIONS"):
            env.pop(key, None)
        with subprocess.Popen(argv, cwd=cwd, stdout=subprocess.PIPE, stderr=subprocess.PIPE,
                              env=env, start_new_session=True) as process:
            try:
                out, err = process.communicate(timeout=remaining)
            except (subprocess.TimeoutExpired, KeyboardInterrupt) as error:
                try:
                    os.killpg(process.pid, signal.SIGKILL)
                except ProcessLookupError:
                    pass
                process.communicate()
                if isinstance(error, KeyboardInterrupt):
                    raise
                raise ValueError(f"{argv[0]} timed out after {remaining:g}s") from None
            return subprocess.CompletedProcess(argv, process.returncode, out, err)

    def require(self, cwd, argv):
        result = self.run(cwd, argv)
        if result.returncode:
            raise ValueError(f"{argv[0]} failed with exit {result.returncode}")
        return result.stdout


def export(root, revision, directory):
    with (directory / "tree.tar").open("w+b") as buffer:
        subprocess.run(["git", "archive", "--format=tar", revision, "--", "product"], cwd=root,
                       check=True, stdout=buffer)
        buffer.seek(0)
        with tarfile.open(fileobj=buffer) as archive:
            for entry in archive:
                if not entry.isdir() and not entry.isfile():
                    raise ValueError(f"non-regular workspace entry {entry.name}")
                archive.extract(entry, directory, filter="data")
    return directory / "product"


def count(result, kind, phase="clean"):
    if kind == "cargo" and b"could not compile" in result.stderr:
        raise ValueError(f"Rust {phase} build failed (exit {result.returncode})")
    if result.returncode:
        raise ValueError(f"{kind} {phase} test failed (exit {result.returncode})")
    return verdict._result(kind, verdict._lines(io.BytesIO(result.stdout)), verdict._lines(io.BytesIO(result.stderr)))


def killed(result, kind):
    if result is None or result.stdout is None:
        raise ValueError(f"{kind}: missing mutation report")
    if kind == "cargo" and b"could not compile" in result.stderr:
        raise ValueError(f"Rust mutant build failed (exit {result.returncode})")
    if not result.stdout.strip():
        raise ValueError(f"{kind}: empty mutation report")
    if kind == "cargo":
        failure = re.search(rb"(?m)^test result: FAILED\. \d+ passed; ([1-9]\d*) failed; 0 ignored; "
                            rb"0 measured; 0 filtered out;", result.stdout)
        if result.returncode == 101 and failure:
            failed = re.findall(rb"(?m)^test .+ \.\.\. FAILED$", result.stdout)
            if len(failed) == int(failure[1]):
                return True
        if not result.returncode and count(result, kind):
            return False
    else:
        tap = result.stdout
        summary = re.search(rb"(?m)^# tests (\d+)\n# suites \d+\n# pass (\d+)\n# fail (\d+)\n"
                            rb"# cancelled 0\n# skipped 0\n# todo 0\n# duration_ms [\d.]+\s*\Z", tap)
        if summary:
            tests, passed, failed = map(int, summary.groups())
            if tests > 0 and tests == passed + failed:
                if result.returncode == 0 and not failed:
                    return False
                failures = re.findall(rb"(?m)^ +failureType: '([^']+)'", tap)
                if (result.returncode == 1 and failed and failures.count(b"testCodeFailure") == failed
                        and not re.search(rb"(?m)^ +(exitCode|signal):", tap)):
                    return True
    raise ValueError(f"{kind} mutation produced no valid test outcome (exit {result.returncode})")


class Suite:
    def __init__(self, product, commands, native, changed, planned):
        self.product = product
        self.commands = commands
        self.native = native
        self.kind = "cargo" if native else "node"
        if native:
            if not commands.require(product, ["rustc", "--version"]).startswith(b"rustc 1.97.1 "):
                raise ValueError("requires Rust 1.97.1")
            graph = workspace.native_graph(product)
        else:
            if not commands.require(product, ["node", "--version"]).startswith(b"v24."):
                raise ValueError("requires Node 24")
            commands.require(product, [workspace.npm(), "ci", "--ignore-scripts", "--no-audit", "--no-fund"])
            self.tsc = ["node", "node_modules/typescript/bin/tsc"]
            if commands.require(product, [*self.tsc, "--version"]).strip() != b"Version 5.9.3":
                raise ValueError("requires TypeScript 5.9.3")
            graph = workspace.window_graph(product)
        if missing := changed - graph.keys():
            raise ValueError(f"{self.kind} sources outside workspace membership: {sorted(missing)}")
        self.units = sorted(selection.dependents(graph, changed) - (planned - changed))
        self.tests = []
        if native:
            for unit in self.units:
                manifest = tomllib.loads((product / unit / "Cargo.toml").read_text())
                argv = ["cargo", "test", "--locked", "-p", manifest["package"]["name"]]
                self.tests.append((product, argv))
                feature_sets = {tuple(sorted(t["required-features"]))
                                for kind in ("bin", "example", "test", "bench")
                                for t in manifest.get(kind, []) if t.get("required-features")}
                for features in sorted(feature_sets):
                    self.tests.append((product, [*argv, "--all-targets", "--features", ",".join(features)]))
                if manifest.get("features"):
                    self.tests.append((product, [*argv, "--all-features", "--all-targets"]))
        else:
            for unit in self.units:
                script = json.loads((product / unit / "package.json").read_bytes())["scripts"]["test"]
                if script != "node --no-experimental-strip-types --test":
                    raise ValueError(f"{unit}: unsupported Node test command")
                self.tests.append((product / unit, script.split()))

    def run(self, mode):
        counts = []
        if not self.native:
            extra = ["--noCheck"] if mode == "instrumented" else []
            build = self.commands.run(self.product, [*self.tsc, "--build", *extra, *self.units])
            if build.returncode:
                raise ValueError(f"TypeScript {mode} build failed (exit {build.returncode})")
        for cwd, test in self.tests:
            argv = test
            if not self.native:
                reporter = "tap" if mode == "mutant" else Path(__file__).with_name("node-reporter.mjs").as_uri()
                argv = [*test, "--test-reporter=" + reporter]
            result = self.commands.run(cwd, argv, limit=90 if mode == "mutant" else 180)
            if mode == "mutant":
                if killed(result, self.kind):
                    return True
            else:
                passed = count(result, self.kind, mode)
                if not passed:
                    raise ValueError(f"{self.kind}: no tests passed for {cwd.name}")
                counts.append(passed)
        if mode == "mutant":
            return False
        if not counts:
            raise ValueError(f"{self.kind}: empty test plan")
        return counts
