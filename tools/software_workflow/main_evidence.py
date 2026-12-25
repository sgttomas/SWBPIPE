#!/usr/bin/env python3
"""Find the pull request run that already tested the exact content of a push to main.

A pull request run checks out the pull request's head and compares it with the base in its event. A merge
that adds nothing to that head, onto that same base, repeats the comparison. `find` proves this from Git and
from GitHub's record of the run, and the push then skips the Mac jobs. Anything missing, unreadable or
ambiguous is no evidence, and every job runs. `matched` holds the final verdict to the same evidence.

GitHub's run listing drops the base once a pull request closes. The checkout step of the `harness` job
therefore carries it in its name (JUDGED), which GitHub fills in from the event and lists with the job.
"""
from __future__ import annotations

import os
from pathlib import Path
import re
import subprocess
import sys

from hosted_ci import git
from nightly_report import api, moment
from numerical_outputs import PARTS as NUMERICAL_PARTS
from reader_outputs import PARTS as READER_PARTS

ROOT = Path(__file__).resolve().parents[2]
WORKFLOW = ".github/workflows/governance-harness.yml"
SHA = "[0-9a-f]{40}"
NUMBER = "[1-9][0-9]*"
JUDGED = re.compile(f"Judge pull_request ({NUMBER}) at ({SHA}) against ({SHA})")
EVIDENCE = re.compile(f"({NUMBER}):({NUMBER}):({NUMBER}):({SHA}):({SHA}):({SHA}):({SHA})")

ROUTE = "Route and document checks"
PLAN = "Workspace selection"
READER_PLAN = "Reader and numerical selection"
CASES = "Case solving and window tests"
VERDICT = "harness"
DECL_SKIPPED = "Declared readers (${{ matrix.part }})"
NUM_SKIPPED = "Numerical change and independent references (${{ matrix.part }})"
EMPTY_DECLARATION = {part: f"Confirm empty declaration part {part}" for part in READER_PARTS if part != "checks"}
NO_NUMERICAL = "Confirm no numerical comparison selected"
# Why: The verdict sees workflow keys, but GitHub's job list shows only these names.
MAC_JOBS = {
    "workspace": ("Product workspace",),
    "workspace-cases": (CASES,),
    "readers": ("External readers, generators and check regressions",),
    "declarations": tuple(f"Declared readers ({part})" for part in READER_PARTS if part != "checks"),
    "native-build": ("Native build and window assets",),
    "numerical": tuple(f"Numerical change and independent references ({part})" for part in NUMERICAL_PARTS),
}
LINUX_JOBS = {
    "changes": ROUTE,
    "safety": "Safety scans and Python syntax",
    "workspace-plan": PLAN,
    "reader-plan": READER_PLAN,
    "harness": VERDICT,
}


class Unproved(Exception):
    """The push has no single complete run to rely on."""


def require(condition, reason):
    if not condition:
        raise Unproved(reason)


def added(root: Path, head: str, before: str) -> tuple[str, str]:
    """(pull request head, tree) of a merge onto the previous tip that adds nothing to that head."""
    _, *parents = git(root, "rev-list", "--parents", "-n", "1", head).split()
    require(len(parents) == 2, "the pushed commit is not a two-parent merge")
    first, second = parents
    require(first == before, "the push did not add exactly one merge to the previous tip")
    tree, tested = (git(root, "rev-parse", "--verify", ref + "^{tree}").strip() for ref in (head, second))
    require(tree == tested, "the pushed tree differs from the tree of the pull request head")
    return second, tree


def merged(root: Path, head: str, before: str) -> tuple[str, str]:
    """As `added`, for a head that already contains the previous tip."""
    second, tree = added(root, head, before)
    # Why: Selection starts at the merge base. An equal tree on an older base selected a different change.
    require(git(root, "merge-base", "--all", before, second).split() == [before],
            "the pull request head does not contain the base it merged into")
    return second, tree


def step_passed(job, name):
    return [s["conclusion"] for s in job["steps"] if s["name"] == name] == ["success"]


def complete(run, listing, mode):
    """The jobs of one attempt by name, if they are exactly the ones its route requires and all of them passed."""
    jobs = listing["jobs"]
    require(listing["total_count"] == len(jobs), "the job list is incomplete")
    began = moment(run["run_started_at"])
    found = {}
    for job in jobs:
        require((job["run_id"], job["run_attempt"], job["head_sha"]) == (run["id"], run["run_attempt"], run["head_sha"])
                and job["status"] == "completed" and job["name"] not in found, "the job list mixes or repeats jobs")
        # Why: Rerunning only the failed jobs relists the others under the new attempt, with their earlier start.
        require(moment(job["started_at"]) >= began, "the jobs come from more than one attempt")
        found[job["name"]] = job
    require({ROUTE, PLAN, READER_PLAN} <= found.keys(), "a required job is missing")
    documents = step_passed(found[ROUTE], "Verify the route and parse changed specifications")
    require(mode in ("product", "documentation") and documents == (mode == "documentation"), "the routes differ")
    skipped = set()
    if documents:
        skipped = {PLAN, CASES, *MAC_JOBS["workspace"]}
    elif step_passed(found[PLAN], "Confirm single Mac selection"):
        skipped = {CASES}
    active_declarations = [part for part, step in EMPTY_DECLARATION.items()
                           if not step_passed(found[READER_PLAN], step)]
    no_numerical = step_passed(found[READER_PLAN], NO_NUMERICAL)
    names = {*LINUX_JOBS.values(), *MAC_JOBS["workspace"], *MAC_JOBS["workspace-cases"],
             *MAC_JOBS["readers"], *MAC_JOBS["native-build"]}
    if active_declarations:
        names |= {f"Declared readers ({part})" for part in active_declarations}
    else:
        names.add(DECL_SKIPPED)
        skipped.add(DECL_SKIPPED)
    if no_numerical:
        names.add(NUM_SKIPPED)
        skipped.add(NUM_SKIPPED)
    else:
        names |= set(MAC_JOBS["numerical"])
    require(found.keys() == names, "the attempt did not have exactly the required jobs")
    require(all(job["conclusion"] == ("skipped" if name in skipped else "success") for name, job in found.items()),
            "a required job did not pass")
    return found


