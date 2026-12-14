"""Assign every tracked path and report the reasons for independent review."""
from __future__ import annotations

import argparse
from collections import Counter
from dataclasses import dataclass
import json
from pathlib import Path, PurePosixPath
import re
import subprocess
import sys

import yaml

from . import changeset, departures, hygiene, order, selection, structure

MAP = "product/checks/outside.json"


@dataclass(frozen=True)
class Inventory:
    owners: dict[str, str]
    roots: dict[str, str]
    built: dict[str, str]
    high: set[str]
    publishers: set[str]
    departures: set[str]
    checks: tuple[selection.Check, ...]


def _locations(text: str, extra: bytes):
    parts, outside = structure.parse(text)
    table = text.split("## 13. ", 1)[1].split("## 14. ", 1)[0]
    high = set()
    for row in table.split("### Locations", 1)[0].splitlines():
        if row.startswith("| MOD-"):
            fields = [c.strip() for c in row.split("|")]
            if len(fields) != 12 or fields[8] not in {"yes", "no"}:
                raise ValueError("invalid consequence flag")
            if fields[8] == "yes":
                high.add(fields[1])
    interfaces = text.split("## 14. ", 1)[1].split("## 15. ", 1)[0]
    publishers = {}
    for row in interfaces.splitlines():
        if row.startswith("| IF-"):
            _, name, owner, *_ = [c.strip() for c in row.split("|")]
            if name in publishers or owner not in {*parts, order.ENGINE}:
                raise ValueError("invalid or duplicate interface")
            publishers[name] = owner
    if not publishers:
        raise ValueError("missing published interfaces")
    if len(outside) != sum(r.startswith("| `product/") for r in table.splitlines()):
        raise ValueError("ambiguous outside location")
    locations = {f"product/{p}/": f"outside:product/{p}/" for p in outside}
    for path in locations:
        selection.path_field(path[:-1])
    groups = json.loads(extra, object_pairs_hook=selection.unique)
    if not isinstance(groups, dict) or not groups:
        raise ValueError("missing outside inventory")
    for group, paths in groups.items():
        if not group.strip() or not isinstance(paths, list) or not paths:
            raise ValueError("invalid outside group")
        for path in paths:
            if not isinstance(path, str) or path in locations or path in {"product/", "product"}:
                raise ValueError(f"ambiguous outside path {path!r}")
            selection.path_field(path.removesuffix("/"))
            if path.startswith("product/") and path.count("/") != 1:
                raise ValueError("product directories belong in the structure")
            if any(path.removesuffix("/") == other.removesuffix("/") for other in locations):
                raise ValueError(f"ambiguous outside path {path!r}")
            locations[path] = f"outside:{group}"
    return parts, locations, high, set(publishers.values())


def _read(root: Path, rev: str, path: str) -> bytes:
    return changeset.git(root, "cat-file", "blob", f"{rev}:{path}")


def _owner(path: str, roots: dict[str, str]) -> str | None:
    if path in roots:
        return roots[path]
    parent, _, _ = path.rpartition("/")
    while parent:
        if owner := roots.get(parent + "/"):
            return owner
        parent, _, _ = parent.rpartition("/")
    return None


