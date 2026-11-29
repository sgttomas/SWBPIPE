"""A scheduled full run skips only an unchanged main and fails toward running."""
import os
from pathlib import Path
import subprocess
import sys

import pytest

import nightly_ci

ROOT = Path(__file__).resolve().parents[2]
A, B = "a" * 40, "b" * 40


def at(index):
    """A finish time for the index-th listed run, newest first, as GitHub lists them."""
    return f"2026-11-{20 - index:02d}T09:40:00Z"


def history(*runs):
    return {"total_count": len(runs), "workflow_runs": [
        {"head_sha": sha, "head_branch": branch, "conclusion": conclusion, "updated_at": at(index)}
        for index, (sha, branch, conclusion) in enumerate(runs)]}


def test_last_successful_sha_is_the_newest_success_on_main():
    assert nightly_ci.last_successful_sha(history()) is None
    assert nightly_ci.last_successful_sha(history((B, "main", "failure"), (A, "main", "success"))) is None
    assert nightly_ci.last_successful_sha(history((A, "main", "cancelled"), (A, "main", "success"))) is None
    assert nightly_ci.last_successful_sha(history((B, "main", None), (A, "main", "success"))) == A
    assert nightly_ci.last_successful_sha(history((B, "feature", "success"), (A, "main", "success"))) == A
    assert nightly_ci.last_successful_sha(history((B, "main", "success"), (A, "main", "success"))) == B
    for malformed in ({}, None, [], "x", {"workflow_runs": None}, {"workflow_runs": ["x"]},
                      history(("HEAD", "main", "success"))):
        with pytest.raises(ValueError):
            nightly_ci.last_successful_sha(malformed)


def test_schedule_skips_only_when_main_is_unchanged_since_the_last_success():
    assert nightly_ci.decide("schedule", A, A)[0] is False
    assert nightly_ci.decide("schedule", B, A)[0] is True
    assert nightly_ci.decide("schedule", A, None)[0] is True
    # An unavailable history runs rather than skipping coverage.
    assert nightly_ci.decide("schedule", A, A, lookup_error="HTTPError")[0] is True


def test_the_newest_finished_run_decides_whatever_started_it():
    """Runs of main share one concurrency group, so a run that skipped carries
    the verdict of the finished run it was decided from."""
    def runs(*entries):
        return {"workflow_runs": [{"head_sha": sha, "head_branch": "main", "conclusion": conclusion, "event": event,
                                   "updated_at": at(index)} for index, (sha, conclusion, event) in enumerate(entries)]}
    def skips(history):
        return not nightly_ci.decide("schedule", A, nightly_ci.last_successful_sha(history))[0]
    assert skips(runs((A, "success", "schedule")))
    assert skips(runs((A, "success", "workflow_dispatch"), (B, "success", "schedule")))
    # Runs recorded before the after-merge trigger was removed still count.
    assert skips(runs((A, "success", "push")))
    # A failed or cancelled run of the head does not let the schedule skip, so the suite runs nightly until one passes.
    for conclusion in ("failure", "cancelled", "timed_out"):
        assert not skips(runs((A, conclusion, "schedule"), (A, "success", "schedule")))
    # A success at an earlier commit does not cover a head that has moved.
    assert not skips(runs((B, "success", "schedule")))
    # Listing order is by creation: a re-run that fails keeps its place and still decides.
    rerun = {"workflow_runs": [
        {"head_sha": A, "head_branch": "main", "conclusion": "success", "event": "schedule", "updated_at": "2026-11-10T09:01:00Z"},
        {"head_sha": A, "head_branch": "main", "conclusion": "failure", "event": "schedule", "updated_at": "2026-11-10T11:00:00Z"}]}
    assert not skips(rerun)
    # A skipped scheduled run whose failed report job was re-run keeps its skip decision, so it
    # is not evidence and the manual failure before it still decides.
    repaired_skip = {"workflow_runs": [
        {"head_sha": A, "head_branch": "main", "conclusion": "success", "event": "schedule", "run_attempt": 2,
         "updated_at": "2026-11-10T12:00:00Z"},
        {"head_sha": A, "head_branch": "main", "conclusion": "failure", "event": "workflow_dispatch", "run_attempt": 1,
         "updated_at": "2026-11-10T11:00:00Z"},
        {"head_sha": A, "head_branch": "main", "conclusion": "success", "event": "workflow_dispatch", "run_attempt": 1,
         "updated_at": "2026-11-10T09:00:00Z"}]}
    assert not skips(repaired_skip)
    # Only a success is passed over: a later attempt that failed still decides, and a manual re-run counts.
    repaired_skip["workflow_runs"][0]["conclusion"] = "failure"
    repaired_skip["workflow_runs"][1]["conclusion"] = "success"
    assert not skips(repaired_skip)
    assert skips({"workflow_runs": [{"head_sha": A, "head_branch": "main", "conclusion": "success",
                                     "event": "workflow_dispatch", "run_attempt": 2, "updated_at": at(0)}]})
    with pytest.raises(ValueError):
        nightly_ci.last_successful_sha({"workflow_runs": [{"head_sha": A, "head_branch": "main", "conclusion": "success",
                                                           "event": "schedule", "run_attempt": "2", "updated_at": at(0)}]})


