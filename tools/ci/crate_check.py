#!/usr/bin/env python3
"""Build and test the product workspaces from their locked inputs.

Run from the repository root with --run. Add --audit for the strict
empty-unit and location checks at the foundation head. Without --run,
print the build plan without installing dependencies or building.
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
from product.checks import workspace  # noqa: E402


def commands(product: Path, native: list[str], window: list[str]) -> list[list[str]]:
    cargo = ["cargo", "test", "--locked"]
    plan = [
        ["cargo", "build", "--locked", "--workspace", "--all-targets"],
        [*cargo, "--workspace"],
    ]
    # Targets with required features are skipped in default builds.
    for path in native:
        manifest = tomllib.loads((product / path / "Cargo.toml").read_text())
        sets = {tuple(sorted(target["required-features"]))
                for kind in ("bin", "example", "test", "bench")
                for target in manifest.get(kind, []) if target.get("required-features")}
        for features in sorted(sets):
            plan.append([*cargo, "-p", manifest["package"]["name"], "--all-targets",
                         "--features", ",".join(features)])
    return [*plan, ["node", "node_modules/typescript/bin/tsc", "--build", "--force", "--verbose", *window],
            [workspace.npm(), "test", "--workspaces"]]


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--run", action="store_true")
    parser.add_argument("--audit", action="store_true")
    args = parser.parse_args()
    product = ROOT / "product"
    install = [workspace.npm(), "ci", "--ignore-scripts", "--no-audit", "--no-fund"]
    if not args.run:
        native = workspace.native_graph(product)
        window = workspace.query(product, workspace.npm(), "query", ".workspace", "--package-lock-only")
        print(json.dumps([install, *commands(product, sorted(native), sorted(p["location"] for p in window))], indent=2))
        return 0

    subprocess.run(install, cwd=product, check=True)
    native = workspace.native_graph(product)
    window = workspace.window_graph(product)
    workspace.check(ROOT, native, window, audit=args.audit)
    # One fresh target for the whole job, even with CARGO_TARGET_DIR set
    # locally or an old build tree still present after a move.
    with tempfile.TemporaryDirectory(prefix="swbpipe-") as target:
        for command in commands(product, sorted(native), sorted(window)):
            if command[0] == "cargo":
                command.extend(["--target-dir", target])
            print("==", *command, flush=True)
            subprocess.run(command, cwd=product, check=True)
    return 0


if __name__ == "__main__":
    try:
        sys.exit(main())
    except (OSError, ValueError, subprocess.CalledProcessError) as error:
        sys.exit(str(error))
