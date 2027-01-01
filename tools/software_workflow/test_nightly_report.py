"""Nightly verdict and main failure reporting against invented GitHub histories (DEL-01-01 VER-010)."""
from datetime import datetime, timedelta, timezone
import json
import re
from urllib.parse import parse_qs, urlsplit

import pytest

import nightly_report

A, B = "a" * 40, "b" * 40
REPO = "o/r"
BOT = {"login": "github-actions[bot]"}
NOW = datetime(2026, 12, 1, 12, 0, tzinfo=timezone.utc)
TIMED_OUT = [{"annotation_level": "failure", "message": "The job has exceeded the maximum execution time of 1h30m0s"}]
CANCELLED = [{"annotation_level": "failure", "message": "The operation was canceled."}]


def needs(**results):
    """The full run's job results: every job succeeded, unless named otherwise."""
    return {name: {"result": results.get(name.replace("-", "_"), "success")} for name in nightly_report.FULL_RUN_JOBS}


def job(name, conclusion, steps=(), job_id=1, status="completed", took=10):
    return {"id": job_id, "name": name, "status": status, "conclusion": conclusion,
            "started_at": "2026-11-10T09:00:00Z", "completed_at": f"2026-11-10T09:{took:02d}:30Z",
            "html_url": f"https://github.com/{REPO}/actions/runs/7/job/{job_id}",
            "steps": [{"name": step, "conclusion": result} for step, result in steps]}


def test_every_job_of_the_full_run_is_required_to_have_succeeded():
    """Round-2 decision: no skip, so a skipped job is not a pass; each job is required by name (finding T5b)."""
    assert nightly_report.outcome(needs()) == (False, "every job of the full run succeeded")
    for name in nightly_report.FULL_RUN_JOBS:
        for result in ("failure", "cancelled", "skipped", "timed_out", None):
            failed, summary = nightly_report.outcome(needs(**{name.replace("-", "_"): result}))
            assert failed and name in summary, (name, result)
        missing = needs()
        del missing[name]
        assert nightly_report.outcome(missing) == (True, "the job results could not be read")
    for unreadable in (None, [], "x", {}):
        assert nightly_report.outcome(unreadable)[0] is True
    assert nightly_report.outcome({**needs(), "added": {"result": "failure"}})[0] is True
    assert nightly_report.outcome({**needs(), "workspace": None})[0] is True


def test_the_verdict_step_fails_the_run_unless_it_passed(monkeypatch):
    from test_hosted_ci_workflows import ATTEMPT, add_workspace

    complete = needs()
    for key, value in ATTEMPT.items():
        monkeypatch.setenv(key, value)
    add_workspace(complete, "schedule")
    complete["repository-regressions"]["outputs"] = {"checks": f"checks:{A}:{B}:{A}:selected:native,reference,window,panels:" + "e" * 64}
    complete["declarations"]["outputs"] = {
        part: f"{part}:{A}:{B}:{A}:selected:native,reference,window,panels:" + "e" * 64 for part in ("native", "reference", "window", "panels")
    }
    complete["numerical"]["outputs"] = {
        kind + "_" + side: f"{side}:{A}:{B}:" + value
        for kind in ("clean", "worker") for side, value in (("base", "c" * 64), ("head", "d" * 64))
    }
    monkeypatch.setenv("HEAD_SHA", B)
    monkeypatch.setenv("BASE_SHA", "")
    monkeypatch.setenv("GITHUB_EVENT_NAME", "schedule")
    for results, code in ((complete, 0), (needs(), 1), (needs(workspace="failure"), 1), (needs(workspace="skipped"), 1),
                          (needs(repository_regressions="cancelled"), 1), (needs(safety="skipped"), 1),
                          (needs(safety="failure"), 1), (needs(numerical="failure"), 1),
                          (needs(numerical="skipped"), 1), (needs(numerical="cancelled"), 1),
                          ({k: v for k, v in needs().items() if k != "numerical"}, 1), ("not json", 1), ({}, 1)):
        monkeypatch.setenv("RESULTS", results if isinstance(results, str) else json.dumps(results))
        assert nightly_report.main(["verdict"]) == code, results


def at(hours):
    """A time `hours` before NOW."""
    return (NOW - timedelta(hours=hours)).strftime("%Y-%m-%dT%H:%M:%SZ")


def run(run_id, conclusion="failure", sha=A, workflow="governance-harness", event="push", branch="main", attempt=1,
        finished=5, repository=REPO):
    return {"id": run_id, "run_attempt": attempt, "name": workflow, "head_sha": sha, "head_branch": branch,
            "event": event, "status": "completed", "conclusion": conclusion, "created_at": at(finished + 1),
            "updated_at": at(finished), "head_repository": {"full_name": repository}}


