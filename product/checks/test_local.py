"""Exercise local change selection, isolation, timing and work boundaries."""
import json
import os
from pathlib import Path
import signal
import subprocess
import sys
import time

import pytest

from product.checks import local, local_cost, local_trial, local_work, selection
from product.checks.test_timing import RUN, YES, jobs


def git(root, *cmd):
    return subprocess.check_output(["git", "-c", "user.name=Trial", "-c", "user.email=test@example.invalid",
                                    "-c", "commit.gpgsign=false", *cmd], cwd=root, text=True).strip()


def test_working_preview_includes_every_source_of_change(tmp_path):
    git(tmp_path, "init", "-q")
    for name in ("change", "gone", "rename", ".gitignore"):
        (tmp_path / name).write_text("ignored\n")
    git(tmp_path, "add", ".")
    git(tmp_path, "commit", "-qm", "start")
    base = git(tmp_path, "rev-parse", "HEAD")
    git(tmp_path, "mv", "rename", "new")
    git(tmp_path, "commit", "-qm", "move")
    (tmp_path / "change").write_text("revision")
    (tmp_path / "untracked").write_text("new")
    (tmp_path / "ignored").touch()
    git(tmp_path, "rm", "-q", "gone")
    assert local_work.changed(tmp_path, base, "HEAD") == {"rename", "new"}
    assert local_work.edits(tmp_path) == {"change", "untracked", "gone"}
    with pytest.raises(ValueError, match="clean"):
        local.examine(tmp_path, local.options(["integration", "--base", base]), tmp_path, [])
    with pytest.raises(ValueError, match="Safety needs a clean"):
        local.examine(tmp_path, local.options(["safety", "--base", base]), tmp_path, [])
    (tmp_path / "change").write_text("revision  \n")
    with pytest.raises(ValueError, match=f"git diff --check {base}"):
        local.examine(tmp_path, local.options(["plan", "--base", base]), tmp_path, [])


def test_direct_work_is_distinct_from_affected_consumers(tmp_path):
    graph = {"window/shell": {"app"}, "app": {"crates/model"}, "crates/model": set()}
    paths = {"product/crates/model/src/lib.rs"}
    assert local_work.units(graph, paths) == {"crates/model"}
    affected = selection.select(graph, [], paths, paths, locations=set())
    assert affected.units == set(graph)
    with pytest.raises(ValueError, match="not unknown"):
        local.focus(tmp_path, tmp_path, tmp_path, paths, {}, {}, affected, ["crates/model", "unknown"], "HEAD", set())
    assert local.direct_tests(local.ROOT, {"tools/ci/crate_check.py", "product/checks/timing.py"}) == [
        "product/checks/test_timing.py", "tools/software_workflow/test_crate_check.py"]


def test_overlap_distinguishes_sources_and_transitive_work():
    docs = {"A": {"needs": [], "code_paths": ["product/lib/**"], "source": "a/doc"},
            "B": {"needs": [{"from": "A"}]}, "C": {"needs": [{"from": "B"}]},
            "D": {"needs": [{"from": "A", "gating": False}]}}
    graph = {"lib": set(), "middle": {"lib"}, "app": {"middle"}, "ui": set()}
    here = {"product/lib/a"}
    assert local_work.subjects({"A": docs["A"]}, here) == {"A"}

    def related(path, other):
        return local_work.overlaps(docs, graph, here, {path}, {"A"}, other)

    assert related("product/lib/a", {"D"}) == "shared files"
    assert "shared build" in related("product/lib/b", {"D"})
    assert related("product/app/b", {"D"}) == "build dependency"
    assert related("product/ui/b", {"A"}) == "shared deliverable paths"
    assert related("product/ui/b", {"C"}) == "deliverable prerequisite"
    assert related("product/ui/b", set()) == "unmapped work"
    assert related("product/ui/b", {"D"}) is None


