"""Use real Git changes and the production reader and generator entry points."""
from argparse import Namespace
import json
from pathlib import Path
import subprocess
import sys

import pytest

from product.checks import change, selection, structure

ROOT = Path(__file__).resolve().parents[2]
DECL = "product/reference/swbpipe-checks.json"
INPUT = "product/reference/in.txt"
SCRIPT = "product/reference/write.py"
OUTPUT = "product/reference/models/generated"
FILE = OUTPUT + "/example.txt"


def git(root, *args):
    return subprocess.check_output(["git", "-c", "user.name=Test", "-c", "user.email=test@example.invalid",
                                    "-c", "commit.gpgsign=false", *args], cwd=root, text=True).strip()


def commit(root):
    git(root, "add", "-A")
    git(root, "commit", "-qm", "trial")
    return git(root, "rev-parse", "HEAD")


def check(name, *inputs):
    return selection.Check(name, DECL, ("python3", "test.py"), inputs)


def test_supplier_closure_including_both_surfaces_of_app():
    parts, _ = structure.read(ROOT)
    graph = {p.path: {parts[x].path for x in p.dependencies} for p in parts.values()}
    tracked = {f"product/{unit}/probe" for unit in graph}
    a = check("guide", "product/crates/assistant-host/**")
    b = check("other", "product/reference/other")
    for unit in graph:
        # Independent oracle: which roots can reach this supplier?
        def reads(root):
            return root == unit or any(reads(dep) for dep in graph[root])
        expected = {path for path in graph if reads(path)}
        plan = selection.select(graph, [a, b], tracked, {f"product/{unit}/probe"})
        assert plan.units == expected
        assert plan.checks == ((a,) if "crates/assistant-host" in expected else ())
    left = "crates/assistant-host"
    right = "window/shell"
    both = {f"product/{unit}/probe" for unit in (left, right)}
    plan = selection.select(graph, [a, b], tracked, both | {"product/reference/other"})
    assert plan.units == {left, right}
    assert plan.checks == (a, b)
    assert plan.regressions and plan.workspace_target.endswith("::test_audit_uses_the_record_and_resolved_graphs")


def test_document_and_nonpart_inputs_and_unavailable_kinds(capsys):
    census = check("reference-census", "docs/input.md", "product/reference/*/tables/**")
    packaging = check("installed-solve", "docs/THIRD_PARTY_NOTICES.md")
    readers = [census, packaging]
    graph = {"app": set()}
    for path, expected in [("docs/note.md", ()), ("docs/input.md", (census,)),
                           ("docs/THIRD_PARTY_NOTICES.md", (packaging,)),
                           ("product/reference/a/tables/row", (census,))]:
        plan = selection.select(graph, readers, set(), {path})
        assert plan.checks == expected and not plan.regressions and not plan.units
    selection.report(plan, readers)
    text = capsys.readouterr().out
    for key in selection.KINDS:
        assert (f"({key})" in text) == (key not in {c.id for c in readers})


@pytest.mark.parametrize("path", ["unknown", "product/reference/unknown", "product/other", "product/reference/a/b/tables/x"])
def test_unclassified_changes_do_not_drop_tests(path):
    reader = check("reference", "product/reference/*/tables/**")
    graph = {"app": set(), "window/leaf": set()}
    plan = selection.select(graph, [reader], set(), {path, "product/app/src/lib.rs"})
    assert plan.fallback == (path,)
    assert plan.units == graph.keys() and plan.regressions and plan.checks == (reader,)


@pytest.mark.parametrize("path", [".github/workflows/governance-harness.yml", "tools/ci/crate_check.py",
                                  "product/checks/selection.py", "tools/software_workflow/documentation_ci.py"])
def test_changes_to_checks_select_their_tests(path):
    plan = selection.select({"app": set()}, [], set(), {path})
    assert plan.regressions
    assert not plan.units


@pytest.fixture
def generated(tmp_path, monkeypatch):
    git(tmp_path, "init", "-q")
    # The disposable repository contains only the generator and its data.
    population = structure.read(ROOT)
    monkeypatch.setattr(structure, "read", lambda root: population)
    (tmp_path / OUTPUT).mkdir(parents=True)
    (tmp_path / INPUT).write_text("kept")
    (tmp_path / SCRIPT).write_text(
        f'import pathlib, sys\n(pathlib.Path(sys.argv[1]) / "example.txt").write_bytes(pathlib.Path("{INPUT}").read_bytes())')
    (tmp_path / FILE).write_text("kept")
    (tmp_path / DECL).write_text(json.dumps({"checks": [
        {"id": "reference-models", "inputs": [SCRIPT, INPUT], "argv": [sys.executable, SCRIPT, "{output}"],
         "output": OUTPUT}]}))
    return tmp_path, commit(tmp_path)


def plan(repo, event="pull_request"):
    root, base = repo
    return change.plan(root, Namespace(event=event, base=base, head="HEAD"), {}, {})


