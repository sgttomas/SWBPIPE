"""Exercise both kinds of prior PR evidence on real two-parent Git histories."""
from copy import deepcopy
import http.client
from http.server import BaseHTTPRequestHandler, HTTPServer
import json
import os
from pathlib import Path
import re
import shlex
import shutil
import subprocess
import threading
import urllib.error

import pytest

import main_evidence
import nightly_report
from test_hosted_ci_workflows import CHECK_NAMES, HARNESS, NIGHTLY, UNPROVED, aggregate_command, workflow
from test_nightly_report import CANCELLED, History, gate_decision, gate_issue, reconcile
from test_nightly_report import run as attempt_of

ROOT = Path(__file__).resolve().parents[2]
REPO = "o/r"
PULL, RUN = 31, 7001
CONFIRM = "Confirm single Mac selection"
PARSE = "Verify the route and parse changed specifications"
RELY = "Rely on pull request 31, run 7001 attempt 1"
SOURCE = "product/app/src/entry.rs"
OTHER = "product/window/shell/src/entry.ts"
ORIGINAL = "first\nsecond\nthird\nfourth\nfifth\nsixth\n"


def git(root, *args):
    return subprocess.run(["git", "-C", str(root), "-c", "user.name=T", "-c", "user.email=t@example.invalid",
                           "-c", "commit.gpgsign=false", *args], check=True, capture_output=True, text=True).stdout.strip()


class Main:
    """A repository whose main takes a pull request by a merge that adds nothing, and GitHub's record of its run."""

    def __init__(self, root, *, documents=False, consumer=False):
        self.root = root
        root.mkdir()
        git(root, "init", "-q", "-b", "main")
        if documents:
            self.commit("product/app/Cargo.toml", '[package]\nname = "app"\n')
            self.commit("product/checks/outside.json", json.dumps({"documents": ["NOTICE", "docs/"]}))
            self.commit("product/checks/swbpipe-checks.json", json.dumps({
                "checks": [{"id": "reader", "argv": ["check"], "inputs": ["docs/input.md"]}]}))
            self.commit("NOTICE", "Original terms")
        self.older = self.commit(SOURCE, ORIGINAL)
        self.base = self.commit("shared", "1")
        git(root, "switch", "-q", "-c", "work")
        revised = 'const TEXT: &str = include_str!("../../../NOTICE");\n' if consumer else ORIGINAL.replace("first", "revised")
        self.tested = self.commit(SOURCE, revised)
        git(root, "switch", "-q", "main")
        git(root, "merge", "-q", "--no-ff", "-m", "merge", "work")
        self.head = git(root, "rev-parse", "HEAD")
        self.mode, self.env = "product", {}
        self.runs = [{
            "id": RUN, "run_attempt": 1, "path": main_evidence.WORKFLOW, "event": "pull_request", "head_sha": self.tested,
            "status": "completed", "conclusion": "success", "run_started_at": "2026-12-23T09:00:00Z",
            "repository": {"full_name": REPO, "id": 5}, "head_repository": {"full_name": REPO, "id": 5}, "pull_requests": []}]
        self.jobs = [self.job(name) for name in (*main_evidence.LINUX_JOBS.values(),
                                                 *(n for group in main_evidence.MAC_JOBS.values() for n in group))]
        self.named("harness")["steps"].append(
            {"name": f"Judge pull_request {PULL} at {self.tested} against {self.base}", "conclusion": "success"})
        self.named("Workspace selection")["steps"].append({"name": CONFIRM, "conclusion": "skipped"})
        self.named("Reader and numerical selection")["steps"].extend(
            {"name": step, "conclusion": "skipped"}
            for step in (*main_evidence.EMPTY_DECLARATION.values(), main_evidence.NO_NUMERICAL)
        )
        self.named("Route and document checks")["steps"].append({"name": PARSE, "conclusion": "skipped"})
        self.pull = {"number": PULL, "merged": True, "merge_commit_sha": self.head, "labels": [],
                     "head": {"sha": self.tested, "repo": {"full_name": REPO}},
                     "base": {"ref": "main", "repo": {"full_name": REPO}}}
        self.answers = {}
        self.asked = []

    def commit(self, name, text, message=None):
        (self.root / name).parent.mkdir(parents=True, exist_ok=True)
        (self.root / name).write_text(text)
        git(self.root, "add", name)
        git(self.root, "commit", "-qm", message or name)
        return git(self.root, "rev-parse", "HEAD")

    def job(self, name):
        return {"name": name, "run_id": RUN, "run_attempt": 1, "head_sha": self.tested, "status": "completed",
                "conclusion": "success", "started_at": "2026-12-23T09:05:00Z",
                "steps": [{"name": "Set up job", "conclusion": "success"}]}

    def named(self, name):
        job, = [job for job in self.jobs if job["name"] == name]
        return job

    def step(self, job, name):
        step, = [step for step in self.named(job)["steps"] if step["name"].startswith(name)]
        return step

    def pushed(self, head):
        """A different commit reached main in place of the recorded merge."""
        self.head = self.pull["merge_commit_sha"] = head

    def amend(self, tree, *parents):
        self.pushed(git(self.root, "commit-tree", tree + "^{tree}", *(arg for p in parents for arg in ("-p", p)), "-m", "x"))

    def read(self, path):
        self.asked.append(path)
        kind = "pull" if "/pulls/" in path else "jobs" if "/jobs" in path else "runs"
        if kind in self.answers:
            answer = self.answers[kind]
            if isinstance(answer, Exception):
                raise answer
            return answer
        if kind == "runs":
            assert path == (f"/repos/{REPO}/actions/workflows/governance-harness.yml/runs"
                            f"?head_sha={self.tested}&per_page=100")
            return {"total_count": len(self.runs), "workflow_runs": self.runs}
        if kind == "jobs":
            attempt = self.runs[0]["run_attempt"]
            assert path == f"/repos/{REPO}/actions/runs/{RUN}/attempts/{attempt}/jobs?per_page=100"
            return {"total_count": len(self.jobs), "jobs": self.jobs}
        assert path == f"/repos/{REPO}/pulls/{PULL}"
        return self.pull

    def environment(self):
        return {"GITHUB_EVENT_NAME": "push", "GITHUB_REF": "refs/heads/main", "GITHUB_RUN_ATTEMPT": "1",
                "GITHUB_REPOSITORY": REPO, "HEAD_SHA": self.head, "BASE_SHA": self.base, "MODE": self.mode, **self.env}

    def find(self):
        return main_evidence.find(self.root, self.environment(), self.mode, self.read)

    def decide(self, monkeypatch, output):
        """The step as the workflow runs it. It must pass, whatever it finds."""
        for key, value in self.environment().items():
            monkeypatch.setenv(key, value)
        monkeypatch.setenv("GITHUB_OUTPUT", str(output))
        monkeypatch.setattr(main_evidence, "ROOT", self.root)
        monkeypatch.setattr(main_evidence, "find", lambda root, env, mode, find=main_evidence.find: find(root, env, mode, self.read))
        output.write_text("")
        assert main_evidence.main() == 0
        return dict(line.split("=", 1) for line in output.read_text().splitlines())


