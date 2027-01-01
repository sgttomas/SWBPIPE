#!/usr/bin/env python3
"""The nightly verdict and failure reports for main (DEL-01-01 REQ-009).

`verdict`: the last job of nightly-full-ci.yml, with read permission only. It fails the run unless every job of the
full run (`FULL_RUN_JOBS`, by name) succeeded. A skipped or missing job is not a pass.

`reconcile`: the one job of main-watch.yml, the only holder of `issues: write`, which runs the default branch's
code. It lists completed attempts of both checks on main and of the watch itself over a bounded window
(`window_start`). It reports unsuccessful attempts missing from the `nightly` issues and comments (`run_marker`),
except for intentionally skipped and superseded runs of the watch. So it is
idempotent, and a run whose own event was lost, or a waiting run GitHub replaced, is reported by the next
reconciliation. Group failures separately from interruptions so a later failure on the same commit always blocks. Where every issue of that
commit is closed, an attempt that finished before the latest closure is left alone (the matter was closed), and one
that finished after it opens a new issue.

Every value comes from the API and is placed in the issue by this script, never in a shell command.
"""
from __future__ import annotations

import argparse
from collections import Counter
from datetime import datetime, timedelta, timezone
from itertools import count
import json
import os
import re
import sys
import time
import urllib.parse
import urllib.request

LABEL = "nightly"
SHA = re.compile(r"[0-9a-f]{40}|[0-9a-f]{64}")
REPOSITORY = re.compile(r"[A-Za-z0-9_.-]+/[A-Za-z0-9_.-]+")
PASSED = frozenset({"success", "skipped", "neutral"})
# GitHub's annotation on a job stopped by `timeout-minutes`. Such a job's
# conclusion is `cancelled`, as for a cancelled run, so the conclusion alone
# cannot tell the two apart.
TIMEOUT_ANNOTATION = re.compile(r"The job has exceeded the maximum execution time of (?:[0-9]+[hms])+")
ANNOTATION_LIMIT = 100
STOPPED = frozenset({"cancelled", "timed_out"})
TRIGGERS = {"schedule": "schedule", "workflow_dispatch": "manual dispatch", "push": "push to main",
            "workflow_run": "completion of a watched workflow"}
OBSERVER = "main-watch.yml"
WATCHED = {"governance-harness.yml": "governance-harness", "nightly-full-ci.yml": "nightly-full-ci",
           OBSERVER: "main-watch"}
RUN_KINDS = {"nightly-full-ci": "Full run of main", "governance-harness": "harness on main",
             "main-watch": "main-watch on main"}
# Every job of nightly-full-ci.yml the verdict requires to have succeeded.
FULL_RUN_JOBS = frozenset({"safety", "workspace", "workspace-plan", "workspace-cases", "repository-regressions",
                           "declarations", "native-build", "numerical"})
# GitHub lets a run be re-run up to 30 days after it began, so an attempt can complete that long after its run
# was created; the window covers that.
WINDOW = timedelta(days=30)
MAX_PAGES = 50
MAX_JOB_PAGES = 5
RETRY_DELAYS = (2, 5)  # seconds between attempts at a read
RUN_MARKER = re.compile(r"<!-- nightly-run (\d+)/(\d+) -->")
COMMIT_MARKER = re.compile(r"<!-- nightly-full-run ([0-9a-f]{40}|[0-9a-f]{64}) -->")
# The identity of the workflow's GITHUB_TOKEN, which writes every report.
REPORTER = "github-actions[bot]"
EXTRA = "<!-- incomplete-full-run -->"
REQUIRED = "<!-- incomplete-required-run -->"
# Why: The route job runs this step only when a push to main skips its Mac jobs for an earlier run.
RELIED = re.compile(r"Rely on pull request [1-9][0-9]*, run [1-9][0-9]* attempt [1-9][0-9]*")
# Why: GitHub lists a skipped matrix once, under its unexpanded name.
MAC_JOB_NAMES = frozenset({
    "Product workspace", "Case solving and window tests", "External readers, generators and check regressions",
    "Declared readers (${{ matrix.part }})", "Native build and window assets",
    "Numerical change and independent references (${{ matrix.part }})"})
LINUX_JOB_NAMES = frozenset({
    "Route and document checks", "Safety scans and Python syntax", "Workspace selection",
    "Reader and numerical selection", "harness"})



