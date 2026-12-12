"""Exercise changes to committed objects in disposable repositories."""
import subprocess

import pytest

from product.checks import changeset


def git(root, *args):
    return changeset.git(root, "-c", "user.name=Test", "-c", "user.email=test@example.invalid",
                         "-c", "commit.gpgsign=false", *args).decode().strip()


def save(root):
    git(root, "add", "-A")
    git(root, "commit", "-qm", "revision")
    return git(root, "rev-parse", "HEAD")


@pytest.fixture
def repo(tmp_path):
    git(tmp_path, "init", "-q")
    git(tmp_path, "config", "core.autocrlf", "false")
    git(tmp_path, "config", "core.fileMode", "true")
    (tmp_path / "source").write_bytes(b"one\ntwo\nthree\nfour\nfive\n")
    return tmp_path, save(tmp_path)


def test_blobs_hunks_and_move(repo):
    root, base = repo
    name = "é space\ttab\nline"
    original = (root / "source").read_bytes()
    (root / "source").write_bytes(b"one\nchanged\nthree\nfour\nadded\nfive\nend")
    (root / name).write_bytes(original)
    (root / "empty").touch()
    (root / "binary").write_bytes(b"a\x00b")
    head = save(root)
    (root / "source").write_bytes(b"dirty")
    git(root, "add", "source")
    (root / "untracked").write_bytes(b"local only")
    rows = {r.path: r for r in changeset.diff(root, "local", base, head)}
    assert rows.keys() == {name, "source", "empty", "binary"}
    for revision, side in [(base, "old_path"), (head, "path")]:
        listing = changeset.git(root, "ls-tree", "-r", "-z", "--name-only", revision)
        assert {getattr(r, side) for r in rows.values()} - {None} == set(listing.decode().split("\0")[:-1])
    assert rows["source"] == changeset.Change("source", "source", original,
        b"one\nchanged\nthree\nfour\nadded\nfive\nend", frozenset({2, 5, 7}), "100644", "100644")
    assert rows[name].added == {1, 2, 3, 4, 5}
    assert rows["empty"].new == b"" and not rows["empty"].added
    assert rows["binary"].new == b"a\x00b" and not rows["binary"].added
    (root / "untracked").unlink()
    git(root, "restore", "--staged", "--worktree", "source")
    (root / name).rename(root / "moved")
    save(root)
    new, removed = changeset.diff(root, "push", head, "HEAD")
    assert removed == changeset.Change(name, None, original, None, frozenset(), "100644")
    assert new == changeset.Change(None, "moved", None, original, frozenset(range(1, 6)), mode="100644")


def test_deletions_modes_and_links(repo):
    root, base = repo
    path = root / "source"
    path.write_bytes(b"one\nthree\nfour\n")
    path.chmod(0o755)
    tip = save(root)
    row, = changeset.between(root, base, tip)
    assert not row.added and row.mode == "100755" and row.old_mode == "100644"
    path.chmod(0o644)
    save(root)
    row, = changeset.diff(root, "push", tip, "HEAD")
    assert row.old == row.new and not row.added and row.mode == "100644"
    path.unlink()
    path.symlink_to("missing")
    link = save(root)
    row, = changeset.diff(root, "local", "HEAD^", link)
    assert row.mode == "120000" and row.new == b"missing" and row.added == {1}
    path.unlink()
    path.write_bytes(b"missing")
    save(root)
    row, = changeset.diff(root, "local", link, "HEAD")
    assert row.old == row.new and row.mode == "100644" and row.added == {1}


def test_candidate_and_push_ranges(repo):
    root, base = repo
    (root / "elsewhere").touch()
    other = save(root)
    git(root, "checkout", "-q", "--detach", base)
    (root / "first").touch()
    first = save(root)
    (root / "second").touch()
    head = save(root)
    for event in ("pull_request", "merge_group"):
        assert changeset.revisions(root, event, other, head) == (base, head)
        assert [c.path for c in changeset.diff(root, event, other, head)] == ["first", "second"]
    assert [c.path for c in changeset.diff(root, "push", base, head)] == ["first", "second"]
    assert changeset.diff(root, "local", head, head) == []
    for event in ("schedule", "workflow_dispatch"):
        assert changeset.revisions(root, event, "", head) == (first, head)
    assert changeset.revisions(root, "workflow_dispatch", base, head) == (base, head)


def test_unavailable_or_wrong_revisions(repo, tmp_path_factory):
    root, base = repo
    (root / "added").touch()
    head = save(root)
    for event in ("pull_request", "merge_group", "local", "push"):
        with pytest.raises(ValueError, match="base"):
            changeset.diff(root, event, "", head)
    for event, previous, tip in [("other", base, head), ("push", "0" * 40, head),
                                 ("local", base, ""), ("local", base, base)]:
        with pytest.raises(ValueError):
            changeset.diff(root, event, previous, tip)
    clone = tmp_path_factory.mktemp("shallow")
    git(root, "clone", "-q", "--depth=1", root.as_uri(), str(clone))
    for event, previous in [("push", base), ("schedule", ""), ("pull_request", "missing")]:
        with pytest.raises(subprocess.CalledProcessError):
            changeset.diff(clone, event, previous, head)


def test_gitlink_is_not_a_file(repo):
    root, base = repo
    git(root, "update-index", "--add", "--cacheinfo", f"160000,{base},nested")
    git(root, "commit", "-qm", "gitlink")
    with pytest.raises(ValueError, match="unsupported change"):
        changeset.diff(root, "push", base, "HEAD")


def test_multiple_merge_bases_are_ambiguous(repo):
    root, base = repo
    tree = git(root, "rev-parse", "HEAD^{tree}")

    def child(label, *parents):
        args = [arg for parent in parents for arg in ("-p", parent)]
        return git(root, "commit-tree", tree, *args, "-m", label)

    left = child("left", base)
    right = child("right", base)
    tip = child("tip", left, right)
    other = child("other", right, left)
    git(root, "checkout", "--detach", "-q", tip)
    with pytest.raises(ValueError, match="unique merge base"):
        changeset.diff(root, "pull_request", other, tip)
    assert changeset.revisions(root, "schedule", "", tip) == (left, tip)