def test_dispatch_always_runs_and_other_events_are_refused():
    assert nightly_ci.decide("workflow_dispatch", A, A)[0] is True
    for event in ("push", "pull_request", "merge_group", "release", ""):
        with pytest.raises(ValueError):
            nightly_ci.decide(event, A, None)
    with pytest.raises(ValueError):
        nightly_ci.decide("schedule", "HEAD", None)


def test_cli_writes_the_decision_and_fails_toward_running_without_history(tmp_path):
    def run(event):
        output = tmp_path / f"{event}.out"
        env = {k: v for k, v in os.environ.items() if k not in {"GH_TOKEN", "GITHUB_REPOSITORY"}}
        # No token or repository: the history lookup fails, so the schedule still runs.
        subprocess.run([sys.executable, str(ROOT / "tools/software_workflow/nightly_ci.py"), "--event", event,
                        "--sha", A, "--workflow", "nightly-full-ci.yml"],
                       env={**env, "GITHUB_OUTPUT": str(output)}, check=True, capture_output=True)
        return output.read_text()
    assert run("schedule") == "run=true\n"
    assert run("workflow_dispatch") == "run=true\n"


def test_any_history_lookup_failure_fails_toward_running(tmp_path, monkeypatch):
    import http.client
    failures = [http.client.IncompleteRead(b"{"), ValueError("bad JSON"), OSError("network"),
                AttributeError("x"), TypeError("x")]
    for failure in failures:
        def fetch(*_args, _failure=failure):
            raise _failure
        output = tmp_path / "out"
        output.write_text("")
        monkeypatch.setattr(nightly_ci, "fetch_history", fetch)
        monkeypatch.setenv("GITHUB_REPOSITORY", "o/r")
        monkeypatch.setenv("GH_TOKEN", "t")
        monkeypatch.setenv("GITHUB_OUTPUT", str(output))
        monkeypatch.setattr(sys, "argv", ["nightly_ci.py", "--event", "schedule", "--sha", A,
                                          "--workflow", "nightly-full-ci.yml"])
        assert nightly_ci.main() == 0
        assert output.read_text() == "run=true\n", type(failure).__name__
    for document in (None, []):
        monkeypatch.setattr(nightly_ci, "fetch_history", lambda *_a, _d=document: _d)
        output.write_text("")
        nightly_ci.main()
        assert output.read_text() == "run=true\n"


def test_a_pass_then_a_failure_at_the_same_head_runs_again():
    """DEL-10-04 REQ-019: the night after a failed run of an unchanged head runs, whatever passed before it."""
    passed_then_failed = {"workflow_runs": [
        {"head_sha": A, "head_branch": "main", "conclusion": "failure", "event": "schedule", "updated_at": "2026-11-11T09:40:00Z"},
        {"head_sha": A, "head_branch": "main", "conclusion": "success", "event": "schedule", "updated_at": "2026-11-10T09:40:00Z"}]}
    assert nightly_ci.decide("schedule", A, nightly_ci.last_successful_sha(passed_then_failed))[0] is True
    # And the next pass at that head lets the following night skip.
    passed_then_failed["workflow_runs"].insert(0, {"head_sha": A, "head_branch": "main", "conclusion": "success",
                                                   "event": "workflow_dispatch", "updated_at": "2026-11-11T12:00:00Z"})
    assert nightly_ci.decide("schedule", A, nightly_ci.last_successful_sha(passed_then_failed))[0] is False


