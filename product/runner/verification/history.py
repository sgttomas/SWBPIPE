"""Audit the transfer from the Git tree of the stopped line, including non-Rust inputs."""
import argparse
from collections import Counter
from concurrent.futures import ThreadPoolExecutor
from pathlib import Path
import sys

from product.checks import changeset, departures, hygiene, structure
from product.checks.lineage import BASELINE
from product.reference.capture.suites import ROOT

SEED = "e67cc4b1ab4620b493bafe8cc78e2f6681e3a8d9"
UNITS = {
    "units": "units", "serialization/canonical_json": "model-records",
    "loads/primitive_loads": "loads", "loads/load_case_algebra": "combinations",
    "loads/self_weight_wasm": "self-weight-plan", "loads/stress_recovery": "stress-recovery",
    "product_physics": "case-solving", "reporting/result_export": "results",
    "runner/headless": "runner", "numerics/correct_norm": "solver-kernel",
    **{"solver/" + name: "solver-kernel" for name in (
        "frame_kernel", "straight_pipe", "curved_bend", "linear_supports", "nonlinear_supports",
        "nonlinear_integration", "sparse_direct", "diagnostics")},
}
REMAINDER = {
    "certificate": {"combination_certificate", "inverse_norm_premise_known_limitation_witness",
                    "kd5_preview_maximum_enclosure", "represented_gap_publication",
                    "rt_a3_constant_effort_source_receipt"},
    "pressure-free": {"op1a_operand_standing", "op1b_difference_basis", "op_mf_held_status",
                      "pf_timoshenko_envelopes", "pf_timoshenko_references", "pf_timoshenko_runtime",
                      "pressure_free_byte_identity", "source_block_recovery"},
}
RUNNER = {
    "src/reader_binding.rs": "verdict reader", "src/redaction_binding.rs": "redaction binding",
    "tests/del1005_package_witness.rs": "report package", "tests/modal_cli.rs": "modal reader",
    "tests/object_form_cli.rs": "report package positional records", "tests/reader_cli.rs": "read command",
    "tests/refused_package_ids.rs": "report package identifiers", "tests/size_hangers_cli.rs": "hanger sizing",
    "tests/user_release_runner_refused.rs": "report package release control",
}


# Why: Some inputs moved a second time when D-1 closed. Verify both renames against their respective trees.
BEFORE_RECORDS = "42e0bd9970aa6f8a10626aef10148bbedf56371f"
MODEL = "product/crates/model-records/"
SOLVER = "product/crates/case-solving/"
CORPUS = "tests/fixtures/temperature_identity/canonical_decimal_repr_corpus.txt"
SECOND = {SOLVER + "src/" + file: MODEL + "src/records/" + file.replace("temperature/", "")
          for file in ("case_state/input.rs", "case_state/temperature/canonical_decimal.rs",
                       "document_members.rs", "model_settings.rs", "operating_conditions.rs", "spectra.rs")}
SECOND[SOLVER + CORPUS] = MODEL + CORPUS
SECOND["product/crates/units/schema_vocabulary.py"] = "product/runner/verification/schema_vocabulary.py"


def mapping(crate, rel):
    target = UNITS[crate]
    if rel == "Cargo.lock":
        return None, "workspace lock"
    if crate == "units" and rel.endswith(".md") and rel.startswith("_run_records/"):
        return None, "historical non-source document"
    if crate == "product_physics":
        if rel == "src/modal.rs" or rel.startswith("src/modal/"):
            return None, "D-4 modal"
        if rel == "src/source_admission.rs":
            return None, "P-18b sizing parser"
        for reason, tests in REMAINDER.items():
            if Path(rel).parent == Path("tests") and rel.endswith(".rs") and Path(rel).stem in tests:
                return None, "P-67 " + reason
        if rel == "tests/fixtures/pressure_reference/SOURCE_ODWALL_EXPECTATIONS.json":
            return "product/reference/core/product_physics/" + rel, "already carried"
    if target == "runner":
        if rel in RUNNER:
            return None, "P-19a " + RUNNER[rel]
        return "product/runner/" + rel, "runner"
    if target == "solver-kernel" and crate != "solver/frame_kernel":
        name = Path(crate).name
        if rel == "Cargo.toml":
            return None, "one kernel manifest"
        if rel.startswith("src/"):
            rel = f"src/{name}/" + rel[4:]
        elif not rel.startswith("tests/"):
            rel = name + "/" + rel
    return f"product/crates/{target}/{rel}", target


def history(root, start, head, source, target, initial, *, seed=None):
    past = changeset.history(root, start, head)
    kinds = {changeset.git(root, "ls-tree", "--full-tree", start, "--", source).decode()[:3]} - {""}
    moves = []
    for commit, parents in past.parents.items():
        edges = [past.steps[p, commit] for p in parents]
        # Why: A move made inside a merge counts too. A merge with a line that has the target is no move.
        if edges and all(changeset.status(rows, target) == "A" for rows in edges):
            new = edges[0][target]
            gone = [rows[source] for rows in edges if changeset.status(rows, source) == "D" and rows[source].old == new.new]
            if gone:
                moves.append((commit, new))
                kinds.update({new.mode[:3], *(step.old_mode[:3] for step in gone)})
    if len(moves) != 1:
        raise ValueError(f"{target}: no unique exact rename from {source}")
    (moved, new), = moves
    if new.new != initial:
        raise ValueError(f"{target}: original blob did not move")
    # Why: A file and a link can hold the same bytes.
    if len(kinds) != 1 or any(changeset.status(rows, path) == "T" for rows in past.steps.values() for path in (source, target)):
        raise ValueError(f"{target}: a file became a link, or a link a file")
    if changeset.came_back(root, start, head, target, moved):
        raise ValueError(f"{target}: deleted and added again after the move from {source}")
    if seed:
        before = set(changeset.git(root, "rev-list", f"{seed}..{moved}").decode().split()) - {moved}
        if any(after in before and changeset.status(rows, target) in ("A", "M", "T") for (_, after), rows in past.steps.items()):
            raise ValueError(f"{target}: intervening stand-in")
    return moved