def outcome(needs) -> tuple[bool, str]:
    """(failed, summary) from the full run's `needs` results: every job of FULL_RUN_JOBS must have succeeded."""
    if not isinstance(needs, dict) or not FULL_RUN_JOBS.issubset(needs):
        return True, "the job results could not be read"
    try:
        results = {name: state["result"] for name, state in needs.items()}
    except (KeyError, TypeError):
        return True, "the job results could not be read"
    failing = ", ".join(f"{name} as {text(result)}" for name, result in results.items() if result != "success")
    return (True, f"not every job succeeded: {failing}") if failing else (False, "every job of the full run succeeded")


def marker(sha: str) -> str:
    return f"<!-- nightly-full-run {sha} -->"


def run_marker(run_id: int, attempt: int) -> str:
    return f"<!-- nightly-run {run_id}/{attempt} -->"


def label_names(issue: dict) -> set[str]:
    labels = issue.get("labels")
    return {label.get("name") if isinstance(label, dict) else label for label in labels} if isinstance(labels, list) else set()


def text(value) -> str:
    """A value shown in Markdown as inert code: one line, no backticks, bounded."""
    return "`" + (" ".join(str(value).replace("`", "'").split())[:200] or "?") + "`"


def minutes(job: dict) -> float | None:
    try:
        started, completed = (datetime.fromisoformat(job[key].replace("Z", "+00:00")) for key in ("started_at", "completed_at"))
        return max((completed - started).total_seconds(), 0.0) / 60
    except (KeyError, TypeError, ValueError, AttributeError):
        return None


def describe(job: dict, annotations) -> tuple[str, str]:
    """(kind, sentence) for a job that did not succeed. `annotations` is the
    job's annotation list, or None when it was not read."""
    conclusion = job.get("conclusion")
    steps = job.get("steps") if isinstance(job.get("steps"), list) else []
    failed_steps = [text(step.get("name")) for step in steps if isinstance(step, dict) and step.get("conclusion") == "failure"]
    took = minutes(job)
    after = "" if took is None else f" after {took:.1f} min"
    step_note = f"; failed in step {', '.join(failed_steps)}" if failed_steps else "; no step failed"
    timed_out = conclusion == "timed_out" or any(
        isinstance(note, dict) and TIMEOUT_ANNOTATION.fullmatch(str(note.get("message"))) for note in annotations or [])
    if timed_out:
        return "timed out", f"timed out{after}: the job reached its time limit{step_note}"
    if conclusion == "cancelled":
        if annotations is None:
            return "cancelled or timed out", f"was cancelled or timed out{after} (GitHub's reason could not be read){step_note}"
        return "cancelled", f"was cancelled{after}{step_note}"
    if conclusion == "failure":
        return "failed", "failed" + (f" in step {', '.join(failed_steps)}" if failed_steps else "") + after
    return "other", f"ended as {text(conclusion)}{after}{step_note}"


def only_interruption(annotations) -> bool:
    """A full page could hide more failures. GitHub marks even the time limit as a failure."""
    if annotations is None or len(annotations) >= ANNOTATION_LIMIT:
        return False
    for note in annotations:
        if not isinstance(note, dict) or not isinstance(note.get("message"), str):
            return False
        if note.get("annotation_level") in ("notice", "warning"):
            continue
        message = note["message"]
        if note.get("annotation_level") != "failure" or not (
                message == "The operation was canceled." or TIMEOUT_ANNOTATION.fullmatch(message)):
            return False
    return True


def job_lines(jobs: list, annotations_of, link_prefix: str) -> tuple[list[str], Counter, bool]:
    """Describe unsuccessful jobs and flag stopped jobs that may also have failed."""
    lines, kinds, investigate = [], Counter(), False
    for job in jobs:
        if not isinstance(job, dict) or job.get("status") != "completed" or job.get("conclusion") in PASSED:
            continue
        annotations = None
        if job.get("conclusion") != "failure":
            try:
                annotations = annotations_of(job)
                if not isinstance(annotations, list):
                    annotations = None
            except Exception:
                annotations = None
        kind, sentence = describe(job, annotations)
        if job.get("conclusion") in STOPPED and not only_interruption(annotations):
            sentence += ". Check annotations are incomplete or report another failure. Please investigate"
            investigate = True
        kinds[kind] += 1
        url = job.get("html_url")
        link = f" ([job]({url}))" if isinstance(url, str) and url.startswith(link_prefix) and not re.search(r"[\s()<>]", url) else ""
        lines.append(f"- {text(job.get('name'))} {sentence}{link}")
    return lines, kinds, investigate


