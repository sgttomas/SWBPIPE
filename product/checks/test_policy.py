"""Exercise both sides of the routing decision with real Git trees."""
from collections import defaultdict
import json
from pathlib import Path
import subprocess
import sys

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


def route(root, base, *, departure_paths=()):
    head = commit(root)
    result = policy.evaluate(root, base, head, changeset.between(root, base, head))
    assert result["head"] == head and result["base"] == base
    assert result["review_required"] is True
    assert sum(result["owners"].values()) == result["tracked"]
    for path in departure_paths:
        assert any(item["trigger"] == 2 and item["path"] == path and "departure" in item["reason"]
                   for item in result["triggers"])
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


def test_separate_weight_plan_and_independent_loads(repo):
    root, base = repo
    plan = "product/crates/weight-plan"
    weight = plan + "/src/lib.rs"
    loads = "product/crates/loads/src/lib.rs"
    put(root, weight, "")
    put(root, loads, "")
    put(root, SOURCE, "pub fn kernel() {}")
    record = structure.source(root)
    line = next(s for s in record.splitlines() if s.startswith("| D-5 |"))
    data = json.dumps({"unit": plan, "paths": [weight]})
    put(root, structure.RECORD, record.replace(line, line.replace("| planned |", f"| {data} |")))
    triggers = route(root, base, departure_paths=(weight,))
    assert {2, 4} <= triggers[weight] and 4 in triggers[loads]
    inventory = policy.inventory(root, "HEAD")
    assert inventory.owners[weight] == inventory.owners[loads] == "MOD-05"
    assert inventory.owners[SOURCE] == "MOD-03"
    live = changeset.commit(root, "HEAD")
    (root / weight).unlink()
    put(root, structure.RECORD, record.replace(line, line.replace("| planned |", "| closed |")))
    retired = route(root, live, departure_paths=(weight,))
    assert {2, 4} <= retired[weight]
    put(root, weight, "")
    with pytest.raises(ValueError, match="unclassified path"):
        route(root, live)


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
    data = "product/window/tables/model/view.ts"
    put(root, spec, json.dumps({"checks": [{"id": "values", "argv": ["probe"], "inputs": [data]}]}))
    put(root, data, "export const value = 10;")
    put(root, "fixtures/original.json", "[]")
    put(root, "product/Cargo.lock", "old")
    put(root, "product/app/engine-revision", "old")
    put(root, "product/window/tables/src.ts", "test('value', () => {});")
    base = commit(root)
    (root / spec).unlink()
    put(root, data, "export const value = 9;")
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


def flip_flag(record, name, previous, current):
    row = next(r for r in record.splitlines() if r.startswith(f"| {name} |") and f" | {previous} |" in r)
    return record.replace(row, row.replace(f" | {previous} |", f" | {current} |"))


@pytest.mark.parametrize("move", [False, True])
def test_demoting_module_cannot_hide_added_or_moved_in_source(repo, move):
    root, _ = repo
    old = "product/window/tables/plain.rs"
    put(root, old, "fn data() {}")
    base = commit(root)
    put(root, structure.RECORD, flip_flag(structure.source(root), "MOD-03", "yes", "no"))
    dest = KERNEL + "/src/plain.rs"
    if move:
        (root / old).rename(root / dest)
    else:
        put(root, dest, "fn added() {}")
    reasons = route(root, base)
    assert reasons[dest] == {2, 4}
    assert old not in reasons


def test_promotion_applies_to_a_removed_file(repo):
    root, base = repo
    put(root, structure.RECORD, flip_flag(structure.source(root), "MOD-24", "no", "yes"))
    (root / TABLE).unlink()
    assert route(root, base)[TABLE] == {4}


def test_removed_interface_still_covers_an_added_file(repo):
    root, base = repo
    record = structure.source(root)
    row = next(r for r in record.splitlines() if r.startswith("| IF-11 |"))
    put(root, structure.RECORD, record.replace(row, ""))
    added = "product/crates/libraries/src/added.rs"
    put(root, added, "pub fn added() {}")
    assert route(root, base)[added] == {2}


