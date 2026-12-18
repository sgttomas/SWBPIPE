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

from . import changeset, hash_corpus, inherited, rust_inputs, selection, verdict, workspace


# Why: Targets this quick in total in the clean run cost little to try before the whole plan.
FIRST_STOP = 20

# Why: A worker can report elevated pressure as the cause of a failed request for a larger grant.
PRESSURE_OBJECT = rb'(?:Object\s*)?\{\s*"kind"\s*:\s*(?:String\(\s*)?"pressure_elevated"'
HOST_PRESSURE = re.compile(
    rb'(?:Memory unavailable|resource_refusal|queue_reason|last_refusal|refusal|cause):\s*(?:Some\(\s*)?PressureElevated\b'
    rb'|"(?:resource_refusal|queue_reason|last_refusal|refusal|cause)"\s*:\s*' + PRESSURE_OBJECT
)


class Commands:
    def __init__(self, budget=18000, *, build=1800, test=1800, mutant=1800):
        self.deadline = time.monotonic() + budget
        self.build, self.test, self.mutant = build, test, mutant
        self.corpus = None

    def run(self, cwd, argv, *, limit=None):
        limit = self.test if limit is None else limit
        budget = self.deadline - time.monotonic()
        remaining = min(limit, budget)
        if remaining <= 0:
            raise ValueError("assurance time budget exhausted")
        env = dict(os.environ, NO_COLOR="1", CARGO_TERM_COLOR="never")
        for key in ("FORCE_COLOR", "CARGO_TARGET_DIR", "CARGO_BUILD_TARGET_DIR", "NODE_OPTIONS"):
            env.pop(key, None)
        verdict.isolate_cargo(env, argv)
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
                command = " ".join(str(arg) for arg in argv if not str(arg).startswith("profile.")
                                   and arg != "--config" and "wrapper" not in str(arg))
                if budget <= limit:
                    raise ValueError(f"assurance time budget exhausted during {command}") from None
                raise ValueError(f"{command} timed out after {remaining:g}s") from None
            return subprocess.CompletedProcess(argv, process.returncode, out, err)

    def require(self, cwd, argv):
        result = self.run(cwd, argv, limit=self.build)
        if result.returncode:
            raise ValueError(f"{argv[0]} failed with exit {result.returncode}")
        return result.stdout


NATIVE_DATA = ("fixtures/", "schemas/", "validation/references/", "validation/evidence/")


def native_input(name):
    # Why: Retained tests inspect Rust callers across the repository as well as reading data.
    return (name.endswith(".rs") or name.startswith(NATIVE_DATA)
            or name == "docs/THIRD_PARTY_NOTICES.md")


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


def outcome(result, admitted=None, *, complete=True, failure=False):
    return verdict.cargo_outcome(list(verdict._lines(io.BytesIO(result.stdout))),
                                 list(verdict._lines(io.BytesIO(result.stderr))), admitted,
                                 complete=complete, failure=failure)


def window_files(cwd, result):
    """Separate the file counts from the normal verdict of the same successful Node run."""
    first, _, verdict_text = result.stdout.partition(b"\n")
    if not verdict_text:
        # Why: A rejected run writes just the verdict. The standard reader must diagnose that line.
        return {}
    try:
        rows = json.loads(first)
    except (json.JSONDecodeError, UnicodeDecodeError) as error:
        raise ValueError("invalid Node file population") from error
    if not isinstance(rows, list):
        raise ValueError("invalid Node file population")
    files = {}
    for row in rows:
        if not isinstance(row, list) or len(row) != 2 or not isinstance(row[0], str) or not Path(row[0]).is_absolute():
            raise ValueError("invalid Node file population")
        name, tests = row
        path = Path(name).resolve().relative_to(cwd.resolve()).as_posix()
        if path in files or type(tests) is not int or tests < 0:
            raise ValueError("invalid Node file population")
        files[path] = tests
    result.stdout = verdict_text
    return files


