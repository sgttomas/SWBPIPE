"""Trace the forms and both preview guards, and find remnants of the discarded window."""
from collections import Counter, defaultdict
from contextlib import redirect_stdout
from fnmatch import fnmatchcase
from io import StringIO
from pathlib import Path
import json
import posixpath
import re
import subprocess
import tempfile
import unittest

from product.checks import changeset, structure
from product.checks.lineage import BASELINE
from product.runner.verification.history import history, tree

DESKTOP = "apps/desktop/src/"
FEATURES = DESKTOP + "features/"
SHELL = "product/window/shell/src/"
FORMS = SHELL + "features/"
GEOMETRY = FORMS + "geometry-tools/"


def population(earlier, rows):
    """Use the account's locations and the original Git tree, including tests."""
    folders = rows["P-54"].removeprefix(FEATURES + " (").removesuffix(")").split(", ")
    if len(set(folders)) != 16 or any(not folder.endswith("/") for folder in folders):
        raise ValueError("Expected the sixteen model entry folders")
    carried = {}
    for prefix, target in [(rows["P-49"], "product/window/tables/src/engineering/"),
                           (rows["P-51"], FORMS + "model-tree/"),
                           *((FEATURES + folder, FORMS + folder) for folder in folders)]:
        paths = [p for p in earlier if p.startswith(prefix) and not p.startswith(rows["P-50"])]
        if not paths:
            raise ValueError("No baseline entries at " + prefix)
        carried.update({p: target + p.removeprefix(prefix) for p in paths})

    panel, *directories = rows["X-09"].split(", ")
    queue = {panel}
    patterns = [FEATURES + d.removeprefix("features/") + "*" for d in directories]
    routing = [DESKTOP + "services/" + Path(p).name for p in rows["P-25a"].split(", ")]
    results, files = rows["P-37d"].split(" ", 1)
    excluded = set()
    for pattern in [*patterns, *routing, *(results + name for name in files.split(", "))]:
        found = {p for p in earlier if fnmatchcase(p, pattern)}
        if not found:
            raise ValueError("No baseline entries at " + pattern)
        (queue if pattern in patterns + routing else excluded).update(found)
    return carried, queue, queue | excluded


def exports(text):
    """The fixed baseline has declarations and single-line export lists."""
    for statement in re.findall(r"^export (.*)", text, re.MULTILINE):
        name = re.match(r"(?:async )?(?:function|type|const|class|interface|enum) (\w+)", statement)
        group = re.match(r"(?:type )?\{([^}]+)\}", statement)
        if name:
            yield name[1]
        elif group:
            yield from (part.strip().split()[-1] for part in group[1].split(",") if part.strip())
        else:
            raise ValueError("Unrecognised earlier export " + statement)


def name_sites(root, head, names):
    try:
        hits = changeset.git(root, "grep", "--threads=2", "-a", "-n", "-w", "-F", "-o", "-f", "-", head, "--", "product",
                             data="\n".join(sorted(names)).encode() + b"\n")
    except subprocess.CalledProcessError as error:
        if error.returncode == 1:
            return []
        raise
    return [line.split(":", 1)[1].rsplit(":", 2) for line in hits.decode().splitlines()]


def independent_path(path, token, files, origins, excluded):
    """The two panel tests and the self-weight barrel already had those names before transfer."""
    original = DESKTOP + path.removeprefix(SHELL)
    if path.startswith(SHELL) and original in origins and original not in excluded:
        return True
    return token == "index.ts" and path.endswith("/index.ts") and str(Path(path).with_name("package.json")) in files


def inspection(path, line, token, panel):
    if token == "index.ts":
        # The checkers name package roots, test inputs and the suffix used to resolve modules.
        return (path.startswith("product/checks/") and path.endswith((".py", ".md"))
                or path == "product/app/swbpipe-checks.json"
                or path == "product/window/shell/test/entry_history.py"
                or path.endswith(".test.tsx") and 'readFileSync("index.ts",' in line)
    if path == "product/checks/operation_transfer.py":
        return (token == Path(panel).name and "lineage.BASELINE," in line
                and line.strip().endswith(token + '")'))
    if path == "product/window/tables/test/layout-ancestry.mjs":
        return line.strip().startswith("assert.doesNotMatch(source,/") and line.strip().endswith("/,path);")
    return False