@pytest.mark.parametrize("path", [INPUT, SCRIPT, FILE])
def test_selected_generator_rejects_stale_changes_without_writing(generated, path):
    root, base = generated
    (root / INPUT).write_text("new")
    (root / FILE).write_text("new")
    commit(root)
    clean = plan(generated)
    change.external(root, clean)
    if path == SCRIPT:
        code = (root / SCRIPT).read_text()
        (root / SCRIPT).write_text(code.replace("read_bytes()", 'read_bytes() + b"changed"'))
    else:
        (root / path).write_text("changed")
    commit(root)
    for event in ("pull_request", "merge_group"):
        selected = plan(generated, event)
        assert selected.checks == clean.checks and not selected.fallback
        with pytest.raises(ValueError, match=FILE):
            change.external(root, selected)
        assert not git(root, "status", "--porcelain")


def test_rename_and_removal_of_a_declaration(generated):
    root, base = generated
    destination = root / "product/swbpipe-checks.json"
    (root / DECL).rename(destination)
    commit(root)
    assert {c.id for c in plan(generated).checks} == {"reference-models"}
    destination.unlink()
    commit(root)
    with pytest.raises(ValueError, match=FILE):
        plan(generated)


def test_candidate_must_resolve_exact_checkout_and_complete_diff(generated):
    root, base = generated
    (root / INPUT).unlink()
    commit(root)
    with pytest.raises(ValueError, match="head"):
        selection.candidate(root, "pull_request", base, base)
    with pytest.raises(ValueError, match="base"):
        selection.candidate(root, "merge_group", "", "HEAD")
    assert selection.candidate(root, "pull_request", base, "HEAD") == (base, {INPUT})
    assert len(plan(generated).checks) == 1


def test_reader_and_dependency_file_are_inputs():
    req = "product/reference/requirements.txt"
    reader, = selection.parse(DECL, json.dumps({"checks": [
        {"id": "reader", "argv": ["python3", SCRIPT], "inputs": [INPUT, SCRIPT], "requirements": req}]}))
    for path in (req, DECL, SCRIPT, INPUT):
        assert selection.select({}, [reader], set(), {path}).checks == (reader,)


@pytest.mark.parametrize("edit", [{"id": ""}, {"argv": []}, {"inputs": []}, {"inputs": ["../escape"]},
                                  {"output": "product/example"}, {"argv": ["python3", "{output}"]}, {"extra": True}])
def test_declared_contract_is_unambiguous(edit):
    entry = {"id": "reader", "argv": ["python3", SCRIPT], "inputs": [SCRIPT]}
    with pytest.raises(ValueError):
        selection.parse(DECL, json.dumps({"checks": [{**entry, **edit}]}))


def test_structure_is_a_workspace_and_regression_input_even_with_a_declared_reader():
    reader = check("structure-reader", structure.RECORD)
    other = check("other", "product/reference/other")
    graph = {"crates/solver-kernel": set(), "app": set()}
    selected = selection.select(graph, [reader, other], set(), {structure.RECORD})
    assert selected.units == graph.keys() and selected.regressions
    assert selected.checks == (reader, other)


@pytest.mark.parametrize("path", [
    "product/checks/real-window/steps/DEL-10-06/step.ts",
    "product/checks/performance/probe.rs",
    "product/checks/interface-criteria/criteria.md",
])
def test_nested_check_location_requires_its_reader_or_full_run(path):
    graph = {"app": set()}
    other = check("other", "product/reference/other")
    selected = selection.select(graph, [other], set(), {path})
    assert selected.fallback == (path,) and selected.units == {"app"}
    assert selected.checks == (other,) and selected.regressions
    reader = check("nested", path)
    selected = selection.select(graph, [reader, other], set(), {path})
    assert selected.checks == (reader,) and selected.regressions
    assert not selected.units and not selected.fallback


@pytest.mark.parametrize("path", ["product/app/index.ts", "product/crates/units/src/lib.rs"])
def test_unit_files_run_the_live_audit_without_unrelated_units(tmp_path, monkeypatch, path):
    graph = {"crates/units": set(), "app": set(), "window/view3d": {"app"}}
    selected = selection.select(graph, [], set(), {path})
    commands = []
    monkeypatch.setattr(change.verdict, "run", lambda argv, cwd, kind: commands.append((argv, kind)))
    change.external(tmp_path, selected)
    assert commands == [([sys.executable, "-m", "pytest", "-q",
                          "tools/software_workflow/test_crate_check.py::test_audit_uses_the_record_and_resolved_graphs"],
                         "pytest")]
    assert selected.units == ({"app", "window/view3d"} if path.startswith("product/app/") else {"crates/units"})
    config = selection.select(graph, [], set(), {"product/app/package.json"})
    assert config.workspace_target == "tools/software_workflow/test_crate_check.py"
    mixed = selection.select(graph, [], set(), {path, "tools/ci/crate_check.py"})
    assert mixed.regressions and not mixed.workspace_target
