"""Select native tests that consume other packages' data without a Cargo dependency."""
from pathlib import Path, PurePosixPath

from . import hash_corpus, hygiene, rust_inputs


def _arguments(tree):
    return [node for node in tree.named_children if node.type not in {"block_comment", "line_comment"}]


def _text(items, directory):
    """Resolve string literals and literal concatenation without executing the macro."""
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


def _includes(file, directory):
    data = file.read_bytes()
    if b"include_" not in data:
        return
    tree = hygiene.parse_source(str(file), data).root_node
    for item in hygiene._walk(tree):
        if item.type != "identifier" or item.text.removeprefix(b"r#") not in {b"include_str", b"include_bytes"}:
            continue
        name = item.parent if item.parent.type == "scoped_identifier" else item
        bang = rust_inputs._next(name)
        token = rust_inputs._next(bang) if bang and bang.type == "!" else None
        if token and token.type == "token_tree":
            path = _text(_arguments(token), directory)
            yield (file.parent / path).resolve() if path is not None else None
        elif name.parent.type in {"use_declaration", "use_as_clause", "use_list"}:
            yield None


def _runtime(root, native, tracked, paths, parts, live):
    """Match the retained kernel and results tests' directory walks and original model inputs."""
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


def readers(root: Path, native, tracked, paths, parts, live, selected):
    """A test-only read selects its own package. An unresolved input requires full selection."""
    detached = {path for (name, _), row in live.items() if name == "D-9" for path in row.paths}
    active = tracked - detached
    found = _runtime(root, native, active, paths, parts, live)
    changed = {(root / path).resolve() for path in paths}
    owners = sorted(native, key=len, reverse=True)
    for name in active:
        if not name.endswith(".rs"):
            continue
        owner = next((unit for unit in owners if name.startswith(f"product/{unit}/")), None)
        if owner is None or owner in selected or owner in found:
            continue
        for path in _includes(root / name, root / "product" / owner):
            if path is None:
                return None
            if path in changed:
                found.add(owner)
                break
    return found
