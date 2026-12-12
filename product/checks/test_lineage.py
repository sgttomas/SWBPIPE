"""Check relocation evidence using committed histories and independent file contents."""
from pathlib import Path
import subprocess

import pytest

from product.checks import changeset, lineage

OLD = "core/source.rs"
NEW = "product/crates/sample/src/source.rs"
ORIGINAL = b"// pre-existing explanation\npub fn f() -> u32 {\n    1\n}\n"


def git(root, *args):
    return changeset.git(root, "-c", "user.name=Test", "-c", "user.email=test@example.invalid",
                         "-c", "commit.gpgsign=false", *args).decode().strip()


def save(root):
    git(root, "add", "-A")
    git(root, "commit", "-qm", "exercise")
    return git(root, "rev-parse", "HEAD")


def write(root: Path, path: str, data=ORIGINAL):
    (root / path).parent.mkdir(parents=True, exist_ok=True)
    (root / path).write_bytes(data)


@pytest.fixture
def repo(tmp_path, monkeypatch):
    git(tmp_path, "init", "-q")
    git(tmp_path, "config", "core.fileMode", "true")
    write(tmp_path, OLD)
    write(tmp_path, "tools/also.rs", b"ordinary\n")
    base = save(tmp_path)
    monkeypatch.setattr(lineage, "BASELINE", base)
    return tmp_path, base


def move(root, dest=NEW):
    (root / dest).parent.mkdir(parents=True, exist_ok=True)
    (root / OLD).rename(root / dest)


def adjusted(root, base, head):
    raw = changeset.between(root, base, head)
    result = lineage.for_source_checks(root, base, head, raw)
    assert changeset.between(root, base, head) == raw
    assert [c.path for c in result] == [c.path for c in raw]
    return result


def test_move_then_edit_and_merge(repo):
    root, base = repo
    git(root, "checkout", "-qb", "candidate")
    move(root)
    first = save(root)
    rows = adjusted(root, base, first)
    assert lineage.report(rows) == {"baseline": base, "count": 1, "moves": [
        {"source": OLD, "destination": NEW, "changed_lines": 0}]}
    (root / NEW).write_bytes(ORIGINAL.replace(b"    1", b"    2") + b"// appended")
    tip = save(root)
    git(root, "checkout", "-qb", "integration", base)
    write(root, "notes.md", b"notes")
    previous = save(root)
    git(root, "merge", "-q", "--no-ff", "-m", "join", tip)
    for start, end in [(base, tip), (previous, git(root, "rev-parse", "HEAD"))]:
        rows = adjusted(root, start, end)
        removed, destination = rows
        assert removed.old_path == OLD and removed.path is None
        assert destination.old_path == OLD and destination.old == ORIGINAL
        assert destination.path == NEW and destination.added == {3, 5}
        assert lineage.report(rows)["moves"][0]["changed_lines"] == 2


@pytest.mark.parametrize("case", [
    "copy", "duplicate", "edited", "recreate", "changed-before", "restore-before", "wrong-type",
    "replaced", "outside", "partial", "mode", "ordinary", "lost-source",
])
def test_unproven_moves_check_every_destination_line(repo, case):
    root, base = repo
    dest = {"wrong-type": NEW + ".ts", "outside": "tools/new.rs"}.get(case, NEW)
    if case == "changed-before":
        write(root, OLD, b"changed\n")
        base = save(root)
    if case == "restore-before":
        write(root, OLD, b"changed\n")
        save(root)
        write(root, OLD)
        save(root)
    if case == "lost-source":
        (root / OLD).unlink()
        save(root)
        write(root, OLD)
        save(root)
    if case == "replaced":
        write(root, dest, b"previous\n")
        save(root)
        (root / dest).unlink()
        save(root)
    if case == "ordinary":
        (root / dest).parent.mkdir(parents=True)
        (root / "tools/also.rs").rename(root / dest)
    elif case == "copy":
        write(root, dest)
    elif case == "partial":
        (root / OLD).unlink()
        save(root)
        write(root, dest)
    else:
        move(root, dest)
    if case == "duplicate":
        write(root, NEW + ".rs")
    if case == "recreate":
        save(root)
        (root / dest).unlink()
        save(root)
        write(root, dest)
    if case == "mode":
        (root / dest).chmod(0o755)
    if case == "edited":
        write(root, dest, ORIGINAL + b"changed\n")
    rows = adjusted(root, base, save(root))
    assert not lineage.report(rows)["moves"]
    row, = [r for r in rows if r.path == dest]
    assert row.old_path is None and row.added == set(range(1, len(row.new.splitlines()) + 1))


def test_missing_required_history_fails(repo, monkeypatch, tmp_path_factory):
    root, base = repo
    move(root)
    tip = save(root)
    raw = changeset.between(root, base, tip)
    clone = tmp_path_factory.mktemp("short")
    git(root, "clone", "-q", "--depth=1", root.as_uri(), str(clone))
    with pytest.raises(ValueError, match="complete history"):
        lineage.for_source_checks(clone, base, tip, raw)
    monkeypatch.setattr(lineage, "BASELINE", "1" * 40)
    with pytest.raises(subprocess.CalledProcessError):
        lineage.for_source_checks(root, base, tip, raw)


def test_one_edited_line_in_application_source(repo, monkeypatch):
    root, _ = repo
    path = "apps/desktop/source.ts"
    target = "product/window/shell/moved.ts"
    write(root, path, b"export const x = 2;\nexport const y = 4;\n")
    base = save(root)
    monkeypatch.setattr(lineage, "BASELINE", base)
    (root / target).parent.mkdir(parents=True)
    (root / path).rename(root / target)
    save(root)
    write(root, target, b"export const x = 2;\nexport const y = 5;\n")
    tip = save(root)
    raw = changeset.between(root, base, tip)
    rows = adjusted(root, base, tip)
    assert raw[1].added == {1, 2} and rows[1].added == {2}
    assert lineage.report(rows)["moves"] == [{"source": path, "destination": target, "changed_lines": 1}]


def test_two_identical_deleted_origins_are_not_proof(repo, monkeypatch):
    root, _ = repo
    write(root, "core/another.rs")
    base = save(root)
    monkeypatch.setattr(lineage, "BASELINE", base)
    move(root)
    (root / "core/another.rs").unlink()
    head = save(root)
    assert adjusted(root, base, head) == changeset.between(root, base, head)
