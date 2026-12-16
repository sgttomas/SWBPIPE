"""Read the product tables as data, including in the sparse build checkout."""
from __future__ import annotations

import csv
from dataclasses import dataclass
from io import StringIO
from pathlib import Path
import re

RECORD = "execution/PRODUCT_STRUCTURE.md"
ACCOUNT = "execution/_Decomposition/EarlierVersionAccount.csv"


@dataclass(frozen=True)
class Part:
    path: str
    dependencies: frozenset[str]
    planned: bool
    engine: bool = False


def dependencies(entry: str) -> frozenset[str]:
    if entry == "none":
        return frozenset()
    names = set()
    for term in entry.split(", "):
        match = re.fullmatch(r"MOD-(\d{2})(?: to MOD-(\d{2}))?", term)
        if not match:
            raise ValueError(f"Unrecognised dependency: {term}")
        first, last = match.groups()
        if last and last < first:
            raise ValueError(f"Backwards range: {term}")
        names.update(f"MOD-{n:02}" for n in range(int(first), int(last or first) + 1))
    return frozenset(names)


def parse(text: str) -> tuple[dict[str, Part], set[str]]:
    section = text.split("## 13. ", 1)[1].split("## 14. ", 1)[0]
    table, locations = section.split("### Locations", 1)
    requires = {}
    for row in table.splitlines():
        if row.startswith("| MOD-"):
            fields = [cell.strip() for cell in row.split("|")]
            name = fields[1]
            if name in requires:
                raise ValueError(f"{name}: duplicate part")
            requires[name] = dependencies(fields[6])

    parts = {}
    outside = set()
    for row in locations.splitlines():
        if row.startswith("| MOD-"):
            _, name, _, path, status, _ = [cell.strip() for cell in row.split("|")]
            if name == "MOD-20" and status == "external":
                continue
            if name in parts or status not in {"planned", "built"} or not path.startswith("`product/"):
                raise ValueError(f"{name}: invalid or duplicate location")
            path = path.removeprefix("`product/").removesuffix("/`")
            if path in {part.path for part in parts.values()}:
                raise ValueError(f"{name}: shared root {path}")
            parts[name] = Part(path, requires[name] - {"MOD-20"}, status == "planned", "MOD-20" in requires[name])
        elif row.startswith("| `product/"):
            outside.add(row.split("`")[1].removeprefix("product/").rstrip("/"))
    missing = (set(requires).union(*requires.values()) - {"MOD-20"}) - parts.keys()
    if not parts or missing or "MOD-20" not in requires:
        raise ValueError(f"Incomplete product tables, missing locations: {sorted(missing)}")
    return parts, outside


def checked_out(root: Path) -> bool:
    """Only a full checkout supplies the record as a file. Isolated builds receive the resolved paths."""
    return (root / RECORD).is_file()


def source(root: Path, revision: str | None = None) -> str:
    path = root / RECORD
    # Only this reader needs the record in the sparse product checkout.
    if revision is None and checked_out(root):
        return path.read_text(encoding="utf-8")
    from . import changeset
    commit = changeset.commit(root, revision or "HEAD")
    entry = changeset.git(root, "ls-tree", "--full-tree", commit, "--", RECORD)
    if not entry.startswith(b"100644 blob "):
        raise ValueError("expected the committed product structure to be a regular file")
    return changeset.git(root, "cat-file", "blob", f"{commit}:{RECORD}").decode("utf-8")


def read(root: Path) -> tuple[dict[str, Part], set[str]]:
    return parse(source(root))


def earlier_locations(root: Path, revision: str) -> dict[str, str]:
    """Read the allocated source locations from the same commit as a transfer trial."""
    from . import changeset
    head = changeset.commit(root, revision)
    entry = changeset.git(root, "ls-tree", "--full-tree", head, "--", ACCOUNT)
    if not entry.startswith(b"100644 blob "):
        raise ValueError("Expected the earlier version account to be a regular file")
    data = changeset.git(root, "cat-file", "blob", f"{head}:{ACCOUNT}").decode("utf-8")
    locations = {}
    for row in csv.DictReader(StringIO(data)):
        part = row["PartID"]
        if not part or part in locations or not row["LocationAtA47e75ffc9"]:
            raise ValueError(f"Missing or ambiguous earlier location for {part!r}")
        locations[part] = row["LocationAtA47e75ffc9"]
    return locations
