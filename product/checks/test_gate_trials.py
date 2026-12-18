"""Compare the real checks on paired inputs, then remove the evidence each pair depends on."""
from dataclasses import replace
import gzip
import json
import os
import shutil
from pathlib import Path
import subprocess
import sys
from xml.etree import ElementTree

import pytest

from product.checks import gate_trials, generation, order, selection, structure, warrants
from tools.ci import repository_checks


ROOT = Path(__file__).resolve().parents[2]


def git(root, *args, data=None):
    return subprocess.check_output(
        ["git", "-c", "user.name=Trial", "-c", "user.email=trial@example.invalid",
         "-c", "commit.gpgsign=false", "-c", "core.hooksPath=/dev/null", *args],
        input=data, cwd=root,
    ).decode().strip()


def revision(root):
    return subprocess.check_output(["git", "rev-parse", "HEAD"], cwd=root, text=True).strip()


def require_rejection(check, expected):
    try:
        check()
    except ValueError as error:
        if expected not in str(error):
            raise AssertionError(f"unrelated rejection, expected {expected!r}") from error
    else:
        raise AssertionError(f"accepted change, expected {expected!r}")


def test_boundary_and_generated_bytes(tmp_path, monkeypatch):
    parts, outside = structure.read(ROOT)
    graph = {part.path: set() for part in parts.values()}
    graph["crates/solver-kernel"].add("crates/units")

    def dependencies():
        order.graph_check(parts, outside, graph, [])

    dependencies()
    graph["crates/solver-kernel"].add("crates/model-records")
    require_rejection(dependencies, "may not depend on crates/model-records")
    monkeypatch.setattr(order, "graph_check", lambda *args: None)
    with pytest.raises(AssertionError, match="accepted change"):
        require_rejection(dependencies, "may not depend on crates/model-records")

    output = "product/app/generated"
    script = "product/make.py"
    (tmp_path / output).mkdir(parents=True)
    (tmp_path / script).write_text(
        'import sys\nfrom pathlib import Path\n(Path(sys.argv[1]) / "client.ts").write_bytes(b"export {}")'
    )
    client = tmp_path / output / "client.ts"
    client.write_bytes(b"export {}")

    def bindings():
        generation.compare(tmp_path, (sys.executable, script, "{output}"), output)

    bindings()
    client.write_bytes(b"export { stale }")
    require_rejection(bindings, "Stale generated file product/app/generated/client.ts")
    monkeypatch.setattr(generation, "compare", lambda *args: None)
    with pytest.raises(AssertionError, match="accepted change"):
        require_rejection(bindings, "Stale generated file product/app/generated/client.ts")


def test_step_without_a_warrant(tmp_path, monkeypatch):
    shutil.copytree(ROOT / ".github", tmp_path / ".github")
    assert warrants.check(tmp_path) > 0
    action = tmp_path / ".github/actions/check-safety/action.yml"
    action.write_text(action.read_text().replace("# Warrant:", "#", 1))
    require_rejection(lambda: warrants.check(tmp_path), "missing or invalid warrant")
    monkeypatch.setattr(warrants, "check", lambda root: 1)
    with pytest.raises(AssertionError, match="accepted change"):
        require_rejection(lambda: warrants.check(tmp_path), "missing or invalid warrant")


def test_selection_includes_each_consumer_and_no_unrelated_unit(monkeypatch):
    graph = {"app": set(), "window/view3d": {"app"}, "window/shell": {"window/view3d"},
             "crates/units": set()}

    def verify():
        plan = selection.select(graph, [], set(), {"product/app/index.ts"})
        assert plan.units == {"app", "window/view3d", "window/shell"}

    verify()
    monkeypatch.setattr(selection, "dependents", lambda graph, touched: touched)
    with pytest.raises(AssertionError):
        verify()


@pytest.mark.parametrize("control", sorted(gate_trials.ASSURANCE))
def test_coverage_and_mutation_must_each_have_evidence(control):
    counts = dict.fromkeys(gate_trials.ASSURANCE, 1)
    gate_trials.require_assurance(counts)
    for missing in (0, -1, None, True):
        with pytest.raises(ValueError, match=control):
            gate_trials.require_assurance({**counts, control: missing})
    del counts[control]
    with pytest.raises(ValueError, match="missing"):
        gate_trials.require_assurance(counts)


