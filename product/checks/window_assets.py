"""Identify WebAssembly in the files Tauri embeds, including inline modules."""
from __future__ import annotations

import base64
import binascii
from hashlib import sha256
import json
from pathlib import Path
import re
from string import whitespace
import subprocess
from urllib.parse import unquote_to_bytes

from . import workspace
from .native_client import unique


MAGIC = b"\0asm"
TOKEN = re.compile(rb"[A-Za-z0-9+/_-]{6,}={0,2}")
DATA = re.compile(rb"""data:([^,\s"'<>\x60]*),([^\s"'<>)\x60]*)""", re.I)
# Why: Only the middle six-bit groups of the magic number are independent of the surrounding bytes.
PREFIXES = tuple(base64.b64encode(bytes(offset) + MAGIC)[(8 * offset + 5) // 6:8 * (offset + 4) // 6]
                 for offset in range(3))


def decoded(token):
    try:
        return base64.b64decode(token + b"=" * (-len(token) % 4), altchars=b"-_", validate=True)
    except binascii.Error:
        return b""


def payloads(data: bytes):
    """Look for the header at every byte alignment inside each representation."""
    if MAGIC in data:
        yield "bytes", data
    for match in DATA.finditer(data):
        media, body = (unquote_to_bytes(item) for item in match.groups())
        if b"base64" in media.lower().split(b";"):
            body = decoded(b"".join(body.split()))
        if MAGIC in body:
            yield "data URL", body
    # Why: Line wrapping does not change a base64 value. Check the original tokens as well.
    compact = data.translate(None, whitespace.encode("ascii"))
    for source in (data, compact) if compact != data else (data,):
        if not any(prefix in source for prefix in PREFIXES):
            continue
        for match in TOKEN.finditer(source):
            token = match[0]
            if not any(prefix in token for prefix in PREFIXES):
                continue
            body = decoded(token)
            if MAGIC in body:
                yield "base64", body


def files(directory: Path):
    if directory.is_symlink():
        raise ValueError(f"Linked window asset: {directory}")
    if directory.is_dir():
        for path in sorted(directory.iterdir()):
            yield from files(path)
    elif directory.is_file():
        yield directory
    else:
        raise ValueError(f"Missing or irregular window asset: {directory}")


def assets(app: Path):
    if app.is_symlink():
        raise ValueError(f"Linked application directory: {app}")
    config = json.loads((app / "tauri.conf.json").read_bytes(), object_pairs_hook=unique)
    locations = [config["build"]["frontendDist"]]
    for platform in app.glob("tauri.*.conf.json"):
        override = json.loads(platform.read_bytes(), object_pairs_hook=unique)
        if "frontendDist" in override.get("build", {}):
            locations.append(override["build"]["frontendDist"])
    for names in locations:
        if isinstance(names, str):
            names = [names]
        if not isinstance(names, list) or not names:
            raise ValueError("Missing built window locations")
        for name in names:
            if not isinstance(name, str) or not name or Path(name).is_absolute():
                raise ValueError(f"Unexpected window location: {name!r}")
            folder = app
            for part in Path(name).parts:
                if part == ".." and (folder == app.parent or not folder.is_dir()):
                    raise ValueError(f"Window location outside the build or missing: {name!r}")
                folder = folder.parent if part == ".." else folder / part
                if folder.is_symlink():
                    raise ValueError(f"Window location through a link: {name!r}")
            yield from files(folder)


# Why: Panel variants repeatedly decode the same files. Never cache supplier identities or asset verdicts.
_empty_inputs: set[bytes] = set()


def _supplier_payloads(data: bytes):
    key = sha256(data).digest()
    if key in _empty_inputs:
        return
    found = False
    for match in payloads(data):
        found = True
        yield match
    if not found and len(_empty_inputs) < 8192:
        _empty_inputs.add(key)


def installed_modules(product: Path):
    """Read only registry packages from the fresh locked install. Local workspace links are product code."""
    lock = json.loads((product / "package-lock.json").read_bytes(), object_pairs_hook=unique)
    for name, package in lock["packages"].items():
        if "node_modules" not in Path(name).parts or package.get("link") or not package.get("integrity"):
            continue
        directory = product / name
        if not directory.is_dir() or directory.resolve() != product.resolve() / name:
            continue
        if not package.get("resolved", "").startswith("https://registry.npmjs.org/"):
            continue
        for path in directory.rglob("*"):
            if "node_modules" in path.relative_to(directory).parts or path.is_symlink() or not path.is_file():
                continue
            for _, data in _supplier_payloads(path.read_bytes()):
                if data.startswith(MAGIC):
                    yield data, f"{name}@{package['version']} ({path.relative_to(directory)})"


def inspect(product: Path, suppliers=None):
    """Require an exact module from an identified producer, even for a renamed or inline asset."""
    found = {}
    inventory = set(assets(product / "app"))
    if not inventory:
        raise ValueError("No window assets")
    for path in sorted(inventory):
        for encoding, data in payloads(path.read_bytes()):
            key = path.relative_to(product).as_posix(), sha256(data).hexdigest()
            found.setdefault(key, (encoding, data))
    if not found:
        return []
    if suppliers is None:
        suppliers = dict(installed_modules(product))
    reports = []
    for (path, digest), (encoding, data) in found.items():
        if data not in suppliers:
            raise ValueError(f"{path}: WebAssembly of unknown origin ({encoding}, {digest})")
        reports.append({"asset": path, "encoding": encoding, "sha256": digest, "source": suppliers[data]})
    return reports


def assemble(product: Path):
    """Inspect the exact window files after bundling, using supplier bytes from before the build."""
    workspace.install_window(product)
    suppliers = dict(installed_modules(product))
    subprocess.run(["node", "node_modules/typescript/bin/tsc", "--build", "window/shell"], cwd=product, check=True)
    subprocess.run(["node", "window/shell/scripts/window.mjs", "app/bootstrap"], cwd=product, check=True)
    if product / "app/bootstrap/window.js" not in set(assets(product / "app")):
        raise ValueError("The assembled window is missing from the application assets")
    return inspect(product, suppliers)
