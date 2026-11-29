#!/usr/bin/env python3
"""The route of a change and the document route's checks (DEL-10-04 REQ-012, REQ-013).

A change confined to declarative specifications under `execution/`, or to Markdown that is not a
build input, takes the document route. Every other change, and any change whose content or
build-input status cannot be established, takes the product route.

`execution/` holds declarative specifications only (tools/validation/execution_boundary.py enforces
it, and product jobs check out the tree without it), so any regular-file change there of a
declarative kind, including additions, deletions and renames, is a document change.

Markdown elsewhere is a build input when the build reads it (`markdown_build_input`): it lies in the
desktop build tree or in a Cargo package directory, it is a notice the application bundles, or a
Rust include macro or a desktop import names it. Readers that only tests have do not make it a
build input: the product's tests run on `main`, not on a pull request.
"""
from __future__ import annotations

import argparse
import csv
import fnmatch
import functools
import io
import json
import os
from pathlib import Path, PurePosixPath
import posixpath
import re
import subprocess
import sys

from hosted_ci import CANDIDATE_EVENTS, DESKTOP_TEST_SOURCE, RAW_DIFF_HEADER, git, numerical_module, text_at

ROOT = Path(__file__).resolve().parents[2]
BOUNDARY = "tools/validation/execution_boundary.py"
# Declarative specifications: never a product input (the boundary guard and product checkouts).
DECLARATIVE_ROOT = "execution/"
DECLARATIVE_SUFFIXES = (".md", ".yaml", ".yml", ".json", ".csv", ".txt", ".sha256", ".patch")
# Markdown the build reads wherever it lies. The rule is deliberately over-inclusive where the
# alternative would be a guess: all of `apps/` (the desktop build tree, where Vite may bundle any file
# and build scripts read whole directories; a README there takes the product route too), every Cargo
# package directory (a crate's compile may read any file in it), and the notices and licences the
# application bundles (tools/agent_supplier_bundle.py).
BUILD_TREES = ("apps/",)
BUNDLED_DOCUMENTS = ("docs/third-party/", "docs/THIRD_PARTY_NOTICES.md")
RUST_INCLUDE = re.compile(r"\binclude(?:_str|_bytes)?\s*!\s*\(")
# Desktop build sources: a static import of a Markdown file (`import x from "../a.md?raw"`), and the
# two ways Vite reads files a source does not name one by one: `import.meta.glob(...)`, and a
# dynamic `import()` of a template literal, which Vite expands to a glob.
DESKTOP_MARKDOWN_IMPORT = re.compile(r"""(?:\bfrom|\bimport)\s*\(?\s*['"`]([^'"`$]+?\.md)(?:\?[A-Za-z]+)?['"`]""")
DESKTOP_GLOB = re.compile(r"\bimport\s*\.\s*meta\s*\.\s*glob(?:Eager)?\s*(?:<[^()]*>)?\s*\(")
DESKTOP_DYNAMIC_IMPORT = re.compile(r"(?<![\w.$])import\s*\(")
KEYWORDS_BEFORE_EXPRESSION = frozenset({"await", "return", "yield", "void", "typeof", "case", "in", "of", "else", "do",
                                        "throw", "new", "delete"})
JS_STRING = re.compile(r"'(?:\\.|[^'\\\n])*'|\"(?:\\.|[^\"\\\n])*\"|`(?:\\.|[^`\\])*`")
JS_COMMENT = re.compile(r"/\*[\s\S]*?\*/|//[^\n]*")
VITE_IGNORE = re.compile(r"/\*\s*@vite-ignore\s*\*/")
DESKTOP_SOURCE_SUFFIXES = (".ts", ".tsx", ".js", ".jsx", ".mjs", ".cjs", ".mts", ".cts")
# What `npm run build:desktop` compiles or runs: the application source, its build configuration and
# build scripts. Tests and test support are not built (`DESKTOP_TEST_SOURCE`).
DESKTOP_BUILD_SOURCES = ("apps/desktop/src/", "apps/desktop/scripts/", "apps/desktop/vite.config.", "apps/desktop/tsconfig")
DESKTOP_ROOT = "apps/desktop"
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


def _tracked(root: Path) -> list[str]:
    return [path for path in git(root, "ls-files", "-z").split("\0") if path and not declarative(path)]


def _closing(syntax: str, start: int) -> int:
    """The index of the parenthesis closing the one before `start`, in source whose strings are blanked."""
    depth = 1
    for index in range(start, len(syntax)):
        depth += {"(": 1, ")": -1}.get(syntax[index], 0)
        if depth == 0:
            return index
    raise ValueError("Unclosed call")