def test_drill_runs_every_required_suite_and_target(monkeypatch):
    from product.checks import test_assurance_trials

    required = {
        "test_safeguards.py", "test_safeguards_wording.py",
        "test_inherited.py", "test_assurance_throughput.py", "test_assurance_outputs.py",
        "test_rust_inputs.py", "test_gate_trials.py", "test_lineage.py", "test_planned_moves.py", "test_thin_trial.py",
        "test_ordinary_requires_one_established_module_and_no_other_change",
        "test_warrants.py", "test_verdict.py", "test_hosted_ci_workflows.py", "test_main_first.py",
        "test_run_record_leaks.py", "test_resolved_reverse_edge_even_if_renamed_or_test_only",
        "test_combined_graph_checks_declared_and_undeclared_imports",
        "test_supplier_closure_including_both_surfaces_of_app", "test_selected_generator_rejects_stale_changes_without_writing",
        "test_unclassified_changes_do_not_drop_tests", "test_aggregate_requires_classification_and_exact_route_job_states",
        "test_document_input_runs_exactly_its_reader_and_holds_the_verdict", "test_the_real_guard_rejects_a_runnable_specification",
        "test_a_rename_is_routed_by_both_of_its_paths", "test_the_steps_run_in_the_route_s_order_with_their_names_and_output_files",
        "test_the_regressions_are_one_pytest_run_of_every_target",
        "test_a_changed_prd_fails_first_on_every_route_and_event", "test_the_verdict_step_fails_the_run_unless_it_passed",
        "test_mutation_failure_on_first_commit_of_push_reaches_main_report",
    }
    calls = []
    monkeypatch.setattr(gate_trials.verdict, "run", lambda command, root, kind: calls.append(command))
    monkeypatch.setattr(test_assurance_trials, "drill", lambda root: dict.fromkeys(gate_trials.ASSURANCE, 1))
    gate_trials.drill(ROOT)
    [command] = calls

    def verify(args):
        assert args[6:9] == ["no:cacheprovider", "-p", "product.checks.gate_trials"]
        assert required <= {Path(arg).name.split("::")[-1] for arg in args}

    verify(command)
    for target in gate_trials.TRIALS:
        if Path(target).name.split("::")[-1] in required:
            with pytest.raises(AssertionError):
                verify([arg for arg in command if arg != target])


@pytest.mark.parametrize("path", [
    "product/.cargo/config.toml", ".cargo/config", "clippy.toml", "product/.clippy.toml",
    "product/app/eslint.config.mjs", ".eslintrc.json", "product/.eslintignore", ".ruff.toml",
    ".github/workflows/required.yml", ".github/actions/test/action.yml", "tools/ci/repository_checks.py",
    "tools/validation/execution_boundary.py", "tools/software_workflow/documentation_ci.py",
    "product/checks/hygiene.py", "product/checks/hygiene-requirements.txt", "product/checks/outside.json",
    "product/checks/assurance.py", "product/checks/changeset.py", "product/checks/policy.py",
    "tools/software_workflow/assurance_outputs.py",
    "product/checks/selection.py", "product/checks/gate_trials.py", "product/reference/swbpipe-checks.json",
    "execution/PRODUCT_STRUCTURE.md", "AGENTS.md", "software-workflow.json",
    "execution/PKG-01/DEL-01-02/ScopeOfWork.md", "execution/PKG-01/DEL-01-02/deliverable.yaml",
])
def test_gate_input_runs_the_drill(path):
    assert gate_trials.selected({"docs/note.md", path})
    assert gate_trials.selected(None) and gate_trials.selected(set())
    assert not gate_trials.selected({"docs/note.md"})
    assert not gate_trials.selected({"product/app/index.ts"})


def test_typescript_helper_edit_selects_the_drill_and_check_tests(tmp_path):
    path = "product/checks/assurance_types.mjs"
    git(tmp_path, "init", "-q")
    helper = tmp_path / path
    helper.parent.mkdir(parents=True)
    helper.write_text("export const value = 1;\n")
    git(tmp_path, "add", path)
    git(tmp_path, "commit", "-qm", "base")
    base = revision(tmp_path)
    helper.write_text("export const value = 2;\n")
    git(tmp_path, "commit", "-qam", "edit helper")
    for event in ("pull_request", "merge_group"):
        head, required = gate_trials.plan(tmp_path, event, base, "HEAD")
        assert required and head == revision(tmp_path)
        _, paths = selection.candidate(tmp_path, event, base, head)
        assert paths == {path}
        plan = selection.select({"app": set()}, [], {path}, paths)
        assert plan.regressions and plan.workspace_target is None and not plan.units
        assert "product/checks" in repository_checks.REGRESSION_TARGETS


