"""Plan or run local feedback without changing the hosted verification contract."""
from __future__ import annotations

import argparse
import json
import os
from pathlib import Path
import re
import subprocess
import sys

from tools.ci import crate_check
from tools.validation.validate_run_record_leaks import credential_container, sensitive_path
from . import (change, changeset, feature_tests, gate_trials, hash_corpus, local_cost, local_work, order,
               selection, verdict, workspace)
from .local_trial import trial

ROOT = Path(__file__).resolve().parents[2]


def options(argv):
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("mode", nargs="?", choices=("plan", "focus", "safety", "integration", "costs"), default="focus",
                        help="Preview, run direct tests (default), run the hosted safety job, check a clean commit, "
                             "or report hosted costs")
    parser.add_argument("--base", default="origin/main", help="PR target or local revision (default origin/main)")
    parser.add_argument("--against", action="append", default=[], metavar="REF", help="Compare another local ref")
    parser.add_argument("--consider", action="append", default=[], metavar="DEL-ID", help="Check proposed work for overlap")
    parser.add_argument("--worktrees", action="store_true", help="Include other local branch worktrees and their edits")
    parser.add_argument("--unit", action="append", default=[], metavar="PATH",
                        help="Test this affected build unit relative to product/, as GitHub does (repeatable)")
    parser.add_argument("--target", type=Path, metavar="DIR",
                        help="Keep Cargo's build in this folder outside the checkout, for this checkout alone")
    parser.add_argument("--log", type=Path, help="Save console output in a new file outside the checkout")
    inputs = parser.add_mutually_exclusive_group()
    inputs.add_argument("--history", type=Path, help="Read saved Actions attempt directories under this path")
    inputs.add_argument("--refresh", action="store_true", help="Refresh private timing summary from GitHub Actions")
    args = parser.parse_args(argv)
    if args.mode in ("costs", "safety") and (args.against or args.consider or args.worktrees):
        parser.error("Overlap options are available for plan, focus and integration")
    if args.mode == "costs" and args.log:
        parser.error("Logging is available for plan, focus, safety and integration")
    if (args.unit or args.target) and args.mode != "focus":
        parser.error("--unit and --target are only available with focus")
    return args


def own_target(root, folder):
    """A Cargo target folder that only this checkout has built in, beside the note that says so."""
    if folder is None:
        return None
    folder = folder.resolve()
    if folder.is_relative_to(root):
        raise ValueError("Keep the build folder outside the checkout.")
    owner, target = folder / "checkout", folder / "build"
    if not folder.exists():
        folder.mkdir(parents=True)
        owner.write_text(f"{root}\n")
    # Why: Cargo can run a program that another checkout left. Only a folder made here may be cleaned.
    if owner.is_symlink() or target.is_symlink() or not owner.is_file() or owner.read_bytes() != f"{root}\n".encode():
        raise ValueError(f"{folder} was not made for this checkout. Name a new folder.")
    if target.exists():
        # Why: Cargo trusts file times, which a restored source can carry from before the last build.
        verdict.forget_product(root / "product", target)
    return target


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


def focus(root, scratch, stage, paths, native, window, plan, units, head, planned):
    touched = local_work.units(workspace.combined(native, window), paths)
    if unknown := set(units) - plan.units:
        raise ValueError(f"Choose a unit from the reported affected set, not {' '.join(sorted(unknown))}.")
    selected = set(units) or touched
    print("Focused units:", *sorted(selected) or ["none"])
    failures = []

    def attempt(work, *args, **options):
        # Why: The hosted job stops at its first failure. One local run should show them all.
        try:
            work(*args, **options)
            return True
        except (ValueError, subprocess.CalledProcessError) as error:
            print(error, flush=True)
            failures.append(str(error).splitlines()[0])
            return False

    tests = [] if units else direct_tests(root, paths)
    if not units:
        # Why: Integration folds register tests into a full regression run. Focus must still run them directly.
        tests += [t for t in selection.register_tests(paths, plan.checks) if t.split("::")[0] not in tests]
    if tests:
        attempt(verdict.run, [sys.executable, "-B", "-m", "pytest", "-p", "no:cacheprovider", "-q", *tests], root, "pytest")
    if planned & selected:
        print("Planned units may have no tests. A zero count gives no test evidence:", *sorted(planned & selected))
    projects = sorted(selected & window.keys())
    if projects:
        attempt(workspace.build_step, stage, ["node", "node_modules/typescript/bin/tsc", "--build", *projects])
    corpus = hash_corpus.prepare(root, head, selected, scratch)
    product = root / "product"
    target = Path(os.environ.get("CARGO_TARGET_DIR", scratch / "target"))
    detached = order.detached(root) if selected & native.keys() else frozenset()
    once = bool(selected & feature_tests.SUITES.keys()) and crate_check.suites_once(root, product, "pull_request", paths)
    for path, kind, command in crate_check.tests(product, native, window, selected, once=once):
        cargo = kind == "cargo"
        if cargo:
            if not attempt(crate_check.check_features, product, target, command, detached):
                continue
            command = [*command, "--no-fail-fast", "--target-dir", str(target)]
        attempt(verdict.run, command, product if cargo else stage, kind, empty_ok=path in planned, corpus=corpus)
    if failures:
        raise ValueError(f"{len(failures)} failed:\n" + "\n".join(failures))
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


