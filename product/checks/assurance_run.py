"""Run an unchanged control, coverage probes and single mutations in a clean build."""
from __future__ import annotations

import io
from itertools import batched
import json
import os
from pathlib import Path
import re
import signal
import subprocess
import time

from . import changeset, hash_corpus, inherited, selection, verdict, workspace


# Why: Targets this quick in total in the clean run cost little to try before the whole plan.
FIRST_STOP = 20


class Commands:
    def __init__(self, budget=1200, *, build=180, test=180, mutant=90):
        self.deadline = time.monotonic() + budget
        self.build, self.test, self.mutant = build, test, mutant
        self.corpus = None

    def run(self, cwd, argv, *, limit=180):
        budget = self.deadline - time.monotonic()
        remaining = min(limit, budget)
        if remaining <= 0:
            raise ValueError("assurance time budget exhausted")
        env = dict(os.environ, NO_COLOR="1", CARGO_TERM_COLOR="never", CARGO_INCREMENTAL="1")
        for key in ("FORCE_COLOR", "CARGO_TARGET_DIR", "CARGO_BUILD_TARGET_DIR", "RUSTC_WRAPPER",
                    "RUSTC_WORKSPACE_WRAPPER", "RUSTC_BOOTSTRAP", "NODE_OPTIONS", *verdict.RUST_FLAGS):
            env.pop(key, None)
        # Why: The test commands choose the profile; an inherited override would change what runs.
        for key in [key for key in env if key.startswith("CARGO_PROFILE_")]:
            env.pop(key)
        with (hash_corpus.bind(env, argv, self.corpus),
              subprocess.Popen(argv, cwd=cwd, stdout=subprocess.PIPE, stderr=subprocess.PIPE,
                               env=env, start_new_session=True) as process):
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
                if budget <= limit:
                    raise ValueError(f"assurance time budget exhausted during {argv[0]}") from None
                raise ValueError(f"{argv[0]} timed out after {remaining:g}s") from None
            return subprocess.CompletedProcess(argv, process.returncode, out, err)

    def require(self, cwd, argv):
        result = self.run(cwd, argv)
        if result.returncode:
            raise ValueError(f"{argv[0]} failed with exit {result.returncode}")
        return result.stdout


NATIVE_DATA = ("fixtures/", "schemas/", "validation/references/", "validation/evidence/")


def native_input(name):
    # Why: Retained tests inspect Rust callers across the repository as well as reading data.
    return name.endswith(".rs") or name.startswith(NATIVE_DATA)


def export(root, revision, directory, paths=("product",), *, native_inputs=False):
    """Stage committed inputs at repository-relative paths for the selected tests."""
    if native_inputs:
        if tuple(paths) != ("product",):
            raise ValueError("native inputs require the full product")
        paths = ()
    entries = []
    tree = changeset.git(root, "ls-tree", "--full-tree", "-rz", revision, "--", *paths)
    for entry in tree.split(b"\0"):
        if not entry:
            continue
        header, name = entry.decode("utf-8").split("\t", 1)
        mode, kind, oid = header.split()
        # Why: A directory link or gitlink can conceal Rust callers even when its own name has no suffix.
        if kind != "blob" or mode not in {"100644", "100755"}:
            raise ValueError(f"non-regular workspace entry {name}")
        if not name.startswith("product/"):
            if not native_inputs or name == "product":
                raise ValueError(f"unexpected export path {name}")
            if not native_input(name):
                continue
        file = directory / name
        if ".." in file.parts or not file.is_relative_to(directory):
            raise ValueError("unexpected export path")
        entries.append((file, oid, mode))
    for batch in batched(entries, 64):
        blobs = changeset._blobs(root, {oid for _, oid, _ in batch})
        for file, oid, mode in batch:
            file.parent.mkdir(exist_ok=True, parents=True)
            with file.open("xb") as stream:
                stream.write(blobs[oid])
            if mode == "100755":
                file.chmod(0o755)
    return directory / "product"


