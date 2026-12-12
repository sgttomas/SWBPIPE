"""Check tests against the committed product changes."""
from __future__ import annotations

import argparse
from dataclasses import dataclass
import json
from pathlib import Path, PurePosixPath
import subprocess
import sys
from tempfile import TemporaryDirectory

from . import changeset, departures, lineage, order, structure
from .assurance_run import Commands, Suite, export
from .assurance_source import Source


@dataclass(frozen=True)
class Issue:
    kind: str
    site: str


def product_source(path, units, outside):
    if not path or not path.startswith("product/"):
        return None
    member = PurePosixPath(path.removeprefix("product/"))
    owners = [unit for unit in units if member.is_relative_to(unit)]
    if not owners:
        if any(member.is_relative_to(p) for p in outside) or member.as_posix() in {
            "Cargo.lock", "Cargo.toml", "package.json", "package-lock.json", "tsconfig.json"
        }:
            return None
        raise ValueError(f"unassigned product change {path}")
    if len(owners) != 1:
        raise ValueError(f"ambiguous product change {path}")
    unit, = owners
    relative = member.relative_to(unit)
    if member.suffix in {".md", ".json", ".toml", ".lock", ".txt", ".png", ".svg", ".css"}:
        return None
    if member.suffix == ".rs":
        if relative.parts[0] == "tests":
            return None
    elif member.suffix in {".ts", ".tsx", ".mts", ".cts", ".js", ".jsx", ".mjs", ".cjs"}:
        name = member.stem
        if ("test" in relative.parts[:-1] or name == "test" or name.startswith("test-")
                or name.endswith((".test", "-test", "_test"))):
            return None
    else:
        raise ValueError(f"unrecognized product source {path}")
    return unit


def coverage(source):
    expected = {str(p.key): p for p in source.probes}
    if not source.folder.is_dir() or source.folder.is_symlink():
        raise ValueError(f"{source.path}: missing coverage report")
    found = {p.name for p in source.folder.iterdir()}
    if not expected or not found or found - expected.keys():
        raise ValueError(f"{source.path}: missing, empty or unexpected coverage evidence")
    for name in found:
        file = source.folder / name
        if file.is_symlink() or file.read_bytes() != source.marker(name).encode():
            raise ValueError(f"{source.path}: invalid coverage evidence or stale head")
    return [Issue(p.kind, f"{source.path}:{p.line} {p.label}") for name, p in expected.items() if name not in found]


def evaluate(suite, sources, mutation, results):
    clean = suite.run("clean")
    for source in sources:
        file = suite.product.parent / source.path
        if file.read_bytes() != source.data:
            raise ValueError(f"{source.path}: source drift during baseline")
        source.folder.mkdir()
        file.write_bytes(source.instrument())
    if suite.run("instrumented") != clean:
        raise ValueError("test population changed under instrumentation")
    issues = []
    for source in sources:
        issues.extend(coverage(source))
        file = suite.product.parent / source.path
        if file.read_bytes() != source.instrument():
            raise ValueError(f"{source.path}: source drift under instrumentation")
        file.write_bytes(source.data)
    if mutation:
        for source in sources:
            file = suite.product.parent / source.path
            if not source.mutants:
                raise ValueError(f"{source.path}: no applicable mutation evidence")
            for mutant in source.mutants:
                site = f"{source.path}:{mutant.line}:{mutant.column}"
                changed = mutant.apply(source.data)
                file.write_bytes(changed)
                try:
                    detected = suite.run("mutant")
                    if file.read_bytes() != changed:
                        raise ValueError("source drift under mutation")
                    if not isinstance(detected, bool):
                        raise ValueError("missing mutation verdict")
                    outcome = "interrupted" if mutant.interruption else "killed"
                    if not detected:
                        outcome = "interruption-survivor" if mutant.interruption else "survivor"
                        issues.append(Issue(outcome, site))
                    results.append(dict(site=site, change=mutant.description(source.data), outcome=outcome))
                except ValueError as exc:
                    raise ValueError(f"{site}: {exc}") from exc
                finally:
                    file.write_bytes(source.data)
    return issues


def require_success(issues):
    if issues:
        raise ValueError("\n".join(f"{i.kind}: {i.site}" for i in issues))


def assess(root, event, base, head, *, changes=None):
    base, head = changeset.revisions(root, event, base, head)
    if changes is None:
        changes = lineage.for_source_checks(root, base, head, changeset.between(root, base, head))
    record = structure.source(root, head)
    parts, outside = structure.parse(record)
    units = order.roots(parts, [r for r in departures.parse(record).values() if r.state == "live"])
    planned = {p.path for p in parts.values() if p.planned}
    mutation = event not in ("pull_request", "merge_group")
    summary = dict(head=head, base=base, event=event, mode="coverage+mutation" if mutation else "coverage",
                   files=0, lines=0, branches=0, mutants=0, killed=0, interruptions=0, interrupted=0,
                   coverage={}, results=[], lineage=lineage.report(changes))
    with TemporaryDirectory(prefix="assurance-") as scratch:
        folder = Path(scratch).resolve()
        groups = {True: [], False: []}
        for change in changes:
            unit = product_source(change.path, units, outside)
            if not unit:
                continue
            if change.mode not in {"100644", "100755"} or change.new is None or b"\0" in change.new:
                raise ValueError(f"invalid product source {change.path}")
            if not change.added:
                continue
            source = Source(change.path, change.new, change.added, folder / str(summary["files"]), head=head)
            if source.probes:
                groups[source.rust].append((unit, source))
                summary["files"] += 1
                summary["lines"] += len(source.lines)
                summary["branches"] += sum(p.kind == "branch" for p in source.probes)
                summary["coverage"][source.path] = {
                    "lines": sorted(source.lines),
                    "branches": [f"{p.line} {p.label}" for p in source.probes if p.kind == "branch"],
                }
                if mutation:
                    for mutant in source.mutants:
                        summary["interruptions" if mutant.interruption else "mutants"] += 1
        if not summary["files"]:
            return dict(summary, mode="not-applicable"), []
        product = export(root, head, folder)
        commands = Commands()
        issues = []
        for native, entries in groups.items():
            if not entries:
                continue
            for _, source in entries:
                if (folder / source.path).read_bytes() != source.data:
                    raise ValueError(f"{source.path}: wrong candidate bytes")
            suite = Suite(product, commands, native, {unit for unit, _ in entries}, planned)
            issues.extend(evaluate(suite, [s for _, s in entries], mutation, summary["results"]))
        if len(summary["results"]) != summary["mutants"] + summary["interruptions"]:
            raise ValueError("incomplete mutation results")
        summary["killed"] = sum(r["outcome"] == "killed" for r in summary["results"])
        summary["interrupted"] = sum(r["outcome"] == "interrupted" for r in summary["results"])
        return summary, issues


def run(root, event, base, head, *, changes=None):
    summary, issues = assess(root, event, base, head, changes=changes)
    require_success(issues)
    return summary


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--event", default="local")
    parser.add_argument("--base", default="")
    parser.add_argument("--head", default="HEAD")
    args = parser.parse_args()
    try:
        summary, issues = assess(Path(__file__).resolve().parents[2], **vars(args))
        print(json.dumps(dict(summary, failures=len(issues)), sort_keys=True), flush=True)
        require_success(issues)
    except (ValueError, OSError, KeyError, IndexError, subprocess.SubprocessError) as exc:
        sys.exit(f"assurance failed: {exc}")


if __name__ == "__main__":
    main()
