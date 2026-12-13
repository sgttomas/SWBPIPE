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


def test_attribute(item, *, function=False):
    attr = next((n for n in item.named_children if n.type == "attribute"), None)
    if not attr:
        return False
    parts = [c for c in attr.named_children if c.type not in COMMENTS]
    if function and len(parts) == 1 and parts[0].text == b"test":
        return True
    if len(parts) != 2 or parts[0].text != b"cfg" or parts[1].type != "token_tree":
        return False
    return predicate([c for c in parts[1].named_children if c.type not in COMMENTS]) is False


def rust_test(node):
    if node.type == "source_file":
        return any(test_attribute(item) for item in node.named_children if item.type == "inner_attribute_item")
    return any(test_attribute(item, function=node.type == "function_item") for item in attributes(node))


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


STANDARD = set(b"""assert assert_eq assert_ne cfg concat debug_assert debug_assert_eq debug_assert_ne
env format format_args include_bytes include_str matches panic println thread_local unreachable
vec write writeln""".split())
DERIVES = set(b"Clone Copy Debug Default Eq Hash Ord PartialEq PartialOrd".split())
ATTRIBUTES = set(b"""allow cfg default deny doc forbid inline must_use non_exhaustive path
repr test warn""".split())
PROTECTED = STANDARD | DERIVES | ATTRIBUTES | {
    b"include", b"serde", b"serde_json", b"json", b"Serialize", b"Deserialize", b"std",
}


def registry_macros(manifest, lock):
    """Only recognize the ordinary registry dependencies, never a same-named local crate."""
    result = set()
    for name in ("serde", "serde_json"):
        dep = manifest.get("dependencies", {}).get(name)
        if not (isinstance(dep, str) or isinstance(dep, dict) and "version" in dep
                and set(dep) <= {"version", "features", "default-features"}):
            continue
        required = {name}
        if name == "serde":
            required.add("serde_derive")
        packages = [p for p in lock.get("package", []) if p["name"] in required]
        if ({p["name"] for p in packages} == required
                and all(p.get("source") == "registry+https://github.com/rust-lang/crates.io-index"
                        for p in packages)):
            result.add(name.encode())
    return result


def shadows_macro(node, registry, siblings):
    path = node.child_by_field_name("argument").text
    names = set(re.findall(rb"\w+", path))
    if b"*" in path:
        if path in {b"super::*", b"crate::*"}:
            return False
        sibling = re.fullmatch(rb"super::(\w+)::\*", path)
        return not sibling or sibling[1] not in siblings
    if not names & PROTECTED:
        return False
    if b"as" in names:
        return True
    if path.startswith(b"std::"):
        return bool((names & PROTECTED) - {b"std", b"Hash"})
    for source in registry:
        if path.startswith(source + b"::"):
            allowed = {b"Serialize", b"Deserialize"} if source == b"serde" else {b"json"}
            return bool((names & PROTECTED) - allowed - {source})
    return True


def unknown_attribute(node, registry):
    key = node.named_children[0].text.removeprefix(b"r#")
    args = node.child_by_field_name("arguments")
    if key == b"derive" and args:
        known = DERIVES | ({b"Serialize", b"Deserialize"} if b"serde" in registry else set())
        return any(c.type not in COMMENTS | {","} and c.text not in known for c in args.children[1:-1])
    if key == b"cfg_attr" and args:
        parts = [c.text for c in args.children[1:-1] if c.type not in COMMENTS | {"token_tree", ","}]
        return len(parts) != 2 or parts[1] not in {b"allow", b"warn", b"deny", b"forbid"}
    if key == b"path" and node.parent.type == "inner_attribute_item" and node.parent.parent.type == "source_file":
        return True
    return key not in ATTRIBUTES and not (key == b"serde" and b"serde" in registry)


def known_macro(path, registry):
    return (path in STANDARD or b"serde_json" in registry and path in {b"json", b"serde_json::json"}
            or b"serde" in registry and path == b"serde::forward_to_deserialize_any")