def test_timing_includes_retries_and_keeps_incomplete_attempts_separate(capsys):
    def read(path):
        if path.startswith("workflows/"):
            return {"workflow_runs": [RUN]}
        if path.endswith("/1"):
            return dict(RUN, run_attempt=1, conclusion="failure")
        if path.endswith("per_page=100"):
            current = jobs(4501)
            return {"jobs": current, "total_count": 4}
        assert path == "jobs/20/logs"
        return YES

    rows = local_cost.collect(read)
    assert len(rows) == 2 and "unmeasured" in rows[0] and rows[1]["decision"]
    local_cost.describe(rows, True)
    output = capsys.readouterr().out
    assert "75.0 active" in output and "owner decision" in output and "1 unmeasured" in output
    local_cost.describe(rows, False)
    assert "No measured estimate" in capsys.readouterr().out

    def read_skipped(path):
        if path.startswith("workflows/"):
            return {"workflow_runs": [dict(RUN, run_attempt=1)]}
        if path.endswith("per_page=100"):
            from product.checks import timing
            from product.checks.test_timing import START
            from datetime import timedelta
            base = [dict(j, run_attempt=1) for j in jobs(300) if not j["name"].startswith("Numerical")]
            planner = {
                "run_id": 91, "run_attempt": 1, "id": 15, "head_sha": RUN["head_sha"],
                "name": timing.READER_PLAN, "status": "completed", "conclusion": "success",
                "started_at": (START + timedelta(seconds=15)).isoformat(),
                "completed_at": (START + timedelta(seconds=60)).isoformat(),
                "steps": [{"name": timing.NO_NUMERICAL, "conclusion": "success"}],
            }
            skipped = {
                "run_id": 91, "run_attempt": 1, "id": 17, "head_sha": RUN["head_sha"],
                "name": timing.NUM_SKIPPED, "status": "completed", "conclusion": "skipped",
                "started_at": None, "completed_at": None,
            }
            items = [*base, planner, skipped]
            return {"jobs": items, "total_count": len(items)}
        raise AssertionError(f"unexpected log read {path}")

    skipped_row, = local_cost.collect(read_skipped)
    assert skipped_row["numerical"] is False and skipped_row["active"] == 300


def test_saved_costs_separate_previous_gate(tmp_path):
    import json

    with pytest.raises(ValueError, match="attempt directories"):
        local_cost.saved(tmp_path)
    folder = tmp_path / "attempt"
    folder.mkdir()
    data = jobs(300)
    data.append(dict(data[1], id=1250, name="Changed-code assurance (old)"))
    (folder / "run.json").write_text(json.dumps(RUN))
    (folder / "jobs.json").write_text(json.dumps({"total_count": len(data), "jobs": data}))
    (folder / "20.log").write_text(YES)
    row, = local_cost.saved(tmp_path)
    assert row["older_gate"] and row["numerical"]


def test_timing_refuses_incomplete_pages_and_does_not_forward_authentication():
    def read(path):
        if path.startswith("workflows/"):
            return {"workflow_runs": [dict(RUN, run_attempt=1)]}
        return {"jobs": jobs(300), "total_count": 5}

    row, = local_cost.collect(read)
    assert "unmeasured" in row
    redirect = local_cost.LogRedirect()
    req = local_cost.Request(local_cost.API + "jobs/20/logs", headers={"Authorization": "example"})
    target = "https://logs.blob.core.windows.net/download"
    assert not redirect.redirect_request(req, None, 302, "", {}, target).has_header("Authorization")
    for url in ("https://other.invalid/", "http://logs.blob.core.windows.net/download"):
        with pytest.raises(ValueError):
            redirect.redirect_request(req, None, 302, "", {}, url)


def test_disposable_trial_keeps_external_log_and_other_runs(tmp_path, monkeypatch):
    root = tmp_path / "source"
    root.mkdir()
    cache = tmp_path / "cache"
    prior = cache / "trial-other"
    prior.mkdir(parents=True)
    (prior / "owner").write_text("another invocation")
    log = tmp_path / "result"
    original = local_trial.run

    def exercise(command, root, scratch, output, target):
        assert scratch.parent == cache and scratch != prior
        return original([sys.executable, "-c", (
            "import os,tempfile,pathlib,sys; t=pathlib.Path(tempfile.gettempdir()); "
            "assert t==pathlib.Path(sys.argv[1]); assert 'GH_TOKEN' not in os.environ; "
            "(t/'result').touch(); print('failed case'); sys.exit(7)"), str(scratch)], root, scratch, output, target)

    monkeypatch.setenv("GH_TOKEN", "example")
    monkeypatch.setattr(local_trial, "run", exercise)
    assert local_trial.trial(root, cache, log, [], []) == 7
    assert "failed case" in log.read_text()
    assert list(cache.iterdir()) == [prior]
    with pytest.raises(FileExistsError):
        local_trial.trial(root, cache, log, [], [])
    with pytest.raises(ValueError):
        local_trial.trial(root, cache, root / "bad", [], [])


