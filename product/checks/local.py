"""Plan or run local feedback without changing the hosted verification contract."""
from __future__ import annotations

import argparse
import json
import os
from pathlib import Path
import subprocess
import sys

from tools.ci import crate_check
from tools.validation.validate_run_record_leaks import credential_container, sensitive_path
from . import (change, changeset, gate_trials, hash_corpus, local_cost, local_work, order,
               selection, verdict, workspace)
from .local_trial import trial

ROOT = Path(__file__).resolve().parents[2]


def options(argv):
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("mode", nargs="?", choices=("plan", "focus", "integration", "costs"), default="focus",
                        help="Preview, run direct tests (default), check a clean commit, or report hosted costs")
    parser.add_argument("--base", default="origin/main", help="PR target or local revision (default origin/main)")
    parser.add_argument("--against", action="append", default=[], metavar="REF", help="Compare another local ref")
    parser.add_argument("--consider", action="append", default=[], metavar="DEL-ID", help="Check proposed work for overlap")
    parser.add_argument("--worktrees", action="store_true", help="Include other local branch worktrees and their edits")
    parser.add_argument("--unit", help="Focus on a single affected build unit relative to product/")
    parser.add_argument("--log", type=Path, help="Save console output in a new file outside the checkout")
    inputs = parser.add_mutually_exclusive_group()
    inputs.add_argument("--history", type=Path, help="Read saved Actions attempt directories under this path")
    inputs.add_argument("--refresh", action="store_true", help="Refresh private timing summary from GitHub Actions")
    args = parser.parse_args(argv)
    if args.mode == "costs" and (args.log or args.against or args.consider or args.worktrees):
        parser.error("Logging and overlap options are available for plan, focus and integration")
    if args.unit and args.mode != "focus":
        parser.error("--unit is only available with focus")
    return args


def direct_tests(root, paths):
    targets = set()
    for path in paths:
        if not path.startswith(("product/checks/", "tools/ci/", "tools/deliverables/",
                                "tools/validation/", "tools/software_workflow/")) or not path.endswith(".py"):
            continue
        source = Path(path)
        name = source.name if source.name.startswith("test_") else "test_" + source.name
        target = source.with_name(name)
        if path == "product/checks/change.py":
            target = source.with_name("test_selection.py")
        if source.parent == Path("product/checks") and source.name.startswith("local_"):
            target = source.with_name("test_local.py")
        if path in ("tools/software_workflow/software_workflow_common.py",
                    "tools/software_workflow/select_affected_checks.py",
                    "tools/software_workflow/run_registered_checks.py"):
            target = source.with_name("test_software_workflow.py")
        if target.parent == Path("tools/ci"):
            target = Path("tools/software_workflow") / name
        if (root / target).is_file():
            targets.add(target.as_posix())
    return sorted(targets)


def focus(root, scratch, stage, paths, native, window, plan, unit, head, planned):
    touched = local_work.units(workspace.combined(native, window), paths)
    if unit and unit not in plan.units:
        raise ValueError("Choose a unit from the reported affected set.")
    selected = {unit} if unit else touched
    print("Focused units:", *sorted(selected) or ["none"])
    tests = [] if unit else direct_tests(root, paths)
    if not unit:
        # Why: Integration folds register tests into a full regression run. Focus must still run them directly.
        tests += [t for t in selection.register_tests(paths, plan.checks) if t.split("::")[0] not in tests]
    if tests:
        verdict.run([sys.executable, "-B", "-m", "pytest", "-p", "no:cacheprovider", "-q", *tests], root, "pytest")
    if planned & selected:
        print("Planned units may have no tests. A zero count gives no test evidence:", *sorted(planned & selected))
    projects = sorted(selected & window.keys())
    if projects:
        workspace.build_step(stage, ["node", "node_modules/typescript/bin/tsc", "--build", *projects])
    corpus = hash_corpus.prepare(root, head, selected, scratch)
    for path, kind, command in crate_check.tests(root / "product", native, window, selected):
        cwd = root / "product" if kind == "cargo" else stage
        verdict.run(command, cwd, kind, empty_ok=path in planned, corpus=corpus)
    if not tests and not selected:
        print("No direct unit or Python test identified. No tests ran.")
    if not selected and plan.units:
        print("Use focus --unit UNIT with an affected unit above, or run integration on a clean commit.")
    print("Focused feedback only. Use integration on a clean commit. Hosted checks and review remain due.")


def route_for(root, scratch, target, head):
    output = scratch / "preview.json"
    subprocess.run([sys.executable, "-B", "tools/software_workflow/documentation_ci.py", "plan",
                    "--event", "pull_request", "--base", target, "--head", head, "--output", str(output)],
                   cwd=root, stdout=subprocess.DEVNULL, check=True)
    return json.loads(output.read_bytes())["mode"]


