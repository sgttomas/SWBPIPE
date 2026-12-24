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
    for event in ("local", "push"):
        assert [c.path or c.old_path for c in changeset.diff(root, event, other, head)] == [
            "elsewhere", "first", "second"]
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
    with pytest.raises(subprocess.CalledProcessError):
        changeset.diff(root, "pull_request", "missing", head)
    clone = tmp_path_factory.mktemp("shallow")
    git(root, "clone", "-q", "--depth=1", root.as_uri(), str(clone))
    for event, previous in [("push", base), ("schedule", "")]:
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


def test_context_environment_and_path_order(repo, monkeypatch):
    root, base = repo
    (root / "source").write_bytes(b"one\ntwo\nchanged\nfour\nfive\n")
    (root / "another").touch()
    head = save(root)
    (root / "sort").write_text("source\n")
    git(root, "config", "diff.orderFile", str(root / "sort"))
    for option in ("-u3", "--unified=1"):
        monkeypatch.setenv("GIT_DIFF_OPTS", option)
        changes = changeset.diff(root, "local", base, head)
        assert {c.path: c.added for c in changes} == {"another": set(), "source": {3}}
        assert [c.path for c in changes] == ["another", "source"]


def test_binary_to_text_has_no_prior_text_lines(repo):
    root, _ = repo
    path = root / "source"
    path.write_bytes(b"\x00header\nold bytes\nthird line\n")
    binary = save(root)
    path.write_bytes(b"header\nold bytes\nthird line\n")
    head = save(root)
    row, = changeset.between(root, binary, head)
    assert row.added == {1, 2, 3}


def test_between_only_accepts_commits(repo):
    root, base = repo
    (root / "staged").touch()
    git(root, "add", "staged")
    (root / "source").write_bytes(b"unstaged")
    for invalid in ("--cached", "-R", "-M", base + "...HEAD", "HEAD:source", "", "0" * 40):
        for left, right in [(invalid, base), (base, invalid)]:
            with pytest.raises((ValueError, subprocess.CalledProcessError)):
                changeset.between(root, left, right)


def test_original_blobs_even_with_local_git_replacements(repo):
    root, base = repo
    (root / "source").write_bytes(b"candidate\n")
    head = save(root)
    git(root, "replace", head, base)
    change, = changeset.diff(root, "push", base, head)
    assert change.new == b"candidate\n" and change.added == {1}


def test_required_history_and_explicit_bases(repo):
    root, base = repo
    for event in ("schedule", "workflow_dispatch"):
        with pytest.raises(subprocess.CalledProcessError):
            changeset.diff(root, event, "", base)
    for event in ("local", "push", "pull_request", "merge_group", "schedule", "workflow_dispatch"):
        with pytest.raises(ValueError, match="nonzero"):
            changeset.diff(root, event, "0" * 40, base)
    unrelated = git(root, "commit-tree", "HEAD^{tree}", "-m", "unrelated")
    with pytest.raises(subprocess.CalledProcessError):
        changeset.diff(root, "pull_request", unrelated, base)
    assert changeset.diff(root, "local", unrelated, base) == []


def test_shallow_clone_can_hide_the_nearest_common_ancestor(repo, tmp_path_factory):
    root, base = repo
    (root / "source").write_bytes(b"upstream")
    common = save(root)
    (root / "upstream").touch()
    upstream = save(root)
    git(root, "checkout", "-qb", "topic", common)
    for n in range(3):
        (root / f"topic-{n}").touch()
        save(root)
    git(root, "checkout", "-qb", "candidate", base)
    (root / "candidate").touch()
    save(root)
    git(root, "merge", "-qm", "join", "topic")
    (root / "source").write_bytes(b"one\ntwo\nthree\nfour\nfive\n")
    head = save(root)
    assert changeset.revisions(root, "pull_request", upstream, head) == (common, head)
    git(root, "branch", "-d", "topic")
    clone = tmp_path_factory.mktemp("incomplete")
    git(root, "clone", "-q", "--depth=4", "--no-single-branch", root.as_uri(), str(clone))
    assert git(clone, "merge-base", upstream, head) == base
    for event in ("pull_request", "merge_group"):
        with pytest.raises(ValueError, match="shallow"):
            changeset.diff(clone, event, upstream, head)


