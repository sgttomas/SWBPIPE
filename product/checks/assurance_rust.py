"""Resolve Rust module declarations that require a test build."""
from pathlib import PurePosixPath
import re
import tomllib

from . import changeset
from .hygiene import parse_source


COMMENTS = {"line_comment", "block_comment"}


def attributes(node):
    item = node.prev_named_sibling
    while item and item.type in COMMENTS | {"attribute_item"}:
        if item.type == "attribute_item":
            yield item
        item = item.prev_named_sibling


def predicate(tokens):
    if len(tokens) == 1 and tokens[0].text == b"test":
        return False
    if len(tokens) != 2 or tokens[1].type != "token_tree":
        return None
    terms = [[]]
    for child in tokens[1].children[1:-1]:
        if child.type == ",":
            terms.append([])
        elif child.type not in COMMENTS:
            terms[-1].append(child)
    values = [predicate(term) for term in terms if term]
    op = tokens[0].text
    if op == b"not" and len(values) == 1 and values[0] is not None:
        return not values[0]
    if op == b"all" and values:
        return False if False in values else None if None in values else True
    if op == b"any" and values:
        return True if True in values else None if None in values else False
    return None


def test_attribute(item):
    attr = next((n for n in item.named_children if n.type == "attribute"), None)
    if not attr:
        return False
    parts = [c for c in attr.named_children if c.type not in COMMENTS]
    if len(parts) == 1 and parts[0].text == b"test":
        return True
    if len(parts) != 2 or parts[0].text != b"cfg" or parts[1].type != "token_tree":
        return False
    return predicate([c for c in parts[1].named_children if c.type not in COMMENTS]) is False


def rust_test(node):
    if node.type == "source_file":
        return any(test_attribute(item) for item in node.named_children if item.type == "inner_attribute_item")
    return any(test_attribute(item) for item in attributes(node))


def test_modules(root, head, unit):
    directory = PurePosixPath("product") / unit
    tree = changeset.git(root, "ls-tree", "-rz", head, "--", str(directory))
    files = {}
    for entry in tree.split(b"\0"):
        if entry:
            header, name = entry.decode().split("\t", 1)
            if name.endswith((".rs", "/Cargo.toml")):
                files[PurePosixPath(name)] = header.split()[2]
    blobs = changeset._blobs(root, set(files.values()))
    manifest = tomllib.loads(blobs[files[directory / "Cargo.toml"]].decode())
    targets = {directory / "src/lib.rs", directory / "src/main.rs", directory / "build.rs"}
    targets.update(directory / entry["path"] for entry in [manifest.get("lib", {}), *manifest.get("bin", [])]
                   if "path" in entry)
    targets.update(path for path in files if path.parent == directory / "src/bin" or
                   path.parent.parent == directory / "src/bin" and path.name == "main.rs")
    pending = [(file, False) for file in targets if file in files]
    seen = set()
    while pending:
        file, testing = pending.pop()
        if (file, testing) in seen:
            continue
        seen.add((file, testing))
        tree = parse_source(str(file), blobs[files[file]])
        base = file.parent if file in targets or file.name == "mod.rs" else file.with_suffix("")
        scopes = [(tree.root_node, base, testing or rust_test(tree.root_node))]
        while scopes:
            parent, base, test_only = scopes.pop()
            for item in parent.named_children:
                if item.type != "mod_item":
                    continue
                name = item.child_by_field_name("name").text.decode().removeprefix("r#")
                test = test_only or rust_test(item)
                if block := item.child_by_field_name("body"):
                    scopes.append((block, base / name, test))
                    continue
                candidates = [base / f"{name}.rs", base / name / "mod.rs"]
                for attr in attributes(item):
                    match = re.fullmatch(rb'#\[\s*path\s*=\s*"([^"]+)"\s*\]', attr.text)
                    if match:
                        candidates = [file.parent / match[1].decode()]
                pending.extend((other, test) for other in candidates if other in files)
    return {str(file) for file, test in seen if test and (file, False) not in seen}
