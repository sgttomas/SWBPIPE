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
        components = path.split("/")
        options = ["/".join(components[:n]) + "/" for n in range(1, len(components))]
        owner = next((roots[p] for p in [path, *reversed(options)] if p in roots), None)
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
    return Inventory(owners, high, publishers, sensitive, checks)


_DEPENDENCY = {"Cargo.toml", "Cargo.lock", "package.json", "package-lock.json", "pnpm-lock.yaml",
               "yarn.lock", ".gitmodules", "rust-toolchain.toml"}
_CHECK = re.compile(r"(^|[/_.-])(tests?|specs?|fixtures?|goldens?|snapshots?|expected|checks?|"
                    r"benchmarks?|generated|mocks?|assertions?|examples?|lint|coverage)([/_.-]|$)", re.I)
_INLINE = re.compile(rb"\b(?:test|tests|cfg_attr|assert\w*|expect|describe|it|suite|proptest|quickcheck)\b")
_CONFIG = re.compile(r"eslint|clippy|rustfmt|tsconfig|prettier|ruff|pytest|vitest|jest|pyproject|"
                     r"mypy|editorconfig|pre-commit|nycrc|codecov|mutants|^build\.rs$", re.I)


def _check_input(path, change, snapshot):
    name = PurePosixPath(path).name
    return (path.startswith(("product/checks/", "product/reference/", "product/runner/", "tools/",
                             "tests/", "validation/", "fixtures/", "examples/", "schemas/", "provenance/",
                             ".github/", "_harness/", "workflows/"))
            or name in _DEPENDENCY | {"software-workflow.json", ".gitignore", ".gitattributes",
                                     "requirements-dev.txt", selection.DECLARATION}
            or any(path in c.argv or c.matches(path) for c in snapshot.checks)
            or _CHECK.search(path) or _CONFIG.search(name)
            or any(_INLINE.search(blob) for blob in (change.old, change.new)
                   if blob and name.endswith((".rs", ".ts", ".tsx", ".js", ".mjs", ".py"))))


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


def evaluate(root: Path, base: str, head: str, changes: list[changeset.Change]) -> dict:
    current = inventory(root, head)
    previous = inventory(root, base, initial_map=_read(root, head, MAP))
    reasons = set()
    for change in changes:
        for path, snapshot in ((change.old_path, previous), (change.path, current)):
            if path is None:
                continue
            owner = snapshot.owners[path]
            name = PurePosixPath(path).name
            if _check_input(path, change, snapshot):
                reasons.add((1, path, "check, evidence or configuration"))
            if (path in {structure.RECORD, MAP} or path in snapshot.departures or name in _DEPENDENCY
                    or "engine" in name.lower() or name.endswith((".lock", ".lockb"))):
                reasons.add((2, path, "structure, departure or dependency record"))
            if owner in snapshot.publishers:
                reasons.add((2, path, f"{owner} publishes an interface"))
            if name == "ScopeOfWork.md":
                reasons.add((3, path, "scope, acceptance or verification"))
            if owner in snapshot.high:
                reasons.add((4, path, f"{owner} high consequence"))
            if path.startswith("execution/") and name == "deliverable.yaml":
                if not _factual(change):
                    reasons.add((5, path, "deliverable definition"))
            elif (path.startswith(("execution/", "docs/", ".github/", "workflows/", "_harness/"))
                  or name.endswith((".md", ".mdx", ".rst")) or name in {"LICENSE", "software-workflow.json"}):
                reasons.add((5, path, "governing document or workflow"))
    for finding in hygiene.inspect_changes(changes).review:
        reasons.add((1, finding.path, f"{finding.rule} at line {finding.line}"))
    return {"base": base, "head": head, "tracked": len(current.owners),
            "owners": dict(Counter(current.owners.values())), "review_required": True,
            "triggers": [{"trigger": n, "path": p, "reason": r} for n, p, r in sorted(reasons)]}


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--event", required=True)
    parser.add_argument("--base", default="")
    parser.add_argument("--head", required=True)
    args = parser.parse_args()
    root = Path(__file__).resolve().parents[2]
    try:
        base, head = changeset.revisions(root, args.event, args.base, args.head)
        report = evaluate(root, base, head, changeset.between(root, base, head))
    except (OSError, ValueError, KeyError, IndexError, TypeError, subprocess.CalledProcessError, yaml.YAMLError) as error:
        print(json.dumps({"error": str(error) if isinstance(error, ValueError) else type(error).__name__}))
        return 2
    print(json.dumps(report, sort_keys=True))
    return 0


if __name__ == "__main__":
    sys.exit(main())