def test_checkout_and_blob_names_are_unambiguous(repo, tmp_path_factory, monkeypatch):
    root, base = repo
    (root / "source").write_bytes(b"edited")
    head = save(root)
    (root / git(root, "rev-parse", base + ":source")).touch()
    unrelated = tmp_path_factory.mktemp("other")
    git(unrelated, "init", "-q")
    monkeypatch.setenv("GIT_DIR", str(unrelated / ".git"))
    row, = changeset.diff(root, "push", base, head)
    assert row.new == b"edited" and row.added == {1}


@pytest.mark.parametrize("via_env", [False, True])
def test_local_grafts_cannot_remove_paths_from_a_comparison(repo, monkeypatch, via_env):
    root, base = repo
    (root / "source").write_bytes(b"upstream")
    common = save(root)
    (root / "upstream").touch()
    upstream = save(root)
    git(root, "checkout", "-qb", "topic", common)
    (root / "topic").touch()
    topic = save(root)
    git(root, "checkout", "-qb", "candidate", base)
    (root / "candidate").touch()
    save(root)
    git(root, "merge", "-qm", "join", "topic")
    (root / "source").write_bytes(b"one\ntwo\nthree\nfour\nfive\n")
    head = save(root)
    graft = root / ".git/info/grafts"
    if via_env:
        graft = root / "alternate"
        monkeypatch.setenv("GIT_GRAFT_FILE", str(graft))
    graft.parent.mkdir(exist_ok=True)
    graft.write_text(topic + "\n")
    for event in ("pull_request", "merge_group"):
        assert changeset.revisions(root, event, upstream, head) == (common, head)
        assert {c.path for c in changeset.diff(root, event, upstream, head)} == {"candidate", "source", "topic"}


def test_negation_cannot_reverse_a_comparison(repo):
    root, base = repo
    (root / "added").touch()
    head = save(root)
    for negated in ("^HEAD", "^" + base, "^" + head):
        with pytest.raises(ValueError):
            changeset.commit(root, negated)
        with pytest.raises(ValueError):
            changeset.between(root, base, negated)
        with pytest.raises(ValueError):
            changeset.revisions(root, "push", negated, head)


def test_missing_blob_names_the_problem(repo):
    root, _ = repo
    with pytest.raises(ValueError, match="missing Git blob"):
        changeset._blobs(root, {"1" * len(git(root, "rev-parse", "HEAD"))})


TEXT = "".join(f"line {n}\n" for n in range(40))


def place(root, removed=(), **files):
    """Commit files by their first name, with the given removals."""
    for name in removed:
        (root / name).unlink()
    for name, text in files.items():
        (root / name).write_text(text)
    return save(root)


def names(root, base, path):
    return changeset.earlier_names(root, base, changeset.commit(root, "HEAD"), path)


@pytest.fixture
def lines(tmp_path, monkeypatch):
    """A first move that both lines share, then a second on one line, while the other never has the last name."""
    monkeypatch.setenv("GIT_COMMITTER_DATE", "2026-01-01T00:00:00Z")
    git(tmp_path, "init", "-q", "-b", "work")
    base = place(tmp_path, first=TEXT, other="other\n")
    place(tmp_path, ["first"], early=TEXT)
    git(tmp_path, "switch", "-qc", "moved")
    place(tmp_path, ["early"], middle=TEXT.replace("line 7\n", "changed\n"))
    place(tmp_path, ["middle"], last=TEXT.replace("line 7\n", "changed\n"))
    # Why: Dated after the moves, this commit makes git log --follow of Git 2.55 lose names.
    monkeypatch.setenv("GIT_COMMITTER_DATE", "2026-01-02T00:00:00Z")
    git(tmp_path, "switch", "-q", "work")
    place(tmp_path, other="changed\n")
    return tmp_path, base


@pytest.mark.parametrize("ours, theirs", [("work", "moved"), ("moved", "work")])
def test_every_name_survives_a_merge_with_a_line_that_never_had_the_last_one(lines, ours, theirs):
    root, base = lines
    before_last = git(root, "rev-parse", "moved~1")
    git(root, "switch", "-q", ours)
    git(root, "merge", "-q", "--no-edit", theirs)
    assert names(root, base, "last") == {"first", "early", "middle"}
    place(root, last=TEXT + "later\n")
    assert names(root, base, "last") == {"first", "early", "middle"}
    assert names(root, before_last, "last") == {"middle"}


