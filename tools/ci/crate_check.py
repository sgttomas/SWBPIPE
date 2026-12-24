#!/usr/bin/env python3
"""Build the locked workspace and run each affected unit's tests.

--run with no candidate runs the whole workspace. Add --audit to check
the strict seed locations and empty units. --hosted resolves the same
selection on the planner and each worker. The primary worker builds the
native workspace for both. With neither option, print
all commands without installing dependencies or building.
"""
from __future__ import annotations

import argparse
from dataclasses import dataclass
import json
import os
from pathlib import Path
import subprocess
import sys
import tempfile

ROOT = Path(__file__).resolve().parents[2]
sys.path.insert(0, str(ROOT))
from product.checks import change, changeset, feature_tests, hash_corpus, order, rust_inputs, selection, structure, verdict, workspace
from tools.software_workflow import workspace_outputs


def builds(window: list[str]) -> list[list[str]]:
    return [
        # Why: With the settings of an ordinary test pass, that pass takes these libraries as they are.
        ["cargo", "build", "--locked", "--workspace", "--all-targets", "--config", "profile.dev.debug=false",
         *workspace.CHECKED, *workspace.ORDINARY],
        ["node", "node_modules/typescript/bin/tsc", "--build", "--force", "--verbose", *window],
    ]


def tests(product: Path, native, window, selected: set[str], *, once=False):
    for path in sorted(selected):
        if path in native:
            commands = workspace.cargo_tests(product, path, all_features=True)
            for cargo in feature_tests.once(product, path, commands) if once else commands:
                yield path, "cargo", cargo
        if path in window:
            yield path, "node", [workspace.npm(), "test", "--workspace", path]


def suites_once(root, product, event, changed):
    """Whether two suites run once with named repeats, as in a hosted pull request (feature_tests.py)."""
    # Why: A merge group, a push to main and the full runs repeat both feature sets.
    if event != "pull_request":
        return False
    feature_tests.require_unshipped(product)
    return feature_tests.reviewed(root, changed)


def check_features(product, target, command, detached):
    """A macro can emit a module that does not exist in the default build."""
    if detached and ("--features" in command or "--all-features" in command):
        build = [*command, "--target-dir", str(target), "--no-run"]
        subprocess.run(build, cwd=product, env=verdict.isolate_cargo(dict(os.environ), build), check=True)
        rust_inputs.feature_inputs(product, target, detached)


@dataclass(frozen=True)
class Command:
    path: str
    kind: str
    argv: tuple[str, ...]
    empty_ok: bool

    def identity(self):
        # Why: npm lives in different tool directories on the planner and Mac runners.
        if self.kind == "node" and Path(self.argv[0]).name != "npm":
            raise ValueError("Expected the resolved npm executable")
        command = ("npm", *self.argv[1:]) if self.kind == "node" else self.argv
        return self.path, self.kind, command, self.empty_ok


# Why: The smallest measured large selection left twenty native commands on the primary Mac.
MIN_PRIMARY_COMMANDS = 20
CASE_SOLVING = "crates/case-solving"


def assignments(commands, selected):
    native = [test.path for test in commands if test.kind == "cargo"]
    if {test.path for test in commands} != selected or len({t.identity() for t in commands}) != len(commands):
        raise ValueError("Missing or duplicate workspace tests")
    groups = {"primary": [], "cases": []}
    split = CASE_SOLVING in native and len(native) - native.count(CASE_SOLVING) >= MIN_PRIMARY_COMMANDS
    for test in commands:
        second = test.kind == "node" or test.path == CASE_SOLVING
        groups["cases" if split and second else "primary"].append(test)
    if sorted(t.identity() for group in groups.values() for t in group) != sorted(t.identity() for t in commands):
        raise ValueError("Workspace assignment does not cover the selected commands exactly once")
    return groups


def execute(tests, product, stage, target, detached, corpus):
    completed = []
    for test in tests:
        cargo = test.kind == "cargo"
        if cargo:
            check_features(product, target, list(test.argv), detached)
        argv = (*test.argv, "--target-dir", str(target)) if cargo else test.argv
        result = verdict.run(list(argv), product if cargo else stage, test.kind, empty_ok=test.empty_ok, corpus=corpus)
        if (not isinstance(result, verdict.Execution) or result.kind != test.kind or result.argv != argv
                or result.empty_ok != test.empty_ok or type(result.passed) is not int
                or result.passed < 0 or not (result.passed or test.empty_ok)):
            raise ValueError(f"Missing terminal workspace result for {test.path}")
        completed.append(test.identity())
    return completed


