"""Resolve local build units from Cargo, npm and TypeScript."""
from __future__ import annotations

import json
import os
from pathlib import Path
import shutil
import subprocess
import tempfile
import tomllib

from . import departures, model_projections, order, rust_inputs, structure, verdict


def npm() -> str:
    path = shutil.which("npm")
    if path is None:
        raise ValueError("npm is required")
    return path


def query(product: Path, *command: str):
    env = verdict.isolate_cargo(dict(os.environ), list(command)) if command[0] == "cargo" else None
    # Why: A full stdout pipe must not block a child while we forward its lock notices.
    with tempfile.TemporaryFile() as output:
        with (open(2, "wb", closefd=False) as diagnostics,
              subprocess.Popen(command, cwd=product, env=env, stdout=output, stderr=subprocess.PIPE) as child):
            # Why: Keep the original diagnostic bytes on lines separate from unittest's progress dots.
            for index, line in enumerate(child.stderr):
                if index == 0:
                    diagnostics.write(b"\n")
                diagnostics.write(line.removesuffix(b"\n") + b"\n")
                diagnostics.flush()
        output.seek(0)
        data = output.read()
    if child.returncode:
        raise subprocess.CalledProcessError(child.returncode, command, output=data)
    return json.loads(data)


def combined(native: dict[str, set[str]], window: dict[str, set[str]]) -> dict[str, set[str]]:
    """The application core and its generated client have one location."""
    return {path: native.get(path, set()) | window.get(path, set()) for path in native.keys() | window.keys()}


def native_graph(product: Path, *, detached=None) -> dict[str, set[str]]:
    if detached is None:
        detached = rust_inputs.detached_files(product)
    data = query(product, "cargo", "metadata", "--locked", "--all-features", "--format-version=1")
    roots = {}
    tested = set(data["workspace_members"])
    for p in data["packages"]:
        path = Path(p["manifest_path"]).resolve().parent
        if p["id"] in data["workspace_members"]:
            rust_inputs.targets(product.resolve(), path, p, detached=detached)
            cargo_profiles(p)
            roots[p["id"]] = path.relative_to(product.resolve()).as_posix()
        elif order.is_engine(p["name"], p.get("source")):
            roots[p["id"]] = order.ENGINE
        elif path.is_relative_to(product.resolve()):
            roots[p["id"]] = path.relative_to(product.resolve()).as_posix()
            # Why: Cargo can test a resolved runner binding by package even outside workspace membership.
            if path.is_relative_to(product.resolve() / "runner/bindings"):
                tested.add(p["id"])
    return {roots[node["id"]]: {roots[d] for d in node["dependencies"] if d in roots}
            for node in data["resolve"]["nodes"] if node["id"] in tested}


# Why: Explicit settings override any configured profile or wrapper; debug symbols only lengthen linking.
CHECKED = ("--config", "profile.test.debug=false", "--config", "profile.test.debug-assertions=true",
           "--config", "profile.test.overflow-checks=true", "--config", 'build.rustc-wrapper=""',
           "--config", 'build.rustc-workspace-wrapper=""')
OPTIMISED = ("--config", "profile.test.opt-level=2")
ORDINARY = ("--config", "profile.test.opt-level=0")


def cargo_profiles(package: dict) -> tuple[bool, frozenset[str]]:
    """Read the full profile and any integration tests also supported at level 0."""
    metadata = package.get("metadata")
    if metadata is None:
        return True, frozenset()
    declared = metadata.get("swbpipe", {}) if isinstance(metadata, dict) else None
    allowed = {"test-optimised", "ordinary-rebuild"}
    if not isinstance(declared, dict) or set(declared) - allowed or type(declared.get("test-optimised", True)) is not bool:
        raise ValueError(f"{package['name']}: unknown package.metadata.swbpipe setting {declared!r}")
    optimised = declared.get("test-optimised", True)
    names = declared.get("ordinary-rebuild", [])
    if (not isinstance(names, list) or any(not isinstance(name, str) or not name for name in names)
            or len(set(names)) != len(names) or ("ordinary-rebuild" in declared and (not names or not optimised))):
        raise ValueError(f"{package['name']}: invalid ordinary-rebuild setting {names!r}")
    # Why: Only Cargo's resolved metadata includes the target names, kinds and feature requirements.
    if names and "targets" in package:
        tests = {t["name"] for t in package["targets"] if t["kind"] == ["test"] and t["test"]
                 and not t.get("required-features")}
        if unknown := set(names) - tests:
            raise ValueError(f"{package['name']}: ordinary-rebuild needs default integration tests: {sorted(unknown)}")
    return optimised, frozenset(names)


def cargo_tests(product: Path, unit: str, *, all_features: bool) -> list[list[str]]:
    """A native unit's test commands: the default build, each required feature set and, if asked, all features.

    Every command keeps debug assertions and overflow checks. It runs optimised unless the package sets
    `test-optimised = false` under `[package.metadata.swbpipe]`, which pins Cargo's ordinary level 0.
    """
    manifest = tomllib.loads((product / unit / "Cargo.toml").read_text(encoding="utf-8"))
    package = manifest["package"]
    optimised, _ = cargo_profiles(package)
    profile = [*CHECKED, *(OPTIMISED if optimised else ORDINARY)]
    command = ["cargo", "test", "--locked", "-p", package["name"], *profile]
    commands = [command]
    # Why: Cargo skips targets with required features in a default build.
    sets = {tuple(sorted(target["required-features"]))
            for kind in ("bin", "example", "test", "bench")
            for target in manifest.get(kind, []) if target.get("required-features")}
    for features in sorted(sets):
        commands.append([*command, "--all-targets", "--features", ",".join(features)])
    if all_features and set(manifest.get("features", {})) - {"default"}:
        commands.append([*command, "--all-features", "--all-targets"])
    return commands


