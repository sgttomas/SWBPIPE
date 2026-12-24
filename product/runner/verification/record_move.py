"""Trace the original model definitions, detached tests and historical input readers."""
from collections import defaultdict
from pathlib import Path

from product.checks import changeset, departures, hygiene, structure
from product.checks.lineage import BASELINE
from .expected.population import require
from .history import BEFORE_RECORDS as BEFORE, MODEL, SECOND, SOLVER, history, tree

VALIDATOR = "core/model_operations/operation_applier/src/"
SCHEMAS = {"schemas/model.schema.yaml": "schemas/model.schema.json",
           "schemas/units.schema.yaml": "schemas/units.schema.json",
           "schemas/load_reference_state.schema.json": "schemas/load_reference_state.schema.json"}
DIRECT = {**SCHEMAS, **{VALIDATOR + file: "src/" + file
                        for file in ("document_validator.rs", "document_validator_tests.rs")}}


def carried(root, head):
    original, prior, present = (tree(root, rev) for rev in (BASELINE, BEFORE, head))
    for source, relative in DIRECT.items():
        target = MODEL + relative
        history(root, BASELINE, head, source, target, original[source][2])
        if source == "schemas/model.schema.yaml":
            fixture = MODEL + "tests/fixtures/preview-model.schema.json"
            history(root, BEFORE, head, target, fixture, original[source][2])
            require(target not in present, "original preview schema still published")
            target = fixture
        require(source not in present and target in present, f"missing or copied {source}")
        if source in SCHEMAS:
            require(original[source] == present[target], f"changed original {source}")
    for previous, target in SECOND.items():
        source = previous.replace(SOLVER, "core/product_physics/").replace("product/crates/units/", "core/units/")
        require(target in present, f"missing {target}")
        history(root, BASELINE, BEFORE, source, previous, original[source][2])
        history(root, BEFORE, head, previous, target, prior[previous][2])
    for relative in ["src/lib.rs", "src/model_fields.rs", "src/model_format.rs", "src/pressure_runtime.rs"]:
        source = "core/product_physics/" + relative
        require(SOLVER + relative in present, f"missing reader {relative}")
        history(root, BASELINE, BEFORE, source, SOLVER + relative, original[source][2])
    canonical_inputs(root, original, present)
    return present


def canonical_inputs(root, original, present):
    """P-24's original data stays with the earlier receipt profiles."""
    canonical = "core/serialization/canonical_json/"
    for source in original:
        if source.startswith(canonical) and not source.endswith("Cargo.lock"):
            target = MODEL + source.removeprefix(canonical)
            require(target in present, f"missing canonical input {target}")
            history(root, BASELINE, BEFORE, source, target, original[source][2])
            if not source.endswith((".rs", "Cargo.toml")):
                require(original[source] == present[target], f"changed data at {target}")


def spectra(path, data):
    """Allow record-shape inspection and discarding the unused field, never a mechanics input."""
    if b"spectra" not in data:
        return
    tree = hygiene.parse_source(path, data)
    for node in hygiene._walk(tree.root_node):
        if node.type in {"field_identifier", "shorthand_field_identifier"} and node.text.removeprefix(b"r#") == b"spectra":
            call = node.parent.parent.parent
            if (path == SOLVER + "src/operating_conditions.rs" and call.type == "call_expression"
                    and call.text == b"model.spectra.clear()"):
                continue
            raise ValueError(f"{path}:{node.start_point.row + 1}: solve reads spectra")
        if (node.type in {"string_literal", "raw_string_literal"} and len(node.named_children) == 1
                and node.named_children[0].text == b"spectra" and path != SOLVER + "src/model_fields.rs"):
            raise ValueError(f"{path}:{node.start_point.row + 1}: solve looks up spectra")


def tokens(node):
    """Ignore field visibility, comments, indentation and module qualifiers."""
    if node.type in {"visibility_modifier", "block_comment", "line_comment", "attribute_item"}:
        return ()
    if node.type in {"scoped_type_identifier", "scoped_identifier"}:
        return tokens(node.child_by_field_name("name"))
    if not node.child_count:
        return (node.text.removeprefix(b"r#"),)
    return tuple(word for child in node.children for word in tokens(child))