def merged_pull_request(pulls, sha: str) -> int | None:
    """The pull request whose merge commit is `sha`, from the commit's pull-request listing."""
    for pull in pulls if isinstance(pulls, list) else []:
        if (isinstance(pull, dict) and pull.get("merge_commit_sha") == sha and pull.get("merged_at")
                and isinstance(pull.get("number"), int) and not isinstance(pull["number"], bool)):
            return pull["number"]
    return None


def render(sha: str, event: str, pull: int | None, summary: str, run_url: str,
           lines: list[str], kinds: Counter, notes: list[str], kind: str, run_id: int, attempt: int) -> tuple[str, str]:
    title = f"{RUN_KINDS[kind]} did not pass at {sha[:12]}" + (f" (merge of #{pull})" if pull else "")
    merged = f"#{pull}" if pull else "none found for this commit"
    counts = ", ".join(f"{count} {kind}" for kind, count in sorted(kinds.items()))
    what = f"A `{kind}` run of `main`"
    body = [marker(sha), run_marker(run_id, attempt), "", f"{what} did not pass: {summary}.", "",
            f"- Commit: {sha}", f"- Merged pull request: {merged}",
            f"- Trigger: {TRIGGERS.get(event, 'unrecognised event')}", f"- Run: {run_url}", ""]
    if lines:
        body += [f"Jobs that did not succeed ({counts}):", "", *lines[:60]]
        if len(lines) > 60:
            body.append(f"- and {len(lines) - 60} more; see the run")
    else:
        body.append("No unsuccessful job was listed; see the run.")
    body += ["", *notes] if notes else []
    return title, "\n".join(body) + "\n"


def api(method: str, path: str, payload: dict | None = None):
    request = urllib.request.Request(
        os.environ.get("GITHUB_API_URL", "https://api.github.com") + path, method=method,
        data=None if payload is None else json.dumps(payload).encode("utf-8"),
        headers={"Accept": "application/vnd.github+json", "Authorization": f"Bearer {os.environ['GH_TOKEN']}",
                 "Content-Type": "application/json", "X-GitHub-Api-Version": "2022-11-28"})
    with urllib.request.urlopen(request, timeout=30) as response:
        return json.load(response)


def run_jobs(repository: str, run_id: int, attempt: int) -> list:
    jobs = []
    total = None
    for page in range(1, MAX_JOB_PAGES + 1):
        data = api("GET", f"/repos/{repository}/actions/runs/{run_id}/attempts/{attempt}/jobs?per_page=100&page={page}")
        batch = data["jobs"]
        count = data["total_count"]
        if (not isinstance(batch, list) or type(count) is not int or count < 0
                or total not in (None, count) or not all(isinstance(j, dict) for j in batch)):
            raise ValueError("Malformed job list")
        total = count
        jobs += batch
        if len(jobs) == total:
            return jobs
        if len(jobs) > total or len(batch) < 100:
            break
    raise ValueError("Incomplete job list")


def read(path: str):
    """A GET that is retried, and raises when it keeps failing."""
    for delay in (*RETRY_DELAYS, None):
        try:
            return api("GET", path)
        except Exception:
            if delay is None:
                raise
            time.sleep(delay)
    raise AssertionError("unreachable")


def moment(value) -> datetime:
    if not isinstance(value, str):
        raise ValueError("A time is missing")
    when = datetime.fromisoformat(value.replace("Z", "+00:00"))
    if when.tzinfo is None:
        raise ValueError("A time has no zone")
    return when


def window_start(repository: str, now: datetime) -> datetime:
    """The later of WINDOW ago and the observer's own creation: runs that finished before the observer existed
    were reported, or not, by what came before it."""
    created = moment(read(f"/repos/{repository}/actions/workflows/{OBSERVER}")["created_at"])
    return max(now - WINDOW, created)


