#!/usr/bin/env python3
"""The crates `harness` compile-checks on the product route besides the desktop host (DEL-10-04 REQ-012).

The `desktop-rust` job checks `apps/desktop/src-tauri` with its tests, and the `desktop-build` job compiles the
WebAssembly engine crates into the desktop. The `crate-check` job runs this script. It treats the headless runner,
and every other manifest the change touches, as a root of its own: each is checked with its own lock file, every
target (`--all-targets`), and once more for each set of `required-features` its targets declare, so that a target
or a standalone lock that no other root compiles is checked too. That includes a crate the desktop host or the
headless runner also compiles as a library (their builds use their own locks and compile only its library).

A manifest is touched when a changed path lies in its directory or in the directory of a crate it compiles, is a
file its compile reads (a literal `include*!` or `#[path]`, `hosted_ci.compiled_crate_inputs`), or is Cargo
configuration in a directory above it (`.cargo/`, `rust-toolchain`, `Cargo.toml`, `Cargo.lock`), and also when its
inputs cannot be established. A pull request's or queue group's changes are its complete diff from the merge base;
a push's are the diff from the commit before it. Every manifest is a root when there is no such diff (a dispatch, or
a base that names no commit), when the diff cannot be read, and when the change touches this job's definition.

    python3 tools/ci/crate_check.py --event pull_request --base origin/main --head HEAD [--run]

Without `--run` it prints the plan. With it, it runs each planned `cargo check` in order, in one target directory
(`CARGO_TARGET_DIR` when set), and fails on the first that fails.
"""
from __future__ import annotations

import argparse
import functools
import json
import os
from pathlib import Path, PurePosixPath
import posixpath
import subprocess
import sys
import tomllib

ROOT = Path(__file__).resolve().parents[2]
sys.path.insert(0, str(ROOT / "tools/software_workflow"))
import hosted_ci  # noqa: E402

# One run of this script reads one checkout: load the Rust scanner once and scan each crate's compile graph and
# source once, however many planned crates share it.
_load_scanner = hosted_ci.numerical_module


@functools.lru_cache(maxsize=None)
def _scanner(root: Path):
    module = _load_scanner(root)
    module.compile_graph = functools.lru_cache(maxsize=None)(module.compile_graph)
    module.rust_source = functools.lru_cache(maxsize=None)(module.rust_source)
    return module


hosted_ci.numerical_module = _scanner

DESKTOP = "apps/desktop/src-tauri/Cargo.toml"
HEADLESS = "core/runner/headless/Cargo.toml"
# A change to one of these is a change to this job: it checks every crate.
JOB_DEFINITION = ("tools/ci/crate_check.py", ".github/workflows/governance-harness.yml")
CARGO_CONTROLS = ("Cargo.toml", "Cargo.lock", "rust-toolchain", "rust-toolchain.toml")


def manifests(root: Path) -> list[str]:
    """Every tracked Cargo manifest outside `execution/`."""
    listed = subprocess.check_output(["git", "-C", str(root), "ls-files", "-z", "--", "*Cargo.toml"]).decode("utf-8")
    return sorted(path for path in listed.split("\0")
                  if path and PurePosixPath(path).name == "Cargo.toml" and not path.startswith("execution/"))


def within(path: str, directory: str) -> bool:
    return directory in ("", ".") or path == directory or path.startswith(directory + "/")


def cargo_control(path: str, crate: str) -> bool:
    """Cargo configuration that a build of `crate` reads from its directory or a directory above it."""
    parent = posixpath.dirname(path)
    pure = PurePosixPath(path)
    if ".cargo" in pure.parts:
        anchor = "/".join(pure.parts[:pure.parts.index(".cargo")])
        return within(crate, anchor)
    return pure.name in CARGO_CONTROLS and within(crate, parent) and parent != crate


def touched(root: Path, manifest: str, paths: list[str]) -> tuple[bool, str]:
    crate = posixpath.dirname(manifest)
    try:
        directories, reads = hosted_ci.compiled_crate_inputs(root, (manifest,), True, "checked crate")
    except (ValueError, OSError, KeyError, TypeError, UnicodeError) as error:
        return True, f"inputs cannot be established ({type(error).__name__}: {error})"
    for path in paths:
        if any(within(path, directory) for directory in directories) or path in reads:
            return True, f"{path} is compiled by it"
        if cargo_control(path, crate):
            return True, f"{path} is Cargo configuration above it"
    return False, ""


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


def plan(root: Path, event: str, base: str, head: str) -> dict:
    resolved = hosted_ci.git(root, "rev-parse", "--verify", head + "^{commit}").strip()
    result = {"schema": "swbpipe-crate-check/v2", "head": resolved, "base": None, "paths": None}
    every = None
    paths: list[str] = []
    if event not in (*hosted_ci.CANDIDATE_EVENTS, "push") or not base:
        every = "no diff to select from"
    else:
        try:
            start = (base if event == "push" else
                     hosted_ci.git(root, "merge-base", base, resolved).strip())
            hosted_ci.git(root, "rev-parse", "--verify", start + "^{commit}")
            paths, _ = hosted_ci.changed_paths(root, start, resolved)
            result.update(base=start, paths=paths)
        except (subprocess.CalledProcessError, UnicodeError, ValueError):
            every = "the diff cannot be read"
        else:
            if any(path in JOB_DEFINITION for path in paths):
                every = "the change touches this job's definition"
    result.update(select_roots(root, paths, every))
    return result


def select_roots(root: Path, paths: list[str], every: str | None = None) -> dict:
    """The roots for changed `paths` (or every manifest, for the reason `every`), with their commands."""
    selected = {"manifests": [HEADLESS], "reasons": {HEADLESS: "the headless runner is a root on every product-route change"}}
    for manifest in manifests(root):
        if manifest in (HEADLESS, DESKTOP):
            continue  # the headless runner is always a root; the desktop host has its own job
        chosen, reason = (True, every) if every else touched(root, manifest, paths)
        if chosen:
            selected["manifests"].append(manifest)
            selected["reasons"][manifest] = reason
    selected["commands"] = [command for manifest in selected["manifests"] for command in commands(root, manifest)]
    return selected


def main(argv: list[str] | None = None) -> int:
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument("--event", required=True)
    parser.add_argument("--base", default="")
    parser.add_argument("--head", default="HEAD")
    parser.add_argument("--run", action="store_true")
    args = parser.parse_args(argv)
    selected = plan(ROOT, args.event, args.base, args.head)
    if hosted_ci.git(ROOT, "rev-parse", "HEAD").strip() != selected["head"]:
        raise ValueError("The plan must use the checked-out candidate")
    print(json.dumps(selected, indent=2), flush=True)
    if not args.run:
        return 0
    for command in selected["commands"]:
        label = " ".join(command[2:])
        print(f"::group::cargo {label}" if os.environ.get("GITHUB_ACTIONS") == "true" else f"== cargo {label}", flush=True)
        code = subprocess.run(command, cwd=ROOT).returncode
        if os.environ.get("GITHUB_ACTIONS") == "true":
            print("::endgroup::", flush=True)
        if code:
            print(f"cargo {label} failed (exit {code})", file=sys.stderr, flush=True)
            return code
    print(f"Checked {len(selected['manifests'])} root(s) in {len(selected['commands'])} command(s).", flush=True)
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
