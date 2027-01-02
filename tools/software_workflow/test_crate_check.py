"""Exercise the workspace check with the real build tools in disposable copies."""
import os
from pathlib import Path
import json
import shutil
import subprocess
import sys
from types import SimpleNamespace

import pytest

from product.checks import selection, structure, workspace
from tools.ci import crate_check

ROOT = Path(__file__).resolve().parents[2]


@pytest.fixture()
def product(tmp_path):
    target = tmp_path / "product"
    shutil.copytree(ROOT / "product", target,
                    ignore=shutil.ignore_patterns("node_modules", "dist", "target", "__pycache__", "reference"))
    return target


def run(product, *args, fails=False):
    result = subprocess.run(args, cwd=product, text=True, stdout=subprocess.PIPE, stderr=subprocess.STDOUT)
    assert (result.returncode != 0) == fails, result.stdout
    return result.stdout


def native_unit(path):
    (path / "src").mkdir(parents=True)
    (path / "src/lib.rs").write_text("#[test] fn native_probe() {}\n")
    (path / "Cargo.toml").write_text(f'[package]\nname = "{path.name}"\nversion = "0.1.0"\nedition = "2024"\n')


def test_runner_support_is_tested_outside_workspace_membership(tmp_path, monkeypatch):
    root = tmp_path / "product"
    binding = "runner/bindings/user_loads"
    for unit in ("crates/loads", "runner", "runner/bindings/mechanics", binding):
        native_unit(root / unit)
    shutil.copyfile(ROOT / "product/Cargo.toml", root / "Cargo.toml")
    for unit, name, path in (("runner", "mechanics", "bindings/mechanics"),
                             ("runner/bindings/mechanics", "user_loads", "../user_loads"),
                             (binding, "loads", "../../../crates/loads")):
        with (root / unit / "Cargo.toml").open("a") as stream:
            stream.write(f'[dependencies]\n{name} = {{ path = "{path}" }}\n')
    run(root, "cargo", "generate-lockfile", "--offline")
    # Why: Cargo can write cache-lock notices to stderr while emitting valid metadata on stdout.
    with monkeypatch.context() as cargo:
        cargo.setenv("CARGO_LOG", "cargo::core::workspace=trace")
        data = workspace.query(root, "cargo", "metadata", "--locked", "--format-version=1")
    support, = (p for p in data["packages"] if p["name"] == "user_loads")
    assert support["id"] not in data["workspace_members"]
    graph = dict(sorted(workspace.native_graph(root).items()))
    assert graph[binding] == {"crates/loads"}
    assert selection.dependents(graph, {"crates/loads"}) == set(graph)
    source = f"product/{binding}/src/lib.rs"
    plan = selection.select(graph, [], {source}, {source}, locations=set())
    assert plan.units == {binding, "runner/bindings/mechanics", "runner"}
    commands = {unit: cmd for unit, kind, cmd in crate_check.tests(root, graph, {}, plan.units)}
    assert "native_probe ... ok" in run(root, *commands[binding])
    (tmp_path / source).write_text("#[test] fn native_probe() { panic!() }")
    assert "native_probe ... FAILED" in run(root, *commands[binding], fails=True)


