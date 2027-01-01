#!/usr/bin/env python3
"""Route a complete candidate diff and check the documentation route (DEL-01-01).

Registered text documents, declarative specifications and Markdown under docs/ or at the root take the document route,
except for the product structure and third-party notices. Everything else, including an
unavailable diff, takes the product route. Build jobs omit document-route files from their
checkout. The workspace check reads the structure from Git at the candidate commit.
"""
from __future__ import annotations

import argparse
import csv
from hashlib import sha256
import io
import json
import os
from pathlib import Path, PurePosixPath
import re
import subprocess
import sys

from hosted_ci import CANDIDATE_EVENTS, changes, document_roots, git, text_at

ROOT = Path(__file__).resolve().parents[2]
BOUNDARY = "tools/validation/execution_boundary.py"
# The workspace check uses the structure to identify the parts it must build.
PRODUCT_STRUCTURE = "execution/PRODUCT_STRUCTURE.md"
DECLARATIVE_ROOT = "execution/"
DECLARATIVE_SUFFIXES = (".md", ".yaml", ".yml", ".json", ".csv", ".txt", ".sha256", ".patch")
# Document-route Markdown, and the checkout of every build job that leaves it and `execution/` out
# (non-cone sparse-checkout patterns, in gitignore syntax). test_hosted_ci_workflows.py holds the
# workflow's build jobs to these patterns, and test_documentation_ci.py holds the patterns to the rule.
DOCUMENT_ROOT = "docs/"
# Named exceptions: Markdown under docs/ that a build reads. It takes the product route, and the build
# checkout keeps it for packaging.
BUILD_INPUT_DOCUMENTS = ("docs/THIRD_PARTY_NOTICES.md",)
BUILD_SPARSE_CHECKOUT = ("/*", "!/execution/", "!/docs/**/*.md", "!/*.md",
                         *(f"/{path}" for path in BUILD_INPUT_DOCUMENTS))


def declarative(path: str) -> bool:
    return path.startswith(DECLARATIVE_ROOT)


def safe_path(path: str) -> bool:
    pure = PurePosixPath(path)
    return not pure.is_absolute() and ".." not in pure.parts and "\\" not in path


def document_markdown(path: str) -> bool:
    """Markdown under `docs/` or at the repository root: the only Markdown the document route takes."""
    return (path.endswith(".md") and (path.startswith(DOCUMENT_ROOT) or "/" not in path)
            and path not in BUILD_INPUT_DOCUMENTS)


def document_change(root: Path, base: str, head: str, path: str, entry: tuple[str, str, str]) -> str | None:
    """Why a changed path is not a document change, or None. A rename is a deletion and an addition
    (`--no-renames`), so both paths are checked. Each side that exists must be a regular,
    non-executable UTF-8 file of a document kind."""
    old_mode, new_mode, status = entry
    if not safe_path(path):
        return "unsafe path"
    if any(mode not in {"000000", "100644"} for mode in (old_mode, new_mode)) or status not in "ADM":
        return "not a regular non-executable file before and after"
    if path == PRODUCT_STRUCTURE:
        return "workspace check input"
    if declarative(path):
        if not PurePosixPath(path).name.endswith(DECLARATIVE_SUFFIXES):
            return "not a declarative specification file kind"
    elif not document_markdown(path) and ("/" in path or path not in document_roots(root, head)):
        return "outside the supported text documents"
    for mode, ref in ((old_mode, base), (new_mode, head)):
        if mode != "000000" and not text_at(root, ref, path):
            return "not UTF-8 text"
    return None


