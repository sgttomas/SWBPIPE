#!/usr/bin/env python3
"""Decide whether a full run of main has a commit to verify.

A scheduled run is skipped only when the most recently finished run of the
full-run workflow on main succeeded on main's current head. A run that skipped
the suite also concludes success, and that carries the verdict forward soundly:
runs of main share one concurrency group, so a skip is only ever decided from a
finished run that succeeded on the same head. A scheduled run that succeeded on
a later attempt is not evidence: re-running its failed jobs keeps the earlier
attempt's decision to skip. A manual dispatch always runs. The decision reads every page of the run history (`fetch_history`), because a run
re-run most recently may have been created long before. An unavailable, incomplete or malformed run history fails
toward running.
"""
from __future__ import annotations

import argparse
from datetime import datetime
import json
import os
import re
import urllib.parse
import urllib.request

BRANCH = "main"
SHA = re.compile(r"[0-9a-f]{40}|[0-9a-f]{64}")


def finished_at(run: dict) -> datetime:
    """When a run last finished; a run without a readable time raises, so the suite runs."""
    value = run.get("updated_at")
    if not isinstance(value, str):
        raise ValueError("Run without a finish time in workflow run listing")
    try:
        moment = datetime.fromisoformat(value.replace("Z", "+00:00"))
    except ValueError:
        raise ValueError("Malformed run time in workflow run listing") from None
    if moment.tzinfo is None:
        raise ValueError("Run time without a zone in workflow run listing")
    return moment


def last_successful_sha(history: dict, branch: str = BRANCH) -> str | None:
    """Head SHA of the most recently finished run on `branch` if it succeeded, else None.

    Runs are ordered by when they last finished, because GitHub lists them by
    creation and a re-run keeps its place. A scheduled run that succeeded on a
    later attempt is passed over, because it may have reused an earlier skip.
    Where the most recent verdict cannot be established (a finished run on the
    branch has no readable time, or two finished runs that do not agree tie for
    the latest time) there is no verdict to skip on, and None is returned or an
    error raised, so the suite runs.
    """
    if not isinstance(history, dict):
        raise ValueError("Malformed workflow run history")
    runs = history.get("workflow_runs")
    if not isinstance(runs, list):
        raise ValueError("Malformed workflow run listing")
    finished = []
    for run in runs:
        if not isinstance(run, dict):
            raise ValueError("Malformed workflow run entry")
        if run.get("head_branch") != branch or run.get("conclusion") is None:
            continue
        attempt = run.get("run_attempt", 1)
        if not isinstance(attempt, int) or isinstance(attempt, bool):
            raise ValueError("Malformed run attempt in workflow run listing")
        finished.append((finished_at(run), run))
    candidates = [run for _, run in sorted(finished, key=lambda entry: entry[0], reverse=True)
                  if not (run.get("event") == "schedule" and run.get("conclusion") == "success"
                          and run.get("run_attempt", 1) != 1)]
    if not candidates:
        return None
    latest = finished_at(candidates[0])
    tied = [run for run in candidates if finished_at(run) == latest]
    if len({(run.get("conclusion"), run.get("head_sha")) for run in tied}) != 1:
        return None  # runs that disagree finished at the same recorded time: no latest verdict
    run = candidates[0]
    if run.get("conclusion") != "success":
        return None
    sha = run.get("head_sha")
    if not isinstance(sha, str) or not SHA.fullmatch(sha):
        raise ValueError("Malformed head SHA in workflow run listing")
    return sha


def decide(event: str, sha: str, last_success: str | None, lookup_error: str | None = None) -> tuple[bool, str]:
    if not SHA.fullmatch(sha):
        raise ValueError(f"Not a commit SHA: {sha!r}")
    if event == "workflow_dispatch":
        return True, "Manual dispatch always runs the full suite"
    if event != "schedule":
        raise ValueError(f"Unsupported full-run event {event!r}")
    if lookup_error:
        return True, f"Last successful run unavailable ({lookup_error}); running the full suite"
    if last_success is None:
        return True, "The newest completed full run on main did not succeed, or there is none; running the full suite"
    if last_success == sha:
        return False, f"main is unchanged at {sha} since the last successful full run; skipped"
    return True, f"main moved from {last_success} to {sha}; running the full suite"


# Listing pages read at most. GitHub lists runs by creation, so a run re-run most recently can sit on any page; the
# whole completed history is read, and a history longer than this fails toward running.
MAX_PAGES = 50
PER_PAGE = 100


def fetch_history(api: str, repository: str, workflow: str, token: str, read=None) -> dict:
    """Every completed run of the workflow on main, from every page of the listing.

    The most recently finished run can be an old run that was re-run, listed far down by its creation time, so no
    single page is sufficient. A listing whose pages do not add up to its `total_count`, or that has more pages than
    MAX_PAGES, raises, and the caller runs the suite."""
    def get(url):
        request = urllib.request.Request(url, headers={"Accept": "application/vnd.github+json",
                                                       "Authorization": f"Bearer {token}",
                                                       "X-GitHub-Api-Version": "2022-11-28"})
        with urllib.request.urlopen(request, timeout=30) as response:
            return json.load(response)
    read = read or get
    runs, total = [], None
    for page in range(1, MAX_PAGES + 1):
        query = urllib.parse.urlencode({"branch": BRANCH, "status": "completed", "exclude_pull_requests": "true",
                                        "per_page": str(PER_PAGE), "page": str(page)})
        listing = read(f"{api}/repos/{repository}/actions/workflows/{urllib.parse.quote(workflow, safe='')}/runs?{query}")
        if not isinstance(listing, dict) or not isinstance(listing.get("workflow_runs"), list):
            raise ValueError("Malformed workflow run listing")
        count = listing.get("total_count")
        if not isinstance(count, int) or isinstance(count, bool) or (total is not None and count != total):
            raise ValueError("Workflow run listing changed or has no total while it was read")
        total = count
        runs += listing["workflow_runs"]
        if len(runs) >= total or len(listing["workflow_runs"]) < PER_PAGE:
            break
    else:
        raise ValueError(f"Workflow run history is longer than {MAX_PAGES} pages")
    if len(runs) != total:
        raise ValueError("Workflow run listing is incomplete")
    return {"total_count": total, "workflow_runs": runs}


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--event", required=True)
    parser.add_argument("--sha", required=True)
    parser.add_argument("--workflow", required=True, help="This workflow's file name")
    args = parser.parse_args()
    last, error = None, None
    if args.event == "schedule":
        try:
            history = fetch_history(os.environ.get("GITHUB_API_URL", "https://api.github.com"),
                                    os.environ["GITHUB_REPOSITORY"], args.workflow, os.environ["GH_TOKEN"])
            last = last_successful_sha(history)
        except Exception as exc:  # any lookup failure (truncated read, malformed JSON, ...) fails toward running
            error = f"{type(exc).__name__}: {exc}"
    run, reason = decide(args.event, args.sha, last, error)
    print(reason)
    if os.getenv("GITHUB_OUTPUT"):
        with open(os.environ["GITHUB_OUTPUT"], "a") as stream:
            stream.write(f"run={'true' if run else 'false'}\n")
    if os.getenv("GITHUB_STEP_SUMMARY"):
        with open(os.environ["GITHUB_STEP_SUMMARY"], "a") as stream:
            stream.write(f"### Full suite of main: {'runs' if run else 'skipped'}\n\n{reason}.\n")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
