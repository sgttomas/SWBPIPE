"""Build the seed and simulate the allowed transitions with the same table and checks."""
from dataclasses import replace
import json
import os
from pathlib import Path
import subprocess

import pytest

from product.checks import departures, order, structure, workspace

ROOT = Path(__file__).resolve().parents[2]


def seed():
    parts, outside = structure.read(ROOT)
    graph = {part.path: {parts[dep].path for dep in part.dependencies} for part in parts.values()}
    rows = {row.operation: row for row in departures.parse(structure.source(ROOT)).values() if row.operation}
    return parts, outside, graph, rows


def resolve(product, graph):
    """Compile-time metadata from new manifests for each simulated topology."""
    product.mkdir()
    (product / "Cargo.toml").write_text('[workspace]\nresolver="3"\nmembers=["crates/*","app"]\n')
    window = {p: deps for p, deps in graph.items() if p.startswith("window/")}
    for path, deps in graph.items():
        if path in window:
            continue
        root = product / path
        (root / "src").mkdir(parents=True)
        (root / "src/lib.rs").touch()
        manifest = f'[package]\nname="sample-{root.name}"\nversion="0.0.0"\nedition="2024"\n[dependencies]\n'
        for dep in sorted(deps):
            relative = Path(os.path.relpath(product / dep, root)).as_posix()
            manifest += f'sample-{Path(dep).name} = {{ path = "{relative}" }}\n'
        (root / "Cargo.toml").write_text(manifest)
    subprocess.run(["cargo", "generate-lockfile", "--offline"], cwd=product, check=True)
    resolved = workspace.combined(workspace.native_graph(product), window)
    assert graph == resolved
    return resolved


@pytest.mark.parametrize("kind", ["dependencies", "dev-dependencies", "build-dependencies"])
def test_resolved_reverse_edge_even_if_renamed_or_test_only(tmp_path, kind):
    parts, outside, graph, _ = seed()
    product = tmp_path / "product"
    order.graph_check(parts, outside, resolve(product, graph), [])
    manifest = product / "crates/solver-kernel/Cargo.toml"
    with manifest.open("a") as out:
        if kind != "dependencies":
            out.write(f"[{kind}]\n")
        out.write('alias = {package="sample-model-records", path="../model-records"}\n')
    subprocess.run(["cargo", "generate-lockfile", "--offline"], cwd=product, check=True)
    changed = {**graph, **workspace.native_graph(product)}
    with pytest.raises(ValueError, match="MOD-03.*model-records"):
        order.graph_check(parts, outside, changed, [])
    # Changing only the record changes the result.
    text = structure.source(ROOT)
    row = next(line for line in text.splitlines() if line.startswith("| MOD-03 "))
    updated, _ = structure.parse(text.replace(row, row.replace("| MOD-01 |", "| MOD-01, MOD-02 |")))
    order.graph_check(updated, outside, changed, [])


def test_order_and_engine_from_the_record():
    parts, outside, graph, _ = seed()
    graph["crates/solver-kernel"].add("crates/model-records")
    with pytest.raises(ValueError, match="MOD-03"):
        order.graph_check(parts, outside, graph, [])
    text = structure.source(ROOT)
    row = next(line for line in text.splitlines() if line.startswith("| MOD-03 "))
    updated, _ = structure.parse(text.replace(row, row.replace("| MOD-01 |", "| MOD-01, MOD-02 |")))
    order.graph_check(updated, outside, graph, [])
    graph["crates/assistant-tools"].add(order.ENGINE)
    order.graph_check(updated, outside, graph, [])
    graph["app"].add(order.ENGINE)
    with pytest.raises(ValueError, match="MOD-19"):
        order.graph_check(updated, outside, graph, [])
    assert order.is_engine("renamed", "git+https://github.com/sgttomas/chirality-engine.git?rev=example")
    assert order.is_engine("chirality_engine_embedded", None)


