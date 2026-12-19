"""Check tests against the committed product changes."""
from __future__ import annotations

import argparse
from dataclasses import dataclass
import json
from pathlib import Path, PurePosixPath
import subprocess
import sys
from tempfile import TemporaryDirectory

from . import assurance_assets, assurance_rust, changeset, departures, hash_corpus, lineage, order, policy, structure
from .assurance_run import Commands, Suite, export
from .assurance_source import Source


@dataclass(frozen=True)
class Issue:
    kind: str
    site: str


def product_source(path, units, outside, *, unchanged_move=False, data=None, mode=None):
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
    if unit == "app" and member.suffix in {".icns", ".html"}:
        assurance_assets.verify(member, data, mode)
        return None
    if member.suffix in {".md", ".json", ".toml", ".lock", ".txt", ".png", ".svg", ".css"}:
        return None
    if member.name == ".gitignore":
        return None
    if relative.parts[0] == "tests" and (member.name == "SHA256SUMS" or member.suffix == ".hex"):
        return None
    if member.suffix == ".py" and unchanged_move:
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
    counts = {}
    repeated = source.defaults.keys() | set(source.defaults.values())
    for name in found:
        file = source.folder / name
        if file.is_symlink() or not file.is_file():
            raise ValueError(f"{source.path}: invalid coverage file")
        record = file.read_bytes()
        marker = source.marker(name).encode()
        hits = len(record) // len(marker) if not source.rust or int(name) in repeated else 1
        if not hits or record != marker * hits:
            raise ValueError(f"{source.path}: invalid coverage evidence or stale head")
        counts[int(name)] = hits
    for total, defaults in source.defaults.items():
        if counts.get(total, 0) <= counts.get(defaults, 0):
            found.discard(str(total))
    return [Issue(p.kind, f"{source.path}:{p.line} {p.label}") for name, p in expected.items() if name not in found]


def evaluate(suite, sources, mutation, results, *, selected=None):
    clean = suite.run("clean")
    issues = []
    if mutation:
        suite.prepare_mutations()
        for source in sources:
            file = suite.product.parent / source.path
            for control in source.controls:
                try:
                    if file.read_bytes() != source.data:
                        raise ValueError(f"{source.path}: source drift during baseline")
                    original = control.apply(source.data)
                    file.write_bytes(original)
                    if suite.run("control") != clean or file.read_bytes() != original:
                        raise ValueError(f"{source.path}:{control.line} changed {control.label or 'narrowing'} control")
                finally:
                    file.write_bytes(source.data)
    originals = {}
    try:
        for source in sources:
            file = suite.product.parent / source.path
            if file.read_bytes() != source.data:
                raise ValueError(f"{source.path}: source drift during baseline")
            source.folder.mkdir()
            originals[file] = source.data
            file.write_bytes(source.instrument())
        if suite.run("instrumented") != clean:
            raise ValueError("test population changed under instrumentation")
        for source in sources:
            issues.extend(coverage(source))
            file = suite.product.parent / source.path
            if file.read_bytes() != source.instrument():
                raise ValueError(f"{source.path}: source drift under instrumentation")
    finally:
        for file, original in originals.items():
            file.write_bytes(original)
    if mutation:
        for source in sources:
            file = suite.product.parent / source.path
            if not source.mutants:
                raise ValueError(f"{source.path}: no applicable mutation evidence")
            for index, mutant in enumerate(source.mutants):
                if selected is not None and (source.path, index) not in selected:
                    continue
                site = f"{source.path}:{mutant.line}:{mutant.column}"
                try:
                    changed = mutant.apply(source.data)
                    file.write_bytes(changed)
                    detected = suite.run("mutant", origin=source.path, interruption=mutant.interruption)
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