def _js_blank(text: str) -> str:
    """Source with comments and string contents blanked, offsets kept, so syntax is found outside them."""
    def blank(match):
        return "".join(ch if ch == "\n" else " " for ch in match.group())
    out, index = [], 0
    pattern = re.compile(JS_COMMENT.pattern + "|" + JS_STRING.pattern)
    for match in pattern.finditer(text):
        out.append(text[index:match.start()])
        token = match.group()
        out.append(blank(match) if token.startswith("/") else token[0] + blank(match)[1:-1] + token[-1])
        index = match.end()
    out.append(text[index:])
    return "".join(out)


def _js_literal(token: str) -> str | None:
    """The value of a JS string literal token without substitutions, or None."""
    if not JS_STRING.fullmatch(token) or (token[0] == "`" and "${" in token):
        return None
    return re.sub(r"\\(.)", r"\1", token[1:-1])


def _resolve(source: str, specifier: str) -> str:
    """A Vite specifier as a project path: `/` is the desktop root, anything else relative to the source."""
    base = DESKTOP_ROOT if specifier.startswith("/") else posixpath.dirname(source)
    return posixpath.normpath(posixpath.join(base, specifier.lstrip("/")))


def desktop_reads(path: str, text: str) -> tuple[set[str], set[str]]:
    """(Markdown files named, glob patterns read) by one desktop build source.

    A glob or a template-literal dynamic import whose patterns are not literal, and a dynamic import of
    an expression that Vite would try to analyse (one without `/* @vite-ignore */`), cannot be placed
    and raise: the change then takes the product route. An ignored dynamic import is resolved at run
    time, not by the build.
    """
    named = {_resolve(path, match.group(1)) for match in DESKTOP_MARKDOWN_IMPORT.finditer(text)}
    syntax = _js_blank(text)
    patterns = set()
    for match in DESKTOP_GLOB.finditer(syntax):
        close = _closing(syntax, match.end())
        argument = text[match.end():close]
        first = re.match(r"\s*(\[[^\]]*\]|'(?:\\.|[^'\\])*'|\"(?:\\.|[^\"\\])*\"|`[^`]*`)\s*(?:,|$)", argument, re.S)
        if not first:
            raise ValueError(f"Unresolved import.meta.glob in {path}")
        tokens = JS_STRING.findall(first.group(1))
        values = [_js_literal(token) for token in tokens]
        if not tokens or None in values or (first.group(1).startswith("[") and
                                            JS_STRING.sub("", first.group(1)[1:-1]).replace(",", "").strip()):
            raise ValueError(f"Unresolved import.meta.glob in {path}")
        patterns.update(_resolve(path, value) for value in values if not value.startswith("!"))
    for match in DESKTOP_DYNAMIC_IMPORT.finditer(syntax):
        before = re.search(r"([A-Za-z_$][\w$]*)\s*$", syntax[:match.start()])
        if before and before.group(1) not in KEYWORDS_BEFORE_EXPRESSION:
            continue  # `word import (` is JSX or prose text, not a call; anything else is treated as a call
        close = _closing(syntax, match.end())
        argument = text[match.end():close]
        if VITE_IGNORE.search(argument):
            continue
        bare = JS_COMMENT.sub("", argument).strip().rstrip(",").strip()
        if _js_literal(bare) is not None:
            continue  # a literal module; a Markdown one is in `named`
        if JS_STRING.fullmatch(bare) and bare.startswith("`"):
            # Each substitution may be any text; a trailing query (`?raw`) is not part of the path.
            pattern = re.sub(r"\?[^/]*$", "", re.sub(r"\$\{[^}]*\}", "*", bare[1:-1]))
            patterns.add(_resolve(path, pattern))
            continue
        raise ValueError(f"Unresolved dynamic import in {path}")
    return named, patterns


