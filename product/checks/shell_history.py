"""Compare every product file's Git history with the earlier window allocation."""
from collections import defaultdict
from concurrent.futures import ThreadPoolExecutor
from pathlib import Path
import tempfile
import unittest
from unittest.mock import patch

from product.checks import changeset, structure
from product.checks.lineage import BASELINE
from product.runner.verification.history import history, tree


DESKTOP = "apps/desktop/"
FEATURES = DESKTOP + "src/features/"
SHELL = "product/window/shell/"
SUMMARIES = ("KeyResults", "ResultsHeadline", "resultsHeadlineValues", "DisplacementExtremes", "useKeyResultsSession")


def population(earlier, rows):
    if "contextMenu/" not in rows["P-53"] or "solve/" not in rows["P-55"] or "KeyResults" not in rows["P-37b"]:
        raise ValueError("Check the earlier shell, solve and results allocations")
    left = rows["P-57"].removeprefix(FEATURES + " (").removesuffix(")").split(", ")
    if len(set(left)) != 20:
        raise ValueError("Check the twenty excluded panel locations")
    names = [DESKTOP + name for name in (
        "src/design/tokens.json", "src/design/tokens.test.ts", "src/design/TOKENS_SOURCE.md",
        "src/tokens.css", "scripts/generate-tokens.mjs")]
    menu = {name for name in earlier if name.startswith(FEATURES + "workspace/contextMenu/")}
    solve = {name for name in earlier if name.startswith(FEATURES + "solve/")}
    results = ("ResultsPanel", "NativeResultsPanel", "resultSort", "resultsNavigator")
    if any(name not in rows["P-37a"] for name in (*results, "result-export/")):
        raise ValueError("Check the earlier result table allocation")
    tables = {name for name in earlier if name.startswith(FEATURES + "results/")
              and Path(name).name.split(".")[0] in results}
    writers = {name for name in earlier if name.startswith(FEATURES + "result-export/")}
    if (len(tables), len(writers)) != (13, 26):
        raise ValueError("Check the results table and CSV populations")
    summaries = {name for name in earlier if name.startswith(FEATURES + "results/") and Path(name).name.startswith(SUMMARIES)}
    if not set(names) <= earlier.keys() or (len(menu), len(solve), len(summaries)) != (5, 13, 11):
        raise ValueError("Check the earlier file populations")
    excluded = summaries.copy()
    for folder in left:
        matches = {name for name in earlier if name.startswith(FEATURES + folder + "/")}
        if not matches:
            raise ValueError("No earlier files for excluded panel " + folder)
        excluded.update(matches)
    files = {name for name in earlier if name.startswith(FEATURES + "model-file/")}
    if len(files) != 15 or FEATURES + "model-file/" not in rows["P-27"]:
        raise ValueError("Check the earlier model-file panel allocation")
    return set(names) | menu | solve | files | tables | writers, excluded


def sources(root, head, path):
    records = changeset.git(root, "log", "--follow", "--name-status", "-z", "--format=",
                            f"{BASELINE}..{head}", "--", path).decode().split("\0")
    names = {name for name in records if name.startswith(DESKTOP)}
    # Why: Git can follow a reused path past a deletion to a move that belonged to an earlier file.
    if names and path.startswith(SHELL) and {"A", "D", "T"}.intersection(records):
        raise ValueError(f"Interrupted shell history at {path}")
    return names


def check_transfer(root, head, old, current, initial):
    first = SHELL + old.removeprefix(DESKTOP)
    moved = history(root, BASELINE, head, old, first, initial)
    last = moved
    if first != current:
        last = history(root, moved, head, first, current, initial)
        uninterrupted(root, moved, last + "^", first)
    uninterrupted(root, last, head, current)
    return moved


def uninterrupted(root, start, end, path):
    # Why: Following the rename on one parent can hide a replacement on the other parent.
    gaps = changeset.git(root, "log", "--full-history", "--ancestry-path", "--no-renames",
                         "--diff-merges=combined", "--name-only", "--format=", "--diff-filter=ADT",
                         f"{start}..{end}", "--", path)
    if gaps.strip():
        raise ValueError(f"Interrupted shell history at {path}")


