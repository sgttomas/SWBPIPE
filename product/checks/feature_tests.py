"""Find the tests of a package that only a build with its test features can hold or alter."""
from pathlib import Path
import re
import tomllib

from . import hygiene

# Why: These two suites cost far more than the rest to repeat, and their features only instrument the code for tests.
RUN_ONCE = ("crates/case-solving", "crates/solver-kernel")

_BOTH = re.compile(r'any\(test,feature="[^"]+"\)')
_TEST = re.compile(r"#\s*\[\s*(?:\w+\s*::\s*)*test\s*\]")


def _plain(text: str) -> str:
    return text.lower().replace("-", "_")


def _governed(attribute):
    item = attribute.next_named_sibling
    while item and item.type in {"attribute_item", "line_comment", "block_comment"}:
        item = item.next_named_sibling
    return item


def _exports_only(sources: list[Path], names: set[str]) -> bool:
    # Why: Unit tests compile what sits under any(test, feature) in both builds. Any other use must serve integration tests.
    entries, used = [], []
    for file in sources:
        data = file.read_bytes()
        if not any(name in _plain(data.decode("utf-8")) for name in names):
            continue
        for node in hygiene._walk(hygiene.parse_source(str(file), data).root_node):
            if node.type == "identifier" and _plain(node.text.decode()) in names:
                used.append((file, node.start_byte))
            if node.type not in {"attribute_item", "inner_attribute_item", "macro_invocation"}:
                continue
            condition = _BOTH.sub("", re.sub(r"\s", "", node.text.decode()))
            if "feature=" not in condition:
                continue
            if node.type == "macro_invocation":
                item = node.parent
                named = item.child_by_field_name("name") if item and item.type == "const_item" else None
                if not re.fullmatch(r'cfg!\(feature="[^"]+"\)', condition) or not named or _plain(named.text.decode()) not in names:
                    return False
            else:
                item = _governed(node) if node.type == "attribute_item" else None
                module = item is not None and item.type == "mod_item" and item.child_by_field_name("body")
                if (not re.fullmatch(r'#\[cfg\(feature="[^"]+"\)\]', condition) or item is None
                        or not (item.type == "use_declaration" or module) or _TEST.search(item.text.decode())):
                    return False
            entries.append((file, item.start_byte, item.end_byte))
    return not entries or all(any(file == own and start <= at < end for own, start, end in entries) for file, at in used)


def targets(package: Path, manifest: dict) -> list[str] | None:
    """Integration tests to repeat with every feature on, or None if the whole suite must repeat.

    A target that names a feature, in any spelling, is repeated. The other tests are the same source in both
    builds. None covers a layout or a use of a feature that this reading cannot settle.
    """
    names = {_plain(name) for name in manifest.get("features", {}) if name != "default"}
    if any(manifest.get(kind) for kind in ("bin", "example", "test", "bench")):
        return None
    files = [f for f in sorted(package.rglob("*.rs")) if "target" not in f.relative_to(package).parts[:1]]
    repeated, sources = [], []
    for file in files:
        area, *rest = file.relative_to(package).parts
        if area == "src":
            sources.append(file)
            continue
        text = file.read_text(encoding="utf-8")
        if area != "tests":
            # Why: The ordinary run builds examples and benches without running any test they hold.
            if _TEST.search(text):
                return None
        elif any(name in _plain(text) for name in names):
            if len(rest) != 1:
                return None
            repeated.append(file.stem)
    return repeated if _exports_only(sources, names) else None


def once(product: Path, unit: str, commands: list[list[str]]) -> list[list[str]]:
    """The unit's commands, with a RUN_ONCE suite repeating only the tests its features can add or alter."""
    *others, last = commands
    if unit not in RUN_ONCE or last[-2:] != ["--all-features", "--all-targets"]:
        return commands
    repeated = targets(product / unit, tomllib.loads((product / unit / "Cargo.toml").read_text(encoding="utf-8")))
    if repeated is None:
        return commands
    return [*others, *([[*last[:-1], *(arg for name in repeated for arg in ("--test", name))]] if repeated else [])]