def exclusions(root, head, sources, panel, excluded, earlier, files, traces):
    blobs = {earlier[path][2]: path for path in excluded}
    symbols = {name for path in excluded for name in exports(sources[path])}
    names = symbols | {Path(path).name for path in excluded}
    names.update(Path(path).stem for path in excluded if Path(path).stem != "index")
    preview_names = set(exports("".join(sources[panel].splitlines(keepends=True)[30:67])))
    issues = []
    ancestry = dict(traces)
    for destination, origins in ancestry.items():
        for source in sorted(origins & excluded):
            print(f"Earlier window file {source} -> {destination}")
            if source != panel or destination != GEOMETRY + "previewPredicate.ts":
                issues.append(f"{destination} carries {source}")

    pattern = re.compile(r"\b(?:" + "|".join(map(re.escape, sorted(names, key=len, reverse=True))) + r")\b")
    for path, (_, _, oid) in files.items():
        if not path.startswith("product/"):
            continue
        if oid in blobs:
            issues.append(f"{path} copies {blobs[oid]}")
        for match in pattern.finditer(path):
            token = match.group()
            print(f"Earlier window path {path} matches {token}")
            if not independent_path(path, token, files, ancestry.get(path, ()), excluded):
                issues.append(f"{path} matches {token}")

    hits = name_sites(root, head, names)
    matched = {path: files[path][2] for path, _, _ in hits}
    # Rust already had these names independently. Require the actual line in the corresponding original file.
    originals = {}
    for path in matched:
        old = path.replace("product/crates/results/", "core/reporting/result_export/", 1)
        if old != path and old in earlier:
            originals[path] = earlier[old][2]
    data = changeset._blobs(root, set(matched.values()) | set(originals.values()))
    lines = {path: data[oid].decode(errors="replace").split("\n") for path, oid in matched.items()}
    prior = {path: Counter(data[oid].decode().split("\n")) for path, oid in originals.items()}
    established = set()
    for path, number, token in hits:
        print(f"Earlier window name {path}:{number} {token}")
        line = lines[path][int(number) - 1]
        if (path, number) in established:
            continue
        if path in prior and prior[path][line]:
            established.add((path, number))
            prior[path][line] -= 1
            continue
        if path in (GEOMETRY + "previewPredicate.ts", GEOMETRY + "previewGuard.ts") and token in preview_names:
            continue
        if not inspection(path, line, token, panel):
            issues.append(f"{path}:{number} uses {token}")
    if issues:
        raise ValueError("\n".join(issues))


CALL = re.compile(
    r"\b(?:queue(?:Batch|Intent)?|onQueue(?:Intent|Batch)|handleQueue\w*|use(?:Rich|ModelData|EngineChecked)Queue)"
    r"\s*(?:\?\.|!)?\s*\(|\bonQueue(?:Intent|Batch)\s*="
)


def callers(sources, queue):
    """Trace relative desktop imports and shared handler calls back to their consumers."""
    imports = defaultdict(set)
    direct = set()
    for path, text in sources.items():
        if path in queue:
            continue
        for specifier in re.findall(r'''(?:\bfrom\s*|\bimport\s*\(?\s*|\brequire\s*\(\s*)["'](\.[^"']+)["']''', text):
            module = posixpath.normpath(posixpath.join(posixpath.dirname(path), specifier)).removesuffix(".js")
            for suffix in ("", ".ts", ".tsx", "/index.ts", "/index.tsx"):
                if module + suffix in sources:
                    imports[module + suffix].add(path)
                    break
        if CALL.search(text):
            direct.add(path)
    reached = {handler: "shared handler" for handler in direct}
    for path in sorted(queue):
        for caller in imports[path]:
            reached[caller] = path
    pending = sorted(reached)
    for path in pending:
        for caller in sorted(imports[path]):
            if caller not in reached:
                reached[caller] = path
                pending.append(caller)
    return reached