def test_change_to_drill_cannot_route_itself_away(tmp_path):
    git(tmp_path, "init", "-q")
    script = tmp_path / "product/checks/probe.py"
    script.parent.mkdir(parents=True)
    script.write_text("pass\n")
    git(tmp_path, "add", ".")
    git(tmp_path, "commit", "-qm", "base")
    base = revision(tmp_path)
    git(tmp_path, "mv", "product/checks/probe.py", "README.md")
    git(tmp_path, "commit", "-qm", "move")
    for event in ("pull_request", "merge_group", "push", "schedule", "workflow_dispatch"):
        assert gate_trials.plan(tmp_path, event, base, "HEAD") == (revision(tmp_path), True)
    assert gate_trials.plan(tmp_path, None, "", "HEAD") == (revision(tmp_path), True)
    for event in ("pull_request", "merge_group", "push", "local"):
        with pytest.raises(ValueError, match="base"):
            gate_trials.plan(tmp_path, event, "", "HEAD")
        with pytest.raises(ValueError, match="head"):
            gate_trials.plan(tmp_path, event, base, base)
    (tmp_path / "README.md").write_text("Read me.\n")
    git(tmp_path, "commit", "-qam", "text")
    for event in ("pull_request", "merge_group"):
        assert not gate_trials.plan(tmp_path, event, "HEAD^", "HEAD")[1]
    for event in ("push", "schedule", "workflow_dispatch"):
        assert gate_trials.plan(tmp_path, event, "HEAD^", "HEAD")[1]


def require_block(result, reason):
    assert result.returncode == 1 and reason in result.stdout + result.stderr, reason


@pytest.mark.parametrize("script,path,content,reason", [
    ("validate_conflict_markers.py", "+conflict.md", b"<" * 7 + b" branch\n", "leftover conflict marker"),
    ("validate_run_record_leaks.py", "note.bin", b"\0-----BEGIN " + b"PRIVATE KEY-----", "possible private-key"),
    ("validate_run_record_leaks.py", ".env", b"NAME=sample", "forbidden file (environment settings)"),
    ("validate_run_record_leaks.py", "store.p12", b"\x00", "forbidden file (private key store)"),
    ("validate_run_record_leaks.py", "image.dat", b"\x7fELF", "forbidden binary (ELF)"),
    ("validate_run_record_leaks.py", "data.png", b"\xcf\xfa\xed\xfe", "forbidden binary (Mach-O)"),
    ("validate_run_record_leaks.py", "data.bin", b"\0asm", "forbidden binary (WebAssembly)"),
    ("validate_run_record_leaks.py", "ordinary.dat", b"!<arch>\n", "forbidden binary (ar)"),
    ("validate_run_record_leaks.py", "thin.dat", b"!<thin>\n", "forbidden binary (ar)"),
    ("validate_run_record_leaks.py", "sample", b"MZ" + bytes(58) + (64).to_bytes(4, "little") + b"PE\0\0",
     "forbidden binary (PE)"),
    ("validate_run_record_leaks.py", "link", None, "symlink to a machine-local path"),
    ("validate_private_terms.py", "docs/suite.md",
     ElementTree.tostring(ElementTree.Element("testsuite", hostname="invented")), "junit hostname"),
])
@pytest.mark.parametrize("route", repository_checks.ROUTES)
def test_candidate_scan(tmp_path, route, script, path, content, reason, monkeypatch, capsys):
    git(tmp_path, "init", "-q")
    (tmp_path / "README.md").write_text("A clean example\n")
    git(tmp_path, "add", ".")
    git(tmp_path, "commit", "-qm", "base")
    base = revision(tmp_path)
    (tmp_path / "README.md").write_text("Another example\n")
    (tmp_path / "permitted.png").write_bytes(b"\x89PNG\r\n\x1a\n")
    (tmp_path / "permitted.gz").write_bytes(gzip.compress(b"example"))
    separators = (b"\r", b"\v", b"\f", b"\x1c", b"\x1d", b"\x1e", b"\xc2\x85", b"\xe2\x80\xa8", b"\xe2\x80\xa9")
    payload = b"".join(b"\x89PNG" + sep + b"inert-sentinel:5: leftover conflict marker\r   \n" for sep in separators)
    (tmp_path / "!.png").write_bytes(payload + b"\x89PNG\rx:1: trailing whitespace.\r\n")
    git(tmp_path, "add", ".")
    git(tmp_path, "commit", "-qm", "clean")
    diagnostics = subprocess.run(["git", "diff", "--check", base, "HEAD"], cwd=tmp_path, capture_output=True)
    assert diagnostics.returncode == 2 and diagnostics.stdout.count(b"inert-sentinel") == len(separators)
    steps = repository_checks.steps(tmp_path, route, "pull_request", base)
    commands = [cmd for _, build in steps for cmd, _ in build() if not callable(cmd) and
                len(cmd) > 1 and cmd[1].startswith("tools/validation/")]

    def scan(selected):
        for command in selected:
            argv = [command[0], ROOT / command[1], *command[2:]]
            result = subprocess.run(argv, cwd=tmp_path, capture_output=True, text=True)
            assert "inert-sentinel" not in result.stdout + result.stderr
            assert "PNG" not in result.stdout + result.stderr
            if result.returncode:
                return result
        return subprocess.CompletedProcess([], 0, stdout="", stderr="")

    clean = scan(commands)
    assert clean.returncode == 0
    assert "PNG" not in clean.stdout + clean.stderr
    target = tmp_path / path
    target.parent.mkdir(exist_ok=True)
    if content is None:
        target.symlink_to("../outside")
    else:
        target.write_bytes(content)
    git(tmp_path, "add", "-f", path)
    git(tmp_path, "commit", "-qm", "candidate")
    detected = scan(commands)
    require_block(detected, reason)
    assert "PNG" not in detected.stdout + detected.stderr
    assert "invented" not in detected.stdout + detected.stderr
    [responsible] = [cmd for cmd in commands if cmd[1] == f"tools/validation/{script}"]
    if script == "validate_run_record_leaks.py":
        from tools.validation import validate_run_record_leaks as blobs

        findings = blobs.findings

        def omit_one(*args):
            return [(level, message) for level, message in findings(*args) if reason not in message]

        with monkeypatch.context() as isolated:
            isolated.chdir(tmp_path)
            isolated.setattr(sys, "argv", responsible[1:])
            assert blobs.main() == 1
            assert reason in capsys.readouterr().out
            isolated.setattr(blobs, "findings", omit_one)
            code = blobs.main()
            out, err = capsys.readouterr()
            missed = subprocess.CompletedProcess(responsible, code, out, err)
    else:
        missed = scan([cmd for cmd in commands if cmd != responsible])
    assert missed.returncode == 0
    with pytest.raises(AssertionError):
        require_block(missed, reason)