def inventory(root: Path, rev: str, *, initial_map: bytes | None = None) -> Inventory:
    raw = changeset.git(root, "ls-tree", "-rz", "--full-tree", rev)
    paths = set()
    for entry in raw.rstrip(b"\0").split(b"\0"):
        header, path = entry.decode("utf-8").split("\t", 1)
        if header.split()[1] != "blob":
            raise ValueError(f"not a tracked file: {path!r}")
        paths.add(path)
    text = structure.source(root, rev)
    extra = initial_map if MAP not in paths and initial_map is not None else _read(root, rev, MAP)
    parts, locations, high, publishers = _locations(text, extra)
    rows = departures.check({}, departures.parse(text), paths)
    units = order.roots(parts, rows)
    modules = {f"product/{p.path}/": name for name, p in parts.items()}
    for unit, owners in units.items():
        if len(owners) == 1:
            modules["product/" + unit + "/"] = next(iter(owners))
    for prefix in modules:
        selection.path_field(prefix[:-1])
        others = (modules.keys() - {prefix}) | locations.keys()
        if any(p.startswith(prefix) or prefix.startswith(p.rstrip("/") + "/") for p in others):
            raise ValueError(f"ambiguous module location {prefix!r}")
    roots = {**locations, **modules}
    owners = {}
    for path in paths:
        owner = _owner(path, roots)
        if not owner:
            raise ValueError(f"unclassified path {path!r}")
        owners[path] = owner
    sensitive = set()
    for row in rows:
        sensitive.update(row.paths)
        if row.owners:
            sensitive.add(row.owners)
            assigned = json.loads(_read(root, rev, row.owners), object_pairs_hook=selection.unique)
            sources = {p for p in paths if p.startswith(row.unit + "/") and p.endswith(".rs")}
            if (not isinstance(assigned, dict) or assigned.keys() != sources
                    or set(assigned.values()) != {row.caller, row.target}
                    or any(assigned.get(p) != row.caller for p in row.paths)):
                raise ValueError("incomplete or invalid joint source ownership")
            owners.update(assigned)
    checks = tuple(check for p in paths if p.startswith("product/") and p.endswith("/" + selection.DECLARATION)
                   for check in selection.parse(p, _read(root, rev, p).decode("utf-8")))
    built = {f"product/{p.path}": name for name, p in parts.items() if not p.planned}
    return Inventory(owners, roots, built, high, publishers, sensitive, checks)


_DEPENDENCY = {"Cargo.toml", "Cargo.lock", "package.json", "package-lock.json", "pnpm-lock.yaml",
               "yarn.lock", ".gitmodules", "rust-toolchain.toml"}
_CHECK = re.compile(r"(^|[/_.-])(tests?|specs?|fixtures?|goldens?|snapshots?|expected|checks?|"
                    r"bench(?:es|marks?)?|generated|mocks?|assertions?|examples?|lint|coverage|"
                    r"testdata|data|baselines?|helpers?|oracles?|samples?|observations?|e2e|smoke)([/_.-]|$)", re.I)
_INLINE = re.compile(rb"\b(?:test\w*|cfg_attr|assert\w*|expect|describe|it|suite|proptest|quickcheck)\b", re.I)
_CONFIG = re.compile(r"eslint|clippy|rustfmt|tsconfig|prettier|ruff|pytest|vitest|jest|pyproject|"
                     r"mypy|editorconfig|pre-commit|nycrc|codecov|mutants|vite\.config|playwright\.config|"
                     r"biome\.json|c8rc|pyright|flake8|pylint|coveragerc|setup\.cfg|tox\.ini|conftest\.py|"
                     r"deno\.json|^build\.rs$|^deny\.toml$|^config\.toml$", re.I)


def _inline(file, data):
    if not _INLINE.search(data):
        return False
    if file.suffix not in {".ts", ".tsx"}:
        return True
    root = hygiene.parse_source(str(file), data).root_node
    pending = [root]
    while pending:
        node = pending.pop()
        pending.extend(node.named_children)
        if node.type in {"import_statement", "export_statement"}:
            source = node.child_by_field_name("source")
            if source and _INLINE.search(source.text):
                return True
        if node.type == "call_expression":
            fn = node.child_by_field_name("function")
            if fn and fn.text in {b"import", b"require"} and _INLINE.search(node.text):
                return True
        if node.type == "subscript_expression" and _INLINE.search(node.text):
            return True
        if not node.type.endswith("identifier") and node.type != "shorthand_property_identifier_pattern":
            continue
        if node.text in {b"data-testid", b"testId", b"testIdPrefix"}:
            continue
        if node.text == b"test" and node.parent.type == "member_expression":
            receiver = node.parent.child_by_field_name("object")
            if receiver and receiver.type == "regex":
                continue
        if _INLINE.fullmatch(node.text):
            return True
    return False


