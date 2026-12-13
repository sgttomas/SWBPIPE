"""Resolve Rust module declarations that require a test build."""
from pathlib import PurePosixPath
import posixpath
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


def module_path(item, directory):
    """Return the literal path, None for ordinary lookup or False when lookup is uncertain."""
    result = None
    wrappers = list(attributes(item))
    if body := item.child_by_field_name("body"):
        wrappers.extend(child for child in body.named_children if child.type == "inner_attribute_item")
    for wrapper in wrappers:
        attr = next((n for n in wrapper.named_children if n.type == "attribute"), None)
        if not attr:
            return False
        key = attr.named_children[0].text.removeprefix(b"r#")
        if key == b"cfg_attr" and re.search(rb"\bpath\b", attr.text):
            return False
        if key != b"path":
            continue
        value = attr.child_by_field_name("value")
        if (result or not value or value.type not in {"string_literal", "raw_string_literal"}
                or len(value.named_children) != 1 or value.named_children[0].type != "string_content"):
            return False
        relative = value.named_children[0].text.decode()
        result = PurePosixPath(posixpath.normpath(directory / relative))
    return result


def module_macro(node):
    path = node.child_by_field_name("macro")
    name = (path.child_by_field_name("name") or path).text.removeprefix(b"r#")
    if name == b"include":
        return True
    item = node.parent if node.parent.type == "expression_statement" else node
    parent = item.parent
    if parent.type != "source_file" and not (parent.type == "declaration_list" and parent.parent.type == "mod_item"):
        return False
    # Why: Local macro bodies and invocation tokens are examined separately for module declarations.
    if path.type == "identifier":
        previous = item.prev_named_sibling
        while previous:
            if previous.type == "macro_definition" and previous.child_by_field_name("name").text == name:
                return False
            previous = previous.prev_named_sibling
        if name == b"thread_local":
            tokens = next(n for n in node.named_children if n.type == "token_tree")
            return not any(child.type == "static" for child in tokens.children)
    return True


def indirect_modules(tree):
    nodes = [tree.root_node]
    while nodes:
        node = nodes.pop()
        if node.type in {"mod_item", "function_item", "macro_invocation", "expression_statement"} and rust_test(node):
            continue
        if (node.type == "inner_attribute_item" and node.parent.type == "source_file"
                and re.search(rb"\bpath\b", node.text)):
            return True
        if node.type == "mod_item" and node.parent.type not in {"source_file", "declaration_list"}:
            return True
        if node.type == "use_declaration" and re.search(rb"\b(?:include|thread_local)\b", node.text):
            return True
        if node.type == "token_tree" and any(
                c.type == "mod" or c.type == "identifier" and c.text.removeprefix(b"r#") == b"include"
                for c in node.children):
            return True
        if node.type == "macro_invocation" and module_macro(node):
            return True
        nodes.extend(node.named_children)
    return False


def test_modules(root, head, unit):
    directory = PurePosixPath("product") / unit
    tree = changeset.git(root, "ls-tree", "-rz", head, "--", str(directory))
    files = {}
    for entry in tree.split(b"\0"):
        if entry:
            header, name = entry.decode().split("\t", 1)
            if header.split()[0] not in {"100644", "100755"}:
                return set()
            if name.endswith((".rs", "/Cargo.toml")):
                files[PurePosixPath(name)] = header.split()[2]
    blobs = changeset._blobs(root, set(files.values()))
    manifest = tomllib.loads(blobs[files[directory / "Cargo.toml"]].decode())
    targets = {directory / "src/lib.rs", directory / "src/main.rs", directory / "build.rs"}
    build = manifest.get("package", {}).get("build")
    declared = [entry["path"] for entry in [manifest.get("lib", {}), *manifest.get("bin", [])]
                if "path" in entry]
    if isinstance(build, str):
        declared.append(build)
    for path in declared:
        target = PurePosixPath(posixpath.normpath(directory / path))
        if target not in files:
            return set()
        targets.add(target)
    targets.update(path for path in files if path.parent == directory / "src/bin" or
                   path.parent.parent == directory / "src/bin" and path.name == "main.rs")
    pending = [(file, file.parent, False) for file in targets if file in files]
    seen = set()
    while pending:
        file, module_dir, testing = pending.pop()
        if (file, module_dir, testing) in seen:
            continue
        seen.add((file, module_dir, testing))
        tree = parse_source(str(file), blobs[files[file]])
        if not testing and indirect_modules(tree):
            return set()
        scopes = [(tree.root_node, file.parent, module_dir, testing or rust_test(tree.root_node))]
        while scopes:
            parent, path_dir, module_dir, test_only = scopes.pop()
            for item in parent.named_children:
                if item.type != "mod_item":
                    continue
                name = item.child_by_field_name("name").text.decode().removeprefix("r#")
                test = test_only or rust_test(item)
                explicit = module_path(item, path_dir)
                if explicit is False:
                    return set()
                if block := item.child_by_field_name("body"):
                    child = explicit or module_dir / name
                    scopes.append((block, child, child, test))
                    continue
                # Why: An explicit path roots child modules beside that file, independent of its stem.
                if explicit is not None:
                    if explicit in files:
                        pending.append((explicit, explicit.parent, test))
                    elif not test:
                        return set()
                else:
                    children = [p for p in (module_dir / f"{name}.rs", module_dir / name / "mod.rs")
                                if p in files]
                    if not test and len(children) != 1:
                        return set()
                    pending.extend((other, module_dir / name, test) for other in children)
    shipped = {file for file, _, test in seen if not test}
    return {str(file) for file, _, test in seen if test and file not in shipped}