@pytest.mark.parametrize("stop", [signal.SIGTERM, signal.SIGHUP, signal.SIGQUIT])
def test_interrupted_trial_removes_only_its_private_scratch(tmp_path, stop):
    cache = tmp_path / "cache"
    cache.mkdir()
    code = """
from pathlib import Path
import signal
import sys
from product.checks import local_trial
signal.signal(signal.SIGHUP, signal.SIG_DFL)
cache=Path(sys.argv[1])
original=local_trial.run
def run(command, root, scratch, output, target):
    child='import os,time,pathlib,sys; pathlib.Path(sys.argv[1]).write_text(str(os.getpid())); time.sleep(15)'
    return original([sys.executable, '-c', child, str(cache / 'ready')], root, scratch, output, target)
local_trial.run=run
sys.exit(local_trial.trial(Path.cwd(),cache,None,[],[]))
"""
    child = subprocess.Popen([sys.executable, "-B", "-c", code, str(cache)], cwd=local.ROOT)
    try:
        until = time.monotonic() + 15
        while not (cache / "ready").exists() or not (cache / "ready").read_text():
            assert child.poll() is None and time.monotonic() < until
            time.sleep(0.03)
        worker = int((cache / "ready").read_text())
        marker, = cache.glob("trial-*/owner")
        assert marker.read_text().splitlines() == [str(child.pid), f"worker group {worker}"]
        child.send_signal(stop)
        assert child.wait(timeout=10) == 130
        with pytest.raises(ProcessLookupError):
            os.kill(worker, 0)
        assert not list(cache.glob("trial-*"))
    finally:
        if child.poll() is None:
            child.terminate()
            child.wait(timeout=10)


def test_cost_refresh_is_opt_in_cached_and_never_turns_a_failed_run_into_an_estimate(tmp_path, monkeypatch, capsys):
    calls = []
    rows = [{"run": 1, "attempt": 1, "outcome": "failure", "numerical": True, "older_gate": False,
             "started": "2026-12-20T00:00:00Z",
             "active": 200, "wait": 5, "decision": False}]

    def sample():
        calls.append(1)
        return rows

    monkeypatch.setattr(local_cost, "collect", sample)
    monkeypatch.delenv("SWBPIPE_REFRESH_TIMES", raising=False)
    assert local_cost.history(tmp_path, False) == [] and not calls
    monkeypatch.setenv("SWBPIPE_REFRESH_TIMES", "1")
    assert local_cost.history(tmp_path, False) == rows
    assert local_cost.history(tmp_path, False) == rows and len(calls) == 1
    local_cost.describe(rows + [dict(rows[0], outcome="success", older_gate=True)], True)
    assert "No measured estimate" in capsys.readouterr().out
    monkeypatch.setattr(local_cost, "collect", lambda: [])
    with pytest.raises(ValueError, match="No measurable"):
        local_cost.history(tmp_path, True)
    assert local_cost.history(tmp_path, False) == rows


@pytest.mark.parametrize("broken", ["{", "{}", '[{"run":1,"attempt":1,"numerical":true}]'])
def test_advisory_cache_cannot_block_local_checks(broken, tmp_path, monkeypatch, capsys):
    monkeypatch.delenv("SWBPIPE_REFRESH_TIMES", raising=False)
    (tmp_path / "times.json").write_text(broken)
    assert local_cost.history(tmp_path, False) == []
    assert "unavailable" in capsys.readouterr().out