def pressure_refusal(result):
    """Inspect the failed Cargo target, excluding compiler diagnostics and earlier targets."""
    stdout = re.split(rb"(?m)^test result: ok\. .*finished in [\d.]+s\r?$", result.stdout)[-1]
    stderr = re.split(rb"(?m)^[ \t]*(?:Running |Doc-tests ).*$", result.stderr)[-1]
    for stream in (stdout, stderr):
        if b"PressureElevated" not in stream and b"pressure_elevated" not in stream:
            continue
        for failure in re.split(rb"(?m)^---- .* stdout ----\r?$", stream):
            text = re.sub(rb'\\+"', b'"', failure)
            # Why: An equality test can require a refusal. Its expected value is not a report from the host.
            sides = re.search(rb"(?m)^[ \t]+left: (.*)\r?\n[ \t]+right: (.*)$", text)
            if sides and b"assertion `left == right` failed" in text[:sides.start()]:
                expected = sides[2].strip()
                if b"PressureElevated" in expected or b"pressure_elevated" in expected:
                    continue
                text = text[:sides.end(1)]
                if expected in (b'"refused"', b'String("refused")', b'Some("refused")', b'Refused'):
                    text = sides[1]
                if re.match(rb"Some\(\s*PressureElevated\b", sides[1]):
                    return True
                if expected in (b"Null", b"None") and re.match(PRESSURE_OBJECT, sides[1]):
                    return True
            if HOST_PRESSURE.search(text):
                return True
    return False


