"""Keep compiled product source in its owning Cargo package."""
from __future__ import annotations

import json
from pathlib import Path
import re

from . import hygiene, selection


def part(path: str) -> bool:
    return path == "app" or path.startswith("crates/")


def targets(product: Path, directory: Path, package: dict):
    if not part(directory.relative_to(product).as_posix()):
        return
    for target in package["targets"]:
        if not Path(target["src_path"]).resolve().is_relative_to(directory):
            raise ValueError(f"{directory.name}: target outside its root")
        if directory != product / "app" and {"custom-build", "proc-macro"}.intersection(target["kind"]):
            raise ValueError(f"{directory.name}: unsupported source generator")


def source_paths(product: Path, graph, file: Path, unit: str):
    data = file.read_bytes()
    if b"path" not in data and b"include" not in data:
        return
    root = hygiene.parse_source(str(file), data).root_node
    for node in hygiene._walk(root):
        if node.type != "identifier":
            continue
        word = node.text.removeprefix(b"r#")
        if word == b"include" and (node.parent.type in {"macro_invocation", "use_declaration", "use_as_clause", "use_list"}
                                  or node.next_sibling and node.next_sibling.type == "!"
                                  or node.parent.type == "scoped_identifier" and node.parent.parent.type in
                                  {"macro_invocation", "use_declaration", "use_as_clause"}):
            raise ValueError(f"{file}: include! in a product part")
        if word != b"path" or not node.next_sibling or node.next_sibling.type != "=":
            continue
        if node.parent.type == "token_tree":
            raise ValueError(f"{file}: indirect module path")
        if node.parent.type != "attribute":
            continue
        value = node.parent.child_by_field_name("value")
        literal = re.fullmatch(rb'"([^"\\]+)"', value.text) if value else None
        if not literal:
            raise ValueError(f"{file}: require a literal module path")
        source = (file.parent / literal[1].decode()).resolve()
        if source.is_relative_to(product / unit):
            continue
        if source.is_relative_to(product / "reference"):
            continue
        if any(source.is_relative_to(product / dep / "tests/support") for dep in graph[unit]):
            continue
        raise ValueError(f"{file}: module path outside {unit}")


def sources(product: Path, graph):
    product = product.resolve()
    roots = [path for path in graph if part(path)]
    for name in selection.git(product, "ls-files", "-z", "--", *roots).split("\0"):
        if not name.endswith(".rs"):
            continue
        file = product / name
        unit = "app" if name.startswith("app/") else "/".join(name.split("/")[:2])
        if unit not in graph or file.is_symlink() or not file.resolve().is_relative_to(product / unit):
            raise ValueError(f"{name}: indirect or unowned source")
        source_paths(product, graph, file, unit)


def compiled(product: Path, target: Path, graph, output: bytes):
    product = product.resolve()
    expected, tests = {}, set()
    for message in map(json.loads, output.splitlines()):
        if message["reason"] != "compiler-artifact":
            continue
        directory = Path(message["manifest_path"]).resolve().parent
        if not directory.is_relative_to(product) or not part(directory.relative_to(product).as_posix()):
            continue
        if message["profile"]["test"]:
            tests.add(Path(message["executable"]).with_suffix(".d").resolve())
        elif not {"custom-build", "example"}.intersection(message["target"]["kind"]):
            expected[Path(message["target"]["src_path"]).resolve()] = directory

    if set(expected.values()) != {product / unit for unit in graph if part(unit)}:
        raise ValueError("Incomplete product artifact inventory")
    seen = set()
    for report in (target / "debug/deps").glob("*.d"):
        if report.resolve() in tests:
            continue
        # Why: rustc emits one empty rule per input, including data, after the output rules.
        names = [line[:-1].replace("\\ ", " ") for line in report.read_text().splitlines()
                 if line.endswith(":") and not line.startswith("#")]
        if not names:
            continue
        entry = (product / names[0]).resolve()
        if entry not in expected:
            continue
        seen.add(entry)
        for name in names:
            path = (product / name).resolve()
            if path.is_relative_to(expected[entry]):
                continue
            if path.is_relative_to(product) or not path.is_relative_to(product.parent) or path.suffix == ".rs":
                raise ValueError(f"{entry}: foreign compiler input {path}")
    if not expected or seen != expected.keys():
        raise ValueError(f"Missing compiler inputs for product targets: {sorted(expected.keys() - seen)}")
