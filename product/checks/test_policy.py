"""Exercise both sides of the routing decision with real Git trees."""
from collections import defaultdict
import json
from pathlib import Path
import subprocess

import pytest

from product.checks import changeset, policy, structure

ROOT = Path(__file__).resolve().parents[2]
SEED = "17a512f77c61319cc9ba611a4dcde509c9678da4"
KERNEL = "product/crates/solver-kernel"
SOURCE = KERNEL + "/src/lib.rs"
TABLE = "product/window/tables/index.ts"
SCOPE = "execution/PKG-01/DEL-01-02/ScopeOfWork.md"
NEEDS = "execution/PKG-01/DEL-01-02/deliverable.yaml"
DECLARATION = "id: DEL-01-02\nname: Selection\nneeds: []\ncode_paths: []\n"


def put(root, path, text):
    file = root / path
    file.parent.mkdir(parents=True, exist_ok=True)
    file.write_text(text, encoding="utf-8")


def commit(root):
    changeset.git(root, "add", "-A")
    changeset.git(root, "-c", "user.name=Test", "-c", "user.email=test@example.invalid",
                  "-c", "commit.gpgsign=false", "commit", "-qm", "revision")
    return changeset.commit(root, "HEAD")


@pytest.fixture
def repo(tmp_path):
    changeset.git(tmp_path, "init", "-q")
    put(tmp_path, structure.RECORD, structure.source(ROOT, SEED))
    put(tmp_path, policy.MAP, (ROOT / policy.MAP).read_text())
    put(tmp_path, SOURCE, "")
    put(tmp_path, TABLE, "export const value = 1;\n")
    put(tmp_path, NEEDS, DECLARATION)
    put(tmp_path, SCOPE, "Existing criterion")
    put(tmp_path, "product/reference/translator/test_once.py", "assert True\n")
    return tmp_path, commit(tmp_path)


def route(root, base):
    head = commit(root)
    result = policy.evaluate(root, base, head, changeset.between(root, base, head))
    assert result["head"] == head and result["base"] == base
    assert result["review_required"] is True
    assert sum(result["owners"].values()) == result["tracked"]
    grouped = defaultdict(set)
    for trigger in result["triggers"]:
        assert trigger["reason"].strip()
        grouped[trigger["path"]].add(trigger["trigger"])
    return grouped


def test_real_locations_partition_the_entire_tree():
    current = policy.inventory(ROOT, "HEAD")
    expected = changeset.git(ROOT, "ls-tree", "-rz", "--name-only", "HEAD").decode().split("\0")[:-1]
    assert current.owners.keys() == set(expected)
    assert current.owners[SOURCE] == "MOD-03"
    assert current.owners[TABLE] == "MOD-24"
    assert current.owners["product/reference/translator/models.py"] == "outside:product/reference/translator/"
    assert current.owners["product/Cargo.lock"] == "outside:workspace"
    assert current.owners["AGENTS.md"] == "outside:governance"


def test_unchanged_review_requirement_on_factual_only_changes(repo):
    root, base = repo
    put(root, NEEDS, DECLARATION.replace("needs: []", "needs: [{from: DEL-01-01, condition: Build}]"))
    assert not route(root, base)
    put(root, NEEDS, DECLARATION.replace("code_paths: []", "code_paths: [tools/ci/*]"))
    assert not route(root, base)
    put(root, NEEDS, DECLARATION.replace("Selection", "New commitment"))
    assert route(root, base)[NEEDS] == {5}


def test_old_and_new_ownership_and_interface_fallback(repo):
    root, base = repo
    record = structure.source(root)
    row = next(r for r in record.splitlines() if r.startswith("| MOD-03 |") and " | yes |" in r)
    put(root, structure.RECORD, record.replace(row, row.replace(" | yes |", " | no |")))
    put(root, SOURCE, "pub fn changed() {}")
    put(root, TABLE, "export const value = 2;")
    library = "product/crates/libraries/src/lib.rs"
    put(root, library, "pub fn read() {}")
    put(root, "AGENTS.md", "Changed authority")
    (root / SCOPE).unlink()
    old = "product/reference/translator/test_once.py"
    (root / old).unlink()
    put(root, "product/Cargo.lock", "locked")
    triggers = route(root, base)
    assert triggers[SOURCE] == {2, 4}
    assert triggers[structure.RECORD] == {2, 5}
    assert triggers[library] == {2}
    assert TABLE not in triggers
    assert triggers["AGENTS.md"] == {5}
    assert 3 in triggers[SCOPE] and triggers[old] == {1}
    assert triggers["product/Cargo.lock"] == {1, 2}


def test_control_edits_skips_and_reasoned_suppression(repo):
    root, base = repo
    for path, source in {
        "product/checks/selection.py": "pass",
        "product/window/tables/expected.json": "[]",
        "product/window/tables/.eslintrc.json": "{}",
        "product/window/tables/suite.ts": "it.skip('name', () => {});",
        "product/window/tables/data.py": "import plugin  # noqa: F401 - Registers the event handlers.",
        "product/crates/units/src/lib.rs": "#[ignore]\nfn ignored() {}",
        ".github/workflows/ci.yml": "steps: []",
    }.items():
        put(root, path, source)
    triggers = route(root, base)
    assert len(triggers) == 7 and all(1 in kinds for kinds in triggers.values())
    assert 5 in triggers[".github/workflows/ci.yml"]


