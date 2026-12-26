"""Read section 13's temporary permissions and reconcile the base and head path sets."""
from __future__ import annotations

from dataclasses import dataclass
from functools import cache
import json
from pathlib import PurePosixPath
import re

from . import hygiene


# Why: D-4 recorded code that ordinary solves use, and three replay names that other files share. This lets one
# change drop those entries while D-4 stays live, and only where each is named here. Delete it once D-4 closes.
D4 = "D-4", "DEL-03-02"
_CASES = "product/crates/case-solving/"
_CORRECTED_FILES = {_CASES + "src/operating_conditions/" + name for name in ("resolution.rs", "resolution_tests.rs")}
_CORRECTED_ITEMS = {(file, "item:" + name) for file, names in {
    _CASES + "src/lib.rs": "preview_formulation_basis",
    _CASES + "src/exact_admission.rs": "formulation_basis",
    _CASES + "src/exact_combinations.rs": "state_operand_standing",
    _CASES + "tests/exact_admission_seam.rs": "Base empty_evidence",
    _CASES + "tests/exact_route_refusals.rs": "Base empty_evidence",
    _CASES + "src/imposed_motion.rs": """Base case_ground_motion case_prescribed case_spring_ground dimension_valid
        expected_dimension gap_closure_exact target_acting validate_ground_motion validate_primitives
        validate_rigid_base validate_spring_base""",
    "product/crates/model-records/src/records/model_settings.rs": """MODEL_SETTING_SHEAR_MODEL_UNKNOWN
        MODEL_SETTING_SHEAR_MODEL_WITH_PRESSURE_CONTRACT SHEAR_MODEL_EULER_BERNOULLI SHEAR_MODEL_PATH
        SHEAR_MODEL_TIMOSHENKO ShearModelSetting deserialize_shear_model shear_model_refusal
        shear_model_unknown_message shear_model_with_pressure_contract_message""",
}.items() for name in names.split()}


@dataclass(frozen=True)
class Row:
    operation: str
    caller: str
    target: str
    state: str
    paths: frozenset[str] = frozenset()
    unit: str | None = None
    shared: frozenset[tuple[str, str]] = frozenset()

    @property
    def whole(self):
        return self.paths.difference(file for file, _ in self.shared)


def unique(pairs):
    if len(pairs) != len(dict(pairs)):
        raise ValueError("Duplicate JSON key in departure")
    return dict(pairs)


def path(value):
    if (not isinstance(value, str) or not value.startswith("product/") or "\\" in value
            or ".." in value.split("/") or str(PurePosixPath(value)) != value):
        raise ValueError(f"Expected an exact repository path in the product: {value!r}")
    return value


def shared_paths(name, data, paths):
    if "shared" not in data:
        return frozenset()
    shared = data["shared"]
    if name == "D-9" or not isinstance(shared, dict) or not shared:
        raise ValueError(f"{name}: expected shared Rust source, never a detached test")
    markers = set()
    for file, names in shared.items():
        if (file not in paths or not re.fullmatch(r"product/crates/[^/]+/src/.+\.rs", file)
                or not isinstance(names, list) or not names):
            raise ValueError(f"{name}: specify named items for a recorded Rust source file")
        for marker in names:
            if (not isinstance(marker, str) or (file, marker) in markers
                    or not re.fullmatch(r"item:[a-zA-Z_]\w*|diagnostic:[A-Z][A-Z0-9_]*", marker)):
                raise ValueError(f"{name}: invalid or duplicate shared item {marker!r}")
            markers.add((file, marker))
    return frozenset(markers)


def _arguments(node):
    return [n for n in node.named_children if n.type not in {"line_comment", "block_comment", "attribute_item"}]


def _argument(node):
    while node.type == "parenthesized_expression":
        inner = _arguments(node)
        if len(inner) != 1:
            break
        node = inner[0]
    return node


def _literal(node):
    if node.type in {"string_literal", "raw_string_literal"} and node.named_child_count == 1:
        return node.named_children[0].text
    return None


def rust_items(file, source):
    """Recognise definitions and direct warning or information sites, not uses or comments."""
    tree = hygiene.parse_source(file, source)
    for node in hygiene._walk(tree.root_node):
        if node.type in {"struct_item", "enum_item", "type_item", "function_item", "mod_item",
                         "union_item", "const_item", "static_item", "trait_item"}:
            name = node.child_by_field_name("name")
            if name:
                yield "item:" + name.text.decode().removeprefix("r#")
        elif node.type == "arguments":
            args = [_argument(n) for n in _arguments(node)]
            for code, level in zip(args, args[1:]):
                if _literal(level) not in {b"warning", b"info"}:
                    continue
                if code.type == "scoped_identifier":
                    code = code.child_by_field_name("name")
                value = code.text.removeprefix(b"r#") if code.type == "identifier" else _literal(code)
                if value:
                    yield "diagnostic:" + value.decode()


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
        if operation == "joint":
            raise ValueError(f"{name}: a joint unit cannot be activated")
        if operation == "separate":
            fields.add("unit")
        if (not isinstance(data, dict) or data.keys() - {"shared"} != fields
                or not isinstance(data["paths"], list)):
            raise ValueError(f"{name}: require {sorted(fields)}")
        paths = frozenset(map(path, data["paths"]))
        if not paths or len(paths) != len(data["paths"]):
            raise ValueError(f"{name}: empty or duplicate paths")
        rows[key] = Row(operation, caller, target, "live", paths,
                        path(data["unit"]) if "unit" in fields else None, shared_paths(name, data, paths))
    if not rows:
        raise ValueError("Missing departure table")
    return rows


def check(before: dict, after: dict, files: set[str], *, read=None, renames=None) -> list[Row]:
    """A closed sibling cannot be revived, even if another with the same ID is live."""
    @cache
    def items(file):
        if read is None:
            raise ValueError(f"missing source reader for {file}")
        return set(rust_items(file, read(file)))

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
            correcting = key == D4 and row.state == "live"
            stale = (old.whole - row.whole - (_CORRECTED_FILES if correcting else set())) & files
            for path in old.whole - row.whole:
                moved, same_location = (renames or {}).get(path, (None, False))
                if moved in row.paths and moved not in row.whole:
                    raise ValueError(f"{key}: narrowed whole-file path {path} on rename to {moved}")
                if same_location and moved not in row.whole:
                    raise ValueError(f"{key}: surviving whole file at {moved}")
            if stale:
                raise ValueError(f"{key}: surviving paths dropped from record: {sorted(stale)}")
            for file, marker in old.shared - row.shared:
                unit = "/".join(file.split("/")[:3]) + "/"
                for candidate in sorted(files):
                    if (candidate.startswith(unit) and candidate.endswith(".rs")
                            and candidate not in row.whole and (candidate, marker) not in row.shared
                            and not (correcting and (candidate, marker) in _CORRECTED_ITEMS)
                            and marker in items(candidate)):
                        raise ValueError(f"{key}: surviving {marker} dropped from record at {candidate}")
        if row.state != "live":
            continue
        missing = row.paths - files
        if missing:
            raise ValueError(f"{key}: missing paths {sorted(missing)}")
        for file, marker in row.shared:
            if marker not in items(file):
                raise ValueError(f"{key}: missing {marker} at {file}")
        used = siblings.setdefault(key[0], set())
        if used & row.paths:
            raise ValueError(f"{key}: overlapping sibling paths")
        used.update(row.paths)
        active.append(row)
    return active
