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
        source = Path(target["src_path"]).resolve()
        if source.suffix != ".rs" or not source.is_relative_to(directory):
            raise ValueError(f"{directory.name}: target outside its root")
        if "proc-macro" in target["kind"] or ("custom-build" in target["kind"] and directory != product / "app"):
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
        if word not in {b"path", b"include"}:
            continue
        token = node.next_sibling
        while token and token.type in {"block_comment", "line_comment"}:
            token = token.next_sibling
        if word == b"include":
            if (node.parent.type in {"macro_invocation", "use_declaration", "use_as_clause", "use_list"}
                    or token and token.type == "!"
                    or node.parent.type == "scoped_identifier" and node.parent.parent.type in
                    {"macro_invocation", "use_declaration", "use_as_clause", "use_list"}):
                raise ValueError(f"{file}: include! in a product part")
            continue
        if node.parent.type == "token_tree" and token and token.type == "=":
            parent = node.parent
            while parent.type == "token_tree":
                parent = parent.parent
            if parent.type in {"attribute", "macro_rule"} or node.parent.parent.type == "token_tree":
                raise ValueError(f"{file}: indirect module path")
        if node.parent.type != "attribute":
            continue
        value = node.parent.child_by_field_name("value")
        literal = re.fullmatch(rb'"([^"\\]+)"', value.text) if value else None
        if not literal:
            raise ValueError(f"{file}: require a literal module path")
        attribute = node.parent.parent
        target = attribute.next_named_sibling
        while target and target.type in {"attribute_item", "line_comment", "block_comment"}:
            target = target.next_named_sibling
        source = (file.parent / literal[1].decode()).resolve()
        if (source.suffix != ".rs" or attribute.parent.type != "source_file" or not target
                or target.type != "mod_item" or target.child_by_field_name("body")):
            raise ValueError(f"{file}: require a file-level path to a Rust source module")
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
        if not name:
            continue
        file = product / name
        if file.is_symlink():
            raise ValueError(f"{name}: linked native input")
        if not name.endswith(".rs"):
            continue
        unit = "app" if name.startswith("app/") else "/".join(name.split("/")[:2])
        if unit not in graph or not file.resolve().is_relative_to(product / unit):
            raise ValueError(f"{name}: indirect or unowned source")
        source_paths(product, graph, file, unit)


def compiled(product: Path, target: Path, graph, output: bytes):
    product = product.resolve()
    expected, tests, outputs = {}, set(), {}
    target = target.resolve()
    for message in map(json.loads, output.splitlines()):
        if message["reason"] == "build-script-executed":
            outputs[message["package_id"]] = Path(message["out_dir"]).resolve()
        if message["reason"] != "compiler-artifact":
            continue
        directory = Path(message["manifest_path"]).resolve().parent
        if not directory.is_relative_to(product) or not part(directory.relative_to(product).as_posix()):
            continue
        if message["profile"]["test"]:
            tests.add(Path(message["executable"]).with_suffix(".d").resolve())
        elif not {"custom-build", "example"}.intersection(message["target"]["kind"]):
            expected[Path(message["target"]["src_path"]).resolve()] = directory, message["package_id"]

    if {root for root, _ in expected.values()} != {product / unit for unit in graph if part(unit)}:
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
        owner, package = expected[entry]
        for name in names:
            path = (product / name).resolve()
            if path.is_relative_to(target):
                own_output = outputs.get(package) if owner == product / "app" else None
                if own_output and path.is_relative_to(own_output) and path.suffix != ".rs":
                    continue
            elif path.is_relative_to(owner):
                continue
            elif path.is_relative_to(product.parent) and not path.is_relative_to(product) and path.suffix != ".rs":
                continue
            raise ValueError(f"{entry}: foreign compiler input {path}")
    if not expected or seen != expected.keys():
        raise ValueError(f"Missing compiler inputs for product targets: {sorted(expected.keys() - seen)}")
