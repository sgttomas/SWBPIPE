"""Use real Git changes and the production reader and generator entry points."""
from argparse import Namespace
from collections import Counter
from concurrent.futures import Future
from dataclasses import replace
import json
import os
from pathlib import Path
import subprocess
import sys
from threading import Barrier, Event

import pytest

from product.checks import change, gate_trials, result_selection, selection, structure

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


@pytest.mark.parametrize("failure", [None, "regressions", "reader", "generator", "both"])
def test_repository_regressions_overlap_the_ordered_readers_and_both_must_pass(monkeypatch, failure):
    meeting = Barrier(2, timeout=5)
    tests, checks = [], []
    generator_finished = Event()
    generation = replace(check("next", INPUT), argv=("python3", "write.py", "{output}"), output=OUTPUT)
    plan = selection.Plan(set(), (check("first"), generation), True, ())

    def finish(name):
        if failure == name or (failure == "both" and name in ("regressions", "generator")):
            raise ValueError(name + " failed")

    def command(argv, root, kind):
        assert root == ROOT
        if kind == "pytest":
            assert argv == [sys.executable, "tools/ci/repository_checks.py", "--regressions"]
            tests.append("regressions")
            meeting.wait()
            if failure in ("regressions", "both"):
                assert generator_finished.wait(5)
            finish("regressions")
        else:
            assert kind == "external" and argv == list(plan.checks[0].argv)
            checks.append("reader")
            meeting.wait()
            finish("reader")

    def compare(root, argv, output, *, inputs):
        assert inputs == (INPUT,)
        assert (root, argv, output) == (ROOT, plan.checks[1].argv, OUTPUT)
        checks.append("generator")
        generator_finished.set()
        finish("generator")

    monkeypatch.setattr(change.verdict, "run", command)
    monkeypatch.setattr(change.generation, "compare", compare)
    if failure == "both":
        with pytest.raises(ValueError) as exc:
            change.external(ROOT, plan, trials=True)
        assert "regressions failed" in str(exc.value)
        assert "generator failed" in str(exc.value)
    elif failure:
        with pytest.raises(ValueError, match=failure + " failed"):
            change.external(ROOT, plan, trials=True)
    else:
        change.external(ROOT, plan, trials=True)
    assert checks == (["reader"] if failure == "reader" else ["reader", "generator"])
    assert tests == ["regressions"]


def test_a_combined_numerical_run_keeps_the_repository_checks_first(monkeypatch):
    calls = []

    def command(argv, root, kind):
        calls.append(kind)

    monkeypatch.setattr(change.verdict, "run", command)
    plan = selection.Plan(set(), (check("first"), check(selection.NUMERICAL)), True, ())
    change.external(ROOT, plan, trials=True)
    assert calls == ["pytest", "external", "external"]


def test_carried_benchmark_reader_is_selected_for_each_imported_helper():
    checks, tracked = selection.inventory(ROOT, None, None)
    reader, = (entry for entry in checks if entry.id == "reference-values.carriage")
    # Why: The pytest process already has many unrelated check modules loaded.
    modules = subprocess.check_output([sys.executable, "-B", "-c", """
import importlib
from pathlib import Path
import sys
importlib.import_module(sys.argv[1])
for name in sys.argv[2:]:
    importlib.import_module("product.reference." + name)
for name, module in sys.modules.items():
    if name.startswith(("product.", "tools.")) and getattr(module, "__file__", None):
        print(Path(module.__file__).relative_to(Path.cwd()).as_posix())
""", *reader.argv[3:]], cwd=ROOT, text=True).splitlines()
    assert {"product/reference/carriage/test_support.py", "product/checks/workspace.py",
            "product/checks/selection.py"} <= set(modules)
    missing = []
    for path in modules:
        plan = selection.select({}, checks, tracked, {path}, locations=set())
        assert not plan.fallback, path
        if reader not in plan.checks:
            missing.append(path)
    assert not missing
    assert reader not in selection.select({}, checks, tracked, {"product/checks/test_verdict.py"}, locations=set()).checks


@pytest.mark.parametrize("stage", ["reader", "install"])
def test_known_regression_failure_stops_further_declarations(tmp_path, monkeypatch, stage):
    pending = Future()
    reader = check("first")
    generator = replace(check("next"), requirements="requirements.txt", output=OUTPUT)
    calls = []

    def started(name):
        calls.append(name)
        if name == stage:
            pending.set_exception(ValueError("repository regression failed"))

    def install(*args):
        started("install")
        return sys.executable

    monkeypatch.setattr(change.verdict, "run", lambda *args: started("reader"))
    monkeypatch.setattr(change, "interpreter", install)
    monkeypatch.setattr(change.generation, "compare", lambda *args: pytest.fail("started generator after failure"))
    with pytest.raises(ValueError, match="repository regression failed"):
        change.declared(tmp_path, (reader, generator), pending)
    assert calls == (["reader"] if stage == "reader" else ["reader", "install"])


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


def test_safety_job_is_separate_from_the_selected_readers(capsys):
    plan = selection.select({"app": set()}, [], set(), {"docs/note.md"})
    selection.report(plan, [])
    text = capsys.readouterr().out
    assert "The hosted safety job requires publication safeguards on both routes." in text
    assert "(boundary-scans)" not in text
    assert plan.checks == () and not plan.units


def test_native_client_is_available_even_when_this_change_does_not_select_it(capsys):
    source = "product/app/services/solve.json"
    client = replace(check("native-client", "product/app/services/**"), output="product/app/generated/client")
    missing = "(capability-client)"
    for path, expected in [(source, (client,)), ("docs/note.md", ())]:
        plan = selection.select({"app": set()}, [client], {source}, {path})
        selection.report(plan, [client])
        assert plan.checks == expected
        assert missing not in capsys.readouterr().out
    unselected = selection.Plan(set(), (), False, ())
    for other in [[], [replace(client, output=None)], [replace(client, id="native-client-test")],
                  [replace(client, id="native-client.controls")], [replace(client, id="model-types")]]:
        selection.report(unselected, other)
        assert missing in capsys.readouterr().out
    for name in ("capability-client", "capability-client.assistant"):
        selection.report(unselected, [replace(client, id=name)])
        assert missing not in capsys.readouterr().out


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
    parts, locations = structure.read(ROOT)
    for name in ("MOD-03", "MOD-07"):
        parts[name] = replace(parts[name], planned=True)
    monkeypatch.setattr(change, "layout", lambda root: (parts, locations, {}))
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


def imported_sources(module):
    script = """
from importlib import import_module
from pathlib import Path
import sys
import_module(sys.argv[1])
for name, source in tuple(sys.modules.items()):
    if name.startswith("product.") and getattr(source, "__file__", None):
        print(Path(source.__file__).resolve().relative_to(Path.cwd()).as_posix())
"""
    return set(subprocess.check_output([sys.executable, "-B", "-c", script, module],
                                       cwd=ROOT, text=True).splitlines())


def test_changes_to_the_window_builder_reach_each_trial_using_it():
    checks, tracked = selection.inventory(ROOT, None, None)
    trials = {c.id for c in checks if "product/checks/real-window/**" in c.inputs}
    assert {"real-window", "presentation", "extensions.window-panels"} <= trials
    inputs = imported_sources("product.checks.real-window.product_window")
    assert {"product/checks/native_client.py", "product/checks/window_assets.py"} <= inputs
    for path in sorted(inputs | {"product/checks/native_network.py"}):
        plan = selection.select({}, checks, tracked, {path})
        assert not plan.fallback
        selected = {c.id for c in plan.checks} & trials
        assert selected == (trials if path in inputs else set()), (path, trials - selected)


