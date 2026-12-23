"""Start only the programs, and link only the libraries, that a recorded build produced.

`record` hashes a finished build into a file beside its target directory. Python announces every
program start through one audit event, so the check below covers each caller without its help.

It stops historical replay from answering in the product's place. Remove it together
with that replay.
"""
from functools import lru_cache
import json
import os
from hashlib import sha256
from pathlib import Path
import shutil
import sys

from .expected.population import require

RELEASES = ("release", "historical/release")
ENTRIES = ("value", "typed", "openpipestress-runner")
SUFFIX = ".programs.json"
SHELLS = ("bash", "dash", "env", "sh", "zsh")
TOOLS = ("cargo", "git", "nm", "node", "rustc", "tar", "uname")
HEARD = "swbpipe.programs"

_building = set()
_outputs = {}
_strict = False
_heard = False


@lru_cache(maxsize=None)
def _hash(path, *_version):
    with open(path, "rb") as source:
        value = sha256()
        while block := source.read(1 << 20):
            value.update(block)
    return value.hexdigest()


def digest(path):
    """Read a file again whenever its inode, size or times change."""
    info = os.stat(path)
    return _hash(str(path), info.st_ino, info.st_size, info.st_mtime_ns, info.st_ctime_ns)


def _files(target):
    for release in RELEASES:
        for folder in (target / release, target / release / "deps"):
            for path in folder.iterdir() if folder.is_dir() else ():
                if path.is_file() and (path.suffix in (".rlib", ".dylib", ".so") or
                                       os.access(path, os.X_OK) and not path.suffix):
                    yield path.relative_to(target).as_posix(), path


def record(root, target):
    """Bind the finished build to its sources. A replay program must differ from the product's."""
    target = Path(os.path.realpath(target))
    files = {name: digest(path) for name, path in _files(target)}
    require(files, f"no programs in {target}")
    product, replay = ({files[f"{r}/{name}"] for name in ENTRIES if f"{r}/{name}" in files} for r in RELEASES)
    require(not product & replay, f"{target} replay and product programs are the same")
    with target.with_name(target.name + SUFFIX).open("x") as out:
        json.dump(dict(root=os.path.realpath(root), files=files), out)
    _building.difference_update((target, target / "historical"))


@lru_cache(maxsize=None)
def _load(path):
    return json.loads(Path(path).read_bytes())


def locate(path):
    """The recorded build holding this path, and its name there."""
    path = Path(os.path.realpath(path))
    for folder in path.parents[:-1]:
        source = folder.with_name(folder.name + SUFFIX)
        if source.is_file():
            return folder, path.relative_to(folder).as_posix(), _load(source)
    return None


def product(root, folder):
    """Require the ordinary release of these sources. From here on this process starts no unknown program."""
    enforce()
    found = locate(Path(folder) / ENTRIES[0])
    require(found and found[1] == "release/" + ENTRIES[0] and found[2]["root"] == os.path.realpath(root),
            f"{folder} is not the product build of {root}")


def check(path):
    """Require a recorded program or library, or one this process compiled, with its original bytes."""
    path = Path(os.path.realpath(path))
    if path in _outputs:
        # Why: The compiler announces its output before writing it. Pin the bytes at first use.
        _outputs[path] = _outputs[path] or digest(path)
        require(digest(path) == _outputs[path], f"{path} changed after it was compiled")
        return
    if found := locate(path):
        _, name, build = found
        require(build["files"].get(name) == digest(path), f"{path} is not the program recorded with its build")
        return
    require(not _strict or any(path.is_relative_to(t) for t in _building), f"{path} belongs to no recorded build")


def _libraries(folder):
    folder = Path(os.path.realpath(folder))
    present = {p for p in folder.iterdir() if p.suffix == ".rlib"}
    if found := locate(folder / "any"):
        target, _, build = found
        recorded = {target / name for name in build["files"] if name.endswith(".rlib")}
        require(present == {p for p in recorded if p.parent == folder}, f"{folder} has other libraries than its build")
    for path in present:
        check(path)


def _compiler(args, folder):
    for flag, value in zip(args, args[1:]):
        if flag == "-L":
            _libraries(folder / value.removeprefix("dependency="))
        elif flag == "--extern" and "=" in value:
            check(folder / value.partition("=")[2])
        elif flag == "-o":
            _outputs[Path(os.path.realpath(folder / value))] = None


def _start(program, args, folder):
    # Why: Some commands could start another program where this check never sees it.
    args = [os.fsdecode(a) for a in ([args] if isinstance(args, (str, bytes, os.PathLike)) else args)]
    program, folder = os.fsdecode(program), Path(os.fsdecode(folder or "."))
    name = os.path.basename(program)
    require(name not in SHELLS, f"{name} could start any program")
    if program == sys.executable:
        # Why: A new Python process does not have this check.
        for arg in args[1:]:
            require("/" not in arg or not locate(folder / arg), f"python was given a recorded build in {arg}")
    elif "/" in program and program != shutil.which(name):
        check(folder / program)
    else:
        require(not _strict or name in TOOLS, f"{name} is not a tool a comparison uses")
        if name == "rustc":
            _compiler(args, folder)
        elif name == "nm":
            check(folder / args[-1])
        elif name == "cargo" and "--target-dir" in args:
            _building.add(Path(os.path.realpath(folder / args[args.index("--target-dir") + 1])))


def _started(event, details):
    global _heard
    if event == "subprocess.Popen":
        _start(*details[:3])
    elif event == "os.posix_spawn":
        _start(*details[:2], None)
    elif event in ("os.exec", "os.system"):
        raise ValueError(f"{event} could start any program")
    elif event == HEARD:
        _heard = True


def enforce():
    """Start no unrecorded program in this process, and fail now if the check is not listening.

    Each comparison process calls this first. A spawned worker is a new interpreter.
    """
    global _strict, _heard
    _heard = False
    sys.audit(HEARD)
    require(_heard, "the program check is not installed")
    _strict = True


sys.addaudithook(_started)
