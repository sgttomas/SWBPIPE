"""Require a terminal result from each selected command, even on exit zero."""
from __future__ import annotations

from collections.abc import Iterator
from contextlib import contextmanager
from dataclasses import dataclass, field
import json
import os
from pathlib import Path
import re
import shutil
import subprocess
import tempfile
from typing import BinaryIO

from . import hash_corpus, inherited

_INHERITED = ("RUSTFLAGS", "CARGO_BUILD_RUSTFLAGS", "RUSTDOCFLAGS", "CARGO_BUILD_RUSTDOCFLAGS", "RUSTC_WRAPPER",
              "RUSTC_WORKSPACE_WRAPPER", "RUSTC_BOOTSTRAP", "RUSTC", "RUSTDOC", "CARGO_BUILD_RUSTC",
              "CARGO_BUILD_RUSTDOC", "CARGO_BUILD_TARGET", "CARGO_INCREMENTAL")


def isolate_cargo(env: dict[str, str], argv: list[str] = ()) -> dict[str, str]:
    """Drop inherited settings that would change what a Cargo command compiles or runs, and enforce its profile.

    Every compilation keeps debug assertions and overflow checks without debug information, and a test command
    runs at the optimisation level it declares, whatever a manifest, a package override or any Cargo
    configuration says.
    """
    for key in list(env):
        if (key in _INHERITED or key.startswith("CARGO_PROFILE_")
                or (key.startswith("CARGO_TARGET_") and key != "CARGO_TARGET_DIR")):
            env.pop(key)
    flags = ["-Cdebug-assertions=on", "-Coverflow-checks=on", "-Cdebuginfo=0"]
    levels = [str(arg).removeprefix("profile.test.opt-level=") for arg in argv
              if str(arg).startswith("profile.test.opt-level=")]
    if len(levels) > 1 or not set(levels) <= {"0", "2"}:
        raise ValueError(f"ambiguous test optimisation level in {' '.join(map(str, argv))}")
    flags += [f"-Copt-level={level}" for level in levels]
    # Why: Encoded flags come after every profile setting and take precedence over all other flag sources.
    env["CARGO_ENCODED_RUSTFLAGS"] = "\x1f".join(flags)
    env["CARGO_ENCODED_RUSTDOCFLAGS"] = ""
    # Why: Incremental caches of the whole suite exceed a standard runner's disk; one build of each target suffices.
    env["CARGO_INCREMENTAL"] = "0"
    # Why: An empty wrapper setting in the environment overrides any configured compiler wrapper.
    env["CARGO_BUILD_RUSTC_WRAPPER"] = env["CARGO_BUILD_RUSTC_WORKSPACE_WRAPPER"] = ""
    return env


LIBRARIES = "SWBPIPE_LIBRARIES"


def forget_product(product: Path, target: Path) -> None:
    """Keep only what Cargo built from locked third-party packages. Anything else in the folder goes."""
    # Why: `cargo clean --workspace` leaves local packages outside the workspace and some outputs of build scripts.
    command = ["cargo", "metadata", "--locked", "--all-features", "--format-version=1"]
    # Why: Cargo's notice of a wait must not join the progress dots of the unittest that called this.
    found = subprocess.run(command, cwd=product, env=isolate_cargo(dict(os.environ)), capture_output=True)
    if found.returncode:
        raise ValueError(f"Cannot tell libraries from the product in {target}: {found.stderr.decode(errors='replace')[-1200:]}")
    data = json.loads(found.stdout)
    own = {package["name"] for package in data["packages"] if package["source"] is None}
    others = [package for package in data["packages"] if package["source"] and package["name"] not in own]
    names = {package["name"] for package in others}

    def stems(packages):
        targets = {item["name"].replace("-", "_") for package in packages for item in package["targets"]}
        return targets | {"lib" + name for name in targets}

    crates = stems(others) - stems(package for package in data["packages"] if package["source"] is None)
    kept = {".fingerprint": names, "build": names, "deps": crates}
    for profile in list(target.iterdir()):
        if not (profile / ".fingerprint").is_dir() or profile.is_symlink():
            _remove(profile)
            continue
        for folder in list(profile.iterdir()):
            if folder.name not in kept or folder.is_symlink():
                _remove(folder)
                continue
            for path in list(folder.iterdir()):
                name = re.fullmatch(r"(.+)-[0-9a-f]{16}(?:\..+)?", path.name)
                if not name or name[1] not in kept[folder.name]:
                    _remove(path)