def stage_window(product: Path, stage: Path) -> None:
    """Run npm and TypeScript on clean member sources, never on orphaned build outputs."""
    stage.mkdir()
    (stage / "checks").mkdir()
    for path in ("package.json", "package-lock.json", "tsconfig.json", "checks/window.mjs"):
        shutil.copyfile(product / path, stage / path)
    # Resolve membership from npm's patterns before install. The lock alone
    # would miss new units and could still name units that have been removed.
    locations = subprocess.check_output(
        [npm(), "exec", "--offline", "--no", "--workspaces", "--", "node", "-p", "JSON.stringify(process.cwd())"],
        cwd=product, encoding="utf-8")
    for line in locations.splitlines():
        path = Path(json.loads(line)).relative_to(product.resolve())
        shutil.copytree(product / path, stage / path, symlinks=True,
                        ignore=shutil.ignore_patterns("node_modules", "dist", "target", "*.tsbuildinfo", "__pycache__"))


def build_step(stage: Path, command, *, timeout=None) -> None:
    # Why: A warning between unittest progress dots would hide a completed test.
    subprocess.run(command, cwd=stage, check=True, stderr=subprocess.STDOUT, timeout=timeout)


def install_window(stage: Path) -> None:
    """npm ci can accept stale names, links and metadata. Ask npm to reproduce the whole lock."""
    lock = stage / "package-lock.json"
    committed = json.loads(lock.read_bytes())
    build_step(stage, [npm(), "ci", "--ignore-scripts", "--no-audit", "--no-fund"])
    build_step(stage, [npm(), "install", "--package-lock-only", "--offline", "--ignore-scripts",
                       "--no-audit", "--no-fund"])
    if json.loads(lock.read_bytes()) != committed:
        raise ValueError("stale package-lock.json: regenerate with npm install --package-lock-only")


def window_engine(links, lock):
    for link in links:
        package = lock[link]
        if package.get("link"):
            package = lock[package["resolved"]]
        if order.is_engine(package.get("name", link.rsplit("/", 1)[-1]), package.get("resolved")):
            return True
    return False


def window_graph(product: Path) -> dict[str, set[str]]:
    packages = query(product, npm(), "query", ".workspace")
    lock = json.loads((product / "package-lock.json").read_bytes())["packages"]
    roots = {package["name"]: package["location"] for package in packages}
    resolved = query(product, "node", "checks/window.mjs", *roots.values())
    projects = {name: set(edges) for name, edges in resolved["references"].items()}
    for package in packages:
        path = package["location"]
        links = {roots[name] for name in roots if f"node_modules/{name}" in package["to"]}
        if links != set(projects[path]):
            raise ValueError(f"{path}: npm workspace links {links} differ from TypeScript references {projects[path]}")
        projects[path].update(resolved["imports"][path])
        if window_engine(package["to"], lock):
            projects[path].add(order.ENGINE)
    return projects


def check(root: Path, native: dict[str, set[str]], window: dict[str, set[str]], *, audit: bool) -> None:
    """Always require each build unit. Audit the seed before the first move."""
    parts, outside = structure.read(root)
    active = [r for r in departures.parse(structure.source(root)).values() if r.state == "live"]
    units = order.roots(parts, active)
    permissions = order.permissions(parts, active)
    if audit:
        model_projections.audit(root)
    for name, part in parts.items():
        path = part.path
        needs_native = not path.startswith("window/")
        needs_window = not path.startswith("crates/")
        if (path in native) != needs_native or (path in window) != needs_window:
            raise ValueError(f"{name}: missing or duplicate build unit at {path}")
        expected = {parts[dep].path for dep in permissions[name] if dep != order.ENGINE}
        actual = native.get(path, set()) | window.get(path, set())
        if part.planned and actual != expected:
            raise ValueError(f"{name} at {path}: expected {sorted(expected)}, found {sorted(actual)}")
        if part.planned and audit:
            directory = root / "product" / path
            allowed = {}
            if needs_native:
                allowed["src/lib.rs"] = ""
            if needs_window:
                allowed["index.ts"] = "export {};"
            for file in directory.rglob("*"):
                relative = file.relative_to(directory)
                if any(s in relative.parts for s in ("node_modules", "target", "dist")) or file.is_dir():
                    continue
                if str(relative) in {"Cargo.toml", "package.json", "tsconfig.json"}:
                    continue
                if model_projections.planned(root, file):
                    continue
                if relative.as_posix() not in allowed or file.read_text(encoding="utf-8").strip() != allowed[relative.as_posix()]:
                    raise ValueError(f"{name}: planned unit contains code at {file}")
        print(f"{name} {path} -> {', '.join(sorted(actual)) or '(none)'}", flush=True)

    if audit:
        # An additional manifest can be invisible to workspace discovery.
        # Outside-product locations include the detached benchmark crates.
        product = root / "product"
        for directory, children, files in product.walk():
            children[:] = [d for d in children if d not in ("node_modules", "target", "dist")]
            path = directory.relative_to(product)
            if path == Path(".") or any(path.is_relative_to(d) for d in outside):
                continue
            for manifest, graph in (("Cargo.toml", native), ("package.json", window)):
                if manifest in files and path.as_posix() not in graph:
                    raise ValueError(f"Unregistered build unit at {path / manifest}")
        extra = (native.keys() | window.keys()) - units.keys()
        for path in extra:
            if not any(Path(path).is_relative_to(directory) for directory in outside):
                raise ValueError(f"No recorded location for {path}")
