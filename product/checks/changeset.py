"""Read the exact committed inputs to the change checks, including removed paths."""
from __future__ import annotations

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
    """Per-parent changes after a base. First gives the base blob for ordinary files and None for other entries."""
    parents: dict[str, list[str]]
    steps: dict[tuple[str, str], dict[str, Step]]
    present: frozenset[str]
    first: dict[str, str | None]
    added: dict[str, list[tuple[str, str]]]
    destinations: dict[str, set[tuple[str, str]]]
    landings: dict[tuple[str, str], list[tuple[str, str]]]


def _new_content(rows: dict[str, Step], name: str) -> bool:
    step = rows.get(name)
    return step is not None and (step.status in ("A", "T") or step.status == "M" and step.old != step.new)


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
    added, destinations, landings = {}, {}, {}
    for (p, oid), rows in steps.items():
        removed = {}
        for name, step in rows.items():
            if step.status == "D":
                removed.setdefault((step.old, step.old_mode[:3]), []).append(name)
        for name, step in rows.items():
            # Why: A merge adds only what none of its parents already had like this.
            if step.status == "A" and all(name in steps[other, oid] for other in parents[oid]):
                added.setdefault(name, []).append((p, oid))
            # Why: An overwrite can reveal a competing move, unless a parent already held the same file there.
            for source in removed.get((step.new, step.mode[:3]), ()):
                if all(_new_content(steps[other, oid], name) for other in parents[oid]):
                    destinations.setdefault(source, set()).add((oid, name))
                    landings.setdefault((oid, name), []).append((p, source))
    present = git(root, "ls-tree", "-rz", "--name-only", "--full-tree", head).decode("utf-8").split("\0")[:-1]
    rows = git(root, "ls-tree", "-rz", "--full-tree", base).decode("utf-8").split("\0")[:-1]
    first = {name: row.split()[2] if row.startswith("100") else None
             for row, name in (line.split("\t", 1) for line in rows)}
    return History(parents, steps, frozenset(present), first, added, destinations, landings)


def status(rows: dict[str, Step], path: str) -> str:
    return rows[path].status if path in rows else ""


@lru_cache(maxsize=None)
def _source(root: Path, before: str, after: str, path: str) -> str | None:
    # Why: Here --follow compares two trees for one file, and names its best source, moved or copied.
    # Why: Only its walk through history, in git log, depends on the version of Git.
    fields = git(root, "--literal-pathspecs", "-c", "diff.renameLimit=0", "diff-tree", "-r", "-z", "--follow", "--name-status",
                 before, after, "--", path).decode("utf-8").split("\0")
    return fields[1] if fields[0][:1] in ("R", "C") else None


def earlier_names(root: Path, base: str, head: str, path: str) -> set[str]:
    """Give every earlier name, from base on, of the file at path: what each commit that added it took it from, and so on.

    Base and head are commit ids. It asks about names on every line of history, so a different file that had the
    same path before counts too. One name too many costs a look, and one too few can hide a file.
    """
    past = history(root, base, head)
    names, ahead = set(), [path] if path in past.present else []
    while ahead:
        name = ahead.pop()
        for before, after in past.added.get(name, ()):
            source = _source(root, before, after, name)
            if source and source not in names:
                names.add(source)
                ahead.append(source)
    return names


def _before(past: History, oid: str, path: str) -> list[tuple[str, str]]:
    rows = {p: past.steps[p, oid] for p in past.parents[oid]}
    found = {p: status(rows[p], path) for p in rows}
    # Why: A merge that has one parent's file unchanged has that file, whatever the others held.
    if held := [(p, path) for p, how in found.items() if not how]:
        return held
    # Why: Equal bytes show what moved. A likeness is a guess, and a file that stays where it was did not move.
    if moved := [(p, name) for p, name in past.landings.get((oid, path), ()) if found[p] == "A"]:
        # Why: Equal files moving together cannot be paired by their bytes, nor can a move and its copy.
        if len({name for _, name in moved}) != 1:
            return []
        for p, _ in moved:
            new = rows[p][path]
            # Why: A peer overwritten with these bytes can be a copy. An equal file retained from a parent is not.
            if any(name != path and step.new == new.new and step.mode[:3] == new.mode[:3]
                   and all(_new_content(edge, name) for edge in rows.values())
                   for name, step in rows[p].items()):
                return []
        return moved
    return [(p, path) for p, how in found.items() if how == "M"]


def strict_moves(past: History, base: str, head: str, paths: tuple[str, ...], original: str) -> tuple[str, ...]:
    """Require exactly the listed sequence of unchanged moves, allowing edits between them."""
    failure = f"broken history of {paths[-1]} from {paths[0]}"
    if not original or past.first.get(paths[0]) != original or paths[-1] not in past.present:
        raise ValueError(failure)
    moves = {}
    seen = set()
    ahead = [(head, len(paths) - 1)]
    while ahead:
        oid, index = ahead.pop()
        if (oid, index) in seen:
            continue
        seen.add((oid, index))
        if oid == base and index == 0:
            continue
        path = paths[index]
        previous = _before(past, oid, path) if oid in past.parents else []
        if not previous:
            raise ValueError(failure)
        if previous[0][1] == path:
            if (oid, path) in past.landings:
                raise ValueError(failure)
        else:
            # Why: A merge can make a move itself, but cannot overwrite a file or directory on another parent.
            if not index or previous[0][1] != paths[index - 1]:
                raise ValueError(failure)
            source = paths[index - 1]
            if past.destinations[source] != {(oid, path)}:
                raise ValueError(failure)
            for parent in past.parents[oid]:
                rows = past.steps[parent, oid]
                if status(rows, path) != "A" or any(name.startswith(path + "/") for name in rows):
                    raise ValueError(failure)
                if index == 1 and rows[path].new != original:
                    raise ValueError(failure)
            moves[index] = oid
            index -= 1
        ahead.extend((parent, index) for parent, _ in previous)
    if len(moves) != len(paths) - 1:
        raise ValueError(failure)
    return tuple(moves[i] for i in range(1, len(paths)))