@pytest.mark.parametrize("module,expected", [
    ("product.checks.tool_bridge", {"native-tools.catalogue", "native-tools.scripted"}),
    ("product.checks.engine_revision", {"native-tools.engine"}),
])
def test_the_assistant_checks_follow_their_actual_imports(module, expected):
    checks, tracked = selection.inventory(ROOT, None, None)
    inputs = imported_sources(module)
    assert "product/checks/changeset.py" in inputs
    for path in sorted(inputs | {"docs/README.md"}):
        plan = selection.select({}, checks, tracked, {path})
        assert not plan.fallback
        actual = expected & {c.id for c in plan.checks}
        assert actual == (expected if path in inputs else set()), (path, expected - actual)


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
    prose = selection.select(graph, [reader, other], set(), {structure.RECORD}, same_tables=True)
    assert not prose.units and not prose.checks and not prose.fallback and prose.regressions
    mixed = selection.select(graph, [reader, other], set(), {structure.RECORD, "product/app/a.rs"}, same_tables=True)
    assert mixed.units == {"app"} and not mixed.checks and mixed.regressions
    broad = selection.select(graph, [reader, other], set(), {structure.RECORD, "product/Cargo.lock"}, same_tables=True)
    assert broad.fallback == ("product/Cargo.lock",) and broad.units == graph.keys()


def test_only_prose_that_leaves_every_parsed_table_alone_narrows_the_structure_record(tmp_path):
    git(tmp_path, "init", "-q")
    record = tmp_path / structure.RECORD
    record.parent.mkdir()
    text = structure.source(ROOT)
    record.write_text(text, encoding="utf-8")
    base = commit(tmp_path)
    built = next(line for line in text.split("### Locations", 1)[1].splitlines()
                 if line.startswith("| MOD-") and "| built |" in line)
    engine, place = (next(line for line in half.splitlines() if line.startswith("| MOD-20 |"))
                     for half in text.split("### Locations", 1))
    assert engine != place
    live = next(line for line in text.splitlines() if line.startswith("| D-") and '{"paths"' in line)

    def same(changed, revision=base):
        record.write_text(changed, encoding="utf-8")
        return change.same_tables(tmp_path, revision)

    assert same(text + "\nMore explanation.\n")
    for wrong in (text.replace(built, built.replace("| built |", "| planned |")), text.replace(built + "\n", ""),
                  text.replace(live, live.replace('"product/', '"product/other/', 1)), text.replace(live + "\n", ""),
                  text.replace(engine, engine.replace("| none |", "| MOD-01 |")), text.replace(place + "\n", ""),
                  text.replace("### Locations", "### Places"), ""):
        assert wrong != text and not same(wrong)
    assert not same(text, None) and not same(text, "0" * 40)
    record.unlink()
    assert not change.same_tables(tmp_path, commit(tmp_path))


def test_only_readers_that_run_in_turn_are_given_the_shared_folder(tmp_path, monkeypatch):
    name, seen = change.verdict.LIBRARIES, []
    monkeypatch.setattr(change.verdict, "run", lambda *args, **options: seen.append(os.environ.get(name)))
    done = Future()
    done.set_result(None)
    for inherited in (None, str(tmp_path / "inherited")):
        monkeypatch.delenv(name, raising=False)
        if inherited:
            monkeypatch.setenv(name, inherited)
        change.declared(tmp_path, (check("reader"),))
        change.declared(tmp_path, (check("reader"),), done)
        turn, overlapping = seen
        assert turn not in (None, inherited) and overlapping is None
        assert os.environ.get(name) == inherited
        seen.clear()


def test_regressions_beside_readers_never_inherit_a_shared_folder(tmp_path, monkeypatch):
    name, seen = change.verdict.LIBRARIES, []
    monkeypatch.setenv(name, str(tmp_path / "inherited"))
    monkeypatch.setattr(change.verdict, "run", lambda argv, root, kind, **options: seen.append((kind, os.environ.get(name))))
    change.external(tmp_path, selection.Plan(set(), (check("reader"),), True, ()))
    assert sorted(seen) == [("external", None), ("pytest", None)]
    assert os.environ[name] == str(tmp_path / "inherited")


def test_the_definition_checksum_runs_the_regressions_that_read_it():
    graph = {"app": set()}
    other = check("other", "product/reference/other")
    selected = selection.select(graph, [other], set(), {selection.PRD_PIN})
    assert not selected.units and not selected.checks and not selected.fallback and selected.regressions
    assert selection.select(graph, [other], set(), {"docs/other.sha256"}).fallback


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


@pytest.mark.parametrize("path", ["product/crates/model-records/schemas/units.schema.json",
                                  "product/crates/units/src/lib.rs"])
def test_both_sides_of_the_unit_vocabulary_select_its_comparison(path):
    test = "product/crates/model-records/tests/unit_schema.rs"
    schema = "product/crates/model-records/schemas/units.schema.json"
    graph = {"crates/model-records": {"crates/units"}, "crates/units": set()}
    selected = selection.select(graph, [], {test, schema}, {path})
    assert "crates/model-records" in selected.units
    content = (ROOT / test).read_text()
    assert "fn schema_dimension_enum_matches_crate_vocabulary()" in content
    assert 'include_str!("../schemas/units.schema.json")' in content
    assert (ROOT / test).parent.joinpath("../schemas/units.schema.json").samefile(ROOT / schema)
    assert "open_pipe_stress_units::DIMENSIONS" in content


def test_numerical_reader_runs_once_on_the_same_revision_pair():
    revisions = ("merge_group", "base", "exact")
    numerical = check("numerical-comparison", "product/runner/**")
    supplier = check("other", "product/reference/**")
    initial = selection.Plan({"runner"}, (supplier, numerical), True, ("unknown",), "audit")
    all_checks = change.partition(initial, "all", *revisions)
    ordinary = change.partition(initial, "readers", *revisions)
    parallel = change.partition(initial, "numerical", *revisions)
    assert all_checks.checks == ordinary.checks + parallel.checks
    assert ordinary == selection.Plan({"runner"}, (supplier,), True, ("unknown",), "audit")
    assert not parallel.regressions and not parallel.workspace_target and not parallel.fallback
    assert parallel.checks[0].argv == (*numerical.argv, "--event", "merge_group", "--base", "base", "--head", "exact")
    assert change.partition(ordinary, "numerical", *revisions).checks == ()
    for part in ("comparison", "base", "head"):
        hosted = change.partition(initial, "numerical", *revisions, part=part)
        assert len(hosted.checks) == 1
        assert hosted.checks[0].argv == parallel.checks[0].argv + ("--part", part)
        for group in ("all", "readers"):
            with pytest.raises(ValueError, match="requires the numerical group"):
                change.partition(initial, group, *revisions, part=part)
    for base, head in (("", "exact"), ("base", "")):
        with pytest.raises(ValueError, match="both revisions"):
            change.partition(initial, "numerical", "local", base, head)


def test_a_nested_binding_runs_its_own_tests_and_those_of_its_consumers():
    support = "runner/bindings/user_loads"
    mechanics = "runner/bindings/mechanics"
    graph = {"runner": {mechanics}, mechanics: {support}, support: {"crates/loads"}, "crates/loads": set()}
    source = f"product/{support}/src/lib.rs"
    plan = selection.select(graph, [], {source}, {source}, locations=set())
    assert plan.units == {support, mechanics, "runner"}


