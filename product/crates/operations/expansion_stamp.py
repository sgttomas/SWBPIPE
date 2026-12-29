"""Make expansion additions and removals visible to an incremental Rust build."""
from hashlib import sha256
import json
from pathlib import Path
import re
import sys


def unique(pairs):
    fields = {}
    for key, value in pairs:
        if key in fields:
            raise ValueError(f"Duplicate declaration key {key}")
        fields[key] = value
    return fields


def pairs(root: Path) -> bytes:
    modules = set()
    for path in (root / "src/editor/expansion").glob("*.rs"):
        if path.name in ("mod.rs", "receipt.rs"):
            continue
        if path.is_symlink() or not path.is_file() or not re.fullmatch(r"[A-Za-z_][A-Za-z_0-9]*", path.stem):
            raise ValueError(f"Invalid expansion module {path}")
        modules.add(path.stem)
    declared = set()
    for path in (root / "declarations").glob("*.json"):
        if path.is_symlink() or not path.is_file():
            raise ValueError(f"Invalid declaration {path}")
        item = json.loads(path.read_bytes(), object_pairs_hook=unique)
        if item["effect"]["action"] == "expand":
            if item["name"] != path.stem:
                raise ValueError(f"Expansion name does not match {path}")
            declared.add(item["name"])
    if modules != declared:
        raise ValueError(f"Unpaired expansion files for {sorted(modules ^ declared)}")
    return "".join(f"declarations/{name}.json\tsrc/editor/expansion/{name}.rs\n"
                   for name in sorted(modules)).encode("ascii")


def generate(output: Path) -> None:
    stamp = sha256(pairs(Path(__file__).resolve().parent)).hexdigest()
    output.mkdir(parents=True, exist_ok=True)
    (output / "modules.sha256").write_bytes((stamp + "\n").encode("ascii"))


if __name__ == "__main__":
    generate(Path(sys.argv[1]))