def test_members_and_locked_build(product):
    before = workspace.native_graph(product)
    assert "app" in before and "crates/units" in before
    # An absent dependency would stop metadata if a detached crate were selected.
    (product / "reference/translator").mkdir(parents=True)
    detached = product / "reference/benchmark"
    native_unit(detached)
    with (detached / "Cargo.toml").open("a") as stream:
        stream.write('[dependencies]\nmissing = { path = "../missing" }\n')
    assert workspace.native_graph(product) == before
    assert ("runner" in before) == (product / "runner/Cargo.toml").is_file()
    extra = "runner-probe" if "runner" in before else "runner"
    native_unit(product / extra)
    probe = product / "crates/native-probe"
    native_unit(probe)
    original = (product / "Cargo.lock").read_bytes()
    run(product, "cargo", "build", "--locked", "--workspace", fails=True)
    assert (product / "Cargo.lock").read_bytes() == original
    # Why: The first locked graph fetched the dependencies. Only local members and edges change here.
    refresh = ("cargo", "metadata", "--offline", "--all-features", "--format-version=1")
    workspace.query(product, *refresh)
    assert workspace.native_graph(product).keys() == before.keys() | {extra, "crates/native-probe"}
    lock = product / "Cargo.lock"
    original = lock.read_bytes()
    with (probe / "Cargo.toml").open("a") as stream:
        stream.write(f'[dependencies]\n{extra} = {{ path = "../../{extra}" }}\n')
    with pytest.raises(subprocess.CalledProcessError):
        workspace.native_graph(product)
    assert lock.read_bytes() == original
    workspace.query(product, *refresh)
    assert workspace.native_graph(product)["crates/native-probe"] == {extra}
    cargo = ["cargo", "test", "--locked", "-p", "native-probe"]
    assert "native_probe ... ok" in run(product, *cargo)
    (probe / "src/lib.rs").write_text("#[test] fn native_probe() { panic!() }")
    assert "native_probe ... FAILED" in run(product, *cargo, fails=True)
    (probe / "src/lib.rs").write_text('compile_error!("native compile probe");')
    assert "native compile probe" in run(product, *cargo, fails=True)


def test_window_discovery_type_check_tests_and_lock(product):
    path = product / "window/probe"
    path.mkdir()
    package = {"name": "@swbpipe/probe", "version": "0.0.0", "type": "module",
               "scripts": {"test": "node --test"}}
    manifest = path / "package.json"
    manifest.write_text(json.dumps(package))
    (path / "tsconfig.json").write_text('{"extends":"../../tsconfig.json","include":["index.ts"]}')
    (path / "index.ts").write_text("export {};")
    test = path / "probe.test.js"
    test.write_text('import test from "node:test"; test("window_probe", () => {});')
    npm = workspace.npm()
    original = (product / "package-lock.json").read_bytes()
    run(product, npm, "ci", "--ignore-scripts", "--no-fund", "--no-audit", fails=True)
    assert (product / "package-lock.json").read_bytes() == original
    run(product, npm, "install", "--package-lock-only", "--ignore-scripts", "--no-fund", "--no-audit")
    stale = product / "window/tables/dist/old.test.js"
    stale.parent.mkdir()
    stale.write_text('throw Error("orphaned test");')
    stage = product.parent / "stage"
    workspace.stage_window(product, stage)
    workspace.install_window(stage)
    assert not (stage / stale.relative_to(product)).exists()
    assert stale.is_file()
    window = workspace.window_graph(stage)
    assert "window/probe" in window
    build = crate_check.builds(sorted(window))[-1]
    [(_, _, tests)] = crate_check.tests(product, {}, window, {"window/probe"})
    assert "window/probe" in run(stage, *build).replace("\\", "/")
    assert "window_probe" in run(stage, *tests)
    (stage / "window/probe/probe.test.js").write_text(
        'import test from "node:test"; test("window_probe", () => { throw Error("broken"); });')
    assert "window_probe" in run(stage, *tests, fails=True)
    (stage / "window/probe/index.ts").write_text("const invalid: number = 'bad';")
    assert "TS2322" in run(stage, *build, fails=True)
    # Remove a unit after locking it. npm ci alone can leave the old
    # workspace and its node_modules link in the lock.
    shutil.rmtree(path)
    check_stale_lock(product)


