"""Enumerate committed inputs for publication checks, including non-tip versions."""
from __future__ import annotations

from collections.abc import Iterator
from dataclasses import dataclass
import json
import os
from pathlib import PurePosixPath
import subprocess
import tomllib

from tools.validation.validate_run_record_leaks import git
from . import hygiene, lineage


@dataclass(frozen=True)
class Entry:
    commit: str
    path: str | None
    payload: bytes
    old: bytes | None = None
    source: str | None = None

    @property
    def moved(self) -> bool:
        return self.source is not None


def revisions(event: str, base: str, head: str) -> tuple[str, str]:
    def resolve(ref):
        if not ref or not ref.strip("0"):
            raise ValueError
        return git("rev-parse", "--verify", "--end-of-options", ref + "^{commit}").strip().decode("ascii")

    if git("rev-parse", "--is-shallow-repository").strip() != b"false":
        raise ValueError
    candidate = resolve(head)
    if candidate != resolve("HEAD"):
        raise ValueError
    if not base and event in ("schedule", "workflow_dispatch"):
        base = candidate + "^1"
    previous = resolve(base)
    if event in ("pull_request", "merge_group"):
        previous, = git("merge-base", "--all", previous, candidate).decode("ascii").splitlines()
    elif event not in ("local", "push", "schedule", "workflow_dispatch"):
        raise ValueError
    if event == "local":
        git("merge-base", "--is-ancestor", previous, candidate)
    return previous, candidate


class Blobs:
    def __enter__(self):
        self._diffs = {}
        self._diff_bytes_left = 8 << 20
        self.process = subprocess.Popen(
            ["git", "--no-replace-objects", "cat-file", "--batch"], stdin=subprocess.PIPE,
            stdout=subprocess.PIPE, stderr=subprocess.DEVNULL, env=dict(os.environ, GIT_NO_LAZY_FETCH="1"))
        return self

    def __exit__(self, *error):
        self._diffs.clear()
        self.process.__exit__(*error)
        if self.process.returncode:
            raise ValueError

    def read(self, oid: bytes) -> bytes:
        process = self.process
        process.stdin.write(oid + b"\n")
        process.stdin.flush()
        actual, kind, size = process.stdout.readline().split()
        if actual != oid or kind != b"blob":
            raise ValueError
        data = process.stdout.read(int(size))
        if len(data) != int(size) or process.stdout.read(1) != b"\n":
            raise ValueError
        return data

    def edge(self, previous: str, commit: str) -> bytes:
        # Why: Crossed merges revisit immutable commit pairs with different source names at each fork.
        key = (previous, commit)
        if key in self._diffs:
            return self._diffs[key]
        raw = git("diff-tree", "-r", "--no-commit-id", "--no-abbrev", "--no-renames", "--raw", "-z",
                  "--ignore-submodules=none", previous, commit, "--")
        if len(raw) <= self._diff_bytes_left and len(self._diffs) < 4096:
            self._diffs[key] = raw
            self._diff_bytes_left -= len(raw)
        return raw


def _product_input(path: str) -> bool:
    return path.startswith("product/") and not path.startswith((
        "product/checks/", "product/reference/", "product/runner/",
    ))


def _published(path: str) -> bool:
    parts = PurePosixPath(path.lower()).parts
    if path.startswith("docs/") or path == "README.md":
        return True
    if not _product_input(path):
        return False
    if set(parts) & {"docs", "examples", "example", "templates", "template", "packs", "pack", "assets"}:
        return True
    return not (path.startswith(("product/crates/", "product/app/", "product/window/"))
                and PurePosixPath(path).suffix in hygiene.SOURCE_SUFFIXES)


def _promotion(original: str, path: str, oid: bytes, base: str) -> bool:
    if _published(path):
        return not _published(original) or (_product_input(path) and not _product_input(original))
    if not _product_input(path) or _product_input(original):
        return False
    if not original.startswith(("core/", "apps/")) or PurePosixPath(original).suffix != PurePosixPath(path).suffix:
        return True
    git("merge-base", "--is-ancestor", lineage.BASELINE, base)
    for revision in (lineage.BASELINE, base):
        row = git("--literal-pathspecs", "ls-tree", "-z", revision, "--", original)
        if not row or row.partition(b"\t")[0].split()[-1] != oid:
            return True
    return False


