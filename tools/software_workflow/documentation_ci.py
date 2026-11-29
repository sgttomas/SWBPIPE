#!/usr/bin/env python3
"""The route of a change and the document route's checks (DEL-10-04 REQ-012, REQ-013).

The route is decided from paths alone. A change confined to declarative specifications under
`execution/`, to document-route Markdown (Markdown under `docs/` or at the repository root), or to
both, takes the document route, whether it edits, adds, renames or removes such files. Every other
change takes the product route, including Markdown anywhere else, which is over-inclusive on purpose.

Neither kind is a build input, by construction rather than by inference: every job of `harness`
that builds or compiles checks out the tree without `execution/` and without document-route
Markdown (`BUILD_SPARSE_CHECKOUT`, which the workflow's build jobs carry verbatim). A build that
came to read such a file fails in the pull request that adds the reader, which changes code and so
takes the product route.
"""
from __future__ import annotations

import argparse
import csv
import io
import json
import os
from pathlib import Path, PurePosixPath
import subprocess
import sys

from hosted_ci import CANDIDATE_EVENTS, RAW_DIFF_HEADER, git, text_at

ROOT = Path(__file__).resolve().parents[2]
BOUNDARY = "tools/validation/execution_boundary.py"
# Declarative specifications: never a product input (the boundary guard and product checkouts).
DECLARATIVE_ROOT = "execution/"
DECLARATIVE_SUFFIXES = (".md", ".yaml", ".yml", ".json", ".csv", ".txt", ".sha256", ".patch")
# Document-route Markdown, and the checkout of every build job that leaves it and `execution/` out
# (non-cone sparse-checkout patterns, in gitignore syntax). tests/test_hosted_ci_workflows.py holds the
# workflow's build jobs to these patterns, and test_documentation_ci.py holds the patterns to the rule.
DOCUMENT_ROOT = "docs/"
# Named exceptions: Markdown under docs/ that a build reads. It takes the product route, and the build
# checkout keeps it. docs/THIRD_PARTY_NOTICES.md ships in the application bundle
# (tools/agent_supplier_bundle.py, run by tools/release/build_signed_app.py).
BUILD_INPUT_DOCUMENTS = ("docs/THIRD_PARTY_NOTICES.md",)
BUILD_SPARSE_CHECKOUT = ("/*", "!/execution/", "!/docs/**/*.md", "!/*.md",
                         *(f"/{path}" for path in BUILD_INPUT_DOCUMENTS))
# Content checks are selected at their actual document-reading boundary. They
# need no Rust session authorities; pytest runs without the product conftest.
# Keys are exact paths or, ending in "/", directory prefixes.
DOCUMENT_TESTS = {
    "docs/security/threat_model.md": ["-m", "pytest", "--noconftest", "-q", "tests/test_security_threat_model.py"],
    "docs/security/redaction_export_controls.md": ["-m", "pytest", "--noconftest", "-q", "tests/security/test_redaction_export_controls.py::test_changed_files_do_not_embed_disallowed_example_content"],
    "docs/security/secret_private_library_handling.md": ["-m", "pytest", "--noconftest", "-q", "tests/security/test_secret_private_library_handling.py::test_changed_files_do_not_embed_disallowed_example_content"],
    "docs/architecture/plugin_boundary.md": ["tests/test_api_boundary_contract.py"],
    "docs/local_analysis/local_fea_handoff_guidance.md": ["tests/test_local_fea_handoff_contract.py"],
}


def declarative(path: str) -> bool:
    return path.startswith(DECLARATIVE_ROOT)


def safe_path(path: str) -> bool:
    pure = PurePosixPath(path)
    return not pure.is_absolute() and ".." not in pure.parts and "\\" not in path


def document_markdown(path: str) -> bool:
    """Markdown under `docs/` or at the repository root: the only Markdown the document route takes."""
    return (path.endswith(".md") and (path.startswith(DOCUMENT_ROOT) or "/" not in path)
            and path not in BUILD_INPUT_DOCUMENTS)