def _check_input(path, change, checks, *, new_test=False):
    file = PurePosixPath(path)
    name, suffix = file.name, file.suffix.lower()
    return (path.startswith(("api/", "apps/", "core/", "product/checks/", "product/reference/",
                             "product/runner/", "tools/", "tests/", "validation/", "fixtures/",
                             "examples/", "schemas/", "provenance/",
                             ".github/", "_harness/", "workflows/"))
            or path == "docs/PRD.sha256"
            or (path.startswith("product/") and suffix in {
                ".csv", ".toml", ".json", ".jsonl", ".jsonc", ".yaml", ".yml", ".snap", ".txt", ".dat",
            })
            or name in _DEPENDENCY | {"software-workflow.json", ".gitignore", ".gitattributes",
                                     "requirements-dev.txt", selection.DECLARATION}
            or any(path in c.argv or c.matches(path) for c in checks)
            or _CONFIG.search(name)
            or (not new_test and (_CHECK.search(path) or any(
                _inline(file, blob) for blob in (change.old, change.new)
                if blob and suffix in hygiene.SOURCE_SUFFIXES))))


_WINDOW_SOURCE = re.compile(
    r"(product/window/[^/]+)/src/((?:[\w-]+/)*[\w-]+(?:\.[\w-]+)*?)((?:\.test)?\.tsx?)", re.ASCII)
_SOURCE_INSPECTION = re.compile(
    rb"\b(?:toString|toLocaleString|Function|eval|readFile\w*|createReadStream|fs|import\s*\.\s*meta)\b")


def _direct_test(path, data):
    if _SOURCE_INSPECTION.search(data):
        return False
    root = hygiene.parse_source(path, data).root_node
    bindings = set()
    for statement in root.named_children:
        if statement.type != "import_statement":
            continue
        source = statement.child_by_field_name("source")
        if not source:
            return False
        module = source.text[1:-1]
        if module in {b"node:test", b"node:assert", b"node:assert/strict"}:
            continue
        if not module.startswith((b"./", b"../")):
            return False
        for node in hygiene._walk(statement):
            if node.type == "namespace_import":
                return False
            if node.type == "import_specifier":
                binding = node.child_by_field_name("alias") or node.child_by_field_name("name")
                bindings.add(binding.text)
            elif node.type == "identifier" and node.parent.type == "import_clause":
                bindings.add(node.text)

    # Why: Converting a function to text can detect a mutation without observing its result.
    called = set()
    for statement in root.named_children:
        if statement.type == "import_statement":
            continue
        for node in hygiene._walk(statement):
            if node.type == "import" or (node.type == "identifier" and node.text == b"require"):
                return False
            if node.type in {"identifier", "shorthand_property_identifier"} and node.text in bindings:
                if node.parent.type != "call_expression" or node.parent.child_by_field_name("function") != node:
                    return False
                called.add(node.text)
    return bool(called) and called == bindings


def _ordinary(changes, previous, current):
    module = None
    implementation, tests = [], []
    for change in changes:
        match = _WINDOW_SOURCE.fullmatch(change.path or "")
        if (not match or change.mode != "100644" or not change.new or not change.added or change.shortened_hunk
                or b"\0" in change.new or b"\0" in (change.old or b"")):
            return None
        root, stem, suffix = match.groups()
        module = module or current.built.get(root)
        if (not module or any(tree.built.get(root) != module or module in tree.high or module in tree.publishers
                              for tree in (previous, current))
                or _CHECK.search(stem) or stem.endswith(".d")
                or re.search(r"(^|[/.])(index|config|dist|node_modules)($|[/.])", stem, re.I)):
            return None
        if change.old_path is None:
            if change.old_mode != "000000" or change.old is not None:
                return None
        elif (change.old_path != change.path or change.old_mode != change.mode
              or change.old is None or suffix.startswith(".test.")):
            return None
        if suffix.startswith(".test."):
            if not _direct_test(change.path, change.new):
                return None
            tests.append(change.path)
        else:
            implementation.append(change.path)
    if implementation:
        return dict(module=module, implementation=sorted(implementation), new_tests=sorted(tests))
    return None


