"""Generate a TypeScript interface fragment per native declaration."""
from hashlib import sha256
import json
from pathlib import Path
import re
import sys


SERVICES = "product/app/services/"
RESULTS = "product/crates/results/kinds/"
OPERATIONS = "product/crates/operations/declarations/"
PACKAGED = {"operations.json": OPERATIONS, "kinds.json": RESULTS}
OUTPUT = "product/app/generated/client/"


def unique(items):
    result = {}
    for key, item in items:
        if key in result:
            raise ValueError(f"duplicate member {key}")
        result[key] = item
    return result


def fragment(data, operation):
    item = json.loads(data, object_pairs_hook=unique)
    name = item["name"]
    if not re.fullmatch(r"[a-zA-Z][a-zA-Z0-9_.:-]*", name):
        raise ValueError(f"invalid capability name {name!r}")
    if operation:
        layers = ["window", "assistant"]
        shape = {"operation": item["effect"]}
    else:
        layers = item["layers"]
        shape = {"arguments": item["arguments"]}
    if "window" not in layers or len(set(layers)) != len(layers) or set(layers) - {"window", "assistant"}:
        raise ValueError(f"invalid layers for {name}")
    fields = dict(shape, layers=layers, description=item["description"])
    declaration = json.dumps(fields, sort_keys=True, separators=(",", ": "), allow_nan=False)
    text = (f'// Why: Verify the exact declaration by SHA-256 {sha256(data).hexdigest()}\n'
            'declare namespace SWBPIPE {\n'
            '  interface WindowCapabilities {\n'
            f'    readonly "{name}": {declaration};\n'
            '  }\n'
            '}\n')
    return name, text.encode()


def generate(root, folder):
    files = {}
    asset_names = set()
    for source in (OPERATIONS, SERVICES, RESULTS):
        for path in sorted((root / source).iterdir()):
            if path.name == ".DS_Store":
                continue
            if path.suffix != ".json" or not path.is_file() or path.is_symlink():
                raise ValueError(f"invalid capability input {path}")
            # Why: Installed declarations must also be unambiguous on a case-insensitive volume.
            if path.name.casefold() in asset_names:
                raise ValueError(f"duplicate application asset {path.name}")
            asset_names.add(path.name.casefold())
            if source == RESULTS:
                continue
            name, data = fragment(path.read_bytes(), source == OPERATIONS)
            file = folder / (name + ".d.ts")
            if file in files:
                raise ValueError(f"duplicate capability {name}")
            files[file] = data
    folder.mkdir(parents=True, exist_ok=True)
    if any(folder.iterdir()):
        raise ValueError("generate the client in a fresh directory")
    for path, data in files.items():
        path.write_bytes(data)


if __name__ == "__main__":
    generate(Path.cwd(), Path(sys.argv[1]))