def completed_runs(repository: str, workflow: str, since: datetime, until: datetime) -> list[dict]:
    """Read a complete listing, splitting at whole seconds around GitHub's 1,000-result search limit."""
    created = "..".join(t.astimezone(timezone.utc).strftime("%Y-%m-%dT%H:%M:%SZ") for t in (since, until))
    for delay in (*RETRY_DELAYS, None):
        runs, seen, expected = [], set(), None
        for page in count(1):
            query = urllib.parse.urlencode({"branch": "main", "status": "completed", "exclude_pull_requests": "true",
                                            "created": created, "per_page": "100", "page": str(page)})
            listing = read(f"/repos/{repository}/actions/workflows/{workflow}/runs?{query}")
            batch, total = listing["workflow_runs"], listing["total_count"]
            if (not isinstance(batch, list) or type(total) is not int or total < 0
                    or not all(isinstance(entry, dict) and type(entry.get("id")) is int for entry in batch)):
                raise ValueError("Malformed workflow run listing")
            if total > 1000:
                if since >= until:
                    raise ValueError("Too many workflow runs in one second")
                middle = (since + (until - since) / 2).replace(microsecond=0)
                return (completed_runs(repository, workflow, since, middle)
                        + completed_runs(repository, workflow, middle + timedelta(seconds=1), until))
            if expected is None:
                expected = total
            elif total != expected:
                break
            ids = {entry["id"] for entry in batch}
            if len(ids) != len(batch) or seen & ids:
                break
            seen |= ids
            runs += batch
            if len(runs) == expected:
                return runs
            if len(batch) < 100 or len(runs) > expected:
                break
        if delay is not None:
            time.sleep(delay)
    raise ValueError("Workflow run listing is incomplete")


def watched_attempts(repository: str, since: datetime, now: datetime) -> list[dict]:
    """Every completed attempt in the window, including earlier attempts of re-runs."""
    attempts = []
    for workflow in WATCHED:
        runs = completed_runs(repository, workflow, since.replace(microsecond=0), now.replace(microsecond=0))
        for run in runs:
            latest = run.get("run_attempt", 1)
            if not isinstance(latest, int) or isinstance(latest, bool) or latest < 1:
                raise ValueError("Malformed run attempt")
            attempts.append(run)
            for number in range(1, latest):
                attempts.append(read(f"/repos/{repository}/actions/runs/{int(run['id'])}/attempts/{number}"))
    return attempts


def reportable(attempt: dict, repository: str) -> bool:
    """Failures of the checks on main and of the watch that reports them."""
    head = attempt.get("head_repository")
    if (attempt.get("head_branch") != "main" or attempt.get("status") != "completed"
            or attempt.get("conclusion") in (None, "success") or attempt.get("name") not in RUN_KINDS
            or (isinstance(head, dict) and head.get("full_name") != repository)):
        return False
    event = attempt.get("event")
    if attempt["name"] == WATCHED[OBSERVER]:
        # A pull request wakes the watch but skips its job.
        return event == "schedule" or (event == "workflow_run" and attempt["conclusion"] != "skipped")
    return event in ("schedule", "workflow_dispatch", "push")


def nightly_issues(repository: str, since: datetime) -> list[dict]:
    """Every `nightly` issue, open or closed, updated since `since`, with the run markers its body and comments
    carry (`reported`). A read that keeps failing raises: without the markers a report could repeat."""
    stamp = since.astimezone(timezone.utc).strftime("%Y-%m-%dT%H:%M:%SZ")
    issues = []
    for page in count(1):
        batch = read(f"/repos/{repository}/issues?state=all&labels={LABEL}&since={stamp}&per_page=100&page={page}")
        if not isinstance(batch, list):
            raise ValueError("Malformed issue listing")
        issues += [issue for issue in batch if isinstance(issue, dict) and "pull_request" not in issue
                   and LABEL in label_names(issue) and isinstance(issue.get("number"), int)
                   and not isinstance(issue["number"], bool)]
        if len(batch) < 100 or page >= MAX_PAGES:
            break
    for issue in issues:
        writings = [issue]
        for page in count(1):
            batch = read(f"/repos/{repository}/issues/{issue['number']}/comments?per_page=100&page={page}")
            if not isinstance(batch, list):
                raise ValueError("Malformed comment listing")
            writings += [comment for comment in batch if isinstance(comment, dict)]
            if len(batch) < 100 or page >= MAX_PAGES:
                break
        first = (issue.get("body") or "").split("\n")[0]
        commit = COMMIT_MARKER.fullmatch(first)
        # Only a record of this issue's own commit counts.
        issue["reported"] = {key for writing in writings for key in [recorded(writing)]
                             if key and commit and key[0] == commit.group(1)}
    return issues


