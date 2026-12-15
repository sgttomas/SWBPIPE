#!/usr/bin/env python3
"""Build the locked workspace and run each affected unit's tests.

--run with no candidate runs the whole workspace. Add --audit to check
the strict seed locations and empty units. Without --run, print the full
build and test commands without installing dependencies or building.
"""
from __future__ import annotations

import argparse
import json
import os
from pathlib import Path
import shutil
import subprocess
import sys
import tempfile

ROOT = Path(__file__).resolve().parents[2]
sys.path.insert(0, str(ROOT))
from product.checks import change, hash_corpus, order, rust_inputs, structure, verdict, workspace  # noqa: E402 - Direct script execution needs the repository root on sys.path first.


def builds(window: list[str]) -> list[list[str]]:
    return [
        ["cargo", "build", "--locked", "--workspace", "--all-targets", "--config", "profile.dev.debug=false"],
        ["node", "node_modules/typescript/bin/tsc", "--build", "--force", "--verbose", *window],
    ]


def tests(product: Path, native, window, selected: set[str]):
    for path in sorted(selected):
        if path in native:
            for cargo in workspace.cargo_tests(product, path, all_features=False):
                yield path, "cargo", cargo
        if path in window:
            yield path, "node", [workspace.npm(), "test", "--workspace", path]


def check_features(product, target, command, detached):
    """A macro can emit a module that does not exist in the default build."""
    if detached and ("--features" in command or "--all-features" in command):
        build = [*command, "--target-dir", str(target), "--no-run"]
        subprocess.run(build, cwd=product, env=verdict.isolate_cargo(dict(os.environ), build), check=True)
        rust_inputs.feature_inputs(product, target, detached)


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--run", action="store_true")
    parser.add_argument("--audit", action="store_true")
    change.arguments(parser)
    args = parser.parse_args()
    product = ROOT / "product"
    detached = order.detached(ROOT)
    native = workspace.native_graph(product, detached=detached)
    if not args.run:
        packages = workspace.query(product, workspace.npm(), "query", ".workspace", "--package-lock-only")
        window = {p["location"] for p in packages}
        commands = [cmd for _, _, cmd in tests(product, native, window, native.keys() | window)]
        print(json.dumps([*builds(sorted(window)), *commands], indent=2))
        return 0

    rust_inputs.sources(product, native, detached=detached)
    with tempfile.TemporaryDirectory(prefix="swbpipe-") as scratch:
        stage = Path(scratch) / "product"
        target = ["--target-dir", str(Path(scratch) / "target")]
        workspace.stage_window(product, stage)
        workspace.install_window(stage)
        window = workspace.window_graph(stage)
        selected = change.plan(ROOT, args, native, window)
        order.check(ROOT, workspace.combined(native, window), args)
        workspace.check(ROOT, native, window, audit=args.audit)
        parts, _ = structure.read(ROOT)
        planned = {part.path for part in parts.values() if part.planned}

        for command in builds(sorted(window)):
            cargo = command[0] == "cargo"
            print("==", *command, flush=True)
            if cargo:
                # Why: The whole-workspace build is a separate profile; dropping it keeps one target on the runner's disk.
                built = Path(scratch) / "build"
                output = subprocess.check_output([*command, "--target-dir", str(built),
                                                  "--message-format=json-render-diagnostics"],
                                                 cwd=product, env=verdict.isolate_cargo(dict(os.environ), command))
                rust_inputs.compiled(product, built, native, output, detached=detached)
                shutil.rmtree(built)
            else:
                subprocess.run(command, cwd=stage, check=True)
        corpus = hash_corpus.prepare(ROOT, args.head, selected.units, Path(scratch))
        for path, kind, command in tests(product, native, window, selected.units):
            cargo = kind == "cargo"
            if cargo:
                check_features(product, Path(scratch) / "target", command, detached)
            verdict.run(command + (target if cargo else []), product if cargo else stage, kind,
                        empty_ok=path in planned, corpus=corpus)
    return 0


if __name__ == "__main__":
    try:
        sys.exit(main())
    except (OSError, ValueError, subprocess.CalledProcessError) as error:
        sys.exit(str(error))