# Why: git log --follow of Git 2.56 loses the first name when the merge's first parent is a line that deleted the file.
@pytest.mark.parametrize("parents", [("moved", "work"), ("work", "moved")])
def test_every_name_survives_a_merge_with_a_line_that_deleted_the_file(lines, monkeypatch, parents):
    root, base = lines
    place(root, early=TEXT + "later\n")
    monkeypatch.setenv("GIT_COMMITTER_DATE", "2026-01-01T00:00:00Z")
    place(root, ["early"])
    monkeypatch.setenv("GIT_COMMITTER_DATE", "2026-01-03T00:00:00Z")
    merge = git(root, "commit-tree", "moved^{tree}", "-p", parents[0], "-p", parents[1], "-m", "merge")
    git(root, "reset", "-q", "--hard", merge)
    assert names(root, base, "last") == {"first", "early", "middle"}


def test_a_file_that_only_another_line_had_under_the_name_does_not_count(lines):
    root, base = lines
    place(root, ["other"], stray="stray\n" * 9)
    place(root, ["stray"], last="stray\n" * 9)
    place(root, ["last"])
    git(root, "switch", "-q", "moved")
    git(root, "merge", "-q", "--no-edit", "work")
    assert names(root, base, "last") == {"first", "early", "middle"}


def test_names_from_both_lines_and_from_a_move_inside_a_merge_are_found(lines):
    root, base = lines
    git(root, "switch", "-qc", "renamed", base)
    place(root, ["first"], aside=TEXT)
    place(root, ["aside"], last=TEXT.replace("line 7\n", "changed\n"))
    git(root, "merge", "-q", "--no-edit", "moved")
    assert names(root, base, "last") == {"first", "early", "middle", "aside"}
    git(root, "merge", "-q", "--no-commit", "work")
    git(root, "mv", "last", "inside")
    git(root, "commit", "-qm", "merge")
    assert names(root, base, "inside") == {"first", "early", "middle", "aside", "last"}
    first, second = git(root, "rev-parse", "HEAD^1", "HEAD^2").split()
    git(root, "reset", "-q", "--hard", git(root, "commit-tree", "HEAD^{tree}", "-p", second, "-p", first, "-m", "merge"))
    assert {"middle", "aside", "last"} <= names(root, base, "inside")


@pytest.mark.parametrize("swap", [False, True])
def test_a_file_moved_over_another_inside_a_merge_keeps_its_names(lines, swap):
    root, base = lines
    place(root, ["early"], target="a short stub\n")
    parents = [git(root, "rev-parse", "HEAD"), git(root, "rev-parse", "moved")][::-1 if swap else 1]
    git(root, "switch", "-q", "moved")
    (root / "last").rename(root / "target")
    git(root, "add", "-A")
    merge = git(root, "commit-tree", git(root, "write-tree"), "-p", parents[0], "-p", parents[1], "-m", "merge")
    git(root, "reset", "-q", "--hard", merge)
    assert names(root, base, "target") == {"first", "early", "middle", "last"}


def test_a_rename_limit_does_not_hide_a_move(lines):
    root, base = lines
    git(root, "config", "diff.renameLimit", "1")
    git(root, "switch", "-q", "moved")
    moved = {f"to{n}": "".join(f"{n} row {k}\n" for k in range(40)) for n in range(3)}
    place(root, **{name.replace("to", "from"): text for name, text in moved.items()})
    place(root, [name.replace("to", "from") for name in moved], **{name: text + "later\n" for name, text in moved.items()})
    assert [names(root, base, name) for name in moved] == [{"from0"}, {"from1"}, {"from2"}]


def test_a_copy_of_a_file_that_stays_still_names_its_source(lines):
    root, base = lines
    place(root, copy=TEXT + "more\n")
    assert names(root, base, "copy") == {"early", "first"}


def test_a_path_deleted_and_added_again_is_another_file(lines):
    root, base = lines
    git(root, "switch", "-q", "moved")
    place(root, ["last"])
    place(root, last="".join(f"new {n}\n" for n in range(40)))
    assert names(root, base, "last") == set()
    git(root, "merge", "-q", "--no-edit", "work")
    assert names(root, base, "last") == set()


def test_a_file_that_returns_with_the_same_bytes_keeps_its_names(lines):
    root, base = lines
    git(root, "switch", "-q", "moved")
    kept = (root / "last").read_text()
    place(root, ["last"])
    place(root, other="between\n")
    place(root, last=kept)
    place(root, last=kept + "later\n")
    assert names(root, base, "last") == {"first", "early", "middle"}
    place(root, ["last"])
    place(root, last=kept.replace("line", "row"))
    assert names(root, base, "last") == set()