def check_moves(root, head, earlier, files, traces, carried):
    origins = defaultdict(list)
    for destination, names in traces:
        for name in names & carried.keys():
            origins[name].append(destination)
    removed = {FORMS + "model-data/" + name for name in ("AssumptionsPanel.tsx", "ConstraintsPanel.tsx")}
    for old, path in carried.items():
        if old in files or origins[old] != ([] if path in removed else [path]):
            raise ValueError(f"{old} expected only at {path}, found {origins[old]}")
    # Why: The shell history check already verifies the exact transfers and later edits of the table and tree.
    folders = {old: path for old, path in carried.items()
               if not path.startswith(("product/window/tables/", FORMS + "model-tree/"))}
    first = next(old for old, path in folders.items() if path not in removed)
    moved = history(root, BASELINE, head, first, folders[first], earlier[first][2])
    transferred = tree(root, moved)
    parent = tree(root, moved + "^")
    for old, path in folders.items():
        if (path in parent or old in transferred or parent.get(old) != earlier[old]
                or transferred.get(path) != earlier[old]):
            raise ValueError(f"Expected the original {old} to move intact to {path}")
    gaps = changeset.git(root, "log", "--full-history", "--ancestry-path", "--no-renames",
                         "--diff-merges=combined", "--name-only", "--format=", "--diff-filter=ADT",
                         f"{moved}..{head}", "--", *folders.values())
    if sorted(gaps.decode().splitlines()) != sorted(removed) or removed.intersection(files):
        raise ValueError("Expected only the two DL-22 removals, found " + gaps.decode().strip())
    for old, path in folders.items():
        if path in removed:
            deletion, = changeset.git(root, "log", "--format=%H", "--diff-filter=D",
                                       f"{moved}..{head}", "--", path).decode().splitlines()
            history(root, BASELINE, deletion + "^", old, path, earlier[old][2])
            print(f"DL-22 {old} -> {moved}:{path} removed at {deletion}")


def split_paths(rows):
    panel = rows["X-09"].split(", ")[0]
    return [(panel, ((31, 67),), "previewPredicate.ts"),
            (FEATURES + "workspace/workspaceSession.ts", ((3358, 3368), (3673, 3673)), "previewGuard.ts")]


def separate(source, ranges):
    lines = source.splitlines(keepends=True)
    taken = {line for first, last in ranges for line in range(first, last + 1)}
    if max(taken) > len(lines):
        raise ValueError("Missing preview lines")
    return tuple(b"".join(row for i, row in enumerate(lines, 1) if (i in taken) == keep) for keep in (True, False))


def preview(root, head, source, ranges, name):
    start, target = SHELL + name, GEOMETRY + name
    original = changeset.git(root, "show", f"{BASELINE}:{source}")
    part, rest = separate(original, ranges)
    oid = changeset.git(root, "hash-object", "--stdin", data=part).decode().strip()
    move = history(root, BASELINE, head, start, target, oid)
    split = changeset.commit(root, move + "^")
    before = changeset.commit(root, split + "^")
    for revision, path, text in [(before, source, original), (split, source, rest), (split, start, part),
                                 (move, target, part), (move, source, original)]:
        if changeset.git(root, "show", f"{revision}:{path}") != text:
            raise ValueError(f"{source} {ranges} not split intact at {revision}:{path}")
    for revision, path in [(before, start), (split, target), (move, start)]:
        if changeset.git(root, "ls-tree", revision, "--", path):
            raise ValueError(f"Unexpected preview file {revision}:{path}")
    from product.checks.shell_history import uninterrupted
    uninterrupted(root, move, head, target)
    diffs = changeset.git(root, "log", "--reverse", "--format=%H", "--unified=0", "--no-color",
                          f"{move}..{head}", "--", target).decode().splitlines()
    trace = [line for line in diffs if re.fullmatch("[0-9a-f]{40}", line) or line.startswith("@@ ")]
    if not trace:
        raise ValueError("Missing adaptation of " + target)
    print(f"Preview {source} {ranges} -> {split}:{start} -> {move}:{target}", *trace, sep="\n")
    return split, move