def native_input(root: Path, head: str, paths: list[str]) -> bool:
    """Find data includes before deciding that the workspace can be omitted."""
    tracked = set(git(root, "ls-tree", "-rz", "--name-only", head, "--", "product").split("\0")) - {""}
    if not any(name.endswith(".rs") for name in tracked):
        return False
    if git(root, "rev-parse", "HEAD").strip() != head:
        return True
    if str(ROOT) not in sys.path:
        sys.path.insert(0, str(ROOT))
    from product.checks import native_readers

    # Why: Before Cargo resolution, include every package, even tools outside the workspace.
    units = {name[len("product/"):-len("/Cargo.toml")] for name in tracked
             if name.endswith("/Cargo.toml") and name != "product/Cargo.toml"}
    return not units or native_readers.readers(root, units, tracked, paths, {}, {}, set()) != set()


def plan(root: Path, event: str, base: str, head: str) -> dict:
    resolved = git(root, "rev-parse", "--verify", head + "^{commit}").strip()
    result = {"schema": "swbpipe-documentation-ci/v2", "head": resolved,
              "base": None, "paths": [], "mode": "product",
              "reason": "Manual dispatch or an unavailable diff takes the product route"}
    if event not in CANDIDATE_EVENTS | {"push"} or not base:
        return result
    try:
        if event == "push":
            previous = git(root, "rev-parse", "--verify", "--end-of-options", base + "^{commit}").strip()
        else:
            previous, = git(root, "merge-base", "--all", base, resolved).splitlines()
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
        if native_input(root, resolved, paths):
            result["reason"] = "Native data reader or unresolved native input"
            return result
    except (subprocess.CalledProcessError, UnicodeError, ValueError, OSError) as error:
        result["reason"] = f"Route cannot be established ({type(error).__name__}); product route"
        return result
    result.update(mode="documentation",
                  reason="Complete diff contains only supported documents")
    return result


def _unique(pairs):
    keys = [key for key, _ in pairs]
    if len(keys) != len(set(keys)):
        raise ValueError("duplicate key")
    return dict(pairs)


def structure_problems(root: Path, paths: list[str], *, revision=None) -> list[str]:
    """Parse changed JSON, YAML and CSV from the checked revision or the full working tree."""
    problems = []
    for path in paths:
        target = root / path
        if not declarative(path):
            continue
        try:
            if revision:
                # Why: The main routing checkout includes only tools. Deletions have no file at the head.
                if not git(root, "ls-tree", "--name-only", revision, "--", ":(literal)" + path):
                    continue
                text = git(root, "cat-file", "blob", f"{revision}:{path}")
            elif target.is_file() and not target.is_symlink():
                text = target.read_text(encoding="utf-8")
            else:
                continue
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
            problems.append(f"{path}: {type(error).__name__}")
    return problems


def boundary_check(root: Path, *, document_base=None) -> None:
    """The maintained execution/ boundary guard over the checked-out candidate; a finding fails."""
    command = [sys.executable, str(ROOT / BOUNDARY), "--root", str(root)]
    if document_base:
        command.extend(["--document-base", document_base])
    subprocess.run(command, cwd=root, check=True)


def document_checks(root: Path, paths: list[str], *, guard: bool, revision=None, document_base=None) -> None:
    """Both routes run the guard through the safety scans, even with no changed specifications."""
    problems = structure_problems(root, paths, revision=revision)
    if problems:
        raise ValueError("Invalid declarative specification:\n" + "\n".join(problems))
    if guard:
        if document_base:
            boundary_check(root, document_base=document_base)
        else:
            boundary_check(root)


# Only these jobs are conditional. Every additional dependency must pass on both routes.
PRODUCT_JOBS = ("workspace", "workspace-plan", "workspace-cases")


