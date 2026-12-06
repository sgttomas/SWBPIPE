#!/usr/bin/env python3
"""A failing `main` comes first: while an issue labelled `nightly` is open, a pull request passes this check only
when it carries the label `repairs-main`.

`main-watch.yml` (`tools/software_workflow/nightly_report.py`) opens a `nightly` issue when a run of `main` fails.
The `changes` job of `.github/workflows/governance-harness.yml` runs this script on pull-request events only, on both
routes. It asks GitHub, when it runs, for the repository's open `nightly` issues and, if there are any, for the
pull request's labels. Both are read live through the `gh` command, so re-running the job after labelling the pull
request or closing the issue takes effect without a new push. If GitHub cannot be asked, or answers in a form this
script cannot read, the check fails as unavailable; a failed query is never taken for "no open issue".

It catches a merge made without noticing that main is failing. It does not catch a pull request labelled to pass,
or an issue opened after the job last ran.

The decision (`decide`) is a pure function of the two answers. From the repository root, with `gh` signed in:

    python3 tools/ci/main_first.py --repository OWNER/NAME --pull-request NUMBER
"""
from __future__ import annotations

import argparse
import json
import re
import subprocess
import sys

ALARM = "nightly"
REPAIR = "repairs-main"
PER_PAGE = 100
MAX_PAGES = 10
REPOSITORY = re.compile(r"[A-Za-z0-9-]+/(?!\.\.?$)[A-Za-z0-9._-]+")


class Unavailable(Exception):
    """GitHub could not be asked, or its answer could not be read."""


def label_names(labels) -> set[str]:
    if not isinstance(labels, list) or not all(isinstance(label, dict) and isinstance(label.get("name"), str)
                                               for label in labels):
        raise Unavailable("a label list is not a list of named labels")
    return {label["name"] for label in labels}


def open_alarms(issues) -> list[tuple[int, str]]:
    """(number, title) of each issue in the listing of open `nightly` issues. The listing also holds pull requests,
    which are left out. Every other entry counts, as the query selected it: none is dropped on its own fields."""
    if not isinstance(issues, list) or not all(isinstance(issue, dict) for issue in issues):
        raise Unavailable("the issue listing is not a list of issues")
    alarms = []
    for issue in issues:
        if "pull_request" in issue:
            continue
        number, title = issue.get("number"), issue.get("title")
        if not isinstance(number, int) or isinstance(number, bool) or not isinstance(title, str):
            raise Unavailable("an issue in the listing has no number or title")
        alarms.append((number, title))
    return sorted(alarms)


def decide(issues, labels=None) -> tuple[bool, str]:
    """(passes, message) from the open-issue listing and, when it holds an open `nightly` issue, the pull request's
    labels. Raises Unavailable when either answer cannot be read, or the labels are needed and absent."""
    alarms = open_alarms(issues)
    if not alarms:
        return True, f"No open `{ALARM}` issue: main is not reported failing."
    named = "\n".join(f"  #{number}: {title}" for number, title in alarms)
    if labels is None:
        raise Unavailable("the pull request's labels are needed and were not read")
    if REPAIR in label_names(labels):
        return True, f"Open `{ALARM}` issue(s):\n{named}\nThis pull request carries `{REPAIR}`, so it may merge as the repair."
    return False, (f"A failing main comes first. Open `{ALARM}` issue(s):\n{named}\n"
                   f"Nothing merges while one is open except the repair, which carries the label `{REPAIR}`. "
                   f"Re-run this job once the issue is closed, or once the repair is labelled.")


def ask(path: str):
    """One GET through `gh api`, which authenticates itself (GH_TOKEN in a workflow)."""
    try:
        done = subprocess.run(["gh", "api", "-H", "Accept: application/vnd.github+json",
                               "-H", "X-GitHub-Api-Version: 2022-11-28", path],
                              capture_output=True, text=True, timeout=60)
    except (OSError, subprocess.TimeoutExpired) as error:
        raise Unavailable(f"gh could not be run ({type(error).__name__}: {error})") from error
    if done.returncode != 0:
        raise Unavailable(f"gh api {path.split('?')[0]} exited {done.returncode}: {done.stderr.strip()[:500]}")
    try:
        return json.loads(done.stdout)
    except ValueError as error:
        raise Unavailable(f"gh api {path.split('?')[0]} gave no JSON ({error})") from error


def listing(path: str, ask=ask) -> list:
    """Every page of a list endpoint, concatenated. A page that is not a list is unreadable."""
    found = []
    for page in range(1, MAX_PAGES + 1):
        batch = ask(f"{path}{'&' if '?' in path else '?'}per_page={PER_PAGE}&page={page}")
        if not isinstance(batch, list):
            raise Unavailable(f"{path.split('?')[0]} did not answer with a list")
        found += batch
        if len(batch) < PER_PAGE:
            break
    return found


def check(repository: str, pull_request: int, ask=ask) -> tuple[bool, str]:
    issues = listing(f"/repos/{repository}/issues?state=open&labels={ALARM}", ask)
    if not open_alarms(issues):
        return decide(issues)
    return decide(issues, listing(f"/repos/{repository}/issues/{pull_request}/labels", ask))


def main(argv: list[str] | None = None) -> int:
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument("--repository", required=True, help="OWNER/NAME")
    parser.add_argument("--pull-request", required=True, help="The pull request's number")
    args = parser.parse_args(argv)
    if not REPOSITORY.fullmatch(args.repository):
        parser.error("--repository must be OWNER/NAME")
    if not args.pull_request.isdigit() or int(args.pull_request) < 1:
        parser.error("--pull-request must be a pull request number")
    try:
        passes, message = check(args.repository, int(args.pull_request))
    except Unavailable as error:
        print(f"The main-first check was unavailable: {error}. It fails rather than assume main is not failing; "
              f"re-run this job.", file=sys.stderr)
        return 1
    print(message, file=sys.stdout if passes else sys.stderr)
    return 0 if passes else 1


if __name__ == "__main__":
    raise SystemExit(main())
