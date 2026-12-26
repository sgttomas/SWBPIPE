"""Check that the change closing D-4 removes the replay route, and only that route (DEL-03-02 VER-020).

Run it on committed revisions before that change merges. The measurement report and the owner's referrals
are examined separately. Delete this file, its test and d4_compare.py after the removal has merged.
"""
import argparse
import json
import subprocess

from product.checks import changeset, departures, structure
from product.reference.capture.suites import ROOT
from .expected.population import require
from .history import tree

D4, D2 = departures.D4, ("D-2", "DEL-03-12")
RESULTS = "product/crates/results/src/"
SWITCH = "swbpipe_replay"
OWN = [f":(exclude)product/runner/verification/{n}" for n in ("d4_removal.py", "test_d4_removal.py")]


def names(path, source):
    return {m for m in departures.rust_items(path, source) if m.startswith("item:")}


def changed(root, base, head):
    """Name every changed path, following a file wherever it moves in the repository."""
    out = changeset.git(root, "diff", "--no-ext-diff", "--find-renames", "--name-status", "-z", base, head)
    fields = iter(out.decode().split("\0"))
    for status in fields:
        if status:
            old = next(fields)
            yield old, next(fields) if status[0] in "RC" else old


def check(root, measured, base, head):
    measured, base, head = (changeset.commit(root, r) for r in (measured, base, head))
    order(root, measured, base, head)
    before, after = (departures.parse(structure.source(root, r)) for r in (base, head))
    old, new = tree(root, base), tree(root, head)

    def read(revision, path):
        return changeset.git(root, "cat-file", "blob", f"{revision}:{path}")

    require(before[D4].state == "live" and after[D4].state == "closed", "this change does not close D-4")
    departures.check(before, after, set(new), read=lambda path: read(head, path))
    # Why: Later pieces still need the verifiers, and dropping a `mod` line alone would stop compiling them.
    for path in {p for p in old | new if p.startswith(RESULTS)} | before[D2].paths:
        require(old.get(path) == new.get(path), f"changed P-35a reader {path}")

    whole = before[D4].whole
    retired = {old[path][2] for path in whole}
    # Why: core/ keeps the original files, so only a copy that appears in this change is a fault.
    copies = [p for p, entry in new.items() if entry[2] in retired and old.get(p) != entry]
    require(not copies, f"copied D-4 file {copies}")
    route = {m for _, m in before[D4].shared if m.startswith("item:")}
    route.update(*(names(p, read(base, p)) for p in whole if p.endswith(".rs")))
    for source, path in changed(root, base, head):
        require(source not in whole or path not in new, f"moved D-4 file {source} to {path}")
        if path in new:
            require(new[path][0] != "120000", f"new symlink {path}")
            if path.endswith(".rs"):
                added = names(path, read(head, path)) - (names(path, read(base, path)) if path in old else set())
                require(not added & route, f"pasted D-4 definitions {sorted(added & route)} in {path}")
    try:
        found = changeset.git(root, "grep", "-lF", SWITCH, head, "--", "*.rs", "*.toml", "*.py", "*.json", *OWN)
    except subprocess.CalledProcessError as error:
        # Why: Git gives 1 when nothing matches. Any other failure has searched nothing.
        if error.returncode != 1:
            raise
    else:
        raise ValueError(f"remaining replay switch {found.decode().split()}")
    return dict(measured=measured, base=base, head=head, files=len(whole), definitions=len(route))


def order(root, measured, base, head):
    """No commit may delete a replay file before the measurement, on a side branch or in a merge."""
    def follows(earlier, later):
        return changeset.git(root, "merge-base", "--all", earlier, later).decode().split() == [earlier]

    require(follows(measured, base) and base != head and follows(base, head), "D-4 closes before the measurement")
    whole = departures.parse(structure.source(root, base))[D4].whole
    # Why: Without a diff against each parent Git omits deletions made by the merge itself.
    log = changeset.git(root, "log", "--full-history", "--diff-merges=separate", "--no-patch", "--no-renames",
                        "--diff-filter=DT", "--format=%H", f"{base}..{head}", "--", *sorted(whole))
    for commit in set(log.decode().split()):
        require(follows(measured, commit), f"premature removal on side branch {commit}")


def main(root=ROOT, argv=None):
    parser = argparse.ArgumentParser(description=__doc__)
    for name in ("measured", "base", "head"):
        parser.add_argument("--" + name, required=True)
    print(json.dumps(check(root, **vars(parser.parse_args(argv))), sort_keys=True))


if __name__ == "__main__":
    main()
