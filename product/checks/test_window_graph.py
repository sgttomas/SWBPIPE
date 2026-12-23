"""Read the real window build graph on clean copies, before TypeScript emits."""
import json
from pathlib import Path
import re
import shutil
import subprocess
import sys

import pytest

from product.checks import order, selection, structure, verdict, workspace

VIEW = "window/view3d"
TABLES = "window/tables"
SHELL = "window/shell"


def test_nested_window_install_preserves_both_test_results_and_diagnostics(tmp_path):
    root = Path(__file__).resolve().parents[2]
    (tmp_path / "package-lock.json").write_text("{}")
    command = [sys.executable, "-c", """
from pathlib import Path
import subprocess
import sys
import unittest
from product.checks import native_examples, workspace

start = subprocess.Popen
def invoke(argv, **kwargs):
    if argv == ["cargo", "fetch", "--locked"]:
        argv = [sys.executable, "fetch"]
    return start(argv, **kwargs)

subprocess.Popen = invoke
workspace.npm = lambda: sys.executable
stage = Path(sys.argv.pop())
class Reader(unittest.TestCase):
    def test_first(self):
        self.assertTrue(stage.is_dir())
    def test_install(self):
        native_examples.install_inputs(stage)

unittest.main()
""", str(tmp_path)]
    notice = "    Blocking waiting for file lock on package cache"
    (tmp_path / "fetch").write_text(f"import sys\nprint({notice!r}, file=sys.stderr)")
    for stage in ("ci", "install"):
        (tmp_path / stage).write_text(f"import sys\nprint('npm warn {stage}', file=sys.stderr)")
    report = subprocess.run(command, cwd=root, check=True, capture_output=True, text=True)
    assert report.stderr.splitlines()[0] == ".."
    assert report.stdout.splitlines() == [notice, "npm warn ci", "npm warn install"]
    verdict.run(command, root, "external")
    (tmp_path / "ci").write_text('import sys\nprint("FAILED (errors=1)", file=sys.stderr)')
    with pytest.raises(ValueError, match="unexpected additional test result"):
        verdict.run(command, root, "external")
    (tmp_path / "ci").write_text("raise SystemExit(1)")
    with pytest.raises(ValueError, match="exit status 1"):
        verdict.run(command, root, "external")


def test_the_copy_the_window_tests_run_in_holds_what_they_read(tmp_path):
    """npm runs each package's tests from its own folder, so a path that starts there must exist in the copy too."""
    root = Path(__file__).resolve().parents[2]
    product, stage = root / "product", tmp_path / "product"
    workspace.stage_window(product, stage)
    outside = set()
    for test in subprocess.check_output(["git", "ls-files", "product/window/*.test.ts", "product/window/*.test.tsx"],
                                        cwd=root, text=True).splitlines():
        package = Path(*Path(test).parts[1:3])
        for path in re.findall(r"""["'](\.\./[^"'\n]+)["']""", (root / test).read_text(encoding="utf-8")):
            source = (product / package / path).resolve()
            if source.exists() and source.is_relative_to(product):
                outside.add(source.relative_to(product))
    kinds = Path("crates/results/kinds")
    assert kinds in outside
    assert [path for path in outside if not (stage / path).exists()] == []
    assert {path.name for path in (stage / kinds).iterdir()} == {path.name for path in (product / kinds).iterdir()}

    # Why: A new kind must also run the tests that would miss its drawing.
    workspace.install_window(stage)
    graph = workspace.combined(workspace.native_graph(product), workspace.window_graph(stage))
    checks, tracked = selection.inventory(root, None, None)
    changed = min(path for path in tracked if path.startswith(f"product/{kinds}/"))
    assert VIEW in selection.select(graph, checks, tracked, {changed}).units