def compilation_error(result):
    return (b"could not compile" in result.stderr or b"Couldn't compile the test." in result.stdout
            or (b"doctest failed" in result.stderr and
                bool(re.search(rb"(?m)^error(?:\[E\d+\])?: ", result.stdout))))


def count(result, kind, phase="clean", admitted=None, *, complete=True):
    if kind == "cargo" and compilation_error(result):
        if phase == "instrumented" and b"error[E0015]" in result.stderr:
            raise ValueError("Rust instrumented build failed: runtime probe required in a const context")
        raise ValueError(f"Rust {phase} build failed (exit {result.returncode})")
    if result.returncode:
        raise ValueError(f"{kind} {phase} test failed (exit {result.returncode})")
    return verdict._result(kind, verdict._lines(io.BytesIO(result.stdout)), verdict._lines(io.BytesIO(result.stderr)),
                           admitted, complete=complete)


def _excluded(result, admitted, ignored):
    """A failing harness may report only its own inherited exclusions as ignored."""
    launches = re.findall(rb"(?m)^ +(?:Running|Doc-tests) .*$", result.stderr)
    harness = verdict._harness(launches[-1].strip().decode()) if launches else None
    expected = {name: reason for (where, name), reason in (admitted or {}).items() if where == harness}
    return ignored == len(expected) and all(
        re.search(rb"(?m)^test " + re.escape(f"{name} ... ignored, {reason}".encode()) + rb"$", result.stdout)
        for name, reason in expected.items())