def _files(commit: str, parent: str | None, blobs: Blobs, base: str) -> Iterator[Entry]:
    pair = [parent, commit] if parent else ["--root", commit]
    raw = git("diff-tree", "-r", "--no-commit-id", "--no-abbrev", "--raw", "-z", "--no-ext-diff",
              "--ignore-submodules=none", "--find-renames=100%", *pair, "--")
    *records, end = raw.split(b"\0")
    if end:
        raise ValueError
    fields = iter(records)
    for record in fields:
        old_mode, mode, before, after, status = record.split()
        original = path = next(fields).decode()
        if status == b"D":
            continue
        if status == b"R100":
            path = next(fields).decode()
        if status not in {b"R100", b"M", b"T", b"A"} or mode not in {b"100644", b"100755", b"120000"}:
            raise ValueError
        moved = (status == b"R100" and before == after and old_mode[1:] == mode
                 and not _promotion(original, path, after, base))
        old = blobs.read(before) if status == b"M" else None
        yield Entry(commit, path, blobs.read(after), old, original if moved else None)


def _entries(commit: str, paths: set[str]) -> dict[str, bytes]:
    if not paths:
        return {}
    raw = git("--literal-pathspecs", "ls-tree", "-rz", "--full-tree", commit, "--", *sorted(paths))
    return {name.decode(): entry for row in raw.split(b"\0")[:-1] for entry, name in [row.split(b"\t", 1)]}


def _common_ancestors(left: str, right: str) -> list[str]:
    commits = git("merge-base", "--all", left, right).decode("ascii").splitlines()
    if not commits:
        raise ValueError
    return commits


def _moved_paths(raw, prior, fork_files):
    # Why: Git calls an overwrite or a swap a modification. Match bytes across the whole edge before moving a name.
    fields = iter(raw.split(b"\0")[:-1])
    sources, destinations = {}, {}
    current = prior.copy()
    for record in fields:
        _, _, before, after, status = record.split()
        path = next(fields).decode()
        if status not in (b"A", b"D", b"M", b"T"):
            raise ValueError
        if status in (b"A", b"D", b"T"):
            current.pop(path, None)
        if status != b"A":
            sources.setdefault(before, set()).update(prior.get(path, {path}))
        if status != b"D":
            destinations[path] = after
    for path, oid in destinations.items():
        names = (sources.get(oid, set()) | fork_files.get(oid, set())) - {path}
        if names:
            current[path] = names
    return current


def _side_origins(parent: str, published: str, fork_files, blobs: Blobs) -> dict[str, set[str]]:
    # Why: A move can precede both tips of a crossed history, outside the commits under examination.
    rows = git("rev-list", "--reverse", "--topo-order", "--parents", parent, "^" + published)
    moves = {}
    for row in rows.decode("ascii").splitlines():
        commit, *parents = row.split()
        origins = {}
        for previous in parents:
            current = _moved_paths(blobs.edge(previous, commit), moves.get(previous, {}), fork_files)
            for path, sources in current.items():
                origins.setdefault(path, set()).update(sources)
        moves[commit] = origins
    return moves.get(parent, {})


def _merge_inputs(commit: str, parents: list[str], base: str, origins, blobs: Blobs) -> Iterator[Entry]:
    names = git("diff-tree", "-r", "-c", "--name-only", "--no-commit-id", "--no-renames",
                "--ignore-submodules=none", "-z", commit, "--")
    resolved = set(names.decode().split("\0")[:-1])
    # Why: An earlier merge can share several independent ancestors with the published base.
    seen = set()
    ancestors = _common_ancestors(commit, base)
    for published in ancestors:
        for entry in _published_inputs(commit, parents, base, origins.copy(), blobs, resolved, published,
                                       len(ancestors) > 1):
            if entry not in seen:
                seen.add(entry)
                yield entry


