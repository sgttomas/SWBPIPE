"""Exercise the workspace check with the real build tools in disposable copies."""
from pathlib import Path
import json
import shutil
import subprocess

import pytest

from product.checks import structure, workspace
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
    native_unit(product / "runner")
    probe = product / "crates/native-probe"
    native_unit(probe)
    original = (product / "Cargo.lock").read_bytes()
    run(product, "cargo", "build", "--locked", "--workspace", fails=True)
    assert (product / "Cargo.lock").read_bytes() == original
    run(product, "cargo", "generate-lockfile")
    assert workspace.native_graph(product).keys() == before.keys() | {"runner", "crates/native-probe"}
    lock = product / "Cargo.lock"
    original = lock.read_bytes()
    with (probe / "Cargo.toml").open("a") as stream:
        stream.write('[dependencies]\nrunner = { path = "../../runner" }\n')
    with pytest.raises(subprocess.CalledProcessError):
        workspace.native_graph(product)
    assert lock.read_bytes() == original
    run(product, "cargo", "generate-lockfile")
    assert workspace.native_graph(product)["crates/native-probe"] == {"runner"}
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
    run(product, npm, "ci", "--ignore-scripts", "--no-fund", "--no-audit")
    window = workspace.window_graph(product)
    assert "window/probe" in window
    build, tests = crate_check.commands(product, [], sorted(window))[-2:]
    assert "window/probe" in run(product, *build).replace("\\", "/")
    assert "window_probe" in run(product, *tests)
    test.write_text('import test from "node:test"; test("window_probe", () => { throw Error("broken"); });')
    assert "window_probe" in run(product, *tests, fails=True)
    (path / "index.ts").write_text("const invalid: number = 'bad';")
    assert "TS2322" in run(product, *build, fails=True)
    package["dependencies"] = {"@swbpipe/app": "0.0.0"}
    manifest.write_text(json.dumps(package))
    lock = product / "package-lock.json"
    original = lock.read_bytes()
    with pytest.raises(ValueError, match="stale package-lock"):
        workspace.window_graph(product)
    assert lock.read_bytes() == original


def test_audit_uses_the_record_and_resolved_graphs(product, monkeypatch):
    parts, outside = structure.read(ROOT)
    monkeypatch.setattr(structure, "read", lambda root: (parts, outside))
    run(product, workspace.npm(), "ci", "--ignore-scripts", "--no-audit", "--no-fund")
    native = workspace.native_graph(product)
    window = workspace.window_graph(product)

    def audit():
        workspace.check(product.parent, native, window, audit=True)

    audit()
    for graph in (native, window):
        for path in list(graph):
            name = next(name for name, part in parts.items() if part.path == path)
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
    commands = crate_check.commands(product, ["crates/probe"], ["app"])
    assert ["cargo", "build", "--locked", "--workspace", "--all-targets"] in commands
    assert ["cargo", "test", "--locked", "--workspace"] in commands
    assert ["cargo", "test", "--locked", "-p", "probe", "--all-targets", "--features", "cli"] in commands
