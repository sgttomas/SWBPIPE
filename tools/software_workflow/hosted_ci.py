"""Read the complete candidate diff for hosted routing without loading a product selector."""
from __future__ import annotations

import json
from pathlib import Path
import re
import subprocess

CANDIDATE_EVENTS = frozenset({"pull_request", "merge_group"})
OWNERS = "product/checks/outside.json"
BUILD_INPUT_DOCUMENTS = ("docs/THIRD_PARTY_NOTICES.md",)


def document_roots(root: Path, revision: str) -> frozenset[str]:
    """The ownership inventory names standalone documents and roots for ordinary Markdown."""
    if not git(root, "ls-tree", "-z", revision, "--", OWNERS):
        return frozenset()
    data = json.loads(git(root, "cat-file", "blob", f"{revision}:{OWNERS}"))
    entries = data.get("documents", [])
    if not isinstance(entries, list) or not all(
            isinstance(s, str) and s and not s.startswith(".") and ("/" not in s or s == "docs/") for s in entries):
        raise ValueError("Invalid document ownership")
    return frozenset(entries)


# git diff --raw --no-renames --no-abbrev -z, SHA-1 or SHA-256.
RAW_DIFF_HEADER = re.compile(r":([0-7]{6}) ([0-7]{6}) ([0-9a-f]{40}|[0-9a-f]{64}) ([0-9a-f]{40}|[0-9a-f]{64}) ([ADMT])")


def git(root: Path, *args: str) -> str:
    return subprocess.check_output(["git", "--no-replace-objects", "-C", str(root), *args], stderr=subprocess.PIPE).decode("utf-8")


def changes(root: Path, merge_base: str, head: str) -> dict[str, tuple[str, str, str]]:
    """Return both sides of every change. A rename is a deletion and an addition."""
    raw = git(root, "diff", "--raw", "--no-renames", "--no-abbrev", "-z", merge_base, head, "--")
    if raw and not raw.endswith("\0"):
        raise ValueError("Unterminated raw diff")
    fields = raw[:-1].split("\0") if raw else []
    if len(fields) % 2 or any(not field for field in fields):
        raise ValueError("Malformed raw diff")
    found = {}
    for header, path in zip(fields[0::2], fields[1::2]):
        match = RAW_DIFF_HEADER.fullmatch(header)
        if match is None or path in found:
            raise ValueError("Malformed raw diff entry")
        old_mode, new_mode, old_id, new_id, status = match.groups()
        if len(old_id) != len(new_id):
            raise ValueError("Mixed object id widths")
        for mode, oid, absent in ((old_mode, old_id, status == "A"), (new_mode, new_id, status == "D")):
            if (mode == "000000") != absent or (not oid.strip("0")) != absent:
                raise ValueError("Inconsistent raw diff entry")
        found[path] = (old_mode, new_mode, status)
    return found


def text_at(root: Path, head: str, path: str) -> bool:
    """Both sides that exist must be readable UTF-8 text without NUL."""
    return "\0" not in git(root, "cat-file", "blob", f"{head}:{path}")