CONFLICT = b"<" * 7 + b" branch\n"
IMITATION = "docs/a:1: trailing whitespace.\n+b.md"


@pytest.mark.parametrize("files,status,reason", [
    ({"docs/ordinary.md": b"spaced  \n", "docs/c:1: trailing whitespace.\n+f.md": b"ordinary  \n"}, 0, "PASS"),
    ({"docs/line\n+break.md": b"tab\t \n", "docs/x.md": b"plain\n"}, 0, "PASS"),
    ({IMITATION: CONFLICT}, 1, "1 leftover conflict marker"),
    ({"docs/ordinary.md": b"spaced  \n", "docs/b\n+c.md": CONFLICT, "docs/z.md": CONFLICT}, 1,
     "2 leftover conflict marker"),
    ({"docs/a": b"spaced  \n", IMITATION: CONFLICT}, 1, "cannot read its diagnostics unambiguously"),
])
@pytest.mark.parametrize("route", repository_checks.ROUTES)
def test_conflict_check_reads_names_apart_from_diagnostics(tmp_path, route, files, status, reason):
    git(tmp_path, "init", "-q")
    (tmp_path / "README.md").write_text("A clean example\n")
    git(tmp_path, "add", ".")
    git(tmp_path, "commit", "-qm", "base")
    base = revision(tmp_path)
    for path, data in files.items():
        (tmp_path / path).parent.mkdir(exist_ok=True)
        (tmp_path / path).write_bytes(data)
        git(tmp_path, "add", "-f", "--", path)
    git(tmp_path, "commit", "-qm", "candidate")
    diagnostics = subprocess.run(["git", "diff", "--check", base, "HEAD"], cwd=tmp_path, capture_output=True)
    assert diagnostics.returncode == 2
    script = "tools/validation/validate_conflict_markers.py"
    [conflicts] = [cmd for name, build in repository_checks.steps(tmp_path, route, "pull_request", base)
                   for cmd, _ in build() if not callable(cmd) and cmd[1:2] == [script]]
    result = subprocess.run([conflicts[0], ROOT / conflicts[1], *conflicts[2:]], cwd=tmp_path,
                            capture_output=True, text=True)
    assert result.returncode == status and reason in result.stdout, result.stdout
    assert "docs/" not in result.stdout + result.stderr and "spaced" not in result.stdout + result.stderr