def drop_programs(target):
    """Leave the libraries for the tests. The runner's disk cannot hold every program of two profiles."""
    for folder in ("deps", "examples"):
        for path in (target / "debug" / folder).iterdir():
            if path.is_file() and not path.suffix and os.access(path, os.X_OK):
                path.unlink()


def build_workspace(product, window, native, stage, target, detached, *, second=False):
    for command in builds(sorted(window)):
        cargo = command[0] == "cargo"
        if cargo and second:
            # Why: The primary Mac makes this build from the same commit in every run, and the verdict requires it.
            print("The primary Mac builds the native workspace and checks its compiler inputs", flush=True)
            continue
        print("==", *command, flush=True)
        if cargo:
            output = subprocess.check_output([*command, "--target-dir", str(target),
                                              "--message-format=json-render-diagnostics"],
                                             cwd=product, env=verdict.isolate_cargo(dict(os.environ), command))
            rust_inputs.compiled(product, target, native, output, detached=detached)
            drop_programs(target)
        else:
            subprocess.run(command, cwd=stage, check=True)


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    mode = parser.add_mutually_exclusive_group()
    mode.add_argument("--run", action="store_true")
    mode.add_argument("--hosted", choices=("plan", "primary", "cases"))
    parser.add_argument("--audit", action="store_true")
    change.arguments(parser)
    args = parser.parse_args()
    destination = os.environ.pop("GITHUB_OUTPUT", None) if args.hosted else None
    if args.hosted and not destination:
        raise ValueError("Hosted workspace requires GITHUB_OUTPUT")
    product = ROOT / "product"
    detached = order.detached(ROOT)
    native = workspace.native_graph(product, detached=detached)
    if not args.run and not args.hosted:
        packages = workspace.query(product, workspace.npm(), "query", ".workspace", "--package-lock-only")
        window = {p["location"] for p in packages}
        commands = [cmd for _, _, cmd in tests(product, native, window, native.keys() | window)]
        print(json.dumps([*builds(sorted(window)), *commands], indent=2))
        return 0

    rust_inputs.sources(product, native, detached=detached)
    with tempfile.TemporaryDirectory(prefix="swbpipe-") as scratch:
        stage = Path(scratch) / "product"
        target = Path(scratch) / "target"
        workspace.stage_window(product, stage)
        workspace.install_window(stage)
        window = workspace.window_graph(stage)
        selected = change.plan(ROOT, args, native, window)
        order.check(ROOT, workspace.combined(native, window), args)
        workspace.check(ROOT, native, window, audit=args.audit)
        parts, _ = structure.read(ROOT)
        planned = {part.path for part in parts.values() if part.planned}

        _, changed = selection.candidate(ROOT, args.event, args.base, args.head)
        once = suites_once(ROOT, product, args.event, changed)
        commands = [Command(path, kind, tuple(cmd), path in planned)
                    for path, kind, cmd in tests(product, native, window, selected.units, once=once)]
        if args.hosted:
            groups = assignments(commands, selected.units)
            base, head = changeset.revisions(ROOT, args.event, args.base, args.head)
            if args.event != os.environ.get("GITHUB_EVENT_NAME") or args.base != os.environ.get("BASE_SHA", ""):
                raise ValueError("Hosted workspace event or comparison differs from the job")
            rows = {role: [t.identity() for t in group] for role, group in groups.items()}
            expected = workspace_outputs.expected(os.environ, base, head, rows)
            print(f"Workspace plan: {len(groups['primary'])} primary, {len(groups['cases'])} cases", flush=True)
            if args.hosted == "plan":
                workspace_outputs.publish(destination, expected)
                return 0
            if args.hosted == "cases" and not groups["cases"]:
                raise ValueError("No second workspace job selected")
            commands = groups[args.hosted]

        build_workspace(product, window, native, stage, target, detached, second=args.hosted == "cases")
        corpus = hash_corpus.prepare(ROOT, args.head, {test.path for test in commands}, Path(scratch))
        completed = execute(commands, product, stage, target, detached, corpus)
        if args.hosted:
            if completed != rows[args.hosted]:
                raise ValueError("Completed workspace commands differ from the assignment")
            workspace_outputs.publish(destination, {args.hosted: expected[args.hosted]})
    return 0


if __name__ == "__main__":
    try:
        sys.exit(main())
    except (OSError, ValueError, subprocess.CalledProcessError) as error:
        sys.exit(str(error))
