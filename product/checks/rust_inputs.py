"""Keep compiled product source in its owning Cargo package."""
from __future__ import annotations

import json
from pathlib import Path
import re

from . import hygiene, order, selection, structure


def part(path: str) -> bool:
    return path == "app" or path.startswith("crates/")


def detached_files(product: Path):
    """A staged build can lack the project record. Sparse workspace builds pass the Git result explicitly."""
    root = product.resolve().parent
    return order.detached(root) if structure.checked_out(root) else frozenset()


def targets(product: Path, directory: Path, package: dict, *, detached=None):
    if not part(directory.relative_to(product).as_posix()):
        return
    if detached is None:
        detached = detached_files(product)
    for target in package["targets"]:
        source = Path(target["src_path"]).resolve()
        if source in detached:
            raise ValueError(f"{source}: detached test is a Cargo target")
        if source.suffix != ".rs" or not source.is_relative_to(directory):
            raise ValueError(f"{directory.name}: target outside its root")
        if "proc-macro" in target["kind"] or ("custom-build" in target["kind"] and directory != product / "app"):
            raise ValueError(f"{directory.name}: unsupported source generator")


def _next(node):
    token = node.next_sibling
    while token and token.type in {"block_comment", "line_comment"}:
        token = token.next_sibling
    return token


def _implicit_module(file, node, detached):
    # Why: Cargo can enable a module in a different feature set from the default build.
    name = node.child_by_field_name("name").text.decode().removeprefix("r#")
    parent = node.parent
    path = Path(name)
    while parent:
        if parent.type == "mod_item":
            path = parent.child_by_field_name("name").text.decode().removeprefix("r#") / path
        parent = parent.parent
    for directory in (file.parent, file.with_suffix("")):
        base = directory / path
        if base.with_suffix(".rs") in detached or base / "mod.rs" in detached:
            raise ValueError(f"{file}: detached test is a source module {name}")


def source_paths(product: Path, graph, file: Path, unit: str, *, detached=None):
    data = file.read_bytes()
    if detached is None:
        detached = detached_files(product)
    if not (detached and b"mod" in data) and not any(token in data for token in (b"path", b"include", b"$")):
        return
    root = hygiene.parse_source(str(file), data).root_node
    for node in hygiene._walk(root):
        if detached and node.type == "mod_item" and not node.child_by_field_name("body"):
            _implicit_module(file, node, detached)
        if node.type == "metavariable":
            token = _next(node)
            if token and token.type == "!":
                raise ValueError(f"{file}: indirect include! macro")
        if node.type == "token_tree" and node.text.startswith(b"[") and node.prev_sibling:
            if node.prev_sibling.type == "#" and any(n.type in {"metavariable", "token_repetition"}
                                                     for n in node.named_children):
                raise ValueError(f"{file}: indirect attribute path")
        if node.type != "identifier":
            continue
        word = node.text.removeprefix(b"r#")
        if word not in {b"path", b"include"}:
            continue
        token = _next(node)
        if word == b"include":
            if (node.parent.type in {"macro_invocation", "use_declaration", "use_as_clause", "use_list",
                                     "token_tree", "token_repetition"}
                    or token and token.type == "!"
                    or node.parent.type == "scoped_identifier" and node.parent.parent.type in
                    {"macro_invocation", "use_declaration", "use_as_clause", "use_list"}):
                raise ValueError(f"{file}: include! in a product part")
            continue
        if node.parent.type in {"token_tree", "token_repetition"} and token and token.type == "=":
            call = node.parent.parent
            if call.type != "macro_invocation" or call.child_by_field_name("macro").text not in {
                    b"format", b"format_args", b"write", b"writeln", b"print", b"println", b"eprint", b"eprintln",
                    b"panic", b"assert", b"assert_eq", b"assert_ne"}:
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
        if source in detached:
            raise ValueError(f"{file}: module path names a detached test {source}")
        if source.is_relative_to(product / unit):
            continue
        if source.is_relative_to(product / "reference"):
            continue
        if any(source.is_relative_to(product / dep / "tests/support") for dep in graph[unit]):
            continue
        raise ValueError(f"{file}: module path outside {unit}")


def sources(product: Path, graph, *, detached=None):
    product = product.resolve()
    if detached is None:
        detached = detached_files(product)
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
        source_paths(product, graph, file, unit, detached=detached)