@pytest.fixture(scope="module")
def seed(tmp_path_factory):
    return Main(tmp_path_factory.mktemp("main-evidence") / "repo")


@pytest.fixture
def main(tmp_path, seed):
    candidate = deepcopy(seed)
    candidate.root = shutil.copytree(seed.root, tmp_path / "repo")
    return candidate


def documents(main):
    main.mode = "documentation"
    main.step("Route and document checks", PARSE)["conclusion"] = "success"
    for name in ("Product workspace", "Workspace selection", "Case solving and window tests"):
        main.named(name)["conclusion"] = "skipped"
        main.named(name)["steps"] = []


def single(main):
    main.step("Workspace selection", CONFIRM)["conclusion"] = "success"
    main.named("Case solving and window tests")["conclusion"] = "skipped"


def rerun(main):
    """Every job ran again in the second attempt."""
    main.runs[0].update(run_attempt=2, run_started_at="2026-12-23T12:00:00Z")
    for job in main.jobs:
        job.update(run_attempt=2, started_at="2026-12-23T12:03:00Z")


def partial_readers(main):
    for part in ("native", "reference", "panels"):
        main.step("Reader and numerical selection", main_evidence.EMPTY_DECLARATION[part])["conclusion"] = "success"
        main.jobs.remove(main.named(f"Declared readers ({part})"))
    main.step("Reader and numerical selection", main_evidence.NO_NUMERICAL)["conclusion"] = "success"
    for name in main_evidence.MAC_JOBS["numerical"]:
        main.jobs.remove(main.named(name))
    main.jobs.append({**main.job(main_evidence.NUM_SKIPPED), "conclusion": "skipped", "steps": []})


def no_readers(main):
    for step in main_evidence.EMPTY_DECLARATION.values():
        main.step("Reader and numerical selection", step)["conclusion"] = "success"
    for name in main_evidence.MAC_JOBS["declarations"]:
        main.jobs.remove(main.named(name))
    main.jobs.append({**main.job(main_evidence.DECL_SKIPPED), "conclusion": "skipped", "steps": []})
    main.step("Reader and numerical selection", main_evidence.NO_NUMERICAL)["conclusion"] = "success"
    for name in main_evidence.MAC_JOBS["numerical"]:
        main.jobs.remove(main.named(name))
    main.jobs.append({**main.job(main_evidence.NUM_SKIPPED), "conclusion": "skipped", "steps": []})


@pytest.mark.parametrize("route", [lambda main: None, single, documents, rerun, partial_readers, no_readers])
def test_one_complete_passed_run_of_the_same_content_stands_in_for_the_mac_jobs(main, route, monkeypatch, tmp_path, capsys):
    route(main)
    attempt = main.runs[0]["run_attempt"]
    tree = git(main.root, "rev-parse", main.head + "^{tree}")
    expected = f"{PULL}:{RUN}:{attempt}:{main.base}:{main.tested}:{main.head}:{tree}"
    assert main.find() == expected
    assert main.decide(monkeypatch, tmp_path / "output") == {
        "evidence": expected, "pull": str(PULL), "run": f"{RUN} attempt {attempt}"}
    said = capsys.readouterr().out
    assert "No Mac job ran" in said and f"/{REPO}/actions/runs/{RUN}/attempts/{attempt}" in said


def test_a_job_that_starts_in_the_same_second_as_its_run_counts(main):
    main.named("Route and document checks")["started_at"] = main.runs[0]["run_started_at"]
    assert main.find()


def wrong_tree(main):
    (main.root / "extra").write_text("resolved by hand")
    git(main.root, "add", "extra")
    git(main.root, "commit", "-q", "--amend", "--no-edit")
    main.pushed(git(main.root, "rev-parse", "HEAD"))


