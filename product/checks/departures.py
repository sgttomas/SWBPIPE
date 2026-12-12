"""Read section 13's temporary permissions and reconcile the base and head path sets."""
from __future__ import annotations

from dataclasses import dataclass
import json
from pathlib import PurePosixPath
import re


@dataclass(frozen=True)
class Row:
    operation: str
    caller: str
    target: str
    state: str
    paths: frozenset[str] = frozenset()
    unit: str | None = None
    owners: str | None = None


def unique(pairs):
    if len(pairs) != len(dict(pairs)):
        raise ValueError("Duplicate JSON key in departure")
    return dict(pairs)


def path(value):
    if (not isinstance(value, str) or not value.startswith("product/") or "\\" in value
            or ".." in value.split("/") or str(PurePosixPath(value)) != value):
        raise ValueError(f"Expected an exact repository path in the product: {value!r}")
    return value


def parse(text: str, *, base=False) -> dict[tuple[str, str], Row]:
    section = text.split("## 13. ", 1)[1].split("## 14. ", 1)[0]
    if base and "| | Departure | Removed by |" in section:
        return {}  # Before the build read this table, there were no live records.
    rows = {}
    for line in section.splitlines():
        if not line.startswith("| D-"):
            continue
        _, name, _, removal, permission, record, _ = [cell.strip() for cell in line.split("|")]
        key = name, removal.split()[0].rstrip(",")
        if key in rows or not re.fullmatch(r"DEL-\d\d-\d\d", key[1]):
            raise ValueError(f"Missing or duplicate removing piece for {name}")
        operation = caller = target = ""
        if permission != "-":
            match = re.fullmatch(r"(add|reverse|separate|joint) (MOD-\d\d) > (MOD-\d\d)", permission)
            if not match:
                raise ValueError(f"{name}: invalid permission")
            operation, caller, target = match.groups()
        if record in {"planned", "closed"}:
            rows[key] = Row(operation, caller, target, record)
            continue
        data = json.loads(record, object_pairs_hook=unique)
        fields = {"paths"}
        if operation in {"separate", "joint"}:
            fields.add("unit")
        if operation == "joint":
            fields.add("owners")
        if not isinstance(data, dict) or data.keys() != fields or not isinstance(data["paths"], list):
            raise ValueError(f"{name}: require {sorted(fields)}")
        paths = frozenset(map(path, data["paths"]))
        if not paths or len(paths) != len(data["paths"]):
            raise ValueError(f"{name}: empty or duplicate paths")
        rows[key] = Row(operation, caller, target, "live", paths,
                        path(data["unit"]) if "unit" in fields else None,
                        path(data["owners"]) if "owners" in fields else None)
    if not rows:
        raise ValueError("Missing departure table")
    return rows


def check(before: dict, after: dict, files: set[str]) -> list[Row]:
    """A closed sibling cannot be revived, even if another with the same ID is live."""
    if before and before.keys() != after.keys():
        raise ValueError(f"Changed departure identities: {before.keys() ^ after.keys()}")
    siblings = {}
    active = []
    for key, row in after.items():
        if old := before.get(key):
            if (old.operation, old.caller, old.target) != (row.operation, row.caller, row.target):
                raise ValueError(f"{key}: permission changed")
            if old.state == "closed" and row.state != "closed":
                raise ValueError(f"{key}: closed departure revived")
            if old.state == "live" and row.state == "planned":
                raise ValueError(f"{key}: live departure returned to planned")
            stale = (old.paths - row.paths) & files
            if old.owners and old.owners != row.owners and old.owners in files:
                stale = stale | {old.owners}
            if stale:
                raise ValueError(f"{key}: surviving paths dropped from record: {sorted(stale)}")
        if row.state != "live":
            continue
        missing = row.paths - files
        if row.owners and row.owners not in files:
            missing = missing | {row.owners}
        if missing:
            raise ValueError(f"{key}: missing paths {sorted(missing)}")
        used = siblings.setdefault(key[0], set())
        if used & row.paths:
            raise ValueError(f"{key}: overlapping sibling paths")
        used.update(row.paths)
        active.append(row)
    return active