class History:
    """An invented GitHub: the watched workflows' runs (with earlier attempts of re-runs), the `nightly` issues with
    their comments, and the writes made. Unknown paths fail the test."""

    def __init__(self, runs=(), attempts=None, issues=(), comments=None, jobs=None, observer_created=at(24 * 60),
                 fail=()):
        self.runs, self.attempts = list(runs), dict(attempts or {})
        self.issues, self.comments = [dict(entry) for entry in issues], {k: list(v) for k, v in (comments or {}).items()}
        self.jobs, self.observer_created, self.fail = jobs or {}, observer_created, set(fail)
        self.writes, self.reads = [], []

    def __call__(self, method, path, payload=None):
        for name in self.fail:
            if name in path:
                raise OSError("unavailable")
        if method == "POST":
            self.writes.append((path, payload))
            if path.endswith("/issues"):
                created = {"number": 100 + len(self.writes), "state": "open", "body": payload["body"],
                           "labels": [{"name": name} for name in payload["labels"]], "user": BOT}
                self.issues.append(created)
                return created
            number = int(path.split("/issues/")[1].split("/")[0])
            self.comments.setdefault(number, []).append({"body": payload["body"], "user": BOT})
            return {"id": 1}
        self.reads.append(path)
        url = urlsplit(path)
        query = {key: values[0] for key, values in parse_qs(url.query).items()}
        if url.path == f"/repos/{REPO}/actions/workflows/main-watch.yml":
            return {"created_at": self.observer_created}
        if re.fullmatch(rf"/repos/{REPO}/actions/workflows/[\w.-]+\.yml/runs", url.path):
            name = nightly_report.WATCHED[url.path.split("/")[-2]]
            assert query["branch"] == "main" and query["status"] == "completed"
            since, until = query["created"].split("..")
            listed = [entry for entry in self.runs if entry["name"] == name and entry["head_branch"] == "main"
                      and since <= entry["created_at"] <= until]
            page = int(query["page"])
            assert page <= 10, "GitHub limits a filtered listing to the first 1,000 results"
            return {"total_count": len(listed), "workflow_runs": listed[(page - 1) * 100:page * 100]}
        match = re.fullmatch(rf"/repos/{REPO}/actions/runs/(\d+)/attempts/(\d+)", url.path)
        if match:
            return self.attempts[(int(match.group(1)), int(match.group(2)))]
        match = re.fullmatch(rf"/repos/{REPO}/actions/runs/(\d+)/attempts/(\d+)/jobs", url.path)
        if match:
            jobs = self.jobs.get((int(match.group(1)), int(match.group(2))), [])
            return {"jobs": jobs, "total_count": len(jobs)}
        if url.path == f"/repos/{REPO}/issues":
            assert query["state"] == "all" and query["labels"] == "nightly"
            return [entry for entry in self.issues if entry.get("updated_at", at(0)) >= query["since"]][
                (int(query["page"]) - 1) * 100:int(query["page"]) * 100]
        match = re.fullmatch(rf"/repos/{REPO}/issues/(\d+)/comments", url.path)
        if match:
            return self.comments.get(int(match.group(1)), [])[(int(query["page"]) - 1) * 100:int(query["page"]) * 100]
        if url.path.endswith("/annotations"):
            return TIMED_OUT
        if url.path.endswith("/pulls"):
            return []
        raise AssertionError(path)


def reconcile(monkeypatch, history):
    monkeypatch.setattr(nightly_report, "api", history)
    monkeypatch.setattr(nightly_report, "RETRY_DELAYS", (0, 0))
    return nightly_report.reconcile(REPO, NOW)


def commit_issue(number, sha, state="open", closed=None, runs=(), user=BOT):
    """An issue for commit `sha`, written as the reporter writes one: the commit marker, then the run marker."""
    body = "\n".join([nightly_report.marker(sha), *(nightly_report.run_marker(*key) for key in runs[:1]), "", "text"])
    return {"number": number, "state": state, "labels": [{"name": "nightly"}], "body": body, "closed_at": closed,
            "updated_at": closed or at(1), "user": user}


def comment(sha, key, user=BOT):
    return {"body": f"{nightly_report.marker(sha)}\n{nightly_report.run_marker(*key)}\n\ntext", "user": user}


@pytest.mark.parametrize("workflow,event", [
    ("governance-harness", "push"), ("governance-harness", "workflow_dispatch"),
    ("nightly-full-ci", "schedule"), ("nightly-full-ci", "workflow_dispatch"),
    ("main-watch", "schedule"), ("main-watch", "workflow_run"),
])
def test_each_failure_on_main_opens_one_nightly_issue(monkeypatch, workflow, event):
    history = History(runs=[run(1, workflow=workflow, event=event)])
    reconcile(monkeypatch, history)
    reconcile(monkeypatch, history)
    [(path, payload)] = history.writes
    assert path == "/repos/o/r/issues" and payload["labels"] == ["nightly"]
    assert workflow in payload["body"] and nightly_report.run_marker(1, 1) in payload["body"]


def test_intentional_skips_and_superseded_watches_are_quiet(monkeypatch):
    history = History(runs=[run(1, "skipped", workflow="main-watch", event="workflow_run"),
                            run(2, "cancelled", workflow="main-watch", event="workflow_run"),
                            run(3, "cancelled", workflow="main-watch", event="schedule")],
                      jobs={(3, 1): [job("Reconcile", "cancelled")]})
    reconcile(monkeypatch, history)
    [(_, payload)] = history.writes
    assert nightly_report.run_marker(3, 1) in payload["body"]