def replaced(main):
    # Why: A local replacement would show the tested tree in place of the one that was pushed.
    clean = main.head
    wrong_tree(main)
    git(main.root, "replace", main.head, clean)
    assert git(main.root, "rev-parse", main.head + "^{tree}") == git(main.root, "rev-parse", main.tested + "^{tree}")


def base_outside_the_head(main):
    # Why: As in run 50540699186, the head already held the change of a base it never merged, so the trees agree.
    git(main.root, "switch", "-q", "--detach", main.older)
    main.base = main.commit("shared", "1", "the same change by another commit")
    main.amend(main.tested, main.base, main.tested)
    main.step("harness", "Judge")["name"] = f"Judge pull_request {PULL} at {main.tested} against {main.base}"


def two_merges(main):
    main.env["BASE_SHA"] = main.older


def association(main, number=PULL, sha=None, ref="main", source=5, target=5):
    """A pull request as GitHub's run listing names it while it is open."""
    return {"number": number, "head": {"sha": sha or main.tested, "ref": "work", "repo": {"id": source}},
            "base": {"sha": main.base, "ref": ref, "repo": {"id": target}}}


def test_an_open_pull_request_named_by_the_run_agrees(main):
    main.runs[0]["pull_requests"] = [association(main)]
    assert main.find()


def second_pull_request(main):
    main.runs.append({**deepcopy(main.runs[0]), "id": RUN + 1})


def carried_over(main):
    # Why: As in run 51233938934 attempt 2, GitHub relabels jobs it did not rerun with the new attempt number.
    rerun(main)
    main.named("Product workspace")["started_at"] = "2026-12-23T09:05:00Z"


def judged(main, **change):
    values = {"pull": PULL, "at": main.tested, "against": main.base, **change}
    main.step("harness", "Judge")["name"] = "Judge pull_request {pull} at {at} against {against}".format(**values)


REFUSED = {
    "main repair": (lambda m: m.pull.update(labels=[{"name": "repairs-main"}]), "main repair"),
    "missing labels": (lambda m: m.pull.pop("labels"), "unavailable labels"),
    "wrong tree": (wrong_tree, "tree differs"),
    "squash": (lambda m: m.amend(m.tested, m.base), "not a two-parent merge"),
    "direct push": (lambda m: m.pushed(m.commit("direct", "3")), "not a two-parent merge"),
    "three parents": (lambda m: m.amend(m.tested, m.base, m.tested, m.older), "not a two-parent merge"),
    "two merges in one push": (two_merges, "exactly one merge"),
    "stale base in Git": (base_outside_the_head, "does not contain the base"),
    "stale base in the run": (lambda m: judged(m, against=m.older), "different base"),
    "no run": (lambda m: m.runs.clear(), "exactly one run"),
    "second pull request with the same head": (second_pull_request, "exactly one run"),
    "hidden second run": (lambda m: m.answers.update(runs={"total_count": 2, "workflow_runs": m.runs}), "exactly one run"),
    "another workflow": (lambda m: m.runs[0].update(path=".github/workflows/nightly-full-ci.yml"), "another workflow"),
    "another event": (lambda m: m.runs[0].update(event="workflow_dispatch"), "another workflow, event"),
    "another commit": (lambda m: m.runs[0].update(head_sha=m.base), "another workflow, event, commit"),
    "another repository": (lambda m: m.runs[0].update(repository={"full_name": "o/fork"}), "repository"),
    "a fork's head": (lambda m: m.runs[0].update(head_repository={"full_name": "o/fork"}), "repository"),
    "failed run": (lambda m: m.runs[0].update(conclusion="failure"), "did not complete and pass"),
    "cancelled run": (lambda m: m.runs[0].update(conclusion="cancelled"), "did not complete and pass"),
    "running again": (lambda m: m.runs[0].update(status="in_progress"), "did not complete and pass"),
    "evidence split over two attempts": (carried_over, "more than one attempt"),
    "job of another run": (lambda m: m.named("Product workspace").update(run_id=RUN + 1), "mixes"),
    "job of another attempt": (lambda m: m.named("Product workspace").update(run_attempt=2), "mixes"),
    "job of another head": (lambda m: m.named("Product workspace").update(head_sha=m.base), "mixes"),
    "unfinished job": (lambda m: m.named("Product workspace").update(status="in_progress"), "mixes"),
    "repeated job": (lambda m: m.jobs.append(m.job("Product workspace")), "repeats"),
    "unknown job": (lambda m: m.jobs.append(m.job("Added check")), "exactly the required jobs"),
    "truncated job list": (lambda m: m.answers.update(jobs={"total_count": len(m.jobs) + 1, "jobs": m.jobs}), "incomplete"),
    "document run for a product push": (lambda m: (documents(m), setattr(m, "mode", "product")), "routes differ"),
    "product run for a document push": (lambda m: setattr(m, "mode", "documentation"), "routes differ"),
    "unknown route": (lambda m: setattr(m, "mode", ""), "routes differ"),
    "unexplained single Mac": (lambda m: m.named("Case solving and window tests").update(conclusion="skipped"), "did not pass"),
    "single Mac with a second Mac": (lambda m: (single(m), m.named("Case solving and window tests").update(conclusion="success")),
                                     "did not pass"),
    "unconfirmed skipped declaration": (lambda m: m.jobs.remove(m.named("Declared readers (window)")),
                                        "exactly the required jobs"),
    "confirmed empty declaration still present": (
        lambda m: m.step("Reader and numerical selection", main_evidence.EMPTY_DECLARATION["window"]).update(conclusion="success"),
        "exactly the required jobs"),
    "unconfirmed skipped numerical": (
        lambda m: (
            [m.jobs.remove(m.named(n)) for n in main_evidence.MAC_JOBS["numerical"]],
            m.jobs.append({**m.job(main_evidence.NUM_SKIPPED), "conclusion": "skipped", "steps": []}),
        ),
        "exactly the required jobs"),
    "no judged base": (lambda m: m.named("harness")["steps"].pop(), "does not name"),
    "two judged bases": (lambda m: m.named("harness")["steps"].append(dict(m.step("harness", "Judge"))), "does not name"),
    "unfinished judgment": (lambda m: m.step("harness", "Judge").update(conclusion="failure"), "does not name"),
    "judged another head": (lambda m: judged(m, at=m.older), "another head"),
    "pull request moved on": (lambda m: m.pull["head"].update(sha=m.older), "not that pull request's head"),
    "pull request into another branch": (lambda m: m.pull["base"].update(ref="stack"), "not that pull request's head"),
    "pull request of another repository": (lambda m: m.pull["base"].update(repo={"full_name": "o/fork"}), "not that pull"),
    "another pull request": (lambda m: m.pull.update(number=32), "not that pull request's head"),
    "abbreviated commit": (lambda m: m.pushed("HEAD"), "no full identity"),
    "the run names another pull request": (
        lambda m: m.runs[0].update(pull_requests=[association(m, number=32)]), "names another pull request"),
    "the run names another head": (
        lambda m: m.runs[0].update(pull_requests=[association(m, sha=m.older)]), "names another pull request"),
    "the run names another base branch": (
        lambda m: m.runs[0].update(pull_requests=[association(m, ref="stack")]), "names another pull request"),
    "the run names another head repository": (
        lambda m: m.runs[0].update(pull_requests=[association(m, source=6)]), "names another pull request"),
    "the run names another base repository": (
        lambda m: m.runs[0].update(pull_requests=[association(m, target=6)]), "names another pull request"),
    "the run names a second pull request": (
        lambda m: m.runs[0].update(pull_requests=[association(m), association(m, number=32)]), "names another pull request"),
    **{f"associations given as {wrong!r}": (
        lambda m, wrong=wrong: m.runs[0].update(pull_requests=wrong), "names another pull request")
       for wrong in ({}, "", None, 0, False, ())},
    "pull request from a fork": (lambda m: m.pull["head"].update(repo={"full_name": "o/fork"}), "not that pull request's head"),
    "unmerged pull request": (lambda m: m.pull.update(merged=False), "not that pull request's merge"),
    "pull request merged by another commit": (lambda m: m.pull.update(merge_commit_sha=m.tested), "not that pull request's merge"),
    "replaced tree": (replaced, "tree differs"),
    "rerun of the push": (lambda m: m.env.update(GITHUB_RUN_ATTEMPT="2"), "its own evidence"),
    "manual run": (lambda m: m.env.update(GITHUB_EVENT_NAME="workflow_dispatch"), "not a push to main"),
    "another branch": (lambda m: m.env.update(GITHUB_REF="refs/heads/other"), "not a push to main"),
}


