from dataclasses import replace
from itertools import permutations
import json
from pathlib import Path

import pytest

from product.checks import departures, structure


def policy():
    # Exercise the whole lifetime even once real records have been added.
    text = structure.source(Path(__file__).resolve().parents[2])
    return "\n".join(line.rsplit("|", 2)[0] + "| planned |" if line.startswith("| D-") else line
                      for line in text.splitlines())


def live(rows, key, *paths):
    return {**rows, key: replace(rows[key], state="live", paths=frozenset(paths))}


def close(rows, key):
    return {**rows, key: replace(rows[key], state="closed", paths=frozenset())}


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