def test_large_histories_report_failures_on_both_sides_of_the_search_split(monkeypatch):
    # 30 days of scheduled and event-triggered watches exceed GitHub's search limit.
    # Include the last second of the first half and the first second of the second half.
    watches = [run(i, "success", workflow="main-watch", event="workflow_run", finished=i / 2)
               for i in range(1, 1201)]
    watches += [run(1201, workflow="main-watch", event="schedule", finished=359),
                run(1202, workflow="main-watch", event="workflow_run", finished=359 - 1 / 3600)]
    history = History(runs=watches)
    reconcile(monkeypatch, history)
    assert len(history.writes) == 2
    for key, (_, payload) in zip((1201, 1202), history.writes):
        assert nightly_report.run_marker(key, 1) in payload["body"]


def test_completed_runs_retries_shifted_or_short_pages_and_fails_closed(monkeypatch):
    def run_case(pages):
        requested, sleeps = [], []
        iterator = iter(pages)

        def fake_read(path):
            requested.append(int(parse_qs(urlsplit(path).query)["page"][0]))
            return next(iterator)

        monkeypatch.setattr(nightly_report, "read", fake_read)
        monkeypatch.setattr(nightly_report.time, "sleep", sleeps.append)
        found = nightly_report.completed_runs(REPO, "main-watch.yml", NOW - timedelta(days=1), NOW)
        assert list(iterator) == []
        return found, requested, sleeps

    found, requested, sleeps = run_case([
        {"total_count": 101, "workflow_runs": [run(i, "success") for i in range(1, 101)]},
        {"total_count": 102, "workflow_runs": [run(100, "success"), run(101, "success")]},
        {"total_count": 102, "workflow_runs": [run(i, "success") for i in range(0, 100)]},
        {"total_count": 102, "workflow_runs": [run(100, "success"), run(101, "success")]},
    ])
    assert requested == [1, 2, 1, 2]
    assert sleeps == [nightly_report.RETRY_DELAYS[0]]
    assert [item["id"] for item in found] == list(range(102))

    found, requested, sleeps = run_case([
        {"total_count": 67, "workflow_runs": [run(i, "success") for i in range(1, 67)]},
        {"total_count": 67, "workflow_runs": [run(i, "success") for i in range(1, 68)]},
    ])
    assert requested == [1, 1]
    assert sleeps == [nightly_report.RETRY_DELAYS[0]]
    assert [item["id"] for item in found] == list(range(1, 68))

    found, requested, sleeps = run_case([
        {"total_count": 101, "workflow_runs": [run(i, "success") for i in range(1, 101)]},
        {"total_count": 101, "workflow_runs": [run(100, "success")]},
        {"total_count": 101, "workflow_runs": [run(i, "success") for i in range(0, 100)]},
        {"total_count": 101, "workflow_runs": [run(100, "success")]},
    ])
    assert requested == [1, 2, 1, 2]
    assert sleeps == [nightly_report.RETRY_DELAYS[0]]
    assert [item["id"] for item in found] == list(range(101))

    requested, sleeps = [], []

    def short_read(path):
        requested.append(int(parse_qs(urlsplit(path).query)["page"][0]))
        return {"total_count": 50, "workflow_runs": [run(1, "success")]}

    monkeypatch.setattr(nightly_report, "read", short_read)
    monkeypatch.setattr(nightly_report.time, "sleep", sleeps.append)
    with pytest.raises(ValueError, match="incomplete"):
        nightly_report.completed_runs(REPO, "main-watch.yml", NOW - timedelta(days=1), NOW)
    assert requested == [1, 1, 1]
    assert sleeps == list(nightly_report.RETRY_DELAYS)


def test_same_commit_groups_failures_separately_from_incomplete_full_runs(monkeypatch):
    history = History(runs=[run(1, finished=9), run(2, "cancelled", workflow="nightly-full-ci", event="schedule", finished=8),
                            run(3, "timed_out", event="workflow_dispatch", finished=7)])
    done = reconcile(monkeypatch, history)
    assert [path for path, _ in history.writes] == ["/repos/o/r/issues", "/repos/o/r/issues",
                                                    "/repos/o/r/issues/102/comments"]
    bodies = [payload["body"] for _, payload in history.writes]
    for key, body in zip(((1, 1), (2, 1), (3, 1)), bodies):
        assert nightly_report.run_marker(*key) in body and f"- Commit: {A}" in body
    assert history.writes[0][1]["labels"] == ["nightly"] and history.writes[0][1]["title"].startswith("harness on main")
    assert done == {"opened": [((1, 1), 101), ((2, 1), 102)], "commented": [((3, 1), 102)], "left_closed": []}
    assert nightly_report.EXTRA not in bodies[0]
    assert all(nightly_report.EXTRA in item for item in bodies[1:])


def test_a_re_run_of_the_observer_writes_nothing_new(monkeypatch):
    history = History(runs=[run(1), run(2, sha=B)])
    reconcile(monkeypatch, history)
    first = len(history.writes)
    assert first == 2
    reconcile(monkeypatch, history)
    assert len(history.writes) == first


def test_a_run_whose_event_never_arrived_is_reported_by_the_scheduled_reconciliation(monkeypatch):
    """Whatever woke the observer, it reports from the history: a run cancelled before it started, with no job and
    no `workflow_run` event of its own, is in the listing and is reported."""
    history = History(runs=[run(5, "cancelled")], jobs={(5, 1): []})
    reconcile(monkeypatch, history)
    [(path, payload)] = history.writes
    assert "the run concluded `cancelled`" in payload["body"]
    assert "No job ran: the run ended before any job started." in payload["body"]