def test_no_change_is_explicit_and_cannot_satisfy_integration(tmp_path, capsys):
    git(tmp_path, "init", "-q")
    git(tmp_path, "commit", "--allow-empty", "-qm", "base")
    local.examine(tmp_path, local.options(["--base", "HEAD"]), tmp_path, [])
    assert "No tests or overlap checks ran" in capsys.readouterr().out
    for args in (["integration"], ["safety"], ["focus", "--unit", "window/shell"]):
        with pytest.raises(ValueError, match="No changes"):
            local.examine(tmp_path, local.options([*args, "--base", "HEAD"]), tmp_path, [])


def test_registered_security_boundary_and_worktree_advice(tmp_path, capsys):
    root = tmp_path / "root"
    root.mkdir()
    git(root, "init", "-q")
    source = root / "product/example"
    source.mkdir(parents=True)
    (source / "a").touch()
    (root / "deliverable.yaml").write_text("id: DEL-01-01\nneeds: []\ncode_paths: [product/example/**]\n")
    git(root, "add", ".")
    git(root, "commit", "-qm", "base")
    target = git(root, "rev-parse", "HEAD")
    git(root, "branch", "untouched", target)
    other = tmp_path / "other"
    git(root, "worktree", "add", "-qb", "other", str(other))
    (other / "product/example/a").write_text("other")
    local_work.advice(root, {"example": set()}, {"product/example/a", "software-workflow.json"}, target,
                      [], {"product/example/a"}, set(), (), ["untouched"], ["DEL-01-01"], True)
    output = capsys.readouterr().out
    assert "Mixed product" in output and "Against other — shared files" in output
    assert "Consider DEL-01-01 — shared files" in output
    assert "Against untouched — no changes against target" in output


def test_document_integration_verifies_and_scans_the_checked_commit_without_building(tmp_path, monkeypatch, capsys):
    root = tmp_path / "source"
    checks = root / "product/checks"
    checks.mkdir(parents=True)
    git(root, "init", "-q")
    (checks / "outside.json").write_text('{"documents":["NOTICE"]}')
    (checks / "swbpipe-checks.json").write_text(
        '{"checks":[{"id":"other","argv":["check"],"inputs":["elsewhere"]}]}')
    (root / "NOTICE").write_text("before")
    git(root, "add", ".")
    git(root, "commit", "-qm", "base")
    base = git(root, "rev-parse", "HEAD")
    (root / "NOTICE").write_text("after")
    git(root, "commit", "-qam", "head")
    head = git(root, "rev-parse", "HEAD")
    scratch = tmp_path / "private"
    scratch.mkdir()
    real, calls = subprocess.run, []

    def run(command, **options):
        if command[0] == "git":
            return real(command, **options)
        assert command[2] == "tools/software_workflow/documentation_ci.py"
        calls.append((options["cwd"], command[3]))
        if command[3] == "plan":
            local_plan = {"mode": "documentation", "base": base, "head": head, "paths": ["NOTICE"]}
            Path(command[-1]).write_text(json.dumps(local_plan))

    def safety(repo, target, candidate, route):
        assert (target, candidate, route) == (base, head, "documentation")
        assert git(repo, "rev-parse", "HEAD") == head
        calls.append((repo, "safety"))

    monkeypatch.setattr(local.subprocess, "run", run)
    monkeypatch.setattr(local, "safety", safety)
    monkeypatch.setattr(local.workspace, "stage_window", lambda *_: pytest.fail("unexpected build"))
    local.examine(root, local.options(["integration", "--base", base]), scratch, [])
    checkout = scratch / "checkout"
    assert calls == [(root, "plan"), (checkout, "plan"), (checkout, "verify"), (checkout, "safety")]
    assert f"Local integration completed at {head}. Hosted harness and review remain required." in capsys.readouterr().out


