"""Identify unchanged lines carried by an exact historical source relocation."""
from __future__ import annotations

from collections import defaultdict
from dataclasses import replace
from pathlib import Path, PurePosixPath
import subprocess

from . import changeset, structure
from .changeset import Change

BASELINE = "a47e75ffc95ea9b33458f3a2d47c8d9e4ffa95e1"
_SEED = "17a512f77c61319cc9ba611a4dcde509c9678da4"
_PLACEHOLDERS = {"src/lib.rs": b"", "index.ts": b"export {};\n"}
_SOURCE = {".rs", ".py", ".pyi", ".ts", ".tsx", ".mts", ".cts", ".js", ".jsx", ".mjs", ".cjs"}
_REGULAR = {"100644", "100755"}


def _tree(root: Path, revision: str) -> dict[str, tuple[str, str]]:
    files = {}
    for record in changeset.git(root, "ls-tree", "-r", "-z", revision).split(b"\0"):
        if record:
            header, path = record.decode().split("\t", 1)
            mode, _, oid = header.split()
            files[path] = mode, oid
    return files


def _ancestor(root: Path, earlier: str, later: str) -> bool:
    try:
        changeset.git(root, "merge-base", "--is-ancestor", earlier, later)
    except subprocess.CalledProcessError as error:
        if error.returncode != 1:
            raise
        return False
    return True


def _exclude_changed(root, start, base, entries, *, placeholders=False):
    if not entries or start == base:
        return
    scans = [("--diff-merges=separate",)]
    if placeholders:
        # Why: An older parent can lack a seed inherited unchanged from another parent.
        scans = [("--diff-merges=separate", "--diff-filter=a"),
                 ("--diff-merges=combined", "--diff-filter=A")]
    for options in scans:
        changed = changeset.git(root, "--literal-pathspecs", "log", "--full-history", "--root",
                                *options, "--no-renames", "--format=", "--name-only", "-z",
                                f"{start}..{base}", "--", *sorted(entries))
        for path in changed.decode().split("\0"):
            entries.pop(path, None)
        if not entries:
            break


def _planned_seeds(root, base, before):
    if not _ancestor(root, _SEED, base):
        return {}
    original = _tree(root, _SEED)

    initial, _ = structure.parse(structure.source(root, _SEED))
    parts, _ = structure.parse(structure.source(root, base))
    expected = {name: ("100644", changeset.git(root, "hash-object", "--stdin", data=content).decode().strip())
                for name, content in _PLACEHOLDERS.items()}
    entries = {}
    for name, part in parts.items():
        if not part.planned or name not in initial or initial[name].path != part.path:
            continue
        for filename, entry in expected.items():
            path = f"product/{part.path}/{filename}"
            if original.get(path) == before.get(path) == entry:
                entries[path] = entry
    _exclude_changed(root, _SEED, base, entries, placeholders=True)
    return entries


def _seed_removals(root, parents, snapshots, seeds):
    removals = defaultdict(list)
    for rev, prior in parents.items():
        if len(prior) != 1:
            continue
        old, new = snapshots[prior[0]], snapshots[rev]
        removed = {p for p, entry in seeds.items() if old.get(p) == entry and p not in new}
        if removed:
            changed = changeset.git(root, "diff", "--no-renames", "--name-only", "-z",
                                    "--ignore-submodules=none", prior[0], rev, "--")
            if set(changed.decode().split("\0")[:-1]) == removed:
                for path in removed:
                    removals[path].append(rev)
    return {path: events[0] for path, events in removals.items() if len(events) == 1}


