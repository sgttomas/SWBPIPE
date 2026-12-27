"""Trace the carried population to the original tree, independent of what moved."""
from concurrent.futures import ThreadPoolExecutor
from fnmatch import fnmatchcase
import csv
from pathlib import Path
import subprocess

from . import annular, bench, manifests, portions

HERE = Path(__file__).resolve().parents[1]
ROOT = HERE.parents[1]
BASE = manifests.BASE
SOURCE = "core/product_physics/tests/fixtures/pressure_reference/SOURCE_ODWALL_EXPECTATIONS.json"
PREFIX = "product/reference/"


def git(root, *args):
    return subprocess.check_output(["git", *args], cwd=root)


def tree(root, revision, *paths):
    raw = git(root, "ls-tree", "-r", "-z", revision, "--", *paths)
    entries = {}
    for line in raw.split(b"\0"):
        if line:
            metadata, path = line.split(b"\t", 1)
            entries[path.decode()] = metadata.split()[2].decode()
    return entries


def population(root):
    register = root / "execution/_Decomposition"
    with (register / "ReferenceClassification.csv").open() as stream:
        classes = list(csv.DictReader(stream))
    with (register / "EarlierVersionAccount.csv").open() as stream:
        account = {row["PartID"]: row for row in csv.DictReader(stream)}
    def location(key):
        return account[key]["LocationAtA47e75ffc9"]

    references, helper = location("P-64").split("; ")
    docs = "validation/caepipe_benchmark/models/cpb-g[234]-*.json"
    if docs.split("cpb-")[0] not in account["P-64"]["WhatChanges"] or "validation/caepipe_*" not in location("P-43c"):
        raise ValueError("review the changed model document population")
    paths = [references, helper, location("P-14b"), location("P-66"),
             *location("P-65").split(", "), SOURCE, bench.TRANSPORT]
    sources = tree(root, BASE, *paths)
    # Request only the authorized input names. No adjacent evaluation files.
    inputs = {k: v for k, v in tree(root, BASE, docs.split("cpb-")[0]).items() if fnmatchcase(k, docs)}
    if len(inputs) != 34 or any(p not in sources for p in (helper, SOURCE, bench.TRANSPORT)):
        raise ValueError("missing external inputs")
    sources.update(inputs)
    rows = {r["Location"]: r for r in classes if not r["Location"].startswith("validation/benchmarks/sparse_")}
    if sum(k.startswith(references) and r["CON02"].startswith("carries") for k,r in rows.items()) != 59:
        raise ValueError("changed reference classification")
    included, omitted = {}, {}
    for path, oid in sorted(sources.items()):
        reason = bench.excluded(path) or portions.excluded(path)
        if path.startswith(references):
            row = rows["/".join(path.split("/")[:3])]
            if not row["CON02"].startswith("carries"):
                reason = row["CON02"] + " — " + row["Reason"]
        if reason:
            omitted[path] = reason
        else:
            included[path] = oid
    for location, row in rows.items():
        if row["CON02"].startswith("carries") and not any(p.startswith(location + "/") for p in included):
            raise ValueError(f"no files carried from {location}")
    return included, omitted


def trace(root, source, base=BASE, *, head=None):
    """Require the original blob to move directly to its reference path."""
    from product.checks import changeset

    if head is None:
        head = changeset.commit(root, "HEAD")
    past = changeset.history(root, base, head)
    changeset.strict_moves(past, base, head, (source, PREFIX + source), past.first.get(source))


def check_excluded(root, base, head, omitted):
    """Check every parent where an excluded source disappeared, even if later restored."""
    from product.checks import changeset

    past = changeset.history(root, base, head)
    # Why: Git reports a rename over an existing destination as a deletion and a modification.
    for old in omitted:
        for _, new in past.destinations.get(old, ()):
            if new.startswith(PREFIX):
                raise ValueError(f"excluded source {old} renamed to {new}")
    for (parent, oid), rows in past.steps.items():
        if not any(rows[path].status == "D" for path in omitted.keys() & rows.keys()):
            continue
        # Why: Retain Git’s similarity test for an excluded file changed in the rename.
        raw = changeset.git(root, "-c", "diff.renameLimit=0", "diff-tree", "-r", "-z", "-M",
                            "--name-status", "--diff-filter=R", parent, oid)
        fields = raw.decode().split("\0")[:-1]
        for _, old, new in zip(fields[::3], fields[1::3], fields[2::3], strict=True):
            if new.startswith(PREFIX) and old in omitted:
                raise ValueError(f"excluded source {old} renamed to {new}")


def transform(path, original):
    return annular.adapt(path, portions.adapt(path, bench.adapt(path, original)))


def change_reason(path):
    if path.endswith("/SHA256SUMS"):
        return "refresh current digests and membership for the adapted package"
    if path in {annular.GENERATOR, annular.README}:
        return "retire earlier workflow, registry and limitations document bindings"
    reasons = {
        "benchmarks/nonlinear": "remove links to excluded policy and convergence observations",
        "benchmarks/numerical_integrity": "exclude the NP-B certificate counterexample",
        "benchmarks/numerical_robustness": "remove links to excluded product observations",
        "hand_calcs/mechanics": "exclude the retired mechanics pressure-thrust arithmetic",
        "hand_calcs/nonlinear": "remove the excluded convergence observations index",
        "references/exact_difference_basis": "exclude G-1 containment and G-2 admission readings",
        "references/exact_difference_basis_completed": "exclude gate and stiffness verdicts and X5",
        "references/op1b_difference_basis": "exclude the G-1 containment controls",
        "references/t4_i9": "remove references to excluded certificate pins",
    }
    return reasons["/".join(path.split("/")[1:3])]


def verify(root=ROOT):
    from product.checks import changeset

    head = changeset.commit(root, "HEAD")
    kept, omitted = population(root)
    reference = root / PREFIX
    manifests.verify(root, reference)
    original = tree(root, head, "validation/references", "validation/benchmarks",
                    "validation/witness", "validation/hand_calcs", "core/loads/user_loads",
                    "fixtures/reference_system", "tools/validation/pressure_elongation.py",
                    SOURCE, bench.TRANSPORT, "validation/caepipe_benchmark/models")
    for name, reason in omitted.items():
        print("excluded", name, reason)
        if name not in original or (reference / name).exists():
            raise ValueError(f"excluded file moved: {name}")
    heads = tree(root, head, *(PREFIX + p for p in ("validation", "core", "fixtures", "tools")))
    if heads.keys() != {PREFIX + path for path in kept}:
        raise ValueError(f"unexpected or missing paths: {heads.keys() ^ {PREFIX+p for p in kept}}")
    check_excluded(root, BASE, head, omitted)

    def check(pair):
        path, oid = pair
        if path in original or (reference / path).is_symlink():
            raise ValueError(f"invalid move {path}")
        trace(root, path, head=head)
        before = git(root, "cat-file", "blob", oid)
        after = (reference / path).read_bytes()
        if after != git(root, "cat-file", "blob", heads[PREFIX + path]):
            raise ValueError(f"uncommitted edit: {path}")
        if not path.endswith("/SHA256SUMS") and transform(path, before) != after:
            raise ValueError(f"unexpected content change: {path}")
        if before != after:
            print("changed", path, change_reason(path))
    with ThreadPoolExecutor(6) as pool:
        list(pool.map(check, kept.items()))
    return len(kept)