def recorded(writing: dict) -> tuple[str, int, int] | None:
    """(commit, run, attempt) that an issue or comment records, only where the reporter wrote it: by the
    workflow's own identity, with the commit marker on its first line and the run marker on its second, as
    `render` writes them. A marker anywhere else, or by anyone else, records nothing."""
    if ((writing.get("user") or {}).get("login") != REPORTER) or not isinstance(writing.get("body"), str):
        return None
    lines = writing["body"].split("\n")
    commit = COMMIT_MARKER.fullmatch(lines[0]) if lines else None
    run = RUN_MARKER.fullmatch(lines[1]) if len(lines) > 1 else None
    return (commit.group(1), int(run.group(1)), int(run.group(2))) if commit and run else None


def relied_on(attempt, jobs):
    """The step naming the earlier run in place of which this push skipped its Mac jobs, or None."""
    if attempt.get("name") != WATCHED["governance-harness.yml"] or attempt.get("event") != "push":
        return None
    # Why: A Mac job that ran, whatever its result, contradicts the step.
    others = [(job.get("name"), job.get("conclusion")) for job in jobs if job.get("name") not in LINUX_JOB_NAMES]
    if sorted(others, key=str) != sorted(((name, "skipped") for name in MAC_JOB_NAMES), key=str):
        return None
    named = [step["name"] for job in jobs if job.get("name") == "Route and document checks"
             for step in job.get("steps") or [] if isinstance(step, dict) and step.get("conclusion") == "success"
             and isinstance(step.get("name"), str) and RELIED.fullmatch(step["name"])]
    return named[0] if len(named) == 1 else None


def interruption(attempt, jobs, investigate):
    """Classify only a known interruption. A failed test anywhere takes precedence."""
    if investigate or attempt["name"] == WATCHED[OBSERVER]:
        return None
    run_stopped = attempt["conclusion"] in STOPPED
    incomplete = run_stopped
    full = attempt["name"] == "nightly-full-ci"
    verdict = "Full run verdict" if full else "harness"
    aggregate = ("Require every job of the full run to have passed" if full else
                 "Require every job of the route to have run and passed")
    skipped = []
    empty_documents = False
    route_stopped = documents = single = plan_stopped = reader_plan_stopped = no_decl = any_empty_decl = no_num = aggregate_failed = False
    for job in jobs:
        steps = job.get("steps", [])
        if (job.get("status") != "completed" or not isinstance(steps, list)
                or not all(isinstance(step, dict) for step in steps)):
            return None
        result = job.get("conclusion")
        if result == "skipped":
            skipped.append(job.get("name"))
        if not full and job.get("name") == "Workspace selection":
            plan_stopped = result in STOPPED
            single = result == "success" and any(
                step.get("name") == "Confirm single Mac selection" and step.get("conclusion") == "success"
                for step in steps)
        if not full and job.get("name") == "Reader and numerical selection":
            reader_plan_stopped = result in STOPPED
            if result == "success":
                passed = {step.get("name") for step in steps if step.get("conclusion") == "success"}
                empty = [f"Confirm empty declaration part {p}" in passed
                         for p in ("native", "reference", "window", "panels")]
                no_decl, any_empty_decl = all(empty), any(empty)
                no_num = "Confirm no numerical comparison selected" in passed
        if not full and job.get("name") == "Route and document checks":
            route_stopped = result in STOPPED
            empty_documents = result == "success" and any(
                step.get("name") == "Confirm no product inputs changed"
                and step.get("conclusion") == "success" for step in steps)
            documents = result == "success" and any(
                step.get("name") == "Verify the route and parse changed specifications"
                and step.get("conclusion") == "success" for step in steps)
        # Why: The final job rejects a cancelled dependency even if no test failed.
        if result == "failure" and job.get("name") == verdict:
            failed = [step.get("name") for step in steps if step.get("conclusion") == "failure"]
            if failed == [aggregate] and all(
                    step.get("conclusion") in PASSED | {"failure"} for step in steps):
                aggregate_failed = True
                continue
        if result not in PASSED | STOPPED or any(
                step.get("conclusion") not in PASSED | STOPPED for step in steps):
            return None
        incomplete |= result in STOPPED
    # Why: A dispatch must run the full product even if an unrelated job was interrupted.
    if (documents or single or any_empty_decl or no_num) and attempt["event"] != "push":
        return None
    if not route_stopped:
        expected = set()
        if documents:
            # Why: Older document runs have only the original workspace job.
            expected.add("Product workspace")
            if any(job.get("name") in ("Workspace selection", "Case solving and window tests") for job in jobs):
                expected.update(("Workspace selection", "Case solving and window tests"))
        elif single or (plan_stopped and "Case solving and window tests" in skipped):
            expected.add("Case solving and window tests")
        if no_decl or (reader_plan_stopped and "Declared readers (${{ matrix.part }})" in skipped):
            expected.add("Declared readers (${{ matrix.part }})")
        if no_num or (reader_plan_stopped and "Numerical change and independent references (${{ matrix.part }})" in skipped):
            expected.add("Numerical change and independent references (${{ matrix.part }})")
        if relied_on(attempt, jobs):
            expected |= MAC_JOB_NAMES
        if documents and empty_documents:
            expected |= MAC_JOB_NAMES | {"Reader and numerical selection"}
        if set(skipped) != expected or len(skipped) != len(expected):
            return None
    if not incomplete:
        return None
    if not run_stopped and not (attempt["conclusion"] == "failure" and aggregate_failed):
        return None
    if attempt["event"] in {"schedule", "workflow_dispatch"}:
        return EXTRA
    return REQUIRED


