"""Read the exact committed inputs to the change checks, including removed paths."""
from __future__ import annotations

from collections import Counter
from dataclasses import dataclass
from functools import lru_cache
import os
from pathlib import Path
import re
import subprocess


@dataclass(frozen=True)
class Change:
    old_path: str | None
    path: str | None
    old: bytes | None
    new: bytes | None
    added: frozenset[int]
    old_mode: str = "000000"
    mode: str = "000000"


def git(root: Path, *args: str, data: bytes | None = None) -> bytes:
    env = dict(os.environ, GIT_GRAFT_FILE=os.devnull)
    for name in ("GIT_DIR", "GIT_COMMON_DIR", "GIT_WORK_TREE", "GIT_INDEX_FILE", "GIT_DIFF_OPTS",
                 "GIT_OBJECT_DIRECTORY", "GIT_ALTERNATE_OBJECT_DIRECTORIES", "GIT_SHALLOW_FILE"):
        env.pop(name, None)
    command = ["git", "--no-replace-objects", "-c", "advice.graftFileDeprecated=false", *args]
    return subprocess.run(
        command, cwd=root, input=data, env=env, stdout=subprocess.PIPE, check=True
    ).stdout


def commit(root: Path, revision: str) -> str:
    if not revision or not revision.strip("0"):
        raise ValueError("expected a nonzero commit revision")
    oid = git(root, "rev-parse", "--verify", "--end-of-options", revision + "^{commit}").decode("ascii").strip()
    if not re.fullmatch(r"(?:[0-9a-f]{40}|[0-9a-f]{64})", oid):
        raise ValueError("expected a single commit object ID")
    return oid


def revisions(root: Path, event: str, base: str, head: str) -> tuple[str, str]:
    """Resolve once. Never measure a working tree against a different candidate."""
    if not head:
        raise ValueError("head is required")
    current = commit(root, head)
    if current != commit(root, "HEAD"):
        raise ValueError("requested head is not checked out")
    if event in ("pull_request", "merge_group"):
        if not base:
            raise ValueError("candidate base is required")
        if git(root, "rev-parse", "--is-shallow-repository").strip() != b"false":
            raise ValueError("a shallow repository cannot prove the merge base")
        common = git(root, "merge-base", "--all", commit(root, base), current).decode("ascii").splitlines()
        if len(common) != 1:
            raise ValueError("a unique merge base is required")
        return common[0], current
    if event not in ("local", "push", "schedule", "workflow_dispatch"):
        raise ValueError(f"unknown event: {event}")
    if not base and event in ("local", "push"):
        raise ValueError(f"{event} comparison requires a base")
    return commit(root, base or current + "^1"), current


_OID = re.compile(r"[0-9a-f]{40}(?:[0-9a-f]{24})?")


@dataclass(frozen=True)
class Step:
    """How one path differs between a parent and its commit: added, deleted, modified or of another type."""
    old_mode: str
    mode: str
    old: str
    new: str
    status: str


@dataclass(frozen=True)
class History:
    """Every commit after a base, and what each differs in from each of its parents."""
    parents: dict[str, list[str]]
    steps: dict[tuple[str, str], dict[str, Step]]
    present: frozenset[str]
    deleted: dict[str, list[tuple[str, str]]]


@lru_cache(maxsize=None)
def history(root: Path, base: str, head: str) -> History:
    """Read all of it at once. git log leaves out what a merge changes, and --follow depends on the version of Git."""
    if not (_OID.fullmatch(base) and _OID.fullmatch(head)):
        raise ValueError("expected a commit object ID")
    log = git(root, "log", "--boundary", "--format=%m %H %T %P", f"{base}..{head}").decode("ascii").splitlines()
    trees = {oid: tree for _, oid, tree, *_ in map(str.split, log)}
    parents = {line.split()[1]: line.split()[3:] for line in log if line[0] != "-"}
    pairs = {f"{trees[p]} {trees[oid]}": {} for oid, before in parents.items() for p in before}
    raw = git(root, "diff-tree", "--stdin", "-r", "-z", "--raw", "--no-abbrev", "--no-renames",
              data="".join(pair + "\n" for pair in pairs).encode("ascii")).decode("utf-8").split("\0")
    for lead, name in zip(raw[::2], raw[1::2]):
        # Why: A pair of equal trees leaves only its header, so several can stand before one row.
        *headers, row = lead.split("\n")
        if headers:
            rows = pairs[headers[-1]]
        rows[name] = Step(*row.removeprefix(":").split())
    steps = {(p, oid): pairs[f"{trees[p]} {trees[oid]}"] for oid, before in parents.items() for p in before}
    deleted = {}
    for edge, rows in steps.items():
        for name, step in rows.items():
            if step.status == "D":
                deleted.setdefault(name, []).append(edge)
    present = git(root, "ls-tree", "-rz", "--name-only", "--full-tree", head).decode("utf-8").split("\0")[:-1]
    return History(parents, steps, frozenset(present), deleted)


def status(rows: dict[str, Step], path: str) -> str:
    return rows[path].status if path in rows else ""


@lru_cache(maxsize=None)
def _sources(root: Path, before: str, after: str) -> dict[str, str]:
    # Why: A copy also carries a name on, and the default limit would skip the search in a large commit.
    fields = git(root, "diff-tree", "-r", "-z", "--find-copies-harder", "-l0", "--diff-filter=RC", "--name-status",
                 "--no-ext-diff", "--no-textconv", before, after).decode("utf-8").split("\0")[:-1]
    return dict(zip(fields[2::3], fields[1::3], strict=True))