def test_compiled_client_and_nodenext_tests_after_source_removal(product):
    # A valid live consumer must not compile against the synthetic API.
    (product / "app/index.ts").write_text("export const liveClient = 1;")
    (product / "window/view3d/index.ts").write_text(
        'import { liveClient } from "@swbpipe/app"; export const y = liveClient;')
    (product / "window/tables/current.ts").write_text('export { liveClient } from "@swbpipe/app";')
    (product / "window/tables/unrelated.test.js").write_text('throw Error("ran a live test");')

    # Exercise the real manifests, compiler options and package scripts in
    # a workspace that contains only the sources authored for this trial.
    sample = product.parent / "synthetic"
    for name in ("package.json", "package-lock.json", "tsconfig.json", "checks/window.mjs",
                 "app/package.json", "app/tsconfig.json", "window/tables/package.json", "window/tables/tsconfig.json"):
        (sample / name).parent.mkdir(parents=True, exist_ok=True)
        shutil.copyfile(product / name, sample / name)
    product = sample
    app = product / "app"
    tables = product / "window/tables"
    (app / "helper.ts").write_text("export const value = 42;")
    (app / "index.ts").write_text('export { value } from "./helper.js"; export const client = import.meta.url;')
    (tables / "index.ts").write_text('export { value, client } from "@swbpipe/app";')
    (tables / "cross.test.js").write_text(
        'import { value } from "./dist/index.js"; import test from "node:test";'
        'test("client_import", () => { if (value !== 42) throw Error(); });')
    (tables / "unit.test.ts").write_text(
        'import { value, client } from "./index.js"; import test from "node:test";'
        'import { appendFileSync } from "node:fs";'
        'test("compiled_once", () => {'
        '  if (value !== 42 || !client.endsWith("/app/dist/index.js")) throw Error(client);'
        '  appendFileSync("runs.txt", import.meta.url);'
        '});')
    # Add another consumer under the window pattern with the same build convention.
    probe = product / "window/added"
    shutil.copytree(tables, probe)
    manifest = probe / "package.json"
    package = json.loads(manifest.read_text())
    package["name"] = "@swbpipe/added"
    manifest.write_text(json.dumps(package))
    run(product, workspace.npm(), "install", "--package-lock-only", "--ignore-scripts", "--no-audit", "--no-fund")

    # Emit a failing test, remove its source and build again as the job does.
    removed = tables / "removed.test.ts"
    removed.write_text('throw Error("deleted test still ran");')
    run(product, workspace.npm(), "ci", "--ignore-scripts", "--no-fund", "--no-audit")
    window = workspace.window_graph(product)
    build = crate_check.builds(sorted(window))[-1]
    tests = [workspace.npm(), "test", "--workspace", "window/added", "--workspace", "window/tables"]
    run(product, *build)
    removed.unlink()
    assert (tables / "dist/removed.test.js").is_file()
    assert list(tables.rglob("*.tsbuildinfo"))
    stage = product.parent / "clean"
    workspace.stage_window(product, stage)
    assert not list(stage.rglob("*.tsbuildinfo"))
    workspace.install_window(stage)
    run(stage, *build)
    assert not list((stage / "window/tables/dist").glob("removed.*"))
    output = run(stage, *tests)
    assert "client_import" in output
    for name in ("tables", "added"):
        member = stage / "window" / name
        assert (member / "runs.txt").read_text() == (member / "dist/unit.test.js").resolve().as_uri()
    (stage / "window/tables/unit.test.ts").write_text('throw Error("live test failed");')
    run(stage, *build)
    assert "live test failed" in run(stage, *tests, fails=True)