def definitions(file, data):
    """Key named records by their typed members, independently of the type name and member order."""
    for node in hygiene._walk(hygiene.parse_source(file, data).root_node):
        if node.type not in {"struct_item", "enum_item"}:
            continue
        body = node.child_by_field_name("body")
        if body is None:
            continue
        if body.type == "ordered_field_declaration_list":
            members = [tokens(field) for field in body.children_by_field_name("type")]
        else:
            members = sorted(tokens(member) for member in body.named_children
                             if member.type in {"field_declaration", "enum_variant"})
        if members:
            name = node.child_by_field_name("name").text.decode().removeprefix("r#")
            yield name, (node.type, tuple(members))


def originals(root, prior):
    records = []
    for path in sorted(prior.paths):
        data = changeset.git(root, "cat-file", "blob", f"{BEFORE}:{path}")
        for name, signature in definitions(path, data):
            if path in prior.whole or (path, "item:" + name) in prior.shared:
                records.append((name, signature))
    require(len(prior.shared) == 85 and len(records) == 96, "incomplete D-1 inventory")
    return records


def copies(path, data, signatures):
    for name, key in definitions(path, data):
        if key in signatures:
            raise ValueError(f"{path}: {name} repeats the record {sorted(signatures[key])}")


def committed_sources(root, files):
    """Any use of a worktree file here would compare possibly different revisions."""
    ids = {path: entry[2] for path, entry in files.items() if path.endswith(".rs")
           and path.startswith(("product/crates/", "product/app/", "product/runner/"))}
    blobs = changeset._blobs(root, set(ids.values()))
    return {path: blobs[oid] for path, oid in ids.items()}


def ownership(root, sources, prior):
    signatures = defaultdict(set)
    names = set()
    for name, key in originals(root, prior):
        signatures[key].add(name)
        names.add(name)
    missing = names.copy()
    items = {marker for _, marker in prior.shared}
    for file, source in sorted(sources.items()):
        if file.startswith(MODEL + "src/"):
            items.difference_update(departures.rust_items(file, source))
            for name, key in definitions(file, source):
                if name in names:
                    signatures[key].add(name)
                    missing.discard(name)
    require(not items and not missing, f"missing model definitions {sorted(items | missing)}")
    require(not (prior.whole & sources.keys()), "D-1 input file still in case solving")
    for file, source in sorted(sources.items()):
        if file.startswith(MODEL):
            continue
        if file.startswith(SOLVER) or "/src/" in file:
            copies(file, source, signatures)
            if file.startswith(tuple("product/crates/" + part + "/src/" for part in
                                     ("case-solving", "solver-kernel", "loads", "stress-recovery", "combinations", "self-weight-plan"))):
                spectra(file, source)
            if b"validate_model_document" in source:
                require("item:validate_model_document" not in departures.rust_items(file, source),
                        f"{file}: duplicate document validator")
    return len(signatures)


RESTORED = {"rules": "product/crates/rules/tests/validator_vocabulary.rs"}


def vocabulary(rows, read, present):
    """Hold each half to its terms, at its detached path or in the part that took it back."""
    for owner, name, symbols in (
        ("DEL-06-03", "library", {"LibraryKind", "REQUIRED_PROVENANCE_FIELDS", "LIBRARY_KINDS",
                                 "PROVENANCE_RECORD_FIELDS", "from_token", "token"}),
        ("DEL-08-01", "rules", {"compute_rule_pack_checksum", "CHECKSUM_PAYLOAD_EXCLUDES",
                               "RULE_PACK_CHECKSUM_PAYLOAD_EXCLUDES", "RULE_PACK_CHECKSUM_MEMBERS",
                               "validate_historical_slots", "has_blocking", "validate_model_document"}),
    ):
        file = MODEL + "tests/vocabularies/" + name + ".rs"
        row = rows["D-9", owner]
        if row.state == "closed":
            require(name in RESTORED and file not in present, f"closed {name} half still detached")
            file = RESTORED[name]
            require(file in present, f"missing restored {name} vocabulary check")
            # Why: The part that took the test back must compare its own vocabulary, not a copy.
            symbols = symbols | {"swbpipe_" + name}
        else:
            require(row.state == "live" and row.whole == {file}, f"wrong {name} D-9 path")
        root = hygiene.parse_source(file, read(file)).root_node
        used = {node.text.decode() for node in hygiene._walk(root) if node.type in {"identifier", "type_identifier"}}
        require(symbols <= used and "assert_eq" in used and "test" in used,
                f"incomplete {name} vocabulary check: {sorted(symbols - used)}")
    file = MODEL + "src/document_validator_tests.rs"
    require(b"constraint.schema.json" not in read(file), "constraint vocabulary test moved with the validator")