def test_unmapped_and_invalid_ownership(repo):
    root, base = repo
    put(root, "product/unknown/site.rs", "")
    with pytest.raises(ValueError, match="unclassified path"):
        route(root, base)
    (root / "product/unknown/site.rs").unlink()
    put(root, "unspecified", "")
    with pytest.raises(ValueError, match="unclassified path"):
        route(root, base)


@pytest.mark.parametrize("path", ["tools/", "product/", KERNEL + "/", "../elsewhere/", ""])
def test_no_shadow_root_duplicate_or_escape(repo, path):
    root, base = repo
    data = json.loads((root / policy.MAP).read_bytes())
    data["other"] = [path]
    put(root, policy.MAP, json.dumps(data))
    with pytest.raises(ValueError):
        route(root, base)


def test_live_separate_and_joint_units(repo):
    root, base = repo
    plan = "product/crates/weight-plan"
    weight = plan + "/src/lib.rs"
    loads = KERNEL + "/src/loads.rs"
    owners = KERNEL + "/owners.json"
    put(root, weight, "")
    put(root, loads, "")
    put(root, owners, json.dumps({SOURCE: "MOD-03", loads: "MOD-05"}))
    record = structure.source(root)
    for name, data in [("D-5", {"unit": plan, "paths": [weight]}),
                       ("D-8", {"unit": KERNEL, "paths": [SOURCE], "owners": owners})]:
        line = next(s for s in record.splitlines() if s.startswith(f"| {name} |"))
        record = record.replace(line, line.replace("| planned |", f"| {json.dumps(data)} |"))
    put(root, structure.RECORD, record)
    triggers = route(root, base)
    assert {2, 4} <= triggers[weight] and {2, 4} <= triggers[owners]
    inventory = policy.inventory(root, "HEAD")
    assert inventory.owners[weight] == inventory.owners[loads] == "MOD-05"
    assert inventory.owners[SOURCE] == "MOD-03"
    put(root, KERNEL + "/src/missing.rs", "")
    with pytest.raises(ValueError, match="ownership"):
        route(root, base)


def test_move_and_demote_cannot_erase_old_obligations(repo):
    root, base = repo
    record = structure.source(root)
    row = next(r for r in record.splitlines() if r.startswith("| MOD-03 |") and " | yes |" in r)
    put(root, structure.RECORD, record.replace(row, row.replace(" | yes |", " | no |")))
    dest = "product/window/tables/moved.rs"
    (root / SOURCE).rename(root / dest)
    triggers = route(root, base)
    assert triggers[SOURCE] == {2, 4} and dest not in triggers
    for rev in (base, "HEAD"):
        names = changeset.git(root, "ls-tree", "-r", "--name-only", "-z", rev).decode().split("\0")[:-1]
        assert sorted(policy.inventory(root, rev).owners) == sorted(names)


def test_existing_check_inputs_and_governing_changes(repo):
    root, _ = repo
    spec = "product/window/tables/swbpipe-checks.json"
    data = "product/window/tables/cases.txt"
    put(root, spec, json.dumps({"checks": [{"id": "values", "argv": ["probe"], "inputs": [data]}]}))
    put(root, data, "10")
    put(root, "fixtures/original.json", "[]")
    put(root, "product/Cargo.lock", "old")
    put(root, "product/app/engine-revision", "old")
    put(root, "product/window/tables/src.ts", "test('value', () => {});")
    base = commit(root)
    (root / spec).unlink()
    put(root, data, "9")
    put(root, "fixtures/original.json", "[1]")
    put(root, "product/Cargo.lock", "new")
    put(root, "product/app/engine-revision", "new")
    put(root, "product/window/tables/src.ts", "export const value = 1;")
    put(root, SCOPE, "Changed verification")
    triggers = route(root, base)
    for path in (data, spec, "fixtures/original.json", "product/window/tables/src.ts"):
        assert 1 in triggers[path]
    assert 2 in triggers["product/Cargo.lock"] and 2 in triggers["product/app/engine-revision"]
    assert 3 in triggers[SCOPE]


def test_report_is_deterministic_and_never_approves(repo):
    root, base = repo
    put(root, TABLE, "export const value = 3;")
    head = commit(root)
    for rev in (base, head):
        changes = changeset.between(root, rev, head)
        report = policy.evaluate(root, rev, head, changes)
        assert not report["triggers"] and report["review_required"] is True
        assert policy.evaluate(root, rev, head, changes) == report
    put(root, TABLE, "export const value = 4; // eslint-disable-line no-magic-numbers -- Preserves file layout.")
    put(root, "product/crates/units/src/lib.rs", "#[ignore]\nfn ignored() {}")
    new = commit(root)
    changes = changeset.between(root, head, new)
    report = policy.evaluate(root, head, new, changes)
    assert any("suppression" in t["reason"] and t["path"] == TABLE for t in report["triggers"])
    assert any("skip" in t["reason"] for t in report["triggers"])
    assert policy.evaluate(root, head, new, list(reversed(changes))) == report
    (root / policy.MAP).unlink()
    with pytest.raises(subprocess.CalledProcessError):
        route(root, new)