def test_pr_defers_only_indirect_suites_and_keeps_native_readers(tmp_path, monkeypatch, capsys):
    monkeypatch.setattr(crate_check, "DIRECT_PULL_REQUEST_SUITES", True)
    product = tmp_path / "product"
    product.mkdir()
    (product / "Cargo.toml").write_text('[workspace]\nmembers=["crates/*"]\nresolver="3"\n')
    for name, supplier in (("part", None), ("direct", "part"), ("indirect", "direct"),
                           ("data", "direct"), ("results", "direct")):
        path = product / "crates" / name
        native_unit(path)
        if supplier:
            with (path / "Cargo.toml").open("a") as manifest:
                manifest.write(f'[dependencies]\n{supplier} = {{path = "../{supplier}"}}\n')
    source = "product/crates/part/src/lib.rs"
    data = product / "crates/data/src/lib.rs"
    data.write_text('#[test] fn read() { assert!(!include_str!("../../part/src/lib.rs").is_empty()); }\n')
    runtime = product / "crates/results/tests/retained_precision_carriers.rs"
    runtime.parent.mkdir()
    runtime.write_text("#[test] fn runtime_read() {}\n")
    run(tmp_path, "git", "init", "-q")
    run(tmp_path, "git", "add", "product")
    run(product, "cargo", "generate-lockfile", "--offline")
    native = workspace.native_graph(product)
    window = {"window/consumer": {"crates/direct"}}
    graph = workspace.combined(native, window)
    parts = {"MOD-04": SimpleNamespace(path="crates/results")}
    monkeypatch.setattr(crate_check.change, "layout", lambda root: (parts, set(), {}))
    reader = selection.Check("example", "product/swbpipe-checks.json", ("check",), ("product/crates/indirect/**",))
    tracked = {source, "product/crates/indirect/src/lib.rs"}
    plan = selection.select(graph, [reader], tracked, {source}, locations=set())

    def suites(event="pull_request", *, paths=None, chosen=plan, once=True):
        return crate_check.suite_units(tmp_path, event, {source} if paths is None else paths,
                                       native, window, chosen, once=once)

    kept = {"crates/part", "crates/direct", "crates/data", "crates/results"}
    assert suites() == kept and plan.units == set(graph) and plan.checks == (reader,)
    assert "crates/indirect window/consumer" in capsys.readouterr().out
    assert suites(paths={source, "product/crates/direct/src/lib.rs"}) == set(graph)
    for event in ("push", "merge_group", "schedule", "workflow_dispatch", "local"):
        assert suites(event) == set(graph)
    for extra in ("product/crates/part/Cargo.toml", "product/crates/part/build.rs", "product/Cargo.lock",
                  "product/crates/part/src/generated/view.ts", "product/checks/change.py", "docs/PRD.md"):
        assert suites(paths={source, extra}) == set(graph)
    assert suites(once=False) == set(graph)
    assert suites(chosen=selection.Plan(set(graph), (), True, ("unknown",))) == set(graph)
    with monkeypatch.context() as rollback:
        rollback.setattr(crate_check, "DIRECT_PULL_REQUEST_SUITES", False)
        assert suites() == set(graph)
    (product / "crates/indirect/src/lib.rs").write_text('#[test] fn downstream() { panic!("indirect fault"); }')
    commands = [crate_check.Command(unit, kind, tuple(argv), False) for unit, kind, argv in
                crate_check.tests(product, native, window, suites(), once=True)]
    groups = crate_check.assignments(commands, kept)
    assert {cmd.path for cmd in groups["primary"]} == kept and not groups["cases"]
    completed = crate_check.execute(groups["primary"], product, tmp_path, product / "target", set(), None)
    assert completed == [c.identity() for c in commands]
    full = {unit: argv for unit, _, argv in crate_check.tests(product, native, window, suites("schedule"))}
    assert "indirect fault" in run(product, *full["crates/indirect"], fails=True)
    data.write_text('const BODY: &str = include_str!(env!("DYNAMIC_INPUT"));\n')
    assert suites() == set(graph)


def check_stale_lock(product):
    lock = product / "package-lock.json"
    original = lock.read_bytes()
    stage = product.parent / "stale"
    workspace.stage_window(product, stage)
    with pytest.raises((ValueError, subprocess.CalledProcessError)):
        workspace.install_window(stage)
    assert lock.read_bytes() == original
    run(product, workspace.npm(), "install", "--package-lock-only", "--ignore-scripts", "--no-audit", "--no-fund")
    assert lock.read_bytes() != original
    repaired = product.parent / "repaired"
    workspace.stage_window(product, repaired)
    workspace.install_window(repaired)
    assert (repaired / "package-lock.json").read_bytes() == lock.read_bytes()