def require_results(results: dict, *, relied: tuple = ()) -> bool:
    """Require the route and every result in GitHub's complete needs object. The `relied` jobs, whose result rests
    on an earlier run, must all have been skipped."""
    required = (*PRODUCT_JOBS, "reader-plan", "readers", "declarations", "native-build", "safety", "numerical")
    if not isinstance(results, dict) or not all(name in results for name in required):
        return False
    changes_job = results.get("changes")
    if not isinstance(changes_job, dict):
        return False
    outputs = changes_job.get("outputs")
    if not isinstance(outputs, dict) or outputs.get("mode") not in ("documentation", "product"):
        return False
    documents = outputs["mode"] == "documentation"
    plan = results["workspace-plan"]
    expected = plan.get("outputs") if isinstance(plan, dict) else None
    single = isinstance(expected, dict) and expected.get("cases") == "none"
    reader_plan = results["reader-plan"]
    reader_expected = reader_plan.get("outputs") if isinstance(reader_plan, dict) else None
    no_declarations = isinstance(reader_expected, dict) and reader_expected.get("declarations") == "[]"
    no_numerical = isinstance(reader_expected, dict) and reader_expected.get("numerical") == "not-selected"
    for name, job in results.items():
        skip = (
            name in relied
            or (documents and name in PRODUCT_JOBS)
            or (single and name == "workspace-cases")
            or (no_declarations and name == "declarations")
            or (no_numerical and name == "numerical")
        )
        if not isinstance(job, dict) or job.get("result") != ("skipped" if skip else "success"):
            return False
    return True


def verify(root: Path, selected: dict) -> None:
    """Revalidate the exact candidate and parse changed specifications."""
    expected = plan(root, "push", selected.get("base", ""), "HEAD")
    if expected != selected or selected["mode"] != "documentation":
        raise ValueError("Documentation plan differs from the checked-out complete diff")
    document_checks(root, selected["paths"], guard=False, revision=selected["head"])


def unconsumed(root: Path, selected: dict, *, report=True) -> bool:
    if selected["mode"] != "documentation":
        return False
    if str(ROOT) not in sys.path:
        sys.path.insert(0, str(ROOT))
    from product.checks import selection

    return selection.documents_only(root, selected["base"], selected["head"], set(selected["paths"]), report=report)


def document_plan(root: Path, selected: dict | None, env) -> str:
    """Check declared inputs before preparing any build graph. Only registered documents can finish here."""
    expected = plan(root, env["GITHUB_EVENT_NAME"], env["BASE_SHA"], "HEAD")
    if selected is not None and expected != selected:
        raise ValueError("Document plan does not match this comparison")
    if not unconsumed(root, expected):
        return ""
    head, base, paths = expected["head"], expected["base"], set(expected["paths"])
    event, target = env["GITHUB_EVENT_NAME"], env["BASE_SHA"]
    run, attempt = env["GITHUB_RUN_ID"], env["GITHUB_RUN_ATTEMPT"]
    if (event not in CANDIDATE_EVENTS | {"push"} or head != env["HEAD_SHA"]
            or not all(re.fullmatch("[1-9][0-9]*", v) for v in (run, attempt))
            or not all(re.fullmatch("[0-9a-f]{40}", v) for v in (base, head, target))):
        raise ValueError("Document plan does not match this comparison")
    print(f"Checked {len(paths)} registered documents. Only safety checks apply.")
    inputs = [event, target, base, head, run, attempt, sorted(paths)]
    return sha256(json.dumps(inputs, separators=(",", ":")).encode()).hexdigest()


def confirm_documents(root: Path, proof, env) -> bool:
    """Recompute the document assignment in the independent verdict checkout."""
    try:
        return bool(proof) and document_plan(root, None, env) == proof
    except (KeyError, TypeError, ValueError, OSError, subprocess.CalledProcessError):
        return False


