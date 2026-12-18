"""The safety scans of `harness`, and the repository regressions of the full suite, as lists that the hosted
jobs and an agent's local run share (DEL-01-01).

The shared safety action calls this script on both routes and full runs. It also checks
warrants, ownership, review triggers and source hygiene in separate steps.
Before a push, from a clean checkout at the repository root:

    python3 tools/ci/repository_checks.py --route product --event pull_request --base origin/main --head HEAD

The steps run in order and the first failing step ends the run with its exit status. Each step validates; none
refreshes or rewrites an inventory, digest or declaration. The deliverables check writes
`deliverable-check.json` at the repository root. The document route runs every scan but the Python syntax step,
since it changes no Python; its boundary guard runs whatever the change holds.

The first step holds `docs/PRD.md`, the product definition the owner accepted, to the SHA-256 that `docs/PRD.sha256`
pins (as `shasum -a 256 -c docs/PRD.sha256` would, from the repository root). It reads the checked-out files, not
the diff, so it applies on both routes and for every event. A change the owner has accepted on its exact text
updates the pin in the same pull request. It catches an accidental edit, not a deliberate one that updates both.

The private-term step (`tools/validation/validate_private_terms.py`) applies, on every run, the rule that needs no
private list: no junit `<testsuite>`/`<testsuites>` `hostname` attribute with a real value in what the change adds.
Its term rules (the owner's machine names, matched in plain, split and escaped forms in file contents, paths and
commit metadata) apply only where a term list is given: `PRIVATE_TERMS`, `--terms-file` or `--from-host`, as on an
agent's or the owner's own machine. No hosted workflow is given a term list, so a hosted run applies the junit
rule alone. The full list is applied by the owner's release-candidate scan, with `--require-terms`
(`docs/BUILD_AND_RELEASE.md`).

Base for the diff steps. A pull request and a merge-queue group give their base: it must name a commit, and the
scans cover the complete diff from its merge base with the checked-out head; a base that names no commit, or one
with no merge base, fails the run. A push gives the commit before it, which must name a commit. Workflow dispatch
gives none: its scans cover `HEAD^1..HEAD`, and the run says so. No range is narrowed silently.

Repository regressions (`--regressions`): the tests of the shared tools, the routing and the CI itself
(`REGRESSION_TARGETS`). The readers job runs them on changes to the checks and nightly runs them
(`.github/workflows/nightly-full-ci.yml`).
"""
from __future__ import annotations

import argparse
import hashlib
import os
import re
import subprocess
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
sys.path.insert(0, str(ROOT / "tools/software_workflow"))
from documentation_ci import CANDIDATE_EVENTS, declarative  # noqa: E402  (the declared reader of the specification tree)
DELIVERABLE_CHECK = "deliverable-check.json"
# Discover new check tests together. Select maintained tools explicitly to exclude retired product suites.
REGRESSION_TARGETS = (
    "product/checks",
    "tools/deliverables/test_cli.py",
    "tools/validation/test_execution_boundary.py",
    "tools/software_workflow/test_crate_check.py",
    "tools/software_workflow/test_documentation_ci.py",
    "tools/software_workflow/test_hosted_ci.py",
    "tools/software_workflow/test_hosted_ci_workflows.py",
    "tools/software_workflow/test_assurance_outputs.py",
    "tools/software_workflow/test_main_first.py",
    "tools/software_workflow/test_nightly_report.py",
    "tools/software_workflow/test_repository_checks.py",
    "tools/software_workflow/test_run_record_leaks.py",
    "tools/software_workflow/test_software_workflow.py",
)
ROUTES = ("product", "documentation")
STEP_NAMES = ("Accepted product definition pin",
              "Deliverable dependency structure",
              "Execution boundary and changed specification structure",
              "Conflict markers, credentials and escaping links",
              "Private terms and junit host names",
              "Python syntax")
DOCUMENT_ROUTE_STEPS = frozenset(STEP_NAMES[:5])
PRD = "docs/PRD.md"
PRD_PIN = "docs/PRD.sha256"
# The one line `shasum -a 256 docs/PRD.md` writes.
PIN_LINE = re.compile(rb"([0-9a-f]{64})  docs/PRD\.md\n")


