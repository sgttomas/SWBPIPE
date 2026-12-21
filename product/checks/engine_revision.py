"""Verify the one Engine revision from declarations through Cargo's resolved sources."""
import json
import os
from pathlib import Path
import subprocess
import tomllib

from . import order, workspace

PIN = "c453129dd3ef078bbe10ebc1a93c69133d566558"
EARLIER = "9f2e3906628793b84bc79c06a1f4ad7e28ea328c"
UPSTREAM = "https://github.com/sgttomas/chirality-engine.git"
SOURCE = f"git+{UPSTREAM}?rev={PIN}#{PIN}"
PACKAGES = {"chirality-engine-core", "chirality-engine-mcp"}


def dependencies(table):
    for key, item in table.items():
        if not isinstance(item, dict):
            continue
        if key in {"dependencies", "dev-dependencies", "build-dependencies", "replace"}:
            yield from item.items()
        elif key == "patch":
            for entries in item.values():
                yield from entries.items()
        else:
            yield from dependencies(item)


def packages(records, location, *, complete):
    matches = [p for p in records if order.is_engine(p["name"], p.get("source"))]
    names = {p["name"] for p in matches}
    if ((complete and names != PACKAGES) or not names <= PACKAGES or len(matches) != len(names)
            or any(p.get("source") != SOURCE for p in matches)):
        raise ValueError(f"Engine resolution differs from the pin in {location}")
    return matches


def check_pin(product, resolved):
    declared = set()
    for directory, children, files in os.walk(product):
        children[:] = [name for name in children if name not in {"target", "node_modules", ".git"}]
        folder = Path(directory)
        if "Cargo.lock" in files:
            lock = folder / "Cargo.lock"
            packages(tomllib.loads(lock.read_text())["package"], lock, complete=folder == product)
        if "Cargo.toml" not in files:
            continue
        manifest = folder / "Cargo.toml"
        data = tomllib.loads(manifest.read_text())
        if order.is_engine(data.get("package", {}).get("name", ""), None):
            raise ValueError(f"Local Engine copy at {manifest}")
        for name, detail in dependencies(data):
            config = detail if isinstance(detail, dict) else {}
            actual = config.get("package", name)
            if not order.is_engine(actual, config.get("git")):
                continue
            if (actual not in PACKAGES or config.get("git") != UPSTREAM or config.get("rev") != PIN
                    or {"tag", "branch", "path", "version", "registry", "workspace"}.intersection(config)):
                raise ValueError(f"Unpinned Engine in {manifest}")
            declared.add(actual)
    if declared != PACKAGES or not (product / "Cargo.lock").is_file():
        raise ValueError("Incomplete Engine declarations or lock")
    modules = product.parent / ".gitmodules"
    if modules.exists() and "chirality-engine" in modules.read_text().lower().replace("_", "-"):
        raise ValueError("Engine submodule")
    return packages(resolved["packages"], "Cargo metadata", complete=True)


def git(folder, *args):
    return subprocess.check_output(["git", "-C", str(folder), *args], text=True).strip()


def history(root):
    if git(root, "rev-parse", "HEAD") != PIN or EARLIER == PIN:
        raise ValueError("Unexpected or unchanged Engine revision")
    result = subprocess.run(["git", "-C", str(root), "merge-base", "--is-ancestor", EARLIER, PIN], check=False)
    if result.returncode:
        dates = [git(root, "show", "-s", "--format=%H %cI", ref) for ref in (EARLIER, PIN)]
        raise ValueError(f"Engine ancestry needs independent examination: {dates}")


def copied_sources(product, root):
    entries = git(root, "ls-tree", "-r", "--full-tree", "-z", PIN).split("\0")
    engine = {entry.split("\t", 1)[0].split()[2] for entry in entries if entry.endswith(".rs")}
    if not engine:
        raise ValueError("No Engine sources to compare")
    files = git(product, "ls-files", "--stage", "-z", "--", ".").split("\0")
    examined = 0
    for row in files:
        if not row:
            continue
        flags, path = row.split("\t", 1)
        if flags.split()[1] in engine:
            raise ValueError(f"Engine source copied into product at {path}")
        examined += 1
    if not examined:
        raise ValueError("No product inputs to compare")


def main():
    product = Path(__file__).resolve().parents[1]
    resolved = workspace.query(product, "cargo", "metadata", "--locked", "--format-version=1", "--all-features")
    roots = {git(Path(package["manifest_path"]).parent, "rev-parse", "--show-toplevel")
             for package in check_pin(product, resolved)}
    if len(roots) != 1:
        raise ValueError("Expected one resolved Engine checkout")
    root = Path(roots.pop())
    history(root)
    copied_sources(product, root)
    print("Chirality Engine", PIN, "descends from", EARLIER)
    print(json.dumps(dict(passed=len(PACKAGES), failed=0, skipped=0)))


if __name__ == "__main__":
    main()
