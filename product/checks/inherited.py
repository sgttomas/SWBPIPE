"""Admit an ignored Rust test only as an exclusion carried unchanged from the historical baseline."""
from __future__ import annotations

import argparse
import json
from pathlib import Path, PurePosixPath
import re
import sys
import tomllib

from . import changeset, structure
from .lineage import BASELINE

REGISTRY = "checks/inherited-ignored.json"
FIELDS = {"package", "target", "test", "file", "from", "reason"}
_ATTRIBUTE = re.compile(r'#\[ignore\s*=\s*"([^"\\]+)"\]')


def _object(pairs):
    result = dict(pairs)
    if len(result) != len(pairs):
        raise ValueError("duplicate inherited ignored field")
    return result


def parse(text: str) -> list[dict[str, str]]:
    data = json.loads(text, object_pairs_hook=_object)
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


def entries(product: Path) -> list[dict[str, str]]:
    """The registry held by the product tree under test, never one from another checkout. Without one, none."""
    path = product / REGISTRY
    return parse(path.read_text(encoding="utf-8")) if path.is_file() else []


def admitted(argv: list[str], product: Path) -> dict[tuple[str, str], str]:
    """The exclusions a Cargo command over this product tree owes, keyed by harness source and libtest name.

    Only a moved declaration present in the tree counts; one still awaiting its move admits nothing. A command
    that names its test targets owes only theirs.
    """
    name = package(argv)
    targets = {f"tests/{value}.rs" for flag, value in zip(argv, argv[1:]) if flag == "--test"}
    return {(entry["target"], entry["test"]): entry["reason"] for entry in entries(product)
            if entry["package"] == name and (product.parent / entry["file"]).is_file()
            and (not targets or entry["target"] in targets)}


def package(argv: list[str]) -> str | None:
    if argv.count("-p") == 1 and argv.index("-p") + 1 < len(argv):
        return argv[argv.index("-p") + 1]
    return None


class _Tree:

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

    def read(self, *names: str) -> list[bytes]:
        missing = {self.ids[name] for name in names if name in self.ids} - self.cache.keys()
        self.cache.update(changeset._blobs(self.root, missing))
        return [self.cache[self.ids[name]] for name in names]

    def text(self, name: str) -> str:
        return self.read(name)[0].decode("utf-8")


def _manifest(tree: _Tree, file: str) -> tuple[str, str]:
    for parent in PurePosixPath(file).parents:
        manifest = f"{parent}/Cargo.toml"
        if manifest in tree.ids:
            return tomllib.loads(tree.text(manifest))["package"]["name"], str(parent)
    raise ValueError(f"{file}: no Cargo package")


def _site(text: str, file: str, test: str, reason: str) -> tuple[int, tuple[str, str, str]]:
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
    return at + 1, (before, attribute, after)


def _relative(file: str, directory: str) -> str:
    return str(PurePosixPath(file).relative_to(directory))


def _harness(relative: str, target: str, test: str) -> None:
    modules = test.split("::")[:-1]
    if target == "src/lib.rs":
        # Why: A test can sit in a module written inside its file, so any leading part of the path may name the file.
        stems = ["/".join(["src", *modules[:count]]) for count in range(1, len(modules) + 1)]
        expected = {"src/lib.rs"} if not modules else {stem + end for stem in stems for end in (".rs", "/mod.rs")}
    elif re.fullmatch(r"tests/[A-Za-z0-9_\-]+\.rs", target):
        expected = {target} if not modules else set()
    else:
        expected = set()
    if relative not in expected:
        raise ValueError(f"{relative}: does not hold {test} in harness {target}")


def _full_name(tree: _Tree, file: str, relative: str, line: int, test: str) -> None:
    from . import hygiene

    # Why: Two tests can share a short name, so the file's module path and the modules around the attribute both count.
    path = list(PurePosixPath(relative).with_suffix("").parts)
    modules = [] if path[0] == "tests" or path == ["src", "lib"] else path[1:-1] if path[-1] == "mod" else path[1:]
    nodes = hygiene._walk(hygiene.parse_source(file, tree.read(file)[0]).root_node)
    node = next((n for n in nodes if n.type == "attribute_item" and n.start_point.row + 1 == line), None)
    if node is None:
        raise ValueError(f"{file}:{line}: registered attribute is not a Rust ignore attribute")
    inside = []
    while node := node.parent:
        if node.type == "mod_item":
            inside.insert(0, hygiene._text(node.child_by_field_name("name")).removeprefix("r#"))
    name = "::".join([*modules, *inside, test.rsplit("::", 1)[-1]])
    if name != test:
        raise ValueError(f"{file}: declares {name}, not the registered {test}")