def test_a_failed_job_lookup_says_so_and_does_not_claim_no_job_ran(monkeypatch):
    """Round-2 finding: the reporter said "No job ran" when the jobs lookup had failed."""
    history = History(runs=[run(6, "cancelled")], fail={"/jobs"})
    reconcile(monkeypatch, history)
    [(_, payload)] = history.writes
    assert "The job list could not be read (OSError)" in payload["body"]
    assert "No job ran" not in payload["body"]


def test_every_attempt_of_a_re_run_run_is_reported_once(monkeypatch):
    """A run that failed and was re-run and passed: its failed first attempt is still reported."""
    history = History(runs=[run(7, "success", attempt=2, finished=2)], attempts={(7, 1): run(7, "failure", finished=4)})
    reconcile(monkeypatch, history)
    [(_, payload)] = history.writes
    assert nightly_report.run_marker(7, 1) in payload["body"]
    assert "/attempts/1" in payload["body"]


@pytest.mark.parametrize("entry", [
    run(10, "success"),
    run(11, branch="feature"),
    run(12, event="pull_request"),
    run(13, repository="someone/fork"),
    run(14, workflow="other"),
    {**run(15), "status": "in_progress", "conclusion": None},
])
def test_a_successful_branch_fork_or_unfinished_run_produces_no_write(monkeypatch, entry):
    history = History(runs=[entry])
    reconcile(monkeypatch, history)
    assert history.writes == []


def test_a_closed_issue_is_not_disturbed_by_older_runs_and_a_later_failure_opens_a_new_one(monkeypatch):
    """Agent 0 closed the matter of commit A: an attempt that finished before the closure is left alone, though no
    marker records it; one that finished after it is a new matter."""
    closed = commit_issue(50, A, state="closed", closed=at(6), runs=[(20, 1)])
    history = History(runs=[run(20, finished=10), run(21, finished=8), run(22, finished=3)], issues=[closed])
    done = reconcile(monkeypatch, history)
    assert done["left_closed"] == [((21, 1), 50)]
    [(path, payload)] = history.writes
    assert path == "/repos/o/r/issues" and nightly_report.run_marker(22, 1) in payload["body"]
    assert history.issues[0]["state"] == "closed"  # never reopened


def test_a_report_recorded_in_a_comment_is_not_repeated_and_an_open_issue_takes_new_failures(monkeypatch):
    issue = commit_issue(60, A)
    history = History(runs=[run(30, finished=5), run(31, finished=2)], issues=[issue], comments={60: [comment(A, (30, 1))]})
    reconcile(monkeypatch, history)
    assert [path for path, _ in history.writes] == ["/repos/o/r/issues/60/comments"]
    assert nightly_report.run_marker(31, 1) in history.writes[0][1]["body"]


def test_the_window_starts_no_earlier_than_the_observer_itself(monkeypatch):
    """Runs that finished before main-watch.yml existed were reported, or not, by what came before it."""
    history = History(runs=[run(40, finished=72), run(41, finished=10)], observer_created=at(48))
    reconcile(monkeypatch, history)
    assert [nightly_report.run_marker(41, 1) in payload["body"] for _, payload in history.writes] == [True]
    window = History(observer_created=at(24 * 90))
    monkeypatch.setattr(nightly_report, "api", window)
    assert nightly_report.window_start(REPO, NOW) == NOW - nightly_report.WINDOW


def test_an_unreadable_history_or_issue_list_fails_rather_than_risking_a_repeat(monkeypatch):
    for broken in ("/issues?", "/comments", "/runs?", "main-watch.yml"):
        history = History(runs=[run(1)], issues=[commit_issue(9, B)], fail={broken})
        with pytest.raises(Exception):
            reconcile(monkeypatch, history)
        assert history.writes == []
    # A listing that does not add up to its total fails too.
    history = History(runs=[run(1)])
    original = history.__call__

    def short(method, path, payload=None):
        answer = original(method, path, payload)
        if "/runs?" in path:
            return {**answer, "total_count": answer["total_count"] + 1}
        return answer
    monkeypatch.setattr(nightly_report, "api", short)
    with pytest.raises(ValueError):
        nightly_report.reconcile(REPO, NOW)


def test_a_dropped_label_or_a_failed_write_fails_the_job(monkeypatch):
    class Unlabelled(History):
        def __call__(self, method, path, payload=None):
            created = super().__call__(method, path, payload)
            return {**created, "labels": []} if method == "POST" and path.endswith("/issues") else created
    with pytest.raises(RuntimeError):
        reconcile(monkeypatch, Unlabelled(runs=[run(1)]))

    class Refused(History):
        def __call__(self, method, path, payload=None):
            if method == "POST":
                raise OSError("403")
            return super().__call__(method, path, payload)
    with pytest.raises(OSError):
        reconcile(monkeypatch, Refused(runs=[run(1)]))


def test_the_issue_names_the_commit_the_failing_job_and_the_run(monkeypatch):
    jobs = [job("Route and document checks", "success"),
            job("Product workspace", "failure", [("Build and test workspace", "failure")], job_id=2)]
    history = History(runs=[run(8)], jobs={(8, 1): jobs})
    reconcile(monkeypatch, history)
    [(_, payload)] = history.writes
    body = payload["body"]
    assert payload["title"] == f"harness on main did not pass at {A[:12]}"
    assert f"- Commit: {A}\n" in body and "- Trigger: push to main\n" in body
    assert "- Run: https://github.com/o/r/actions/runs/8/attempts/1\n" in body
    assert "- `Product workspace` failed in step `Build and test workspace`" in body