def integration(root, scratch, target, head):
    repo = scratch / "checkout"

    def run(*command):
        subprocess.run(command, cwd=repo, check=True)

    subprocess.run(["git", "clone", "--quiet", "--shared", "--no-checkout", str(root), str(repo)], check=True)
    run("git", "checkout", "--quiet", "--detach", head)
    event = ("--event", "pull_request", "--base", target, "--head", head)
    py = (sys.executable, "-B")
    plan = scratch / "route.json"
    router = (*py, "tools/software_workflow/documentation_ci.py")
    run(*router, "plan", *event, "--output", str(plan))
    route = json.loads(plan.read_bytes())["mode"]
    if route == "documentation":
        run(*router, "verify", "--plan", str(plan))
    elif route != "product":
        raise ValueError("Unknown check route")
    run(*py, "-m", "product.checks.warrants")
    for name in ("safeguards", "policy", "hygiene"):
        run(*py, "-m", "product.checks." + name, *event)
    run(*py, "-m", "product.checks.inherited", "--head", head)
    run(*py, "tools/ci/repository_checks.py", "--route", route, *event)
    run(*py, "-S", "-m", "product.checks.native_build", "--head", head)
    if route == "product":
        run(*py, "tools/ci/crate_check.py", "--run", *event)
    run(*py, "-m", "product.checks.change", "--external", *event)
    if changeset.commit(root, "HEAD") != head or local_work.edits(root):
        raise ValueError("The source changed during integration. Recheck the new revision.")


def examine(root, args, scratch, rows):
    target = changeset.commit(root, args.base)
    head, (base, committed) = gate_trials.comparison(root, "pull_request", target, "HEAD")
    dirty = local_work.edits(root)
    paths = committed | dirty
    if args.mode == "integration" and dirty:
        raise ValueError("Integration needs a clean checkout. Use focus for working edits.")
    if not paths:
        if args.mode == "integration" or args.unit:
            raise ValueError("No changes against the target. Use --base to name an earlier revision.")
        print("No changes against the target. No tests or overlap checks ran. Use --base to compare an earlier revision.")
        return
    if any(sensitive_path(path) or credential_container(path) for path in paths):
        raise ValueError("A changed path may contain sensitive data. Check the names locally.")
    print(f"Local {args.mode}: {base}..{head} against {target}")
    print(f"{len(paths)} changed paths, {len(dirty)} working edits (including staged and untracked files).")
    if dirty:
        print("Working-tree preview. Commit and rerun for the exact hosted selection.")
        route = None
    else:
        route = route_for(root, scratch, target, head)
        print("Hosted route:", route)
    if route != "documentation":
        print("The product route builds the whole workspace. Test selection follows.")
    try:
        changeset.git(root, "diff", "--check", base, "--")
    except subprocess.CalledProcessError as error:
        raise ValueError(f"Check whitespace and conflict markers locally with git diff --check {base} --") from error
    stage = scratch / "window"
    workspace.stage_window(root / "product", stage)
    workspace.install_window(stage)
    native = workspace.native_graph(root / "product")
    window = workspace.window_graph(stage)
    graph = workspace.combined(native, window)
    parts, outside, live = change.layout(root)
    order.graph_check(parts, outside, graph, list(live.values()))
    print("Integration selection follows. Only integration runs that full selection.")
    issues = [] if dirty else None
    checks, tracked = selection.inventory(root, base, paths, preview_issues=issues)
    plan = change.plan_from_inventory(root, native, window, paths, checks, tracked)
    print("Direct units:", *sorted(local_work.units(graph, paths)) or ["none"])
    print("Gate trials:", gate_trials.selected(paths) or bool(plan.fallback))
    numerical = any(c.id == selection.NUMERICAL for c in plan.checks)
    print("Numerical comparison:", numerical)
    if route != "documentation":
        local_cost.describe(rows, numerical)
    else:
        print("Document route skips workspace compilation and is outside the product timing cohorts.")
    local_work.advice(root, graph, paths, target, checks, tracked, outside, plan.fallback,
                      args.against, args.consider, args.worktrees)
    if issues:
        raise ValueError("Working change cannot pass integration. " + "\n".join(issues))
    if args.mode == "focus":
        planned = {part.path for part in parts.values() if part.planned}
        focus(root, scratch, stage, paths, native, window, plan, args.unit, head, planned)
    elif args.mode == "integration":
        integration(root, scratch, target, head)
        if changeset.commit(root, args.base) != target:
            raise ValueError("Target moved. Check the new pair.")
        print(f"Local integration completed at {head}. Hosted harness and review remain required.")
    else:
        print("Plan only. No tests ran.")


def main(argv=None):
    args = options(argv)
    cache = Path(os.environ.get("SWBPIPE_CHECK_CACHE", Path.home() / ".cache" / "swbpipe-checks")).resolve()
    if cache.is_relative_to(ROOT):
        raise ValueError("Keep local check data outside the checkout.")
    cache.mkdir(parents=True, mode=0o700, exist_ok=True)
    if args.history:
        rows = local_cost.saved(args.history)
    else:
        rows = local_cost.history(cache, args.refresh)
    if args.mode == "costs":
        for numerical in (False, True):
            local_cost.describe(rows, numerical)
        return 0
    return trial(ROOT, cache, args.log, rows, sys.argv[1:] if argv is None else argv)


if __name__ == "__main__":
    try:
        sys.exit(main())
    except (OSError, ValueError, KeyError, subprocess.CalledProcessError) as exc:
        sys.exit(str(exc))