@functools.lru_cache(maxsize=None)
def markdown_build_inputs(root: Path, head: str) -> tuple[frozenset[str], tuple[str, ...], frozenset[str]]:
    """(Markdown files a Rust include macro or a desktop import names, Cargo package directories,
    glob patterns the desktop build reads).

    Reads the checked-out tree, which must be `head`. Rust include macros take literal tokens only: a
    plain literal, which is relative to the including file, or `concat!` of literals, relative to the
    package directory when it starts with `env!("CARGO_MANIFEST_DIR")`. Any other include argument, a
    desktop read that `desktop_reads` cannot place, or a file that cannot be read means the build's
    Markdown inputs cannot be established, and raises.
    """
    if git(root, "rev-parse", "HEAD").strip() != head:
        raise ValueError("Build inputs are read from the checked-out candidate")
    rust = numerical_module(ROOT)  # this tool's own Rust lexer
    tracked = _tracked(root)
    crates = tuple(sorted({posixpath.dirname(path) for path in tracked if PurePosixPath(path).name == "Cargo.toml"}))
    named, patterns = set(), set()
    for path in tracked:
        if path.endswith(".rs"):
            text = (root / path).read_text(encoding="utf-8")
            if "include" not in text:
                continue
            code = rust.rust_source(text)
            syntax = rust.RUST_STRING.sub(lambda match: " " * len(match.group()), code)
            for match in RUST_INCLUDE.finditer(syntax):
                close = _closing(syntax, match.end())
                argument = code[match.end():close].strip()
                literal = rust.RUST_STRING.fullmatch(argument)
                if literal:
                    target = posixpath.join(posixpath.dirname(path), rust.rust_literal(literal.group()))
                elif re.fullmatch(r"concat\s*!\s*\(.*\)", argument, re.S):
                    inner = argument[argument.index("(") + 1:-1]
                    manifest = re.match(r"\s*env\s*!\s*\(\s*\"CARGO_MANIFEST_DIR\"\s*\)\s*,?", inner)
                    rest = inner[manifest.end():] if manifest else inner
                    parts = [part.group() for part in rust.RUST_STRING.finditer(rest)]
                    if not parts or rust.RUST_STRING.sub("", rest).replace(",", "").strip():
                        raise ValueError(f"Unresolved include in {path}")
                    joined = "".join(rust.rust_literal(part) for part in parts)
                    crate = max((c for c in crates if path.startswith(c + "/") or c == ""), key=len, default=None)
                    if manifest and crate is None:
                        raise ValueError(f"Include outside a package in {path}")
                    base = crate if manifest else posixpath.dirname(path)
                    target = posixpath.join(base, joined.lstrip("/") if manifest else joined)
                else:
                    raise ValueError(f"Unresolved include in {path}")
                if target.endswith(".md"):
                    named.add(posixpath.normpath(target))
        elif (path.startswith(DESKTOP_BUILD_SOURCES) and path.endswith(DESKTOP_SOURCE_SUFFIXES)
              and not DESKTOP_TEST_SOURCE.search(path)):
            found, globs = desktop_reads(path, (root / path).read_text(encoding="utf-8"))
            named |= found
            patterns |= globs
    return frozenset(named), crates, frozenset(patterns)


def markdown_build_input(root: Path, head: str, path: str) -> bool:
    """Whether the build reads this Markdown path at `head`; raises when that cannot be established."""
    named, crates, patterns = markdown_build_inputs(root, head)
    return (path.startswith(BUILD_TREES)
            or any(path == document or (document.endswith("/") and path.startswith(document)) for document in BUNDLED_DOCUMENTS)
            or any(crate == "" or path.startswith(crate + "/") for crate in crates)
            or path in named
            # `*` here also crosses `/`, so each pattern covers at least what Vite would match.
            or any(fnmatch.fnmatchcase(path, pattern) for pattern in patterns))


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


def document_change(root: Path, head: str, path: str, entry: tuple[str, str, str]) -> str | None:
    """Why a change is not a document change, or None.

    A document change is a regular, non-executable UTF-8 file before and after (or absent on one
    side): a declarative kind under `execution/`, or elsewhere Markdown that is not a build input.
    """
    old_mode, new_mode, status = entry
    if not safe_path(path):
        return "unsafe path"
    if any(mode not in {"000000", "100644"} for mode in (old_mode, new_mode)) or status not in "ADM":
        return "not a regular non-executable file before and after"
    if declarative(path):
        if new_mode != "000000" and not PurePosixPath(path).name.endswith(DECLARATIVE_SUFFIXES):
            return "not a declarative specification file kind"
    elif not path.endswith(".md"):
        return "neither a declarative specification nor Markdown"
    elif markdown_build_input(root, head, path):
        return "Markdown that the build reads"
    if new_mode != "000000" and not text_at(root, head, path):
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
            problem = document_change(root, resolved, path, changed[path])
            if problem:
                result["reason"] = f"{path}: {problem}"
                return result
    except (subprocess.CalledProcessError, UnicodeError, ValueError, OSError) as error:
        result["reason"] = f"Route cannot be established ({type(error).__name__}: {error}); product route"
        return result
    result.update(mode="documentation",
                  reason="Complete diff changes declarative specifications or Markdown that is not a build input only")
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