def test_archived_readback_changes_require_the_isolated_reader(tmp_path):
    git(tmp_path, "init", "-q")
    (tmp_path / "README.md").write_text("Example")
    base = commit(tmp_path)
    reader = tmp_path / "product/reference/browser/readback.py"
    reader.parent.mkdir(parents=True)
    reader.write_text("original")
    added = commit(tmp_path)
    reader.write_text("changed")
    edited = commit(tmp_path)
    reader.unlink()
    removed = commit(tmp_path)
    (tmp_path / "README.md").write_text("Revised")
    docs = commit(tmp_path)
    for old, new in [(base, added), (added, edited), (edited, removed)]:
        assert result_selection.selected(tmp_path, old, new)
    assert not result_selection.selected(tmp_path, removed, docs)


def test_solver_reader_is_declared_for_every_live_solver_dependency():
    file = "product/runner/swbpipe-checks.json"
    if not (ROOT / file).exists():
        parts, _ = structure.read(ROOT)
        for name in ("MOD-03", "MOD-07"):
            assert parts[name].planned
            assert not (ROOT / "product" / parts[name].path / "src/lib.rs").read_bytes()
        return
    checks = selection.parse(file, (ROOT / file).read_text())
    by_id = {c.id: c for c in checks}
    reader = by_id["numerical-comparison"]
    assert reader.argv == ("python3", "-B", "-m", "product.runner.verification.numerical")
    parts, _ = structure.read(ROOT)
    for name in change.NUMERICAL_PARTS:
        if not parts[name].planned:
            assert reader.matches(f"product/{parts[name].path}/src/lib.rs")
    assert "execution/_Decomposition/ReferenceClassification.csv" in reader.inputs
    for name in ("product/reference/models/generated/example.jsonl", "product/Cargo.lock",
                 "product/runner/src/lib.rs",
                 "product/runner/verification/expected/suites.rs", "fixtures/results/input.json"):
        assert reader.matches(name)
    assert not reader.matches("product/window/shell/src/view.ts")
    controls = by_id["numerical-comparison.controls"]
    for command in (reader, controls):
        assert command.matches("tools/software_workflow/numerical_outputs.py")
        assert command.matches("product/checks/result_selection.py")
    runner = ROOT / "product/runner"
    for path in (runner / "Cargo.toml", runner / "tests/preview_physics_admission.rs", *(runner / "src").rglob("*.rs")):
        assert controls.matches(path.relative_to(ROOT).as_posix())
    for path in (ROOT / "product/runner/verification").rglob("test_*.py"):
        assert ".".join(path.relative_to(ROOT).with_suffix("").parts) in controls.argv
        assert controls.matches(path.relative_to(ROOT).as_posix())


@pytest.mark.parametrize("unit", ["MOD-03", "MOD-07"])
def test_missing_numerical_declaration_fails_before_selection(tmp_path, monkeypatch, unit):
    parts = {name: Namespace(planned=True, path=path)
             for name, path in (("MOD-03", "crates/solver-kernel"), ("MOD-07", "crates/case-solving"))}
    entry = f"product/{parts[unit].path}/src/lib.rs"
    file = tmp_path / entry
    file.parent.mkdir(parents=True)
    file.touch()
    monkeypatch.setattr(selection, "inventory", lambda *args: ([], {entry}))
    monkeypatch.setattr(change, "layout", lambda root: (parts, set(), {}))
    args = Namespace(group="numerical")
    assert change.plan(tmp_path, args, {}, {}, candidate=("base", set())).checks == ()
    parts[unit].planned = False
    with pytest.raises(ValueError, match="missing numerical"):
        change.plan(tmp_path, args, {}, {}, candidate=("base", {"product/runner/src/lib.rs"}))
    parts[unit].planned = True
    file.write_text("pub fn solve() {}")
    with pytest.raises(ValueError, match="missing numerical"):
        change.plan(tmp_path, args, {}, {}, candidate=("base", {"docs/note.md"}))


@pytest.mark.parametrize("event", ["pull_request", "merge_group", "push", "workflow_dispatch", "schedule", "local"])
def test_numerical_job_receives_fixed_commits_even_on_full_runs(generated, event):
    root, base = generated
    (root / INPUT).write_text("second")
    current = commit(root)
    if event == "push":
        (root / INPUT).write_text("third")
        current = commit(root)
        assert git(root, "rev-parse", "HEAD^1") != base
    if event in {"pull_request", "merge_group"}:
        divergent = git(root, "commit-tree", f"{base}^{{tree}}", "-p", base, "-m", "base advanced")
        assert divergent not in {base, current}
        git(root, "branch", "supplier", divergent)
    else:
        git(root, "branch", "supplier", base)
    prior = "" if event in {"workflow_dispatch", "schedule"} else "supplier"
    head, (previous, paths) = gate_trials.comparison(root, event, prior, "HEAD")
    assert (previous, head) == (base, current)
    assert paths == ({INPUT} if event in {"pull_request", "merge_group", "push"} else None)
    git(root, "branch", "-f", "supplier", "HEAD")
    reader = check("numerical-comparison", "product/reference/**")
    selected = selection.select({}, [reader], set(), paths, locations=set())
    assigned = change.partition(selected, "numerical", event, previous, head)
    assert assigned.checks[0].argv[-6:] == ("--event", event, "--base", base, "--head", current)


@pytest.fixture
def numerical_project():
    parts, locations = structure.read(ROOT)
    live = {name: replace(part, planned=False) for name, part in parts.items()}
    expected = {"MOD-01", "MOD-02", "MOD-03", "MOD-04", "MOD-05", "MOD-06", "MOD-07",
                "MOD-08", "MOD-13", "MOD-14", "MOD-18"}
    assert set(change.NUMERICAL_PARTS) == expected
    census, = [c for c in selection.parse(DECL, (ROOT / DECL).read_text()) if c.id == "reference-census"]
    classification, = [path for path in census.inputs if path.endswith("/ReferenceClassification.csv")]
    assert classification == "execution/_Decomposition/ReferenceClassification.csv"
    reader = selection.Check(
        "numerical-comparison", "product/runner/swbpipe-checks.json",
        ("python3", "-B", "-m", "product.runner.verification.numerical"),
        ("product/reference/**", "product/runner/**", "product/Cargo.toml", "product/Cargo.lock",
         "fixtures/**", classification, "tools/software_workflow/numerical_outputs.py",
         *(f"product/{live[name].path}/**" for name in sorted(expected | {"MOD-19"}))))
    return live, locations, reader, census


def test_reopening_is_part_of_one_validated_numerical_comparison(numerical_project, monkeypatch, capsys):
    parts, locations, reader, _ = numerical_project
    store = parts["MOD-14"].path
    app = parts["MOD-19"].path
    graph = {store: set(), app: {store}}
    inputs = {f"product/{unit}/src/lib.rs" for unit in graph}
    checks = [reader]
    monkeypatch.setattr(selection, "inventory", lambda *args: (checks, inputs))
    monkeypatch.setattr(change, "layout", lambda root: (parts, locations, {}))
    monkeypatch.setattr(change.native_readers, "readers", lambda *args: set())

    def inspect(path):
        result = change.plan(ROOT, Namespace(), graph, {}, candidate=("base", {path}))
        return result, capsys.readouterr().out

    for path in sorted(inputs):
        result, text = inspect(path)
        assert result.checks == (reader,) and not result.fallback
        assert "(reopen)" not in text
        assert "Solve from reopened inputs is included in numerical-comparison" in text
    result, text = inspect("docs/notes.md")
    assert result.checks == () and "(reopen)" not in text
    assert "included in numerical-comparison" not in text
    for unit in graph:
        checks[:] = [replace(reader, inputs=tuple(p for p in reader.inputs if p != f"product/{unit}/**"))]
        with pytest.raises(ValueError, match="missing numerical comparison inputs"):
            inspect(f"product/{unit}/src/lib.rs")
    checks[:] = [reader]
    for name in ("MOD-14", "MOD-19"):
        built = parts[name]
        parts[name] = replace(built, planned=True)
        assert "(reopen)" in inspect("docs/notes.md")[1]
        parts[name] = built