def test_a_stopped_job_is_named_as_timed_out_or_cancelled_and_not_as_a_failed_test():
    failed = job("Repository regressions", "failure", [("Checkout", "success"), ("Selected tests", "failure")])
    assert nightly_report.describe(failed, None) == ("failed", "failed in step `Selected tests` after 10.5 min")
    # GitHub reports a job stopped by its time limit as cancelled; its annotation tells the two apart.
    stopped = job("Product workspace", "cancelled", [("Cargo tests", None)], took=59)
    assert nightly_report.describe(stopped, TIMED_OUT) == (
        "timed out", "timed out after 59.5 min: the job reached its time limit; no step failed")
    assert nightly_report.describe(stopped, CANCELLED) == ("cancelled", "was cancelled after 59.5 min; no step failed")
    kind, sentence = nightly_report.describe(stopped, None)
    assert kind == "cancelled or timed out" and "could not be read" in sentence and "no step failed" in sentence
    assert nightly_report.describe(job("x", "timed_out"), [])[0] == "timed out"
    assert nightly_report.describe({"conclusion": "cancelled"}, []) == ("cancelled", "was cancelled; no step failed")
    assert nightly_report.describe(job("x", "startup_failure"), [])[0] == "other"


def test_job_lines_list_only_completed_unsuccessful_jobs_and_survive_unread_annotations():
    def annotations(entry):
        if entry["id"] == 4:
            raise OSError("network")
        return TIMED_OUT
    jobs = [job("a", "success"), job("b", "skipped"), job("c", None, status="in_progress"), "x",
            job("d `e`\n@f", "failure", [("s", "failure")], job_id=2), job("g", "cancelled", job_id=3), job("h", "cancelled", job_id=4)]
    lines, kinds, investigate = nightly_report.job_lines(jobs, annotations, f"https://github.com/{REPO}/")
    assert [line.split(" ", 2)[1] for line in lines] == ["`d", "`g`", "`h`"]
    # A name cannot leave its code span, so it can neither format nor mention.
    assert lines[0].startswith("- `d 'e' @f` failed in step `s` after 10.5 min ([job](https://github.com/o/r/actions/runs/7/job/2))")
    assert "timed out" in lines[1] and "was cancelled or timed out" in lines[2]
    assert investigate
    assert kinds == {"failed": 1, "timed out": 1, "cancelled or timed out": 1}
    # A link outside the repository is dropped.
    assert "[job]" not in nightly_report.job_lines([job("d", "failure")], annotations, "https://github.com/other/")[0][0]


def test_the_merged_pull_request_is_the_one_whose_merge_commit_is_the_head():
    pulls = [{"number": 7, "merge_commit_sha": B, "merged_at": "t"}, {"number": 8, "merge_commit_sha": A, "merged_at": None},
             {"number": 9, "merge_commit_sha": A, "merged_at": "t"}]
    assert nightly_report.merged_pull_request(pulls, A) == 9
    for none in ([], None, {"message": "x"}, pulls[:2], [{"number": "9", "merge_commit_sha": A, "merged_at": "t"}]):
        assert nightly_report.merged_pull_request(none, A) is None




@pytest.mark.parametrize("writing", [
    # Round-3 finding T4: a marker counts only where the reporter wrote it, in place, in its commit's issue.
    {"body": f"See {nightly_report.run_marker(30, 1)} above.", "user": {"login": "someone"}},
    comment(A, (30, 1), user={"login": "someone"}),
    {"body": f"text\n{nightly_report.marker(A)}\n{nightly_report.run_marker(30, 1)}", "user": BOT},
    {"body": f"{nightly_report.marker(A)}\nprose {nightly_report.run_marker(30, 1)}", "user": BOT},
    comment(B, (30, 1)),
    {"body": None, "user": BOT},
])
def test_a_marker_anywhere_but_the_reporter_s_own_record_leaves_the_failure_outstanding(monkeypatch, writing):
    history = History(runs=[run(30, finished=5)], issues=[commit_issue(60, A)], comments={60: [writing]})
    reconcile(monkeypatch, history)
    [(path, payload)] = history.writes
    assert path == "/repos/o/r/issues/60/comments" and nightly_report.run_marker(30, 1) in payload["body"]


def test_a_marker_in_another_commit_s_issue_or_an_issue_by_someone_else_does_not_count(monkeypatch):
    # The reporter's own record of commit A's run, but in commit B's issue.
    history = History(runs=[run(30, finished=5)], issues=[commit_issue(61, B)], comments={61: [comment(A, (30, 1))]})
    reconcile(monkeypatch, history)
    assert [path for path, _ in history.writes] == ["/repos/o/r/issues"]
    # An issue body with the markers in place, written by someone else.
    history = History(runs=[run(30, finished=5)], issues=[commit_issue(62, A, runs=[(30, 1)], user={"login": "someone"})])
    reconcile(monkeypatch, history)
    assert [path for path, _ in history.writes] == ["/repos/o/r/issues/62/comments"]
    # The reporter's own record in place counts, in the issue body as in a comment.
    history = History(runs=[run(30, finished=5)], issues=[commit_issue(63, A, runs=[(30, 1)])])
    reconcile(monkeypatch, history)
    assert history.writes == []


