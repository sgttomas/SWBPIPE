"""Enforce section 13 on resolved build roots, including temporary departures."""
from __future__ import annotations

from graphlib import CycleError, TopologicalSorter
import json
import os
import sys
from pathlib import Path
import subprocess

from . import departures, selection, structure, verdict

ENGINE = "MOD-20"


def is_engine(name, source):
    package = name.lower().replace("_", "-")
    return (package == "chirality-engine" or package.startswith("chirality-engine-")
            or "github.com/sgttomas/chirality-engine" in (source or "").lower())


def permissions(parts, rows):
    allowed = {name: set(part.dependencies) | ({ENGINE} if part.engine else set())
               for name, part in parts.items()}
    for row in rows:
        if row.operation == "reverse":
            if row.caller not in allowed[row.target]:
                raise ValueError(f"Cannot reverse absent permission {row.target} -> {row.caller}")
            allowed[row.target].remove(row.caller)
        if row.operation in {"reverse", "add"}:
            allowed[row.caller].add(row.target)
    return allowed


def roots(parts, rows):
    units = {part.path: {name} for name, part in parts.items()}
    for row in rows:
        if row.unit is None:
            continue
        root = row.unit.removeprefix("product/")
        if row.operation == "joint":
            if root not in (parts[row.caller].path, parts[row.target].path):
                raise ValueError(f"Joint unit at unrecorded root: {root}")
            units[root] = {row.caller, row.target}
        elif row.operation == "separate":
            if Path(root).parent != Path("crates") or root in units:
                raise ValueError(f"Not a separate crate root: {root}")
            units[root] = {row.caller}
    return units


def graph_check(parts, outside, graph, rows):
    """Graph edges are actual build-unit paths, never positions in the table."""
    try:
        tuple(TopologicalSorter(graph).static_order())
    except CycleError as error:
        raise ValueError(f"Build unit cycle: {error.args[1]}") from error

    units = roots(parts, rows)
    allowed = permissions(parts, rows)
    for path in units.keys() - graph.keys():
        raise ValueError(f"{sorted(units[path])}: missing unit at {path}")
    for path in graph.keys() - units.keys():
        if not any(Path(path).is_relative_to(d) for d in outside):
            raise ValueError(f"No recorded location for {path}")
    for path, owners in units.items():
        targets = set().union(*(allowed[name] for name in owners))
        for row in rows:
            if row.operation == "separate" and row.unit == f"product/{path}":
                targets.add(row.target)
        for edge in graph[path]:
            if edge == ENGINE and ENGINE in targets:
                continue
            if not (units.get(edge, set()) & targets):
                raise ValueError(f"{sorted(owners)} at {path} may not depend on {edge}")
    for row in rows:
        if row.operation == "separate":
            solve = parts[row.target].path
            pending, visited = {solve}, set()
            while pending:
                current = pending.pop()
                if f"product/{current}" == row.unit:
                    raise ValueError(f"{solve}: separate unit on solve path")
                visited.add(current)
                pending.update(graph.get(current, set()) - visited)
        elif row.operation == "reverse":
            if parts[row.target].path not in graph[parts[row.caller].path]:
                raise ValueError(f"Missing reversed dependency {row.caller} -> {row.target}")


def check_compiler(root: Path):
    # Only the temporary D-8 check needs compiler internals. The hosted
    # machine is disposable. A local build never changes a toolchain.
    env = dict(os.environ, RUSTUP_TOOLCHAIN="1.97.1")
    env.pop("RUSTC_BOOTSTRAP", None)
    if env.get("GITHUB_ACTIONS") == "true" and env.get("RUNNER_ENVIRONMENT") == "github-hosted":
        subprocess.run(["rustup", "component", "add", "rustc-dev", "--toolchain", "1.97.1"],
                       env=env, cwd=root, check=True)
    components = subprocess.check_output(["rustup", "component", "list", "--installed", "--toolchain", "1.97.1"],
                                         env=env, cwd=root, encoding="utf-8")
    version = subprocess.check_output(["rustc", "--version", "--verbose"], env=env, cwd=root, encoding="utf-8")
    host = next(line.removeprefix("host: ") for line in version.splitlines() if line.startswith("host: "))
    if f"rustc-dev-{host}" not in components.splitlines():
        raise ValueError(f"D-8 needs rustc-dev for rustc 1.97.1 on {host}")
    print(version, components, flush=True)


def check(root: Path, graph: dict[str, set[str]], args, plan):
    previous, _ = selection.candidate(root, args.event, args.base, args.head)
    if not previous:
        previous = args.base or "HEAD^1"

    parts, outside = structure.read(root)
    current = departures.parse(structure.source(root))
    before = departures.parse(structure.source(root, previous), base=True)
    tracked = subprocess.check_output(["git", "ls-files", "-z", "--", "product"], cwd=root)
    files = set(tracked.decode("utf-8").split("\0")) - {""}
    rows = departures.check(before, current, files)
    graph_check(parts, outside, graph, rows)
    for row in rows:
        for path in (*row.paths, *([row.owners] if row.owners else [])):
            if not (root / path).is_file() or (root / path).is_symlink():
                raise ValueError(f"Expected a regular file for {path}")
    for path in sorted(files):
        member = Path(path).parent.relative_to("product")
        if Path(path).name not in {"Cargo.toml", "package.json"} or member == Path("."):
            continue
        if member.as_posix() not in graph and not any(member.is_relative_to(d) for d in outside):
            raise ValueError(f"Unregistered build unit at {path}")
    fixtures = plan.regressions and not plan.workspace_target and any(
        row.operation == "joint" and row.state != "closed" for row in current.values())
    if fixtures or any(row.operation == "joint" for row in rows):
        check_compiler(root)
    if fixtures:
        verdict.run([sys.executable, "-m", "product.checks.joint_fixtures", "-q"], root, "external")
    for row in rows:
        if row.operation != "joint":
            continue
        check_joint(root, row, parts, rows)


def check_joint(root, row, parts, rows):
    from . import calls
    unit = root / row.unit
    if parts[row.caller].planned == parts[row.target].planned:
        raise ValueError("A joint unit requires one built and one planned root")
    for name in (row.caller, row.target):
        part = parts[name]
        if part.planned:
            opposite = root / "product" / part.path
            if unit == opposite or (opposite / "src/lib.rs").read_bytes().strip():
                raise ValueError(f"{name}: expected the other empty planned unit")
    assignment = json.loads((root / row.owners).read_bytes(), object_pairs_hook=departures.unique)
    if not isinstance(assignment, dict) or set(assignment.values()) != {row.caller, row.target}:
        raise ValueError("The joint unit must assign its files to exactly the recorded pair")
    owners = {(root / departures.path(p)).resolve(): name for p, name in assignment.items()}
    for path in row.paths:
        if owners.get((root / path).resolve()) != row.caller:
            raise ValueError(f"Source path outside {row.caller}: {path}")
    providers = {(root / "product" / part.path).resolve(): name for name, part in parts.items()}
    for other in rows:
        if other.operation == "separate":
            providers[(root / other.unit).resolve()] = other.caller
    calls.check(root / "product", unit, providers, owners, permissions(parts, rows),
                {(root / p).resolve() for p in row.paths},
                (row.caller, row.target))
