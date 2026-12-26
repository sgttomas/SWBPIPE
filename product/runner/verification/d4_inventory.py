"""Inspect the live D-4 record before looking at a retirement candidate."""

import argparse
from functools import cache
import json
from pathlib import PurePosixPath
import re
import subprocess

from product.checks import changeset, departures, order, structure
from product.reference.capture.suites import ROOT
from .expected.population import require
from .history import tree

D4 = ("D-4", "DEL-03-02")
D2 = ("D-2", "DEL-03-12")
VERIFY = "product/runner/verification/"
SOLVER = "product/crates/case-solving/src/"
RESULTS = "product/crates/results/src/"
# Why: These ordinary definitions have callers even after the replay-only items leave their files.
ORDINARY = {
    "case_role": "InvocationToken",
    "combination_messages": "withheld_operands",
    "component_associations": "associations",
    "operating_conditions/codes": "OPERATING_CONDITION_SET_MISSING",
    "support_action": "acting",
    "joint": "disclose_pipe_annotations",
    "pressure_runtime": "selects_timoshenko",
}
# Why: The departure table names items, not every cfg, caller, test or build flag.
SWITCHES = r"swbpipe_replay|REPLAY_FULL_SPAN_ACTIONS|replaying[[:space:]]*[(]|solve_held_combinations"


def sites(root, revision, row):
    """Include build scripts, tests and moved sources outside the locations named in section 13."""
    modules = "|".join(sorted(re.escape(PurePosixPath(p).stem) for p in row.whole if p.endswith(".py")))
    imports = r"(^[[:space:]]*(from|import)[[:space:]].*[^[:alnum:]_]|verification[.])"
    pattern = SWITCHES + rf"|{imports}({modules})([^[:alnum:]_]|$)"
    try:
        lines = changeset.git(root, "grep", "--threads=2", "-nE", pattern, revision, "--",
                              "product/*.rs", "product/*.toml", "product/*.py", "product/*swbpipe-checks.json",
                              ":(exclude)" + VERIFY + "d4_inventory.py")
    except subprocess.CalledProcessError as error:
        if error.returncode != 1:
            raise
        return {}
    found = {}
    for line in lines.decode().splitlines():
        _, path, number, _ = line.split(":", 3)
        found.setdefault(path, []).append(int(number))
    return found


def snapshot(root, revision):
    """Read the record and its paths from the same immutable tree."""
    rows = departures.parse(structure.source(root, revision))
    files = tree(root, revision)

    @cache
    def read(path):
        require(path in files and files[path][0] in ("100644", "100755"), f"{revision}: missing source {path}")
        return changeset.git(root, "cat-file", "blob", files[path][2])

    require(D4 in rows and D2 in rows and rows[D2].state == "live", "missing D-4 or live D-2")
    for module, name in ORDINARY.items():
        path = SOLVER + module + ".rs"
        require("item:" + name in departures.rust_items(path, read(path)), f"missing shared helper {path} {name}")
    return rows, files, read


def verifiers(rows, files):
    """Keep P-35a's result readers distinct from the case-solving route being retired."""
    names = {"semantic_contract", "retained_precision", "physics_source", "source_blocks", "load_reference_source"}
    paths = {RESULTS + name + ".rs" for name in names} | rows[D2].paths
    paths.update(p for p in files if p.startswith(RESULTS + "preview_") and p.endswith(".rs"))
    require(paths <= files.keys(), "missing result verifier")
    return sorted(paths)


def inventory(root, revision, source):
    """Return the pre-deletion inventory, including shared markers and the P-35a verifier paths."""
    rows, files, read = source
    row = rows[D4]
    require(row.state == "live" and row.whole and row.shared, "expected a live D-4 before removal")
    departures.check({}, rows, set(files), read=read)
    for path in row.paths:
        read(path)
    flags = sites(root, revision, row)
    require(SOLVER + "lib.rs" in flags and VERIFY + "prepare.py" in flags, "missing replay switch or caller")
    return dict(revision=revision, whole=sorted(row.whole), items=sorted(row.shared), sites=flags,
                helpers=ORDINARY, verifiers=verifiers(rows, files))


def live(root, revision):
    """Read and validate the complete inventory at one live revision."""
    return inventory(root, revision, snapshot(root, revision))