@pytest.mark.parametrize("path", ["package.json", "window/view3d/package.json"])
def test_stale_root_metadata_and_existing_dependency(product, path):
    manifest = product / path
    package = json.loads(manifest.read_text())
    if path == "package.json":
        package["name"] += "-next"
    else:
        package["dependencies"]["@swbpipe/tables"] = "0.0.0"
    manifest.write_text(json.dumps(package))
    check_stale_lock(product)


def test_audit_uses_the_record_and_resolved_graphs(product, monkeypatch):
    parts, outside = structure.read(ROOT)
    record = structure.source(ROOT)
    monkeypatch.setattr(structure, "source", lambda root, revision=None: record)
    run(product, workspace.npm(), "ci", "--ignore-scripts", "--no-audit", "--no-fund")
    native = workspace.native_graph(product)
    window = workspace.window_graph(product)

    def audit():
        workspace.check(product.parent, native, window, audit=True)

    audit()
    for graph in (native, window):
        for path in list(graph):
            name = next((name for name, part in parts.items() if part.path == path), None)
            if name is None:
                continue  # Non-part roots and the temporary separate plan have their own coverage.
            edges = graph.pop(path)
            with pytest.raises(ValueError, match=name):
                audit()
            graph[path] = edges
    native["crates/extra"] = set()
    with pytest.raises(ValueError, match="crates/extra"):
        audit()
    del native["crates/extra"]
    hidden = product / "other"
    native_unit(hidden)
    with pytest.raises(ValueError, match="Unregistered build unit"):
        audit()
    shutil.rmtree(hidden)
    if parts["MOD-01"].planned:
        source = product / "crates/units/src/lib.rs"
        source.write_text("// first change to a planned unit")
        with pytest.raises(ValueError, match="MOD-01: planned unit contains code"):
            audit()
        source.write_bytes(b"")
    if parts["MOD-03"].planned:
        native["crates/solver-kernel"].add("crates/model-records")
        with pytest.raises(ValueError, match="MOD-03"):
            audit()
        native["crates/solver-kernel"].remove("crates/model-records")
        (product / "crates/solver-kernel/src/lib.rs").write_text("fn code() {}")
        with pytest.raises(ValueError, match="MOD-03"):
            audit()


def test_every_target_and_required_feature_sets(product):
    native_unit(product / "crates/probe")
    with (product / "crates/probe/Cargo.toml").open("a") as stream:
        stream.write('[[bin]]\nname="probe"\nrequired-features=["cli"]\n')
    commands = crate_check.builds(["app"])
    commands.extend(cmd for _, _, cmd in crate_check.tests(product, {"crates/probe"}, {"app"}, {"crates/probe"}))
    assert ["cargo", "build", "--locked", "--workspace", "--all-targets", "--config", "profile.dev.debug=false",
            *workspace.CHECKED, *workspace.ORDINARY] in commands
    test = ["cargo", "test", "--locked", "-p", "probe", *workspace.CHECKED, *workspace.OPTIMISED]
    assert test in commands
    assert [*test, "--all-targets", "--features", "cli"] in commands
    assert not any("--all-features" in command for command in commands)

    with (product / "crates/probe/Cargo.toml").open("a") as stream:
        stream.write('[features]\ncli=[]\nother=[]\n')
    commands = [cmd for _, _, cmd in crate_check.tests(product, {"crates/probe"}, {}, {"crates/probe"})]
    assert commands == [test, [*test, "--all-targets", "--features", "cli"],
                        [*test, "--all-features", "--all-targets"]]