def test_integration_binds_the_comparison_and_rejects_a_moving_source(tmp_path, monkeypatch):
    root = tmp_path / "source"
    root.mkdir()
    git(root, "init", "-q")
    (root / "a").touch()
    git(root, "add", ".")
    git(root, "commit", "-qm", "base")
    base = git(root, "rev-parse", "HEAD")
    (root / "a").write_text("new")
    git(root, "commit", "-qam", "head")
    head = git(root, "rev-parse", "HEAD")
    scratch = tmp_path / "private"
    scratch.mkdir()
    calls = []
    real = subprocess.run

    def run(cmd, **options):
        if cmd[0] == "git":
            return real(cmd, **options)
        assert options["cwd"] == scratch / "checkout"
        calls.append(cmd)
        if "plan" in cmd:
            Path(cmd[-1]).write_text('{"mode":"product"}')
        if "product.checks.change" in cmd:
            (root / "late").touch()

    monkeypatch.setattr(local.subprocess, "run", run)
    checked = []
    monkeypatch.setattr(local, "safety", lambda *args: checked.append(args))
    with pytest.raises(ValueError, match="source changed"):
        local.integration(root, scratch, base, head)
    assert checked == [(scratch / "checkout", base, head, "product")]
    for module in ("tools/ci/crate_check.py", "product.checks.change"):
        call, = [c for c in calls if module in c]
        assert call[-6:] == ("--event", "pull_request", "--base", base, "--head", head)
    assert any("product.checks.native_build" in c for c in calls)


def test_the_safety_run_follows_the_hosted_definition(tmp_path, capfd, monkeypatch):
    names = [name for name, _ in local.safety_steps(local.ROOT)]
    text = (local.ROOT / local.SAFETY).read_text()
    assert len(names) == text.count("- name: ") - text.count("- name: Install ") and "Safety scans" in names
    file = tmp_path / local.SAFETY
    file.parent.mkdir(parents=True)
    setup = "runs:\n  steps:\n    - uses: actions/setup-python@v6\n      with: {python-version: '3.13'}\n"

    def step(name, command, extra=""):
        return f"    - name: {name}\n      shell: bash\n{extra}      run: {command}\n"

    file.write_text(setup + step("Install", "python3 -m pip install example") + step("First", 'false | true')
                    + step("Second", 'echo "$EVENT $BASE_SHA $HEAD_SHA $ROUTE"') + step("Third", "exit 3"))
    assert [name for name, _ in local.safety_steps(tmp_path)] == ["First", "Second", "Third"]
    with pytest.raises(ValueError, match="Failed safety steps: First, Third"):
        local.safety(tmp_path, "b" * 40, "c" * 40, "product")
    assert f"pull_request {'b' * 40} {'c' * 40} product" in capfd.readouterr().out
    for unknown in (step("Quiet", "echo ok", "      continue-on-error: true\n"), step("When", "echo ok", "      if: false\n"),
                    "    - uses: other/action@v1\n"):
        file.write_text(setup + step("First", "echo ok") + unknown)
        with pytest.raises(ValueError, match="cannot follow"):
            local.safety(tmp_path, "b" * 40, "c" * 40, "product")
    file.write_text(setup + step("Install", "python3 -m pip install example && exit 5"))
    with pytest.raises(ValueError, match="Failed safety steps: Install"):
        monkeypatch.setattr(local.subprocess, "run", lambda *args, **options: subprocess.CompletedProcess(args, 5))
        local.safety(tmp_path, "b" * 40, "c" * 40, "product")
    for option in (["--against", "other"], ["--consider", "DEL-01-01"], ["--worktrees"]):
        with pytest.raises(SystemExit):
            local.options(["safety", *option])
    file.write_text(setup)
    with pytest.raises(ValueError, match="No checks"):
        local.safety(tmp_path, "b" * 40, "c" * 40, "product")


def test_focus_allows_zero_tests_only_in_planned_units(tmp_path, monkeypatch, capsys):
    window = {"window/drawing": set(), "window/shell": set()}
    plan = selection.Plan(set(window), (), True, ("product/tsconfig.json",))
    monkeypatch.setattr(local.workspace, "build_step", lambda *a: None)
    monkeypatch.setattr(local.hash_corpus, "prepare", lambda *a: None)
    monkeypatch.setattr(local.crate_check, "tests",
                        lambda product, native, window, units, once: [(p, "node", [p]) for p in sorted(units)])

    def empty(command, cwd, kind, *, empty_ok=False, corpus=None):
        if not empty_ok:
            raise ValueError("no tests passed")

    monkeypatch.setattr(local.verdict, "run", empty)
    args = (tmp_path, tmp_path, tmp_path, {"product/tsconfig.json"}, {}, window, plan)
    local.focus(*args, ["window/drawing"], "HEAD", {"window/drawing"})
    assert "zero count" in capsys.readouterr().out
    with pytest.raises(ValueError, match="no tests passed"):
        local.focus(*args, ["window/shell"], "HEAD", {"window/drawing"})
    selection.report(plan, [])
    local.focus(*args, [], "HEAD", {"window/drawing"})
    report = capsys.readouterr().out
    assert "all tests selected" in report and "No tests ran" in report and "focus --unit" in report


