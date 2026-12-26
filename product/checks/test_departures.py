from dataclasses import replace
from functools import cache
from itertools import permutations
import json
from pathlib import Path
from types import SimpleNamespace
from unittest.mock import patch

import pytest

from product.checks import departures, order, structure


def policy():
    # Exercise the whole lifetime even once real records have been added.
    text = structure.source(Path(__file__).resolve().parents[2])
    return "\n".join(line.rsplit("|", 2)[0] + "| planned |" if line.startswith("| D-") else line
                      for line in text.splitlines())


def live(rows, key, *paths):
    return {**rows, key: replace(rows[key], state="live", paths=frozenset(paths))}


def close(rows, key):
    return {**rows, key: replace(rows[key], state="closed", paths=frozenset(), shared=frozenset())}


def test_path_only_and_trim():
    rows = departures.parse(policy())
    key = ("D-7", "DEL-06-03")
    a, b = "product/crates/operations/a.rs", "product/crates/operations/b.rs"
    pair = live(rows, key, a, b)
    one = live(rows, key, b)
    gone = close(pair, key)
    assert departures.check(rows, pair, {a, b}) == [pair[key]]
    assert departures.check(pair, one, {b}) == [one[key]]
    assert departures.check(one, gone, set()) == []
    for before, after, files in [(pair, one, {a, b}), (pair, pair, {b}), (pair, gone, {a}),
                                 (pair, rows, set()), (gone, one, {b})]:
        with pytest.raises(ValueError):
            departures.check(before, after, files)


def test_distinct_vocabulary_and_self_weight_retirements():
    rows = departures.parse(policy())
    keys = [key for key in rows if key[0] == "D-9"]
    assert {key[1] for key in keys} == {"DEL-03-07", "DEL-06-03", "DEL-08-01"}
    paths = {key: f"product/checks/detached/{key[1]}.rs" for key in keys}
    for key in keys:
        assert not rows[key].operation
        rows = live(rows, key, paths[key])
    with pytest.raises(ValueError, match="overlapping"):
        departures.check(rows, live(rows, keys[0], paths[keys[0]], paths[keys[1]]), set(paths.values()))
    for order in permutations(keys):
        before = rows
        present = set(paths.values())
        for key in order:
            after = close(before, key)
            with pytest.raises(ValueError, match="surviving"):
                departures.check(before, after, present)
            present.remove(paths[key])
            assert len(departures.check(before, after, present)) == len(present)
            with pytest.raises(ValueError, match="revived"):
                departures.check(after, before, present | {paths[key]})
            before = after


def test_identity_and_permission_are_not_replaceable_by_a_patch_to_a_live_record():
    text = policy()
    rows = departures.parse(text)
    line = next(row for row in text.splitlines() if row.startswith("| D-9 "))
    with pytest.raises(ValueError, match="duplicate"):
        departures.parse(text.replace(line, line + "\n" + line))
    for change in ("", line.replace("| - |", "| add MOD-02 > MOD-11 |")):
        after = departures.parse(text.replace(line, change))
        with pytest.raises(ValueError):
            departures.check(rows, after, set())


@pytest.mark.parametrize("data", [
    {"paths": []}, {"paths": ["product/a", "product/a"]}, {"paths": ["product/../path"]},
    {"paths": ["product/thing.rs"], "unit": "product/crates/units"},
])
def test_missing_and_invalid_paths(data):
    text = policy()
    line = next(row for row in text.splitlines() if row.startswith("| D-1 "))
    with pytest.raises(ValueError):
        departures.parse(text.replace(line, line.replace("planned", json.dumps(data))))