def _built(parts, file: str) -> bool:
    units = [part for part in parts.values() if file.startswith(f"product/{part.path}/")]
    if len(units) != 1:
        raise ValueError(f"{file}: not in one product unit")
    return not units[0].planned


def ignores(file: str, data: bytes) -> list[tuple[int, str, str | None]]:
    """Every ignore attribute the Rust grammar finds, with its line, path and literal reason, in any spelling."""
    from . import hygiene

    found = []
    for node in hygiene._walk(hygiene.parse_source(file, data).root_node):
        if hygiene._attribute(node):
            for item, name, args in hygiene._rust_attributes(node):
                if name.split("::")[-1] == "ignore":
                    reason = None
                    if args is not None and args.type == "string_literal":
                        reason = hygiene._text(args)[1:-1]
                    found.append((item.start_point.row + 1, name, reason))
    return found


def check(root: Path, head: str = "HEAD", baseline: str = BASELINE,
          registry: list[dict[str, str]] | None = None) -> int:
    """Each registered test keeps its baseline declaration: at its original source until its unit is built,
    then in its moved harness. No other ignore attribute is admitted in the product."""
    current = _Tree(root, head)
    if registry is None:
        location = f"product/{REGISTRY}"
        registry = parse(current.text(location)) if location in current.ids else []
    original = _Tree(root, baseline) if registry else None
    parts, _ = structure.parse(structure.source(root, head)) if registry else ({}, set())
    sites = {}
    for entry in registry:
        file, source = entry["file"], entry["from"]
        if source not in original.ids:
            raise ValueError(f"{source}: absent at {baseline[:10]}")
        _, before = _manifest(original, source)
        first, declared = _site(original.text(source), source, entry["test"], entry["reason"])
        if file not in current.ids:
            if not file.startswith("product/") or _built(parts, file):
                raise ValueError(f"{file}: missing from its built unit")
            # Why: Until the move lands, the exclusion stays exactly where the baseline declared it.
            if source not in current.ids:
                raise ValueError(f"{source}: removed before its unit is built")
            line, kept = _site(current.text(source), source, entry["test"], entry["reason"])
            if kept != declared:
                raise ValueError(f"{source}: {entry['test']} differs from its baseline declaration")
            _full_name(original, source, _relative(source, before), first, entry["test"])
            _full_name(current, source, _relative(source, before), line, entry["test"])
            continue
        name, directory = _manifest(current, file)
        if name != entry["package"] or not file.startswith("product/"):
            raise ValueError(f"{file}: not in package {entry['package']}")
        relative = _relative(file, directory)
        _harness(relative, entry["target"], entry["test"])
        if _relative(source, before) != relative:
            raise ValueError(f"{file}: harness source differs from {source}")
        line, moved = _site(current.text(file), file, entry["test"], entry["reason"])
        if moved != declared:
            raise ValueError(f"{file}: {entry['test']} differs from its baseline declaration")
        _full_name(original, source, relative, first, entry["test"])
        _full_name(current, file, relative, line, entry["test"])
        sites[file, line] = entry["reason"]
    seen = set()
    sources = sorted(name for name in current.ids if name.startswith("product/") and name.endswith(".rs"))
    for file, data in zip(sources, current.read(*sources)):
        for line, name, reason in ignores(file, data):
            if name != "ignore" or (file, line) not in sites or sites[file, line] != reason or (file, line) in seen:
                raise ValueError(f"{file}:{line}: unregistered ignore attribute")
            seen.add((file, line))
    if missing := sorted(sites.keys() - seen):
        raise ValueError(f"{missing[0][0]}:{missing[0][1]}: registered attribute is not a Rust ignore attribute")
    return len(registry)


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--head", default="HEAD")
    args = parser.parse_args()
    try:
        count = check(Path(__file__).resolve().parents[2], args.head)
    except (OSError, ValueError, KeyError) as error:
        print(f"inherited test exclusions: {error}", file=sys.stderr)
        return 1
    print(f"inherited test exclusions: {count} registered, no other ignore attribute")
    return 0


if __name__ == "__main__":
    sys.exit(main())
