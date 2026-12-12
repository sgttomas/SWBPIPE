"""Read the real window build graph on clean copies, before TypeScript emits."""
import json
from pathlib import Path
import shutil

import pytest

from product.checks import order, structure, workspace

VIEW = "window/view3d"
TABLES = "window/tables"
SHELL = "window/shell"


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


def test_combined_graph_checks_declared_and_undeclared_imports(window):
    stage, _ = window
    parts, outside = structure.read(Path(__file__).resolve().parents[2])
    native = {part.path: {parts[d].path for d in part.dependencies}
              for part in parts.values() if not part.path.startswith("window/")}

    def verify():
        graph = workspace.combined(native, workspace.window_graph(stage))
        order.graph_check(parts, outside, graph, [])

    verify()
    (stage / SHELL / "use.ts").write_text('import "@swbpipe/view3d";')
    verify()
    probe = stage / VIEW / "use.ts"
    probe.write_text('import "../tables/index.js";')
    with pytest.raises(ValueError, match="MOD-23.*tables"):
        verify()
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
        verify()