SAFETY = ".github/actions/check-safety/action.yml"


def safety_steps(root):
    """The hosted safety job's own commands, read from its definition."""
    import yaml

    steps = []
    for step in yaml.safe_load((root / SAFETY).read_text(encoding="utf-8"))["runs"]["steps"]:
        if step.get("uses", "").startswith(("actions/setup-python@", "dtolnay/rust-toolchain@")):
            continue
        if step.keys() != {"name", "shell", "run"} or step["shell"] != "bash":
            raise ValueError(f"The local safety run cannot follow a step of {SAFETY}: {step}")
        # Why: The parsers are a local prerequisite. A check must not change the person's Python.
        if not re.fullmatch(r"python3 -m pip install [^;&|$`<>\r\n]+", step["run"].strip()):
            steps.append((step["name"], step["run"]))
    if not steps:
        raise ValueError(f"No checks in {SAFETY}")
    return steps


def safety(root, target, head, route):
    """Run every step even after a failure. The hosted job stops at its first."""
    env = dict(os.environ, EVENT="pull_request", BASE_SHA=target, HEAD_SHA=head, ROUTE=route,
               PATH=os.pathsep.join([str(Path(sys.executable).parent), os.environ["PATH"]]))
    failed = []
    for name, command in safety_steps(root):
        print("==", name, flush=True)
        if subprocess.run(["bash", "--noprofile", "--norc", "-eo", "pipefail", "-c", command], cwd=root, env=env).returncode:
            failed.append(name)
    if failed:
        raise ValueError("Failed safety steps: " + ", ".join(failed))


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
    proposal = json.loads(plan.read_bytes())
    route = proposal["mode"]
    if route == "documentation":
        run(*router, "verify", "--plan", str(plan))
    elif route != "product":
        raise ValueError("Unknown check route")
    safety(repo, target, head, route)
    if route == "documentation" and selection.documents_only(repo, proposal["base"], head, set(proposal["paths"])):
        print("Document checks and safety completed. No product inputs selected.")
    else:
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
    if args.mode in ("safety", "integration") and dirty:
        raise ValueError(f"{args.mode.capitalize()} needs a clean checkout. Use focus for working edits.")
    if not paths:
        if args.mode in ("safety", "integration") or args.unit:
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
    if args.mode == "safety":
        safety(root, target, head, route)
        if changeset.commit(root, "HEAD") != head or local_work.edits(root):
            raise ValueError("The source changed during the safety run. Recheck the new revision.")
        print(f"Every step of the hosted safety job passed at {head}.")
        return
    if route != "documentation":
        print("The product route builds the whole workspace. Test selection follows.")
    try:
        changeset.git(root, "diff", "--check", base, "--")
    except subprocess.CalledProcessError as error:
        raise ValueError(f"Check whitespace and conflict markers locally with git diff --check {base} --") from error
    if (route == "documentation" and not (args.against or args.consider or args.worktrees or args.unit)
            and selection.documents_only(root, base, head, paths)):
        if args.mode == "integration":
            integration(root, scratch, target, head)
            if changeset.commit(root, args.base) != target:
                raise ValueError("Target moved. Check the new pair.")
        else:
            print("No product work selected. No tests ran. Safety and independent review remain required.")
        return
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
    plan = change.plan_from_inventory(root, native, window, paths, checks, tracked, base=base)
    if route == "product":
        once = crate_check.suites_once(root, root / "product", "pull_request", paths)
        suites = crate_check.suite_units(root, "pull_request", paths, native, window, plan, once=once)
        print("Pull request package suites:", *sorted(suites))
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
    return trial(ROOT, cache, args.log, rows, sys.argv[1:] if argv is None else argv, target=own_target(ROOT, args.target))


if __name__ == "__main__":
    try:
        sys.exit(main())
    except (OSError, ValueError, KeyError, subprocess.CalledProcessError) as exc:
        sys.exit(str(exc))