class StepFailed(Exception):
    def __init__(self, name: str, code: int, message: str = ""):
        super().__init__(message or f"{name} failed with exit status {code}")
        self.name, self.code = name, code


def is_commit(root: Path, ref: str) -> bool:
    """As `git rev-parse --verify --quiet "${BASE}^{commit}"`: an empty base names no commit."""
    return subprocess.run(["git", "rev-parse", "--verify", "--quiet", f"{ref}^{{commit}}"], cwd=root,
                          stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL).returncode == 0


def diff_base(root: Path, event: str, base: str, step: str) -> str:
    """The diff steps' base. A pull request's or queue group's is the verified merge base of its base and the
    head; a push's is the commit before it; either fails the step when it cannot be established. A dispatch,
    which has no base, takes `HEAD^1` and says so."""
    if event in CANDIDATE_EVENTS or event == "push":
        if not base or not is_commit(root, base):
            raise StepFailed(step, 1, f"{event} base {base or '(none)'} is unavailable; the complete diff cannot be scanned")
        if event == "push":
            return base
        merged = subprocess.run(["git", "merge-base", base, "HEAD"], cwd=root, capture_output=True, text=True)
        if merged.returncode or not merged.stdout.strip():
            raise StepFailed(step, 1, f"{event} base {base} has no merge base with HEAD; the complete diff cannot be scanned")
        return merged.stdout.strip()
    print(f"::notice::{step}: {event or 'this'} run has no base; scanning HEAD^1..HEAD only"
          if os.environ.get("GITHUB_ACTIONS") == "true" else
          f"{step}: {event or 'this'} run has no base; scanning HEAD^1..HEAD only", flush=True)
    return "HEAD^1"


def prd_pin(root: Path) -> int:
    """0 when the checked-out `docs/PRD.md` has the SHA-256 that `docs/PRD.sha256` pins; otherwise 1, saying why."""
    problems = [f"{path} is missing or is not a regular file" for path in (PRD, PRD_PIN)
                if (root / path).is_symlink() or not (root / path).is_file()]
    if not problems:
        pinned = PIN_LINE.fullmatch((root / PRD_PIN).read_bytes())
        actual = hashlib.sha256((root / PRD).read_bytes()).hexdigest()
        if pinned is None:
            problems.append(f"{PRD_PIN} is not the single line `<sha256>  {PRD}` that `shasum -a 256 {PRD}` writes")
        elif pinned.group(1).decode() != actual:
            problems.append(f"{PRD} has SHA-256 {actual}, but {PRD_PIN} pins {pinned.group(1).decode()}: "
                            f"the bytes of {PRD} differ from the text the owner accepted")
    if problems:
        for problem in problems:
            print(problem, file=sys.stderr)
        print(f"{PRD} is the product definition the owner accepted; agents do not amend it. Restore its accepted "
              f"text, or, for a change the owner has accepted on its exact text, update {PRD_PIN} in the same pull "
              f"request (`shasum -a 256 {PRD} > {PRD_PIN}`).", file=sys.stderr)
        return 1
    print(f"Accepted product definition: {PRD} matches {PRD_PIN} ({actual}).", flush=True)
    return 0


def tracked_python(root: Path) -> list[str]:
    listed = subprocess.run(["git", "ls-files", "-z"], cwd=root, capture_output=True, check=True)
    return [path for path in listed.stdout.decode("utf-8").split("\0") if path.endswith(".py")]


def python_syntax(root: Path) -> int:
    """Compile every tracked Python file outside `execution/` without writing bytecode; 1 if any fails."""
    failures = 0
    for path in tracked_python(root):
        if declarative(path):
            continue  # declarative specifications hold no code (tools/validation/execution_boundary.py)
        try:
            compile((root / path).read_bytes(), path, "exec", dont_inherit=True)
        except (SyntaxError, ValueError) as error:
            print(f"{path}: {type(error).__name__}: {error}", file=sys.stderr)
            failures += 1
    print(f"Python syntax: {failures} file(s) failed.", flush=True)
    return 1 if failures else 0