def disposition(issue):
    lines = (issue.get("body") or "").splitlines()
    if len(lines) > 2 and lines[2] in (EXTRA, REQUIRED) and recorded(issue):
        return lines[2]
    return None


def place(attempt: dict, issues: list[dict], kind=None) -> tuple[str, int | None]:
    """("comment", n) on the commit's oldest open issue; ("open", None) when it has none and no closed one, or the
    attempt finished after its latest closure; ("closed", n) when it finished before that closure."""
    sha = attempt["head_sha"]
    mine = [issue for issue in issues if (issue.get("body") or "").startswith(marker(sha) + "\n")
            and disposition(issue) == kind]
    if kind == REQUIRED:
        # Why: Evidence for retrying one required run cannot clear another run on the same commit.
        mine = [issue for issue in mine if recorded(issue)[1] == attempt["id"]]
    open_ones = [issue["number"] for issue in mine if issue.get("state") == "open"]
    if open_ones:
        return "comment", min(open_ones)
    closed = [issue for issue in mine if issue.get("state") == "closed" and issue.get("closed_at")]
    if closed:
        latest = max(closed, key=lambda issue: moment(issue["closed_at"]))
        if moment(attempt["updated_at"]) <= moment(latest["closed_at"]):
            return "closed", latest["number"]
    return "open", None


def report_attempt(repository: str, attempt: dict, server: str) -> tuple[str, str, str] | None:
    """Return the report, or None if the watch was cancelled before any job ran."""
    sha, run_id, number = attempt["head_sha"], int(attempt["id"]), int(attempt.get("run_attempt", 1))
    if not isinstance(sha, str) or not SHA.fullmatch(sha):
        raise ValueError("Unexpected commit identity")
    run_url = f"{server}/{repository}/actions/runs/{run_id}/attempts/{number}"
    conclusion = attempt.get("conclusion")
    notes, lines, kinds = [], [], Counter()
    kind = None
    try:
        jobs = run_jobs(repository, run_id, number)
    except Exception as exc:  # the issue is still filed, with the run link
        notes.append(f"The job list could not be read ({type(exc).__name__}); see the run.")
    else:
        # A new watch can supersede a waiting one in its single concurrency group.
        if attempt["name"] == WATCHED[OBSERVER] and conclusion == "cancelled" and not jobs:
            return None
        lines, kinds, investigate = job_lines(
            jobs, lambda job: api("GET", f"/repos/{repository}/check-runs/{int(job['id'])}/annotations"
                                  f"?per_page={ANNOTATION_LIMIT}"),
            f"{server}/{repository}/")
        kind = interruption(attempt, jobs, investigate)
        if relied := relied_on(attempt, jobs):
            notes.append(f"No Mac job ran on this commit. The route job says: {text(relied)}. "
                         "Rerun the whole workflow for fresh evidence.")
        if not any(isinstance(job, dict) and job.get("status") == "completed" and job.get("conclusion") != "skipped"
                   for job in jobs):
            notes.append("No job ran: the run ended before any job started.")
    pull = None
    try:
        pull = merged_pull_request(api("GET", f"/repos/{repository}/commits/{sha}/pulls?per_page=100"), sha)
    except Exception:
        pass
    title, body = render(sha, attempt.get("event", ""), pull, f"the run concluded {text(conclusion)}", run_url,
                         lines, kinds, notes, attempt["name"], run_id, number)
    if kind:
        guidance = ("Supplementary verification was interrupted. This alone does not block a merge."
                    if kind == EXTRA else
                    "Required evidence is missing. Retry once on this commit." if number == 1 else
                    "Required evidence is still missing. Block affected changes and all merges if impact is uncertain.")
        body = body.replace(run_marker(run_id, number), run_marker(run_id, number) + "\n" + kind + "\n\n" + guidance, 1)
    return title, body, sha