def test_failing_check_on_first_commit_of_push_reaches_main_report(tmp_path, monkeypatch):
    import os
    from pathlib import Path
    import subprocess

    import yaml
    from product.checks import selection
    from product.checks.test_lineage import git, save, write
    from tools.ci import main_first

    root = Path(__file__).resolve().parents[2]
    workflow = yaml.load((root / ".github/workflows/governance-harness.yml").read_bytes(), Loader=yaml.BaseLoader)
    jobs = workflow["jobs"]
    assert workflow["env"]["BASE_SHA"].endswith("|| github.event.before }}")
    git(tmp_path, "init", "-q")
    write(tmp_path, "README.md", b"old")
    base = save(tmp_path)
    path = "product/crates/units/src/lib.rs"
    write(tmp_path, path, b"pub fn amount() -> u8 { 40 }")
    earlier = save(tmp_path)
    write(tmp_path, "README.md", b"later")
    head = save(tmp_path)
    check = selection.Check("numerical-comparison", "read.json", ("verify",), ("product/crates/units/**",))

    def plan(before):
        previous, paths = selection.candidate(tmp_path, "push", before, head)
        assert previous == before
        return selection.select({"crates/units": set()}, [check], {path}, paths, locations=set())

    assert plan(base).checks == (check,) and plan(base).units == {"crates/units"}
    assert not plan(earlier).checks and not plan(earlier).units
    results = {name: {"result": "success"} for name in jobs["harness"]["needs"]}
    results["changes"]["outputs"] = {"mode": "product"}
    aggregate = jobs["harness"]["steps"][-1]["run"]

    def verdict(before, selected=True):
        from test_hosted_ci_workflows import ATTEMPT, add_reader_plan, add_workspace

        add_workspace(results, "push", base=before, head=head)
        num_result = results["numerical"]["result"]
        add_reader_plan(results, "push", base=before, head=head, digest="e" * 64)
        record = f"{before}:{head}:{before}:selected:native,reference,window,panels:" + "e" * 64
        results["readers"]["outputs"] = {"checks": "checks:" + record}
        results["declarations"]["outputs"] = {
            part: f"{part}:{record}" for part in ("native", "reference", "window", "panels")
        }
        results["numerical"] = {
            "result": num_result,
            "outputs": {
                kind + "_" + side: f"{side}:{before}:{head}:" + (value if selected else "not-selected")
                for kind in ("clean", "worker") for side, value in (("base", "c" * 64), ("head", "d" * 64))
            },
        }
        return subprocess.run(["bash", "-e", "-c", aggregate], cwd=root,
                              env={**os.environ, **ATTEMPT, "HEAD_SHA": head, "BASE_SHA": base, "GITHUB_EVENT_NAME": "push",
                                   "RESULTS": json.dumps(results)}, capture_output=True).returncode

    assert verdict(base) == 0
    assert verdict(earlier) == 1
    assert verdict(base, selected=False) == 1
    results["numerical"]["result"] = "failure"
    assert verdict(base) == 1
    step = jobs["numerical"]["steps"][-1]
    failed = job("Numerical change and independent references (comparison)", "failure", [(step["name"], "failure")])
    history = History(runs=[run(9, sha=head)], jobs={(9, 1): [failed]})
    reconcile(monkeypatch, history)
    [(path, payload)] = history.writes
    assert path == "/repos/o/r/issues" and payload["labels"] == ["nightly"]
    assert head in payload["body"] and step["name"] in payload["body"] and "Numerical change" in payload["body"]
    issue = {"number": history.issues[0]["number"], "title": payload["title"]}
    labels = {"totalCount": 0, "nodes": []}
    answer = {"data": {"repository": {
        "issues": {"totalCount": 1, "nodes": [issue]}, "pullRequest": {"labels": labels},
    }}}
    allowed, explanation = main_first.decide(answer)
    assert not allowed and issue["title"] in explanation
    labels.update(totalCount=1, nodes=[{"name": "repairs-main"}])
    assert main_first.decide(answer)[0]

def gate_issue(body, *, comments=None):
    return {"number": 73, "title": "Check the run", "body": body, "lastEditedAt": None,
            "author": {"__typename": "Bot", "login": "github-actions"}, "comments": {"nodes": comments or []}}


def gate_decision(issues, base=A, head=B):
    from tools.ci import main_first
    return main_first.decide({"data": {"repository": {
        "issues": {"totalCount": len(issues), "nodes": issues},
        "pullRequest": {"baseRefOid": base, "headRefOid": head, "labels": {"totalCount": 0, "nodes": []}},
    }}})[0]


