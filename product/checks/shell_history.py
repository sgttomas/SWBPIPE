"""Compare every product file's Git history with the earlier window allocation."""
from collections import defaultdict
from concurrent.futures import ThreadPoolExecutor
import os
from pathlib import Path
import tempfile
import unittest
from unittest.mock import patch

from product.checks import changeset, hygiene, structure
from product.checks.lineage import BASELINE
from product.runner.verification.history import history, tree
from product.window.shell.test import entry_history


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


def registry_code(source):
    # Why: A panel can share a change with new prop types without changing how panels register.
    tree = hygiene.parse_source("panels.ts", source)
    return [node.text for node in tree.root_node.named_children
            if not (node.type == "export_statement" and
                    [part.type for part in node.named_children] == ["type_alias_declaration"])]


def check_case_registration(root, base, head):
    # Why: The panel's own addition check cannot protect every later edit to the host.
    feature = SHELL + "src/features/case-load/"
    manifest = feature + "panel.json"
    if not changeset.git(root, "diff", "--no-renames", "--name-only", "--diff-filter=A",
                         base, head, "--", manifest):
        return
    protected = ("index.ts", "package.json", "tsconfig.json", "scripts/", "src/start.tsx", "src/generated/")
    changed = changeset.git(root, "diff", "--name-only", "--no-renames", base, head,
                            "--", *(SHELL + name for name in protected))
    if changed:
        raise ValueError("Changed shell entry or discovery files: " + changed.decode().strip())
    registry = SHELL + "src/panels.ts"
    before, after = (registry_code(changeset.git(root, "show", revision + ":" + registry))
                     for revision in (base, head))
    if before != after:
        raise ValueError("Changed panel registration code in " + registry)
    references = changeset.git(root, "diff", "--name-only", "--no-renames",
                               "-G", r"case-load|CaseLoadPanel|Cases and loads|\.case-entry",
                               base, head, "--", SHELL, ":(exclude)" + feature,
                               ":(exclude)" + SHELL + "test/", ":(exclude)**/*.test.*",
                               ":(exclude)**/*.md", ":(exclude)**/swbpipe-checks.json")
    if references:
        raise ValueError("The host names the case panel in " + references.decode().strip())


class PanelRegistration(unittest.TestCase):
    def test_the_case_panel_uses_the_existing_entry_point(self):
        root = Path(__file__).resolve().parents[2]
        event = os.environ.get("GITHUB_EVENT_NAME", "local")
        base, head = changeset.revisions(root, event, os.environ.get("BASE_SHA", "HEAD^1"), "HEAD")
        check_case_registration(root, base, head)

    def test_registration_in_another_commit_is_still_registration(self):
        with tempfile.TemporaryDirectory() as folder:
            root = Path(folder)
            shell = root / SHELL
            changeset.git(root, "init", "-q")

            def snapshot():
                changeset.git(root, "add", "-A")
                return changeset.git(root, "write-tree").decode().strip()

            (shell / "src").mkdir(parents=True)
            registry = shell / "src/panels.ts"
            registry.write_text("export type Props = { id: string };\nexport const panels = [];\n")
            for name in ("index.ts", "package.json", "tsconfig.json", "src/styles.css"):
                (shell / name).write_text("")
            base = snapshot()
            feature = shell / "src/features/case-load"
            feature.mkdir(parents=True)
            (feature / "panel.json").write_text('{"id":"case-load"}')
            registry.write_text("export type Props = { id: string; solve?: string };\nexport const panels = [];\n")
            check_case_registration(root, base, snapshot())
            for name, line in [
                ("index.ts", 'export { CaseLoadPanel } from "./src/features/case-load/CaseLoadPanel.js";'),
                ("package.json", '{"imports":{"#loads":"./src/features/case-load/CaseLoadPanel.tsx"}}'),
                ("tsconfig.json", '{"compilerOptions":{"paths":{"#loads":["./src/features/case-load"]}}}'),
                ("src/panels.ts", 'import("./features/case" + "-load/panel.json");'),
                ("src/panels.ts", 'panels.find(p => p.title === "Cases and loads");'),
                ("src/styles.css", '.case-entry { display: none }'),
            ]:
                source = shell / name
                previous = source.read_text()
                source.write_text(previous + line + "\n")
                with self.subTest(name=name, line=line), self.assertRaisesRegex(ValueError, name):
                    check_case_registration(root, base, snapshot())
                source.write_text(previous)


class ShellHistory(unittest.TestCase):
    def test_model_browser_and_shared_selection(self):
        root = Path(__file__).resolve().parents[2]
        head = changeset.git(root, "rev-parse", "HEAD").decode().strip()
        rows = structure.earlier_locations(root, head)
        before, after = tree(root, BASELINE), tree(root, head)
        targets = {}
        for key, folder, count in [("P-49", "product/window/tables/src/engineering/", 17),
                                   ("P-51", SHELL + "src/features/model-tree/", 28)]:
            paths = [path for path in before if path.startswith(rows[key]) and not path.startswith(rows["P-50"])]
            self.assertEqual(len(paths), count, key)
            targets.update({path: folder + path.removeprefix(rows[key]) for path in paths})
        state = ("selectionState.ts", "selectionState.test.ts", "selectionSessionState.ts")
        for name in state:
            targets[FEATURES + "workspace/" + name] = SHELL + "src/features/workspace/" + name
        moves = {}
        for old, current in targets.items():
            self.assertIn(current, after)
            self.assertNotIn(old, after)
            moved = history(root, BASELINE, head, old, current, before[old][2])
            if moved not in moves:
                moves[moved] = tree(root, moved)
            self.assertEqual(moves[moved][current], before[old], current)
            self.assertNotIn(old, moves[moved])
            uninterrupted(root, moved, head, current)
            if Path(old).name in state:
                initial = changeset.git(root, "show", f"{BASELINE}:{old}")
                expected = initial.replace(b'from "../../types"', b'from "./modelSelection.js"')
                expected = expected.replace(b'from "./selectionState"', b'from "./selectionState.js"')
                expected = expected.replace(b'from "vitest"', b'from "../../test/selectionAssertions.js"')
                self.assertEqual(changeset.git(root, "show", f"{head}:{current}"), expected, current)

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
            traces = list(pool.map(lambda path: (path, sources(root, head, path)), product))
        found = check_mapping(required, excluded, traces)
        entry_history.check(root, head, earlier, files, traces)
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