@pytest.fixture(scope="module")
def installed(tmp_path_factory):
    product = tmp_path_factory.mktemp("staged") / "product"
    # Use the actual build conventions without pulling live imports into
    # the synthetic cases. The production check reads the unmodified tree.
    source = Path(__file__).resolve().parents[1]
    workspace.stage_window(source, product)
    for spec in [product / "app", *(product / "window").iterdir()]:
        if not (spec / "package.json").is_file():
            continue
        for path in spec.iterdir():
            if path.name in ("package.json", "tsconfig.json"):
                continue
            if path.is_dir() and not path.is_symlink():
                shutil.rmtree(path)
            else:
                path.unlink()
        (spec / "index.ts").write_text("export {};")
    workspace.install_window(product)
    packages = workspace.query(product, workspace.npm(), "query", ".workspace")
    return product, [pkg["location"] for pkg in packages]


@pytest.fixture
def window(installed, tmp_path):
    product, roots = installed
    stage = shutil.copytree(product, tmp_path / "product", symlinks=True)

    def graph():
        result = workspace.query(stage, "node", "checks/window.mjs", *roots)
        assert not any((stage / unit / "dist").exists() for unit in roots)
        return result

    return stage, graph


def test_references_and_imports_are_independent(window):
    stage, graph = window
    clean = graph()
    assert TABLES not in clean["references"][VIEW]
    assert VIEW in clean["references"][SHELL]
    assert not clean["imports"][VIEW]
    assert not clean["imports"][SHELL]

    (stage / SHELL / "probe.ts").write_text('import "@swbpipe/view3d";')
    (stage / VIEW / "probe.ts").write_text('export * from "@swbpipe/tables";')
    planted = graph()
    assert planted["references"] == clean["references"]
    assert planted["imports"][VIEW] == [TABLES]
    assert planted["imports"][SHELL] == [VIEW]  # no transitive edge to tables

    config = stage / VIEW / "tsconfig.json"
    settings = json.loads(config.read_bytes())
    settings["references"].append({"path": "../tables"})
    config.write_text(json.dumps(settings))
    declared = graph()
    assert TABLES in declared["references"][VIEW]
    assert declared["imports"] == planted["imports"]


@pytest.mark.parametrize("name,source", [
    ("probe.ts", 'import "../tables/index.js"'),
    ("probe.test.ts", 'import type * as T from "@swbpipe/tables"'),
    ("probe.ts", 'export type * from "../tables/dist/index.js"'),
    ("probe.ts", 'type T = typeof import("@swbpipe/tables")'),
    ("probe.ts", 'void import(`@swbpipe/tables`)'),
    ("probe.ts", 'require(("../tables/index.js"))'),
    ("probe.ts", 'import t = require("@swbpipe/tables")'),
    ("probe.ts", 'declare const require: (s: string) => void; require("@swbpipe/tables")'),
    ("probe.ts", 'const moduleName = "@swbpipe/tables"; void import(moduleName)'),
    ("probe.ts", '/// <reference path="../tables/index.ts" />'),
    ("probe.test.cjs", 'require("@swbpipe/tables")'),
    ("probe.test.mjs", 'import {createRequire} from "node:module"; '
                       'const load = createRequire(import.meta.url); load("@swbpipe/tables")'),
])
def test_undeclared_imports(window, name, source):
    stage, graph = window
    (stage / VIEW / name).write_text(source)
    assert graph()["imports"][VIEW] == [TABLES]


def test_resolution_uses_project_options_and_ignores_non_imports(window):
    stage, graph = window
    config = stage / VIEW / "tsconfig.json"
    settings = json.loads(config.read_bytes())
    settings["compilerOptions"] = {
        "baseUrl": "..", "paths": {"widgets/*": ["*/index.js"], "@swbpipe/shell": ["view3d/index.ts"]}
    }
    config.write_text(json.dumps(settings))
    (stage / VIEW / "probe.test.ts").write_text("""
        // import "../tables/index.js"
        const example = 'require("@swbpipe/tables")';
        function stub(require: (name: string) => void) { require("@swbpipe/tables"); }
        import "node:test";
        import "@swbpipe/view3d";
        import type * as T from "@swbpipe/shell";
    """)
    assert graph()["imports"][VIEW] == []
    (stage / VIEW / "probe.ts").write_text('export * from "widgets/tables";')
    assert graph()["imports"][VIEW] == [TABLES]