def _history(root, base, head, sources, destinations):
    changeset.git(root, "merge-base", "--is-ancestor", BASELINE, base)
    if not _ancestor(root, base, head):
        return {}, {}
    frozen = _tree(root, BASELINE)
    before = _tree(root, base)
    eligible = {path: before[path] for path in sources if before[path] == frozen.get(path)}
    if not eligible:
        return {}, {}
    _exclude_changed(root, BASELINE, base, eligible)
    if not eligible:
        return {}, {}
    seeds = _planned_seeds(root, base, before) if destinations & before.keys() else {}
    destinations -= before.keys() - seeds.keys()
    paths = eligible.keys() | destinations | seeds.keys()
    wanted = {oid for _, oid in eligible.values()}
    commits = changeset.git(root, "rev-list", "--parents", "--topo-order", f"{base}..{head}")
    parents = {rev: prior for rev, *prior in (line.split() for line in commits.decode().splitlines())}
    boundary = {p for prev in parents.values() for p in prev} - parents.keys()
    if any(not prior for prior in parents.values()):
        return {}, {}
    for parent in boundary:
        if not _ancestor(root, BASELINE, parent):
            return {}, {}
    snapshots = {}
    for rev in parents.keys() | boundary | {base}:
        tree = before if rev == base else _tree(root, rev)
        snapshots[rev] = {path: entry for path, entry in tree.items() if path in paths or entry[1] in wanted}

    removals = _seed_removals(root, parents, snapshots, seeds)
    moves = {}
    for rev, prior in parents.items():
        if len(prior) != 1:
            continue
        old, new = snapshots[prior[0]], snapshots[rev]
        gone, added = defaultdict(list), defaultdict(list)
        for path in old.keys() - new.keys():
            gone[old[path][1]].append(path)
        for path in new.keys() - old.keys():
            added[new[path][1]].append(path)
        for oid in gone.keys() & added.keys():
            if len(gone[oid]) != 1 or len(added[oid]) != 1:
                continue
            source, destination = gone[oid][0], added[oid][0]
            if (eligible.get(source) == old[source] == new[destination] and destination in destinations
                    and PurePosixPath(source).suffix == PurePosixPath(destination).suffix):
                moves.setdefault((source, destination), []).append(rev)

    def continuous(source, destination, move):
        entry = eligible[source]
        seed = seeds.get(destination)
        if seed and (destination not in removals or not _ancestor(root, _SEED, removals[destination])):
            return False
        inherited = set()
        for parent in boundary:
            snapshot = snapshots[parent]
            if snapshot.get(source) != entry:
                return False
            if destination in snapshot:
                if snapshot[destination] != seed:
                    return False
                inherited.add(parent)
            elif seed and _ancestor(root, _SEED, parent):
                return False
        cleared, moved = set(), set()
        for rev in reversed(parents):
            tree = snapshots[rev]
            if inherited.intersection(parents[rev]):
                inherited.add(rev)
            if rev == removals.get(destination) or cleared.intersection(parents[rev]):
                cleared.add(rev)
            if rev == move or moved.intersection(parents[rev]):
                if seed and rev not in cleared:
                    return False
                moved.add(rev)
                if source in tree or destination not in tree or tree[destination][0] != entry[0]:
                    return False
            else:
                expected = seed if rev in inherited and rev not in cleared else None
                if tree.get(source) != entry or tree.get(destination) != expected:
                    return False
        return head in moved

    matches = {dest: src for (src, dest), events in moves.items()
               if len(events) == 1 and continuous(src, dest, events[0])}
    return matches, snapshots


def for_source_checks(root: Path, base: str, head: str, changes: list[Change]) -> list[Change]:
    """Compare only proven relocations to their old bytes. Preserve every raw path."""
    sources = {c.old_path: c for c in changes if c.path is None and c.old_mode in _REGULAR
               and c.old is not None and b"\0" not in c.old
               and c.old_path.startswith(("core/", "apps/")) and PurePosixPath(c.old_path).suffix in _SOURCE}
    destinations = {c.path for c in changes if c.mode in _REGULAR
                    and (c.old_path is None or (c.old_mode == "100644" and c.old in _PLACEHOLDERS.values()))
                    and c.new is not None and b"\0" not in c.new
                    and c.path.startswith("product/") and PurePosixPath(c.path).suffix in _SOURCE}
    if not sources or not destinations:
        return changes
    if changeset.git(root, "rev-parse", "--is-shallow-repository").strip() != b"false":
        raise ValueError("complete history required for historical source attribution")
    base, head = changeset.commit(root, base), changeset.commit(root, head)
    matches, trees = _history(root, base, head, sources, destinations)
    result = []
    for change in changes:
        if source := matches.get(change.path):
            prior = sources[source]
            added, _ = changeset._line_changes(root, trees[base][source][1], trees[head][change.path][1], change.new)
            change = replace(change, old_path=source, old_mode=prior.old_mode, old=prior.old, added=added)
        result.append(change)
    return result


def report(changes: list[Change]) -> dict:
    moves = [{"source": c.old_path, "destination": c.path, "changed_lines": len(c.added)}
             for c in changes if c.path and c.old_path and c.path != c.old_path]
    return {"baseline": BASELINE, "count": len(moves), "moves": moves}