@pytest.mark.parametrize("populated", [("MOD-03",), ("MOD-07",), ("MOD-03", "MOD-07")])
def test_populated_entry_keeps_its_input_even_when_marked_planned(tmp_path, numerical_project, populated):
    live, _, reader, _ = numerical_project
    planned = {name: replace(part, planned=True) for name, part in live.items()}
    tracked = set()
    for name in populated:
        entry = f"product/{planned[name].path}/src/lib.rs"
        tracked.add(entry)
        (tmp_path / entry).parent.mkdir(parents=True)
        (tmp_path / entry).write_text("pub fn solve() {}")
    actual = change.populated_solver(tmp_path, planned, tracked)
    change.require_numerical_reader(planned, [reader], populated=actual)
    for name in populated:
        required = f"product/{planned[name].path}/**"
        inputs = tuple(path for path in reader.inputs if path != required)
        with pytest.raises(ValueError, match="missing numerical comparison inputs"):
            change.require_numerical_reader(planned, [replace(reader, inputs=inputs)], populated=actual)


def test_numerical_declaration_cannot_hide_a_missing_supplier_or_replace_the_command(numerical_project):
    live, locations, reader, census = numerical_project
    checks = [reader]
    change.require_numerical_reader(live, checks, populated={"MOD-03", "MOD-07"})
    for path in reader.inputs:
        narrowed = replace(reader, inputs=tuple(item for item in reader.inputs if item != path))
        with pytest.raises(ValueError, match="missing numerical comparison inputs"):
            change.require_numerical_reader(live, [narrowed], populated={"MOD-03", "MOD-07"})
        concrete = path.replace("**", "src/lib.rs")
        selected = selection.select({}, checks, {concrete}, {concrete}, locations=locations)
        assert selected.checks == (reader,)
        if concrete not in ("product/Cargo.toml", "product/Cargo.lock") and not concrete.startswith("fixtures/"):
            assert not selected.fallback
    for invalid in (replace(reader, argv=("python3", "wrong.py")),
                    replace(reader, argv=(*reader.argv, "--extra")),
                    replace(reader, declaration=DECL), replace(reader, output=OUTPUT),
                    replace(reader, requirements="product/runner/extra-reqs.txt")):
        with pytest.raises(ValueError, match="invalid numerical comparison"):
            change.require_numerical_reader(live, [invalid], populated={"MOD-03", "MOD-07"})
    document, = [path for path in census.inputs if path.endswith("/DECOMPOSITION.md")]
    for path in ("docs/notes.md", document):
        assert not selection.select({}, checks, set(), {path}, locations=locations).checks


@pytest.mark.parametrize("path", [
    "product/Cargo.toml", "product/Cargo.lock", "fixtures/diagnostics/solve_input_missing_codes.json",
    "product/reference/core/product_physics/tests/fixtures/pressure_reference/SOURCE_ODWALL_EXPECTATIONS.json",
    "product/reference/fixtures/results/invented/tp_phys_015_section_property_stress_evidence_envelope.json",
    "product/reference/validation/references/t4_i9/arc_load_references.txt",
    "product/reference/supports/motion.json",
])
def test_shared_inputs_keep_the_full_plan_after_numerical_registration(path, numerical_project):
    _, locations, reader, other = numerical_project
    graph = {"crates/solver-kernel": set(), "crates/case-solving": {"crates/solver-kernel"},
             "crates/units": set(), "runner": {"crates/case-solving"}, "window/shell": set()}
    for paths in ({path}, {path, "product/crates/units/src/lib.rs"}):
        plan = selection.select(graph, [reader, other], {path}, paths, locations=locations)
        assert plan.units == graph.keys()
        assert plan.regressions and plan.workspace_target is None
        assert plan.checks == (reader, other)
        assert plan.fallback == (path,)


def test_numerical_controls_alone_do_not_claim_the_comparison(capsys):
    reader = check("numerical-comparison.controls", "product/runner/**")
    selection.report(selection.Plan(set(), (reader,), False, ()), [reader])
    assert "(numerical-comparison)" in capsys.readouterr().out


def test_every_ordinary_check_has_one_job_including_new_declarations():
    from tools.software_workflow import reader_outputs

    checks, _ = selection.inventory(ROOT, None, None)
    extra = replace(check("other", "product/future/**"), declaration="product/future/swbpipe-checks.json")
    full = selection.Plan({"app", "window/shell"}, (*checks, extra), True, ("unclassified",))
    ordinary = change.partition(full, "readers", "push", "base", "head")
    jobs, digest = change.split_readers(ordinary, True)
    assert set(jobs) == set(reader_outputs.PARTS)
    assert jobs["checks"] == (replace(ordinary, checks=()), True)
    assert Counter(c for plan, _ in jobs.values() for c in plan.checks) == Counter(ordinary.checks)
    for part, (plan, trials) in jobs.items():
        if part != "checks":
            assert not trials and not plan.regressions and not plan.workspace_target and not plan.register_targets
            assert plan.checks == tuple(c for c in ordinary.checks if c in plan.checks)
    by_id = {c.id: part for part, (plan, _) in jobs.items() for c in plan.checks}
    assert selection.NUMERICAL not in by_id
    assert by_id["other"] == by_id["extensions.native-session"] == "native"
    assert by_id["reference-values"] == by_id["condition-preview"] == "reference"
    assert by_id["real-window"] == by_id["case-entry"] == by_id["window-entry-actions"] == "window"
    assert by_id["extensions.window-panels"] == "panels"
    assert change.split_readers(ordinary, True)[1] == digest
    assert change.split_readers(ordinary, False)[1] != digest
    for altered in (replace(ordinary, checks=ordinary.checks[:-1]),
                    replace(ordinary, checks=(*ordinary.checks[:-1], replace(extra, argv=("changed",)))),
                    replace(ordinary, register_targets=("other",)), replace(ordinary, regressions=False)):
        assert change.split_readers(altered, True)[1] != digest


