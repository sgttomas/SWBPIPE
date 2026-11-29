#!/usr/bin/env python3
"""The crates `harness` compile-checks on the product route besides the desktop host (DEL-10-04 REQ-012).

The `desktop-rust` job checks `apps/desktop/src-tauri` with its tests, and the `desktop-build` job compiles the
WebAssembly engine crates. The `crate-check` job runs this script. It checks the headless runner on every
product-route change, and each other crate the change touches that none of those compiles. A crate is touched when
a changed path lies in its directory or in the directory of a crate it compiles, is a file its compile reads (a
literal `include*!` or `#[path]`, `hosted_ci.compiled_crate_inputs`), or is Cargo configuration in a directory
above it (`.cargo/`, `rust-toolchain`, `Cargo.toml`, `Cargo.lock`). Every such crate is checked when there is no
complete pull-request diff (a push, a dispatch, an unreadable diff), when the change touches this job's own
definition, and for any crate whose inputs cannot be established.

    python3 tools/ci/crate_check.py --event pull_request --base origin/main --head HEAD [--run]

Without `--run` it prints the plan. With it, it runs `cargo check --locked` on each planned manifest in order, in
one target directory (`CARGO_TARGET_DIR` when set), and fails on the first that fails.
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


def reached_elsewhere(root: Path) -> frozenset[str]:
    """Crate directories the desktop host (with its tests), the engines or the headless runner compile."""
    desktop, _ = hosted_ci.compiled_crate_inputs(root, (DESKTOP,), True, "desktop host")
    engines, _ = hosted_ci.compiled_crate_inputs(root, hosted_ci.WASM_ENGINE_CRATES, False, "engine")
    headless, _ = hosted_ci.compiled_crate_inputs(root, (HEADLESS,), False, "headless runner")
    return frozenset(desktop | engines | headless)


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


def plan(root: Path, event: str, base: str, head: str) -> dict:
    resolved = hosted_ci.git(root, "rev-parse", "--verify", head + "^{commit}").strip()
    result = {"schema": "swbpipe-crate-check/v1", "head": resolved, "base": None, "paths": None,
              "manifests": [HEADLESS], "reasons": {HEADLESS: "the headless runner is checked on every product-route change"}}
    every = None
    paths: list[str] = []
    if event not in hosted_ci.CANDIDATE_EVENTS or not base:
        every = "no pull-request diff"
    else:
        try:
            merge_base = hosted_ci.git(root, "merge-base", base, resolved).strip()
            paths, _ = hosted_ci.changed_paths(root, merge_base, resolved)
            result.update(base=merge_base, paths=paths)
        except (subprocess.CalledProcessError, UnicodeError, ValueError):
            every = "the complete diff cannot be read"
        else:
            if any(path in JOB_DEFINITION for path in paths):
                every = "the change touches this job's definition"
    try:
        elsewhere = reached_elsewhere(root)
    except (ValueError, OSError, KeyError, TypeError, UnicodeError) as error:
        elsewhere, every = frozenset(), every or f"the desktop and headless reach cannot be established ({error})"
    for manifest in manifests(root):
        if manifest == HEADLESS or posixpath.dirname(manifest) in elsewhere:
            continue
        if every:
            selected, reason = True, every
        else:
            selected, reason = touched(root, manifest, paths)
        if selected:
            result["manifests"].append(manifest)
            result["reasons"][manifest] = reason
    return result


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
    for manifest in selected["manifests"]:
        print(f"::group::cargo check {manifest}" if os.environ.get("GITHUB_ACTIONS") == "true"
              else f"== cargo check {manifest}", flush=True)
        code = subprocess.run(["cargo", "check", "--locked", "--manifest-path", manifest], cwd=ROOT).returncode
        if os.environ.get("GITHUB_ACTIONS") == "true":
            print("::endgroup::", flush=True)
        if code:
            print(f"cargo check failed for {manifest} (exit {code})", file=sys.stderr, flush=True)
            return code
    print(f"Checked {len(selected['manifests'])} crate(s).", flush=True)
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