@pytest.fixture
def hosted(monkeypatch, tmp_path):
    """The workspace command up to its first build, with what it chose to run."""
    chosen, unit = {}, "crates/case-solving"
    head, base = subprocess.check_output(["git", "rev-parse", "HEAD", "HEAD^1"], cwd=ROOT, text=True).split()
    monkeypatch.setattr(crate_check.order, "detached", lambda root: frozenset())
    monkeypatch.setattr(crate_check.order, "check", lambda *args: None)
    monkeypatch.setattr(crate_check.rust_inputs, "sources", lambda *args, **options: None)
    monkeypatch.setattr(workspace, "native_graph", lambda *args, **options: {unit: set()})
    monkeypatch.setattr(workspace, "stage_window", lambda *args: None)
    monkeypatch.setattr(workspace, "install_window", lambda *args: None)
    monkeypatch.setattr(workspace, "window_graph", lambda stage: {})
    monkeypatch.setattr(workspace, "check", lambda *args, **options: None)
    monkeypatch.setattr(crate_check.change, "plan", lambda *args: selection.Plan({unit}, (), False, ()))
    monkeypatch.setattr(crate_check, "tests", lambda *args, **options: chosen.update(options=options) or [])
    monkeypatch.setattr(crate_check, "assignments", lambda *args: {
        "primary": [], "cases": [crate_check.Command("a", "cargo", (), True)]})
    monkeypatch.setattr(crate_check.Command, "identity", lambda self: ())
    monkeypatch.setattr(crate_check.workspace_outputs, "expected", lambda *args: {"primary": "p", "cases": "c"})

    class Built(Exception):
        pass

    def build(*args, second=False):
        chosen["second"] = second
        raise Built

    monkeypatch.setattr(crate_check, "build_workspace", build)

    def invoke(event, role):
        chosen.clear()
        supplied = "" if event in ("schedule", "workflow_dispatch") else base
        for key, value in {"GITHUB_EVENT_NAME": event, "BASE_SHA": supplied, "GITHUB_OUTPUT": str(tmp_path / "out")}.items():
            monkeypatch.setenv(key, value)
        mode = ["--hosted", role] if role else ["--run"]
        monkeypatch.setattr(sys, "argv", ["crate_check.py", *mode, "--event", event, "--base", supplied, "--head", head])
        with pytest.raises(Built):
            crate_check.main()
        return dict(chosen)

    return invoke


@pytest.mark.parametrize("event", ["pull_request", "merge_group", "push", "schedule", "workflow_dispatch"])
def test_only_the_second_mac_leaves_the_workspace_build_to_the_first(hosted, event):
    assert [hosted(event, role)["second"] for role in ("primary", "cases", None)] == [False, True, False]


@pytest.mark.parametrize("second", [False, True])
def test_the_second_mac_still_compiles_the_window(monkeypatch, tmp_path, second):
    ran, inspected = [], []
    monkeypatch.setattr(crate_check.subprocess, "check_output", lambda argv, **options: ran.append(argv[0]) or b"")
    monkeypatch.setattr(crate_check.subprocess, "run", lambda argv, **options: ran.append(argv[0]))
    monkeypatch.setattr(crate_check.rust_inputs, "compiled", lambda *args, **options: inspected.append(args))
    for name in ("deps/tests-1", "deps/libpart-1.rlib", "deps/part-1.d", "examples/probe-1"):
        file = tmp_path / "debug" / name
        file.parent.mkdir(parents=True, exist_ok=True)
        file.touch(0o755 if not file.suffix else 0o644)
    crate_check.build_workspace(tmp_path, {"app"}, {}, tmp_path, tmp_path, frozenset(), second=second)
    assert ran == (["node"] if second else ["cargo", "node"]) and len(inspected) == (not second)
    kept = {path.name for path in (tmp_path / "debug").rglob("*") if path.is_file()}
    assert kept == {"libpart-1.rlib", "part-1.d"} | ({"tests-1", "probe-1"} if second else set())


def test_a_program_dropped_after_the_workspace_build_is_built_again_for_its_test(tmp_path):
    product, target = tmp_path / "product", tmp_path / "target"
    native_unit(product / "crates/probe")
    (product / "crates/probe/src/lib.rs").write_text("#[test]\nfn part() {}\n")
    (product / "crates/probe/tests").mkdir()
    (product / "crates/probe/tests/whole.rs").write_text("#[test]\nfn whole() {}\n")
    (product / "Cargo.toml").write_text('[workspace]\nmembers = ["crates/probe"]\nresolver = "3"\n')
    subprocess.run(["cargo", "generate-lockfile", "--offline"], cwd=product, check=True)
    command = crate_check.builds([])[0]
    env = crate_check.verdict.isolate_cargo(dict(os.environ), command)
    subprocess.run([*command, "--target-dir", str(target)], cwd=product, env=env, check=True)
    crate_check.drop_programs(target)
    assert not [path for path in (target / "debug/deps").iterdir() if not path.suffix]
    test = [*workspace.cargo_tests(product, "crates/probe", all_features=False)[0], "--target-dir", str(target)]
    assert crate_check.verdict.run(test, product, "cargo").passed == 2