def test_reader_job_reports_only_after_its_commands_succeed(tmp_path, monkeypatch):
    from tools.software_workflow import reader_outputs

    base, head = "a" * 40, "b" * 40
    comparison = head, (base, {"product/checks/change.py"})
    monkeypatch.setattr(change.changeset, "commit", lambda root, ref: {base: base}[ref])
    monkeypatch.setattr(gate_trials, "comparison", lambda *args: comparison)
    for name in ("stage_window", "install_window", "native_graph", "window_graph"):
        monkeypatch.setattr(change.workspace, name, lambda *args: {})
    monkeypatch.setattr(change.rust_inputs, "sources", lambda *args: None)
    checks = tuple(replace(check(name, INPUT), argv=(name,)) for name in
                   ("read-one", "read-two", "real-window", "extensions.window-panels", selection.NUMERICAL))
    selected = selection.Plan(set(), checks, True, ())
    monkeypatch.setattr(change, "plan", lambda *args, **kwargs: selected)
    output = tmp_path / "outputs"
    monkeypatch.setenv("GITHUB_OUTPUT", str(output))
    calls = []
    def run(argv, root, kind):
        calls.append(kind if kind == "pytest" else argv[0])
    monkeypatch.setattr(change.verdict, "run", run)

    def invoke(group, part):
        monkeypatch.setattr(sys, "argv", ["change", "--external", "--group", group, "--reader-part", part,
                                         "--event", "pull_request", "--base", base, "--head", head])
        change.main()

    for group in ("all", "numerical"):
        with pytest.raises(SystemExit):
            invoke(group, "checks")
    monkeypatch.setattr(sys, "argv", ["change", "--external", "--group", "readers",
                                      "--reader-part", "checks", "--numerical-part", "head"])
    with pytest.raises(SystemExit):
        change.main()
    assert not output.exists() and not calls
    for part in reader_outputs.PARTS:
        invoke("readers", part)
    assert calls == ["pytest", "read-one", "read-two", "real-window", "extensions.window-panels"]
    records = output.read_text().splitlines()
    assert len(records) == len(reader_outputs.PARTS)
    outputs = dict(line.split("=") for line in records)
    checks_job = {"outputs": {"checks": outputs.pop("checks")}}
    assert reader_outputs.matched(checks_job, {"outputs": outputs},
                                  {"outputs": {"clean_base": f"base:{base}:{head}:no-worker"}})
    output.unlink()
    def fail(*args):
        raise ValueError("trial failed")
    monkeypatch.setattr(change.verdict, "run", fail)
    for part in ("reference", "checks"):
        with pytest.raises(ValueError, match="trial failed"):
            invoke("readers", part)
    assert not output.exists()


def test_reader_plan_publishes_selected_parts_and_refuses_conflicts(tmp_path, monkeypatch):
    from tools.software_workflow import reader_outputs

    base, head = "a" * 40, "b" * 40
    comparison = head, (base, {"product/window/shell/src/styles.css"})
    monkeypatch.setattr(change.changeset, "commit", lambda root, ref: {base: base}[ref])
    monkeypatch.setattr(gate_trials, "comparison", lambda *args: comparison)
    for name in ("stage_window", "install_window", "native_graph", "window_graph"):
        monkeypatch.setattr(change.workspace, name, lambda *args: {})
    monkeypatch.setattr(change.rust_inputs, "sources", lambda *args: None)
    window_check = replace(check("real-window", INPUT), declaration="product/window/shell/swbpipe-checks.json",
                           argv=("real-window",))
    selected = selection.Plan(set(), (window_check,), False, ())
    monkeypatch.setattr(change, "plan", lambda *args, **kwargs: selected)
    env = {"GITHUB_EVENT_NAME": "pull_request", "BASE_SHA": base, "HEAD_SHA": head,
           "GITHUB_RUN_ID": "310", "GITHUB_RUN_ATTEMPT": "2"}
    for key, value in env.items():
        monkeypatch.setenv(key, value)
    output = tmp_path / "plan-outputs"
    monkeypatch.setenv("GITHUB_OUTPUT", str(output))
    monkeypatch.setattr(sys, "argv", ["change", "--plan", "--event", "pull_request", "--base", base, "--head", head])
    change.main()
    produced = dict(line.split("=", 1) for line in output.read_text().splitlines())
    assert produced["declarations"] == '["window"]'
    assert produced["numerical"] == "not-selected"
    assert produced["window"] == "selected" and produced["native"] == "none"
    parsed = reader_outputs.parse_plan({"result": "success", "outputs": produced}, env)
    assert parsed is not None and parsed["active"] == ("window",) and parsed["numerical"] is False

    output.unlink()
    monkeypatch.setattr(change, "plan", lambda *args, **kwargs: selection.Plan(set(), (), False, ()))
    monkeypatch.setenv("GITHUB_OUTPUT", str(output))
    change.main()
    empty = dict(line.split("=", 1) for line in output.read_text().splitlines())
    assert empty["declarations"] == "[]" and empty["numerical"] == "not-selected"

    monkeypatch.delenv("GITHUB_OUTPUT", raising=False)
    with pytest.raises(ValueError, match="GITHUB_OUTPUT"):
        change.main()
    monkeypatch.setenv("GITHUB_OUTPUT", str(output))
    monkeypatch.setattr(sys, "argv", ["change", "--plan", "--group", "readers", "--event", "pull_request",
                                      "--base", base, "--head", head])
    with pytest.raises(SystemExit):
        change.main()


def test_reader_command_on_populated_project(tmp_path, monkeypatch, capsys, numerical_project):
    parts, locations, reader, _ = numerical_project
    git(tmp_path, "init", "-q")
    module = tmp_path / "product/checks/change.py"
    monkeypatch.setattr(change, "__file__", str(module))
    monkeypatch.setattr(change, "layout", lambda root: (parts, locations, {}))
    monkeypatch.setattr(change.workspace, "stage_window", lambda *args: None)
    monkeypatch.setattr(change.workspace, "install_window", lambda *args: None)
    native = {"crates/solver-kernel": set(), "runner": {"crates/solver-kernel"}}
    monkeypatch.setattr(change.workspace, "native_graph", lambda root: native)
    monkeypatch.setattr(change.workspace, "window_graph", lambda root: {})
    monkeypatch.setattr(change.rust_inputs, "sources", lambda *args: None)
    calls = []
    monkeypatch.setattr(change.verdict, "run", lambda argv, root, kind: calls.append((kind, argv)))
    monkeypatch.setattr(gate_trials, "drill", lambda root: calls.append(("gate", "drill")))
    declaration = tmp_path / reader.declaration
    declaration.parent.mkdir(parents=True)
    declaration.write_text(json.dumps(dict(checks=[
        dict(id=reader.id, argv=reader.argv, inputs=reader.inputs),
        dict(id="another", argv=["python3", "independent.py"], inputs=["product/reference/**"]),
    ])))
    base = commit(tmp_path)

    def execute(group, *options):
        monkeypatch.setattr(sys, "argv", ["change", "--external", "--group", group, *options])
        calls.clear()
        change.main()
        if group == "numerical":
            assert all(mode == "external" for mode, _ in calls)
        return [cmd for mode, cmd in calls if mode == "external"], capsys.readouterr().out

    for path in ("docs/note.md", "product/crates/solver-kernel/src/lib.rs", "product/reference/data.txt"):
        file = tmp_path / path
        file.parent.mkdir(parents=True, exist_ok=True)
        file.write_text("change")
        head = commit(tmp_path)
        tip = git(tmp_path, "commit-tree", f"{base}^{{tree}}", "-p", base, "-m", "other branch")
        args = ("--event", "pull_request", "--base", tip, "--head", "HEAD")
        git(tmp_path, "update-ref", "refs/heads/target", tip)
        for event in ("pull_request", "merge_group"):
            witness = tmp_path / ".git" / "reader-output"
            witness.write_text("")
            monkeypatch.setenv("GITHUB_OUTPUT", str(witness))
            execute("readers", "--event", event, "--base", "target", "--head", "HEAD", "--reader-part", "native")
            assert witness.read_text().startswith(f"native=native:{base}:{head}:{tip}:")
        numeric, output = execute("numerical", *args)
        readers, _ = execute("readers", *args)
        both, _ = execute("all", *args)
        assert both == numeric + readers
        for part in ("comparison", "base", "head"):
            witness = tmp_path.parent / (tmp_path.name + "-" + part)
            witness.write_text("")
            monkeypatch.setenv("GITHUB_OUTPUT", str(witness))
            hosted, _ = execute("numerical", *args, "--numerical-part", part)
            if numeric:
                assert hosted == [[*numeric[0], "--part", part]]
                assert witness.read_text() == ""
            else:
                assert not hosted
                expected = (("clean", "base"), ("clean", "head")) if part == "comparison" else (("worker", part),)
                assert witness.read_text().splitlines() == [
                    f"{source}_{side}={side}:{base}:{head}:not-selected" for source, side in expected]
        if path.startswith("docs/"):
            assert not both and "No numerical comparison selected for this change" in output
        else:
            assert numeric == [[*reader.argv, "--event", "pull_request", "--base", base, "--head", head]]
            assert "No numerical comparison" not in output
            assert readers == ([["python3", "independent.py"]] if path.endswith("data.txt") else [])
        base = head
    previous = git(tmp_path, "rev-parse", "HEAD^1")
    for group in ("all", "numerical"):
        commands, _ = execute(group)
        assert commands[0] == [*reader.argv, "--event", "local", "--base", previous, "--head", base]
    declaration.unlink()
    commit(tmp_path)
    with pytest.raises(ValueError, match="missing numerical"):
        execute("numerical")


