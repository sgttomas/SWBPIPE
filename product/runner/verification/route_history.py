"""Audit the carried files and shared helper origins at the one-route change."""
import argparse
from collections import Counter
from concurrent.futures import ThreadPoolExecutor
import csv
from io import StringIO
import re

from product.checks.changeset import commit, git
from product.checks.lineage import BASELINE
from product.reference.capture.suites import ROOT
from .expected.population import require
from .history import SECOND, SOLVER, mapping, tree

BASE = "1a090f69a5a46c5c0cad17f37f91b2557d028b38"
ACCOUNT = "execution/_Decomposition/EarlierVersionAccount.csv"
CARRIED = {"P-06": 1, "P-07a": 7, "P-07b": 1, "P-08": 2, "P-11b": 1,
           "P-19a": 57, "P-21b": 4, "P-67": 146}
# Why: Fix the helper blocks from the earlier source, independently of what survives in the new modules.
HELPERS = {
    "case_role": ("held_status", [(35, 35), (73, 84), (527, 541)]),
    "combination_messages": ("preview_physics", [(856, 891)]),
    "component_associations": ("preview_physics", [(181, 184), (370, 430)]),
    "operating_conditions/codes": ("operating_conditions/resolution", [(25, 44)]),
    "support_action": ("imposed_motion", [(36, 37), (60, 65), (67, 87), (99, 119), (130, 134),
                                          (160, 181), (183, 184)]),
}
HUNK = re.compile(rb"^@@ -(\d+)(?:,(\d+))? \+(\d+)(?:,(\d+))? @@", re.M)
BLAME = re.compile(rb"^([a-f0-9]{40}) (\d+) (\d+)(?: \d+)?$", re.M)
# Why: Different alignments can assign a repeated #[test] or closing brace to two different source lines.
DIFF = ("-c", "diff.algorithm=histogram", "-c", "diff.indentHeuristic=true")


def population(root, base, original):
    account = git(root, "show", f"{base}:{ACCOUNT}").decode()
    paths = {}
    counts = Counter()
    for row in csv.DictReader(StringIO(account)):
        part = row["PartID"]
        if part not in CARRIED:
            continue
        location = row["LocationAtA47e75ffc9"]
        prefix, sep, names = location.partition("/src/")
        patterns = [prefix + sep + name for name in re.split(", | and ", names.strip())] if sep else [location]
        for pattern in patterns:
            files = [s for s in original if s.startswith(pattern)] if pattern.endswith("/") else [pattern]
            require(files and all(f in original for f in files), "missing earlier source " + pattern)
            for source in files:
                crate = "runner/headless" if part == "P-19a" else "product_physics"
                first, _ = mapping(crate, source.removeprefix("core/" + crate + "/"))
                if first:
                    target = SECOND.get(first, first)
                    require(target not in paths, "duplicate carried file " + target)
                    paths[target] = (source, first)
                    counts[part] += 1
    require(counts == CARRIED, f"changed carried population {counts}")
    return paths


def follow(root, head, source, first, target, original):
    """Verify the renames and reject replacement even if an earlier rename still appears in the log."""
    log = git(root, "log", "--follow", "--find-renames=100%", "--format=", "--raw", "--no-abbrev",
              f"{BASELINE}..{head}", "--", target)
    path = target
    renames = []
    for line in log.decode().splitlines():
        header, *names = line.split("\t")
        _, _, previous, current, kind = header.split()
        require(names[-1] == path and kind in ("M", "R100"), "broken history of " + target)
        if kind == "R100":
            path = names[0]
            renames.append(path)
            if path == source:
                require(previous == current == original, "changed original move for " + target)
    expected = [source] if first == target else [first, source]
    require(renames == expected, f"lost history {source} -> {target}")


def origins(root, revision, path):
    rows = git(root, *DIFF, "blame", "--root", "--porcelain", revision, "--", path)
    return [sha for sha, _, _ in BLAME.findall(rows)]


