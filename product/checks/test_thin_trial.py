"""Exercise loss of each protection in the disposable readback."""
import json
from pathlib import Path
import subprocess

import pytest

from product.checks import thin_trial, verdict


ROOT = Path(__file__).resolve().parents[2]


def test_client_saves_reopens_and_reports_the_checked_out_head(monkeypatch):
    head = subprocess.check_output(["git", "rev-parse", "HEAD"], cwd=ROOT).strip()
    folders = []
    readings = []
    invocations = set()
    run = thin_trial._run

    def inspect(folder, *args):
        folders.append(folder)
        invocations.add(args[1])
        run(folder, *args)
        readings.append((json.loads((folder / "line.json").read_bytes()),
                         (folder / "observation.txt").read_bytes()))

    monkeypatch.setattr(thin_trial, "_run", inspect)
    assert thin_trial.drill(ROOT) == len(set(folders)) == len(invocations) == 13
    assert all(not folder.exists() for folder in folders)
    observed = []
    for saved, raw in readings:
        revision, invocation, reading = raw.split(b"\n", 2)
        assert saved.pop("invocation") == invocation.decode() and invocation.decode() in invocations
        observed.append((saved, revision + b"\n" + reading))
    assert observed == [
        ({"point": "Tip", "force_y": -12}, head + b"\nTip Y: -12 N\n"),
        ({"point": "Tip", "force_y": 12}, head + b"\nTip Y: +12 N\n"),
    ]


@pytest.mark.parametrize("disabled", [
    "missing observation", "empty observation", "wrong revision", "wrong reading", "reused observation", "wrong invocation",
])
def test_disabled_artifact_guard_fails_drill(monkeypatch, disabled):
    require = thin_trial._require

    def weakened(condition, reason):
        if reason != disabled:
            require(condition, reason)

    monkeypatch.setattr(thin_trial, "_require", weakened)
    with pytest.raises(ValueError, match=disabled):
        thin_trial.drill(ROOT)


def test_ignored_exit_fails_drill(monkeypatch):
    run = subprocess.run

    def ignored_exit(*args, **kwargs):
        result = run(*args, **kwargs)
        if result.returncode == 7:
            result.returncode = 0
        return result

    monkeypatch.setattr(subprocess, "run", ignored_exit)
    with pytest.raises(ValueError, match="accepted exit status 7"):
        thin_trial.drill(ROOT)


@pytest.mark.parametrize("weakness", ["absent", "zero", "failed", "skipped"])
def test_ignored_summary_fails_drill(monkeypatch, weakness):
    external = verdict._external

    def weakened(out, err):
        lines = list(out)
        if not lines and weakness == "absent":
            return 1
        if lines:
            summary = json.loads(lines[-1])
            if weakness == "zero" and not summary["passed"]:
                return 1
            if weakness in ("failed", "skipped") and summary[weakness]:
                return 1
        return external(iter(lines), err)

    monkeypatch.setattr(verdict, "_external", weakened)
    with pytest.raises(ValueError, match="Fixture client accepted"):
        thin_trial.drill(ROOT)


def test_client_replays_prior_observation_during_a_fresh_call(monkeypatch):
    run = thin_trial._run
    first = None
    replayed = False

    def inspect(folder, head, invocation, command, expected):
        nonlocal first, replayed
        artifact = folder / "observation.txt"
        fresh = not artifact.exists()
        try:
            run(folder, head, invocation, command, expected)
        except ValueError as error:
            if str(error) == "wrong invocation":
                assert fresh and artifact.read_bytes() == first
                revision, prior, reading = first.split(b"\n", 2)
                assert revision == head.encode() and reading == expected and prior != invocation.encode()
                replayed = True
            raise
        if first is None:
            first = artifact.read_bytes()

    monkeypatch.setattr(thin_trial, "_run", inspect)
    thin_trial.drill(ROOT)
    assert replayed
