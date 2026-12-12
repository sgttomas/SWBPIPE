"""Identify unchanged lines carried by an exact historical source relocation."""
from __future__ import annotations

from collections import defaultdict
from dataclasses import replace
from pathlib import Path, PurePosixPath

from . import changeset
from .changeset import Change

BASELINE = "a47e75ffc95ea9b33458f3a2d47c8d9e4ffa95e1"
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


def _history(root, base, head, sources, destinations):
    if changeset.git(root, "rev-parse", "--is-shallow-repository").strip() != b"false":
        raise ValueError("complete history required for historical source attribution")
    changeset.git(root, "merge-base", "--is-ancestor", BASELINE, base)
    changeset.git(root, "merge-base", "--is-ancestor", base, head)
    frozen = _tree(root, BASELINE)
    before = _tree(root, base)
    eligible = {path: before[path] for path in sources if before[path] == frozen.get(path)}
    if not eligible:
        return {}, {}
    paths = eligible.keys() | destinations
    wanted = set(eligible.values())
    commits = changeset.git(root, "rev-list", "--parents", "--topo-order", f"{base}..{head}")
    parents = {rev: prior for rev, *prior in (line.split() for line in commits.decode().splitlines())}
    snapshots = {}
    for rev in parents.keys() | {p for prev in parents.values() for p in prev} | {base}:
        tree = before if rev == base else _tree(root, rev)
        snapshots[rev] = {path: entry for path, entry in tree.items() if path in paths or entry in wanted}

    moves = {}
    for rev, prior in parents.items():
        if len(prior) != 1:
            continue
        old, new = snapshots[prior[0]], snapshots[rev]
        gone, added = defaultdict(list), defaultdict(list)
        for path in old.keys() - new.keys():
            gone[old[path]].append(path)
        for path in new.keys() - old.keys():
            added[new[path]].append(path)
        for entry in gone.keys() & added.keys():
            if len(gone[entry]) != 1 or len(added[entry]) != 1:
                continue
            source, destination = gone[entry][0], added[entry][0]
            if (eligible.get(source) == entry and destination in destinations
                    and PurePosixPath(source).suffix == PurePosixPath(destination).suffix):
                moves.setdefault((source, destination), []).append(rev)

    def continuous(source, destination, move):
        entry = eligible[source]
        for rev, prior in parents.items():
            tree = snapshots[rev]
            was_moved = any(destination in snapshots[p] for p in prior)
            if rev == move or was_moved:
                if source in tree or destination not in tree or tree[destination][0] != entry[0]:
                    return False
            elif tree.get(source) != entry or destination in tree:
                return False
        return True

    matches = {dest: src for (src, dest), events in moves.items()
               if len(events) == 1 and continuous(src, dest, events[0])}
    return matches, snapshots


def for_source_checks(root: Path, base: str, head: str, changes: list[Change]) -> list[Change]:
    """Compare only proven relocations to their old bytes. Preserve every raw path."""
    sources = {c.old_path: c for c in changes if c.path is None and c.old_mode in _REGULAR
               and c.old_path.startswith(("core/", "apps/")) and PurePosixPath(c.old_path).suffix in _SOURCE}
    destinations = {c.path for c in changes if c.old_path is None and c.mode in _REGULAR
                    and c.path.startswith("product/") and PurePosixPath(c.path).suffix in _SOURCE}
    if not sources or not destinations:
        return changes
    matches, trees = _history(root, base, head, sources, destinations)
    result = []
    for change in changes:
        if source := matches.get(change.path):
            prior = sources[source]
            added = changeset._added(root, trees[base][source][1], trees[head][change.path][1], change.new)
            change = replace(change, old_path=source, old_mode=prior.old_mode, old=prior.old, added=added)
        result.append(change)
    return result


def report(changes: list[Change]) -> dict:
    moves = [{"source": c.old_path, "destination": c.path, "changed_lines": len(c.added)}
             for c in changes if c.path and c.old_path and c.path != c.old_path]
    return {"baseline": BASELINE, "count": len(moves), "moves": moves}