def _remove(path: Path) -> None:
    if path.is_dir() and not path.is_symlink():
        shutil.rmtree(path)
    else:
        path.unlink()


@contextmanager
def libraries(folder: Path | None):
    """Name one Cargo folder to the checks started here, which take it in turn, or none if they overlap."""
    previous = os.environ.pop(LIBRARIES, None)
    if folder is not None:
        os.environ[LIBRARIES] = str(folder)
    try:
        yield
    finally:
        os.environ.pop(LIBRARIES, None)
        if previous is not None:
            os.environ[LIBRARIES] = previous


def library_target(product: Path, private: Path) -> Path:
    """The Cargo folder this job's checks take in turn, or a private one outside such a job.

    Every check exports and often alters the product, so none may run a program or library that another built.
    """
    if not (shared := os.environ.get(LIBRARIES)):
        return private
    target = Path(shared)
    if target.exists():
        forget_product(product, target)
    return target


def pytest_sessionfinish(session, exitstatus):
    """Loaded only for repository regressions. JUnit omits deselections."""
    reporter = session.config.pluginmanager.get_plugin("terminalreporter")
    if exitstatus or reporter is None:
        return
    stats = reporter.stats
    passed = len(stats.get("passed", ()))
    if passed == session.testscollected and not any(
        stats.get(key) for key in ("failed", "error", "skipped", "deselected", "xfailed", "xpassed")
    ):
        session.config.add_cleanup(lambda: print(f"SWBPIPE pytest {passed}"))


def _lines(stream: BinaryIO) -> Iterator[str]:
    stream.seek(0)
    for raw in stream:
        if line := raw.decode("utf-8").strip():
            yield line


def _diagnostic(line: str) -> None:
    # Reserve result lines for the one terminal result, on its own stream.
    if re.match(r"(?i)(?:\{|ran\b|ok\b|fail(?:ed)?\b|skipped\b|cancelled\b|error\b|test result:|"
                r"running \d+ tests?\b|SWBPIPE (?:pytest|node)\b|\d+ (?:failed|skipped|deselected)\b)", line):
        raise ValueError(f"unexpected additional test result: {line[:160]}")


def _terminal(lines: Iterator[str]) -> str:
    last = ""
    for line in lines:
        _diagnostic(last)
        last = line
    return last


def _harness(line: str) -> str | None:
    launch = re.fullmatch(r"Running (?:unittests )?(\S+) \(.+\)", line)
    return launch[1] if launch else None


@dataclass
class Outcome:
    passed: int = 0
    excluded: list[tuple[str, str]] = field(default_factory=list)


_NOTICE = re.compile(r"test .+ has been running for over [0-9]+ seconds")
_DOCTESTS_END = re.compile(r"all doctests ran in \d+\.\d+s; merged doctests compilation took \d+\.\d+s")