def test_focus_runs_the_features_pass_and_reports_every_failure(tmp_path, monkeypatch, capsys):
    """A test file behind a feature is silent in the plain pass, as the rack tests are."""
    product = tmp_path / "product"
    for name in ("one", "two"):
        unit = product / name
        (unit / "tests").mkdir(parents=True)
        (unit / "src").mkdir()
        (unit / "src/lib.rs").write_text("#[test]\nfn plain() {}\n")
        (unit / "Cargo.toml").write_text(f'[package]\nname = "{name}"\nversion = "0.0.0"\nedition = "2024"\n'
                                         '[package.metadata.swbpipe]\ntest-optimised = false\n[features]\nextra = []\n')
        for part in ("first", "second"):
            (unit / f"tests/{part}.rs").write_text(f'#![cfg(feature = "extra")]\n#[test]\nfn {name}_{part}() {{ panic!() }}\n')
    (product / "Cargo.toml").write_text('[workspace]\nmembers = ["one", "two"]\nresolver = "3"\n')
    subprocess.run(["cargo", "generate-lockfile", "--offline"], cwd=product, check=True, capture_output=True)
    monkeypatch.setenv("CARGO_TARGET_DIR", str(tmp_path / "target"))
    monkeypatch.setattr(local.hash_corpus, "prepare", lambda *args: None)
    monkeypatch.setattr(local.order, "detached", lambda root: frozenset())
    native = {"one": set(), "two": set()}
    plan = selection.Plan(set(native), (), False, ())
    with pytest.raises(ValueError, match="2 failed") as stopped:
        local.focus(tmp_path, tmp_path, tmp_path, {"product/one/src/lib.rs"}, native, {}, plan, ["one", "two"], "HEAD", set())
    assert str(stopped.value).count("--all-features") == 2
    report = capsys.readouterr().out
    for name in native:
        # Why: The historical hash inputs are bound to a command by these first words.
        assert f"cargo test --locked -p {name}" in report
        for part in ("first", "second"):
            assert f"test {name}_{part} ... FAILED" in report


    def refuse(product, target, command, detached):
        if "--all-features" in command:
            raise ValueError("detached test reached the compiler")

    monkeypatch.setattr(local.crate_check, "check_features", refuse)
    with pytest.raises(ValueError, match="2 failed:\ndetached test reached the compiler"):
        local.focus(tmp_path, tmp_path, tmp_path, {"product/one/src/lib.rs"}, native, {}, plan, ["one", "two"], "HEAD", set())


def test_a_kept_build_folder_belongs_to_one_checkout_and_nothing_else_is_touched(tmp_path, monkeypatch):
    cleaned = []
    monkeypatch.setattr(local.verdict, "forget_product", lambda product, target: cleaned.append((product, target)))
    root, other, folder = (tmp_path / name for name in ("root", "other", "target"))
    beside = tmp_path / "target.checkout"
    beside.write_text("unrelated")
    assert local.own_target(root, None) is None
    build = local.own_target(root, folder)
    assert build.parent == folder and not cleaned
    build.mkdir()
    assert local.own_target(root, folder) == build and cleaned == [(root / "product", build)]
    with pytest.raises(ValueError, match="not made for this checkout"):
        local.own_target(other, folder)
    folder.rename(tmp_path / "moved")
    (folder / "build").mkdir(parents=True)
    (folder / "build/unrelated.txt").write_text("keep")
    for wrong in (folder, root / "target"):
        with pytest.raises(ValueError):
            local.own_target(root, wrong)
    assert beside.read_text() == "unrelated" and (folder / "build/unrelated.txt").read_text() == "keep" and len(cleaned) == 1
    with pytest.raises(SystemExit):
        local.options(["plan", "--target", str(folder)])


