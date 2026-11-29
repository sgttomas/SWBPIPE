#!/usr/bin/env python3
"""The crate check of `harness` on the product route (DEL-10-04 REQ-012).

Every Cargo manifest git tracks outside `execution/` is a root of its own, on every product-route run:
`cargo check --locked --all-targets` against its own lock file, then once more for each set of
`required-features` its targets declare. Nothing is selected from the diff, so no change can escape the check by
reaching a crate in a way a selector did not foresee. The desktop host is the exception: the `desktop-rust` job
checks it on macOS (`cargo check --locked --tests`), since its platform crates do not build on this job's Linux.

    python3 tools/ci/crate_check.py [--run]

Without `--run` it prints the plan. With it, it runs each `cargo check` in order, in one target directory
(`CARGO_TARGET_DIR` when set), and fails on the first that fails.
"""
from __future__ import annotations

import argparse
import json
import os
from pathlib import Path, PurePosixPath
import subprocess
import sys
import tomllib

ROOT = Path(__file__).resolve().parents[2]
DESKTOP = "apps/desktop/src-tauri/Cargo.toml"
DECLARATIVE_ROOT = "execution" + "/"


def manifests(root: Path) -> list[str]:
    """Every tracked Cargo manifest outside the declarative specifications."""
    listed = subprocess.check_output(["git", "-C", str(root), "ls-files", "-z"]).decode("utf-8")
    return sorted(path for path in listed.split("\0")
                  if PurePosixPath(path).name == "Cargo.toml" and not path.startswith(DECLARATIVE_ROOT))


def feature_sets(root: Path, manifest: str) -> list[tuple[str, ...]]:
    """The distinct `required-features` sets of a manifest's bin, example, test and bench targets."""
    data = tomllib.loads((root / manifest).read_text(encoding="utf-8"))
    sets = {tuple(sorted(target["required-features"])) for kind in ("bin", "example", "test", "bench")
            for target in data.get(kind, []) if isinstance(target, dict) and target.get("required-features")}
    return sorted(sets)


def commands(root: Path, manifest: str) -> list[list[str]]:
    """The checks of one root: every target with its default features, then with each required-feature set."""
    base = ["cargo", "check", "--locked", "--manifest-path", manifest, "--all-targets"]
    return [base] + [[*base, "--features", ",".join(features)] for features in feature_sets(root, manifest)]


def plan(root: Path) -> dict:
    roots = [manifest for manifest in manifests(root) if manifest != DESKTOP]
    return {"schema": "swbpipe-crate-check/v3", "manifests": roots,
            "commands": [command for manifest in roots for command in commands(root, manifest)]}


def main(argv: list[str] | None = None) -> int:
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument("--run", action="store_true")
    args = parser.parse_args(argv)
    selected = plan(ROOT)
    print(json.dumps(selected, indent=2), flush=True)
    if not args.run:
        return 0
    grouped = os.environ.get("GITHUB_ACTIONS") == "true"
    for command in selected["commands"]:
        label = " ".join(command[2:])
        print(f"::group::cargo {label}" if grouped else f"== cargo {label}", flush=True)
        code = subprocess.run(command, cwd=ROOT).returncode
        if grouped:
            print("::endgroup::", flush=True)
        if code:
            print(f"cargo {label} failed (exit {code})", file=sys.stderr, flush=True)
            return code
    print(f"Checked {len(selected['manifests'])} root(s) in {len(selected['commands'])} command(s).", flush=True)
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