def test_document_edits_reach_the_checks_of_their_registers(monkeypatch):
    tracked = git(ROOT, "ls-files", "-z").split("\0")
    records = {p.removeprefix("execution/"): p for p in tracked if p.startswith("execution/")}
    objectives = "objectives_and_deliverables_agree_in_both_directions"
    account = "mechanics_and_total_dispositions_match_the_earlier_version_account"
    order = "solver_kernel_order_in_scopes_and_needs_matches_structure"
    timing = "ordinary_kernel_corrections_precede_the_number_gate_change"
    handoffs = "direct_input_handoffs_agree_with_the_solver_order"
    core = "application_core_order_is_readable_and_has_direct_needs"
    expected = {
        "_Decomposition/DECOMPOSITION.md": {objectives, account, order, handoffs, core,
                                           "decisions_and_product_definition_in_the_decomposition"},
        "_Decomposition/Deliverables.csv": {objectives, timing},
        "_Decomposition/EarlierVersionAccount.csv": {account, timing},
        "_Decomposition/ScopeLedger.csv": {timing},
        "PKG-03/DEL-03-02/ScopeOfWork.md": {order, timing, handoffs},
        "PKG-03/DEL-03-02/deliverable.yaml": {order, timing},
        "PKG-03/DEL-03-09/deliverable.yaml": {order, handoffs},
        "PKG-03/DEL-03-12/deliverable.yaml": {order, handoffs},
        "PKG-03/DEL-03-15/ScopeOfWork.md": {order, handoffs},
        "PKG-03/DEL-03-15/deliverable.yaml": {order, handoffs},
        "PKG-05/DEL-05-01/ScopeOfWork.md": {order},
        "PKG-01/DEL-01-01/deliverable.yaml": {order},
    }
    for name in ("PKG-10/DEL-10-09/deliverable.yaml", "PKG-10/DEL-10-08/deliverable.yaml",
                 "PKG-12/DEL-12-01/deliverable.yaml"):
        expected[name] = {order, core}
    assert "tools/deliverables/test_cli.py::test_" + core in selection.register_tests({"execution/PRODUCT_STRUCTURE.md"})
    commands = []
    monkeypatch.setattr(change.verdict, "run", lambda argv, root, kind: commands.append((argv, kind)))
    pins = "tools/software_workflow/test_repository_checks.py::test_the_live_prd_matches_its_pin"
    assert selection.register_tests({"docs/PRD.md"}) == (pins,)
    for name, targets in expected.items():
        paths = {records[name]}
        selected = selection.select({}, [], set(), paths, locations=set())
        wanted = {"tools/deliverables/test_cli.py::test_" + t for t in targets}
        assert set(selected.register_targets) == wanted
        assert not selected.regressions
        change.external(ROOT, selected)
        assert commands.pop() == ([sys.executable, "-m", "pytest", "-q", *selected.register_targets], "pytest")
        assert not change.partition(selected, "numerical", "pull_request", "base", "head").register_targets
        full = selection.select({}, [], set(), paths | {"product/checks/change.py"}, locations=set())
        assert full.regressions and not full.register_targets
    combined = selection.select({}, [], set(), {records[name] for name in expected}, locations=set())
    assert len(set(combined.register_targets)) == len(combined.register_targets) == 7
    change.external(ROOT, combined)
    assert commands == [([sys.executable, "-m", "pytest", "-q", *combined.register_targets], "pytest")]


@pytest.mark.parametrize("event", ["pull_request", "merge_group"])
def test_native_tests_reading_data_outside_the_build_graph(generated, event, monkeypatch):
    root, _ = generated
    graph = {"crates/units": set(), "crates/operations": set(), "app": {"crates/operations"},
             "runner": set(), "runner/bindings/sample": set(), "crates/results": {"crates/units"}}
    asset = root / "product/crates/units/tests/fixtures/two words.json"
    asset.parent.mkdir(parents=True)
    asset.write_text("1")
    for unit, macro in (("crates/operations", "include_str"), ("runner/bindings/sample", "include_bytes")):
        source = root / "product" / unit / "tests/support/read.rs"
        source.parent.mkdir(parents=True)
        up = "../" * (unit.count("/") + 3)
        source.write_text(f'fn sample() {{ let _ = {macro}!("{up}crates/units/tests/fixtures/two words.json"); }}')
    unrelated = root / "product/app/src/lib.rs"
    unrelated.parent.mkdir(parents=True)
    unrelated.write_text('// include_str!("../../crates/units/tests/fixtures/two words.json");')
    dormant = "product/runner/tests/detached.rs"
    (root / dormant).parent.mkdir()
    (root / dormant).write_text('fn read() { let _ = include_str!("../../crates/units/tests/fixtures/two words.json"); }')
    parts, locations, _ = change.layout(root)
    live = {("D-9", "fixture"): Namespace(paths={dormant}, operation="")}
    monkeypatch.setattr(change, "layout", lambda root: (parts, locations, live))
    args = Namespace(event=event, base=commit(root), head="HEAD")
    asset.write_text("2")
    commit(root)
    for remove in (False, True):
        if remove:
            asset.unlink()
            commit(root)
        selected = change.plan(root, args, graph, {})
        assert selected.units == {"crates/units", "crates/results", "crates/operations", "runner/bindings/sample"}
        assert not selected.fallback
    asset.write_text("1")
    asset.with_name("other.json").write_text("3")
    commit(root)
    assert change.plan(root, args, graph, {}).units == {"crates/units", "crates/results"}


def test_document_reader_is_explained_on_the_consumed_input_only(generated, capsys):
    root, _ = generated
    source = root / "product/crates/units/tests/licence.rs"
    source.parent.mkdir(parents=True)
    source.write_text('const LICENCE: &str = include_str!("../../../../LICENSE");')
    owners = root / "product/checks/outside.json"
    owners.parent.mkdir()
    owners.write_text(json.dumps({"documents": ["LICENSE", "README.md"]}))
    (root / "LICENSE").write_text("2026")
    base = commit(root)
    (root / "LICENSE").write_text("2027")
    (root / "README.md").write_text("guide")
    commit(root)
    selected = change.plan(root, Namespace(event="pull_request", base=base, head="HEAD"), {"crates/units": set()}, {})
    assert selected.units == {"crates/units"} and not selected.fallback
    lines = capsys.readouterr().out.splitlines()
    assert "Input LICENSE → native data readers crates/units" in lines
    assert "Input README.md → document and repository safeguards" in lines