@pytest.mark.parametrize("name", REFUSED)
def test_every_gap_in_the_evidence_runs_every_job(main, name, monkeypatch, tmp_path, capsys):
    change, reason = REFUSED[name]
    change(main)
    with pytest.raises(main_evidence.Unproved, match=reason):
        main.find()
    assert main.decide(monkeypatch, tmp_path / "output") == {"evidence": ""}
    assert capsys.readouterr().out.startswith("Every job runs: ")


def advance(main, name=OTHER, text="ordinary edit"):
    git(main.root, "switch", "-q", "--detach", main.base)
    main.base = main.commit(name, text)
    git(main.root, "merge", "-q", "--no-ff", "-m", "merge", "work")
    main.pushed(git(main.root, "rev-parse", "HEAD"))


def test_advanced_main_reuses_the_tested_delta_and_reports_the_combination_as_unverified(main):
    original = main.base
    advance(main)
    results = relied(main)
    receipt = results["changes"]["outputs"]["evidence"]
    assert receipt.endswith(f":delta:{original}:{original}")
    passed, notice = verdict(main, results)
    assert passed and "combined tree" in notice and "untested on Mac" in notice
    assert "nightly" in notice and "Rerun the whole push workflow" in notice
    for invalid in (receipt.partition(":delta:")[0], receipt.replace(original, main.older),
                    receipt[:-40] + main.base, receipt.replace(main.tested, original)):
        results["changes"]["outputs"]["evidence"] = invalid
        assert not verdict(main, results)[0]
    judged(main, against=main.base)
    assert main.find().endswith(f":delta:{main.base}:{original}")
    judged(main, against=main.older)
    with pytest.raises(main_evidence.Unproved, match="different merge base"):
        main.find()
    judged(main, against=main.tested)
    with pytest.raises(main_evidence.Unproved, match="outside the main history"):
        main.find()


@pytest.mark.parametrize("name,consumer,eligible", [
    ("NOTICE", False, True), ("NOTICE", True, False), ("docs/input.md", False, False),
    ("docs/PRD.md", False, False), ("docs/note.md", False, True), ("UNKNOWN", False, False),
])
def test_intervening_documents_use_the_merged_consumers(tmp_path, name, consumer, eligible):
    main = Main(tmp_path / "repo", documents=True, consumer=consumer)
    advance(main, name, "Replacement terms")
    if eligible:
        results = relied(main)
        assert verdict(main, results)[0]
        main.pull["labels"] = [{"name": "repairs-main"}]
        with pytest.raises(main_evidence.Unproved, match="main repair"):
            main.find()
    else:
        with pytest.raises(main_evidence.Unproved, match="main advanced"):
            main.find()