@pytest.mark.parametrize("in_a_merge", [False, True])
def test_bytes_that_return_over_another_file_keep_their_names(lines, in_a_merge):
    root, base = lines
    git(root, "switch", "-q", "moved")
    kept = (root / "last").read_text()
    place(root, ["last"])
    side = place(root, other="between\n")
    git(root, "reset", "-q", "--hard", "HEAD^")
    stub = place(root, last="a short stub\n")
    assert names(root, base, "last") == set()
    place(root, last=kept)
    if in_a_merge:
        git(root, "reset", "-q", "--hard", git(root, "commit-tree", "HEAD^{tree}", "-p", stub, "-p", side, "-m", "merge"))
    assert names(root, base, "last") == {"first", "early", "middle"}


@pytest.mark.parametrize("text, known", [
    (TEXT.replace("line 7\n", "changed\n") + "// restored\n", True), (TEXT[len(TEXT) // 3:], True), (TEXT[-len(TEXT) // 3:], False)])
def test_a_file_that_returns_half_alike_keeps_its_names(lines, text, known):
    root, base = lines
    git(root, "switch", "-q", "moved")
    place(root, ["last"])
    place(root, last=text)
    assert names(root, base, "last") == ({"first", "early", "middle"} if known else set())


def test_a_file_written_afresh_on_another_line_keeps_the_names_of_the_deleted_one(lines):
    root, base = lines
    git(root, "switch", "-q", "moved")
    kept = (root / "last").read_text()
    deleted = place(root, ["last"])
    git(root, "switch", "-q", "work")
    fresh = place(root, last=kept.replace("line 9\n", "ninth\n"))
    git(root, "reset", "-q", "--hard", git(root, "commit-tree", fresh + "^{tree}", "-p", deleted, "-p", fresh, "-m", "merge"))
    assert names(root, base, "last") >= {"first", "early", "middle"}


def test_a_file_deleted_inside_a_merge_and_restored_keeps_its_names(lines):
    root, base = lines
    git(root, "switch", "-q", "moved")
    kept, fork = (root / "last").read_text(), git(root, "rev-parse", "HEAD")
    side = place(root, other="one\n")
    git(root, "reset", "-q", "--hard", fork)
    place(root, ["last"])
    git(root, "reset", "-q", "--hard", git(root, "commit-tree", "HEAD^{tree}", "-p", side, "-p", fork, "-m", "merge"))
    place(root, last=kept)
    assert names(root, base, "last") == {"first", "early", "middle"}


@pytest.mark.parametrize("in_a_merge", [False, True])
def test_a_file_moved_over_one_that_every_parent_had_keeps_its_names(lines, in_a_merge):
    root, base = lines
    git(root, "switch", "-q", "moved")
    fork = place(root, target="a short stub\n", spare="unlike\n" * 9)
    side = place(root, other="one\n")
    git(root, "reset", "-q", "--hard", fork)
    (root / "last").replace(root / "target")
    place(root, ["spare"])
    if in_a_merge:
        git(root, "reset", "-q", "--hard", git(root, "commit-tree", "HEAD^{tree}", "-p", side, "-p", fork, "-m", "merge"))
    assert names(root, base, "target") == {"first", "early", "middle", "last"}


def test_a_path_that_never_moved_or_is_absent_has_no_earlier_name(lines):
    root, base = lines
    assert names(root, base, "other") == names(root, base, "first") == names(root, base, "never") == set()
    git(root, "switch", "-q", "moved")
    assert names(root, base, "early") == names(root, base, "") == set()


def test_unusual_names_are_read_and_a_moving_head_is_refused(repo):
    root, base = repo
    odd = "é space\ttab\nline"
    (root / "source").rename(root / odd)
    save(root)
    assert names(root, base, odd) == {"source"}
    header = f"{'a' * 40} {'b' * 40}\nname"
    (root / odd).rename(root / header)
    save(root)
    assert names(root, base, header) == {"source", odd}
    with pytest.raises(ValueError, match="commit object ID"):
        changeset.earlier_names(root, base, "HEAD", header)
    with pytest.raises(ValueError, match="commit object ID"):
        changeset.earlier_names(root, "HEAD~1", changeset.commit(root, "HEAD"), header)