@pytest.mark.parametrize("order", [(1, 2), (2, 1)])
def test_unfinished_supplementary_work_never_hides_a_product_failure(monkeypatch, order):
    failed = job("Product workspace", "failure", [("Build and test workspace", "failure")])
    stopped = job("Declared readers (native)", "cancelled", [("Compare", "cancelled")])
    aggregate = job("Full run verdict", "failure", [("Require every job of the full run to have passed", "failure")])
    earlier = run(1, "cancelled", workflow="nightly-full-ci", event="schedule", finished=order[0])
    later = run(2, workflow="nightly-full-ci", event="schedule", finished=order[1])
    history = History(runs=[earlier, later], jobs={(1, 1): [stopped, aggregate], (2, 1): [failed, stopped, aggregate]})
    reconcile(monkeypatch, history)
    reconcile(monkeypatch, history)
    assert len(history.writes) == 2 and len(history.issues) == 2
    issues = [gate_issue(i["body"]) for i in history.issues]
    extra, = [i for i in issues if nightly_report.EXTRA in i["body"]]
    assert gate_decision([extra])
    assert not gate_decision(issues)
    for patch in [{"author": {"__typename": "User", "login": "github-actions"}},
                  {"lastEditedAt": at(1)}, {"author": None}, {"body": "note " + extra["body"]}]:
        assert not gate_decision([{**extra, **patch}])


def test_a_required_interruption_needs_the_same_retry_and_an_exact_unaffected_pair(monkeypatch):
    first = run(8, "cancelled", finished=10)
    second = run(8, "timed_out", finished=9, attempt=2)
    history = History(runs=[second], attempts={(8, 1): first})
    reconcile(monkeypatch, history)
    original = history.issues[0]["body"]
    repeat = history.comments[101][0]["body"]
    assert nightly_report.REQUIRED in original and "Retry once" in original
    assert nightly_report.REQUIRED in repeat and "still missing" in repeat
    retry = gate_issue(repeat)
    decision = {"lastEditedAt": None, "authorAssociation": "OWNER", "author": {"__typename": "User"},
                "body": f"Unaffected {A} {B}\nOnly the unrelated window fixture was interrupted."}
    def accepts(*comments, base=A, head=B):
        return gate_decision([gate_issue(original, comments=list(comments))], base, head)

    assert not accepts() and not accepts(retry) and not accepts(decision)
    assert accepts(retry, decision)
    assert accepts(retry, decision, {**decision, "body": decision["body"].replace(B, "e" * 40)}, head="e" * 40)
    assert not accepts(retry, decision, {"body": "new comment"})
    assert not accepts(retry, {**decision, "author": {"__typename": "Bot"}})
    assert not accepts(retry, decision, base="d" * 40)
    assert not accepts(retry, decision, head="e" * 40)
    for wrong in [repeat.replace(A, B), repeat.replace("8/2", "9/2"), repeat.replace("8/2", "8/3"),
                  repeat.replace(nightly_report.REQUIRED, nightly_report.EXTRA)]:
        assert not accepts(gate_issue(wrong), decision)
    for association in ("NONE", "MEMBER", "COLLABORATOR", None):
        assert not accepts(retry, {**decision, "authorAssociation": association})
    for field in ("author", "lastEditedAt", "authorAssociation", "body"):
        assert not accepts(retry, {k: v for k, v in decision.items() if k != field})
    for patch in [{"lastEditedAt": at(1)}, {"body": f"Unaffected {A} {B}"}]:
        assert not accepts(retry, {**decision, **patch})
    issue = gate_issue(original, comments=[retry, decision])
    for patch in [{"body": repeat}, {"lastEditedAt": at(1)}, {"author": None}, {"comments": {}}]:
        assert not gate_decision([{**issue, **patch}])
    assert not accepts({**retry, "lastEditedAt": at(1)}, decision)
    assert not accepts(decision, retry)
    assert not accepts(retry, gate_issue(repeat.replace("8/2", "8/3")), decision)
    assert not accepts(retry, decision, base=None)
    assert not accepts(retry, decision, head=None)
    history.runs.append(run(9))
    reconcile(monkeypatch, history)
    assert len(history.issues) == 2
    assert not gate_decision([gate_issue(original, comments=[retry, decision]), gate_issue(history.issues[1]["body"])])


def test_unknown_job_history_never_identifies_a_supplementary_interruption(monkeypatch):
    event = run(1, "cancelled", workflow="nightly-full-ci", event="schedule")
    history = History(runs=[event], fail={"/jobs"})
    reconcile(monkeypatch, history)
    assert not gate_decision([gate_issue(history.issues[0]["body"])])
    for entry in [job("Unit tests", "cancelled", [("Check", "failure")]), job("Unit tests", "unknown"),
                  job("Unit tests", "cancelled", status="in_progress")]:
        assert nightly_report.interruption(event, [entry], investigate=False) is None


def test_ambiguous_or_independent_failure_is_never_an_advisory_timeout(monkeypatch):
    attempt = run(17, "cancelled", workflow="nightly-full-ci", event="schedule")
    stopped = job("Unit tests", "cancelled")
    for label in ("actions/checkout", "Run assertion"):
        broken = job("Full run verdict", "failure", [(label, "failure")])
        assert nightly_report.interruption(attempt, [stopped, broken], investigate=False) is None
    history = History(runs=[attempt], jobs={(17, 1): [stopped]})
    def short(method, path, payload=None):
        response = history(method, path, payload)
        if "/jobs?" in path:
            response["total_count"] += 1
        return response
    monkeypatch.setattr(nightly_report, "api", short)
    nightly_report.reconcile(REPO, NOW)
    assert not gate_decision([gate_issue(history.issues[0]["body"])])