def test_clean_merge_of_disjoint_hunks_is_still_a_different_file(main):
    advance(main, SOURCE, ORIGINAL.replace("sixth", "different"))
    with pytest.raises(main_evidence.Unproved, match="tested delta"):
        main.find()


def test_extra_merge_resolution_and_replacement_do_not_reuse_a_pass(main):
    advance(main)
    clean = main.head
    receipt = main.find()
    wrong_tree(main)
    git(main.root, "replace", main.head, clean)
    with pytest.raises(main_evidence.Unproved, match="tested delta"):
        main.find()
    forged = receipt.replace(clean, main.head)
    assert not main_evidence.matched(main.root, forged, main.environment())


def test_multiple_merge_bases_cannot_select_a_comparison(main):
    first = main.tested
    advance(main)
    second = main.base
    main.amend(main.head, first, second)
    one = main.head
    main.amend(main.head, second, first)
    main.base = main.head
    main.amend(one, main.base, one)
    assert set(git(main.root, "merge-base", "--all", main.base, one).splitlines()) == {first, second}
    with pytest.raises(main_evidence.Unproved, match="ambiguous merge base"):
        main.find()


def test_drift_in_check_inputs_and_unknown_files_requires_fresh_work(main):
    advance(main, ".github/workflows/governance-harness.yml")
    with pytest.raises(main_evidence.Unproved, match="main advanced over inputs outside ordinary"):
        main.find()
    raw = main_evidence.delta(main.root, main.base, main.head)
    assert main_evidence.ordinary(raw)
    for path in ("docs/PRD.md", "docs/PRD.sha256", "product/Cargo.toml", "product/checks/selection.py",
                 "product/app/Cargo.toml", "product/Cargo.lock", "product/app/build.rs",
                 "product/window/shell/tsconfig.json", "product/window/shell/package.json", "product/app/swbpipe-checks.json",
                 "rust-toolchain.toml", "product/runner/verification/compare.py", "product/reference/judge.rs",
                 "product/app/src/generated/tool.rs", "product/app/src/bin/command.rs", "other"):
        assert not main_evidence.ordinary(raw.replace(SOURCE, path))
    for change in ("", raw[:-1], raw + "unexpected\0", raw.replace("100644", "100755"),
                   raw.replace("100644", "120000"), raw.replace("100644", "160000")):
        assert not main_evidence.ordinary(change)


JOB_NAMES = [*main_evidence.LINUX_JOBS.values(), *(n for group in main_evidence.MAC_JOBS.values() for n in group)]


@pytest.mark.parametrize("name", JOB_NAMES)
def test_each_required_job_must_be_present_and_passed(main, name):
    job = main.named(name)
    for conclusion in ("failure", "cancelled", "skipped", "timed_out", "neutral", None):
        job["conclusion"] = conclusion
        with pytest.raises(main_evidence.Unproved, match="did not pass"):
            main.find()
    main.jobs.remove(job)
    with pytest.raises(main_evidence.Unproved, match="required job is missing|exactly the required jobs"):
        main.find()


@pytest.mark.parametrize("kind", ["runs", "jobs", "pull"])
@pytest.mark.parametrize("answer", [
    None, [], {}, "unavailable", {"total_count": 1}, {"total_count": 1, "workflow_runs": [{}], "jobs": [{}]},
    {"total_count": 1, "workflow_runs": [None], "jobs": [None]}, {"message": "Not Found"}, OSError("unreachable"),
    TimeoutError("slow"), http.client.IncompleteRead(b"{", 74), RuntimeError("anything else"), urllib.error.HTTPError("u", 403, "Resource not accessible by integration", None, None),
    json.JSONDecodeError("not JSON", "", 0),
])
def test_an_unreadable_answer_from_github_runs_every_job(main, kind, answer, monkeypatch, tmp_path, capsys):
    main.answers[kind] = answer
    assert main.decide(monkeypatch, tmp_path / "output") == {"evidence": ""}
    assert capsys.readouterr().out.startswith("Every job runs: ")


def test_unreadable_history_runs_every_job(main, monkeypatch, tmp_path):
    main.pushed("d" * 40)
    assert main.decide(monkeypatch, tmp_path / "output") == {"evidence": ""} and not main.asked


@pytest.mark.parametrize("cut", ["runs", "jobs", "pull"])
def test_a_truncated_reply_over_http_runs_every_job(main, cut, monkeypatch, tmp_path, capsys):
    class Reply(BaseHTTPRequestHandler):
        def do_GET(self):
            body = json.dumps(main.read(self.path)).encode()
            kind = "pull" if "/pulls/" in self.path else "jobs" if "/jobs" in self.path else "runs"
            self.send_response(200)
            self.send_header("Content-Length", str(len(body)))
            self.end_headers()
            self.wfile.write(body[:16] if kind == cut else body)

        def log_message(self, *args):
            pass

    server = HTTPServer(("127.0.0.1", 0), Reply)
    thread = threading.Thread(target=server.serve_forever)
    thread.start()
    try:
        output = tmp_path / "output"
        output.write_text("")
        for key, value in {**main.environment(), "GITHUB_API_URL": f"http://127.0.0.1:{server.server_port}",
                           "GH_TOKEN": "none", "GITHUB_OUTPUT": str(output)}.items():
            monkeypatch.setenv(key, value)
        monkeypatch.setattr(main_evidence, "ROOT", main.root)
        assert main_evidence.main() == 0 and output.read_text() == "evidence=\n"
        assert "IncompleteRead" in capsys.readouterr().out
    finally:
        server.shutdown()
        thread.join()
        server.server_close()