@pytest.mark.parametrize("joint", ["crates/solver-kernel", "crates/loads"])
def test_transitions(joint, tmp_path, monkeypatch):
    parts, outside, graph, rules = seed()
    plan = "crates/weight-plan"
    result, combo, solve = ("crates/" + name for name in ("results", "combinations", "case-solving"))
    kernel, loads = "crates/solver-kernel", "crates/loads"
    other = loads if joint == kernel else kernel
    order.graph_check(parts, outside, resolve(tmp_path / "seed", graph), [])
    rows = [rules["add"], rules["reverse"], replace(rules["separate"], unit="product/" + plan),
            replace(rules["joint"], unit="product/" + joint)]
    original = {key: deps.copy() for key, deps in graph.items()}
    graph[combo].remove(result)
    graph[result].add(combo)
    graph[solve].add(combo)
    graph[plan] = {solve}
    graph[joint] = {"crates/model-records", "crates/units"}
    # Only the first eight parts take part in the move. In particular
    # operations, model audit and the application keep their own seeds.
    moved = {parts[f"MOD-{index:02}"].path for index in range(1, 9)} - {other}
    for key in moved:
        if other in graph[key]:
            graph[key].remove(other)
            graph[key].add(joint)
    actual = resolve(tmp_path / "product", graph)
    order.graph_check(parts, outside, actual, rows)
    verify_planned_consumers(tmp_path, actual, rows, moved, parts, monkeypatch)
    for row in rows:
        with pytest.raises(ValueError):
            order.graph_check(parts, outside, graph, [x for x in rows if x != row])
    alternate = [*rows[:-1], replace(rows[-1], unit="product/crates/operations")]
    with pytest.raises(ValueError, match="Joint unit"):
        order.graph_check(parts, outside, graph, alternate)
    with pytest.raises(ValueError, match="missing unit"):
        order.graph_check(parts, outside, {k: v for k, v in graph.items() if k != other}, rows)
    for src, dst in ((combo, result), (combo, solve), (solve, plan), (joint, solve),
                     ("app", "crates/assistant-tools"), ("app", "crates/assistant-host")):
        graph[src].add(dst)
        with pytest.raises(ValueError):
            order.graph_check(parts, outside, graph, rows)
        graph[src].remove(dst)

    rows.remove(rules["reverse"])
    graph[result].remove(combo)
    graph[combo].add(result)
    order.graph_check(parts, outside, resolve(tmp_path / "restore-forward", graph), rows)
    rows.pop()  # split the joint unit
    graph = original
    graph[solve].add(combo)
    graph[plan] = {solve}
    order.graph_check(parts, outside, resolve(tmp_path / "split", graph), rows)
    for src, dst in ((kernel, loads), (solve, plan), (loads, solve)):
        graph[src].add(dst)
        with pytest.raises(ValueError):
            order.graph_check(parts, outside, graph, rows)
        graph[src].remove(dst)
    del graph[plan]
    rows.pop()  # end the plan
    order.graph_check(parts, outside, resolve(tmp_path / "end-plan", graph), rows)
    graph[solve].remove(combo)
    order.graph_check(parts, outside, resolve(tmp_path / "end-case-edge", graph), [])


def verify_planned_consumers(root, graph, rows, moved, parts, monkeypatch):
    # Feed the same simulated move to the independent seed audit.
    record = structure.source(ROOT)
    for line in record.splitlines():
        if line.startswith("| MOD-") and " | `product/" in line:
            unit = parts[line.split("|")[1].strip()].path
            standing = "built" if unit in moved else "planned"
            record = record.replace(line, line.rsplit("|", 2)[0] + f"| {standing} |")
        elif line.startswith("| D-"):
            column = line.split("|")[-3].strip().split()[0]
            row = next((row for row in rows if row.operation == column), None)
            state = "planned"
            if row:
                data = {"paths": [f"product/{column}.rs"]}
                if row.unit:
                    data["unit"] = row.unit
                if column == "joint":
                    data["owners"] = "product/owners.json"
                state = json.dumps(data)
            record = record.replace(line, line.rsplit("|", 2)[0] + f"| {state} |")
    monkeypatch.setattr(structure, "source", lambda _: record)
    native = {p: deps.copy() for p, deps in graph.items() if not p.startswith("window/")}
    window = {p: deps for p, deps in graph.items() if p.startswith("window/")}
    window["app"] = set()
    for audit in (False, True):
        workspace.check(root, native, window, audit=audit)
    for name in ("MOD-09", "MOD-10", "MOD-19"):
        part = parts[name]
        path = part.path
        assert native[path] == {parts[dep].path for dep in part.dependencies}
        seeded = native[path].copy()
        native[path] -= {"crates/loads", "crates/solver-kernel"}
        with pytest.raises(ValueError, match=name):
            workspace.check(root, native, window, audit=False)
        native[path] = seeded


def test_detached_test_records_grant_no_dependency():
    parts, outside, graph, _ = seed()
    rows = [replace(row, state="live", paths=frozenset({f"product/{owner}.rs"}))
            for (key, owner), row in departures.parse(structure.source(ROOT)).items() if key == "D-9"]
    assert len(rows) == 3
    order.graph_check(parts, outside, graph, rows)
    for src, dest in [("loads", "operations"), ("model-records", "libraries"), ("model-records", "rules")]:
        # Keep the graph acyclic so the failure isolates the permission.
        changed = {**graph, f"crates/{dest}": set()}
        changed[f"crates/{src}"] = {f"crates/{dest}"}
        with pytest.raises(ValueError, match="may not depend"):
            order.graph_check(parts, outside, changed, rows)


@pytest.mark.parametrize("identity", [
    {"name": "chirality-engine-embedded"},
    {"name": "alias", "resolved": "git+https://github.com/sgttomas/chirality-engine.git#example"},
])
def test_window_engine_uses_resolved_package_identity(identity):
    link = "node_modules/alias"
    assert workspace.window_engine([link], {link: identity})
    assert not workspace.window_engine([link], {link: {"name": "example"}})