@pytest.mark.parametrize("spare", [True, False])
def test_only_selected_ordinary_tests_can_reuse_the_workspace_build(tmp_path, monkeypatch, capsys, spare):
    product, alias = tmp_path / "product", tmp_path / "scratch"
    (tmp_path / "physical").mkdir()
    alias.symlink_to(tmp_path / "physical", target_is_directory=True)
    target = alias / "target"
    probe = "crates/probe"
    graph = {probe: set(), "crates/other": set(), "crates/fast": set()}
    for path in graph:
        native_unit(product / path)
    (product / "Cargo.toml").write_text('[workspace]\nmembers = ["crates/*"]\nresolver = "3"\n')
    for path in (probe, "crates/other"):
        with (product / path / "Cargo.toml").open("a") as file:
            file.write('[package.metadata.swbpipe]\ntest-optimised = false\n[features]\nextra=[]\n')
    (product / probe / "tests").mkdir()
    (product / probe / "tests/whole.rs").write_text('#[test] fn whole() { assert!(!cfg!(feature="extra")); }')
    run(product, "cargo", "generate-lockfile", "--offline")
    commands = [crate_check.Command(path, kind, tuple(cmd), False) for path, kind, cmd in
                crate_check.tests(product, graph, {}, {probe, "crates/fast"})]
    build = crate_check.builds([])[0]
    monkeypatch.setattr(crate_check, "builds", lambda window: [build])
    monkeypatch.setattr(shutil, "disk_usage", lambda _: SimpleNamespace(free=(8 if spare else 3) * 1024**3))
    crate_check.build_workspace(product, {}, graph, tmp_path, target, frozenset(), commands)
    kept = {item.resolve() for item in (target / "debug/deps").iterdir() if not item.suffix}
    ordinary, features = [cmd for cmd in commands if cmd.path == probe]
    output = subprocess.check_output([*ordinary.argv, "--no-run", "--target-dir", str(target),
                                      "--message-format=json-render-diagnostics"], cwd=product,
                                     env=crate_check.verdict.isolate_cargo(dict(os.environ), ordinary.argv))
    programs = {Path(msg["executable"]).resolve(): msg["fresh"] for msg in map(json.loads, output.splitlines())
                if msg.get("executable")}
    assert len(programs) == 2 and set(programs.values()) == {spare}
    assert kept == (set(programs) if spare else set())
    assert crate_check.execute([ordinary], product, tmp_path, target, set(), None) == [ordinary.identity()]
    with pytest.raises(ValueError, match=r"whole \.\.\. FAILED"):
        crate_check.execute([features], product, tmp_path, target, {tmp_path / "detached.rs"}, None)
    (product / probe / "tests/broken.rs").write_text('compile_error!("changed test");')
    with pytest.raises(subprocess.CalledProcessError):
        crate_check.build_workspace(product, {}, graph, tmp_path, target, frozenset(), commands)
    timings = [json.loads(line.removeprefix("Workspace timing ")) for line in capsys.readouterr().out.splitlines()
               if line.startswith("Workspace timing ")]
    assert [(t["phase"], t["argv"], t["status"]) for t in timings] == [
        ("build", build, "ok"), ("test", list(ordinary.argv), "ok"),
        ("feature build", [*features.argv, "--no-run"], "ok"), ("test", list(features.argv), "failed"),
        ("build", build, "failed")]
    assert all(t["seconds"] >= 0 for t in timings)