def relied(main, **changes):
    results = {name: {"result": "success", "outputs": {}} for name in workflow(HARNESS)["jobs"]["harness"]["needs"]}
    for name in main_evidence.MAC_JOBS:
        results[name] = {"result": "skipped", "outputs": {}}
    results["changes"]["outputs"] = {"mode": "product", "evidence": main.find()}
    results["workspace-plan"]["outputs"] = {"primary": "p", "cases": "c"}
    return {**results, **changes}


def verdict(main, results, **env):
    """The final job's command in a checkout of the depth that job uses."""
    jobs = workflow(HARNESS)["jobs"]
    command = aggregate_command(jobs, "harness")
    checkout = main.root.parent / "checkout"
    if not checkout.exists():
        depth = jobs["harness"]["steps"][0]["with"]["fetch-depth"]
        assert depth == "0"
        git(main.root.parent, "clone", "-q", main.root.as_uri(), str(checkout))
        shutil.copytree(ROOT / "tools/software_workflow", checkout / "tools/software_workflow",
                        ignore=shutil.ignore_patterns("__pycache__", "fixtures", "test_*"))
        if (checkout / "product/checks").exists():
            for file in (ROOT / "product/checks").glob("*.py"):
                shutil.copyfile(file, checkout / "product/checks" / file.name)
    done = subprocess.run(shlex.split(command), cwd=checkout, capture_output=True, text=True,
                          env={**os.environ, **main.environment(), "RESULTS": json.dumps(results), **env})
    assert "Traceback" not in done.stderr
    return done.returncode == 0, done.stdout


def test_the_verdict_names_the_run_and_claims_no_job_that_did_not_run(main):
    results = relied(main)
    passed, said = verdict(main, results)
    assert passed and f"/actions/runs/{RUN}/attempts/1" in said and "No Mac job ran" in said and f"pull request {PULL}" in said
    for name in results:
        for result in ("failure", "cancelled", "skipped", "success"):
            if result != results[name]["result"]:
                assert not verdict(main, {**results, name: {**results[name], "result": result}})[0], (name, result)
        assert not verdict(main, {key: value for key, value in results.items() if key != name})[0], name
    for env in ({"HEAD_SHA": main.tested}, {"BASE_SHA": main.older}, {"GITHUB_RUN_ATTEMPT": "2"},
                *({"GITHUB_EVENT_NAME": event} for event in ("pull_request", "merge_group", "workflow_dispatch", "schedule"))):
        assert not verdict(main, results, **env)[0], env
    evidence = results["changes"]["outputs"]["evidence"]
    fields = evidence.split(":")
    substituted = [":".join([*fields[:i], "e" * 40, *fields[i + 1:]]) for i in range(3, 7)]
    for wrong in (*substituted, "", " ", "yes", evidence + "\n", evidence.rsplit(":", 1)[0], evidence.replace(main.head, main.tested), 1, ["x"]):
        changed = {**results, "changes": {"result": "success", "outputs": {"mode": "product", "evidence": wrong}}}
        assert not verdict(main, changed)[0], wrong
    single_mac = {**results, "workspace-plan": {"result": "success", "outputs": {"primary": "p", "cases": "none"}}}
    assert verdict(main, single_mac)[0]
    route = {"result": "success", "outputs": {"mode": "documentation", "evidence": evidence}}
    assert not verdict(main, {**results, "changes": route})[0]
    assert verdict(main, {**results, "changes": route, "workspace-plan": {"result": "skipped", "outputs": {}}})[0]


def require_skips(config):
    """Exactly the Mac jobs wait on the evidence, and only a push to main can supply it."""
    jobs = config["jobs"]
    macs = {name for name, job in jobs.items() if job["runs-on"].startswith("macos")}
    assert macs == main_evidence.MAC_JOBS.keys()
    for name, job in jobs.items():
        assert job.get("if", "").endswith(UNPROVED) == (name in macs)
        assert ("evidence" in job.get("if", "")) == (name in macs)
    assert jobs["changes"]["outputs"] == {"mode": "${{ steps.classify.outputs.mode }}",
                                          "documents": "${{ steps.documents.outputs.plan }}",
                                          "evidence": "${{ steps.evidence.outputs.evidence }}"}
    steps = jobs["changes"]["steps"]
    [index] = [i for i, step in enumerate(steps) if step.get("id") == "evidence"]
    assert steps[index:index + 2] == [
        {"name": "Look for a passed run of the same content", "id": "evidence",
         "if": "github.event_name == 'push' && steps.documents.outputs.plan == ''",
         "env": {"GH_TOKEN": "${{ github.token }}", "MODE": "${{ steps.classify.outputs.mode }}"},
         "run": "python3 tools/software_workflow/main_evidence.py"},
        {"name": "Rely on pull request ${{ steps.evidence.outputs.pull }}, run ${{ steps.evidence.outputs.run }}",
         "if": "steps.evidence.outputs.evidence != ''",
         "env": {"EVIDENCE": "${{ steps.evidence.outputs.evidence }}"}, "run": 'echo "$EVIDENCE"'}]
    assert jobs["harness"]["steps"][0]["name"] == (
        "Judge ${{ github.event_name }} ${{ github.event.pull_request.number || github.run_id }}"
        " at ${{ env.HEAD_SHA }} against ${{ env.BASE_SHA }}")


