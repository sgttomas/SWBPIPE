"""Run two costly suites once in a pull request, and repeat named test targets with their test features on.

A fault that shows only with a test feature on, in any other test, is found by the nightly run. Any change to
where a feature is mentioned brings back the whole second pass. Print the current mentions for review with
`python3 -B -m product.checks.feature_tests`.
"""
import json
from pathlib import Path
import re
import subprocess
import tomllib

# Why: These targets test the code the features add. The ordinary pass builds examples without running a test they hold.
SUITES = {
    "crates/case-solving": ("--examples", "--test", "support_law_gate", "--test", "support_law_probe"),
    "crates/solver-kernel": (),
}
REVIEWED = "product/checks/feature-mentions.json"


def _declared(product: Path) -> dict[str, dict[str, list[str]]]:
    return {unit: tomllib.loads((product / unit / "Cargo.toml").read_text(encoding="utf-8")).get("features", {})
            for unit in SUITES}


def _features(product: Path) -> set[str]:
    return {name for declared in _declared(product).values() for name in declared if name != "default"}


def mentions(root: Path) -> dict[str, list[str]]:
    """What each feature of the suites turns on, and each line of source that mentions one with the line after it."""
    names = "|".join(re.escape(name).replace(r"\-", "[-_]") for name in sorted(_features(root / "product")))
    anywhere, inside = re.compile(names, re.I), re.compile(rf"{names}|\bfeature\s*=|CARGO_FEATURE", re.I)
    tracked = subprocess.check_output(["git", "ls-files", "-z", "--", "product/*.rs", "product/*.toml"], cwd=root)
    # Why: A list over several lines can change on a line that names no feature.
    found = {f"product/{unit}/Cargo.toml [features]": [f"{name} = {json.dumps(on)}" for name, on in sorted(declared.items())]
             for unit, declared in _declared(root / "product").items()}
    for path in sorted(tracked.decode().split("\0")[:-1]):
        if not (root / path).is_file():
            continue
        lines = [line.strip() for line in (root / path).read_text(encoding="utf-8").splitlines() if line.strip()]
        pattern = inside if any(path.startswith(f"product/{unit}/") for unit in SUITES) else anywhere
        if places := [" -> ".join(lines[i:i + 2]) for i, line in enumerate(lines) if pattern.search(line)]:
            found[path] = places
    return found


def reviewed(root: Path, changed: set[str]) -> bool:
    """Whether every mention is as last reviewed, by a record this change leaves alone."""
    if REVIEWED in changed or json.loads((root / REVIEWED).read_bytes()) != mentions(root):
        print(f"The feature mentions or {REVIEWED} changed. Both suites repeat in full.", flush=True)
        return False
    return True


def require_unshipped(product: Path) -> None:
    """The default build must be the one the application ships, whatever features of its own are on."""
    tree = subprocess.check_output(["cargo", "tree", "--locked", "--target", "all", "-p", "swbpipe-app", "--all-features",
                                    "-e", "normal,build", "--prefix", "none", "-f", "{lib}|{f}"], cwd=product, text=True)
    enabled = {}
    for line in tree.splitlines():
        name, _, on = line.removesuffix(" (*)").partition("|")
        enabled.setdefault(name, set()).update(on.split(","))
    for unit in SUITES:
        manifest = tomllib.loads((product / unit / "Cargo.toml").read_text(encoding="utf-8"))
        library = manifest.get("lib", {}).get("name", manifest["package"]["name"].replace("-", "_"))
        if library not in enabled:
            raise ValueError(f"{unit}: not found in the application's build")
        if on := enabled[library] & _features(product):
            raise ValueError(f"{unit}: the application enables the test feature {', '.join(sorted(on))}")


def once(unit: str, commands: list[list[str]]) -> list[list[str]]:
    """The unit's commands, with a suite's second pass cut to its named targets."""
    *others, last = commands
    if unit not in SUITES or last[-2:] != ["--all-features", "--all-targets"]:
        return commands
    return [*others, *([[*last[:-1], *SUITES[unit]]] if SUITES[unit] else [])]


if __name__ == "__main__":
    print(json.dumps(mentions(Path(__file__).resolve().parents[2]), indent=2, ensure_ascii=False))