def _pages(runs, per_page, total=None):
    """A reader of an invented listing served `per_page` runs at a time, in creation order."""
    seen = []

    def read(url):
        page = int(dict(part.split("=") for part in url.split("?", 1)[1].split("&"))["page"])
        seen.append(page)
        return {"total_count": len(runs) if total is None else total,
                "workflow_runs": runs[(page - 1) * per_page:page * per_page]}
    return read, seen


def test_the_history_is_read_from_every_page_so_a_late_re_run_decides(monkeypatch):
    """A run created long ago and re-run most recently is listed on a later page; it still decides."""
    monkeypatch.setattr(nightly_ci, "PER_PAGE", 2)
    runs = [{"head_sha": A, "head_branch": "main", "conclusion": "success", "event": "schedule",
             "updated_at": f"2026-11-1{day}T09:40:00Z"} for day in (5, 4, 3, 2)]
    # The oldest-created run was re-run after all the others and failed.
    runs.append({"head_sha": A, "head_branch": "main", "conclusion": "failure", "event": "workflow_dispatch",
                 "updated_at": "2026-11-16T10:00:00Z"})
    read, seen = _pages(runs, 2)
    history = nightly_ci.fetch_history("https://api.invalid", "o/r", "nightly-full-ci.yml", "t", read=read)
    assert seen == [1, 2, 3] and len(history["workflow_runs"]) == 5
    assert nightly_ci.decide("schedule", A, nightly_ci.last_successful_sha(history))[0] is True
    # Reading the first page alone would have skipped.
    assert nightly_ci.decide("schedule", A, nightly_ci.last_successful_sha({"workflow_runs": runs[:2]}))[0] is False


def test_an_incomplete_or_endless_history_raises_so_the_suite_runs(monkeypatch):
    monkeypatch.setattr(nightly_ci, "PER_PAGE", 2)
    runs = [{"head_sha": A, "head_branch": "main", "conclusion": "success", "event": "schedule"}] * 3
    for total in (5, None):
        read, _ = _pages(runs, 2, total=5 if total else "x")
        with pytest.raises(ValueError):
            nightly_ci.fetch_history("https://api.invalid", "o/r", "w.yml", "t", read=read)
    monkeypatch.setattr(nightly_ci, "MAX_PAGES", 1)
    read, _ = _pages(runs, 2)
    with pytest.raises(ValueError):
        nightly_ci.fetch_history("https://api.invalid", "o/r", "w.yml", "t", read=read)


def test_a_latest_verdict_that_cannot_be_established_runs_the_suite():
    """DEL-10-04 REQ-019 (round-1 finding T5a): a pass and a failure of the same head that tie at the API's
    precision, and a finished run with no readable time, never let a scheduled run skip."""
    def entry(conclusion, updated_at, sha=A, event="schedule"):
        return {"head_sha": sha, "head_branch": "main", "conclusion": conclusion, "event": event, "updated_at": updated_at}
    tie = "2026-11-20T09:40:00Z"
    for order in ((entry("success", tie), entry("failure", tie)), (entry("failure", tie), entry("success", tie))):
        assert nightly_ci.last_successful_sha({"workflow_runs": list(order)}) is None
    # Two passes of one head at one time agree, and that verdict stands.
    assert nightly_ci.last_successful_sha({"workflow_runs": [entry("success", tie), entry("success", tie, event="workflow_dispatch")]}) == A
    # Passes of different heads at one time do not agree on the head.
    assert nightly_ci.last_successful_sha({"workflow_runs": [entry("success", tie), entry("success", tie, sha=B)]}) is None
    for missing in (None, "", "yesterday", "2026-11-20T09:40:00"):
        listing = {"workflow_runs": [entry("success", "2026-11-21T09:40:00Z"), entry("failure", missing)]}
        if missing is None:
            del listing["workflow_runs"][1]["updated_at"]
        with pytest.raises(ValueError):
            nightly_ci.last_successful_sha(listing)
    # Through the decision: an unreadable history runs.
    assert nightly_ci.decide("schedule", A, None)[0] is True