def test_native_data_readers_in_the_product():
    graph = change.workspace.native_graph(ROOT / "product")
    cases = {
        "product/crates/combinations/src/lib.rs": "crates/solver-kernel",
        "product/crates/case-solving/src/lib.rs": "crates/results",
        "product/crates/case-solving/tests/fixtures/exact_pressure_connected_request.json": "crates/results",
        "product/crates/self-weight-plan/tests/fixtures/applied_self_weight_v1.json": "crates/case-solving",
    }
    for path, reader in cases.items():
        selected = change.plan(ROOT, Namespace(), graph, {}, candidate=(None, {path}))
        assert reader in selected.units, path
        assert not selected.fallback


def test_separate_loads_unit_runs_the_numerical_comparison(monkeypatch):
    path = "product/crates/self-weight-plan/src/lib.rs"
    graph = change.workspace.native_graph(ROOT / "product")
    selected = change.plan(ROOT, Namespace(), graph, {}, candidate=(None, {path}))
    assert [c.id for c in selected.checks].count("numerical-comparison") == 1
    assert not selected.fallback
    checks, tracked = selection.inventory(ROOT, None, None)
    narrowed = [replace(c, inputs=tuple(p for p in c.inputs if p != "product/crates/self-weight-plan/**"))
                if c.id == "numerical-comparison" else c for c in checks]
    monkeypatch.setattr(selection, "inventory", lambda *args: (narrowed, tracked))
    with pytest.raises(ValueError, match="missing numerical comparison inputs.*self-weight-plan"):
        change.plan(ROOT, Namespace(), graph, {}, candidate=(None, {path}))


def test_data_only_change_runs_the_consumer_even_without_a_cargo_edge(generated, tmp_path_factory):
    root, _ = generated
    product = root / "product"
    (product / "Cargo.toml").write_text('[workspace]\nresolver="3"\nmembers=["crates/*"]\n')
    for name in ("units", "results", "operations"):
        unit = product / "crates" / name
        (unit / "src").mkdir(parents=True)
        (unit / "Cargo.toml").write_text(f'[package]\nname="{name}"\nversion="0.1.0"\nedition="2024"\n')
        (unit / "src/lib.rs").touch()
    sample = product / "crates/units/table.txt"
    sample.write_text("0")
    (product / "crates/results/src/lib.rs").write_text(
        '#[test] fn compare_table() { assert_eq!(include_str!("../../units/table.txt"), "1"); }\n')
    subprocess.run(["cargo", "generate-lockfile", "--offline"], cwd=product, check=True)
    graph = change.workspace.native_graph(product)
    assert not graph["crates/results"]
    args = Namespace(event="pull_request", base=commit(root), head="HEAD")
    build = tmp_path_factory.mktemp("native-inputs")
    for number in ("1", "2"):
        sample.write_text(number)
        commit(root)
        selected = change.plan(root, args, graph, {})
        assert selected.units == {"crates/units", "crates/results"}
        command, = change.workspace.cargo_tests(product, "crates/results", all_features=False)
        command.extend(["--offline", "--target-dir", str(build)])
        result = subprocess.run(command, cwd=product, capture_output=True, text=True)
        if number == "1":
            assert result.returncode == 0 and "test compare_table ... ok" in result.stdout
        else:
            assert result.returncode != 0 and "test compare_table ... FAILED" in result.stdout


@pytest.mark.parametrize("unit,macro", [
    ("runner/bindings/sample", 'std::include_str!("{path}")'),
    ("runner/bindings/sample", 'include_bytes!(r"{path}")'),
    ("runner/bindings/sample", 'include_str!(r##"{path}"##)'),
    ("runner/bindings/sample", 'include_str!(/* shared input */ "{path}",)'),
    ("runner/bindings/sample", 'include_str!(concat!("{folder}", "table.txt"))'),
    ("runner/bindings/sample", '::core::include_bytes!(concat!(env!("CARGO_MANIFEST_DIR"), "/../../../crates/units/table.txt"))'),
    ("crates/results", 'std::include_bytes!("{path}")'),
])
def test_rust_data_syntax_and_feature_targets(generated, unit, macro):
    root, _ = generated
    provider = "runner" if unit == "crates/results" else "crates/units"
    graph = {unit: set(), provider: set(), "app": {unit}}
    asset = root / "product" / provider / "table.txt"
    asset.parent.mkdir(exist_ok=True, parents=True)
    asset.write_text("1")
    source = root / "product" / unit / "tests/extra.rs"
    source.parent.mkdir(exist_ok=True, parents=True)
    folder = "../" * (unit.count("/") + 2) + provider + "/"
    expression = macro.format(path=folder + asset.name, folder=folder)
    source.write_text(f'#[cfg(feature = "extra")] #[test] fn read() {{ let _ = {expression}; }}')
    base = commit(root)
    asset.write_text("2")
    commit(root)
    selected = change.plan(root, Namespace(event="pull_request", base=base, head="HEAD"), graph, {})
    assert selected.units == {unit, provider}
    assert not selected.fallback


def test_run_time_source_scans_and_original_inputs_reach_native_tests():
    graph = change.workspace.native_graph(ROOT / "product")
    for path, units in [
        ("product/crates/case-solving/src/deep/added.rs", {"crates/solver-kernel", "crates/results"}),
        ("product/crates/self-weight-plan/src/lib.rs", {"crates/results"}),
        ("product/runner/src/lib.rs", {"crates/results"}),
        ("product/crates/case-solving/tests/fixtures/preview_physics_invented_model.json", {"crates/results"}),
        ("product/crates/case-solving/tests/fixtures/preview_physics_unicode_ids_model.json", {"crates/results"}),
        ("product/crates/self-weight-plan/tests/fixtures/applied_self_weight_v1.json", {"crates/results"}),
    ]:
        selected = change.plan(ROOT, Namespace(), graph, {}, candidate=(None, {path}))
        assert units <= selected.units, path
        assert not selected.fallback


@pytest.mark.parametrize("action", ["add", "edit", "delete"])
@pytest.mark.parametrize("unit, folder, output", [
    ("crates/operations", "declarations", "operations.json"),
    ("crates/results", "kinds", "kinds.json"),
])
def test_packaged_declarations_reach_the_desktop_even_on_removal(generated, action, unit, folder, output):
    root, _ = generated
    source = "product/app/src/capabilities.rs"
    file = root / source
    file.parent.mkdir(parents=True)
    file.write_text(f'const DATA: &[u8] = include_bytes!(concat!(env!("OUT_DIR"), "/{output}"));')
    asset = f"product/{unit}/{folder}/test.json"
    data = root / asset
    data.parent.mkdir(parents=True)
    if action != "add":
        data.write_text("before")
    base = commit(root)
    if action == "delete":
        data.unlink()
    else:
        data.write_text("after")
    commit(root)
    graph = {"app": set(), unit: set(), "runner": set()}
    selected = change.plan(root, Namespace(event="pull_request", base=base, head="HEAD"), graph, {})
    assert selected.units == {"app", unit} and not selected.fallback

    def readers(name):
        return change.native_readers.readers(root, graph, {source}, {name}, {}, {}, set())

    assert readers(asset) == {"app"}
    assert readers(f"product/{unit}/{folder}/.json") == {"app"}
    assert readers(f"product/{unit}/{folder}/nested/record.json") == set()
    assert readers(f"product/{unit}/tests/test.json") == set()
    assert readers(f"product/{unit}/{folder}/test.txt") == set()