def indirect_tokens(node, registry):
    tokens = [c for c in node.children if c.type not in COMMENTS]
    for i, token in enumerate(tokens):
        if token.type in {"mod", "use", "#"} or token.text in {b"include", b"r#include"}:
            return True
        if token.type == "!" and tokens[i - 1].type in {"identifier", "metavariable"}:
            start = i - 1
            while start >= 2 and tokens[start - 1].type == "::":
                start -= 2
            path = b"".join(c.text for c in tokens[start:i])
            if not known_macro(path, registry):
                return True
    return False


def unknown_invocation(node, registry):
    path = node.child_by_field_name("macro")
    if known_macro(path.text, registry):
        return False
    if path.type != "identifier":
        return True
    # Why: A conditional definition can leave the name bound to a supplier macro.
    scope = node
    while scope:
        previous = scope.prev_named_sibling
        while previous:
            if (previous.type == "macro_definition"
                    and previous.child_by_field_name("name").text == path.text):
                return any(attributes(previous))
            previous = previous.prev_named_sibling
        scope = scope.parent
    return True


def indirect_modules(tree, registry, siblings):
    nodes = [tree.root_node]
    while nodes:
        node = nodes.pop()
        if node.type in {"mod_item", "function_item", "macro_invocation", "macro_definition",
                         "expression_statement", "source_file"} and rust_test(node):
            continue
        if node.type == "mod_item" and node.parent.type not in {"source_file", "declaration_list"}:
            return True
        if node.type == "attribute" and unknown_attribute(node, registry):
            return True
        # Why: Imports and local definitions can shadow even prelude macros in descendant modules.
        if node.type in {"macro_definition", "mod_item", "extern_crate_declaration"}:
            name = node.child_by_field_name("alias") or node.child_by_field_name("name")
            if name.text.removeprefix(b"r#") in PROTECTED:
                return True
        if node.type == "use_declaration" and shadows_macro(node, registry, siblings):
            return True
        if node.type == "token_tree" and indirect_tokens(node, registry):
            return True
        if node.type == "macro_invocation" and unknown_invocation(node, registry):
            return True
        nodes.extend(node.named_children)
    return False


def test_modules(root, head, unit):
    directory = PurePosixPath("product") / unit
    tree = changeset.git(root, "ls-tree", "-rz", head, "--", str(directory), "product/Cargo.lock")
    files = {}
    for entry in tree.split(b"\0"):
        if entry:
            header, name = entry.decode().split("\t", 1)
            if header.split()[0] not in {"100644", "100755"}:
                return set()
            if name.endswith((".rs", "/Cargo.toml", "/Cargo.lock")):
                files[PurePosixPath(name)] = header.split()[2]
    blobs = changeset._blobs(root, set(files.values()))
    manifest = tomllib.loads(blobs[files[directory / "Cargo.toml"]].decode())
    lock = blobs.get(files.get(PurePosixPath("product/Cargo.lock")), b"")
    registry = registry_macros(manifest, tomllib.loads(lock.decode()))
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
    pending = [(file, file.parent, False, frozenset()) for file in targets if file in files]
    seen = set()
    while pending:
        route = pending.pop()
        if route in seen:
            continue
        seen.add(route)
        file, module_dir, testing, siblings = route
        tree = parse_source(str(file), blobs[files[file]])
        if not testing and indirect_modules(tree, registry, siblings):
            return set()
        scopes = [(tree.root_node, file.parent, module_dir, testing or rust_test(tree.root_node))]
        while scopes:
            parent, path_dir, module_dir, test_only = scopes.pop()
            siblings = frozenset(item.child_by_field_name("name").text for item in parent.named_children
                                 if item.type == "mod_item" and not any(attributes(item)))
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
                        pending.append((explicit, explicit.parent, test, siblings))
                    elif not test:
                        return set()
                else:
                    children = [p for p in (module_dir / f"{name}.rs", module_dir / name / "mod.rs")
                                if p in files]
                    if not test and len(children) != 1:
                        return set()
                    pending.extend((other, module_dir / name, test, siblings) for other in children)
    shipped = {file for file, _, test, _ in seen if not test}
    return {str(file) for file, _, test, _ in seen if test and file not in shipped}