def check_mapping(required, excluded, traces):
    found = defaultdict(list)
    for destination, names in traces:
        for source in names:
            if source in excluded:
                raise ValueError(f"{destination} carries excluded {source}")
            if source in required:
                if not destination.startswith(SHELL):
                    raise ValueError(f"{source} moved outside the shell to {destination}")
                found[source].append(destination)
    for source in sorted(required):
        if len(found[source]) != 1:
            raise ValueError(f"Expected one destination for {source}, found {found[source]}")
    return {source: targets[0] for source, targets in found.items()}


class ShellHistory(unittest.TestCase):
    def test_a_recreated_path_does_not_continue_the_carried_history(self):
        with tempfile.TemporaryDirectory() as directory:
            root = Path(directory)

            def git(*args):
                return changeset.git(root, "-c", "user.name=Trial", "-c", "user.email=trial@example.invalid",
                                     "-c", "commit.gpgsign=false", *args).decode().strip()

            original = DESKTOP + "src/design/tokens.json"
            current = SHELL + "src/design/tokens.json"
            git("init", "-q")
            (root / original).parent.mkdir(parents=True)
            (root / original).write_text("original\n")
            git("add", original)
            git("commit", "-qm", "Original")
            with patch(__name__ + ".BASELINE", git("rev-parse", "HEAD")):
                (root / current).parent.mkdir(parents=True)
                git("mv", original, current)
                git("commit", "-qm", "Move")
                self.assertEqual(sources(root, "HEAD", current), {original})
                moved = git("rev-parse", "HEAD")
                initial = git("rev-parse", f"{moved}:{current}")
                self.assertEqual(check_transfer(root, moved, original, current, initial), moved)
                git("switch", "-qc", "replacement")
                git("rm", "-q", current)
                git("commit", "-qm", "Remove")
                (root / current).parent.mkdir(parents=True, exist_ok=True)
                (root / current).write_text("original\n")
                git("add", current)
                git("commit", "-qm", "Recreate")
                with self.assertRaisesRegex(ValueError, "tokens.json"):
                    sources(root, "HEAD", current)
                (root / current).write_text("edited replacement\n")
                git("commit", "-qam", "Edit the replacement")
                git("switch", "-q", "--detach", moved)
                git("commit", "--allow-empty", "-qm", "Independent work")
                git("merge", "-q", "--no-ff", "replacement", "-m", "Merge replacement")
                with self.assertRaisesRegex(ValueError, "tokens.json"):
                    check_transfer(root, "HEAD", original, current, initial)

    def test_carried_files_and_exclusions(self):
        root = Path(__file__).resolve().parents[2]
        head = changeset.git(root, "rev-parse", "HEAD").decode().strip()
        earlier = tree(root, BASELINE)
        files = tree(root, head)
        required, excluded = population(earlier, structure.earlier_locations(root, head))
        product = [path for path in files if path.startswith("product/")]
        with ThreadPoolExecutor(max_workers=4) as pool:
            traces = pool.map(lambda path: (path, sources(root, head, path)), product)
            found = check_mapping(required, excluded, traces)
        for old, current in found.items():
            first = SHELL + old.removeprefix(DESKTOP)
            moved = check_transfer(root, head, old, current, earlier[old][2])
            at_move = tree(root, moved)
            self.assertEqual(at_move[first], earlier[old], old)
            self.assertNotIn(old, at_move)
        for path in ("src/design/tokens.json", "src/tokens.css"):
            old = DESKTOP + path
            self.assertEqual(files[found[old]], earlier[old], old)

    def test_wrong_locations_missing_multiply_carried_and_excluded(self):
        name = "sample.tsx"
        moved = (SHELL + name, {name})
        for traces, reason in [
            ([], "one destination"),
            ([("product/window/view3d/" + name, {name})], "outside the shell"),
            ([moved, (SHELL + "second", {name})], "one destination"),
            ([moved, ("product/other", {"forbidden"})], "carries excluded"),
        ]:
            with self.assertRaisesRegex(ValueError, reason):
                check_mapping({name}, {"forbidden"}, traces)