def unchanged(old, new, patch, path):
    """Match the unchanged portions of zero-context Git hunks, including insertions at line zero."""
    i = j = checked = 0
    for left, removed, right, added in HUNK.findall(patch) + [(len(old), b"0", len(new), b"0")]:
        removed, added = int(removed or 1), int(added or 1)
        a, b = int(left) - bool(removed), int(right) - bool(added)
        require(0 <= a - i == b - j, "inconsistent diff for " + path)
        for offset in range(a - i):
            if old[i + offset] != new[j + offset]:
                raise ValueError(f"{path}:{j + offset + 1} changed blame from base line {i + offset + 1}")
        checked += a - i
        i, j = a + removed, b + added
    require(checked, "no surviving lines in " + path)
    return checked


def helper_origins(root, start, revision, path, earlier):
    data = git(root, *DIFF, "blame", "--line-porcelain", "-C20", f"{start}..{revision}", "--", path)
    files = re.findall(rb"^filename (.*)$", data, re.M)
    return {int(old): int(new) for (sha, old, new), file in zip(BLAME.findall(data), files, strict=True)
            if sha.decode() == start and file.decode() == earlier}


def helpers(root, base, head):
    src = SOLVER + "src/"
    paths = [src + name + ".rs" for name in HELPERS]
    moves = git(root, "log", "--format=%H", "--no-renames", "--diff-filter=A",
                f"{base}..{head}", "--", *paths).decode().splitlines()
    require(len(moves) == 1, "missing, split or repeated helper extraction")
    move, = moves
    counts = {}
    for target, (source, blocks) in HELPERS.items():
        path = src + target + ".rs"
        earlier = f"core/product_physics/src/{source}.rs"
        lines = git(root, "show", f"{BASELINE}:{earlier}").splitlines()
        moved = {line for start, end in blocks for line in range(start, end + 1)}
        code = {n for n in moved if lines[n - 1].strip() and not lines[n - 1].lstrip().startswith(b"//")}
        extracted = helper_origins(root, BASELINE, move, path, earlier)
        require(moved <= extracted.keys(), f"{move} {path} lost {source}.rs lines {sorted(moved - extracted.keys())}")
        # Why: Removing comments splits short enum variants into fragments below Git's copy threshold.
        if head != move:
            retained = helper_origins(root, move, head, path, path)
            lost = [n for n in sorted(code) if extracted[n] not in retained]
            require(not lost, f"{head} {path} lost {source}.rs lines {lost}")
        if target == "support_action":
            for revision in {move, head}:
                actual = git(root, "show", f"{revision}:{path}").splitlines()
                for n in (66, 182):
                    require(b"pub(crate) " + lines[n - 1] in actual, f"{path} changed {source}.rs:{n} beyond visibility")
        counts[target] = dict(extracted=len(moved), code=len(code))
    preload = git(root, "show", f"{head}:{src}spring_preload.rs")
    for name in ("UNSIGNED_OPERAND", "OPERAND_MIXED", "REQUIRES_SOLVE"):
        require(f"combination_messages::CONSTANT_EFFORT_{name}".encode() in preload,
                f"spring preload lost shared code {name}")
    return dict(move=move, origins=counts)


def audit(root, base, head, *, verbose=False):
    git(root, "merge-base", "--is-ancestor", BASELINE, base)
    git(root, "merge-base", "--is-ancestor", base, head)
    original, before, after = (tree(root, rev) for rev in (BASELINE, base, head))
    paths = population(root, base, original)

    def verify(target):
        source, first = paths[target]
        require(target in before and target in after, "missing carried file " + target)
        old, new = before[target][2], after[target][2]
        follow(root, head, source, first, target, original[source][2])
        patch = b"" if old == new else git(root, *DIFF, "diff", "--no-ext-diff", "--no-textconv", "--no-color",
                                           "--unified=0", "--inter-hunk-context=0", old, new, "--")
        count = unchanged(origins(root, base, target), origins(root, head, target), patch, target)
        return source, target, count

    with ThreadPoolExecutor(max_workers=2) as pool:
        results = list(pool.map(verify, sorted(paths)))
    if verbose:
        for row in results:
            print(*row, sep="\t")
    return dict(base=base, head=head, files=len(results), unchanged=sum(row[2] for row in results),
                helpers=helpers(root, base, head))


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--base", default=BASE)
    parser.add_argument("--head", default="HEAD")
    parser.add_argument("--verbose", action="store_true", help="show each earlier path, target and unchanged line count")
    args = parser.parse_args()
    print(audit(ROOT, commit(ROOT, args.base), commit(ROOT, args.head), verbose=args.verbose))