def test_the_workflow_skips_exactly_the_mac_jobs_and_the_nightly_never_skips():
    config = workflow(HARNESS)
    require_skips(config)
    for name in config["jobs"]:
        changed = deepcopy(config)
        if name in main_evidence.MAC_JOBS:
            del changed["jobs"][name]["if"]
        else:
            changed["jobs"][name]["if"] = UNPROVED
        with pytest.raises(AssertionError):
            require_skips(changed)
    listed = {key: name.replace("${{ matrix.part }}", "") for key, name in CHECK_NAMES[HARNESS].items()}
    for key, names in {**{k: (v,) for k, v in main_evidence.LINUX_JOBS.items()}, **main_evidence.MAC_JOBS}.items():
        parts = config["jobs"][key].get("strategy", {}).get("matrix", {}).get("part")
        if isinstance(parts, str):
            parts = list(main_evidence.EMPTY_DECLARATION)
        assert list(names) == ([listed[key].replace("()", f"({part})") for part in parts] if parts else [listed[key]])
    assert main_evidence.LINUX_JOBS.keys() | main_evidence.MAC_JOBS.keys() == config["jobs"].keys()
    assert nightly_report.MAC_JOB_NAMES == {CHECK_NAMES[HARNESS][key] for key in main_evidence.MAC_JOBS}
    assert nightly_report.LINUX_JOB_NAMES == set(main_evidence.LINUX_JOBS.values())
    assert nightly_report.RELIED.fullmatch(RELY)
    nightly = (ROOT / ".github/workflows" / f"{NIGHTLY}.yml").read_text()
    assert "evidence" not in nightly and not re.search(r"^    if: (?!always\(\)$)", nightly, re.M)


def skipping_run(rely=RELY, safety="cancelled", relied=("success",), **changes):
    def entry(name, conclusion, steps=()):
        return {"id": 1, "name": name, "status": "completed", "conclusion": conclusion, "html_url": "",
                "started_at": "2026-11-10T09:00:00Z", "completed_at": "2026-11-10T09:01:00Z",
                "steps": [{"name": step, "conclusion": result} for step, result in steps]}

    jobs = {name: entry(name, "skipped") for name in nightly_report.MAC_JOB_NAMES}
    jobs["Route and document checks"] = entry("Route and document checks", "success", [(rely, result) for result in relied])
    jobs["Workspace selection"] = entry("Workspace selection", "success", [(CONFIRM, "skipped")])
    jobs["Safety scans and Python syntax"] = entry("Safety scans and Python syntax", safety)
    jobs["harness"] = entry("harness", "failure", [("Require every job of the route to have run and passed", "failure")])
    return list({**jobs, **{name: entry(name, result) for name, result in changes.items()}}.values())


class Stopped(History):
    def __call__(self, method, path, payload=None):
        return CANCELLED if "/annotations?" in path else super().__call__(method, path, payload)


def report(monkeypatch, jobs, **run):
    history = Stopped(runs=[attempt_of(1, **run)], jobs={(1, 1): jobs})
    reconcile(monkeypatch, history)
    return [issue["body"] for issue in history.issues]


def test_only_one_successful_step_of_this_workflow_shows_reliance():
    push = attempt_of(1)
    assert nightly_report.relied_on(push, skipping_run()) == RELY
    for relied in (("skipped",), ("failure",), ("cancelled",), (None,), ("success", "success"), ()):
        assert nightly_report.relied_on(push, skipping_run(relied=relied)) is None, relied
    assert nightly_report.relied_on(push, skipping_run(relied=("skipped", "success"))) == RELY
    for name in ("nightly-full-ci", "main-watch", None):
        assert nightly_report.relied_on({**push, "name": name}, skipping_run()) is None, name