def steps(root: Path, route: str, event: str, base: str, python: str = sys.executable):
    """(name, build) in the job's order for `route`. `build()` returns the step's commands, each a command list
    with its stdout file or None, or a callable returning an exit status. It is called when the step starts, after
    every earlier step has succeeded, so a step resolves its base only when it runs."""
    if route not in ROUTES:
        raise ValueError(f"Unknown route {route!r}")

    def documents():
        return [([python, "tools/software_workflow/documentation_ci.py", "documents",
                  "--base", diff_base(root, event, base, STEP_NAMES[2])], None)]

    def conflicts():
        resolved = diff_base(root, event, base, STEP_NAMES[3])
        return [([python, "tools/validation/validate_conflict_markers.py", "--base", resolved, "--head", "HEAD"], None),
                ([python, "tools/validation/validate_run_record_leaks.py", "--base", resolved, "--head", "HEAD"], None)]

    def private_terms():
        resolved = diff_base(root, event, base, STEP_NAMES[4])
        return [([python, "tools/validation/validate_private_terms.py", "--base", resolved, "--head", "HEAD"], None)]

    every = [
        (STEP_NAMES[0], lambda: [(lambda: prd_pin(root), None)]),
        (STEP_NAMES[1], lambda: [([python, "-m", "tools.deliverables", "--project", ".", "check"], DELIVERABLE_CHECK)]),
        (STEP_NAMES[2], documents),
        (STEP_NAMES[3], conflicts),
        (STEP_NAMES[4], private_terms),
        (STEP_NAMES[5], lambda: [(lambda: python_syntax(root), None)]),
    ]
    return every if route == "product" else [step for step in every if step[0] in DOCUMENT_ROUTE_STEPS]


def run(root: Path, route: str, event: str, base: str, python: str = sys.executable, runner=subprocess.run) -> int:
    """Run every step of the route in order; the first failure ends the run with its exit status."""
    grouped = os.environ.get("GITHUB_ACTIONS") == "true"
    for name, build in steps(root, route, event, base, python):
        print(f"::group::{name}" if grouped else f"== {name}", flush=True)
        try:
            for command, output in build():
                if callable(command):
                    code = command()
                elif output is None:
                    code = runner(command, cwd=root).returncode
                else:
                    with open(root / output, "w", encoding="utf-8") as stream:
                        code = runner(command, cwd=root, stdout=stream).returncode
                if code != 0:
                    raise StepFailed(name, code)
        except StepFailed as failure:
            if grouped:
                print("::endgroup::", flush=True)
                print(f"::error::{failure.name}: {failure}", flush=True)
            else:
                print(f"Safety scans failed at: {failure.name}: {failure}", file=sys.stderr, flush=True)
            return failure.code
        if grouped:
            print("::endgroup::", flush=True)
    print(f"Safety scans passed ({route} route).", flush=True)
    return 0


def regressions(root: Path, python: str = sys.executable, runner=subprocess.run) -> int:
    """The repository regressions in one pytest run."""
    return runner([python, "-B", "-m", "pytest", "-q", "-p", "no:cacheprovider",
                   "-p", "product.checks.gate_trials", *REGRESSION_TARGETS], cwd=root).returncode


def main(argv: list[str] | None = None) -> int:
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument("--regressions", action="store_true", help="Run the repository regressions instead")
    parser.add_argument("--route", choices=ROUTES, default="product")
    parser.add_argument("--event", default="")
    parser.add_argument("--base", default="")
    parser.add_argument("--head", default="HEAD", help="Must be the checked-out commit")
    args = parser.parse_args(argv)
    if args.regressions:
        return regressions(ROOT)
    if not args.event:
        parser.error("--event is required for the safety scans")
    resolve = ["git", "rev-parse", "--verify", "--quiet"]
    heads = {subprocess.run([*resolve, f"{ref}^{{commit}}"], cwd=ROOT, capture_output=True, text=True).stdout.strip()
             for ref in (args.head, "HEAD")}
    if len(heads) != 1 or "" in heads:
        parser.error("--head must name the checked-out commit")
    from documentation_ci import check_paths

    if code := check_paths(ROOT, args.event, args.base, args.head):
        return code
    return run(ROOT, args.route, args.event, args.base)


if __name__ == "__main__":
    raise SystemExit(main())