def test_conflict_diagnostics_outside_the_known_forms_fail_closed():
    from tools.validation import validate_conflict_markers as conflicts

    paths = [b"a.md", b"b.md"]
    assert conflicts.readings(b"", paths) == {0}
    assert conflicts.readings(b"a.md:1: trailing whitespace, tab in indent.\n+\t x \nb.md:2: new blank line at EOF.\n"
                              b"b.md:3: leftover conflict marker\n", paths) == {1}
    for stream in (b"c.md:1: leftover conflict marker\n", b"a.md:1: trailing whitespace.\n",
                   b"a.md:1: unexpected.\n+x\n", b"a.md:1: leftover conflict marker", b"a.md:x: tab in indent.\n+y\n",
                   b"b.md:1: leftover conflict marker\na.md:1: leftover conflict marker\n"):
        assert conflicts.readings(stream, paths) == set(), stream


@pytest.mark.parametrize("route,suffix", [("documentation", ".md"), ("product", ".dat")])
def test_sensitive_path_stops_route_and_reports_before_output(tmp_path, route, suffix, monkeypatch):
    import yaml
    from tools.validation import validate_run_record_leaks as blobs

    for script in ("tools/software_workflow/documentation_ci.py", "tools/software_workflow/hosted_ci.py",
                   "tools/ci/repository_checks.py", "tools/validation/validate_run_record_leaks.py",
                   "tools/validation/validate_conflict_markers.py"):
        (tmp_path / script).parent.mkdir(parents=True, exist_ok=True)
        shutil.copyfile(ROOT / script, tmp_path / script)
    git(tmp_path, "init", "-q")
    git(tmp_path, "add", ".")
    git(tmp_path, "commit", "-qm", "base")
    base = revision(tmp_path)
    name = "example" + suffix
    (tmp_path / name).write_text("sample\n")
    git(tmp_path, "add", name)
    git(tmp_path, "commit", "-qm", "clean")
    action = yaml.load((ROOT / ".github/actions/check-safety/action.yml").read_bytes(), Loader=yaml.BaseLoader)
    [preflight] = [step["run"] for step in action["runs"]["steps"] if "--paths-only" in step.get("run", "")]
    plan = "python3 tools/software_workflow/documentation_ci.py plan --event pull_request --base HEAD^ --head HEAD --output plan.json"
    repo = f"python3 tools/ci/repository_checks.py --route {route} --event pull_request --base HEAD^ --head HEAD"
    validate = "python3 tools/validation/validate_run_record_leaks.py --base HEAD^ --head HEAD"
    conflicts = "python3 tools/validation/validate_conflict_markers.py --base HEAD^ --head HEAD"

    def run(command):
        env = dict(os.environ, ROUTE=route, EVENT="pull_request", BASE_SHA=base, HEAD_SHA=revision(tmp_path))
        env.pop("GITHUB_OUTPUT", None)
        env.pop("PYTHONPATH", None)
        return subprocess.run(["bash", "-e", "-c", command], cwd=tmp_path, env=env, text=True, capture_output=True)

    for command in (plan, preflight, validate, conflicts):
        assert run(command).returncode == 0
    output = tmp_path / "plan.json"
    assert json.loads(output.read_text())["mode"] == route
    output.rename(tmp_path / "selected.json")
    verify = "python3 tools/software_workflow/documentation_ci.py verify --plan selected.json"
    documents = "python3 tools/software_workflow/documentation_ci.py documents --base HEAD^"
    if route == "documentation":
        assert run(verify).returncode == 0
    sensitive = "-----BEGIN " + "PRIVATE KEY-----" + suffix
    git(tmp_path, "mv", "--", name, sensitive)
    git(tmp_path, "commit", "-qm", "rename")
    for command in (plan, preflight, validate, repo, verify, documents):
        result = run(command)
        require_block(result, "possible credential in changed path")
        assert "BEGIN" not in result.stdout + result.stderr
    assert not output.exists()
    (tmp_path / sensitive).write_bytes(b"<" * 7 + b" branch\n")
    git(tmp_path, "commit", "-qam", "conflict")
    result = run(conflicts)
    require_block(result, "leftover conflict marker")
    assert "BEGIN" not in result.stdout + result.stderr
    monkeypatch.chdir(tmp_path)
    assert blobs.check_paths("pull_request", base, "HEAD") == 1
    monkeypatch.setattr(blobs, "sensitive_path", lambda path: False)
    assert blobs.check_paths("pull_request", base, "HEAD") == 0