def _published_inputs(commit, parents, base, origins, blobs, resolved, published, crossed):
    anchor = None
    changed = set()
    sides = []
    for parent in parents:
        forks = _common_ancestors(parent, published)
        if published in forks:
            if anchor is None or parent == published:
                anchor = parent
            continue
        sides.append(parent)
        fork_files = {}
        for fork in forks:
            paths = git("diff", "--name-only", "--no-renames", "--ignore-submodules=none",
                        "-z", fork, published, "--")
            names = set(paths.decode().split("\0")[:-1])
            changed.update(names)
            if crossed:
                for path, entry in _entries(fork, names).items():
                    fork_files.setdefault(entry.split()[-1], set()).add(path)
        if crossed:
            for path, sources in _side_origins(parent, published, fork_files, blobs).items():
                origins[path] = origins.get(path, set()) | sources
    if anchor is None:
        raise ValueError

    # Why: A previously exact rename can restore a deleted file, or become a copy at a merge.
    relevant = set(origins).union(*origins.values())
    merged = _entries(commit, relevant)
    inherited = _entries(published, relevant)
    restored = set()
    for destination, sources in origins.items():
        if destination not in merged or merged[destination] == inherited.get(destination):
            continue
        if sources.intersection(changed) or sources.intersection(merged):
            restored.add(destination)
    for entry in _files(commit, anchor, blobs, base):
        if entry.path not in restored and (entry.path in resolved or entry.path in changed):
            yield entry
    if restored:
        # Why: The anchor can itself have renamed the file. Check a single surviving name against the published tree.
        published_moves = {}
        for parent in sides:
            for path, sources in _side_origins(published, parent, {}, blobs).items():
                published_moves.setdefault(path, set()).update(sources)
        for entry in _files(commit, published, blobs, base):
            if not entry.moved or entry.path not in restored:
                continue
            sources = origins[entry.path]
            if (not sources.intersection(merged)
                    and (entry.source in sources or sources.intersection(published_moves.get(entry.source, ())))):
                restored.remove(entry.path)
                yield entry
    for path in sorted(restored):
        oid = merged[path].split()[-1]
        old = blobs.read(inherited[path].split()[-1]) if path in inherited else None
        yield Entry(commit, path, blobs.read(oid), old)


def introduced(base: str, head: str, blobs: Blobs) -> Iterator[Entry]:
    """Walk all parents, tracking original paths through chains of exact moves."""
    commits = git("rev-list", "--topo-order", "--reverse", head, "^" + base).decode("ascii").splitlines()
    if not commits and base != head:
        raise ValueError
    moves = {}
    for commit in commits:
        header, message = git("cat-file", "commit", commit).split(b"\n\n", 1)
        parents = [line[7:].decode("ascii") for line in header.splitlines() if line.startswith(b"parent ")]
        yield Entry(commit, None, message)
        inherited = {}
        for parent in parents:
            for path, sources in moves.get(parent, {}).items():
                inherited.setdefault(path, set()).update(sources)
        origins = inherited.copy()
        if len(parents) > 1:
            entries = _merge_inputs(commit, parents, base, inherited, blobs)
        else:
            entries = _files(commit, parents[0] if parents else None, blobs, base)
        # Why: One resolution can be an addition against one parent and an exact rename against another.
        renamed = {}
        for entry in entries:
            if entry.moved:
                renamed.setdefault(entry.path, set()).update(inherited.get(entry.source, {entry.source}))
                origins.pop(entry.source, None)
            elif entry.old is None:
                origins.pop(entry.path, None)
            yield entry
        for path, sources in renamed.items():
            origins[path] = origins.get(path, set()) | sources
        moves[commit] = origins


def shipped(head: str, blobs: Blobs) -> dict[str, bytes]:
    """Conservatively include all tracked product inputs except separate checks and evidence."""
    files = {}
    manifests = set()
    raw = git("ls-tree", "-rz", "--full-tree", head, "--", "product/")
    for record in raw.split(b"\0")[:-1]:
        description, name = record.split(b"\t", 1)
        mode, kind, oid = description.split()
        path = name.decode()
        if path.endswith(("/Cargo.toml", "/package.json")) and mode in {b"100644", b"100755"}:
            manifests.add(PurePosixPath(path))
        if not _product_input(path):
            continue
        if kind != b"blob" or mode not in {b"100644", b"100755"}:
            raise ValueError
        files[path] = oid
    rust = tomllib.loads(blobs.read(files["product/Cargo.toml"]).decode())["workspace"]["members"]
    window = json.loads(blobs.read(files["product/package.json"]))["workspaces"]
    for members, manifest in ((rust, "Cargo.toml"), (window, "package.json")):
        if not members:
            raise ValueError
        for member in members:
            if not any(path.full_match(f"product/{member}/{manifest}") for path in manifests):
                raise ValueError
    return files