def test_the_watch_reads_a_skip_neither_as_a_failure_nor_as_proof(monkeypatch):
    assert report(monkeypatch, skipping_run(safety="success"), conclusion="success") == []
    body, = report(monkeypatch, skipping_run())
    assert nightly_report.REQUIRED in body and "No Mac job ran on this commit" in body and RELY in body
    assert "Product workspace" not in body and not gate_decision([gate_issue(body)])
    failed, = report(monkeypatch, skipping_run(safety="failure"))
    assert nightly_report.REQUIRED not in failed and "No Mac job ran on this commit" in failed
    # Why: Without the named run, or with a Mac job that ran, the skips stay unexplained and block as a failure.
    for jobs in (skipping_run(rely="Rely on pull request , run "), skipping_run(rely="Something else"),
                 skipping_run(**{"Product workspace": "success"}), skipping_run(**{"Product workspace": "failure"}),
                 skipping_run(**{"Declared readers (native)": "failure"})):
        body, = report(monkeypatch, jobs)
        assert nightly_report.REQUIRED not in body and "No Mac job ran" not in body
    body, = report(monkeypatch, skipping_run(**{"Workspace selection": "skipped"}))
    assert nightly_report.REQUIRED not in body
    body, = report(monkeypatch, skipping_run(), event="workflow_dispatch")
    assert nightly_report.EXTRA not in body and "No Mac job ran" not in body

    def planned_skip_run(safety="cancelled", reader_plan="success", **changes):
        def entry(name, conclusion, steps=()):
            return {"id": 1, "name": name, "status": "completed", "conclusion": conclusion, "html_url": "",
                    "started_at": "2026-11-10T09:00:00Z", "completed_at": "2026-11-10T09:01:00Z",
                    "steps": [{"name": step, "conclusion": result} for step, result in steps]}

        confirm = [(step, "success") for step in (*main_evidence.EMPTY_DECLARATION.values(), main_evidence.NO_NUMERICAL)]
        jobs = {
            "Route and document checks": entry("Route and document checks", "success"),
            "Workspace selection": entry("Workspace selection", "success", [(CONFIRM, "skipped")]),
            "Reader and numerical selection": entry("Reader and numerical selection", reader_plan, confirm if reader_plan == "success" else ()),
            "Product workspace": entry("Product workspace", "success"),
            "Case solving and window tests": entry("Case solving and window tests", "success"),
            "External readers, generators and check regressions": entry("External readers, generators and check regressions", "success"),
            "Native build and window assets": entry("Native build and window assets", "success"),
            main_evidence.DECL_SKIPPED: entry(main_evidence.DECL_SKIPPED, "skipped"),
            main_evidence.NUM_SKIPPED: entry(main_evidence.NUM_SKIPPED, "skipped"),
            "Safety scans and Python syntax": entry("Safety scans and Python syntax", safety),
            "harness": entry("harness", "failure", [("Require every job of the route to have run and passed", "failure")]),
        }
        return list({**jobs, **{name: entry(name, result) for name, result in changes.items()}}.values())

    planned_body, = report(monkeypatch, planned_skip_run())
    assert nightly_report.REQUIRED in planned_body and "No Mac job ran" not in planned_body
    cancelled_planner, = report(monkeypatch, planned_skip_run(safety="success", reader_plan="cancelled"))
    assert nightly_report.REQUIRED in cancelled_planner
    dispatch_skip, = report(monkeypatch, planned_skip_run(), event="workflow_dispatch")
    assert nightly_report.EXTRA not in dispatch_skip

    partial_dispatch = [
        {"id": 1, "name": "Route and document checks", "status": "completed", "conclusion": "success", "html_url": "",
         "started_at": "2026-11-10T09:00:00Z", "completed_at": "2026-11-10T09:01:00Z", "steps": []},
        {"id": 2, "name": "Workspace selection", "status": "completed", "conclusion": "success", "html_url": "",
         "started_at": "2026-11-10T09:00:00Z", "completed_at": "2026-11-10T09:01:00Z",
         "steps": [{"name": CONFIRM, "conclusion": "skipped"}]},
        {"id": 3, "name": "Reader and numerical selection", "status": "completed", "conclusion": "success", "html_url": "",
         "started_at": "2026-11-10T09:00:00Z", "completed_at": "2026-11-10T09:01:00Z",
         "steps": [{"name": main_evidence.EMPTY_DECLARATION["native"], "conclusion": "success"}]},
        {"id": 4, "name": "Product workspace", "status": "completed", "conclusion": "success", "html_url": "",
         "started_at": "2026-11-10T09:00:00Z", "completed_at": "2026-11-10T09:01:00Z", "steps": []},
        {"id": 5, "name": "Case solving and window tests", "status": "completed", "conclusion": "success", "html_url": "",
         "started_at": "2026-11-10T09:00:00Z", "completed_at": "2026-11-10T09:01:00Z", "steps": []},
        {"id": 6, "name": "External readers, generators and check regressions", "status": "completed", "conclusion": "success", "html_url": "",
         "started_at": "2026-11-10T09:00:00Z", "completed_at": "2026-11-10T09:01:00Z", "steps": []},
        {"id": 7, "name": "Native build and window assets", "status": "completed", "conclusion": "success", "html_url": "",
         "started_at": "2026-11-10T09:00:00Z", "completed_at": "2026-11-10T09:01:00Z", "steps": []},
        {"id": 8, "name": "Declared readers (reference)", "status": "completed", "conclusion": "success", "html_url": "",
         "started_at": "2026-11-10T09:00:00Z", "completed_at": "2026-11-10T09:01:00Z", "steps": []},
        {"id": 9, "name": "Declared readers (window)", "status": "completed", "conclusion": "cancelled", "html_url": "",
         "started_at": "2026-11-10T09:00:00Z", "completed_at": "2026-11-10T09:01:00Z", "steps": []},
        {"id": 10, "name": "Declared readers (panels)", "status": "completed", "conclusion": "success", "html_url": "",
         "started_at": "2026-11-10T09:00:00Z", "completed_at": "2026-11-10T09:01:00Z", "steps": []},
        {"id": 11, "name": "Numerical change and independent references (comparison)", "status": "completed", "conclusion": "success", "html_url": "",
         "started_at": "2026-11-10T09:00:00Z", "completed_at": "2026-11-10T09:01:00Z", "steps": []},
        {"id": 12, "name": "Safety scans and Python syntax", "status": "completed", "conclusion": "success", "html_url": "",
         "started_at": "2026-11-10T09:00:00Z", "completed_at": "2026-11-10T09:01:00Z", "steps": []},
        {"id": 13, "name": "harness", "status": "completed", "conclusion": "failure", "html_url": "",
         "started_at": "2026-11-10T09:00:00Z", "completed_at": "2026-11-10T09:01:00Z",
         "steps": [{"name": "Require every job of the route to have run and passed", "conclusion": "failure"}]},
    ]
    partial_body, = report(monkeypatch, partial_dispatch, event="workflow_dispatch")
    assert nightly_report.EXTRA not in partial_body