@lru_cache(maxsize=None)
def _alike(root: Path, one: str, two: str) -> bool:
    # Why: This is Git's own measure for a move. The lines both have make up at least half of the larger file.
    if one == two:
        return True
    texts = [Counter(text.splitlines(keepends=True)) for text in _blobs(root, {one, two}).values()]
    shared, *sizes = (sum(len(line) * n for line, n in lines.items()) for lines in (texts[0] & texts[1], *texts))
    return 2 * shared >= max(sizes)


def earlier_names(root: Path, base: str, head: str, path: str) -> set[str]:
    """Give every earlier name, from base on, of the file at path, through moves and copies on every line of history.

    Base and head are commit ids. A path deleted and added again is another file, unless it is still half alike.
    A path absent at head has no names.
    """
    past = history(root, base, head)
    names, seen, ahead = set(), set(), [(head, path)] if path in past.present else []
    while ahead:
        at = ahead.pop()
        if at in seen or at[0] not in past.parents:
            continue
        seen.add(at)
        oid, name = at
        edges = {p: past.steps[p, oid] for p in past.parents[oid]}
        held = [p for p in edges if status(edges[p], name) != "A"]
        ahead.extend((p, name) for p in held)
        if not edges or not all(name in edges[p] for p in held):
            continue
        # Why: Every parent differs here, so the file can have come from another name, over the one that was there.
        found = [(p, _sources(root, p, oid).get(name)) for p in edges if p not in held]
        new = next(iter(edges.values()))[name].new
        for p in held:
            gone = {other: step.old for other, step in edges[p].items() if step.status == "D"}
            if gone and not _alike(root, edges[p][name].old, new):
                found.extend((p, other) for other, old in gone.items() if _alike(root, old, new))
        names.update(source for _, source in found if source)
        ahead.extend((p, source) for p, source in found if source)
        ahead.extend((p, name) for p, after in past.deleted.get(name, ()) if _alike(root, past.steps[p, after][name].old, new))
    return names


def came_back(root: Path, base: str, head: str, path: str, since: str) -> bool:
    """Tell whether, after a commit that had path, any line of history lost it and a later commit or merge had it again."""
    later = set(git(root, "rev-list", "--ancestry-path", f"{since}..{head}").decode("ascii").split())
    return any(before in later and status(rows, path) == "A" for (before, _), rows in history(root, base, head).steps.items())


def _blobs(root: Path, ids: set[str]) -> dict[str, bytes]:
    if not ids:
        return {}
    names = sorted(ids)
    raw = git(root, "cat-file", "--batch", data=("\n".join(names) + "\n").encode("ascii"))
    blobs = {}
    pos = 0
    for oid in names:
        end = raw.index(b"\n", pos)
        header = raw[pos:end].decode("ascii").split()
        if len(header) != 3:
            raise ValueError(f"missing Git blob {oid}")
        name, kind, size = header
        stop = end + 1 + int(size)
        if name != oid or kind != "blob" or raw[stop:stop + 1] != b"\n":
            raise ValueError(f"expected complete Git blob {oid}")
        blobs[oid] = raw[end + 1:stop]
        pos = stop + 1
    if pos != len(raw):
        raise ValueError("unexpected Git batch output")
    return blobs


_HUNK = re.compile(rb"^@@ -[0-9]+(?:,[0-9]+)? \+([0-9]+)(?:,([0-9]+))? @@", re.MULTILINE)


def _line_changes(root: Path, before: str, after: str, new: bytes | None) -> frozenset[int]:
    if not new or before == after or b"\0" in new:
        return frozenset()
    if not before.strip("0"):
        return frozenset(range(1, new.count(b"\n") + 1 + int(not new.endswith(b"\n"))))
    patch = git(root, "diff", "--text", "--no-ext-diff", "--no-textconv", "--no-color",
                "--no-indent-heuristic", "--unified=0", "--inter-hunk-context=0", "--diff-algorithm=myers", before, after, "--")
    hunks = _HUNK.findall(patch)
    if not hunks:
        raise ValueError("missing line diff for changed text")
    return frozenset(n for start, count in hunks
                     for n in range(int(start), int(start) + int(count or b"1")))


def between(root: Path, base: str, head: str) -> list[Change]:
    """Keep both paths of every move. A new destination receives all its lines."""
    base, head = commit(root, base), commit(root, head)
    raw = git(root, "diff", "--raw", "--no-abbrev", "--no-renames", "--no-ext-diff",
              "--no-textconv", "--ignore-submodules=none", "-z", base, head, "--")
    *fields, end = raw.split(b"\0")
    if end or len(fields) % 2:
        raise ValueError("incomplete Git change list")
    entries = []
    ids = set()
    for header, name in zip(fields[::2], fields[1::2], strict=True):
        old_mode, mode, before, after, status = header.decode("ascii").removeprefix(":").split()
        path = name.decode("utf-8")
        if (not path or status not in {"A", "D", "M", "T"}
                or {mode, old_mode} - {"000000", "100644", "100755", "120000"}):
            raise ValueError(f"unsupported change at {path!r}")
        ids.update(oid for oid in (before, after) if oid.strip("0"))
        entries.append((path, old_mode, mode, before, after))
    blobs = _blobs(root, ids)
    changes = []
    for path, old_mode, mode, before, after in sorted(entries):
        old, new = blobs.get(before), blobs.get(after)
        source = before if old_mode[:2] == mode[:2] and old and b"\0" not in old else "0"
        added = _line_changes(root, source, after, new)
        changes.append(Change(path if before in blobs else None, path if after in blobs else None,
                              old, new, added, old_mode, mode))
    return changes


def diff(root: Path, event: str, base: str, head: str) -> list[Change]:
    return between(root, *revisions(root, event, base, head))