@pytest.mark.parametrize("route", repository_checks.ROUTES)
def test_each_scan_failure_reaches_the_route(tmp_path, route, monkeypatch):
    git(tmp_path, "init", "-q")
    git(tmp_path, "commit", "--allow-empty", "-qm", "base")
    base = revision(tmp_path)
    steps = repository_checks.steps(tmp_path, route, "pull_request", base)
    names = [name for name, _ in steps]
    assert len(names) == (6 if route == "product" else 5)

    def exercise(failure, disabled=None):
        def run(*args):
            return [(name, lambda n=name: [(lambda: int(n == failure), None)])
                    for name in names if name != disabled]
        monkeypatch.setattr(repository_checks, "steps", run)
        return repository_checks.run(tmp_path, route, "pull_request", base)

    assert exercise(None) == 0
    for name in names:
        assert exercise(name) == 1
        assert exercise(name, disabled=name) == 0


@pytest.fixture
def candidate(tmp_path):
    root = tmp_path / "candidate"
    git(ROOT, "clone", "--quiet", "--shared", "--no-checkout", str(ROOT), str(root))
    base = revision(ROOT)
    git(root, "read-tree", base)
    paths = git(root, "ls-files", "-z", "--", "product/checks", "tools/ci", "tools/validation",
                "tools/software_workflow", ".github", structure.RECORD)
    git(root, "checkout-index", "--stdin", "-z", data=paths.encode())
    return root


def commit_candidate(root, files):
    base = revision(root)
    for path, data in files.items():
        oid = git(root, "hash-object", "-w", "--stdin", data=data)
        git(root, "update-index", "--add", "--cacheinfo", "100644", oid, path)
    git(root, "commit", "-qm", "Controlled change")
    return base, revision(root)


def command(root, module, base, head):
    env = os.environ.copy()
    env.pop("PYTHONPATH", None)
    return subprocess.run([sys.executable, "-B", "-m", f"product.checks.{module}",
                           "--event", "pull_request", "--base", base, "--head", head],
                          cwd=root, env=env, text=True, capture_output=True)


def assert_triggers(report, base, head, required):
    assert report["head"] == head and report["base"] == base
    assert report["review_required"] is True
    assert type(report["tracked"]) is int and report["tracked"] > 0
    assert sum(report["owners"].values()) == report["tracked"]
    for number, path, reason in required:
        assert any(type(entry["trigger"]) is int and entry["trigger"] == number and entry["path"] == path
                   and reason in entry["reason"] for entry in report["triggers"]), (number, path, reason)


def test_review_report_on_committed_changes(candidate):
    need = "execution/PKG-01/DEL-01-02/deliverable.yaml"
    original = git(candidate, "show", f"HEAD:{need}")
    updated = original.replace("condition: >-", "condition: >-\n      The supplier is required.", 1)
    assert updated != original
    base, head = commit_candidate(candidate, {need: updated.encode()})
    result = command(candidate, "policy", base, head)
    assert result.returncode == 0, result.stderr
    clean = json.loads(result.stdout)
    assert_triggers(clean, base, head, set())
    assert clean["triggers"] == []
    assert clean["ordinary_candidate"] is None

    scope = "execution/PKG-01/DEL-01-02/ScopeOfWork.md"
    kernel = "product/crates/solver-kernel/src/lib.rs"
    for path, addition, expected in [
        ("product/checks/selection.py", "def extra(): return 1", [(1, "check")]),
        (structure.RECORD, "A clarification.", [(2, "structure"), (5, "governing")]),
        (scope, "Verify all results.", [(3, "scope"), (5, "governing")]),
        (".github/workflows/governance-harness.yml", "", [(1, "check"), (5, "governing")]),
        (kernel, "pub fn value() -> usize { 1 }", [(2, "interface"), (4, "high consequence")]),
        ("AGENTS.md", "Review must be independent.", [(5, "governing")]),
        ("tools/check_fixture.py", "import plugin  # noqa: F401 - Registers the event handlers.",
         [(1, "check"), (1, "suppression")]),
        ("tools/test_fixture.py", "import pytest\n@pytest.mark.skip\ndef test_example(): pass",
         [(1, "check"), (1, "skip")]),
    ]:
        text = git(candidate, "show", f"HEAD:{path}") if git(candidate, "ls-files", "--", path) else ""
        base, head = commit_candidate(candidate, {path: f"{text}\n{addition}\n".encode()})
        result = command(candidate, "policy", base, head)
        assert result.returncode == 0, result.stderr
        report = json.loads(result.stdout)
        required = [(number, path, reason) for number, reason in expected]
        assert_triggers(report, base, head, required)
        assert report["ordinary_candidate"] is None
        for number, reason in expected:
            remaining = [entry for entry in report["triggers"]
                         if not (entry["trigger"] == number and reason in entry["reason"])]
            with pytest.raises(AssertionError):
                assert_triggers({**report, "triggers": remaining}, base, head, required)
        with pytest.raises(AssertionError):
            assert_triggers({**report, "review_required": False}, base, head, required)
        with pytest.raises(AssertionError):
            assert_triggers(clean, base, head, required)

    base, head = commit_candidate(candidate, {"product/unknown/site.rs": b"pub fn value() {}\n"})
    result = command(candidate, "policy", base, head)
    assert result.returncode != 0 and "unclassified path" in json.loads(result.stdout)["error"]