def verify(stage):
    parts, outside = structure.read(Path(__file__).resolve().parents[2])
    native = {part.path: {parts[d].path for d in part.dependencies}
              for part in parts.values() if not part.path.startswith("window/")}

    graph = workspace.combined(native, workspace.window_graph(stage))
    order.graph_check(parts, outside, graph, [])


def test_combined_graph_checks_declared_and_undeclared_imports(window):
    stage, _ = window
    verify(stage)
    (stage / SHELL / "use.ts").write_text('import "@swbpipe/view3d";')
    verify(stage)
    probe = stage / VIEW / "use.ts"
    probe.write_text('import "../tables/index.js";')
    with pytest.raises(ValueError, match="MOD-23.*tables"):
        verify(stage)
    probe.write_text('import "@swbpipe/tables";')
    manifest = stage / VIEW / "package.json"
    package = json.loads(manifest.read_bytes())
    package["dependencies"]["@swbpipe/tables"] = "0.0.0"
    manifest.write_text(json.dumps(package))
    config = stage / VIEW / "tsconfig.json"
    settings = json.loads(config.read_bytes())
    settings["references"].append({"path": "../tables"})
    config.write_text(json.dumps(settings))
    with pytest.raises(ValueError, match="MOD-23.*tables"):
        verify(stage)


@pytest.mark.parametrize("source", [
    "import {createRequire} from 'node:module'; createRequire(import.meta.url)('@swbpipe/tables')",
    "import mod from 'node:module'; const req = mod.createRequire(import.meta.url); req('@swbpipe/tables')",
    "import * as mod from 'node:module'; const req = mod.createRequire(import.meta.url); req('@swbpipe/tables')",
    "import {createRequire as make} from 'module'; const alias = make; "
    "const load = alias(import.meta.url); const second = load; second('@swbpipe/tables')",
])
def test_node_loader_is_a_dependency(window, source):
    stage, graph = window
    test = stage / VIEW / "sneak.test.mjs"
    test.write_text(source)
    with pytest.raises(ValueError, match="MOD-23.*tables"):
        verify(stage)
    test.write_text(source.replace("@swbpipe/tables", "@swbpipe/app"))
    assert graph()["imports"][VIEW] == ["app"]
    verify(stage)


def test_loader_reexport_keeps_its_origin(window):
    stage, _ = window
    (stage / VIEW / "loader.mjs").write_text("export {createRequire as make} from 'node:module'")
    (stage / VIEW / "sneak.test.mjs").write_text("""
        import {make} from './loader.mjs';
        make(import.meta.url)('@swbpipe/tables');
    """)
    with pytest.raises(ValueError, match="MOD-23.*tables"):
        verify(stage)
    test = stage / VIEW / "sneak.test.mjs"
    test.write_text(test.read_text().replace("@swbpipe/tables", "@swbpipe/app"))
    verify(stage)


def test_shadowed_loader_does_not_reach_a_helper(window):
    stage, _ = window
    view = stage / VIEW
    probe = view / "sneak.test.mjs"
    helper = view / "helper.cjs"
    helper.write_text("module.exports = require('@swbpipe/tables')")
    probe.write_text("""
        const mod = {createRequire() { return () => null; }};
        mod.createRequire(import.meta.url)('@swbpipe/tables');
        function stub(require) { require('./helper.cjs'); }
    """)
    verify(stage)


@pytest.fixture
def reached_helper(window):
    stage, _ = window
    view = stage / VIEW
    (view / "sneak.test.mjs").write_text("""
        import {createRequire} from 'node:module';
        const req = createRequire(import.meta.url);
        req('./helper.cjs');
    """)
    return stage, view / "helper.cjs"