def assess(root, event, base, head, *, changes=None, assignment=None):
    base, head, target = policy.comparison(root, event, base, head)
    raw = None
    if changes is None:
        raw = changeset.between(root, base, head)
        changes = lineage.for_source_checks(root, base, head, raw)
    record = structure.source(root, head)
    parts, outside = structure.parse(record)
    rows = departures.parse(record)
    units = order.roots(parts, [r for r in rows.values() if r.state == "live"])
    planned = {p.path for p in parts.values() if p.planned}
    mutation = event not in ("pull_request", "merge_group")
    summary = dict(head=head, base=base, target=target, event=event, mode="coverage+mutation" if mutation else "coverage",
                   files=0, lines=0, branches=0, mutants=0, killed=0, interruptions=0, interrupted=0,
                   coverage={}, results=[], inherited=[], lineage=lineage.report(changes), ordinary_review_gate=None)
    with TemporaryDirectory(prefix="assurance-") as scratch:
        folder = Path(scratch).resolve() / "candidate"
        groups = {True: [], False: []}
        test_modules = {}
        for change in changes:
            # Why: Only the lineage reader pairs two different paths in this change list.
            moved = bool(change.old_path and change.old_path != change.path and change.old == change.new
                         and change.mode == change.old_mode and not change.added)
            unit = product_source(change.path, units, outside, unchanged_move=moved,
                                  data=change.new, mode=change.mode)
            if not unit:
                continue
            if change.mode not in {"100644", "100755"} or change.new is None or b"\0" in change.new:
                raise ValueError(f"invalid product source {change.path}")
            if not change.added:
                continue
            if change.path.endswith(".rs") and not change.path.endswith(("/lib.rs", "/main.rs", "/build.rs")):
                if unit not in test_modules:
                    test_modules[unit] = assurance_rust.test_modules(root, head, unit)
                if change.path in test_modules[unit]:
                    continue
            source = Source(change.path, change.new, change.added, folder / str(summary["files"]), head=head)
            if source.probes:
                groups[source.rust].append((unit, source))
                summary["files"] += 1
                summary["lines"] += len(source.lines)
        if not summary["files"]:
            return dict(summary, mode="not-applicable"), []
        product = export(root, head, folder, native_inputs=bool(groups[True]))
        commands = Commands()
        issues = []
        suites = []
        detached = {folder / path for (name, _), row in rows.items()
                    if name == "D-9" and row.state == "live" for path in row.paths}
        candidate = None
        for native, entries in groups.items():
            if not entries:
                continue
            for _, source in entries:
                if (folder / source.path).read_bytes() != source.data:
                    raise ValueError(f"{source.path}: wrong candidate bytes")
            suite = Suite(product, commands, native, {unit for unit, _ in entries}, planned, detached=detached,
                          changed_paths={change.path for change in changes if change.path})
            if native:
                commands.corpus = hash_corpus.prepare(root, head, suite.units, folder.parent)
            else:
                suite.types(entries)
                # Why: Type refinement can add or remove mutation sites.
                if (not mutation and raw and not groups[True]
                        and all(unit not in planned for unit, _ in entries)):
                    route = policy.evaluate(root, base, head, raw, target=target)["ordinary_candidate"]
                    measured = sorted(s.path for _, s in entries
                                      if s.probes and any(not m.interruption for m in s.mutants))
                    if route and measured == route["implementation"]:
                        candidate = route
                        mutation = True
                        summary["mode"] = "coverage+mutation"
            for _, source in entries:
                summary["branches"] += sum(p.kind == "branch" for p in source.probes)
                summary["coverage"][source.path] = {
                    "lines": sorted(source.lines),
                    "branches": [f"{p.line} {p.label}" for p in source.probes if p.kind == "branch"],
                }
                if mutation:
                    for index, mutant in enumerate(source.mutants):
                        if assignment is not None:
                            site = f"{source.path}:{mutant.line}:{mutant.column}"
                            if not assignment.assign(source.path, index, site, mutant.description(source.data),
                                                     mutant.interruption):
                                continue
                        summary["interruptions" if mutant.interruption else "mutants"] += 1
            suites.append((suite, [s for _, s in entries]))
        selected = assignment.selected if assignment is not None else None
        for suite, sources in suites:
            issues.extend(evaluate(suite, sources, mutation, summary["results"], selected=selected))
            summary["inherited"].extend(" ".join(key) for key in sorted(suite.excluded))
        if len(summary["results"]) != summary["mutants"] + summary["interruptions"]:
            raise ValueError("incomplete mutation results")
        summary["killed"] = sum(r["outcome"] == "killed" for r in summary["results"])
        summary["interrupted"] = sum(r["outcome"] == "interrupted" for r in summary["results"])
        if (candidate and not issues and summary["mutants"] == summary["killed"] > 0
                and summary["interruptions"] == summary["interrupted"]):
            summary["ordinary_review_gate"] = candidate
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
    parser.add_argument("--part", help="Hosted assignment. Omit to run the entire comparison.")
    args = parser.parse_args()
    try:
        assignment = None
        if args.part is not None:
            from tools.software_workflow.assurance_outputs import Assignment
            assignment = Assignment(args.event, args.part)
        summary, issues = assess(Path(__file__).resolve().parents[2], args.event, args.base, args.head,
                                 assignment=assignment)
        if assignment is not None:
            summary.update(part=args.part, total_sites=assignment.total)
        print(json.dumps(dict(summary, failures=len(issues)), sort_keys=True), flush=True)
        require_success(issues)
        if assignment is not None:
            assignment.publish(summary)
    except (ValueError, OSError, KeyError, IndexError, subprocess.SubprocessError) as exc:
        sys.exit(f"assurance failed: {exc}")


if __name__ == "__main__":
    main()