def preview_consumers(root, head, paths):
    """Report the lines joining the two transferred guards to each form."""
    def read(path):
        return changeset.git(root, "show", f"{head}:{FORMS}{path}").decode()

    def locate(path, *markers):
        text = read(path)
        for marker in markers:
            lines = [str(i) for i, line in enumerate(text.splitlines(), 1) if marker in line]
            if not lines:
                raise ValueError(f"Missing preview link {marker} in {path}")
            print(f"Preview link {FORMS}{path}:{','.join(lines)} {marker}")
        return text

    original = [separate(changeset.git(root, "show", f"{BASELINE}:{path}"), ranges)[0].decode()
                for path, ranges, _ in paths]
    guards = set(exports(original[0])) & set(re.findall(r"(\w+)\(", original[1]))
    if len(guards) != 2:
        raise ValueError("Expected two earlier preview guard calls")
    predicates = sorted(name + "(" for name in guards)
    locate("geometry-tools/previewPredicate.ts", *predicates, "reconnect_pipe_run", "insert_bend_at_corner")
    guard = locate("geometry-tools/previewGuard.ts", "previewPredicate.js", *predicates)
    methods = [name + "(" for name in exports(guard)]
    if not methods:
        raise ValueError("The preview guard has no entry")
    locate("entry/controls.tsx", "previewGuard.js", *methods)
    locate("geometry-tools/GeometryToolsPanel.tsx", "entry/controls.js", "<Commit", "geometryDraft.js")
    locate("geometry-tools/geometryDraft.ts", "reconnect_pipe_run")
    locate("bend-authoring/BendAuthoringForms.tsx", "entry/controls.js", "<Commit", "insert_bend_at_corner")


def history_cycles(steps):
    """Find a person's identical change, undone then restored in two successive revisions."""
    states = defaultdict(list)
    click = None
    for row in steps:
        if "click" in row:
            click = row["click"]
        call = row.get("call", {})
        if call.get("tool") != "read_history" or call.get("via") != "engine":
            continue
        fields = row["toolCheck"]["fields"]
        model = fields["model"]
        if model != call["arguments"]["expected"]["model"]:
            raise ValueError("History read at another revision in " + row["id"])
        for key, operation in fields.items():
            if not key.endswith(".operation"):
                continue
            prefix, _, entry = key.partition(".changes.")
            target = fields.get(key.removesuffix("operation") + "target")
            number = fields.get(prefix + ".step")
            if not target or number != int(prefix.split(".")[1]) + 1 or fields.get(prefix + ".author") != "person":
                raise ValueError("Unbound operation in " + row["id"])
            states[(number, entry, operation, target)].append((model, fields[prefix + ".applied"], click))
    for (_, _, operation, target), records in states.items():
        for (revision, applied, button), undo, redo in zip(records, records[1:], records[2:]):
            if (button and button not in {"Undo", "Redo"} and applied is True and
                    undo == (revision + 1, False, "Undo") and redo == (revision + 2, True, "Redo")):
                yield operation, target, button


