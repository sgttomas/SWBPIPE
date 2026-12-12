"""Read the exact committed inputs to the change checks, including removed paths."""
from __future__ import annotations

from dataclasses import dataclass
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
    return subprocess.run(
        ["git", *args], cwd=root, input=data, stdout=subprocess.PIPE, check=True
    ).stdout


def commit(root: Path, revision: str) -> str:
    return git(root, "rev-parse", "--verify", "--end-of-options", revision + "^{commit}").decode("ascii").strip()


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
        common = git(root, "merge-base", "--all", commit(root, base), current).decode("ascii").splitlines()
        if len(common) != 1:
            raise ValueError("a unique merge base is required")
        return common[0], current
    if event not in ("local", "push", "schedule", "workflow_dispatch"):
        raise ValueError(f"unknown event: {event}")
    if not base and event in ("local", "push"):
        raise ValueError(f"{event} comparison requires a base")
    if base and not base.strip("0"):
        raise ValueError("no previous revision for the push")
    return commit(root, base or current + "^1"), current


def _blobs(root: Path, ids: set[str]) -> dict[str, bytes]:
    if not ids:
        return {}
    names = sorted(ids)
    raw = git(root, "cat-file", "--batch", data=("\n".join(names) + "\n").encode("ascii"))
    blobs = {}
    pos = 0
    for oid in names:
        end = raw.index(b"\n", pos)
        name, kind, size = raw[pos:end].decode("ascii").split()
        stop = end + 1 + int(size)
        if name != oid or kind != "blob" or raw[stop:stop + 1] != b"\n":
            raise ValueError(f"expected complete Git blob {oid}")
        blobs[oid] = raw[end + 1:stop]
        pos = stop + 1
    if pos != len(raw):
        raise ValueError("unexpected Git batch output")
    return blobs


_HUNK = re.compile(rb"^@@ -[0-9]+(?:,[0-9]+)? \+([0-9]+)(?:,([0-9]+))? @@", re.MULTILINE)


def _added(root: Path, before: str, after: str, new: bytes | None) -> frozenset[int]:
    if not new or before == after or b"\0" in new:
        return frozenset()
    if not before.strip("0"):
        return frozenset(range(1, new.count(b"\n") + 1 + int(not new.endswith(b"\n"))))
    patch = git(root, "diff", "--text", "--no-ext-diff", "--no-textconv", "--no-color",
                "--no-indent-heuristic", "--unified=0", "--inter-hunk-context=0", "--diff-algorithm=myers", before, after)
    hunks = _HUNK.findall(patch)
    if not hunks:
        raise ValueError("missing line diff for changed text")
    return frozenset(n for start, count in hunks
                     for n in range(int(start), int(start) + int(count or b"1")))


def between(root: Path, base: str, head: str) -> list[Change]:
    """Keep both paths of every move. A new destination receives all its lines."""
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
    for path, old_mode, mode, before, after in entries:
        new = blobs.get(after)
        source = before if old_mode[:2] == mode[:2] else "0"
        changes.append(Change(path if before in blobs else None, path if after in blobs else None,
                              blobs.get(before), new, _added(root, source, after, new), old_mode, mode))
    return changes


def diff(root: Path, event: str, base: str, head: str) -> list[Change]:
    return between(root, *revisions(root, event, base, head))
