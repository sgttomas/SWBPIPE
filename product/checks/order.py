"""Enforce section 13 on resolved build roots, including temporary departures."""
from __future__ import annotations

from graphlib import CycleError, TopologicalSorter
from pathlib import Path
import subprocess

from . import changeset, departures, selection, structure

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
    units = {part.path: name for name, part in parts.items()}
    for row in rows:
        if row.operation == "joint":
            raise ValueError("Each unit must have one owner")
        if row.unit is None:
            continue
        root = row.unit.removeprefix("product/")
        if row.operation != "separate" or Path(root).parent != Path("crates") or root in units:
            raise ValueError(f"Not a separate crate root: {root}")
        units[root] = row.caller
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
        raise ValueError(f"{units[path]}: missing unit at {path}")
    for path in graph.keys() - units.keys():
        if not any(Path(path).is_relative_to(d) for d in outside):
            raise ValueError(f"No recorded location for {path}")
    for path, owner in units.items():
        targets = allowed[owner].copy()
        for row in rows:
            if row.operation == "separate" and row.unit == f"product/{path}":
                targets.add(row.target)
        for edge in graph[path]:
            if edge == ENGINE and ENGINE in targets:
                continue
            if units.get(edge) not in targets:
                raise ValueError(f"{owner} at {path} may not depend on {edge}")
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


def _location(text, rows):
    parts, outside = structure.parse(text)
    units = {f"product/{part.path}/": name for name, part in parts.items()}
    units.update({row.unit + "/": row.unit for row in rows.values() if row.unit})
    units.update({f"product/{path}/": path for path in outside})
    roots = sorted(units, key=len, reverse=True)
    return lambda file: next((units[path] for path in roots if file.startswith(path)), None)


def _renames(root, previous, before, current):
    raw = changeset.git(root, "diff", "--no-ext-diff", "--find-renames", "--diff-filter=R",
                        "--name-status", "-z", previous, "HEAD", "--", "product")
    if not raw:
        return {}
    origin = _location(structure.source(root, previous), before)
    target = _location(structure.source(root), current)
    entries = iter(raw.decode("utf-8").removesuffix("\0").split("\0"))
    return {old: (new, origin(old) == target(new)) for _, old, new in zip(entries, entries, entries, strict=True)}


def detached(root: Path):
    """Files under D-9 stay outside every Cargo target until the named part restores each test."""
    return {(root / path).resolve() for (key, _), row in departures.parse(structure.source(root)).items()
            if key == "D-9" and row.state == "live" for path in row.paths}


def check(root: Path, graph: dict[str, set[str]], args):
    def read(file):
        source = root / file
        if not source.is_file() or source.is_symlink():
            raise ValueError(f"Expected a regular file for {file}")
        return source.read_bytes()

    previous, _ = selection.candidate(root, args.event, args.base, args.head)
    if not previous:
        previous = args.base or "HEAD^1"

    parts, outside = structure.read(root)
    current = departures.parse(structure.source(root))
    before = departures.parse(structure.source(root, previous), base=True)
    tracked = subprocess.check_output(["git", "ls-files", "-z", "--", "product"], cwd=root)
    files = set(tracked.decode("utf-8").split("\0")) - {""}
    moved = _renames(root, previous, before, current) if any(row.whole - files for row in before.values()) else {}
    rows = departures.check(before, current, files, read=read, renames=moved)
    graph_check(parts, outside, graph, rows)
    for row in rows:
        for path in row.paths:
            if not (root / path).is_file() or (root / path).is_symlink():
                raise ValueError(f"Expected a regular file for {path}")
    for path in sorted(files):
        member = Path(path).parent.relative_to("product")
        if Path(path).name not in {"Cargo.toml", "package.json"} or member == Path("."):
            continue
        if member.as_posix() not in graph and not any(member.is_relative_to(d) for d in outside):
            raise ValueError(f"Unregistered build unit at {path}")