def caller_steps(root, head, files, sources, carried):
    """Read actual earlier operation literals and bind each to window history assertions."""
    from product.checks.operation_transfer import original_kinds

    names, _ = original_kinds(root)
    folder = "product/checks/real-window/steps/"
    pieces = ("DEL-10-02", "DEL-10-03", "DEL-10-04", "DEL-10-08")
    plans = {path: files[path][2] for path in files if path.startswith(tuple(folder + p + "/" for p in pieces))
             and path.endswith(".json")}
    blobs = changeset._blobs(root, set(plans.values()))
    scripts = {path: json.loads(blobs[oid])["steps"] for path, oid in plans.items()}
    for piece in pieces:
        actions = {step.get("click") for path, steps in scripts.items() if path.startswith(folder + piece + "/")
                   for step in steps}
        if "Undo" not in actions:
            raise ValueError(f"Missing earlier window undo for {piece}")
    trials = {Path(path).stem: list(history_cycles(steps)) for path, steps in scripts.items()
              if path.startswith(folder + "DEL-10-08/")}
    by_kind = defaultdict(list)
    for name, cycles in trials.items():
        for kind, target, button in cycles:
            by_kind[kind].append((name, button, target))
    missing = []
    for path in sorted(carried):
        if ".test." in path or path not in sources:
            continue
        members = set(re.findall(r"""["']([a-z_]+)["']""", sources[path])) & names
        for kind in sorted(members):
            if not by_kind[kind]:
                missing.append(f"{path} {kind}")
            else:
                print(f"Earlier operation {path} {kind} -> {by_kind[kind]}")
    # Why: Several callers use the same kind. Exercising only the first would miss an entire form.
    required = {
        "geometry-reconnect": ["Commit Reconnect pipe"],
        "geometry-bends": ["Commit Insert bend at corner", "Update bend realization"],
        "geometry-split-transform": ["Split pipe", "Split into equal parts", "Transform run"],
        "geometry-bulk": ["Apply bulk change"],
        "conditions": ["Create condition set", "Apply condition use", "Assign condition set"],
        "conditions-records": ["Create line", "Apply tags", "Apply notes", "Use with this model"],
        "conditions-weight": ["Create self-weight case", "Update self-weight"],
        "conditions-wind": ["Apply wind exposure"],
        "parts-supports": ["Create boundary", "Create support", "Apply support configuration"],
        "parts-components": ["Insert component"],
        "parts-material": ["Apply pressure profile", "Create exact material", "Add temperature point", "Apply expansion law"],
        "parts-pressure": ["Add pressure region"],
        "parts-joint": ["Apply joint pressure model"],
        "loads-direct": ["Create case", "Add load", "Change magnitude"],
        "loads-combinations": ["Create combination", "Create term"],
        "loads-seismic": ["Create seismic combinations"],
        "loads-hydrostatic": ["Set test condition", "Apply test inputs"],
        "loads-support-choice": ["Add support choice", "Change support choice hot-spring"],
        "loads-method": ["Change Method", "Change Factor"],
        "loads-envelope": ["Create envelope"],
        "records-conditions": ["Assign condition set"],
        "records-edits": ["Apply cell", "Create material", "Create section", "Delete support anchor"],
        "settings-history": ["Set tolerance", "Clear tolerance"],
        "units": ["Set length unit", "Apply unit preset"],
    }
    for plan, buttons in required.items():
        exercised = {button for _, _, button in trials.get(plan, [])}
        missing.extend(plan + " " + name for name in buttons if name not in exercised)
    if missing:
        raise ValueError("Missing direct commit, undo or redo: " + ", ".join(missing))


def check(root, head, earlier, files, traces):
    rows = structure.earlier_locations(root, head)
    carried, queue, excluded = population(earlier, rows)
    sources = {p: entry[2] for p, entry in earlier.items() if p.startswith(DESKTOP) and p.endswith((".ts", ".tsx"))}
    data = changeset._blobs(root, set(sources.values()))
    sources = {p: data[oid].decode() for p, oid in sources.items()}
    paths = split_paths(rows)
    exclusions(root, head, sources, paths[0][0], excluded, earlier, files, traces)
    check_moves(root, head, earlier, files, traces, carried)
    for path in paths:
        preview(root, head, *path)
    preview_consumers(root, head, paths)
    caller_steps(root, head, files, sources, carried)
    destinations = {old: path for path, names in traces for old in names}
    callers_by_path = callers(sources, queue)
    for old, via in sorted(callers_by_path.items()):
        print(f"Earlier caller {old} via {via} -> {destinations.get(old, 'no transfer')}")
    window = {p: entry[2] for p, entry in files.items()
              if p.startswith("product/window/") and p.endswith((".ts", ".tsx", ".js", ".mjs"))}
    data = changeset._blobs(root, set(window.values()))
    for path, oid in window.items():
        if CALL.search(data[oid].decode()):
            raise ValueError("Remaining queue call in " + path)