@pytest.mark.parametrize("source, expression", [
    ("app/src/capabilities.rs", 'concat!(env!("OUT_DIR"), "/unknown.json")'),
    ("app/src/capabilities.rs", 'concat!(env!("OTHER"), "/operations.json")'),
    ("app/src/capabilities.rs", 'concat!(env!("OUT_DIR"), "/operations.json", env!("EXTRA"))'),
    ("app/src/other.rs", 'concat!(env!("OUT_DIR"), "/operations.json")'),
    ("crates/example/src/capabilities.rs", 'concat!(env!("OUT_DIR"), "/operations.json")'),
])
def test_unknown_build_outputs_still_require_all_tests(tmp_path, source, expression):
    file = tmp_path / "product" / source
    file.parent.mkdir(parents=True)
    file.write_text(f'const DATA: &[u8] = include_bytes!({expression});')
    assert change.native_readers.readers(
        tmp_path, {"app": set(), "crates/example": set()}, {"product/" + source}, {"docs/note.md"}, {}, {}, set()
    ) is None


def test_an_unresolved_native_input_runs_the_full_plan(generated):
    root, _ = generated
    graph = {"crates/units": set(), "crates/results": set(), "runner": set()}
    source = root / "product/runner/src/lib.rs"
    source.parent.mkdir(parents=True)
    source.write_text('fn read() { let _ = include_bytes!(env!("TEST_INPUT")); }')
    asset = root / "product/crates/units/table.txt"
    asset.parent.mkdir(parents=True)
    asset.write_text("before")
    base = commit(root)
    asset.write_text("after")
    commit(root)
    selected = change.plan(root, Namespace(event="pull_request", base=base, head="HEAD"), graph, {})
    assert selected.units == graph.keys()
    assert selected.fallback == ("product/crates/units/table.txt",)
    assert selected.regressions and selected.workspace_target is None
    assert [check.id for check in selected.checks] == ["reference-models"]


def test_runtime_inputs_follow_the_test_directory_boundaries():
    parts, _, live = change.layout(ROOT)
    graph = {"crates/solver-kernel": set(), "crates/case-solving": set(), "crates/results": set()}
    tests = {"product/crates/results/tests/retained_precision_carriers.rs",
             "product/crates/solver-kernel/src/nonlinear_integration/structural_adapter/k5_tests.rs"}
    for name, expected in [
        ("product/crates/case-solving/src/a.rs", {"crates/solver-kernel", "crates/results"}),
        ("product/crates/case-solving/src/tests/a.rs", {"crates/solver-kernel"}),
        ("product/crates/case-solving/tests/a.rs", set()),
        ("product/crates/case-solving/fixtures/a.rs", set()),
        ("product/crates/case-solving/src/a.txt", set()),
        ("product/runner/bindings/sample/src/lib.rs", {"crates/results"}),
        ("product/app/src/main.rs", {"crates/results"}),
    ]:
        assert change.native_readers.readers(ROOT, graph, tests, {name}, parts, live, set()) == expected


@pytest.mark.parametrize("declaration", [
    'mod shared { include!("../../../../crates/units/src/lib.rs"); }',
    '#[path = "../../../../crates/units/src/lib.rs"] mod shared;',
])
def test_runner_binding_compiling_another_packages_source(generated, declaration, tmp_path_factory):
    root, _ = generated
    product = root / "product"
    binding = "runner/bindings/sample"
    (product / "Cargo.toml").write_text(
        '[workspace]\nresolver="3"\nmembers=["crates/*", "runner/bindings/*"]\n')
    for path in ("crates/units", "crates/operations", binding):
        package = product / path
        (package / "src").mkdir(parents=True)
        (package / "Cargo.toml").write_text(
            f'[package]\nname="{package.name}"\nversion="0.1.0"\nedition="2024"\n')
        (package / "src/lib.rs").touch()
    source = product / "crates/units/src/lib.rs"
    reader = product / binding / "tests/read.rs"
    reader.parent.mkdir()
    reader.write_text(declaration + '\n#[test] fn observes_value() { assert_eq!(shared::VALUE, 1); }\n')
    source.write_text("pub const VALUE: i32 = 1;\n")
    subprocess.run(["cargo", "generate-lockfile", "--offline"], cwd=product, check=True)
    baseline = commit(root)
    native = change.workspace.native_graph(product)
    assert native[binding] == set()
    command, = change.workspace.cargo_tests(product, binding, all_features=False)
    command.extend(["--offline", "--target-dir", str(tmp_path_factory.mktemp("binding-source"))])
    subprocess.run(command, cwd=product, check=True)
    source.write_text("pub const VALUE: i32 = 2;\n")
    commit(root)
    result = subprocess.run(command, cwd=product, capture_output=True, text=True)
    assert result.returncode != 0 and "test observes_value ... FAILED" in result.stdout
    for event in ("pull_request", "merge_group"):
        actual = change.plan(root, Namespace(event=event, base=baseline, head="HEAD"), native, {})
        assert actual.units == {"crates/units", binding} and not actual.fallback


def test_indirect_macro_in_a_binding_requires_full_selection(generated):
    root, _ = generated
    source = root / "product/runner/bindings/example/src/lib.rs"
    source.parent.mkdir(parents=True)
    source.write_text('macro_rules! m { ($read:ident) => { $read!("../../../../crates/units/data.txt") }; } const X: &str = m!(include_str);')
    asset = root / "product/crates/units/data.txt"
    asset.parent.mkdir(parents=True)
    asset.write_text("a")
    base = commit(root)
    asset.write_text("b")
    commit(root)
    graph = {"crates/units": set(), "runner/bindings/example": set(), "runner": set()}
    plan = change.plan(root, Namespace(event="merge_group", base=base, head="HEAD"), graph, {})
    assert plan.fallback and plan.units == graph.keys()


def test_unknown_and_direct_reads_in_one_package_are_order_independent(generated):
    root, _ = generated
    assets = root / "product/crates/units"
    assets.mkdir(parents=True)
    sample = assets / "data.txt"
    sample.write_text("before")
    direct = root / "product/runner/tests/direct.rs"
    direct.parent.mkdir(parents=True)
    direct.write_text('fn show() { let _ = include_str!("../../crates/units/data.txt"); }')
    opaque = direct.with_name("opaque.rs")
    opaque.write_text('fn show() { let _ = include_str!(env!("EXAMPLE")); }')
    graph = {"runner": set(), "crates/units": set(), "app": set()}
    paths = {sample.relative_to(root).as_posix()}
    for order in [(direct, opaque), (opaque, direct)]:
        tracked = [file.relative_to(root).as_posix() for file in order]
        assert change.native_readers.readers(root, graph, tracked, paths, {}, {}, set()) == {"runner"}


def test_undeclared_production_module_in_binding_requires_full_selection(generated):
    root, _ = generated
    source = root / "product/runner/bindings/example/src/lib.rs"
    source.parent.mkdir(parents=True)
    source.write_text('#[path = "../../../../crates/units/src/lib.rs"] mod shared;')
    provider = root / "product/crates/units/src/lib.rs"
    provider.parent.mkdir(parents=True)
    provider.write_text("pub const VALUE: i32 = 1;")
    base = commit(root)
    graph = {"crates/units": set(), "runner/bindings/example": set(), "runner": {"runner/bindings/example"}}
    provider.write_text("pub const VALUE: i32 = 2;")
    commit(root)
    selected = change.plan(root, Namespace(event="pull_request", base=base, head="HEAD"), graph, {})
    assert selected.fallback and selected.units == graph.keys()