def test_different_interrupted_required_runs_have_their_own_recovery(monkeypatch):
    history = History(runs=[run(17, "cancelled"), run(18, "timed_out")])
    reconcile(monkeypatch, history)
    assert len(history.issues) == 2
    assert all(nightly_report.REQUIRED in item["body"] for item in history.issues)


@pytest.mark.parametrize("annotations,advisory", [
    (TIMED_OUT, True), (CANCELLED, True), ([], True),
    (TIMED_OUT + [{"annotation_level": "warning", "message": "Deprecated runtime"}] + CANCELLED, True),
    (TIMED_OUT + [{"annotation_level": "failure", "message": "Expected MPa but found psi"}], False),
    ([{"annotation_level": "failure", "message": "Assertion failed: exceeded the maximum execution time"}], False),
    (None, False), ({}, False), ([{}], False), ([None], False), (CANCELLED * 100, False),
])
def test_only_an_interruption_without_another_failure_is_advisory(monkeypatch, annotations, advisory):
    class WithAnnotations(History):
        def __call__(self, method, path, payload=None):
            response = super().__call__(method, path, payload)
            if "/annotations?" in path:
                if annotations is None:
                    raise OSError("unavailable")
                return annotations
            return response

    attempt = run(17, "cancelled", workflow="nightly-full-ci", event="schedule")
    stopped = job("Unit tests", "cancelled", [("Compare units", "cancelled")])
    aggregate = job("Full run verdict", "failure", [("Require every job of the full run to have passed", "failure")])
    history = WithAnnotations(runs=[attempt], jobs={(17, 1): [stopped, aggregate]})
    reconcile(monkeypatch, history)
    assert sum("/annotations?" in url for url in history.reads) == 1
    issue, = history.issues
    assert gate_decision([gate_issue(issue["body"])]) is advisory
    assert (nightly_report.EXTRA in issue["body"]) is advisory
    if annotations == TIMED_OUT:
        assert "timed out" in issue["body"]
    if not advisory:
        assert "investigate" in issue["body"]


def test_an_unexplained_skip_is_not_excused_by_another_job_stopping(monkeypatch):
    event = run(1, "cancelled", workflow="nightly-full-ci", event="schedule")
    halted = job("Unit tests", "cancelled")
    skipped = job("Safety scans and Python syntax", "skipped")
    cases = job("Case solving and window tests", "skipped")
    single = job("Workspace selection", "success", [("Confirm single Mac selection", "success")])
    split = job("Workspace selection", "success", [("Confirm single Mac selection", "skipped")])
    documents = job("Route and document checks", "success", [("Verify the route and parse changed specifications", "success")])
    manual = run(1, "cancelled", event="workflow_dispatch")
    failed = run(1, "failure", event="workflow_dispatch")
    verdict = job("harness", "failure", [("Require every job of the route to have run and passed", "failure")])
    no_build = [documents, halted, job("Product workspace", "skipped"), job("Workspace selection", "skipped"), cases]
    unrelated = job("Route and document checks", "success", [
        ("Verify the route and parse changed specifications", "success"),
        ("Confirm no product inputs changed", "success")])
    omitted = [job(name, "skipped") for name in nightly_report.MAC_JOB_NAMES |
               {"Workspace selection", "Reader and numerical selection"}]
    for attempt, jobs, expected in [
        (run(1, "cancelled"), [unrelated, halted, *omitted], nightly_report.REQUIRED),
        (run(1, "cancelled"), [documents, halted, *omitted], None),
        (run(1, "cancelled"), [unrelated, halted, *omitted, skipped], None),
        (event, [halted, skipped], None),
        (event, [halted, single, cases], None),
        (run(1, "cancelled"), [halted, single, cases], nightly_report.REQUIRED),
        (run(1, "cancelled"), [halted, split, cases], None),
        (run(1, "cancelled"), [halted, cases], None),
        (run(1, "cancelled"), [job("Workspace selection", "cancelled"), cases], nightly_report.REQUIRED),
        (run(1, "cancelled"), [halted, single, cases, skipped], None),
        (manual, [halted, single, cases], None),
        (manual, no_build, None),
        (failed, [halted, single, cases, verdict], None),
        (failed, [*no_build, verdict], None),
        (manual, [job("Workspace selection", "cancelled"), cases], nightly_report.EXTRA),
        (manual, [job("Route and document checks", "cancelled"), skipped], nightly_report.EXTRA),
        (run(1, "cancelled"), [documents, halted, job("Product workspace", "success"), split, cases], None),
        (run(1, "cancelled"), [documents, halted, job("Product workspace", "skipped"), cases], None),
        (run(1, "cancelled"), no_build, nightly_report.REQUIRED),
        ({**event, "conclusion": "failure"}, [halted], None),
        (run(1, "cancelled"), [halted, skipped], None),
        (run(1, "cancelled"), [job("Route and document checks", "cancelled"), skipped], nightly_report.REQUIRED),
        (run(1, "cancelled"), [job("Route and document checks", "success", [
            ("Verify the route and parse changed specifications", "success")]),
            halted, job("Product workspace", "skipped")], nightly_report.REQUIRED),
    ]:
        history = History(runs=[attempt], jobs={(1, 1): jobs})
        reconcile(monkeypatch, history)
        issue, = history.issues
        assert nightly_report.disposition(issue) == expected
        assert gate_decision([gate_issue(issue["body"])]) == (expected == nightly_report.EXTRA)
