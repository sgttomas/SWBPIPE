"""Bind the two generated model views to their actual producer and consuming units."""
from __future__ import annotations

import json
from pathlib import Path

from . import hygiene

ROOT = "product/crates/model-records"
DECLARATION = ROOT + "/swbpipe-checks.json"
PRODUCER = ROOT + "/src/bin/project_model.rs"
DEFINITION = ROOT + "/schemas/records.json"
INPUTS = {ROOT + "/**", "product/crates/units/**", "product/Cargo.toml", "product/Cargo.lock"}
OUTPUTS = {
    "model-types": ("product/app/generated/model", "model.d.ts"),
    "tool-schemas": ("product/crates/assistant-tools/generated/model", "model.schema.json"),
}
FOLDERS = {Path(folder) for folder, _ in OUTPUTS.values()}
REFERENCES = OUTPUTS["model-types"][0] + "/references.ts"
FILES = {kind: {folder + "/" + name} for kind, (folder, name) in OUTPUTS.items()}
FILES["model-types"].add(REFERENCES)


def command(kind):
    return ("cargo", "run", "--locked", "--manifest-path", "product/Cargo.toml",
            "--package", "open_pipe_stress_canonical_json", "--bin", "project-model", "--", kind, "{output}")


def validate(checks, tracked):
    """Selection cannot rely on a declaration that has been deleted or changed."""
    if not {PRODUCER, DEFINITION, DECLARATION}.intersection(tracked):
        return
    if missing := {PRODUCER, DEFINITION, DECLARATION} - tracked:
        raise ValueError(f"Missing model projection inputs: {sorted(missing)}")
    by_name = {check.id: check for check in checks}
    for kind, (output, _) in OUTPUTS.items():
        check = by_name.get(kind)
        if (not check or check.output != output or check.argv != command(kind) or check.declaration != DECLARATION
                or check.requirements or set(check.inputs) != INPUTS):
            raise ValueError(f"Invalid {kind} generator declaration")
        present = {file for file in tracked if file.startswith(output + "/")}
        if present != FILES[kind]:
            raise ValueError(f"Missing or extra {kind} projection")


def audit(root: Path) -> None:
    """A copied workspace still needs both outputs and their producing declaration."""
    from .selection import parse

    files = {PRODUCER, DEFINITION, DECLARATION, *set.union(*FILES.values())}
    for folder in FOLDERS:
        if any((root / path).is_symlink() for path in (folder, *folder.parents)):
            raise ValueError(f"Linked model projection directory: {folder}")
    present = {path for path in files if (root / path).is_file()}
    if not present:
        return
    if present != files or any((root / file).is_symlink() for file in files):
        raise ValueError("Incomplete model projection inputs or outputs")
    for folder in FOLDERS:
        for child in (root / folder).iterdir():
            if child.relative_to(root).as_posix() not in files:
                raise ValueError(f"Unexpected model projection: {child}")
    validate(parse(DECLARATION, (root / DECLARATION).read_text()), present)


def planned(root: Path, file: Path) -> bool:
    """Only declaration data can arrive before the application's client and assistant code."""
    relative = file.relative_to(root).as_posix()
    for kind, (directory, name) in OUTPUTS.items():
        if relative != directory + "/" + name:
            continue
        if file.is_symlink() or not file.is_file():
            raise ValueError(f"Expected a regular projection at {file}")
        if kind == "tool-schemas":
            schema = json.loads(file.read_bytes())
            if (not isinstance(schema, dict) or schema.get("type") != "object"
                    or "ModelRecord" not in schema.get("$defs", {})):
                raise ValueError(f"Expected a model schema at {file}")
        else:
            tree = hygiene.parse_source(relative, file.read_bytes())
            for node in tree.root_node.named_children:
                if (node.type != "export_statement" or node.named_child_count != 1
                        or node.named_children[0].type != "type_alias_declaration"):
                    raise ValueError(f"Expected only exported model types in {file}")
            if any(node.type in {"call_expression", "type_query", "import"} for node in hygiene._walk(tree.root_node)):
                raise ValueError(f"External type in model projection {file}")
            if not tree.root_node.named_child_count:
                raise ValueError(f"Empty model types in {file}")
        return True
    return False