def _factual(change):
    if not change.old or not change.new or change.mode != change.old_mode:
        return False

    def other(data):
        node = yaml.compose(data, Loader=yaml.SafeLoader)
        if not isinstance(node, yaml.MappingNode):
            raise ValueError("expected a deliverable mapping")
        document = yaml.safe_load(data)
        if not isinstance(document, dict) or len(document) != len(node.value):
            raise ValueError("ambiguous deliverable mapping")
        return {k: v for k, v in document.items() if k not in {"needs", "code_paths"}}

    before, after = other(change.old), other(change.new)
    return bool(before.get("id") and before.get("name")) and before == after


def comparison(root, event, base, head):
    target = changeset.commit(root, base) if base and event in ("pull_request", "merge_group") else None
    common, current = changeset.revisions(root, event, target or base, head)
    return common, current, target


def evaluate(root: Path, base: str, head: str, changes: list[changeset.Change], *, target=None) -> dict:
    current = inventory(root, head)
    previous = inventory(root, base, initial_map=_read(root, head, MAP))
    reasons = set()
    checks = previous.checks + current.checks
    high = previous.high | current.high
    publishers = previous.publishers | current.publishers
    departures = previous.departures | current.departures
    candidate = _ordinary(changes, previous, current) if target == base else None
    new_tests = set(candidate["new_tests"]) if candidate else set()
    for change in changes:
        for path in {change.old_path, change.path} - {None}:
            owners = {tree.owners.get(path) or _owner(path, tree.roots) for tree in (previous, current)}
            name = PurePosixPath(path).name
            if _check_input(path, change, checks, new_test=path in new_tests):
                reasons.add((1, path, "check, evidence or configuration"))
            if (path in {structure.RECORD, MAP} or path in departures or name in _DEPENDENCY
                    or "engine" in name.lower() or name.endswith((".lock", ".lockb"))):
                reasons.add((2, path, "structure, departure or dependency record"))
            for owner in owners & publishers:
                reasons.add((2, path, f"{owner} publishes an interface"))
            if name == "ScopeOfWork.md":
                reasons.add((3, path, "scope, acceptance or verification"))
            for owner in owners & high:
                reasons.add((4, path, f"{owner} high consequence"))
            if path.startswith("execution/") and name == "deliverable.yaml":
                if not _factual(change):
                    reasons.add((5, path, "deliverable definition"))
            elif (path.startswith(("execution/", "docs/", ".github/", "workflows/", "_harness/"))
                  or name.endswith((".md", ".mdx", ".rst")) or name in {"LICENSE", "software-workflow.json"}):
                reasons.add((5, path, "governing document or workflow"))
    report = hygiene.inspect_changes(changes)
    for finding in report.review:
        reasons.add((1, finding.path, f"{finding.rule} at line {finding.line}"))
    return {"base": base, "head": head, "target": target, "tracked": len(current.owners),
            "owners": dict(Counter(current.owners.values())), "review_required": True,
            "ordinary_candidate": candidate if not reasons and not report.findings else None,
            "triggers": [{"trigger": n, "path": p, "reason": r} for n, p, r in sorted(reasons)]}


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--event", required=True)
    parser.add_argument("--base", default="")
    parser.add_argument("--head", required=True)
    args = parser.parse_args()
    root = Path(__file__).resolve().parents[2]
    try:
        base, head, target = comparison(root, args.event, args.base, args.head)
        report = evaluate(root, base, head, changeset.between(root, base, head), target=target)
    except (OSError, ValueError, KeyError, IndexError, TypeError, subprocess.CalledProcessError, yaml.YAMLError) as error:
        print(json.dumps({"error": str(error) if isinstance(error, ValueError) else type(error).__name__}))
        return 2
    print(json.dumps(report, sort_keys=True))
    return 0


if __name__ == "__main__":
    sys.exit(main())