def changes(root: Path, merge_base: str, head: str) -> dict[str, tuple[str, str, str]]:
    """{path: (old mode, new mode, status)} for the complete diff; any malformed record raises."""
    raw = git(root, "diff", "--raw", "--no-renames", "--no-abbrev", "-z", merge_base, head, "--")
    if raw and not raw.endswith("\0"):
        raise ValueError("Unterminated raw diff")
    fields = raw[:-1].split("\0") if raw else []
    if len(fields) % 2 or any(not field for field in fields):
        raise ValueError("Malformed raw diff")
    found = {}
    for header, path in zip(fields[0::2], fields[1::2]):
        match = RAW_DIFF_HEADER.fullmatch(header)
        if match is None or path in found:
            raise ValueError("Malformed raw diff entry")
        old_mode, new_mode, _, _, status = match.groups()
        found[path] = (old_mode, new_mode, status)
    return found


def document_change(root: Path, base: str, head: str, path: str, entry: tuple[str, str, str]) -> str | None:
    """Why a changed path is not a document change, or None. A rename is a deletion and an addition
    (`--no-renames`), so both paths are checked. Each side that exists must be a regular,
    non-executable UTF-8 file of a document kind."""
    old_mode, new_mode, status = entry
    if not safe_path(path):
        return "unsafe path"
    if any(mode not in {"000000", "100644"} for mode in (old_mode, new_mode)) or status not in "ADM":
        return "not a regular non-executable file before and after"
    if declarative(path):
        if not PurePosixPath(path).name.endswith(DECLARATIVE_SUFFIXES):
            return "not a declarative specification file kind"
    elif not document_markdown(path):
        return "neither a declarative specification nor Markdown under docs/ or at the root"
    for mode, ref in ((old_mode, base), (new_mode, head)):
        if mode != "000000" and not text_at(root, ref, path):
            return "not UTF-8 text"
    return None


def plan(root: Path, event: str, base: str, head: str) -> dict:
    resolved = git(root, "rev-parse", "--verify", head + "^{commit}").strip()
    result = {"schema": "swbpipe-documentation-ci/v2", "head": resolved,
              "base": None, "paths": [], "mode": "product",
              "reason": "No pull-request diff (push, dispatch or an unavailable diff) takes the product route"}
    if event not in CANDIDATE_EVENTS or not base:
        return result
    try:
        previous = git(root, "merge-base", base, resolved).strip()
        changed = changes(root, previous, resolved)
        paths = sorted(changed)
        result.update(base=previous, paths=paths)
        if not paths:
            result["reason"] = "Empty diff takes the product route"
            return result
        for path in paths:
            problem = document_change(root, previous, resolved, path, changed[path])
            if problem:
                result["reason"] = f"{path}: {problem}"
                return result
    except (subprocess.CalledProcessError, UnicodeError, ValueError, OSError) as error:
        result["reason"] = f"Route cannot be established ({type(error).__name__}: {error}); product route"
        return result
    result.update(mode="documentation",
                  reason="Complete diff changes declarative specifications or Markdown under docs/ or at the root only")
    return result


def _unique(pairs):
    keys = [key for key, _ in pairs]
    if len(keys) != len(set(keys)):
        raise ValueError("duplicate key")
    return dict(pairs)


def structure_problems(root: Path, paths: list[str]) -> list[str]:
    """Parse each changed declarative JSON, YAML and CSV file as it stands in the checkout."""
    problems = []
    for path in paths:
        target = root / path
        if not declarative(path) or not target.is_file() or target.is_symlink():
            continue
        try:
            text = target.read_text(encoding="utf-8")
            if path.endswith(".json"):
                json.loads(text, object_pairs_hook=_unique)
            elif path.endswith((".yaml", ".yml")):
                import yaml
                list(yaml.safe_load_all(text))
            elif path.endswith(".csv"):
                rows = [row for row in csv.reader(io.StringIO(text, newline=""), strict=True) if row]
                if rows and len({len(row) for row in rows}) != 1:
                    raise ValueError("rows differ in field count from the header")
        except Exception as error:  # every parser failure is a document failure
            problems.append(f"{path}: {type(error).__name__}: {error}")
    return problems