def check_paths(root: Path, event: str, base: str, head: str) -> int:
    return subprocess.run([
        sys.executable, str(ROOT / "tools/validation/validate_run_record_leaks.py"), "--paths-only",
        "--event", event, "--base", base, "--head", head,
    ], cwd=root).returncode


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
    check.add_argument("--impact", action="store_true")
    documents = commands.add_parser("documents", help="Both routes: the boundary guard, and the structure of the complete diff's specifications")
    documents.add_argument("--base", required=True)
    args = parser.parse_args()
    if args.command == "aggregate":
        import main_evidence
        import reader_outputs
        import workspace_outputs

        try:
            results = json.loads(os.environ["RESULTS"], object_pairs_hook=_unique)
        except (KeyError, ValueError, RecursionError):
            print("Missing or malformed job results.", file=sys.stderr)
            return 1
        changes_job = results.get("changes") if isinstance(results, dict) else None
        outputs = changes_job.get("outputs") if isinstance(changes_job, dict) else None
        if documents := outputs.get("documents") if isinstance(outputs, dict) else None:
            skipped = (*main_evidence.MAC_JOBS, "reader-plan")
            if (outputs.get("mode") != "documentation" or outputs.get("evidence")
                    or not require_results(results, relied=skipped)
                    or any(results[key].get("outputs", {}) != {} for key in skipped)
                    or not confirm_documents(ROOT, documents, os.environ)):
                print("Invalid document plan or unexpected job results.", file=sys.stderr)
                return 1
            print("Documents verified. No product inputs or registered consumers changed. All safety checks passed.")
            return 0
        if evidence := outputs.get("evidence") if isinstance(outputs, dict) else None:
            if (not main_evidence.matched(ROOT, evidence, os.environ)
                    or not require_results(results, relied=tuple(main_evidence.MAC_JOBS))):
                print("The earlier run does not stand in for this one. Rerun the whole workflow.", file=sys.stderr)
                return 1
            print("::notice title=Relies on an earlier run::" + main_evidence.statement(evidence, os.environ))
            return 0
        if (not require_results(results) or
                (os.environ.get("GITHUB_EVENT_NAME") == "workflow_dispatch"
                 and results["changes"]["outputs"]["mode"] != "product")):
            print("Selected verification did not succeed.", file=sys.stderr)
            return 1
        pair = reader_outputs.matched_planned(
            results["reader-plan"], results["readers"], results["declarations"], results["numerical"], os.environ)
        if pair is None:
            print("Missing or mismatched reader or numerical jobs.", file=sys.stderr)
            return 1
        if results["changes"]["outputs"]["mode"] == "product" and not workspace_outputs.matched(results, os.environ, pair=pair):
            print("Missing or mismatched workspace commands.", file=sys.stderr)
            return 1
        return 0
    if args.command == "verify":
        selected = json.loads(Path(args.plan).read_text())
        if code := check_paths(ROOT, "pull_request", selected["base"], "HEAD"):
            return code
        if args.impact:
            proof = document_plan(ROOT, selected, os.environ)
            if selected["mode"] != "documentation":
                raise ValueError("Not a document change")
            document_checks(ROOT, selected["paths"], guard=False, revision=selected["head"])
            with open(os.environ["GITHUB_OUTPUT"], "a", encoding="utf-8") as out:
                print(f"plan={proof}", file=out)
        else:
            verify(ROOT, selected)
        return 0
    if args.command == "documents":
        if code := check_paths(ROOT, "local", args.base, "HEAD"):
            return code
        previous = git(ROOT, "merge-base", args.base, "HEAD").strip()
        documents = (os.environ.get("ROUTE") == "documentation"
                     and os.environ.get("EVENT") in CANDIDATE_EVENTS | {"push"})
        document_checks(ROOT, sorted(changes(ROOT, previous, "HEAD")), guard=True,
                        document_base=previous if documents else None)
        return 0
    if git(ROOT, "rev-parse", "HEAD").strip() != git(ROOT, "rev-parse", args.head).strip():
        raise ValueError("Classification must use the checked-out candidate")
    if code := check_paths(ROOT, args.event, args.base, args.head):
        return code
    result = plan(ROOT, args.event, args.base, args.head)
    Path(args.output).write_text(json.dumps(result, indent=2) + "\n")
    print(json.dumps(result, indent=2))
    if os.environ.get("GITHUB_OUTPUT"):
        with open(os.environ["GITHUB_OUTPUT"], "a", encoding="utf-8") as stream:
            stream.write(f"mode={result['mode']}\nbase={result['base'] or ''}\n")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