def transition(before, after, files, candidates, read, stale, moved):
    """Check every departure, including shared items in renamed files."""
    require(before[D4].state == "live", "expected a live D-4 base")
    require(after[D4].state == "closed", "retirement must close D-4")
    require(before[D2] == after[D2], "P-35a verifier inventory changed during retirement")
    require(not stale, f"remaining replay selectors or callers: {sorted(stale)}")
    # Why: A directory replaced by a symlink makes all the files below it vanish from ls-tree.
    for row in before.values():
        for path in row.paths:
            file = PurePosixPath(path)
            for part in (file, *file.parents):
                entry = candidates.get(str(part))
                require(not entry or entry[0] != "120000", f"symlink on former departure path {part}")
    retired = {files[path][2] for path in before[D4].whole}
    copies = [path for path, (_, _, blob) in candidates.items() if blob in retired and path.startswith("product/")]
    require(not copies, f"surviving D-4 file: {copies}")
    departures.check(before, after, set(candidates), read=read, renames=moved)


def later_steps(read):
    """The comparison must isolate D-4 from changes to certification or source recovery."""
    lib = read(SOLVER + "lib.rs")
    for module in ("combination_certificate", "membrane_publication_range", "formation_guard", "source_recovery"):
        require(read(SOLVER + module + ".rs"), f"premature removal of {module}")
    for site in (b"combination_certificate::publish", b"Step::Evidence", b"Step::SourceRecovery"):
        require(site in lib, f"premature removal of {site.decode()}")


def check_order(root, measured, base, head):
    """A merge after measurement must not conceal deletion on an earlier side branch."""
    def ancestor(earlier, later):
        return changeset.git(root, "merge-base", "--all", earlier, later).decode().split() == [earlier]

    require(ancestor(measured, base), "premature D-4 retirement before the measured revision")
    require(base != head and ancestor(base, head), "expected a distinct retirement after the live base")
    old = departures.parse(structure.source(root, measured))[D4]
    require(old.state == "live", "measurement did not precede D-4 deletion")
    # Why: Without a diff against each parent Git omits deletions made by the merge itself.
    removed = changeset.git(root, "log", "--full-history", "--diff-merges=separate", "--no-patch", "--no-renames",
                            "--diff-filter=DT", "--format=%H", f"{base}..{head}", "--", *sorted(old.paths))
    for commit in set(removed.decode().split()):
        require(ancestor(measured, commit), f"premature removal on side branch {commit}")


def retirement(root, measured, base, head):
    """Check history against the integrated measurement revision supplied by the integrator.

    The revision establishes order. The measurement report and the owner's referrals are
    examined separately, outside Git. No tree inspection can establish their delivery.
    """
    measured, base, head = (changeset.commit(root, name) for name in (measured, base, head))
    check_order(root, measured, base, head)
    measured_rows, _, read_measurement = snapshot(root, measured)
    for name in ("measurement", "measurement_references", "measurement_report", "measurement_controls"):
        require(read_measurement(VERIFY + name + ".py"), "missing pre-removal measurement driver")
    previous = snapshot(root, base)
    before, files, _ = previous
    require(measured_rows[D4].state == "live" and measured_rows[D4] == before[D4],
            "D-4 inventory changed before the retirement")
    report = inventory(root, base, previous)
    after, candidates, read = snapshot(root, head)
    later_steps(previous[2])
    later_steps(read)
    for path in report["verifiers"]:
        require(files[path] == candidates.get(path), "changed P-35a reader " + path)
    diff = changeset.git(root, "diff", "--no-ext-diff", "--find-renames", "--diff-filter=R",
                         "--name-status", "-z", base, head, "--", "product")
    fields = iter(diff.decode().rstrip("\0").split("\0") if diff else ())
    origin = order._location(structure.source(root, base), before)
    target = order._location(structure.source(root, head), after)
    moved = {old: (new, origin(old) == target(new)) for _, old, new in zip(fields, fields, fields, strict=True)}
    transition(before, after, files, candidates, read, sites(root, head, before[D4]), moved)
    return dict(report, measured=measured, head=head)


def main(root=ROOT, argv=None):
    """Report source and history only. The separate run checks still require their original inputs."""
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--base", required=True)
    parser.add_argument("--measured")
    parser.add_argument("--head")
    args = parser.parse_args(argv)
    if bool(args.head) != bool(args.measured):
        parser.error("give both --measured and --head to check retirement")
    if args.head:
        result = retirement(root, args.measured, args.base, args.head)
    else:
        result = live(root, changeset.commit(root, args.base))
    print(json.dumps(dict(result, scope="source and history only"), sort_keys=True))


if __name__ == "__main__":
    main()