def test_loader_follows_local_helper(reached_helper):
    stage, helper = reached_helper
    helper.write_text("module.exports = require('@swbpipe/tables')")
    with pytest.raises(ValueError, match="MOD-23.*tables"):
        verify(stage)
    helper.write_text("module.exports = require('@swbpipe/app')")
    verify(stage)


def test_nested_loader_follows_a_cycle_once(reached_helper):
    stage, helper = reached_helper
    # A nested loader resolves relative to its own base. Follow cycles once.
    nested = helper.parent / "nested"
    nested.mkdir()
    helper.write_text("""
        const {createRequire: make} = require('node:module');
        const base = new URL('./nested/base.cjs', require('node:url').pathToFileURL(__filename));
        make(base)('./next.cjs');
    """)
    next_file = nested / "next.cjs"
    next_file.write_text("require('../helper.cjs'); require('@swbpipe/tables');")
    with pytest.raises(ValueError, match="MOD-23.*tables"):
        verify(stage)
    next_file.write_text("require('../helper.cjs'); require('@swbpipe/app');")
    verify(stage)


@pytest.mark.parametrize("ext,helper,source", [
    ("cjs", None, 'module.require'),
    ("mjs", None, 'process.getBuiltinModule("node:module").createRequire(import.meta.url)'),
    ("mjs", None, 'process.getBuiltinModule("module").createRequire(import.meta.url)'),
    ("mjs", 'export * from "node:module";',
     'import {createRequire} from "./loader.mjs"; createRequire(import.meta.url)'),
    ("cjs", 'exports.make = require("node:module").createRequire;',
     'const {make} = require("./loader.cjs"); make(__filename)'),
    ("mjs", 'module.exports = require("node:module");',
     'import mod from "./loader.cjs"; mod.createRequire(import.meta.url)'),
])
def test_builtin_loader_exports(window, ext, helper, source):
    stage, graph = window
    if helper:
        suffix = "mjs" if helper.startswith("export ") else "cjs"
        (stage / VIEW / f"loader.{suffix}").write_text(helper)
    test = stage / VIEW / f"probe.test.{ext}"
    for supplier, expected in [("tables", TABLES), ("app", "app")]:
        test.write_text(f'{source}("@swbpipe/{supplier}");')
        assert graph()["imports"][VIEW] == [expected]


def test_shadowed_process_does_not_load_modules(window):
    stage, graph = window
    (stage / VIEW / "probe.test.mjs").write_text("""
        const process = {getBuiltinModule: () => ({createRequire: () => () => null})};
        process.getBuiltinModule("module").createRequire(import.meta.url)("@swbpipe/tables");
    """)
    assert graph()["imports"][VIEW] == []

@pytest.mark.parametrize("ext,source", [
    ("cjs", 'module.require("../tables/dist/index.js")'),
    ("mjs", 'import {createRequire} from "node:module"; const req = createRequire(import.meta.url); '
            'req.call(null, "@swbpipe/tables")'),
    ("mjs", 'await import("node:module").then(m => m.createRequire(import.meta.url)("@swbpipe/tables"))'),
    ("mjs", 'await import("node:module").then(({createRequire}) => '
            'createRequire(import.meta.url)("@swbpipe/tables"))'),
])
def test_literal_loader_calls(window, ext, source):
    stage, graph = window
    test = stage / VIEW / f"literal.test.{ext}"
    test.write_text(source)
    assert graph()["imports"][VIEW] == [TABLES]
    test.write_text(source.replace("../tables/", "../../app/").replace("@swbpipe/tables", "@swbpipe/app"))
    assert graph()["imports"][VIEW] == ["app"]


def test_shadowed_module_and_then_handler(window):
    stage, graph = window
    (stage / VIEW / "probe.test.cjs").write_text("""
        function local(module) { module.require("@swbpipe/tables") }
        Promise.resolve({}).then(({createRequire}) => createRequire(__filename)("@swbpipe/tables"));
    """)
    assert graph()["imports"][VIEW] == []