def killed(result, kind, admitted=None, *, complete=True):
    if result is None or result.stdout is None:
        raise ValueError(f"{kind}: missing mutation report")
    if kind == "cargo" and compilation_error(result):
        raise ValueError(f"Rust mutant build failed (exit {result.returncode})")
    if not result.stdout.strip():
        raise ValueError(f"{kind}: empty mutation report")
    if kind == "cargo":
        failure = re.search(rb"(?m)^test result: FAILED\. \d+ passed; ([1-9]\d*) failed; (\d+) ignored; "
                            rb"0 measured; 0 filtered out;", result.stdout)
        if result.returncode == 101 and failure:
            failed = re.findall(rb"(?m)^test .+ \.\.\. FAILED$", result.stdout)
            if len(failed) == int(failure[1]) and _excluded(result, admitted, int(failure[2])):
                return True
        if not result.returncode and count(result, kind, "mutant", admitted, complete=complete):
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
                if (result.returncode == 1 and failed and b"testCodeFailure" in failures
                        and failed <= len(failures) <= failed + len(re.findall(rb"(?m)^ +type: 'suite'$", tap))
                        and set(failures) <= {b"testCodeFailure", b"subtestsFailed"}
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
        self.defaults = {}
        self.timings = {}
        if native:
            for unit in self.units:
                plan = workspace.cargo_tests(product, unit, all_features=True)
                self.defaults[unit] = plan[0]
                self.tests.extend((product, argv) for argv in plan)
            self.targets = _targets(json.loads(commands.require(
                product, ["cargo", "metadata", "--locked", "--no-deps", "--format-version=1"])))
        else:
            for unit in self.units:
                script = json.loads((product / unit / "package.json").read_bytes())["scripts"]["test"]
                if script != "node --no-experimental-strip-types --test":
                    raise ValueError(f"{unit}: unsupported Node test command")
                self.tests.append((product / unit, script.split()))

    def types(self, entries):
        self.build("clean")
        request = {}
        for unit, source in entries:
            request.setdefault(unit, []).append(source.path.removeprefix("product/"))
        path = self.product.parent / "program.json"
        path.write_text(json.dumps(request))
        helper = Path(__file__).with_name("assurance_types.mjs")
        results = json.loads(self.commands.require(self.product, ["node", helper, path]))
        if set(results) != {file for files in request.values() for file in files}:
            raise ValueError("incomplete TypeScript analysis")
        for _, source in entries:
            source.refine(results[source.path.removeprefix("product/")])

    def build(self, mode):
        extra = ["--noCheck"] if mode == "instrumented" else []
        build = self.commands.run(self.product, [*self.tsc, "--build", *extra, *self.units])
        if build.returncode:
            raise ValueError(f"TypeScript {mode} build failed (exit {build.returncode})")

    def stops(self, origin):
        """Each unit's quickest whole test targets, within FIRST_STOP seconds of clean run in total, as a mutant's
        first stop, the changed unit's first."""
        own = [unit for unit in self.units if origin.startswith(f"product/{unit}/")]
        for unit in own + [unit for unit in self.units if unit not in own]:
            argv = self.defaults[unit]
            package = inherited.package(argv)
            flags, spent = [], 0.0
            for seconds, harness in sorted((seconds, harness) for (name, harness), seconds in self.timings.items()
                                           if name == package and (name, harness) in self.targets):
                if spent + seconds > FIRST_STOP:
                    break
                flags += self.targets[package, harness]
                spent += seconds
            if flags:
                yield self.product, [*argv, *flags]

    def execute(self, cwd, test, mode, *, complete=True):
        argv = test
        if self.native:
            # Why: A cold build of many test targets must not consume the limit for running them.
            build = self.commands.run(cwd, [*test, "--no-run"], limit=self.commands.build)
            if build.returncode:
                if mode == "instrumented" and b"error[E0015]" in build.stderr:
                    raise ValueError("Rust instrumented build failed: runtime probe required in a const context")
                raise ValueError(f"Rust {mode} build failed (exit {build.returncode})")
        else:
            reporter = "tap" if mode == "mutant" else Path(__file__).with_name("node-reporter.mjs").as_uri()
            argv = [*test, "--test-reporter=" + reporter]
        result = self.commands.run(cwd, argv, limit=self.commands.mutant if mode == "mutant" else self.commands.test)
        admitted = inherited.admitted(argv, self.product) if self.native else None
        if mode == "mutant":
            return killed(result, self.kind, admitted, complete=complete)
        passed = count(result, self.kind, mode, admitted)
        if not passed:
            unit = test[test.index("-p") + 1] if self.native else cwd.name
            raise ValueError(f"{self.kind}: no tests passed for {unit}")
        if mode == "clean" and self.native and test in self.defaults.values():
            for harness, seconds in verdict.durations(result.stdout, result.stderr):
                self.timings[inherited.package(test), harness] = seconds
        return passed

    def run(self, mode, *, origin=None):
        """Run the whole plan; a mutant stops at its first detection, trying fast first stops before the plan."""
        if not self.native:
            self.build(mode)
        if mode == "mutant":
            if self.native and origin:
                for cwd, test in self.stops(origin):
                    if self.execute(cwd, test, mode, complete=False):
                        return True
            return any(self.execute(cwd, test, mode) for cwd, test in self.tests)
        counts = [self.execute(cwd, test, mode) for cwd, test in self.tests]
        if not counts:
            raise ValueError(f"{self.kind}: empty test plan")
        return counts


_LIBRARY = {"lib", "rlib", "dylib", "cdylib", "staticlib", "proc-macro"}


def _targets(metadata):
    """The Cargo selection flags for each package's test harness, keyed by its package-relative source."""
    flags = {}
    for package in metadata["packages"]:
        root = Path(package["manifest_path"]).parent
        for target in package["targets"]:
            kind = "lib" if _LIBRARY & set(target["kind"]) else target["kind"][0]
            if kind not in {"lib", "bin", "test", "bench", "example"}:
                continue
            source = Path(target["src_path"]).relative_to(root).as_posix()
            flags[package["name"], source] = ["--lib"] if kind == "lib" else [f"--{kind}", target["name"]]
    return flags