@pytest.mark.parametrize("add_declaration", [False, True])
def test_declaration_and_input_on_opposite_sides(repo, add_declaration):
    root, _ = repo
    decl = "product/window/tables/swbpipe-checks.json"
    data = "product/window/tables/model/view.ts"
    command = "product/window/tables/runner.py"
    files = {data: "export const value = 1;", command: "value = 1"}
    spec = json.dumps({"checks": [{
        "id": "sample", "argv": ["python3", command], "inputs": ["product/window/tables/model/**"],
    }]})
    before, after = (files, {decl: spec}) if add_declaration else ({decl: spec}, files)
    for path, content in before.items():
        put(root, path, content)
    base = commit(root)
    for path in before:
        (root / path).unlink()
    for path, content in after.items():
        put(root, path, content)
    put(root, "product/window/tables/view.ts", files[data])
    put(root, "product/window/tables/model_sibling/runner.py", files[command])
    assert route(root, base) == {decl: {1}, data: {1}, command: {1}}


def test_opposite_root_controls_when_a_path_does_not_exist(repo):
    root, base = repo
    record = structure.source(root)
    table_root = "product/window/tables"
    swapped = record.replace(KERNEL + "/", "TEMP_ROOT/").replace(table_root + "/", KERNEL + "/")
    put(root, structure.RECORD, swapped.replace("TEMP_ROOT/", table_root + "/"))
    added = KERNEL + "/src/added.rs"
    put(root, added, "pub fn added() {}")
    (root / TABLE).unlink()
    report = route(root, base)
    assert report[added] == report[TABLE] == {2, 4}


@pytest.mark.parametrize("delete", [True, False])
def test_changes_to_inline_tests_in_ordinary_source_files(repo, delete):
    root, _ = repo
    cases = {f"logic.{suffix}": "import test from 'node:test'; test('sample', () => {});"
             for suffix in ("mts", "cts", "cjs", "jsx", "ts", "tsx", "js", "mjs")}
    cases.update({"logic.py": "def test_rows():\n    if not rows(): raise ValueError()",
                  "logic.pyi": "def test_values() -> None: ...",
                  "other.py": "from unittest import TestCase\nclass Rows(TestCase): pass",
                  "logic.rs": "#[test]\nfn values() {}"})
    paths = {"product/window/tables/" + name: text for name, text in cases.items()}
    for path, data in paths.items():
        put(root, path, data)
    base = commit(root)
    for path in paths:
        if delete:
            (root / path).unlink()
        else:
            put(root, path, "")
    assert route(root, base) == {path: {1} for path in paths}


def test_review_includes_lint_and_build_configuration(repo):
    root, base = repo
    names = ("vite.config.ts", "playwright.config.ts", "biome.json", ".c8rc.json", "pyrightconfig.json",
             ".flake8", ".pylintrc", ".coveragerc", "setup.cfg", "tox.ini", "conftest.py", "deno.json")
    paths = ["product/window/tables/" + name for name in names] + ["docs/PRD.sha256"]
    for path in paths:
        put(root, path, "")
    reasons = route(root, base)
    assert all(1 in reasons[p] for p in paths)


def test_command_reports_only_complete_comparisons(repo, monkeypatch):
    root, _ = repo
    for path in (ROOT / "product/checks").glob("*.py"):
        if not path.name.startswith("test_"):
            put(root, "product/checks/" + path.name, path.read_text())
    base = commit(root)
    put(root, TABLE, "export const value = 2;")
    head = commit(root)

    def run(event, previous, candidate, code):
        result = subprocess.run(
            [sys.executable, "-B", "-m", "product.checks.policy", "--event", event,
             "--base", previous, "--head", candidate],
            cwd=root, capture_output=True, text=True)
        assert result.returncode == code, result.stderr
        data = json.loads(result.stdout)
        if code:
            assert set(data) == {"error"}
        return data

    clean = run("pull_request", base, head, 0)
    assert clean["head"] == head and clean["base"] == base
    assert clean["review_required"] is True and clean["triggers"] == []
    assert run("merge_group", base, head, 0) == clean
    run("unknown", base, head, 2)
    run("push", "0" * 40, head, 2)
    run("local", base, base, 2)
    run("local", "missing-commit", head, 2)
    put(root, SOURCE, "pub fn kernel() {}")
    put(root, SCOPE, "Updated verification")
    put(root, "AGENTS.md", "Changed authority")
    fixture = "product/window/tables/testdata/case.json"
    put(root, fixture, "[]")
    changed = commit(root)
    monkeypatch.setenv("PYTHONHASHSEED", "19")
    report = run("pull_request", head, changed, 0)
    monkeypatch.setenv("PYTHONHASHSEED", "63")
    assert run("pull_request", head, changed, 0) == report
    assert report["review_required"] and sum(report["owners"].values()) == report["tracked"]

    def verify(items):
        assert all(item["reason"].strip() for item in items)
        assert [(item["trigger"], item["path"]) for item in items] == [
            (1, fixture), (2, SOURCE), (3, SCOPE), (4, SOURCE), (5, "AGENTS.md"), (5, SCOPE),
        ]

    triggers = report["triggers"]
    verify(triggers)
    for i in range(len(triggers)):
        with pytest.raises(AssertionError):
            verify(triggers[:i] + triggers[i + 1:])
    put(root, TABLE, "broken\0source")
    run("pull_request", changed, commit(root), 2)