def killed(result, kind, admitted=None, *, complete=True, on_failure=None):
    if result is None or result.stdout is None:
        raise ValueError(f"{kind}: missing mutation report")
    if kind == "cargo" and compilation_error(result):
        raise ValueError(f"Rust mutant build failed (exit {result.returncode})")
    if not result.stdout.strip():
        raise ValueError(f"{kind}: empty mutation report")
    if kind == "cargo" and result.returncode in (0, 101):
        try:
            report = outcome(result, admitted, complete=complete, failure=bool(result.returncode))
        except ValueError:
            report = None
        if report and result.returncode and report.failed:
            if pressure_refusal(result):
                raise ValueError("host memory pressure during Rust mutation test")
            if on_failure is not None and report.failed_harness is not None:
                on_failure(report.failed_harness)
            return True
        # Why: A first stop is a shortcut, not a verdict; one that passes nothing falls back to the whole plan.
        if report and not result.returncode and (report.passed or not complete):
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
    def __init__(self, product, commands, native, changed, planned, *, detached=frozenset(), changed_paths=()):
        self.detached = detached
        self.changed_paths = frozenset(changed_paths)
        self.product = product
        self.commands = commands
        self.native = native
        self.kind = "cargo" if native else "node"
        if native:
            if not commands.require(product, ["rustc", "--version"]).startswith(b"rustc 1.97.1 "):
                raise ValueError("requires Rust 1.97.1")
            graph = workspace.native_graph(product, detached=detached)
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
        self.graph = graph
        self.changed = frozenset(changed)
        self.units = sorted(selection.dependents(graph, changed) - (planned - changed))
        self.tests = []
        self.defaults = {}
        self.timings = {}
        self.detectors = {}
        self.rebuilds = {}
        self.feature_runs = {}
        self.feature_targets = {}
        self.feature_detectors = {}
        self.window_sources = {}
        self.window_counts = {}
        self.window_stops = {}
        self.excluded = set()
        self.durations = {}
        if native:
            for unit in self.units:
                plan = workspace.cargo_tests(product, unit, all_features=True)
                self.defaults[unit] = plan[0]
                self.tests.extend((product, argv) for argv in plan)
            metadata = json.loads(commands.require(
                product, ["cargo", "metadata", "--locked", "--no-deps", "--format-version=1"]))
            self.targets = _targets(metadata)
            self.ordinary_targets = {p["name"]: workspace.cargo_profiles(p)[1] for p in metadata["packages"]}
            self.target = Path(metadata["target_directory"])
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
        for unit, source in entries:
            source.refine(results[source.path.removeprefix("product/")])
            if source.mutants:
                self.window_sources[source.path] = unit

    def build(self, mode):
        extra = ["--noCheck"] if mode == "instrumented" else []
        build = self.commands.run(self.product, [*self.tsc, "--build", *extra, *self.units],
                                  limit=self.commands.build)
        if build.returncode:
            raise ValueError(f"TypeScript {mode} build failed (exit {build.returncode})")

    def owners(self, origin):
        return [unit for unit in self.units if origin.startswith(f"product/{unit}/")]

    def quick(self, package):
        spent = 0.0
        for seconds, harness in sorted((seconds, harness) for (name, harness), (seconds, ran)
                                       in self.timings.items()
                                       if name == package and ran and (name, harness) in self.targets):
            if spent + seconds > FIRST_STOP:
                break
            spent += seconds
            yield harness

    def regression(self, unit, harness):
        package = inherited.package(self.defaults[unit])
        seconds, ran = self.timings.get((package, harness), (0., 0))
        flags = self.targets.get((package, harness))
        if (ran and seconds <= FIRST_STOP and flags and flags[0] == "--test"
                and f"product/{unit}/{harness}" in self.changed_paths and harness not in self.quick(package)):
            return flags
        return None

    def quick_groups(self, unit):
        package = inherited.package(self.defaults[unit])
        expected, changed, others = {}, [], []
        for harness in self.quick(package):
            flags = self.targets[package, harness]
            if flags[0] == "--test" and f"product/{unit}/{harness}" in self.changed_paths:
                expected[harness] = self.timings[package, harness][1]
                changed.extend(flags)
            else:
                others.extend(flags)
        return expected, changed, others

    def prepare_window_stops(self):
        """Only try sibling tests that passed both in the full run and as this exact file group."""
        self.window_stops.clear()
        commands = dict(self.tests)
        for origin, unit in self.window_sources.items():
            cwd = self.product / unit
            counts = self.window_counts[cwd]
            source = Path(origin).relative_to(Path("product") / unit)
            folder = Path("dist") / source.parent
            expected = {}
            for file, ran in counts.items():
                target = Path(file)
                if (ran and target.parent == folder and re.fullmatch(r"[a-zA-Z0-9_./-]+", file)
                        and target.name.startswith(source.stem + ".")
                        and target.name.endswith((".test.js", ".test.mjs", ".test.cjs"))):
                    expected[file] = ran
            if not expected or sum(expected.values()) == sum(counts.values()):
                continue
            command = [*commands[cwd], *sorted(expected)]
            confirmed = {}
            start = time.monotonic()
            self.execute(cwd, command, "window control", inventory=confirmed)
            elapsed = time.monotonic() - start
            if confirmed != expected:
                raise ValueError(f"{origin}: changed Node test population in the separate control")
            if elapsed <= FIRST_STOP and 2 * elapsed <= self.commands.mutant:
                self.window_stops[origin] = cwd, command

    def prepare_feature_targets(self):
        """Check individual targets against the clean all-features run before any fault is inserted."""
        self.feature_targets.clear()
        self.feature_detectors.clear()
        qualified = {}
        for unit in sorted(self.changed):
            default = self.defaults[unit]
            package = inherited.package(default)
            harnesses = self.feature_runs.get(package, ())
            spent = 0.0
            for name, seconds, ran in sorted(harnesses, key=lambda item: item[1]):
                flags = self.targets.get((package, name))
                if not ran or not flags:
                    continue
                changed_test = flags[0] == "--test" and f"product/{unit}/{name}" in self.changed_paths
                if flags != ["--lib"] and not changed_test:
                    continue
                if spent + seconds > FIRST_STOP or 2 * seconds > self.commands.mutant:
                    break
                spent += seconds
                command = [*default, "--all-features", *flags]
                report, elapsed = self.execute(self.product, command, "feature control", complete=False)
                if [(target, count) for target, _, count in report.harnesses] != [(name, ran)]:
                    raise ValueError(f"{unit}: changed test population for all-features target {name}")
                if elapsed <= FIRST_STOP and 2 * elapsed <= self.commands.mutant:
                    qualified[package, name] = command
        self.feature_targets = qualified

    def prepare_mutations(self):
        """Check the time margin and any additional commands against the unmodified program."""
        self.require_margin()
        if not self.native:
            self.prepare_window_stops()
            return
        self.prepare_feature_targets()
        self.rebuilds.clear()
        for unit in self.units:
            default = self.defaults[unit]
            profile = len(workspace.OPTIMISED)
            if tuple(default[-profile:]) != workspace.OPTIMISED:
                continue
            expected, flags, _ = self.quick_groups(unit)
            # Why: Optimising can remove recursion or long loops. Never assume the ordinary build is usable.
            if not flags or set(flags[1::2]) - self.ordinary_targets[inherited.package(default)]:
                continue
            command = [*default[:-profile], *workspace.ORDINARY, *flags]
            report, seconds = self.rebuild(command, "rebuild")
            if sorted((name, ran) for name, _, ran in report.harnesses) != sorted(expected.items()):
                raise ValueError(f"{unit}: changed test population in the ordinary rebuild")
            if seconds <= FIRST_STOP and 2 * seconds <= self.commands.mutant:
                self.rebuilds[(*default, *flags)] = command

    def rebuild(self, command, mode, origin=None):
        try:
            return self.execute(self.product, command, mode, complete=False, origin=origin)
        except ValueError as error:
            raise ValueError(f"{inherited.package(command)} level 0 rebuild: {error}") from error

    def stops(self, origin, *, interruption=False):
        """Prioritize the mutation's own unit and its direct and indirect readers."""
        own = self.owners(origin)
        affected = selection.dependents(self.graph, set(own)) if own else set(self.units)
        remembered = []
        remaining = []
        for unit in own + [unit for unit in self.units if unit in affected and unit not in own]:
            argv = self.defaults[unit]
            package = inherited.package(argv)
            _, changed, others = self.quick_groups(unit)
            previous = self.detectors.get((origin, package))
            if changed:
                original = [*argv, *changed]
                if trial := self.rebuilds.get(tuple(original)):
                    yield self.product, trial
                yield self.product, original
            # Why: Only an inline test may reach a private error arm. Rebuilding every reader first
            # can exhaust the comparison budget before the owning library runs.
            if interruption and unit in own and "--lib" not in others and any(
                name == package and ran and self.targets.get((name, path)) == ["--lib"]
                for (name, path), (_, ran) in self.timings.items()
            ):
                yield self.product, argv
                continue
            if previous and (flags := self.regression(unit, previous)):
                remembered.append((self.product, [*argv, *flags]))
            if others:
                remaining.append((self.product, [*argv, *others]))
        # Why: Even an unchanged quick test can detect a fault on which a slower regression hangs.
        yield from remaining
        yield from remembered

    def execute(self, cwd, test, mode, *, complete=True, origin=None, inventory=None):
        argv = test
        if self.native:
            # Why: A cold build of many test targets must not consume the limit for running them.
            build = self.commands.run(cwd, [*test, "--no-run"], limit=self.commands.build)
            if build.returncode:
                if mode == "instrumented" and b"error[E0015]" in build.stderr:
                    raise ValueError("Rust instrumented build failed: runtime probe required in a const context")
                raise ValueError(f"Rust {mode} build failed (exit {build.returncode})")
            if self.detached:
                rust_inputs.feature_inputs(cwd, self.target, self.detached)
        else:
            reporter = "tap" if mode == "mutant" else Path(__file__).with_name("node-reporter.mjs").as_uri()
            if inventory is not None:
                reporter += "?files"
            first = test.index("--test") + 1
            argv = [*test[:first], "--test-reporter=" + reporter, *test[first:]]
        started = time.monotonic()
        result = self.commands.run(cwd, argv, limit=self.commands.mutant if mode == "mutant" else self.commands.test)
        if mode == "clean":
            command = " ".join(str(arg) for arg in test)
            if not self.native:
                command = f"{cwd.relative_to(self.product)} {command}"
            self.durations[command] = time.monotonic() - started
        admitted = inherited.admitted(argv, self.product) if self.native else None
        if mode == "mutant":
            def remember(harness):
                package = inherited.package(test)
                if "--all-features" in test:
                    target = self.feature_targets.get((package, harness))
                    owners = (inherited.package(self.defaults[unit]) for unit in self.owners(origin))
                    if target and package in owners:
                        self.feature_detectors[origin] = target
                for unit in self.units:
                    if inherited.package(self.defaults[unit]) == package and self.regression(unit, harness):
                        self.detectors[origin, package] = harness
                        break
            return killed(result, self.kind, admitted, complete=complete, on_failure=remember if origin else None)
        if inventory is not None and not result.returncode:
            inventory.update(window_files(cwd, result))
        passed = count(result, self.kind, mode, admitted, complete=complete)
        if inventory is not None and sum(inventory.values()) != passed:
            raise ValueError("incomplete Node test population")
        if not passed:
            unit = test[test.index("-p") + 1] if self.native else cwd.name
            raise ValueError(f"{self.kind}: no tests passed for {unit}")
        if mode in ("rebuild", "feature control"):
            return outcome(result, admitted, complete=complete), time.monotonic() - started
        if mode == "clean" and self.native:
            report = outcome(result, admitted)
            self.excluded.update((inherited.package(test), *key) for key in report.excluded)
            if test in self.defaults.values():
                for harness, seconds, ran in report.harnesses:
                    self.timings[inherited.package(test), harness] = seconds, ran
            elif test[-2:] == ["--all-features", "--all-targets"]:
                self.feature_runs[inherited.package(test)] = report.harnesses
        return passed

    def require_margin(self):
        """A mutant that is not detected must be able to finish: its timeout is a check failure, never a kill."""
        for command, seconds in self.durations.items():
            if 2 * seconds > self.commands.mutant:
                raise ValueError(f"{command}: an unmodified run of {seconds:.0f}s leaves no margin within the "
                                 f"{self.commands.mutant:g}s mutant limit")

    def run(self, mode, *, origin=None, interruption=False):
        """Run the whole plan; a mutant stops at its first detection, trying fast first stops before the plan."""
        if not self.native:
            self.build(mode)
        if mode == "mutant":
            plan = self.tests
            if not self.native and origin in self.window_stops:
                cwd, command = self.window_stops[origin]
                if self.execute(cwd, command, mode):
                    return True
            if self.native and origin:
                previous = self.feature_detectors.pop(origin, None)
                for cwd, test in self.stops(origin, interruption=interruption):
                    if test in self.defaults.values():
                        detected = self.execute(cwd, test, mode, origin=origin)
                        plan = [row for row in plan if row != (cwd, test)]
                    elif test in self.rebuilds.values():
                        detected = self.rebuild(test, mode, origin)
                    else:
                        detected = self.execute(cwd, test, mode, complete=False, origin=origin)
                    if detected:
                        return True
                # Why: A default test can detect a change on which the remembered feature target would hang.
                if previous and self.execute(self.product, previous, mode, complete=False, origin=origin):
                    return True
                # Why: The quick targets use the default build, which can omit the mutated code.
                owners = {inherited.package(self.defaults[unit]) for unit in self.owners(origin)}
                plan = sorted(plan, key=lambda row: not (
                    "--all-features" in row[1] and inherited.package(row[1]) in owners))
            return any(self.execute(cwd, test, mode, origin=origin) for cwd, test in plan)
        counts = []
        for cwd, test in self.tests:
            inventory = None
            if self.window_sources and mode == "clean":
                self.window_counts[cwd] = inventory = {}
            counts.append(self.execute(cwd, test, mode, inventory=inventory))
        if not counts:
            raise ValueError(f"{self.kind}: empty test plan")
        return counts


_LIBRARY = {"lib", "rlib", "dylib", "cdylib", "staticlib", "proc-macro"}


def _targets(metadata):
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