def cargo_outcome(out: list[str], err: list[str], admitted=None, *, complete: bool = True) -> Outcome:
    """Pair each result block with the harness Cargo launched for it and check every block in full.

    An ignored test passes nothing. It is admitted only as an inherited exclusion registered for the
    harness that reports it, with its registered reason, and every registered one must be reported.
    """
    admitted = admitted or {}
    harnesses = []
    for line in err:
        _diagnostic(line)
        if line.startswith(("Running ", "Doc-tests ")):
            harnesses.append(_harness(line) if line.startswith("Running ") else None)
    outcome = Outcome()
    seen = set()
    index = suites = 0
    while index < len(out):
        line = out[index]
        if suites and harnesses and harnesses[-1] is None and _DOCTESTS_END.fullmatch(line):
            if index != len(out) - 1:
                raise ValueError("unexpected output after doctests")
            break
        start = re.fullmatch(r"running (\d+) tests?", line)
        if not start:
            raise ValueError(f"expected Cargo test count, got {line[:160]}")
        if suites < len(harnesses):
            harness = harnesses[suites]
        elif harnesses and harnesses[-1] is None:
            harness = None
        else:
            raise ValueError("Cargo test result without a launched harness")
        index += 1
        ok = ignored = 0
        for _ in range(int(start[1])):
            while index < len(out) and _NOTICE.fullmatch(out[index]):
                index += 1
            result = out[index] if index < len(out) else ""
            index += 1
            if re.fullmatch(r"test .+ \.\.\. ok", result):
                ok += 1
                continue
            exclusion = re.fullmatch(r"test (\S+) \.\.\. ignored, (.+)", result)
            key = (harness, exclusion[1]) if exclusion else None
            if not exclusion or admitted.get(key) != exclusion[2] or key in seen:
                raise ValueError(f"missing or unsuccessful Cargo test: {result[:160]}")
            seen.add(key)
            ignored += 1
        summary = out[index] if index < len(out) else ""
        index += 1
        expected = rf"test result: ok\. {ok} passed; 0 failed; {ignored} ignored; "
        match = re.fullmatch(expected + r"0 measured; 0 filtered out; finished in (\d+\.\d+)s", summary)
        if not match:
            raise ValueError(f"missing or inconsistent Cargo summary: {summary[:160]}")
        outcome.passed += ok
        suites += 1
    launched = harnesses[:suites]
    if not suites or suites < len(harnesses):
        raise ValueError("missing Cargo test result")
    expected = {key for key in admitted if complete or key[0] in launched}
    if missing := sorted(expected - seen):
        raise ValueError(f"inherited ignored test not reported as ignored: {missing[0][0]} {missing[0][1]}")
    outcome.excluded = sorted(seen)
    return outcome


def _cargo(out: Iterator[str], err: Iterator[str], admitted=None, *, complete: bool = True) -> int:
    return cargo_outcome(list(out), list(err), admitted, complete=complete).passed


def _unique(pairs):
    result = dict(pairs)
    if len(result) != len(pairs):
        raise ValueError("duplicate test result keys")
    return result


def _external(out: Iterator[str], err: Iterator[str]) -> int:
    last = _terminal(out)
    if last.startswith("{"):
        for line in err:
            _diagnostic(line)
        counts = json.loads(last, object_pairs_hook=_unique)
        if (set(counts) != {"passed", "failed", "skipped"} or
                any(type(v) is not int for v in counts.values()) or
                counts["passed"] <= 0 or counts["failed"] != 0 or counts["skipped"] != 0):
            raise ValueError("invalid or unsuccessful JSON test result")
        return counts["passed"]

    _diagnostic(last)
    progress = 0
    for line in err:
        ran = re.fullmatch(r"Ran ([1-9][0-9]*) (tests?) in [0-9]+(?:\.[0-9]+)?s", line)
        if ran:
            count = int(ran[1])
            if (ran[2] == ("test" if count == 1 else "tests") and progress in (0, count)
                    and next(err, None) == "OK" and next(err, None) is None):
                return count
            break
        # Quiet unittest has no progress, default prints dots, verbose prints names.
        if re.fullmatch(r"[.sEFxu]+", line):
            if line.strip("."):
                raise ValueError(f"unsuccessful unittest progress: {line}")
            progress += len(line)
        elif " ... " in line:
            if not line.endswith(" ... ok"):
                raise ValueError(f"unsuccessful unittest: {line[:160]}")
            progress += 1
        _diagnostic(line)
    raise ValueError("expected terminal unittest OK on stderr or passing JSON on stdout")