def test_late_group_signal_must_confirm_disappearance(monkeypatch):
    from tools.software_workflow import software_workflow_common as common

    class Exited:
        pid = 987654
        returncode = -signal.SIGTERM

        def wait(self, timeout):
            return self.returncode

    def send(group, sig):
        assert group == Exited.pid
        if sig == signal.SIGKILL:
            raise PermissionError("group exiting")
        if not sig and gone:
            raise ProcessLookupError

    monkeypatch.setattr(common.os, "killpg", send)
    monkeypatch.setattr(common.time, "sleep", lambda *_: None)
    gone = True
    assert common.stop_group(Exited(), 1) == (True, -signal.SIGTERM)
    gone = False
    with pytest.raises(PermissionError, match="group exiting"):
        common.stop_group(Exited(), 1)


def test_mixed_and_broad_changes_keep_focused_register_checks(tmp_path, monkeypatch):
    calls = []
    monkeypatch.setattr(local.verdict, "run", lambda argv, cwd, kind: calls.append(argv))
    monkeypatch.setattr(local.hash_corpus, "prepare", lambda *args: None)
    register = "tools/deliverables/test_cli.py::test_solver_kernel_order_in_scopes_and_needs_matches_structure"
    original = selection.register_tests

    def registered(paths, readers=()):
        return (register, *original(paths, readers))

    monkeypatch.setattr(selection, "register_tests", registered)
    reader = selection.Check("model-types", "source", (), ("product/app/**",))
    for paths in ({"docs/scope.md"}, {"docs/scope.md", "software-workflow.json"}, {"product/tsconfig.json"}):
        plan = selection.select({}, [reader], set(), paths, locations=set())
        assert bool(plan.register_targets) == (not plan.regressions)
        local.focus(tmp_path, tmp_path, tmp_path, paths, {}, {}, plan, [], "HEAD", set())
        argv, = calls
        assert argv.count(register) == 1
        assert ("product/checks/test_model_projections.py" in argv) == bool(plan.fallback)
        calls.clear()


def test_working_declaration_move_or_deletion_preserves_strict_committed_inventory(tmp_path):
    git(tmp_path, "init", "-q")
    source = tmp_path / "product/shell"
    (source / "generated").mkdir(parents=True)
    declaration = source / selection.DECLARATION
    declaration.write_text('{"checks":[{"id":"tokens","argv":["node","{output}"],'
                           '"inputs":["product/shell/**"],"output":"product/shell/generated"}]}')
    (source / "generated/tokens.css").touch()
    git(tmp_path, "add", ".")
    git(tmp_path, "commit", "-qm", "base")
    moved = source / "tools" / selection.DECLARATION
    moved.parent.mkdir()
    declaration.rename(moved)
    paths = local_work.edits(tmp_path)
    with pytest.raises(FileNotFoundError):
        selection.inventory(tmp_path, "HEAD", paths)
    issues = []
    checks, tracked = selection.inventory(tmp_path, "HEAD", paths, preview_issues=issues)
    assert not issues and checks[0].declaration == moved.relative_to(tmp_path).as_posix()
    assert selection.select({}, checks, tracked, paths, locations=set()).fallback
    moved.unlink()
    paths = local_work.edits(tmp_path)
    checks, tracked = selection.inventory(tmp_path, "HEAD", paths, preview_issues=issues)
    assert not checks and issues == ["No generator for product/shell/generated/tokens.css"]
    assert selection.select({}, checks, tracked, paths, locations=set()).fallback
    git(tmp_path, "add", "-u")
    with pytest.raises(ValueError, match="No generator"):
        selection.inventory(tmp_path, "HEAD", paths)


def test_nohup_preserves_the_callers_choice_to_survive_terminal_closure():
    code = """
import signal
from tools.software_workflow.software_workflow_common import handle_stops

assert signal.getsignal(signal.SIGHUP) == signal.SIG_IGN
with handle_stops():
    signal.raise_signal(signal.SIGHUP)
assert signal.getsignal(signal.SIGHUP) == signal.SIG_IGN
"""
    subprocess.run(["nohup", sys.executable, "-B", "-c", code], cwd=local.ROOT, stdin=subprocess.DEVNULL,
                   capture_output=True, check=True, timeout=10)