def reconcile(repository: str, now: datetime, server: str = "https://github.com") -> dict:
    """Report every reportable attempt not yet recorded. Returns what was done, for the log and the tests."""
    since = window_start(repository, now)
    issues = nightly_issues(repository, since)
    # An attempt counts as reported only where its commit's record says so (`recorded`).
    reported = set().union(*(issue["reported"] for issue in issues)) if issues else set()
    done = {"commented": [], "opened": [], "left_closed": []}
    pending = [attempt for attempt in watched_attempts(repository, since, now) if reportable(attempt, repository)
               and (attempt["head_sha"], int(attempt["id"]), int(attempt.get("run_attempt", 1))) not in reported]
    for attempt in sorted(pending, key=lambda entry: (moment(entry["updated_at"]), entry["id"], entry.get("run_attempt", 1))):
        key = (int(attempt["id"]), int(attempt.get("run_attempt", 1)))
        report = report_attempt(repository, attempt, server)
        if report is None:
            continue
        title, body, sha = report
        writing = {"body": body, "user": {"login": REPORTER}}
        action, number = place(attempt, issues, disposition(writing))
        if action == "closed":
            done["left_closed"].append((key, number))
            continue
        if action == "comment":
            api("POST", f"/repos/{repository}/issues/{number}/comments", {"body": body})
            done["commented"].append((key, number))
        else:
            created = api("POST", f"/repos/{repository}/issues", {"title": title, "body": body, "labels": [LABEL]})
            if not isinstance(created, dict) or LABEL not in label_names(created):
                raise RuntimeError(f"The issue was created without the {LABEL} label")
            issues.append({**created, "state": "open", **writing, "reported": {(sha, *key)}})
            done["opened"].append((key, created.get("number")))
        reported.add((sha, *key))
    return done


def verdict() -> int:
    if __package__:
        from . import reader_outputs, workspace_outputs
        from .numerical_outputs import consistent, unique
    else:
        import reader_outputs
        import workspace_outputs
        from numerical_outputs import consistent, unique

    try:
        needs = json.loads(os.environ.get("RESULTS", ""), object_pairs_hook=unique)
    except (ValueError, RecursionError):
        needs = None
    failed, summary = outcome(needs)
    if not failed and not consistent(needs["numerical"], os.environ, nightly=True):
        failed, summary = True, "missing or mismatched numerical observations"
    if not failed and not reader_outputs.matched(needs["repository-regressions"], needs["declarations"], needs["numerical"]):
        failed, summary = True, "missing or mismatched reader jobs"
    if not failed and not workspace_outputs.matched(needs, os.environ):
        failed, summary = True, "missing or mismatched workspace commands"
    print(("The full run did not pass: " if failed else "The full run passed: ") + summary + ".")
    return 1 if failed else 0


def main(argv: list[str] = ()) -> int:
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument("command", choices=("verdict", "reconcile"))
    if parser.parse_args(list(argv)).command == "verdict":
        return verdict()
    repository = os.environ["GITHUB_REPOSITORY"]
    if not REPOSITORY.fullmatch(repository):
        raise ValueError("Unexpected repository identity")
    done = reconcile(repository, datetime.now(timezone.utc), os.environ.get("GITHUB_SERVER_URL", "https://github.com"))
    print(json.dumps(done))
    return 0


if __name__ == "__main__":
    raise SystemExit(main(sys.argv[1:]))