@pytest.mark.parametrize("delete", [False, True])
def test_earlier_evidence_and_product_test_support_are_reviewed(repo, delete):
    root, _ = repo
    earlier = {
        "core/solver/src/matrix.rs", "apps/desktop/src/surface.ts", "api/model.py",
        "apps/desktop/native-smoke/perf-plan.json",
        "apps/desktop/e2e/ui-foundation/point-hit-oracle.mjs",
        "apps/desktop/e2e/ui-foundation/samples/ui-foundation-1000.point-oracle-v3.json",
        "core/solver/performance_harness/observations/k6/SHA256SUMS",
        "core/solver/performance_harness/observations/k6/counts.jsonl",
    }
    tables = {"product/window/tables/" + name for name in (
        "testdata/rows.json", "data/values.csv", "baselines/table.txt", "helpers.ts", "benches/sort.ts",
    )}
    kernel = {KERNEL + "/" + name for name in (
        "testdata/case.json", "benches/solve.rs", "deny.toml", ".cargo/config.toml",
    )}
    put(root, "product/window/tables/rows.spec.ts", "import { checkValue } from './helpers';")
    for path in earlier | tables | kernel:
        put(root, path, "export function checkValue() {}" if path.endswith(".ts") else "")
    base = commit(root)
    for path in earlier | tables | kernel:
        if delete:
            (root / path).unlink()
        else:
            put(root, path, "\n")
    reasons = route(root, base)
    assert {p for p, kinds in reasons.items() if 1 in kinds} == earlier | tables | kernel
    assert all({1, 2, 4} <= reasons[path] for path in kernel)


def test_first_inventory_and_governing_inputs(repo):
    root, _ = repo
    original = (root / policy.MAP).read_bytes()
    (root / policy.MAP).unlink()
    base = commit(root)
    (root / policy.MAP).write_bytes(original)
    paths = ("execution/record.csv", "docs/governance.txt", "LICENSE", "software-workflow.json")
    for path in paths:
        put(root, path, "")
    (root / NEEDS).chmod(0o755)
    triggers = route(root, base)
    assert triggers[policy.MAP] == {1, 2}
    assert all(5 in triggers[path] for path in (*paths, NEEDS))


@pytest.mark.parametrize("malformed", ["flag", "interface", "overlap", "duplicate"])
def test_invalid_authority_cannot_remove_an_owner(repo, malformed):
    root, base = repo
    record = structure.source(root)
    if malformed == "flag":
        text = flip_flag(record, "MOD-03", "yes", "unknown")
    elif malformed == "interface":
        text = record.replace("| IF-11 | MOD-11 |", "| IF-11 | MOD-99 |")
    elif malformed == "overlap":
        text = record.replace("`product/window/tables/`", "`product/checks/tables/`")
    else:
        line = next(r for r in record.splitlines() if r.startswith("| `product/checks/`"))
        text = record.replace(line, line + "\n" + line)
    assert text != record
    put(root, structure.RECORD, text)
    with pytest.raises(ValueError):
        route(root, base)


def test_coverage_directives_have_specific_review_reasons(repo):
    root, base = repo
    cases = {
        "product/crates/units/src/convert.rs": "#[coverage(off)]\nfn compute() {}",
        "product/crates/units/src/cases.rs": "#[cfg_attr(test, coverage(off))]\nfn compute() {}",
        "product/window/tables/display.ts": "/* node:coverage disable */\nexport const n = 1;",
        "product/window/tables/panel.js": "/* node:coverage ignore next */\nconst n = 1;",
    }
    for path, data in cases.items():
        put(root, path, data)
    put(root, TABLE, 'export const word = "/* node:coverage disable */";')
    head = commit(root)
    rows = policy.evaluate(root, base, head, changeset.between(root, base, head))["triggers"]
    assert {r["path"] for r in rows if r["trigger"] == 1 and r["reason"] == "suppression at line 1"} == set(cases)
    assert not any(r["path"] == TABLE for r in rows)