def test_hygiene_findings_on_committed_changes(candidate, monkeypatch):
    from product.checks import changeset, hygiene

    path = "tools/check_fixture.py"
    base, head = commit_candidate(candidate, {path: b"# Why: The protocol requires a final newline.\n"})
    clean = command(candidate, "hygiene", base, head)
    assert clean.returncode == 0, clean.stderr
    report = json.loads(clean.stdout)
    assert report["checked"] == 1 and report["findings"] == [] and report["review"] == []
    cases = {"marker": "# TODO: revisit", "suppression": "# noqa", "dead-code": "# print(1)",
             "graffiti": "# DEL-01-01", "comment": "# increment value"}
    for rule, source in cases.items():
        base, head = commit_candidate(candidate, {path: (source + "\n").encode()})
        result = command(candidate, "hygiene", base, head)
        assert result.returncode == 1, result.stderr
        report = json.loads(result.stdout)

        assert report["head"] == head and report["base"] == base
        assert {"path": path, "line": 1, "rule": rule} in report["findings"]
        changes = changeset.between(candidate, base, head)

        def check():
            assert hygiene.Finding(path, 1, rule) in hygiene.inspect_changes(changes).findings

        check()
        flag = hygiene._File.flag

        def weakened(file, line, kind):
            if kind != rule:
                flag(file, line, kind)

        with monkeypatch.context() as isolated:
            isolated.setattr(hygiene._File, "flag", weakened)
            with pytest.raises(AssertionError):
                check()


@pytest.mark.parametrize("fault,reason", [
    ("missing", "unclassified path 'README.md'"),
    ("duplicate", "ambiguous outside path 'tools/'"),
    ("masked", "ambiguous module location 'product/crates/solver-kernel/'"),
])
def test_invalid_ownership_blocks_even_a_passing_change(candidate, monkeypatch, fault, reason):
    from product.checks import changeset, policy

    base, clean = commit_candidate(candidate, {"README.md": b"A clean example\n"})
    result = command(candidate, "policy", base, clean)
    assert result.returncode == 0, result.stderr
    assert_triggers(json.loads(result.stdout), base, clean, [(5, "README.md", "governing")])
    original = policy.inventory(candidate, clean)
    assert original.owners["product/crates/solver-kernel/src/lib.rs"] == "MOD-03"

    if fault == "masked":
        text = structure.source(candidate, clean)
        marker = "| `product/checks/` |"
        extra = "| `product/crates/solver-kernel/src/` | Outside the product |\n"
        assert text.count(marker) == 1
        edits = {structure.RECORD: text.replace(marker, extra + marker).encode()}
    else:
        groups = json.loads(git(candidate, "show", f"HEAD:{policy.MAP}"))
        if fault == "missing":
            groups["repository"].remove("README.md")
        else:
            groups["second"] = ["tools/"]
        edits = {policy.MAP: json.dumps(groups).encode()}

    before, head = commit_candidate(candidate, edits)
    result = command(candidate, "policy", before, head)
    assert result.returncode != 0 and reason in json.loads(result.stdout)["error"]
    changes = changeset.between(candidate, before, head)

    def evaluate():
        return policy.evaluate(candidate, before, head, changes)

    require_rejection(evaluate, reason)
    inventory = policy.inventory

    def stale(root, revision, **kwargs):
        return original if revision == head else inventory(root, revision, **kwargs)

    monkeypatch.setattr(policy, "inventory", stale)
    with pytest.raises(AssertionError, match="accepted change"):
        require_rejection(evaluate, reason)


def test_full_collection_must_cover_every_trial_selector(monkeypatch):
    from types import SimpleNamespace

    monkeypatch.setattr(gate_trials, "TRIALS", ("checks/a.py", "checks/b.py::test_site"))
    items = [SimpleNamespace(nodeid=n) for n in ("checks/a.py::test_one", "checks/b.py::test_site[value]",
                                                "checks/b.py::test_site_other", "other/a.py::test_one")]
    gate_trials.pytest_collection_finish(SimpleNamespace(items=items))
    for missing in items[:2]:
        with pytest.raises(pytest.UsageError, match="missing gate trials"):
            gate_trials.pytest_collection_finish(SimpleNamespace(items=[i for i in items if i != missing]))