def tree(root, rev):
    output = changeset.git(root, "ls-tree", "-rz", "--full-tree", rev)
    return {path: header.split() for item in output.decode().split("\0") if item
            for header, path in [item.split("\t", 1)]}


LOAD_MAPPING = {
    "diagnostic_from_primitive_load_error", "diagnostic_from_primitive_load_finding",
    "load_finding_diagnostic_code", "load_finding_affected_ref",
    "maps_primitive_load_finding_to_blocking_model_validation_diagnostic",
    "maps_missing_load_id_to_topology_diagnostic_with_stable_reference",
    "maps_axial_effect_missing_property_findings_to_topology_diagnostics",
    "maps_axial_effect_invalid_property_findings_to_numeric_diagnostics",
}


def diagnostic_items(source):
    tree = hygiene.parse_source("diagnostics.rs", source)
    for node in hygiene._walk(tree.root_node):
        if node.type == "function_item":
            name = node.child_by_field_name("name").text.decode()
            test = node.prev_named_sibling
            yield name, node.text, bool(test and test.text == b"#[test]"), node.start_point.row + 1


def trace_mapping(original, kernel, loads):
    before, kept, moved = (list(diagnostic_items(code)) for code in (original, kernel, loads))
    if {name for name, *_ in moved} != LOAD_MAPPING or len(moved) != len(LOAD_MAPPING):
        raise ValueError("wrong load diagnostic symbols")
    if any(name in LOAD_MAPPING for name, *_ in kept):
        raise ValueError("duplicate load diagnostic in the kernel")
    if Counter(item[:3] for item in before) != Counter(item[:3] for item in kept + moved):
        raise ValueError("changed diagnostic function or test")
    lines = {name: line for name, _, _, line in before}
    return [(name, lines[name], line) for name, _, _, line in moved]


def audit(root, head, *, patches=False):
    base, candidate = tree(root, BASELINE), tree(root, head)
    mapping_rows = trace_mapping(
        changeset.git(root, "cat-file", "blob", f"{BASELINE}:core/solver/diagnostics/src/lib.rs"),
        changeset.git(root, "cat-file", "blob", f"{head}:product/crates/solver-kernel/src/diagnostics/lib.rs"),
        changeset.git(root, "cat-file", "blob", f"{head}:product/crates/loads/src/load_diagnostics.rs"),
    )
    for symbol, before, after in mapping_rows:
        print(f"{symbol} diagnostics/src/lib.rs:{before} -> loads/src/load_diagnostics.rs:{after}", file=sys.stderr)
    moved = departures.parse(structure.source(root, head))["D-1", "DEL-05-01"].state == "closed"
    second = SECOND if moved else {}
    interim = tree(root, BEFORE_RECORDS) if moved else {}
    files = {}
    targets = set()
    for crate in UNITS:
        prefix = "core/" + crate + "/"
        for source in sorted(path for path in base if path.startswith(prefix)):
            target, reason = mapping(crate, source[len(prefix):])
            if target:
                if target in targets or source in candidate or second.get(target, target) not in candidate:
                    raise ValueError(f"ambiguous move {source} -> {target}")
                targets.add(target)
            elif candidate.get(source) != base[source]:
                raise ValueError(f"changed original at {source}")
            files[source] = target, reason

    if (len(files), len(targets)) != (696, 624):
        raise ValueError("unexpected original population or move count")

    def verify(source):
        target, reason = files[source]
        if not target:
            return source, "-", reason, ""
        end = BEFORE_RECORDS if target in second else head
        stamp = history(root, BASELINE, end, source, target, base[source][2],
                        seed=None if reason == "already carried" else SEED)
        if target in second:
            stamp = history(root, BEFORE_RECORDS, head, target, second[target], interim[target][2])
            target = second[target]
        patch = ""
        if base[source] != candidate[target]:
            if not source.endswith((".rs", "Cargo.toml")) and source != "core/units/schema_vocabulary.py":
                raise ValueError(f"changed data at {target}")
            if patches:
                patch = changeset.git(root, "diff", "--no-ext-diff", base[source][2],
                                      candidate[target][2]).decode()
        return source, target, stamp, patch

    counts = Counter()
    with ThreadPoolExecutor(max_workers=2) as pool:
        for source, target, stamp, patch in pool.map(verify, files):
            print(source, target, stamp, sep="\t")
            if patch:
                print(patch, end="")
            counts["left" if target == "-" else "moved"] += 1
    print(dict(counts), file=sys.stderr)


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--patches", action="store_true", help="include every changed hunk for source review")
    audit(ROOT, changeset.commit(ROOT, "HEAD"), patches=parser.parse_args().patches)