def test_sparse_checkout_reads_the_base_and_relocated_path(tmp_path):
    import subprocess

    def git(*args):
        return subprocess.check_output(["git", "-c", "user.name=Test", "-c", "user.email=test@example.invalid",
                                        "-c", "commit.gpgsign=false", *args], cwd=tmp_path, text=True).strip()

    def commit():
        git("add", "-A")
        git("commit", "-qm", "trial")
        return git("rev-parse", "HEAD")

    git("init", "-q")
    record = tmp_path / "execution/PRODUCT_STRUCTURE.md"
    record.parent.mkdir()
    text = policy()
    row = next(r for r in text.splitlines() if r.startswith("| D-9 ") and "| DEL-06-03 " in r)
    original = "product/crates/model-records/detached/vocab.rs"
    moved = original.replace("vocab", "library")
    file = tmp_path / original
    file.parent.mkdir(parents=True)
    file.write_text("// detached test\n")
    record.write_text(text.replace(row, row.replace("planned", json.dumps({"paths": [original]}))))
    base = commit()
    file.rename(tmp_path / moved)
    record.write_text(record.read_text().replace(original, moved))
    commit()
    git("sparse-checkout", "set", "--no-cone", "/*", "!/execution/")
    assert not record.exists()
    before = departures.parse(structure.source(tmp_path, base))
    after = departures.parse(structure.source(tmp_path))
    tracked = set(git("ls-files", "--", "product").splitlines())
    assert departures.check(before, after, tracked)[0].paths == {moved}
    with pytest.raises(ValueError, match="missing"):
        departures.check(before, before, tracked)
    with pytest.raises(ValueError, match="surviving"):
        departures.check(before, after, tracked | {original})


ROOT = "product/crates/example/src/lib.rs"
NEXT = "product/crates/example/src/moved.rs"
KEY = ("D-1", "DEL-05-01")


def record(value, name="D-1"):
    text = policy()
    row = next(line for line in text.splitlines() if line.startswith(f"| {name} "))
    return departures.parse(text.replace(row, row.replace("planned", json.dumps(value))))


def shared(*markers, file=ROOT):
    return record({"paths": [file], "shared": {file: markers}})


def trial(before, after, source):
    return departures.check(before, after, set(source), read=source.__getitem__)


@pytest.mark.parametrize("declaration, marker", [
    (b"pub struct Model {}", "item:Model"),
    (b"enum Model { Value }", "item:Model"),
    (b"pub(crate) type Model = u32;", "item:Model"),
    (b"fn r#build() {}", "item:build"),
    (b"mod route;", "item:route"),
    (b'fn inspect() { emit("item", "ITEM_MOVED", "warning", "msg"); }', "diagnostic:ITEM_MOVED"),
    (b'fn inspect() { emit(ITEM_MOVED, /* reason */ "info"); }', "diagnostic:ITEM_MOVED"),
    (b'fn inspect() { emit(crate::ITEM_MOVED, r#"warning"#); }', "diagnostic:ITEM_MOVED"),
    (b'fn inspect() { emit(r"ITEM_MOVED", "info"); }', "diagnostic:ITEM_MOVED"),
    (b'fn inspect() { emit("ITEM_MOVED", #[cfg(all())] "warning"); }', "diagnostic:ITEM_MOVED"),
    (b'fn inspect() { emit((ITEM_MOVED), #[cfg(all())] (("info"))); }', "diagnostic:ITEM_MOVED"),
])
def test_remove_only_the_named_code_in_a_shared_file(declaration, marker):
    empty = departures.parse(policy())
    active = shared(marker)
    gone = close(empty, KEY)
    retained = b'// struct Model {}\nconst LABEL: &str = "fn build() {}";\nuse api::Model;\n'
    other = "product/crates/owner/src/lib.rs"
    assert trial(empty, active, {ROOT: declaration}) == [active[KEY]]
    with pytest.raises(ValueError, match="missing"):
        trial(active, active, {ROOT: retained})
    assert trial(active, gone, {ROOT: retained, other: declaration}) == []
    with pytest.raises(ValueError, match="surviving"):
        trial(active, gone, {ROOT: declaration})
    with pytest.raises(ValueError, match="surviving"):
        trial(active, gone, {NEXT: declaration})
    with pytest.raises(ValueError, match="surviving"):
        trial(active, gone, {ROOT: retained, "product/crates/example/tests/detached.rs": declaration})
    relocated = shared(marker, file=NEXT)
    assert trial(active, relocated, {ROOT: retained, NEXT: declaration}) == [relocated[KEY]]
    with pytest.raises(ValueError, match="surviving"):
        trial(active, relocated, {ROOT: declaration, NEXT: declaration})


