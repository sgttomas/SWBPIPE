"""Check the native build graph and the files that the product window loads."""
from __future__ import annotations

import argparse
from collections import defaultdict
import json
from pathlib import Path
import re
import tempfile
import tomllib

from . import assurance_run, changeset, departures, lineage, structure, window_assets, workspace


EDITOR = "crates/operations"
PLAN = "crates/self-weight-plan"
NATIVE = ("product/crates/", "product/app/")
# Why: The earlier account groups files as well as directories. Include the source roots of the native parts.
EARLIER = (
    "core/solver/", "core/numerics/", "core/product_physics/", "core/loads/", "core/units/",
    "core/analysis/hanger_sizing/", "core/model_operations/", "core/serialization/canonical_json/",
    "core/rules/", "core/library_import/", "core/reporting/", "core/handoff/", "schemas/",
    "apps/desktop/src-tauri/", "apps/desktop/scripts/build-wasm-engine.mjs",
    "apps/desktop/src/services/wasmEngine/", "apps/desktop/src/services/mbfEngine.ts",
    "apps/desktop/src/services/operationAuthorship.ts", "apps/desktop/src/services/embeddedAgent",
    "apps/desktop/src/features/workspace/", "apps/desktop/src/features/model-file/",
    "apps/desktop/src/features/autosave/", "apps/desktop/src/features/history/",
    "apps/desktop/src/features/library/", "apps/desktop/src/features/report/",
    "apps/desktop/src/features/caepipe-mbf/",
)
BINDING = re.compile(rb"\b(?:wasm_bindgen|wasm_api)\b|\bmod\s+wasm\b|#!\s*\[\s*crate_type\s*=\s*\"cdylib\"")
TARGET = re.compile(r"\bwasm(?:32|64)(?:v1)?-[a-zA-Z0-9_-]+|\bwasm-pack\b")


def original(root, head, path):
    """Trace a possible browser unit even when it has moved out of the original build tree."""
    names = changeset.git(root, "log", "--follow", "--name-status", "--format=", "-z",
                          f"{lineage.BASELINE}..{head}", "--", path).decode().split("\0")
    return next((name for name in [path, *names] if name.startswith(NATIVE + EARLIER)), None)


def cargo_units(product, metadata):
    """Follow local and installed dependencies, including dev and build dependencies."""
    product = product.resolve()
    packages = {p["id"]: p for p in metadata["packages"]}
    graph = {row["id"]: set(row["dependencies"]) for row in metadata["resolve"]["nodes"]}
    units = {}
    for key, package in packages.items():
        directory = Path(package["manifest_path"]).parent.resolve()
        if directory.is_relative_to(product):
            units[key] = directory.relative_to(product).as_posix()
    if set(metadata["workspace_members"]) - units.keys() or not {EDITOR, "app"} <= set(units.values()):
        raise ValueError("Incomplete native workspace")
    edges, bindings = defaultdict(set), set()
    local_paths = {(product / name).resolve(): name for name in units.values()}
    for key, unit in units.items():
        queue, closure = [key], set()
        while queue:
            current = queue.pop()
            if current not in closure:
                closure.add(current)
                queue.extend(graph[current])
        edges[unit].update(units[k] for k in closure if k in units)
        packages_used = {packages[k]["name"] for k in closure}
        # Why: An inactive target-specific or optional binding is still a declaration in the package.
        declared = {dep["name"] for dep in packages[key]["dependencies"]}
        for dep in packages[key]["dependencies"]:
            if dep.get("path") and (path := Path(dep["path"]).resolve()) in local_paths:
                edges[unit].add(local_paths[path])
        if "wasm-bindgen" in declared | packages_used:
            bindings.add(unit)
        for target in packages[key]["targets"]:
            if unit in (EDITOR, PLAN) and "cdylib" in target["crate_types"]:
                raise ValueError(f"{unit}: cdylib")
        if unit in (EDITOR, PLAN) and "wasm" in packages[key]["features"]:
            raise ValueError(f"{unit}: wasm feature")
    return edges, bindings


def reachable(edges, unit):
    pending, found = [unit], set()
    while pending:
        current = pending.pop()
        if current not in found:
            found.add(current)
            pending.extend(edges.get(current, ()))
    return found


def check_manifest(unit, manifest, product, edges):
    """Inspect direct declarations even for bindings outside Cargo's selected platform."""
    if unit in {EDITOR, PLAN}:
        if "wasm" in manifest.get("features", {}):
            raise ValueError(f"{unit}: wasm feature")
        if "cdylib" in manifest.get("lib", {}).get("crate-type", []):
            raise ValueError(f"{unit}: cdylib")
    for group in [manifest, *manifest.get("target", {}).values()]:
        for kind in ("dependencies", "dev-dependencies", "build-dependencies"):
            for name, value in group.get(kind, {}).items():
                if isinstance(value, dict):
                    name = value.get("package", name)
                    if "path" in value:
                        target = (product / unit / value["path"]).resolve()
                        if target.is_relative_to(product.resolve()):
                            edges[unit].add(target.relative_to(product.resolve()).as_posix())
                if name == "wasm-bindgen":
                    return name
    return None


