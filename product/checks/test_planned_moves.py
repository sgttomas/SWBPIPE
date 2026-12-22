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
    prepare_index(tmp_path, ROOT, SEED)
    return tmp_path


def prepare_index(target, source, revision):
    structure.source(source, revision)
    for path in (*RUST, *WINDOW, "README.md"):
        changeset.git(source, "cat-file", "blob", f"{revision}:{path}")
    git(target, "clone", "--quiet", "--shared", "--no-checkout", str(source), ".")
    git(target, "read-tree", revision)


def put(root, path, data, mode="100644"):
    oid = git(root, "hash-object", "-w", "--stdin", data=data)
    git(root, "update-index", "--add", "--cacheinfo", mode, oid, path)


def drop(root, *paths):
    git(root, "update-index", "--force-remove", "--", *paths)


def save(root, *parents):
    args = [arg for p in parents for arg in ("-p", p)]
    return git(root, "commit-tree", git(root, "write-tree", "--missing-ok"), *args, "-m", "trial")


def transfer(root, source, destination, revision=SEED):
    data = changeset.git(root, "cat-file", "blob", f"{revision}:{source}")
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
        history = git(index, "log", "--follow", "--format=", "--name-status", f"{lineage.BASELINE}..{moved}", "--", dest)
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


def test_planned_moves_in_partial_checkout_after_source_retirement(tmp_path, monkeypatch):
    origin, runner, trial = (tmp_path / name for name in ("origin", "runner", "trial"))
    origin.mkdir()
    git(origin, "init", "-q")
    git(origin, "config", "uploadpack.allowFilter", "true")
    git(origin, "config", "uploadpack.allowAnySHA1InWant", "true")
    put(origin, structure.RECORD, structure.source(ROOT, SEED).encode())
    put(origin, "README.md", b"original")
    for old, dest in (RUST, WINDOW):
        for path in (old, dest):
            put(origin, path, changeset.git(ROOT, "cat-file", "blob", f"{SEED}:{path}"))
        put(origin, str(Path(dest).with_name("unrelated.txt")), b"other bytes")
    original = save(origin)
    git(origin, "read-tree", "--empty")
    put(origin, structure.RECORD, b"later structure")
    retired = save(origin, original)
    git(origin, "update-ref", "HEAD", retired)
    # Why: This trial reads retired blobs on demand from its disposable local history.
    monkeypatch.setenv("GIT_ALLOW_PROTOCOL", "file")
    monkeypatch.delenv("GIT_NO_LAZY_FETCH", raising=False)
    git(tmp_path, "clone", "-q", "--filter=blob:none", origin.as_uri(), str(runner))
    assert git(runner, "config", "remote.origin.partialclonefilter") == "blob:none"
    assert "?" in git(runner, "rev-list", "--objects", "--missing=print", original)
    monkeypatch.setattr(lineage, "BASELINE", original)
    monkeypatch.setattr(lineage, "_SEED", original)
    trial.mkdir()
    prepare_index(trial, runner, original)
    drop(trial, RUST[1], WINDOW[1])
    cleared = save(trial, original)
    for source, dest in (RUST, WINDOW):
        transfer(trial, source, dest, original)
    moved = save(trial, cleared)
    _, result = compare(trial, original, moved)
    assert lineage.report(result)["count"] == 2
    assert "?" in git(runner, "rev-list", "--objects", "--missing=print", original)


def test_application_entry_pair_on_a_merge_push(index):
    native, client = "product/app/src/lib.rs", "product/app/index.ts"
    drop(index, native, client)
    removed = save(index, SEED)
    transfer(index, RUST[0], native)
    transfer(index, WINDOW[0], client)
    moved = save(index, removed)
    git(index, "read-tree", SEED)
    put(index, "separate.txt", b"other change")
    previous = save(index, SEED)
    git(index, "read-tree", moved)
    put(index, "separate.txt", b"other change")
    head = save(index, previous, moved)
    _, rows = compare(index, previous, head)
    assert {(r.old_path, r.path) for r in rows if r.path} == {(RUST[0], native), (WINDOW[0], client)}
    assert all(not r.added for r in rows)


def test_placeholder_removed_by_a_merge_is_not_a_separate_retirement(index):
    source, dest = RUST
    side = save(index, SEED)
    drop(index, dest)
    cleared = save(index, SEED, side)
    transfer(index, source, dest)
    raw, rows = compare(index, SEED, save(index, cleared))
    assert raw == rows


def test_symlink_is_not_a_committed_structure_record(index):
    put(index, structure.RECORD, structure.source(index, SEED).encode(), "120000")
    base = save(index, SEED)
    drop(index, RUST[1])
    cleared = save(index, base)
    transfer(index, *RUST)
    with pytest.raises(ValueError, match="regular file"):
        compare(index, base, save(index, cleared))


def test_entry_moved_before_the_seed_revision_has_no_credit(index):
    earlier = "8dfb066308b52875ea1beab038072ecf29ce507f"
    git(index, "read-tree", earlier)
    drop(index, RUST[1])
    removed = save(index, earlier)
    transfer(index, *RUST)
    side = save(index, removed)
    git(index, "read-tree", SEED)
    transfer(index, *RUST)
    raw, rows = compare(index, SEED, save(index, SEED, side))
    assert raw == rows