def literal_data(file: Path):
    """File names a native test can read directly without depending on another package."""
    data = file.read_bytes()
    if b"include_" not in data:
        return
    root = hygiene.parse_source(str(file), data).root_node
    for node in hygiene._walk(root):
        if node.type != "identifier" or node.text not in {b"include_str", b"include_bytes"}:
            continue
        bang = _next(node)
        args = _next(bang) if bang and bang.type == "!" else None
        if args and args.type == "token_tree" and len(args.named_children) == 1:
            literal = re.fullmatch(rb'"([^"\\]+)"', args.named_children[0].text)
            if literal:
                yield (file.parent / literal[1].decode()).resolve()


def data_readers(root: Path, native, tracked, paths):
    """Select direct readers without changing the production graph or adding their dependents."""
    if not native or not paths:
        return set()
    changed = {(root / path).resolve() for path in paths}
    owners = sorted(native, key=len, reverse=True)
    found = set()
    for name in tracked:
        if not name.endswith(".rs"):
            continue
        owner = next((unit for unit in owners if name.startswith(f"product/{unit}/")), None)
        if owner is None or owner in found:
            continue
        file = root / name
        if not changed.isdisjoint(literal_data(file)):
            found.add(owner)
    return found


def _test_inputs(product, owner, graph, inputs):
    support = [product / dep / "tests/support" for dep in graph[owner.relative_to(product).as_posix()]]
    foreign = {p for p in inputs if not p.is_relative_to(owner)
               and (p.suffix == ".rs" or p.is_relative_to(product / "crates") or p.is_relative_to(product / "app"))
               and not p.is_relative_to(product / "reference") and not any(p.is_relative_to(s) for s in support)}
    if not foreign:
        return
    # Why: A retained test may read another crate's live source as data. Only literal reads in this target count.
    for file in inputs:
        if file.suffix != ".rs" or not file.is_relative_to(owner):
            continue
        foreign.difference_update(literal_data(file))
    if foreign:
        raise ValueError(f"{owner}: foreign compiler input in test {sorted(foreign)}")


def _dependencies(product, report):
    # Why: rustc emits one empty rule per input, including data, after the output rules.
    return [(product / line[:-1].replace("\\ ", " ")).resolve() for line in report.read_text().splitlines()
            if line.endswith(":") and not line.startswith("#")]


def feature_inputs(product: Path, target: Path, detached):
    """Inspect actual compiler inputs before executing a feature-enabled test or example."""
    if not detached:
        return
    names = {path.name.encode() for path in detached}
    for area in ("deps", "examples"):
        for report in (target / "debug" / area).glob("*.d"):
            data = report.read_bytes()
            if any(name in data for name in names):
                if seen := detached.intersection(_dependencies(product, report)):
                    raise ValueError(f"detached test reached the compiler: {sorted(seen)}")


def compiled(product: Path, target: Path, graph, output: bytes, *, detached=frozenset()):
    product = product.resolve()
    expected, tests, outputs = {}, {}, {}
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
            tests[Path(message["executable"]).with_suffix(".d").resolve()] = directory
        elif not {"custom-build", "example"}.intersection(message["target"]["kind"]):
            expected[Path(message["target"]["src_path"]).resolve()] = directory, message["package_id"]

    if {root for root, _ in expected.values()} != {product / unit for unit in graph if part(unit)}:
        raise ValueError("Incomplete product artifact inventory")
    seen = set()
    for report in (target / "debug/deps").glob("*.d"):
        inputs = _dependencies(product, report)
        if not inputs:
            continue
        if forbidden := detached.intersection(inputs):
            raise ValueError(f"detached test reached the compiler: {sorted(forbidden)}")
        if test_owner := tests.pop(report.resolve(), None):
            _test_inputs(product, test_owner, graph, inputs)
            continue
        entry = inputs[0]
        if entry not in expected:
            continue
        seen.add(entry)
        owner, package = expected[entry]
        for path in inputs:
            if path.is_relative_to(target):
                own_output = outputs.get(package) if owner == product / "app" else None
                if own_output and path.is_relative_to(own_output) and path.suffix != ".rs":
                    continue
            elif path.is_relative_to(owner):
                continue
            elif path.is_relative_to(product.parent) and not path.is_relative_to(product) and path.suffix != ".rs":
                continue
            raise ValueError(f"{entry}: foreign compiler input {path}")
    if tests or not expected or seen != expected.keys():
        missing = tests.keys() | (expected.keys() - seen)
        raise ValueError(f"Missing compiler inputs for product targets: {sorted(missing)}")