class TransferControls(unittest.TestCase):
    """Create candidate histories in a local disposable clone, with no checkout of the application."""

    @classmethod
    def setUpClass(cls):
        repo = Path(__file__).resolve().parents[4]
        folder = tempfile.TemporaryDirectory()
        cls.addClassCleanup(folder.cleanup)
        cls.root = Path(folder.name)
        changeset.git(repo, "clone", "--quiet", "--shared", "--no-checkout", str(repo), str(cls.root))
        cls.head = changeset.commit(cls.root, "HEAD")
        cls.earlier = tree(cls.root, BASELINE)
        cls.rows = structure.earlier_locations(cls.root, cls.head)
        cls.carried, cls.queue, cls.excluded = population(cls.earlier, cls.rows)

    def commit(self, revision, parent, changes):
        changeset.git(self.root, "read-tree", revision)
        for path, data in changes.items():
            if data is None:
                changeset.git(self.root, "update-index", "--force-remove", path)
            else:
                oid = changeset.git(self.root, "hash-object", "-w", "--stdin", data=data).decode().strip()
                changeset.git(self.root, "update-index", "--add", "--cacheinfo", "100644", oid, path)
        snapshot = changeset.git(self.root, "write-tree").decode().strip()
        return changeset.git(self.root, "-c", "user.name=Trial", "-c", "user.email=test@example.invalid",
                             "commit-tree", snapshot, "-p", parent, "-m", "Transfer control").decode().strip()

    def test_importers_and_shared_handlers_are_followed_from_the_baseline(self):
        sources = {
            "old/index.ts": "",
            "route.ts": 'import {change} from "./old";',
            "features/shared.ts": 'export {change} from "../route";',
            "features/form.tsx": 'import {change} from "./shared.js";',
            "features/handler.ts": "state.queue?.(value)",
            "features/panel.ts": 'import "./handler";',
            "features/clean.tsx": 'send("undo", "{}")',
        }
        self.assertEqual(callers(sources, {"old/index.ts"}), {
            "route.ts": "old/index.ts",
            "features/shared.ts": "route.ts",
            "features/form.tsx": "features/shared.ts",
            "features/handler.ts": "shared handler",
            "features/panel.ts": "features/handler.ts",
        })
        self.assertRegex("onQueueBatch!(change)", CALL)
        self.assertRegex("<Form onQueueIntent={handler}/>", CALL)

    def test_a_split_edit_missing_undo_or_wrong_target_loses_its_witness(self):
        steps = []
        for revision, button in enumerate(["Edit", "Undo", "Redo"], 2):
            fields = {"steps.0.step": 1, "steps.0.author": "person", "steps.0.applied": button != "Undo",
                      "steps.0.changes.0.operation": "sample", "steps.0.changes.0.target": "point", "model": revision}
            steps.extend([{"click": button}, {
                "call": {"tool": "read_history", "via": "engine", "arguments": {"expected": {"model": revision}}},
                "toolCheck": {"fields": fields}, "id": button
            }])
        self.assertEqual(list(history_cycles(steps)), [("sample", "point", "Edit")])
        self.assertFalse(list(history_cycles(steps[:2] + steps[4:])))
        proof = steps[3]["toolCheck"]["fields"]
        proof["steps.0.changes.0.target"] = "wrong"
        self.assertFalse(list(history_cycles(steps)))
        proof["steps.0.changes.0.target"] = "point"
        proof["steps.0.step"] = 2
        with self.assertRaisesRegex(ValueError, "Unbound operation"):
            list(history_cycles(steps))

    def test_a_replacement_with_the_same_bytes_has_no_history(self):
        from product.checks.shell_history import sources
        old = next(p for p in self.carried if p.startswith(FEATURES + "bend-authoring/"))
        path = self.carried[old]
        deleted = self.commit(self.head, self.head, {path: None})
        replacement = self.commit(self.head, deleted, {})
        with self.assertRaisesRegex(ValueError, Path(old).name):
            sources(self.root, replacement, path)

    def test_each_guard_and_the_predicate_need_the_original_split(self):
        for source, ranges, name in split_paths(self.rows):
            original = changeset.git(self.root, "show", BASELINE + ":" + source)
            part, _ = separate(original, ranges)
            oid = changeset.git(self.root, "hash-object", "--stdin", data=part).decode().strip()
            moved = history(self.root, BASELINE, self.head, SHELL + name, GEOMETRY + name, oid)
            for lost in ranges:
                with self.subTest(source=source, lines=lost):
                    # Why: Leave just this contribution in the old file. The entire final tree still matches.
                    kept = tuple(item for item in ranges if item != lost)
                    rest = separate(original, kept)[1] if kept else original
                    split = self.commit(moved + "^", moved + "^^", {source: rest})
                    move = self.commit(moved, split, {})
                    candidate = self.commit(self.head, move, {})
                    with self.assertRaisesRegex(ValueError, "not split intact"):
                        preview(self.root, candidate, source, ranges, name)

    def test_an_excluded_transfer_and_a_planted_export_are_both_detected(self):
        from product.checks.shell_history import sources
        text = {path: changeset.git(self.root, "show", f"{BASELINE}:{path}").decode() for path in self.excluded}
        panel = split_paths(self.rows)[0][0]
        old = next(path for path in sorted(self.queue) if path != panel and list(exports(text[path])))
        token = next(exports(text[old]))
        moved = FORMS + "discarded.tsx"
        planted = FORMS + "caller.tsx"
        candidate = self.commit(self.head, self.head, {
            old: None, moved: text[old].encode(), planted: f"{token}();\nconst copy = {token};\n".encode(),
        })
        trace = sources(self.root, candidate, moved)
        self.assertIn(old, trace)
        report = StringIO()
        with redirect_stdout(report), self.assertRaises(ValueError) as error:
            exclusions(self.root, candidate, text, panel, self.excluded, self.earlier, tree(self.root, candidate),
                       [(moved, trace), (planted, set())])
        self.assertIn(f"{planted}:2 {token}", report.getvalue())
        self.assertIn("carries " + old, str(error.exception))
        self.assertIn(planted + ":1 uses " + token, str(error.exception))

    def test_excluded_paths_imports_components_types_and_values_fail_separately(self):
        text = {path: changeset.git(self.root, "show", f"{BASELINE}:{path}").decode() for path in self.excluded}
        panel = split_paths(self.rows)[0][0]
        service = next(Path(path).stem for path in self.queue if path.endswith("BatchService.ts"))
        gate = next(Path(path) for path in self.excluded if path.endswith("ResultGate.tsx"))
        barrel = next(path for path in self.excluded if path.endswith("/index.ts"))
        component = Path(panel).stem
        kind = next(exports(text[panel]))
        value = next(name for path in self.excluded for name in exports(text[path]) if name.endswith("ABSOLUTE_VERIFIED"))
        probe = FORMS + "probe.tsx"
        changed = FORMS + "barrel.ts"
        renamed = FORMS + gate.name
        candidate = self.commit(self.head, self.head, {
            probe: (f'import {{ {component} }} from "./other";\n'
                    f'const panel = <{component} />;\n'
                    f'const service = {service};\n'
                    f'type Alias = {kind};\n'
                    f'const value = {value};\n').encode(),
            changed: ("// Added comment\n" + text[barrel]).encode(),
            renamed: b"export const Gate = () => <div/>;",
        })
        report = StringIO()
        with redirect_stdout(report), self.assertRaises(ValueError) as error:
            exclusions(self.root, candidate, text, panel, self.excluded, self.earlier, tree(self.root, candidate),
                       [(path, set()) for path in (probe, changed, renamed)])
        for number, token in enumerate((component, component, service, kind, value), 1):
            self.assertIn(f"{probe}:{number} uses {token}", str(error.exception))
        self.assertIn(f"{changed}:2 uses {next(exports(text[barrel]))}", str(error.exception))
        self.assertIn(f"{renamed} matches {gate.name}", str(error.exception))
        self.assertIn(renamed, report.getvalue())
        self.assertIn("product/app/index.ts", report.getvalue())

    def test_renaming_every_export_does_not_turn_the_approval_panel_into_a_preview(self):
        from product.checks.shell_history import sources
        panel = split_paths(self.rows)[0][0]
        text = {path: changeset.git(self.root, "show", f"{BASELINE}:{path}").decode() for path in self.excluded}
        moved = FORMS + "entry/ReviewList.tsx"
        renamed = text[panel]
        for i, name in enumerate(exports(text[panel])):
            renamed = re.sub(r"\b" + name + r"\b", f"Replacement{i}", renamed)
        self.assertTrue(set(exports(renamed)).isdisjoint(exports(text[panel])))
        candidate = self.commit(self.head, self.head, {panel: None, moved: renamed.encode()})
        trace = sources(self.root, candidate, moved)
        self.assertIn(panel, trace)
        with redirect_stdout(StringIO()), self.assertRaises(ValueError) as error:
            exclusions(self.root, candidate, text, panel, self.excluded, self.earlier,
                       tree(self.root, candidate), [(moved, trace)])
        self.assertIn(f"{moved} carries {panel}", str(error.exception))