def target_directives(product, units):
    """Read build settings and commands, including Cargo configuration inherited by the workspace."""
    for path in product.rglob("*"):
        if not path.is_file() or path.is_relative_to(product / "reference"):
            continue
        command = path.name in {"config", "config.toml", "package.json", "Cargo.toml", "build.rs", "Makefile"}
        if not command and path.suffix not in {".sh", ".zsh", ".mjs", ".cjs", ".js"}:
            continue
        if match := TARGET.search(path.read_text()):
            directory = next((p for p in path.parents if p in units), product)
            if directory == product:
                raise ValueError(f"{path.relative_to(product)}: workspace target {match[0]}")
            yield directory.relative_to(product).as_posix(), match[0]


def build_units(root, head, product, metadata):
    """Classify browser builds by their contents, dependencies and source history."""
    edges, bindings = cargo_units(product, metadata)
    candidates = {unit: "wasm-bindgen" for unit in bindings}
    roots, clients = set(), {}
    for path in product.rglob("*"):
        if path.name not in {"package.json", "Cargo.toml"} or path.parent == product or path.is_relative_to(product / "reference"):
            continue
        roots.add(path.parent)
        unit = path.parent.relative_to(product).as_posix()
        if path.name == "Cargo.toml":
            if reason := check_manifest(unit, tomllib.loads(path.read_text()), product, edges):
                candidates[unit] = reason
        else:
            clients[unit] = json.loads(path.read_bytes())
    names = {manifest["name"]: name for name, manifest in clients.items() if "name" in manifest}
    for client, info in clients.items():
        for group in ("dependencies", "devDependencies", "optionalDependencies", "peerDependencies"):
            edges[client].update(names[name] for name in info.get(group, {}) if name in names)
    for unit in (EDITOR, PLAN):
        for source in (product / unit / "src").rglob("*.rs"):
            if BINDING.search(source.read_bytes()):
                raise ValueError(f"{source.relative_to(product)}: browser export")
    candidates.update(target_directives(product, roots))
    producers = {}
    for unit, reason in sorted(candidates.items()):
        local = reachable(edges, unit)
        if any(name == "app" or name.startswith(("app/", "crates/")) for name in local):
            raise ValueError(f"{unit}: native unit or consumer uses {reason}")
        for path in (product / unit).rglob("*"):
            if not path.is_file():
                continue
            relative = path.relative_to(product.parent).as_posix()
            if source := original(root, head, relative):
                raise ValueError(f"{unit}: {reason} with native source {source}")
        producers[unit] = reason
    return producers


def check_plan(root, head, product):
    """D-5 names the separate unit and D-9 keeps its original applied-plan test detached."""
    rows = departures.parse(structure.source(root, head))
    plan = rows["D-5", "DEL-03-07"]
    detached = rows["D-9", "DEL-03-07"]
    if plan.state == "live":
        if plan.unit != "product/" + PLAN or not (product / PLAN / "Cargo.toml").is_file():
            raise ValueError("Missing separate self-weight plan")
    if detached.state == "live":
        test = PLAN + "/tests/applied_self_weight.rs"
        before = changeset.git(root, "show", lineage.BASELINE + ":core/loads/self_weight_wasm/tests/applied_self_weight.rs")
        if "product/" + test not in detached.paths or (product / test).read_bytes() != before:
            raise ValueError("Changed or lost detached self-weight test")


def check(root: Path, head: str):
    if changeset.commit(root, "HEAD") != head:
        raise ValueError("Requested native build is not checked out")
    with tempfile.TemporaryDirectory() as name:
        product = assurance_run.export(root, head, Path(name).resolve())
        check_plan(root, head, product)
        metadata = workspace.query(product, "cargo", "metadata", "--locked", "--format-version=1",
                                   "--all-features", "--filter-platform", "aarch64-apple-darwin")
        units = build_units(root, head, product, metadata)
        bootstrap = window_assets.inspect(product)
        shell = structure.parse(structure.source(root, head))[0]["MOD-25"]
        if shell.planned and (product / shell.path / "scripts/window.mjs").exists():
            raise ValueError("The window builder has landed in a planned shell")
        window = bootstrap if shell.planned else window_assets.assemble(product)
        return {"head": head, "units": units, "bootstrap": bootstrap, "window": window}


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--head", required=True)
    args = parser.parse_args()
    print(json.dumps(check(Path.cwd(), args.head), sort_keys=True))
