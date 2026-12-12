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
    moved: bool = False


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
        self.process = subprocess.Popen(
            ["git", "--no-replace-objects", "cat-file", "--batch"], stdin=subprocess.PIPE,
            stdout=subprocess.PIPE, stderr=subprocess.DEVNULL, env=dict(os.environ, GIT_NO_LAZY_FETCH="1"))
        return self

    def __exit__(self, *error):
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
        yield Entry(commit, path, blobs.read(after), old, moved)


def _merge_paths(commit: str, parents: list[str], base: str, integrated: set[str]) -> tuple[str, set[str]]:
    names = git("diff-tree", "-r", "-c", "--name-only", "--no-commit-id", "--no-renames",
                "--ignore-submodules=none", "-z", commit, "--")
    resolved = set(names.decode().split("\0")[:-1])
    current = next((parent for parent in parents if parent in integrated), None)
    if current is None:
        return parents[0], resolved
    for parent in parents:
        if parent in integrated:
            continue
        # Why: Taking an older parent's version can restore something the published side removed.
        fork, = git("merge-base", "--all", parent, base).decode("ascii").splitlines()
        changed = git("diff", "--name-only", "--no-renames", "--ignore-submodules=none",
                      "-z", fork, base, "--")
        resolved.update(changed.decode().split("\0")[:-1])
    return current, resolved


def introduced(base: str, head: str, blobs: Blobs) -> Iterator[Entry]:
    """Walk all parents, including restorations when an older branch merges the published base."""
    commits = git("rev-list", "--topo-order", "--reverse", head, "^" + base).decode("ascii").splitlines()
    if not commits and base != head:
        raise ValueError
    integrated = {base}
    for commit in commits:
        header, message = git("cat-file", "commit", commit).split(b"\n\n", 1)
        parents = [line[7:].decode("ascii") for line in header.splitlines() if line.startswith(b"parent ")]
        if integrated.intersection(parents):
            integrated.add(commit)
        yield Entry(commit, None, message)
        anchor = parents[0] if parents else None
        resolved = None
        if len(parents) > 1:
            anchor, resolved = _merge_paths(commit, parents, base, integrated)
        for entry in _files(commit, anchor, blobs, base):
            if resolved is None or entry.path in resolved:
                yield entry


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
