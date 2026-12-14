#!/usr/bin/env python3
"""Build the locked workspace and run each affected unit's tests.

--run with no candidate runs the whole workspace. Add --audit to check
the strict seed locations and empty units. Without --run, print the full
build and test commands without installing dependencies or building.
"""
from __future__ import annotations

import argparse
import json
from pathlib import Path
import subprocess
import sys
import tempfile
import tomllib

ROOT = Path(__file__).resolve().parents[2]
sys.path.insert(0, str(ROOT))
from product.checks import change, hash_corpus, order, rust_inputs, structure, verdict, workspace  # noqa: E402 - Direct script execution needs the repository root on sys.path first.


def builds(window: list[str]) -> list[list[str]]:
    return [
        ["cargo", "build", "--locked", "--workspace", "--all-targets"],
        ["node", "node_modules/typescript/bin/tsc", "--build", "--force", "--verbose", *window],
    ]


def tests(product: Path, native, window, selected: set[str]):
    for path in sorted(selected):
        if path in native:
            manifest = tomllib.loads((product / path / "Cargo.toml").read_text(encoding="utf-8"))
            cargo = ["cargo", "test", "--locked", "-p", manifest["package"]["name"]]
            yield path, "cargo", cargo
            # Cargo skips targets with required features in a default build.
            sets = {tuple(sorted(target["required-features"]))
                    for kind in ("bin", "example", "test", "bench")
                    for target in manifest.get(kind, []) if target.get("required-features")}
            for features in sorted(sets):
                yield path, "cargo", [*cargo, "--all-targets", "--features", ",".join(features)]
        if path in window:
            yield path, "node", [workspace.npm(), "test", "--workspace", path]


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--run", action="store_true")
    parser.add_argument("--audit", action="store_true")
    change.arguments(parser)
    args = parser.parse_args()
    product = ROOT / "product"
    native = workspace.native_graph(product)
    if not args.run:
        packages = workspace.query(product, workspace.npm(), "query", ".workspace", "--package-lock-only")
        window = {p["location"] for p in packages}
        commands = [cmd for _, _, cmd in tests(product, native, window, native.keys() | window)]
        print(json.dumps([*builds(sorted(window)), *commands], indent=2))
        return 0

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
                output = subprocess.check_output([*command, *target, "--message-format=json-render-diagnostics"], cwd=product)
                rust_inputs.compiled(product, Path(scratch) / "target", native, output)
            else:
                subprocess.run(command, cwd=stage, check=True)
        corpus = hash_corpus.prepare(ROOT, args.head, selected.units, Path(scratch))
        for path, kind, command in tests(product, native, window, selected.units):
            cargo = kind == "cargo"
            verdict.run(command + (target if cargo else []), product if cargo else stage, kind,
                        empty_ok=path in planned, corpus=corpus)
    return 0


if __name__ == "__main__":
    try:
        sys.exit(main())
    except (OSError, ValueError, subprocess.CalledProcessError) as error:
        sys.exit(str(error))