def find(root: Path, env, mode: str, read=lambda path: api("GET", path)) -> str:
    """The evidence for this push. Raises on any doubt, including an answer without the expected fields."""
    repository, head, before = env["GITHUB_REPOSITORY"], env["HEAD_SHA"], env["BASE_SHA"]
    require(env["GITHUB_EVENT_NAME"] == "push" and env["GITHUB_REF"] == "refs/heads/main", "this is not a push to main")
    require(env["GITHUB_RUN_ATTEMPT"] == "1", "a rerun must gather its own evidence")
    second, tree = merged(root, head, before)

    actions = f"/repos/{repository}/actions"
    listing = read(f"{actions}/workflows/{Path(WORKFLOW).name}/runs?head_sha={second}&per_page=100")
    # Why: A second pull request with this head, or a second event on this one, may have tested another base.
    require(listing["total_count"] == 1, "the pull request head does not have exactly one run of the required workflow")
    run, = listing["workflow_runs"]
    number, attempt = run["id"], run["run_attempt"]
    require(run["path"] == WORKFLOW and run["event"] == "pull_request" and run["head_sha"] == second
            and run["repository"]["full_name"] == repository and run["head_repository"]["full_name"] == repository,
            "the run belongs to another workflow, event, commit or repository")
    require((run["status"], run["conclusion"]) == ("completed", "success"), "the run did not complete and pass")
    jobs = complete(run, read(f"{actions}/runs/{number}/attempts/{attempt}/jobs?per_page=100"), mode)

    judged = [match for step in jobs[VERDICT]["steps"]
              if step["conclusion"] == "success" and (match := JUDGED.fullmatch(step["name"]))]
    require(len(judged) == 1, "the run does not name the pull request and base it judged")
    pull, tested, base = judged[0].groups()
    require(tested == second, "the run judged another head")
    require(base == before, "the run compared with a different base")
    # Why: GitHub empties this list once a pull request closes. Where it names one, it must be the same.
    named, home = run["pull_requests"], run["repository"]["id"]
    require(isinstance(named, list) and all(
        (p["number"], p["head"]["sha"], p["base"]["ref"], p["head"]["repo"]["id"], p["base"]["repo"]["id"])
        == (int(pull), second, "main", home, home) for p in named), "the run names another pull request")
    request = read(f"/repos/{repository}/pulls/{pull}")
    require(request["number"] == int(pull) and request["head"]["sha"] == second and request["base"]["ref"] == "main"
            and request["base"]["repo"]["full_name"] == repository and request["head"]["repo"]["full_name"] == repository,
            "the merged commit is not that pull request's head")
    require(request["merged"] is True and request["merge_commit_sha"] == head, "the push is not that pull request's merge")
    evidence = f"{pull}:{number}:{attempt}:{before}:{second}:{head}:{tree}"
    require(EVIDENCE.fullmatch(evidence), "the run or the commits have no full identity")
    return evidence


def matched(root: Path, evidence, env) -> bool:
    """Whether this attempt recorded the evidence for this push, and Git still shows the same commits and tree."""
    match = EVIDENCE.fullmatch(evidence) if isinstance(evidence, str) else None
    if not match or env.get("GITHUB_EVENT_NAME") != "push" or env.get("GITHUB_RUN_ATTEMPT") != "1":
        return False
    base, tested, head, tree = match.groups()[3:]
    if (base, head) != (env.get("BASE_SHA"), env.get("HEAD_SHA")):
        return False
    try:
        return added(root, head, base) == (tested, tree)
    except (Unproved, OSError, subprocess.CalledProcessError):
        return False


def statement(evidence, env):
    pull, run, attempt, base, tested, head, tree = EVIDENCE.fullmatch(evidence).groups()
    url = f"{env.get('GITHUB_SERVER_URL', 'https://github.com')}/{env['GITHUB_REPOSITORY']}/actions/runs/{run}/attempts/{attempt}"
    return (f"No Mac job ran on {head}. This result relies on pull request {pull}, whose run {url} passed every "
            f"required job on {tested}, with the same tree {tree} and the same base {base}.")


def main() -> int:
    values = {"evidence": ""}
    try:
        evidence = find(ROOT, os.environ, os.environ["MODE"])
        pull, run, attempt = evidence.split(":")[:3]
        print(statement(evidence, os.environ))
        values = {"evidence": evidence, "pull": pull, "run": f"{run} attempt {attempt}"}
    except Unproved as reason:
        print(f"Every job runs: {reason}.")
    except Exception as error:
        # Why: Unreadable evidence costs a full run. No failure here may stop or shorten this one.
        print(f"Every job runs: the evidence could not be read ({repr(error)[:200]}).")
    with open(os.environ["GITHUB_OUTPUT"], "a", encoding="utf-8") as stream:
        stream.writelines(f"{key}={value}\n" for key, value in values.items())
    return 0


if __name__ == "__main__":
    sys.exit(main())