def _trace(past: History, tips: set[tuple[str, str]], *, competing=False):
    # Why: Only edges that also lead back to the original file can count towards its moves.
    later, seen, ahead, boundary = {}, set(), list(tips), set()
    while ahead:
        here = ahead.pop()
        if here in seen:
            continue
        seen.add(here)
        if here[0] not in past.parents:
            boundary.add(here)
            continue
        # Why: Overwrites can disprove uniqueness but cannot certify the requested move.
        alternatives = past.landings.get(here) if competing else None
        for one in alternatives or _before(past, *here):
            later.setdefault(one, []).append(here)
            ahead.append(one)
    return boundary, later


def _after(past: History, commits: set[str]) -> set[str]:
    children, seen, ahead = {}, set(), list(commits)
    for oid, before in past.parents.items():
        for p in before:
            children.setdefault(p, []).append(oid)
    while ahead:
        oid = ahead.pop()
        if oid not in seen:
            seen.add(oid)
            ahead.extend(children.get(oid, ()))
    return seen


def _connected(root, base, past, origins, tips, *, competing=False):
    boundary, children = _trace(past, tips, competing=competing)
    first = boundary & origins
    reached = first.copy()
    # Why: A branch can split before the base. Follow the base's file to that fork too, under its name there.
    for fork in {oid for oid, _ in boundary} - {base}:
        for origin in origins:
            earlier, _ = _trace(history(root, fork, base), {origin})
            if shared := earlier & boundary:
                first.update(shared)
                reached.add(origin)
    return first, children, reached


def _split(root, base, past, origins, target, original, head):
    # Why: The original may have split before either branch gave it the source name used for the move.
    (_, source), = origins
    names, ahead = set(), [source]
    while ahead:
        name = ahead.pop()
        if name not in names:
            names.add(name)
            ahead.extend(dest for _, dest in past.destinations.get(name, ()))
    # Why: A parent can retain the original path unchanged, as the desktop's shared entry does.
    live = (names & past.present) - {source}
    if len(live) < 2:
        return False
    found = target in live
    for name in live - {target}:
        first, children, _ = _connected(root, base, past, origins, {(head, name)}, competing=True)
        if not first:
            continue
        # Why: Another line may have moved a different file of the same name.
        if not any(path == source and dest != source and past.steps[p, oid][source].old == original
                   for (p, path), steps in children.items() for oid, dest in steps):
            continue
        if found:
            return True
        found = True
    return False


def moves_made(root: Path, base: str, head: str, source: str, target: str, original: str) -> dict[str, str]:
    """Map each exact source-to-target move on the original file's history to the blob it moved."""
    past = history(root, base, head)
    # Why: The source can be a name the file got after the base. Its bytes then say which file it was there.
    names = (source,) if source in past.first else past.first
    origins = {(base, name) for name in names if past.first[name] == original}
    moves = {(p, oid) for oid, name in past.destinations.get(source, ()) if name == target
             for p, prior in past.landings[oid, name] if prior == source
             and past.steps[p, oid][source].old == original and past.steps[p, oid][source].old_mode[:3] == "100"}
    tips = {(head, target)}
    if target not in past.present:
        # Why: Follow a retired file from the last place each line of history had it after the move.
        later = _after(past, {oid for p, oid in moves if status(past.steps[p, oid], target) == "A"})
        tips = {(p, target) for (p, _), rows in past.steps.items() if p in later and status(rows, target) == "D"}

    first, children, reached = _connected(root, base, past, origins, tips)
    if len(reached) > 1:
        raise ValueError(f"{target}: multiple originals reach the destination")

    # Why: Count the actual rename edge, even when another parent of a merge had its own file at the target.
    made, seen = {}, set()
    conflict = False
    while first:
        here = first.pop()
        if here in seen:
            continue
        seen.add(here)
        for child in children.get(here, ()):
            oid, path = child
            if here[1] != path:
                # Why: A recursive tree diff shows a replaced directory as its deleted contents.
                for p in past.parents[oid]:
                    rows = past.steps[p, oid]
                    if status(rows, path) != "A" or any(name.startswith(path + "/") for name in rows):
                        conflict = True
            if here[1] == source and child[1] == target:
                made[oid] = past.steps[here[0], oid][target].new
            first.add(child)
    if len(made) == 1:
        # Why: An exact move also counts on a side branch whose result the merge discarded.
        others = {(p, source) for p, oid in moves if oid not in made}
        if others and _connected(root, base, past, reached, others, competing=True)[0]:
            raise ValueError(f"{target}: no unique exact rename from {source}")
        if conflict:
            raise ValueError(f"{target}: conflicting destination during a merge")
        # Why: Matching one parent cannot prove identity if another equally plausible parent has a different origin.
        if any(parent not in seen and seen.intersection(next_steps) for parent, next_steps in children.items()):
            raise ValueError(f"{target}: ambiguous file history")
        if _split(root, base, past, reached, target, original, head):
            raise ValueError(f"{target}: multiple surviving successors of {source}")
    return made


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