def _result(kind: str, out: Iterator[str], err: Iterator[str], admitted=None, *, complete: bool = True) -> int:
    if kind == "cargo":
        return _cargo(out, err, admitted, complete=complete)
    if kind == "external":
        return _external(out, err)
    for line in err:
        _diagnostic(line)
    last = _terminal(out)
    marker = re.fullmatch(rf"SWBPIPE {kind} (0|[1-9]\d*)", last)
    if not marker:
        raise ValueError(f"missing or unsuccessful {kind} result")
    return int(marker[1])


def _failed(stream: BinaryIO) -> str:
    # Why: A failure in an early test program can lie far above the tail of the log.
    stream.seek(0)
    lines = (raw.decode("utf-8", errors="replace").strip() for raw in stream)
    return "".join(f"{line}\n" for line in lines if re.fullmatch(r"test .+ \.\.\. FAILED", line))


def _tail(stream: BinaryIO) -> str:
    stream.seek(max(0, stream.seek(0, os.SEEK_END) - 3000))
    return stream.read().decode("utf-8", errors="replace").strip()


@dataclass(frozen=True)
class Execution:
    argv: tuple[str, ...]
    kind: str
    empty_ok: bool
    passed: int


def run(argv: list[str], cwd: Path, kind: str, *, empty_ok: bool = False, corpus=None) -> Execution:
    """Only planned, empty build units can report a successful zero count."""
    env = dict(os.environ, NO_COLOR="1", CARGO_TERM_COLOR="never")
    env.pop("FORCE_COLOR", None)
    command = argv
    if not argv or kind not in {"cargo", "node", "external", "pytest"}:
        raise ValueError(f"missing test command or unknown runner {kind!r}")
    if kind == "cargo":
        isolate_cargo(env, argv)
    elif kind == "node":
        env["npm_config_loglevel"] = "silent"
        reporter = Path(__file__).resolve().with_name("node-reporter.mjs")
        command = [*argv, "--", f"--test-reporter={reporter.as_uri()}"]
    elif kind == "pytest":
        plugins = env.get("PYTEST_PLUGINS", "").split(",")
        if __name__ not in plugins:
            env["PYTEST_PLUGINS"] = ",".join(filter(None, [*plugins, __name__]))
        root = str(Path(__file__).resolve().parents[2])
        env["PYTHONPATH"] = os.pathsep.join(filter(None, [root, env.get("PYTHONPATH")]))

    # Drain both streams independently without keeping whole build logs in memory.
    with hash_corpus.bind(env, command, corpus), tempfile.TemporaryFile() as out, tempfile.TemporaryFile() as err:
        try:
            result = subprocess.run(command, cwd=cwd, env=env, stdout=out, stderr=err)
            if result.returncode:
                raise ValueError(f"exit status {result.returncode}")
            excluded = []
            if kind == "cargo":
                report = cargo_outcome(list(_lines(out)), list(_lines(err)), inherited.admitted(argv, Path(cwd)))
                passed, excluded = report.passed, report.excluded
            else:
                passed = _result(kind, _lines(out), _lines(err))
            if not passed and not (empty_ok and kind in {"node", "cargo"}):
                raise ValueError("no tests passed")
        except (OSError, ValueError, RecursionError) as error:
            raise ValueError(f"{' '.join(argv)}: {error}\n{_failed(out)}{_tail(out)}\n{_tail(err)}") from error
    print(f"{' '.join(argv)}: {passed} passed", flush=True)
    for harness, test in excluded:
        print(f"  inherited exclusion, not run and not counted: {harness} {test}", flush=True)
    return Execution(tuple(argv), kind, empty_ok, passed)