SETTING_ITEMS = {
    "ShearModelSetting", "deserialize_shear_model", "shear_model", "shear_model_refusal",
    "SHEAR_MODEL_PATH", "SHEAR_MODEL_EULER_BERNOULLI", "SHEAR_MODEL_TIMOSHENKO",
    "MODEL_SETTING_SHEAR_MODEL_UNKNOWN", "MODEL_SETTING_SHEAR_MODEL_WITH_PRESSURE_CONTRACT",
    "shear_model_unknown_message", "shear_model_with_pressure_contract_message",
}


def readers(prior, current, read):
    key = "D-4", "DEL-03-02"
    replay = current[key]
    settings = MODEL + "src/records/model_settings.rs"
    conditions = SOLVER + "src/operating_conditions/"
    paths = {conditions + file for file in ("resolution.rs", "resolution_tests.rs")}
    items = {(settings, "item:" + name) for name in SETTING_ITEMS}
    required = prior[key].shared | items
    # Why: The formerly pressure-free validator now checks primitive motion on both routes.
    motion = SOLVER + "src/imposed_motion.rs"
    original = motion, "item:validate_pressure_free"
    shared = motion, "item:validate_primitives"
    source = read(motion)
    definitions = set(departures.rust_items(motion, source))
    tree = hygiene.parse_source(motion, source)
    calls = [node.child_by_field_name("function").text for f in tree.root_node.named_children
             if f.type == "function_item" and f.child_by_field_name("name").text == b"validate"
             for node in hygiene._walk(f) if node.type == "call_expression"]
    require(original in required and original not in replay.shared and original[1] not in definitions
            and shared in replay.shared and shared[1] in definitions and calls.count(b"validate_primitives") == 1,
            "missing shared motion validation")
    required = (required - {original}) | {shared}
    joint = SOLVER + "src/joint.rs"
    historical = (joint, "item:disclose_annotation_joints")
    if (SOLVER + "src/lib.rs", "item:replaying") in replay.shared:
        # Why: Both routes disclose an annotation as pipe, so the shared call must survive replay removal.
        required = required - {historical}
        definitions = set(departures.rust_items(joint, read(joint)))
        validation = SOLVER + "src/validation.rs"
        tree = hygiene.parse_source(validation, read(validation))
        calls = [node.child_by_field_name("function").text for f in tree.root_node.named_children
                 if f.type == "function_item" and f.child_by_field_name("name").text == b"validate_components"
                 for node in hygiene._walk(f) if node.type == "call_expression"]
        require("item:disclose_pipe_annotations" in definitions
                and b"crate::joint::disclose_pipe_annotations" in calls
                and historical not in replay.shared, "missing shared annotation disclosure")
    require(replay.state == "live" and prior[key].whole | paths <= replay.whole
            and required <= replay.shared, "missing original pressure-free reader")


def audit(root, head):
    prior, current = (departures.parse(structure.source(root, rev)) for rev in (BEFORE, head))
    require(current["D-1", "DEL-05-01"].state == "closed", "D-1 still live")
    require(prior["D-9", "DEL-03-07"] == current["D-9", "DEL-03-07"], "self-weight departure changed")
    readers(prior, current, lambda path: changeset.git(root, "show", f"{head}:{path}"))
    sources = committed_sources(root, carried(root, head))
    vocabulary(current, sources.__getitem__, sources)
    signatures = ownership(root, sources, prior["D-1", "DEL-05-01"])
    return dict(definitions=96, signatures=signatures, shared=85, exact_moves=len(SECOND) + len(DIRECT) + 1)


if __name__ == "__main__":
    root = Path.cwd()
    print(audit(root, changeset.commit(root, "HEAD")))