def test_new_publisher_still_covers_a_deleted_file(repo):
    root, base = repo
    record = structure.source(root)
    row = next(r for r in record.splitlines() if r.startswith("| IF-11 |"))
    put(root, structure.RECORD, record.replace(row, row.replace("| MOD-11 |", "| MOD-24 |")))
    (root / TABLE).unlink()
    assert route(root, base)[TABLE] == {2}


def test_removed_outside_location_uses_its_own_revision(repo):
    root, _ = repo
    original = (root / policy.MAP).read_text()
    old = json.loads(original)
    old["earlier manuals"] = ["manuals/"]
    put(root, policy.MAP, json.dumps(old))
    put(root, "manuals/guide.md", "Earlier instructions")
    base = commit(root)
    put(root, policy.MAP, original)
    (root / "manuals/guide.md").unlink()
    assert route(root, base)["manuals/guide.md"] == {5}


def test_ordinary_requires_one_established_module_and_no_other_change(repo, monkeypatch):
    root, planned = repo
    prefix = "product/window/tables/src/"
    source = prefix + "format.ts"
    companion = prefix + "format.test.ts"
    other = "product/window/view3d/src/scale.ts"
    shell = "product/window/shell/src/label.ts"
    spec = "product/window/tables/swbpipe-checks.json"
    existing = prefix + "position.test.ts"
    code = ('// Why: Clamp the label so it remains visible at the minimum scale.\n'
            'export function f(x: number) { return x + 1; }\n'
            'export function hydro(kind: string) { return kind === "test" || /^hydro/.test(kind); }\n')
    check = 'import { test } from "node:test";\ntest("f", () => {});\n'

    def classify(base, head):
        return policy.evaluate(root, base, head, changeset.between(root, base, head), target=base)

    put(root, source, code)
    assert classify(planned, commit(root))["ordinary_candidate"] is None
    record = structure.source(root)
    for directory in ("tables", "view3d", "shell"):
        record = record.replace(f"`product/window/{directory}/` | planned",
                                f"`product/window/{directory}/` | built")
    put(root, structure.RECORD, record)
    put(root, existing, check)
    put(root, spec, json.dumps({"checks": [{"id": "values", "argv": ["probe"],
                                           "inputs": [prefix + "selected.test.ts"]}]}))
    base = commit(root)
    assert classify(base, base)["ordinary_candidate"] is None
    put(root, source, code.replace("+", "-"))
    head = commit(root)
    assert classify(base, head)["ordinary_candidate"] == {
        "module": "MOD-24", "implementation": [source], "new_tests": []}
    assert policy.evaluate(root, base, head, changeset.between(root, base, head))["ordinary_candidate"] is None
    assert classify(planned, head)["ordinary_candidate"] is None

    def require_review(before, after):
        report = classify(before, after)
        assert report["ordinary_candidate"] is None
        return report

    imports = ('import { test } from "node:test";\nimport { strictEqual } from "node:assert";\n'
               'import { f as fee } from "./format.js";\n')
    put(root, companion, imports + 'test("value", () => { strictEqual(String(fee(0)), "-1"); });\n')
    assert classify(base, commit(root))["ordinary_candidate"]["new_tests"] == [companion]
    for expr in ("String(fee)", "`${fee}`", 'fee + ""', "fee.toString()", "({ fee }).fee"):
        put(root, companion, imports + 'test("value", () => { fee(1); fee(0); '
            + f'const text = {expr}; strictEqual(String(text).includes("x - 1"), true); }});\n')
        inspecting = commit(root)
        report = require_review(base, inspecting)
        assert any(t["trigger"] == 1 and t["path"] == companion for t in report["triggers"])
        with monkeypatch.context() as altered:
            altered.setattr(policy, "_direct_test", lambda *args: True)
            with pytest.raises(AssertionError):
                require_review(base, inspecting)
    (root / companion).unlink()

    for snippet in ['it("label", () => {});', 'test("label", () => {});',
                    'import {test as verify} from "node:test";', 'require("node:assert");',
                    'runner.test("label", f);', 'runner["test"]("label", f);', 'expect(f(0)).toBe(0);']:
        put(root, source, code + snippet)
        with_test = commit(root)
        report = require_review(base, with_test)
        assert any(t["trigger"] == 1 and t["path"] == source for t in report["triggers"])
        require_review(with_test, head)
        with monkeypatch.context() as altered:
            altered.setattr(policy, "_inline", lambda *args: False)
            with pytest.raises(AssertionError):
                require_review(base, with_test)
    put(root, source, code.replace("+", "-"))
    panel = prefix + "case.label.tsx"
    put(root, panel, 'export const Label = (testId: string) => <div data-testid={testId}>test</div>;')
    view = commit(root)
    assert classify(head, view)["ordinary_candidate"]["implementation"] == [panel]
    (root / panel).unlink()
    guarded = ("export function fee(x: number) {\n"
               "    if (x < 0) throw new RangeError('negative');\n"
               "    return x + 1;\n}\n")
    put(root, source, guarded)
    before = commit(root)
    put(root, source, guarded.replace("    if (x < 0) throw new RangeError('negative');\n", "")
        .replace("x + 1", "x + 2") + "export const label = 'row';\n")
    after = commit(root)
    require_review(before, after)
    with monkeypatch.context() as altered:
        original = changeset._line_changes
        altered.setattr(changeset, "_line_changes", lambda *args: (original(*args)[0], False))
        with pytest.raises(AssertionError):
            require_review(before, after)
    put(root, source, code.replace("+", "-"))
    for path, text in [
        (TABLE, code), (prefix + "index.ts", code), (prefix + "types.d.ts", "export type T = string;"),
        (prefix + "generated/a.ts", code), (prefix + "fixture.ts", code), (prefix + "helper.ts", code),
        (prefix + "config.ts", code), (prefix + "theme.css", "div {}"), (prefix + "notes", "text"),
        (prefix + "selected.test.ts", check), (companion, check.replace("test(", "test.skip(")),
        (companion, check + "const text = f.toString();"),
        (companion, check + 'import { readFileSync } from "node:fs";'),
        (companion, check + "const here = import.meta.url;"),
        (companion, "// eslint-disable-next-line no-console -- Records the input.\n" + check),
        (existing, check + check.splitlines(keepends=True)[1]), (other, code), (shell, code),
        (NEEDS, DECLARATION.replace("needs: []", "needs: [{from: DEL-01-01, condition: Build}]")),
    ]:
        put(root, path, text)
        changed = commit(root)
        report = require_review(base, changed)
        if not report["triggers"]:
            with monkeypatch.context() as altered:
                altered.setattr(policy, "_ordinary", lambda *args: dict(module="MOD-24", implementation=[source], new_tests=[]))
                with pytest.raises(AssertionError):
                    require_review(base, changed)
        if path.endswith(".test.ts"):
            assert any(t["trigger"] == 1 and t["path"] == path for t in report["triggers"])
        if path == other:
            assert classify(head, changed)["ordinary_candidate"]["module"] == "MOD-23"
        if path == shell:
            assert classify(head, changed)["ordinary_candidate"] is None
        if path in {existing, NEEDS, TABLE}:
            put(root, path, changeset.git(root, "show", f"{head}:{path}").decode())
        else:
            (root / path).unlink()
    put(root, companion, check)
    assert classify(head, commit(root))["ordinary_candidate"] is None
    (root / companion).unlink()
    (root / source).chmod(0o755)
    assert classify(base, commit(root))["ordinary_candidate"] is None
    (root / source).rename(root / other)
    assert classify(base, commit(root))["ordinary_candidate"] is None
    (root / other).unlink()
    (root / source).symlink_to("elsewhere.ts")
    assert classify(base, commit(root))["ordinary_candidate"] is None


def test_shared_source_is_review_sensitive_for_the_whole_file_at_each_revision(repo):
    root, _ = repo
    record = structure.source(root)
    line = next(s for s in record.splitlines() if s.startswith("| D-1 |"))
    file = "product/crates/case-solving/src/lib.rs"
    data = json.dumps({"paths": [file], "shared": {file: ["item:Record"]}})
    put(root, structure.RECORD, record.replace(line, line.replace("| planned |", f"| {data} |")))
    put(root, file, "pub struct Record;\n")
    base = commit(root)
    put(root, file, "pub struct Record;\npub fn unrelated() {}\n")
    route(root, base, departure_paths=[file])
    put(root, file, "use records::Record;\n")
    head = commit(root)
    assert file in policy.inventory(root, base).departures
    with pytest.raises(ValueError, match="missing item:Record"):
        policy.inventory(root, head)