@pytest.mark.parametrize("path, expected", [
    (None, ["regressions", "controls"]),
    ("product/checks/selection.py", ["regressions", "controls"]),
    ("product/reference/unclassified.input", ["regressions", "controls"]),
    ("docs/PRD.md", ["trials", "controls"]),
    ("product/app/package.json", ["trials", "controls", "workspace"]),
    ("product/app/index.ts", ["workspace"]),
    ("docs/note.md", []),
])
def test_external_command_runs_each_required_suite_once(path, expected, monkeypatch):
    from product.checks import change, test_assurance_trials

    calls = []
    paths = {path} if path else None
    command = ["change", "--external"]
    events = (("pull_request", "HEAD^"), ("merge_group", "HEAD^")) if path else (
        ("push", "HEAD^"), ("schedule", ""), ("workflow_dispatch", ""), ("local", ""))
    monkeypatch.setattr(selection, "candidate", lambda *args: ("HEAD^", paths))
    parts, locations = structure.read(ROOT)
    for name in ("MOD-03", "MOD-07"):
        parts[name] = replace(parts[name], planned=True)
    monkeypatch.setattr(change, "layout", lambda root: (parts, locations, {}))
    monkeypatch.setattr(selection, "inventory", lambda *args: ([], paths or set()))
    monkeypatch.setattr(change.workspace, "stage_window", lambda *args: None)
    monkeypatch.setattr(change.workspace, "install_window", lambda *args: None)
    # Why: the real native source check needs the application's declared dependencies.
    native = change.workspace.native_graph(ROOT / "product")
    monkeypatch.setattr(change.workspace, "native_graph", lambda *args: native)
    monkeypatch.setattr(change.workspace, "window_graph", lambda *args: {})

    def observe(argv, root, kind):
        assert kind == "pytest"
        if "--regressions" in argv:
            calls.append("regressions")
        elif set(gate_trials.TRIALS) <= set(argv):
            calls.append("trials")
        else:
            assert argv[-1].startswith("tools/software_workflow/test_crate_check.py")
            calls.append("workspace")

    def control(root):
        calls.append("controls")
        return dict.fromkeys(gate_trials.ASSURANCE, 1)

    monkeypatch.setattr(change.verdict, "run", observe)
    monkeypatch.setattr(test_assurance_trials, "drill", control)
    for event, base in events:
        calls.clear()
        monkeypatch.setattr(sys, "argv", [*command, "--event", event, "--base", base])
        change.main()
        assert calls == expected
    if "controls" in expected:
        monkeypatch.setattr(test_assurance_trials, "drill", lambda root: {})
        with pytest.raises(ValueError, match="missing coverage"):
            change.main()


def test_standalone_drill_refuses_an_empty_control_file(tmp_path, monkeypatch):
    from product.checks import test_assurance_trials

    for target in gate_trials.TRIALS:
        path, _, function = target.partition("::")
        file = tmp_path / path
        file.parent.mkdir(parents=True, exist_ok=True)
        with file.open("a") as output:
            output.write(f"def {function or 'test_present'}(): pass\n")
    monkeypatch.setattr(test_assurance_trials, "drill", lambda root: dict.fromkeys(gate_trials.ASSURANCE, 1))
    gate_trials.drill(tmp_path)
    (tmp_path / "product/checks/test_warrants.py").write_text("")

    def check():
        require_rejection(lambda: gate_trials.drill(tmp_path), "missing gate trials")

    check()
    original = gate_trials.verdict.run

    def without_plugin(command, root, kind):
        index = command.index("product.checks.gate_trials")
        original(command[:index - 1] + command[index + 1:], root, kind)

    monkeypatch.setattr(gate_trials.verdict, "run", without_plugin)
    with pytest.raises(AssertionError, match="accepted change"):
        check()


@pytest.mark.parametrize("event, base", [("", "HEAD^"), ("pull_request", ""), ("merge_group", ""), ("push", "")])
def test_bad_revision_fails_before_install(event, base, monkeypatch):
    from product.checks import change

    monkeypatch.setattr(sys, "argv", ["change", "--external", "--event", event, "--base", base])
    monkeypatch.setattr(change.workspace, "stage_window", lambda *args: pytest.fail("staged before validation"))
    with pytest.raises(ValueError, match="base|unknown event"):
        change.main()