def test_no_silent_narrowing_or_disappearance():
    both = shared("item:A", "item:B")
    one = shared("item:B")
    whole = record({"paths": [ROOT]})
    source = {ROOT: b"struct A; struct B;"}
    with pytest.raises(ValueError, match="surviving"):
        trial(whole, both, source)
    with pytest.raises(ValueError, match="surviving"):
        trial(both, one, source)
    with pytest.raises(ValueError, match="missing"):
        trial(both, both, {ROOT: b"struct B;"})
    with pytest.raises(ValueError, match="reader"):
        departures.check({}, both, {ROOT})
    with pytest.raises(ValueError, match="parse"):
        trial(both, close(whole, KEY), {ROOT: b"fn syntax("})
    assert trial(both, one, {ROOT: b"struct B;"}) == [one[KEY]]
    assert trial(both, close(whole, KEY), {ROOT: b"use records::{A, B};"}) == []


def test_mixed_record_keeps_whole_files_and_unchanged_permissions():
    mixed = record({"paths": [ROOT, NEXT], "shared": {ROOT: ["item:Plan"]}})
    target = close(departures.parse(policy()), KEY)
    with pytest.raises(ValueError, match="surviving"):
        trial(mixed, target, {ROOT: b"", NEXT: b""})
    assert trial(mixed, target, {ROOT: b""}) == []
    assert mixed[KEY].paths == {ROOT, NEXT}
    assert mixed[KEY].whole == {NEXT}
    assert not mixed[KEY].operation


@pytest.mark.parametrize("bad", [
    {}, [], {ROOT: []}, {ROOT: "item:R"}, {NEXT: ["item:R"]}, {ROOT: ["item:R", "item:R"]},
    {ROOT: ["item:*"]}, {ROOT: ["diagnostic:lower"]}, {ROOT: [None]}, {ROOT: ["item:"]},
])
def test_invalid_shared_record(bad):
    with pytest.raises(ValueError):
        record({"paths": [ROOT], "shared": bad})


@pytest.mark.parametrize("file, name", [
    (ROOT, "D-9"), ("product/crates/example/src/data.json", "D-1"),
    ("product/crates/example/tests/case.rs", "D-1"), ("product/reference/src/model.rs", "D-1"),
])
def test_detached_and_non_source_paths_are_whole(file, name):
    with pytest.raises(ValueError):
        record({"paths": [file], "shared": {file: ["item:Model"]}}, name)


def test_shared_definition_can_gain_whole_file_coverage():
    initial = shared("item:Model")
    mixed = record({"paths": [ROOT, NEXT], "shared": {ROOT: ["item:Model"]}})
    whole = record({"paths": [NEXT]})
    code = b"struct Model;"
    for previous in (initial, mixed):
        assert trial(previous, whole, {ROOT: b"use api::Model;", NEXT: code}) == [whole[KEY]]
        with pytest.raises(ValueError, match="surviving"):
            trial(previous, whole, {ROOT: code, NEXT: code})
    wider = record({"paths": [ROOT]})
    assert trial(initial, wider, {ROOT: code}) == [wider[KEY]]
    unrelated = record({"paths": [NEXT]}, name="D-4")
    with pytest.raises(ValueError, match="surviving"):
        trial(initial, {**unrelated, KEY: close(initial, KEY)[KEY]}, {ROOT: b"", NEXT: code})


