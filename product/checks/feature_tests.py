"""Run two costly suites once in a pull request, and repeat named test targets with their test features on.

A fault that shows only with a test feature on, in any other test, is found by the nightly run. Any change to
where a feature is mentioned brings back the whole second pass of each suite the change selects. Print the
current mentions for review with `python3 -B -m product.checks.feature_tests`.
"""
import json
from pathlib import Path
import re
import subprocess
import tomllib

from . import hygiene

# Why: These targets test the code the features add. The ordinary pass builds examples without running a test they hold.
SUITES = {
    "crates/case-solving": ("--examples", "--test", "support_law_gate", "--test", "support_law_probe"),
    "crates/solver-kernel": (),
}
REVIEWED = "product/checks/feature-mentions.json"


def _package(product: Path, unit: str) -> dict:
    manifest = (product / unit / "Cargo.toml").resolve()
    data = json.loads(subprocess.check_output(["cargo", "metadata", "--no-deps", "--offline", "--format-version=1",
                                               "--manifest-path", str(manifest)], cwd=product))
    package, = (p for p in data["packages"] if Path(p["manifest_path"]).resolve() == manifest)
    return package


def _items(data: bytes, at: int, root) -> list[str]:
    # Why: Identical lines can govern different items, so name each item around the place and its order in the file.
    node, found = root.descendant_for_byte_range(at, at), []
    while node:
        item = None
        if node.type == "attribute_item":
            item = node.next_named_sibling
            while item and item.type in {"attribute_item", "line_comment", "block_comment"}:
                item = item.next_named_sibling
        elif node.type.endswith("_item") or node.type == "macro_definition":
            item = node
        if item:
            head = item.text.splitlines()[0].strip()
            found.insert(0, f"{head.decode()} #{data.count(head, 0, item.start_byte) + 1}")
        node = node.parent
    return found


def _places(path: str, data: bytes, pattern) -> list[str]:
    tree = hygiene.parse_source(path, data).root_node if path.endswith(".rs") else None
    lines = data.splitlines(keepends=True)
    found, start, table = [], 0, ""
    for index, raw in enumerate(lines):
        text = raw.decode("utf-8")
        if tree is None and text.startswith("["):
            table = text.strip()
        if match := pattern.search(text):
            within = _items(data, start + len(text[:match.start()].encode()), tree) if tree else [table]
            after = next((line.decode("utf-8").strip() for line in lines[index + 1:] if line.strip()), "")
            found.append(f"{text.strip()} @ {' > '.join(within)} -> {after}")
        start += len(raw)
    return found


def mentions(root: Path) -> dict[str, list[str]]:
    """What each feature of the suites turns on, and each line of source that mentions one with the item it bears on."""
    # Why: Cargo also makes a feature of each optional dependency, which the manifest's own table does not list.
    features = {unit: _package(root / "product", unit)["features"] for unit in SUITES}
    names = "|".join(re.escape(name).replace(r"\-", "[-_]") for name in
                     sorted({name for declared in features.values() for name in declared if name != "default"}))
    anywhere, inside = re.compile(names, re.I), re.compile(rf"{names}|\bfeature\s*=|CARGO_FEATURE", re.I)
    tracked = subprocess.check_output(["git", "ls-files", "-z", "--cached", "--others", "--exclude-standard", "--",
                                       "product/*.rs", "product/*.toml"], cwd=root)
    # Why: A list over several lines can change on a line that names no feature.
    found = {f"product/{unit}/Cargo.toml [features]": [f"{name} = {json.dumps(on)}" for name, on in sorted(declared.items())]
             for unit, declared in features.items()}
    for path in sorted(tracked.decode().split("\0")[:-1]):
        if not (root / path).is_file():
            continue
        pattern = inside if any(path.startswith(f"product/{unit}/") for unit in SUITES) else anywhere
        data = (root / path).read_bytes()
        if pattern.search(data.decode("utf-8")) and (places := _places(path, data, pattern)):
            found[path] = places
    return found


def reviewed(root: Path, changed: set[str]) -> bool:
    """Whether every mention is as last reviewed, by a record this change leaves alone."""
    try:
        same = REVIEWED not in changed and json.loads((root / REVIEWED).read_bytes()) == mentions(root)
    except (ValueError, subprocess.CalledProcessError):
        same = False
    if not same:
        print(f"A feature mention or {REVIEWED} changed. Each of the two suites this change selects runs in full.", flush=True)
    return same


def require_unshipped(product: Path) -> None:
    """The default build must be the one the application ships, whatever features of its own are on."""
    # Why: The hosted jobs ask Cargo for colour, which would hide the mark of a repeated package in its codes.
    tree = subprocess.check_output(["cargo", "tree", "--color", "never", "--locked", "--target", "all", "-p", "swbpipe-app",
                                    "--all-features", "-e", "normal,build", "--prefix", "none", "-f", "{lib}|{f}"],
                                   cwd=product, text=True)
    enabled = {}
    for line in tree.splitlines():
        name, _, on = line.removesuffix(" (*)").partition("|")
        enabled.setdefault(name, set()).update(on.split(","))
    for unit in SUITES:
        manifest = tomllib.loads((product / unit / "Cargo.toml").read_text(encoding="utf-8"))
        library = manifest.get("lib", {}).get("name", manifest["package"]["name"].replace("-", "_"))
        if library not in enabled:
            raise ValueError(f"{unit}: not found in the application's build")
        if on := enabled[library] - {"", "default"}:
            raise ValueError(f"{unit}: the application enables the test feature {', '.join(sorted(on))}")


def uncovered(product: Path, unit: str) -> list[str]:
    """Targets that Cargo's ordinary run does not test and the short run does not name."""
    return [target["name"] for target in _package(product, unit)["targets"] if not target["test"] and target["kind"] != ["custom-build"]
            and not (target["kind"] == ["example"] and "--examples" in SUITES[unit])]


def once(product: Path, unit: str, commands: list[list[str]]) -> list[list[str]]:
    """The unit's commands, with a suite's second pass cut to its named targets if that leaves no target untested."""
    *others, last = commands
    if unit not in SUITES or last[-2:] != ["--all-features", "--all-targets"]:
        return commands
    if left := uncovered(product, unit):
        print(f"{unit} runs in full. The short run would not test {', '.join(left)}.", flush=True)
        return commands
    return [*others, *([[*last[:-1], *SUITES[unit]]] if SUITES[unit] else [])]


if __name__ == "__main__":
    print(json.dumps(mentions(Path(__file__).resolve().parents[2]), indent=2, ensure_ascii=False))