@pytest.mark.parametrize("entry,manifest", [
    (RUST, ("core/units/Cargo.toml", "product/crates/units/Cargo.toml")),
    (WINDOW, ("apps/desktop/package.json", "product/window/tables/package.json")),
])
@pytest.mark.parametrize("mixed", [False, True])
def test_preserved_history_and_source_attribution_are_separate(index, entry, manifest, mixed):
    for path in manifest:
        changeset.git(ROOT, "cat-file", "blob", f"{SEED}:{path}")
    drop(index, entry[1])
    prior = SEED if mixed else save(index, SEED)
    drop(index, manifest[1])
    cleared = save(index, prior)
    for source, dest in (entry, manifest):
        transfer(index, source, dest)
    moved = save(index, cleared)
    for source, dest in (entry, manifest):
        history = git(index, "log", "--follow", "--format=", "--name-status",
                      f"{lineage.BASELINE}..{moved}", "--", dest)
        assert f"R100\t{source}\t{dest}" in history
    raw, rows = compare(index, SEED, moved)
    assert lineage.report(rows)["count"] == int(not mixed)
    if mixed:
        assert rows == raw and any(r.path == entry[1] and r.added for r in rows)
    else:
        row, = [r for r in rows if r.path == entry[1]]
        assert row.old_path == entry[0] and not row.added


@pytest.mark.parametrize("where", ["base", "synced", "candidate", "after-move"])
def test_merging_a_branch_that_predates_the_workspace(index, where):
    earlier = "06938fa0e047a3a439d1801e872ff923d795b163"
    git(index, "read-tree", earlier)
    put(index, "note", b"earlier branch")
    older = save(index, earlier)
    git(index, "read-tree", SEED)
    put(index, "note", b"earlier branch")
    base = SEED
    if where == "base":
        base = parent = save(index, SEED, older)
    elif where == "synced":
        sync = save(index, older, SEED)
        base = parent = save(index, SEED, sync)
    elif where == "candidate":
        parent = save(index, older, SEED)
    else:
        git(index, "read-tree", SEED)
        parent = SEED
    drop(index, RUST[1])
    cleared = save(index, parent)
    transfer(index, *RUST)
    tip = save(index, cleared)
    if where == "after-move":
        put(index, "note", b"earlier branch")
        tip = save(index, tip, older)
    _, rows = compare(index, base, tip)
    assert lineage.report(rows)["moves"] == [
        {"source": RUST[0], "destination": RUST[1], "changed_lines": 0}
    ]


@pytest.mark.parametrize("action", ["created", "changed", "removed"])
def test_other_parent_cannot_restore_or_introduce_a_placeholder(index, action):
    if action == "created":
        parent = "06938fa0e047a3a439d1801e872ff923d795b163"
        git(index, "read-tree", parent)
        put(index, RUST[1], b"")
    else:
        parent = SEED
        if action == "changed":
            put(index, RUST[1], b"other content")
        else:
            drop(index, RUST[1])
    other = save(index, parent)
    git(index, "read-tree", SEED)
    base = save(index, SEED, other)
    drop(index, RUST[1])
    cleared = save(index, base)
    transfer(index, *RUST)
    raw, rows = compare(index, base, save(index, cleared))
    assert rows == raw


def test_an_older_parent_does_not_disqualify_any_of_the_original_entries(index):
    earlier = "06938fa0e047a3a439d1801e872ff923d795b163"
    git(index, "read-tree", earlier)
    put(index, "note", b"older branch")
    old = save(index, earlier)
    git(index, "read-tree", SEED)
    put(index, "note", b"older branch")
    base = save(index, SEED, old)
    tree = lineage._tree(index, base)
    entries = lineage._planned_seeds(index, base, tree)
    assert sum(p.endswith("/src/lib.rs") for p in entries) == 21
    assert sum(p.endswith("/index.ts") for p in entries) == 4
    assert len(entries) == 25


def test_planned_roots_cannot_exchange_identical_placeholders(index):
    record = structure.source(index, SEED)
    left, right = "`product/window/tables/`", "`product/window/view3d/`"
    swapped = record.replace(left, "TEMP_ROOT").replace(right, left).replace("TEMP_ROOT", right)
    assert swapped != record
    put(index, structure.RECORD, swapped.encode())
    base = save(index, SEED)
    drop(index, WINDOW[1])
    cleared = save(index, base)
    transfer(index, *WINDOW)
    raw, rows = compare(index, base, save(index, cleared))
    assert raw == rows


def test_temporary_content_after_removal_breaks_the_proof(index):
    drop(index, WINDOW[1])
    cleared = save(index, SEED)
    put(index, WINDOW[1], b"other implementation")
    unrelated = save(index, cleared)
    drop(index, WINDOW[1])
    empty = save(index, unrelated)
    transfer(index, *WINDOW)
    raw, rows = compare(index, SEED, save(index, empty))
    assert raw == rows


def test_separate_retirement_on_a_merged_branch_remains_valid(index):
    drop(index, WINDOW[1])
    removed = save(index, SEED)
    git(index, "read-tree", SEED)
    put(index, "note", b"parallel")
    previous = save(index, SEED)
    drop(index, WINDOW[1])
    joined = save(index, previous, removed)
    transfer(index, *WINDOW)
    _, rows = compare(index, previous, save(index, joined))
    assert lineage.report(rows)["count"] == 1


def test_earlier_workspace_alone_is_not_the_seed(index):
    previous = "8dfb066308b52875ea1beab038072ecf29ce507f"
    git(index, "read-tree", previous)
    drop(index, RUST[1])
    cleared = save(index, previous)
    transfer(index, *RUST)
    raw, rows = compare(index, previous, save(index, cleared))
    assert raw == rows
