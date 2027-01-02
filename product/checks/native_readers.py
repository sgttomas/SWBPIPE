"""Select native tests that consume other packages' data without a Cargo dependency."""
from pathlib import Path, PurePosixPath

from . import hash_corpus, hygiene, native_client, rust_inputs


def _arguments(tree):
    return [node for node in tree.named_children if node.type not in {"block_comment", "line_comment"}]


def _text(items, directory):
    if len(items) == 1 and items[0].type in {"string_literal", "raw_string_literal"}:
        parts = items[0].named_children
        if not parts:
            return ""
        if len(parts) == 1 and parts[0].type == "string_content":
            return parts[0].text.decode()
        return None
    if len(items) != 2 or items[1].type != "token_tree":
        return None
    name = items[0].text.removeprefix(b"r#")
    args = _arguments(items[1])
    if name == b"env" and _text(args, directory) == "CARGO_MANIFEST_DIR":
        return str(directory)
    if name != b"concat":
        return None
    fragments = []
    while args:
        size = 2 if args[0].type == "identifier" else 1
        piece = _text(args[:size], directory)
        if piece is None:
            return None
        fragments.append(piece)
        args = args[size:]
    return "".join(fragments)


def _includes(file, directory, *, modules, packaged):
    data = file.read_bytes()
    if b"include" not in data and b"CARGO_MANIFEST_DIR" not in data and not (modules and b"path" in data):
        return
    tree = hygiene.parse_source(str(file), data).root_node
    for item in hygiene._walk(tree):
        if modules and item.type == "attribute":
            key = item.named_children[0].text.removeprefix(b"r#")
            if key == b"path":
                value = item.child_by_field_name("value")
                path = _text([value], directory) if value and item.parent.parent.type == "source_file" else None
                yield (file.parent / path).resolve() if path is not None else None, True
            elif key == b"cfg_attr" and b"path" in item.text:
                yield None, True
        if item.type != "identifier":
            continue
        macro = item.text.removeprefix(b"r#")
        source = modules and macro == b"include"
        if not source and macro not in {b"include_str", b"include_bytes", b"concat"}:
            continue
        name = item.parent if item.parent.type == "scoped_identifier" else item
        bang = rust_inputs._next(name)
        token = rust_inputs._next(bang) if bang and bang.type == "!" else None
        if macro == b"concat":
            # Why: A manifest-relative path can feed a runtime read without an include macro.
            if token and token.type == "token_tree" and b"CARGO_MANIFEST_DIR" in token.text:
                path = _text([item, token], directory)
                if path and Path(path).is_absolute():
                    yield Path(path).resolve(), False
            continue
        if token and token.type == "token_tree":
            if macro == b"include_bytes" and token.text in packaged:
                for path in packaged[token.text]:
                    yield path, False
                continue
            path = _text(_arguments(token), directory)
            yield (file.parent / path).resolve() if path is not None else None, source
        elif name.parent.type in {"use_declaration", "use_as_clause", "use_list", "token_tree"}:
            yield None, source


def _runtime(root, native, tracked, paths, parts, live):
    found = set()
    if "MOD-03" in parts and "MOD-07" in parts:
        kernel = parts["MOD-03"].path
        cases = f"product/{parts['MOD-07'].path}/src/"
        scan = f"product/{kernel}/src/nonlinear_integration/"
        if kernel in native and any(path.startswith(scan) and path.endswith(("k5_tests.rs", "s11k_tests.rs"))
                                    for path in tracked):
            if any(path.startswith(cases) and path.endswith(".rs") for path in paths):
                found.add(kernel)
    if "MOD-04" not in parts or parts["MOD-04"].path not in native:
        return found
    results = parts["MOD-04"].path
    folder = f"product/{results}/tests/"
    excluded = {"target", "node_modules", "tests", "execution", "fixtures", ".git", ".venv", "dist"}
    if folder + "retained_precision_carriers.rs" in tracked:
        if any(path.endswith(".rs") and excluded.isdisjoint(PurePosixPath(path).parts[:-1]) for path in paths):
            found.add(results)
    if folder + "hash_corpus.rs" in tracked and hash_corpus.affected(root, parts, live, paths):
        found.add(results)
    return found


def readers(root: Path, native, tracked, paths, parts, live, selected, inputs=None):
    """A test-only read selects its own package. An unresolved input requires full selection."""
    detached = {path for (name, _), row in live.items() if name == "D-9" for path in row.paths}
    active = tracked if not detached else tracked - detached
    if inputs is None:
        inputs = {}
    found = _runtime(root, native, active, paths, parts, live)
    unresolved = set()
    changed = {(root / path).resolve(): path for path in paths}
    owners = sorted(native, key=len, reverse=True)
    product = root.resolve() / "product"
    # Why: A deleted declaration changes the asset built by app/build.rs but is absent from the tree.
    assets = {
        f'(concat!(env!("OUT_DIR"), "/{output}"))'.encode(): {
            path for path in changed if path.parent == product.parent / folder and path.name.endswith(".json")
        }
        for output, folder in native_client.PACKAGED.items()
    }
    for name in active:
        if not name.endswith(".rs"):
            continue
        owner = next((unit for unit in owners if name.startswith(f"product/{unit}/")), None)
        if owner is None or owner in selected:
            continue
        modules = not rust_inputs.part(owner)
        if not modules and owner in found and len(paths) == 1:
            continue
        packaged = assets if name == "product/app/src/capabilities.rs" else {}
        for path, source in _includes(root / name, product / owner, modules=modules, packaged=packaged):
            # Why: A source inclusion outside a test can also change downstream compiled modules.
            if source and not name.startswith(f"product/{owner}/tests/") and (path is None or path in changed):
                return None
            if path is None:
                unresolved.add(owner)
            elif path in changed:
                found.add(owner)
                inputs.setdefault(changed[path], set()).add(owner)
    return None if unresolved - found else found
