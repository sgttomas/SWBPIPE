"""Require a terminal result from each selected command, even on exit zero."""
from __future__ import annotations

from collections.abc import Iterator
import json
import os
from pathlib import Path
import re
import subprocess
import tempfile
from typing import BinaryIO

from . import hash_corpus, inherited

RUST_FLAGS = ("RUSTFLAGS", "CARGO_ENCODED_RUSTFLAGS", "CARGO_BUILD_RUSTFLAGS")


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
    """Name the harness source a launch line runs; doctests and unrecognised launches admit no exclusion."""
    launch = re.fullmatch(r"Running (?:unittests )?(\S+) \(.+\)", line)
    return launch[1] if launch else None


def _cargo(out: Iterator[str], err: Iterator[str], admitted=None, *, complete: bool = True) -> int:
    """One package can run several harnesses, including merged doctests.

    An ignored test passes nothing. It is admitted only as an inherited exclusion registered for the
    harness that reports it, with its registered reason, and every registered one must be reported.
    """
    admitted = admitted or {}
    harnesses = []
    for line in err:
        _diagnostic(line)
        if line.startswith(("Running ", "Doc-tests ")):
            harnesses.append(_harness(line) if line.startswith("Running ") else None)
    total = suites = 0
    seen = set()
    for line in out:
        if suites and re.fullmatch(r"all doctests ran in \d+\.\d+s; merged doctests compilation took \d+\.\d+s", line):
            if next(out, None) is not None:
                raise ValueError("unexpected output after doctests")
            break
        start = re.fullmatch(r"running (\d+) tests?", line)
        if not start:
            raise ValueError(f"expected Cargo test count, got {line[:160]}")
        harness = harnesses[suites] if suites < len(harnesses) else None
        count = int(start[1])
        ignored = 0
        for _ in range(count):
            result = next(out, "")
            # libtest emits progress notices for long-running tests. A
            # notice does not complete the test or satisfy the count.
            while re.fullmatch(r"test .+ has been running for over [0-9]+ seconds", result):
                result = next(out, "")
            if re.fullmatch(r"test .+ \.\.\. ok", result):
                continue
            exclusion = re.fullmatch(r"test (\S+) \.\.\. ignored, (.+)", result)
            key = (harness, exclusion[1]) if exclusion else None
            if not exclusion or admitted.get(key) != exclusion[2] or key in seen:
                raise ValueError(f"missing or unsuccessful Cargo test: {result[:160]}")
            seen.add(key)
            ignored += 1
        summary = next(out, "")
        if not re.fullmatch(rf"test result: ok\. {count - ignored} passed; 0 failed; {ignored} ignored; "
                            r"0 measured; 0 filtered out; finished in \d+\.\d+s", summary):
            raise ValueError(f"missing or inconsistent Cargo summary: {summary[:160]}")
        suites += 1
        total += count - ignored
    if not suites or suites < len(harnesses):
        raise ValueError("missing Cargo test result")
    # Why: A focused run reports only the harnesses it selected; each launched one still owes its whole set.
    expected = {key for key in admitted if complete or key[0] in harnesses[:suites]}
    if missing := sorted(expected - seen):
        raise ValueError(f"inherited ignored test not reported as ignored: {missing[0][0]} {missing[0][1]}")
    return total


def durations(stdout: bytes, stderr: bytes) -> list[tuple[str, float]]:
    """Each named harness's reported time, from a Cargo result already accepted by the reader."""
    launches = [_harness(line.strip()) for line in stderr.decode("utf-8").splitlines()
                if line.strip().startswith(("Running ", "Doc-tests "))]
    seconds = re.findall(r"(?m)^test result: ok\. .* finished in (\d+\.\d+)s$", stdout.decode("utf-8"))
    return [(harness, float(time)) for harness, time in zip(launches, seconds) if harness]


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


def _tail(stream: BinaryIO) -> str:
    stream.seek(max(0, stream.seek(0, os.SEEK_END) - 3000))
    return stream.read().decode("utf-8", errors="replace").strip()


def run(argv: list[str], cwd: Path, kind: str, *, empty_ok: bool = False, corpus=None) -> None:
    """Only planned, empty build units can report a successful zero count."""
    env = dict(os.environ, NO_COLOR="1", CARGO_TERM_COLOR="never")
    env.pop("FORCE_COLOR", None)
    command = argv
    if not argv or kind not in {"cargo", "node", "external", "pytest"}:
        raise ValueError(f"missing test command or unknown runner {kind!r}")
    if kind == "cargo":
        # Why: The test command chooses the profile; an inherited override would change what runs.
        for key in [k for k in env if k.startswith("CARGO_PROFILE_") or k in RUST_FLAGS]:
            env.pop(key)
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
            admitted = inherited.admitted(argv, Path(cwd)) if kind == "cargo" else None
            passed = _result(kind, _lines(out), _lines(err), admitted)
            if not passed and not (empty_ok and kind in {"node", "cargo"}):
                raise ValueError("no tests passed")
        except (OSError, ValueError, RecursionError) as error:
            raise ValueError(f"{' '.join(argv)}: {error}\n{_tail(out)}\n{_tail(err)}") from error
    print(f"{' '.join(argv)}: {passed} passed", flush=True)
