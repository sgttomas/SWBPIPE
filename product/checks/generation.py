"""Reproduce a declared output tree from the product sources in a clean directory."""
from __future__ import annotations

import os
from pathlib import Path
import shutil
import subprocess
import tempfile

from . import model_projections, selection


def _files(directory: Path):
    """Enumerate regular files, rejecting links and surfacing directory read errors."""
    if directory.is_symlink() or not directory.is_dir():
        raise ValueError(f"Expected a directory at {directory}")
    for entry in directory.iterdir():
        if entry.is_symlink():
            raise ValueError(f"Unexpected symbolic link at {entry}")
        if entry.is_dir():
            yield from _files(entry)
        elif entry.is_file():
            yield entry
        else:
            raise ValueError(f"Expected a regular file at {entry}")


def _unlinked(root: Path, relative: Path) -> Path:
    path = root
    for part in relative.parts:
        path /= part
        if path.is_symlink():
            raise ValueError(f"Unexpected symbolic link at {path}")
    return path


def _stage(root: Path, source: Path, output: Path, expected: dict[Path, Path], inputs=()) -> None:
    # Why: A native generator can compile a declared fixture or schema from outside the product tree.
    data = tuple(name for name in inputs if name.startswith(("fixtures/", "schemas/"))
                 or name == "docs/THIRD_PARTY_NOTICES.md")
    roots = {"product", *(name.split("/", 1)[0] for name in data)}
    # Use the index for membership, current bytes for local edits. Leave the
    # old product, untracked inputs, build caches and previous outputs behind.
    if (root / ".git").exists():
        names = subprocess.check_output(["git", "ls-files", "-z", "--", *sorted(roots)], cwd=root)
        paths = {Path(os.fsdecode(name)) for name in names.split(b"\0") if name}
        # A prior build could otherwise hide an output missing from Git.
        tracked = {path for path in paths if path.is_relative_to(output)}
        changed = tracked ^ {output / name for name in expected}
        if changed:
            raise ValueError("Generated files differ between Git and checkout: " + ", ".join(map(str, sorted(changed))))
    else:
        paths = (path.relative_to(root) for name in roots for path in _files(root / name))
    # Why: Neither model projection can use the committed copy of the other one as its source.
    omitted = model_projections.FOLDERS if output in model_projections.FOLDERS else {output}
    for relative in sorted(paths):
        if relative.parts[0] != "product" and not any(p.fullmatch(relative.as_posix()) for p in selection.patterns(data)):
            continue
        if any(relative.is_relative_to(directory) for directory in omitted):
            continue
        path = _unlinked(root, relative)
        if not path.is_file():
            raise ValueError(f"Missing or invalid generator input {relative}")
        destination = source / relative
        destination.parent.mkdir(parents=True, exist_ok=True)
        shutil.copy(path, destination)


def _command(root: Path, argv: tuple[str, ...], fresh: Path) -> list[str]:
    if not argv or argv.count("{output}") != 1 or argv[0] == "{output}":
        raise ValueError("Generator requires one {output} argument")
    for index, arg in enumerate(argv):
        # An external interpreter can have an absolute path. Keep the
        # generator and its arguments relative to the disposable copy.
        path = Path(arg.split("=", 1)[-1] if arg.startswith("-") else arg)
        if ".." in path.parts or (path.is_absolute() and (index != 0 or path.resolve().is_relative_to(root))):
            raise ValueError(f"Expected a repository-relative generator path, got {arg!r}")
    return [str(fresh) if arg == "{output}" else arg for arg in argv]


def compare(root: Path, argv: tuple[str, ...], output: str, *, inputs=()) -> None:
    """Run a trusted generator with repository-relative inputs and compare every output."""
    folder = Path(output)
    if len(folder.parts) < 2 or folder.parts[0] != "product" or ".." in folder.parts:
        raise ValueError(f"Invalid generated directory {output!r}")
    expected = {}
    try:
        root = root.resolve()
        committed = _unlinked(root, folder)
        if committed.exists():
            expected = {path.relative_to(committed): path for path in _files(committed)}
        if Path(tempfile.gettempdir()).resolve().is_relative_to(root):
            raise ValueError("Generator needs a temporary directory outside the checkout")
        with tempfile.TemporaryDirectory() as temp:
            source = Path(temp).resolve() / "source"
            source.mkdir()
            _stage(root, source, folder, expected, inputs)
            fresh = source.parent / "output"
            fresh.mkdir()
            subprocess.run(_command(root, argv, fresh), cwd=source, check=True, env={
                **os.environ, "PWD": str(source), "GITHUB_WORKSPACE": str(source),
                "PYTHONDONTWRITEBYTECODE": "1", "PYTHONPATH": str(source),
                "CARGO_TARGET_DIR": str(source.parent / "target"),
            })
            actual = {path.relative_to(fresh): path for path in _files(fresh)}
            if not expected and not actual:
                raise ValueError("Generator produced no files")
            problems = []
            for name in sorted(expected.keys() | actual.keys()):
                if name not in expected:
                    problems.append(f"Missing generated file {folder / name}")
                elif name not in actual:
                    problems.append(f"Extra generated file {folder / name}")
                elif expected[name].read_bytes() != actual[name].read_bytes():
                    problems.append(f"Stale generated file {folder / name}")
    except (OSError, subprocess.CalledProcessError, ValueError) as error:
        held = ", ".join(str(folder / name) for name in sorted(expected)) or output
        raise ValueError(f"Cannot verify {held}: {error}") from error
    if problems:
        raise ValueError("\n".join(problems))
