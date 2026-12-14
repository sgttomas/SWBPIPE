"""Admit an ignored Rust test only as an exclusion carried unchanged from the historical baseline."""
from __future__ import annotations

import json
from pathlib import Path, PurePosixPath
import re
import tomllib

from . import changeset, structure
from .lineage import BASELINE

REGISTRY = Path(__file__).with_name("inherited-ignored.json")
FIELDS = {"package", "target", "test", "file", "from", "reason"}
_ATTRIBUTE = re.compile(r'#\[ignore\s*=\s*"([^"\\]+)"\]')
# Why: Any spelling of an ignore attribute, including a conditional one, must be a registered exclusion.
_ANY = re.compile(r"^[ \t]*#!?\[\s*(?:ignore\b|cfg_attr\s*\([^\]]*\bignore\b)", re.MULTILINE)


def _object(pairs):
    result = dict(pairs)
    if len(result) != len(pairs):
        raise ValueError("duplicate inherited ignored field")
    return result


def entries(path: Path | None = None) -> list[dict[str, str]]:
    data = json.loads((path or REGISTRY).read_text(encoding="utf-8"), object_pairs_hook=_object)
    if not isinstance(data, list):
        raise ValueError("inherited ignored tests must be a list")
    seen = set()
    for entry in data:
        if (not isinstance(entry, dict) or set(entry) != FIELDS
                or any(type(value) is not str or not value or value != value.strip() for value in entry.values())):
            raise ValueError(f"malformed inherited ignored test: {entry!r}"[:200])
        key = entry["package"], entry["target"], entry["test"]
        if key in seen:
            raise ValueError(f"duplicate inherited ignored test {key}")
        seen.add(key)
    return data


def admitted(argv: list[str], product: Path, path: Path | None = None) -> dict[tuple[str, str], str]:
    """The exclusions a Cargo command over this product tree owes, keyed by harness source and libtest name.

    Only a moved declaration present in the tree counts; one still awaiting its move admits nothing.
    """
    name = package(argv)
    return {(entry["target"], entry["test"]): entry["reason"] for entry in entries(path)
            if entry["package"] == name and (product.parent / entry["file"]).is_file()}


def package(argv: list[str]) -> str | None:
    if argv.count("-p") == 1 and argv.index("-p") + 1 < len(argv):
        return argv[argv.index("-p") + 1]
    return None


class _Tree:
    """Read a revision's regular files by path, batching blob reads."""

    def __init__(self, root: Path, revision: str, *paths: str):
        self.root = root
        self.ids = {}
        listing = changeset.git(root, "ls-tree", "-r", "--full-tree", "-z", revision, "--", *paths)
        for record in listing.split(b"\0"):
            if record:
                header, name = record.decode("utf-8").split("\t", 1)
                mode, kind, oid = header.split()
                if kind == "blob" and mode in {"100644", "100755"}:
                    self.ids[name] = oid
        self.cache = {}

    def read(self, *names: str) -> list[str]:
        missing = {self.ids[name] for name in names if name in self.ids} - self.cache.keys()
        self.cache.update(changeset._blobs(self.root, missing))
        return [self.cache[self.ids[name]].decode("utf-8") for name in names]


def _manifest(tree: _Tree, file: str) -> tuple[str, str]:
    for parent in PurePosixPath(file).parents:
        manifest = f"{parent}/Cargo.toml"
        if manifest in tree.ids:
            return tomllib.loads(tree.read(manifest)[0])["package"]["name"], str(parent)
    raise ValueError(f"{file}: no Cargo package")


def _site(text: str, file: str, test: str, reason: str) -> tuple[str, str, str]:
    lines = text.splitlines()
    found = [i for i, line in enumerate(lines)
             if (match := _ATTRIBUTE.fullmatch(line.strip())) and match[1] == reason]
    if len(found) != 1 or not 0 < found[0] < len(lines) - 1:
        raise ValueError(f"{file}: expected one ignore attribute with the registered reason for {test}")
    at = found[0]
    leaf = test.rsplit("::", 1)[-1]
    before, attribute, after = lines[at - 1], lines[at], lines[at + 1]
    if before.strip() != "#[test]" or not re.match(rf"(?:pub\s+)?fn {re.escape(leaf)}\(", after.strip()):
        raise ValueError(f"{file}: the registered attribute does not mark test {leaf}")
    return before, attribute, after


def _relative(file: str, directory: str) -> str:
    return str(PurePosixPath(file).relative_to(directory))


def _harness(relative: str, target: str, test: str) -> None:
    modules = test.split("::")[:-1]
    if target == "src/lib.rs":
        stem = "/".join(["src", *modules])
        expected = {"src/lib.rs"} if not modules else {stem + ".rs", stem + "/mod.rs"}
    elif re.fullmatch(r"tests/[A-Za-z0-9_\-]+\.rs", target):
        expected = {target} if not modules else set()
    else:
        expected = set()
    if relative not in expected:
        raise ValueError(f"{relative}: does not hold {test} in harness {target}")


def _unit(parts, file: str) -> bool:
    """Whether the unit holding a moved source is built; a planned unit has not received it yet."""
    units = [part for part in parts.values() if file.startswith(f"product/{part.path}/")]
    if len(units) != 1:
        raise ValueError(f"{file}: not in one product unit")
    return not units[0].planned


def check(root: Path, registry: list[dict[str, str]] | None = None, head: str = "HEAD",
          baseline: str = BASELINE) -> int:
    """Each registered test keeps its baseline declaration: at its original source until its unit is built,
    then in its moved harness. No other ignore attribute is admitted in the product."""
    registry = entries() if registry is None else registry
    current = _Tree(root, head)
    original = _Tree(root, baseline) if registry else None
    parts, _ = structure.parse(structure.source(root, head)) if registry else ({}, set())
    sites = set()
    for entry in registry:
        file, source = entry["file"], entry["from"]
        if source not in original.ids:
            raise ValueError(f"{source}: absent at {baseline[:10]}")
        _, before = _manifest(original, source)
        declared = _site(original.read(source)[0], source, entry["test"], entry["reason"])
        if file not in current.ids:
            if not file.startswith("product/") or _unit(parts, file):
                raise ValueError(f"{file}: missing from its built unit")
            # Why: Until the move lands, the exclusion stays exactly where the baseline declared it.
            if source in current.ids and _site(current.read(source)[0], source, entry["test"],
                                               entry["reason"]) != declared:
                raise ValueError(f"{source}: {entry['test']} differs from its baseline declaration")
            continue
        name, directory = _manifest(current, file)
        if name != entry["package"] or not file.startswith("product/"):
            raise ValueError(f"{file}: not in package {entry['package']}")
        relative = _relative(file, directory)
        _harness(relative, entry["target"], entry["test"])
        if _relative(source, before) != relative:
            raise ValueError(f"{file}: harness source differs from {source}")
        moved = _site(current.read(file)[0], file, entry["test"], entry["reason"])
        if moved != declared:
            raise ValueError(f"{file}: {entry['test']} differs from its baseline declaration")
        sites.add((file, moved[1].strip()))
    sources = sorted(name for name in current.ids if name.startswith("product/") and name.endswith(".rs"))
    for file, text in zip(sources, current.read(*sources)):
        for match in _ANY.finditer(text):
            line = text[text.rfind("\n", 0, match.start()) + 1:].split("\n", 1)[0].strip()
            if (file, line) not in sites:
                raise ValueError(f"{file}: unregistered ignore attribute {line[:120]}")
    return len(registry)


if __name__ == "__main__":
    print(f"{check(Path(__file__).resolve().parents[2])} inherited ignored tests")
