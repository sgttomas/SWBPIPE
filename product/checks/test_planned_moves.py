"""Exercise source moves through the actual planned workspace, in disposable Git indexes."""
from pathlib import Path

import pytest

from product.checks import changeset, lineage, structure

ROOT = Path(__file__).resolve().parents[2]
SEED = "17a512f77c61319cc9ba611a4dcde509c9678da4"
RUST = "core/units/src/lib.rs", "product/crates/units/src/lib.rs"
WINDOW = "apps/desktop/src/features/autosave/index.ts", "product/window/tables/index.ts"


def git(root, *args, data=None):
    return changeset.git(root, "-c", "user.name=Test", "-c", "user.email=test@example.invalid",
                         "-c", "commit.gpgsign=false", *args, data=data).decode().strip()


@pytest.fixture
def index(tmp_path):
    git(tmp_path, "clone", "--quiet", "--shared", "--no-checkout", str(ROOT), ".")
    git(tmp_path, "read-tree", SEED)
    return tmp_path


def put(root, path, data, mode="100644"):
    oid = git(root, "hash-object", "-w", "--stdin", data=data)
    git(root, "update-index", "--add", "--cacheinfo", mode, oid, path)


def drop(root, *paths):
    git(root, "update-index", "--force-remove", "--", *paths)


def save(root, *parents):
    args = [arg for p in parents for arg in ("-p", p)]
    return git(root, "commit-tree", git(root, "write-tree"), *args, "-m", "trial")


def transfer(root, source, destination):
    data = changeset.git(root, "cat-file", "blob", f"{SEED}:{source}")
    drop(root, source)
    put(root, destination, data)
    return data


def compare(root, base, head):
    raw = changeset.between(root, base, head)
    result = lineage.for_source_checks(root, base, head, raw)
    assert changeset.between(root, base, head) == raw
    assert [(r.path, r.new, r.mode) for r in result] == [(r.path, r.new, r.mode) for r in raw]
    return raw, result


def test_planned_moves_keep_the_original_and_every_subsequent_edit(index):
    drop(index, RUST[1], WINDOW[1])
    cleared = save(index, SEED)
    originals = {dest: transfer(index, old, dest) for old, dest in (RUST, WINDOW)}
    moved = save(index, cleared)
    for old, dest in (RUST, WINDOW):
        history = git(index, "log", "--follow", "--format=", "--name-status", moved, "--", dest)
        assert f"R100\t{old}\t{dest}" in history
    raw, rows = compare(index, SEED, moved)
    assert len(rows) == 4
    assert all(row.path == row.old_path and row.added for row in raw if row.path)
    for old, dest in (RUST, WINDOW):
        row, = [r for r in rows if r.path == dest]
        assert row.old_path == old and row.old == row.new == originals[dest]
        assert not row.added and row.old_mode == row.mode == "100644"
        assert any(r.old_path == old and r.path is None for r in rows)
        put(index, dest, b"\n" + originals[dest])
    edited = save(index, moved)
    _, rows = compare(index, SEED, edited)
    assert lineage.report(rows)["count"] == 2
    assert all(r.added == {1} for r in rows if r.path)


@pytest.mark.parametrize("case", [
    "direct", "mixed", "wrong-bytes", "wrong-path", "built", "local-replacement", "restored-before", "extra-removal",
    "copy", "interrupted", "changed-mode", "move-in-merge", "changed-before-move", "second-removal",
])
def test_other_replacements_receive_no_historical_credit(index, case):
    source, dest = WINDOW
    base = SEED
    if case == "wrong-bytes":
        put(index, dest, b"export {};\r\n")
    elif case == "wrong-path":
        dest = "product/window/tables/sub/index.ts"
        put(index, dest, b"export {};\n")
    elif case in {"built", "local-replacement"}:
        record = structure.source(index, SEED)
        old = "`product/window/tables/` | planned |"
        assert record.count(old) == 1
        put(index, structure.RECORD, record.replace(old, old.replace("planned", "built")).encode())
    elif case == "restored-before":
        drop(index, dest)
        base = save(index, base)
        put(index, dest, b"export {};\n")
    elif case == "changed-mode":
        put(index, dest, b"export {};\n", "100755")
    base = save(index, base)
    if case == "local-replacement":
        actual = git(index, "rev-parse", f"{base}:{structure.RECORD}")
        planned = git(index, "rev-parse", f"{SEED}:{structure.RECORD}")
        git(index, "replace", actual, planned)
    drop(index, dest)
    if case == "mixed":
        put(index, "other", b"unrelated")
    if case == "extra-removal":
        drop(index, "README.md")
    cleared = base if case == "direct" else save(index, base)
    if case == "second-removal":
        put(index, dest, b"export {};\n")
        recreated = save(index, cleared)
        drop(index, dest)
        cleared = save(index, recreated)
    original = transfer(index, source, dest)
    if case == "copy":
        put(index, source, original)
    if case == "changed-before-move":
        put(index, dest, b"\n" + original)
    tip = save(index, cleared, base) if case == "move-in-merge" else save(index, cleared)
    if case == "interrupted":
        drop(index, dest)
        removed = save(index, tip)
        put(index, dest, original)
        tip = save(index, removed)
    raw, rows = compare(index, base, tip)
    assert lineage.report(rows)["count"] == 0
    assert rows == raw and any(row.path == dest and row.added for row in rows)