@pytest.mark.parametrize("change", [
    "narrow", "close", "retain", "shared", "app", "window", "runner", "extract", "cross-narrow",
])
def test_order_follows_renamed_whole_files_in_sparse_checkout(tmp_path, change):
    import subprocess

    def git(*args):
        return subprocess.check_output(["git", "-c", "user.name=Test", "-c", "user.email=test@example.invalid",
                                        "-c", "commit.gpgsign=false", *args], cwd=tmp_path, text=True).strip()

    def commit(entry):
        record.write_text(text.replace(row, row.replace("planned", entry)))
        git("add", "-A")
        git("commit", "-qm", "trial")
        return git("rev-parse", "HEAD")

    git("init", "-q")
    record = tmp_path / structure.RECORD
    record.parent.mkdir()
    text = policy()
    parts, _ = structure.parse(text)
    graph = {p.path: {parts[dep].path for dep in p.dependencies} for p in parts.values()}
    row = next(r for r in text.splitlines() if r.startswith("| D-1 "))
    source = {"app": "app", "window": "window/tables", "runner": "runner"}.get(change, "crates/case-solving")
    destination = "crates/model-records" if change in {"extract", "cross-narrow"} else source
    old = f"product/{source}/src/records.rs"
    new = f"product/{destination}/src/dir/renamed.rs"
    (tmp_path / old).parent.mkdir(parents=True)
    (tmp_path / new).parent.mkdir(parents=True)
    (tmp_path / old).write_text("pub struct Model;\npub struct Element;\n")
    initial = {"paths": [old]}
    if change == "shared":
        initial["shared"] = {old: ["item:Model"]}
    base = commit(json.dumps(initial))
    (tmp_path / old).rename(tmp_path / new)
    data = {"paths": [new]}
    if change in {"narrow", "shared", "cross-narrow"}:
        data["shared"] = {new: ["item:Model"]}
    head = commit("closed" if change in {"close", "extract", "app", "window", "runner"} else json.dumps(data))
    git("sparse-checkout", "set", "--no-cone", "/*", "!/execution/")
    assert not record.exists()
    args = SimpleNamespace(event="pull_request", base=base, head=head)
    if change in {"retain", "shared", "extract"}:
        order.check(tmp_path, graph, args)
        if change == "shared":
            (tmp_path / new).rename(tmp_path / old)
            (tmp_path / new).symlink_to(tmp_path / old)
            with pytest.raises(ValueError, match="regular file"):
                order.check(tmp_path, graph, args)
    else:
        with pytest.raises(ValueError, match="narrowed|surviving"):
            order.check(tmp_path, graph, args)


def test_the_correction_of_d4_releases_only_its_own_entries():
    """Rebuild the uncorrected record from the live one, then drop every entry in turn on the real sources."""
    root = Path(__file__).resolve().parents[2]
    rows = departures.parse(structure.source(root))
    cases = "product/crates/case-solving/src/"
    origins = {cases + name + ".rs": cases + "preview_physics.rs" for name in ("exact_admission", "exact_combinations")}
    dropped = {(origins.get(file, file), marker) for file, marker in departures._CORRECTED_ITEMS if "/tests/" not in file}
    dropped |= {(cases + "preview_physics.rs", "item:empty_evidence")}
    corrected = rows[departures.D4]
    assert len(dropped) + len(departures._CORRECTED_FILES) == 28 and corrected.state == "live"

    # Why: Naming one of its items is what made preview_physics.rs a shared path in the uncorrected record.
    original = replace(corrected, paths=corrected.paths | departures._CORRECTED_FILES | {file for file, _ in dropped},
                       shared=corrected.shared | dropped)
    files = {path.relative_to(root).as_posix() for path in (root / "product").rglob("*")
             if path.is_file() and "node_modules" not in path.parts and "target" not in path.parts}
    contents = {}

    def read(file):
        return contents.get(file) or (root / file).read_bytes()

    # Why: Each trial reads the same two crates, and parsing them takes most of the time.
    parsed = cache(lambda file, source, find=departures.rust_items: list(find(file, source)))

    def trial(target, before=original):
        with patch.object(departures, "rust_items", parsed):
            return departures.check({departures.D4: before}, {departures.D4: target}, files, read=read)

    trial(corrected)
    for path in corrected.whole:
        with pytest.raises(ValueError, match="surviving"):
            trial(replace(corrected, paths=corrected.paths - {path}))
    for file, marker in corrected.shared:
        rest = corrected.shared - {(file, marker)}
        # Why: A file whose last named item leaves the record would otherwise be covered whole.
        paths = corrected.paths if any(f == file for f, _ in rest) else corrected.paths - {file}
        with pytest.raises(ValueError, match="surviving"):
            trial(replace(corrected, paths=paths, shared=rest))
    contents[cases + "skew.rs"] = b"fn gap_closure_exact() {}"
    with pytest.raises(ValueError, match="surviving item:gap_closure_exact dropped from record at .*skew.rs"):
        trial(corrected)
    contents.clear()
    files.discard(cases + "preview_physics.rs")
    closed = close(rows, departures.D4)[departures.D4]
    entries = [(frozenset({path}), frozenset()) for path in departures._CORRECTED_FILES]
    entries += [(frozenset({file}), frozenset({(file, marker)})) for file, marker in dropped]
    for paths, shared_items in entries:
        with pytest.raises(ValueError, match="surviving"):
            trial(closed, before=replace(corrected, paths=paths, shared=shared_items))