def boundary_check(root: Path) -> None:
    """The maintained execution/ boundary guard over the checked-out candidate; a finding fails."""
    subprocess.run([sys.executable, str(ROOT / BOUNDARY), "--root", str(root)], cwd=root, check=True)


def document_checks(root: Path, paths: list[str], *, consumers: bool, guard: bool) -> None:
    """Parse the changed specifications, run the boundary guard when `guard`, then the content checks the
    changed documents feed when `consumers`. The safety scans (tools/ci/repository_checks.py, both routes)
    call this with the guard on, whatever the diff holds; `verify` leaves it to them."""
    problems = structure_problems(root, paths)
    if problems:
        raise ValueError("Invalid declarative specification:\n" + "\n".join(problems))
    env = {**os.environ, "PYTHONPATH": str(root)}
    if guard:
        boundary_check(root)
    if consumers:
        commands = []
        for key, command in DOCUMENT_TESTS.items():
            if any(path == key or (key.endswith("/") and path.startswith(key)) for path in paths):
                commands.append(command)
        for command in commands:
            subprocess.run([sys.executable, *command], cwd=root, check=True, env=env)


# The jobs of `harness` on the product route (.github/workflows/governance-harness.yml). Each must
# succeed there, and each must be skipped on the document route.
PRODUCT_JOBS = ("safety", "desktop-build", "desktop-rust", "crate-check")


def require_results(results: dict) -> bool:
    """`harness`: every job of the route ran and passed. A failed, cancelled, skipped-when-selected or
    missing job, or an unreadable route, never supplies a green result."""
    if not isinstance(results, dict):
        return False
    classification = results.get("changes", {})
    if not isinstance(classification, dict) or classification.get("result") != "success":
        return False
    mode = (classification.get("outputs") or {}).get("mode")
    expected = {"documentation": "skipped", "product": "success"}.get(mode)
    return expected is not None and all(
        isinstance(results.get(name), dict) and results[name].get("result") == expected for name in PRODUCT_JOBS)


def verify(root: Path, selected: dict) -> None:
    """Revalidate the exact candidate, then run only its documentation consumers."""
    expected = plan(root, "pull_request", selected.get("base", ""), "HEAD")
    if expected != selected or selected["mode"] != "documentation":
        raise ValueError("Documentation plan differs from the checked-out complete diff")
    document_checks(root, selected["paths"], consumers=True, guard=False)


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    commands = parser.add_subparsers(dest="command", required=True)
    select = commands.add_parser("plan")
    select.add_argument("--event", required=True)
    select.add_argument("--base", default="")
    select.add_argument("--head", required=True)
    select.add_argument("--output", required=True)
    commands.add_parser("aggregate")
    check = commands.add_parser("verify")
    check.add_argument("--plan", required=True)
    documents = commands.add_parser("documents", help="Both routes: the boundary guard, and the structure of the complete diff's specifications")
    documents.add_argument("--base", required=True)
    args = parser.parse_args()
    if args.command == "aggregate":
        if not require_results(json.loads(os.environ["RESULTS"])):
            print("Selected verification did not succeed.", file=sys.stderr)
            return 1
        return 0
    if args.command == "verify":
        verify(ROOT, json.loads(Path(args.plan).read_text()))
        return 0
    if args.command == "documents":
        previous = git(ROOT, "merge-base", args.base, "HEAD").strip()
        document_checks(ROOT, sorted(changes(ROOT, previous, "HEAD")), consumers=False, guard=True)
        return 0
    if git(ROOT, "rev-parse", "HEAD").strip() != git(ROOT, "rev-parse", args.head).strip():
        raise ValueError("Classification must use the checked-out candidate")
    result = plan(ROOT, args.event, args.base, args.head)
    Path(args.output).write_text(json.dumps(result, indent=2) + "\n")
    print(json.dumps(result, indent=2))
    if os.environ.get("GITHUB_OUTPUT"):
        with open(os.environ["GITHUB_OUTPUT"], "a", encoding="utf-8") as stream:
            stream.write(f"mode={result['mode']}\nbase={result['base'] or ''}\n")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
