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
        # Why: The same filename identifies package roots and the module lookup suffix in these checks.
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
    # Why: Rust already used these names independently in the original result reader.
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


def removal(root, start, head, path):
    """Find the one commit after the move that removed a file, including a removal made by a merge."""
    # Why: Default history drops the branch when the other parent never had the file. An unrelated branch may
    # remove its own copy, so follow only the descendants of the move.
    commits = changeset.git(root, "log", "--full-history", "--ancestry-path", "--no-renames",
                            "--diff-merges=combined", "--name-only", "--format=%x00%H", "--diff-filter=D",
                            f"{start}..{head}", "--", path).decode().split("\0")[1:]
    found = [commit for commit, *names in map(str.split, commits) if names == [path]]
    if len(found) != 1:
        raise ValueError(f"Expected one removal of {path} after {start}, found {found}")
    return found[0]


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
            deletion = removal(root, moved, head, path)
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
    """Bind a particular click to one new step and its unchanged undo and redo entries."""
    form = None
    inputs = {}
    for i, row in enumerate(steps):
        click = row.get("click")
        if click in {"Model browser", "Model entry", "Close panel"}:
            form = "Model settings" if click == "Model entry" else click
            inputs = {}
        field = row.get("select") or row.get("enter")
        if field:
            if field["label"] == "Entry form":
                form = field["text"]
                inputs = {}
            inputs[field["label"]] = field["text"]
        if not click or not i or steps[i - 1]["id"] != "before-" + row["id"]:
            continue

        def demand(ok):
            if not ok:
                raise ValueError("Unbound operation or split history at " + row["id"])

        def proof(read):
            request = read.get("call", {})
            demand(request.get("via") == "engine" and request.get("tool") == "read_history")
            args = request["arguments"]
            check = read["toolCheck"]
            fields = check["fields"]
            demand(check["effect"] == "read" and args["arguments"] == {})
            demand(fields["model"] == args["expected"]["model"])
            demand(type(fields.get("steps.length")) is int and fields["steps.length"] >= 0)
            return fields

        before = proof(steps[i - 1])
        revision, count = before["model"], before["steps.length"]
        prefix = f"steps.{count}."
        sequence = iter(steps[i:])
        entries = None
        for offset, button in enumerate((click, "Undo", "Redo"), 1):
            action = next((r for r in sequence if "click" in r and
                           (offset == 1 or r["click"] in {"Undo", "Redo"} or
                            r.get("read") != "Revision" or r.get("expect") != str(revision + offset - 1))), {})
            demand(action.get("click") == button and (offset > 1 or button not in {"Undo", "Redo"}))
            demand(action.get("read") == "Revision" and action.get("expect") == str(revision + offset))
            read = next((r for r in sequence if "click" in r or r.get("call", {}).get("tool") == "read_history"), {})
            fields = proof(read)
            demand(fields["model"] == revision + offset and fields["steps.length"] == count + 1)
            demand(fields.get(prefix + "step") == count + 1 and fields.get(prefix + "author") == "person")
            demand(fields.get(prefix + "applied") is (button != "Undo"))
            changes = prefix + "changes."
            size = fields.get(changes + "length")
            demand(type(size) is int and size > 0)
            demand(size <= len(fields) // 2)
            pairs = tuple((fields.get(f"{changes}{n}.operation"), fields.get(f"{changes}{n}.target"))
                          for n in range(size))
            demand(all(kind and target for kind, target in pairs))
            demand(entries is None or entries == pairs)
            entries = pairs
        yield row["id"], (form, click, inputs, entries)
        inputs = {}


def entry_actions(plans, declarations):
    """Each check names the control and scenario separately from the command it must send."""
    trials = {name: dict(history_cycles(steps)) for name, steps in plans.items()}
    members = defaultdict(set)

    def require(action, button, source, *operations, choice=None, previous=None, inputs_needed=None):
        identity = plan + "/" + action
        actual = trials.get(plan, {}).get(action)
        if not actual:
            raise ValueError("Missing direct commit, undo or redo for " + identity)
        shown, clicked, inputs, changes = actual
        wanted = tuple((declarations[path], target) for path, target in operations)
        if (shown != form or clicked != button or changes != wanted or
                choice and inputs.get(choice[0]) != choice[1]):
            raise ValueError(f"Wrong form, mode or native edit for {identity}: {actual}")
        if inputs_needed and not inputs_needed.items() <= inputs.items():
            raise ValueError("Missing inputs for " + identity)
        for file in source.split():
            for name in ([declarations[previous]] if previous else {op for op, _ in wanted}):
                members[FEATURES + file, name].add(identity)


    plan, form = "conditions-load-notes", "Lines and annotations"
    require("case-notes-apply", "Apply notes", "model-data/modelDataIntents.ts",
            ("declarations/set_field.json", "run"),
            choice=("Annotation target", "run"),
            previous="declarations/update_load.json")
    require("case-tags-apply", "Apply tags", "model-data/modelDataIntents.ts",
            ("declarations/set_field.json", "run"),
            choice=("Annotation target", "run"),
            previous="declarations/update_load.json")
    require("point-note-apply", "Save source note", "model-data/modelDataIntents.ts",
            ("declarations/set_source_note.json", "thrust"),
            choice=("Annotation target", "thrust"))

    plan, form = "conditions-records", "Lines and annotations"
    require("group-apply", "Create line", "model-data/modelDataIntents.ts",
            ("declarations/create_line.json", "line"))
    require("rename-apply", "Rename line line", "model-data/modelDataIntents.ts",
            ("declarations/update_line.json", "line"))
    require("remove-apply", "Remove line line", "model-data/modelDataIntents.ts",
            ("declarations/delete_line.json", "line"))
    require("note-apply", "Save source note", "model-data/modelDataIntents.ts",
            ("declarations/set_source_note.json", "b"))
    require("clear-note-apply", "Remove source note", "model-data/modelDataIntents.ts",
            ("declarations/remove_source_note.json", "b"))
    require("annotate-apply", "Apply tags", "model-data/modelDataIntents.ts",
            ("declarations/set_field.json", "b"))
    require("support-apply", "Apply notes", "model-data/modelDataIntents.ts",
            ("declarations/update_support.json", "fixed"))
    require("pack-apply", "Use with this model", "model-data/modelDataIntents.ts",
            ("declarations/add_rule_pack_ref.json", "example"))
    require("detach-apply", "Remove reference example", "model-data/modelDataIntents.ts",
            ("declarations/remove_rule_pack_ref.json", "example"))

    plan, form = "conditions-weight", "Self-weight"
    require("weight-apply", "Create self-weight case", "self-weight-authoring/SelfWeightPlanPanel.tsx",
            ("declarations/create_load_case.json", "weight"),
            ("declarations/create_primitive_load.json", "dead"))
    require("refresh-apply", "Update self-weight", "self-weight-authoring/SelfWeightPlanPanel.tsx",
            ("declarations/update_load.json", "dead"))

    plan, form = "conditions-wind", "Wind exposure"
    require("wind-apply", "Apply wind exposure", "wind-exposure/WindExposureForm.tsx",
            ("declarations/update_load.json", "gust"),
            choice=("Whole exposed pipes", "span"))
    require("add-interval-apply", "Apply wind exposure", "wind-exposure/WindExposureForm.tsx",
            ("declarations/create_wind_span.json", "middle"),
            ("declarations/update_load.json", "gust"),
            choice=("Span 1 id", "middle"))

    plan, form = "conditions", "Operating conditions"
    require("create-apply", "Create condition set", "condition-sets/conditionSetIntents.ts",
            ("declarations/create_condition_set.json", "hot"))
    require("rename-apply", "Rename condition hot", "condition-sets/conditionSetIntents.ts",
            ("declarations/update_condition_set.json", "hot"))
    require("assign-apply", "Assign condition set", "condition-sets/conditionSetIntents.ts",
            ("declarations/assign_condition_set.json", "hot-span"))
    require("use-apply", "Apply condition use", "condition-sets/conditionSetIntents.ts",
            ("declarations/set_load_case_condition_use.json", "run"))
    require("clear-apply", "Clear condition use", "condition-sets/conditionSetIntents.ts",
            ("declarations/clear_load_case_condition_use.json", "run"))
    require("release-apply", "Clear assignment hot-span", "condition-sets/conditionSetIntents.ts",
            ("declarations/assign_condition_set.json", "hot-span"))
    require("delete-apply", "Remove condition hot", "condition-sets/conditionSetIntents.ts",
            ("declarations/delete_condition_set.json", "hot"))

    plan, form = "geometry-bends", "Bends"
    require("corner-apply", "Commit Insert bend at corner", "bend-authoring/BendAuthoringForms.tsx",
            ("declarations/insert_bend_at_corner.json", "sweep"))
    require("realization-apply", "Update bend realization", "bend-authoring/BendAuthoringForms.tsx",
            ("declarations/set_field.json", "sweep"),
            ("declarations/create_intensification.json", "factors"),
            ("declarations/set_source_note.json", "factors"),
            ("declarations/set_source_note.json", "factors"))

    plan, form = "geometry-bulk-radius", "Bulk change"
    require("apply", "Apply bulk change", "bulk-change/bulkChange.ts",
            ("declarations/set_field.json", "first"),
            ("declarations/set_field.json", "second"),
            ("declarations/set_field.json", "third"),
            choice=("Change", "Set the bend radius"))

    plan, form = "geometry-bulk", "Bulk change"
    require("section-apply", "Apply bulk change", "bulk-change/bulkChange.ts",
            ("declarations/assign_section.json", "span"),
            choice=("Change", "Assign a shared section"))
    require("material-apply", "Apply bulk change", "bulk-change/bulkChange.ts",
            ("declarations/set_field.json", "span"),
            choice=("Change", "Reassign the material"))
    require("tag-apply", "Apply bulk change", "bulk-change/bulkChange.ts",
            ("declarations/set_field.json", "span"),
            choice=("Change", "Add a tag"))
    require("conditions-apply", "Apply bulk change", "bulk-change/bulkChange.ts",
            ("declarations/assign_condition_set.json", "hot-span"),
            choice=("Change", "Assign condition set"))
    require("replace-apply", "Apply bulk change", "bulk-change/bulkChange.ts",
            ("declarations/update_support.json", "restraint"),
            choice=("Change", "Replace a support kind"))
    require("delete-apply", "Apply bulk change", "bulk-change/bulkChange.ts",
            ("declarations/delete_support.json", "restraint"),
            choice=("Change", "Remove a support kind"))

    plan, form = "geometry-reconnect", "Geometry tools"
    require("reconnect-apply", "Commit Reconnect pipe", "geometry-tools/geometryDraft.ts",
            ("declarations/create_node.json", "joint"),
            ("declarations/reconnect_pipe_run.json", "span"),
            ("declarations/delete_node.json", "end"))

    plan, form = "geometry-split-transform", "Geometry tools"
    require("translate-apply", "Transform run", "geometry-tools/geometryDraft.ts",
            ("declarations/transform_pipe_run.json", "run"))
    require("split-apply", "Split pipe", "geometry-tools/geometryDraft.ts",
            ("declarations/split_pipe_run.json", "run"))
    require("equal-apply", "Split into equal parts", "geometry-tools/splitIntoParts.ts",
            ("declarations/split_pipe_run.json", "tail"),
            ("declarations/set_field.json", "N10"),
            ("declarations/set_source_note.json", "N10"),
            ("declarations/set_field.json", "P10"),
            ("declarations/set_source_note.json", "P10"),
            ("declarations/split_pipe_run.json", "P10"),
            ("declarations/set_field.json", "N20"),
            ("declarations/set_source_note.json", "N20"),
            ("declarations/set_field.json", "P20"),
            ("declarations/set_source_note.json", "P20"))

    plan, form = "loads-combinations", "Loads and combinations"
    require("new-combination-commit", "Create combination", "load-cases/combinationAuthoring.ts",
            ("declarations/create_combination.json", "sum"),
            ("declarations/create_combination_term.json", "sum:term:1"))
    require("new-term-commit", "Create term", "load-cases/LoadCaseManagerPanel.tsx",
            ("declarations/create_combination_term.json", "second"))
    require("delete-term-commit", "Delete term second", "load-cases/LoadCaseManagerPanel.tsx",
            ("declarations/delete_combination_term.json", "second"))
    require("delete-combination-commit", "Delete combination", "load-cases/LoadCaseManagerPanel.tsx",
            ("declarations/delete_combination.json", "sum"))

    plan, form = "loads-direct", "Loads and combinations"
    require("new-case-commit", "Create case", "load-cases/LoadCaseManagerPanel.tsx",
            ("declarations/create_load_case.json", "run"))
    require("new-force-commit", "Add load", "load-cases/LoadCaseManagerPanel.tsx",
            ("declarations/create_primitive_load.json", "pull"))
    require("edit-force-commit", "Change magnitude", "load-cases/LoadCaseManagerPanel.tsx",
            ("declarations/update_load.json", "pull"))
    require("delete-force-commit", "Delete load", "load-cases/LoadCaseManagerPanel.tsx",
            ("declarations/delete_primitive_load.json", "pull"))
    require("delete-case-commit", "Delete case", "load-cases/LoadCaseManagerPanel.tsx",
            ("declarations/delete_load_case.json", "run"))

    plan, form = "loads-envelope", "Loads and combinations"
    require("envelope-commit", "Create envelope", "load-cases/LoadCaseManagerPanel.tsx",
            ("declarations/create_envelope.json", "limits"))
    require("envelope-remove-commit", "Delete envelope", "load-cases/LoadCaseManagerPanel.tsx",
            ("declarations/delete_envelope.json", "limits"))

    plan, form = "loads-hydrostatic", "Loads and combinations"
    require("mark-test-commit", "Set test condition", "load-cases/hydrostaticTest.ts",
            ("declarations/set_load_case_test_condition.json", "test"))
    require("test-pressure-commit", "Apply test inputs", "load-cases/LoadReferenceStateInputs.tsx load-cases/loadStateAuthoring.tsx",
            ("declarations/assign_test_values.json", "proof"),
            previous="declarations/set_field.json")
    require("clear-test-commit", "Clear test condition", "load-cases/hydrostaticTest.ts",
            ("declarations/clear_load_case_test_condition.json", "test"))

    plan, form = "loads-method", "Loads and combinations"
    require("method-commit", "Change Method", "load-cases/LoadCaseManagerPanel.tsx",
            ("declarations/set_field.json", "sum"))
    require("factor-commit", "Change Factor", "load-cases/LoadCaseManagerPanel.tsx",
            ("declarations/set_field.json", "first"))

    plan, form = "loads-seismic", "Loads and combinations"
    require("template-commit", "Create seismic combinations", "load-cases/SeismicTemplateSection.tsx",
            ("declarations/create_combination.json", "dX"),
            ("declarations/create_combination_term.json", "dX:term:1"),
            ("declarations/create_combination_term.json", "dX:term:2"),
            ("declarations/create_combination.json", "dY"),
            ("declarations/create_combination_term.json", "dY:term:1"),
            ("declarations/create_combination_term.json", "dY:term:2"),
            ("declarations/create_combination.json", "dZ"),
            ("declarations/create_combination_term.json", "dZ:term:1"),
            ("declarations/create_combination_term.json", "dZ:term:2"),
            ("declarations/create_combination.json", "total"),
            ("declarations/create_combination_term.json", "total:term:1"),
            ("declarations/create_combination_term.json", "total:term:2"),
            ("declarations/create_combination_term.json", "total:term:3"))

    plan, form = "loads-support-choice", "Loads and combinations"
    require("category-commit", "Change Category", "load-cases/LoadCaseManagerPanel.tsx",
            ("declarations/set_field.json", "hot"))
    require("support-commit", "Add support choice", "load-cases/LoadReferenceStateInputs.tsx load-cases/loadStateAuthoring.tsx",
            ("declarations/create_support_choice.json", "hot-spring"),
            previous="declarations/update_load.json")
    require("support-change-commit", "Change support choice hot-spring", "load-cases/LoadReferenceStateInputs.tsx load-cases/loadStateAuthoring.tsx",
            ("declarations/set_field.json", "hot-spring"),
            previous="declarations/update_load.json")
    require("support-remove-commit", "Remove support choice hot-spring", "load-cases/LoadReferenceStateInputs.tsx load-cases/loadStateAuthoring.tsx",
            ("declarations/delete_support_choice.json", "hot-spring"),
            previous="declarations/update_load.json")

    plan, form = "loads-test-inputs", "Loads and combinations"
    require("edit-commit", "Change test value", "load-cases/LoadReferenceStateInputs.tsx load-cases/loadStateAuthoring.tsx",
            ("declarations/set_field.json", "proof"))
    require("remove-commit", "Remove test input", "load-cases/LoadReferenceStateInputs.tsx load-cases/loadStateAuthoring.tsx",
            ("declarations/assign_test_values.json", "proof"))

    plan, form = "parts-components", "Components"
    require("insert-component-commit", "Insert component", "component-creation/componentIntent.ts",
            ("declarations/insert_component_symbol.json", "v1"),
            inputs_needed={"Component weight": "45", "Component weight unit": "kg", "Centre of gravity X": "1",
                           "Centre of gravity Y": "0", "Centre of gravity Z": "-0.05", "Centre of gravity unit": "m"})

    plan, form = "parts-joint", "Pressure and elasticity"
    require("joint-pressure-commit", "Apply joint pressure model", "pressure-authoring/JointPressureModelEditor.tsx",
            ("declarations/set_field.json", "joint"))

    plan, form = "parts-material", "Pressure and elasticity"
    require("pressure-profile-commit", "Apply pressure profile", "pressure-authoring/PressureAuthoringPanel.tsx",
            *([("declarations/set_model_setting.json", "project")] * 2),
            previous="declarations/set_field.json")
    require("exact-material-commit", "Create exact material", "pressure-authoring/PressureAuthoringPanel.tsx",
            ("declarations/create_material.json", "M"))

    plan, form = "parts-material", "Material temperature"
    require("temperature-point-commit", "Add temperature point", "material-temperature/MaterialTemperatureForm.tsx",
            ("declarations/create_material_point.json", "T"),
            previous="declarations/set_field.json")
    require("constitutive-commit", "Apply constitutive properties", "pressure-authoring/PressureAuthoringPanel.tsx",
            ("declarations/set_field.json", "M"))
    require("expansion-law-commit", "Apply expansion law", "material-temperature/ExpansionLawsEditor.tsx",
            ("declarations/set_field.json", "M"))

    plan, form = "parts-pressure", "Pressure and elasticity"
    require("pressure-region-commit", "Add pressure region", "pressure-authoring/PressureAuthoringPanel.tsx",
            ("declarations/create_end.json", "end-a"),
            ("declarations/create_end.json", "end-b"),
            ("declarations/create_pressure_region.json", "zone"),
            ("declarations/set_field.json", "run"),
            previous="declarations/update_load.json")
    require("edit-region-commit", "Apply pressure region", "pressure-authoring/PressureAuthoringPanel.tsx",
            ("declarations/set_field.json", "zone"))
    require("zero-regions-commit", "Set no pressure regions", "pressure-authoring/PressureAuthoringPanel.tsx",
            ("declarations/set_field.json", "run"),
            previous="declarations/update_load.json")
    require("reuse-region-commit", "Use existing pressure regions", "pressure-authoring/PressureAuthoringPanel.tsx",
            ("declarations/set_field.json", "run"),
            previous="declarations/update_load.json")
    require("clear-choice-commit", "Remove pressure region choice", "pressure-authoring/PressureAuthoringPanel.tsx",
            ("declarations/set_field.json", "run"),
            previous="declarations/update_load.json")
    require("remove-region-commit", "Delete unused pressure region", "pressure-authoring/PressureAuthoringPanel.tsx",
            ("declarations/delete_pressure_region.json", "zone"))

    plan, form = "parts-supports", "Supports"
    require("create-support-commit", "Create support", "support-configuration/SupportConfigurationForm.tsx",
            ("declarations/create_support.json", "support-a"))
    require("update-support-commit", "Apply support configuration", "support-configuration/SupportConfigurationForm.tsx",
            ("declarations/update_support.json", "support-a"))

    plan, form = "parts-supports", "Equipment boundaries"
    require("boundary-commit", "Create boundary", "boundary-authoring/boundaryDraft.ts",
            ("declarations/create_support.json", "pump:rigid"),
            ("declarations/create_support.json", "pump:spring:RZ"))

    plan, form = "records-actions", "Model browser"
    require("force", "Apply", "model-tree/ModelTree.tsx model-tree/PropertyInspector.tsx",
            ("declarations/update_load.json", "load"))
    require("note", "Apply", "model-tree/ModelTree.tsx model-tree/PropertyInspector.tsx",
            ("declarations/update_support.json", "anchor"))
    require("diameter", "Apply", "model-tree/ModelTree.tsx model-tree/PropertyInspector.tsx",
            ("declarations/set_field.json", "S"))
    require("guide", "Create support", "model-tree/PropertyInspector.tsx",
            ("declarations/create_support.json", "guide"))

    plan, form = "records-and-notes", "Model browser"
    require("remove-gate", "Delete valve gate", "model-tree/removalIntents.ts",
            ("declarations/delete_component.json", "gate"))

    plan, form = "records-basis", "Material temperature"
    require("basis-create", "Create material basis", "model-tree/PropertyInspector.tsx",
            ("declarations/create_material_basis.json", "Hot"), previous="declarations/update_load.json")
    require("point-create", "Add temperature point", "material-temperature/MaterialTemperatureForm.tsx",
            ("declarations/create_material_point.json", "P"), choice=("Point basis", "Hot"),
            previous="declarations/set_field.json")
    require("point-remove", "Remove temperature point", "material-temperature/MaterialTemperatureForm.tsx",
            ("declarations/delete_material_point.json", "P"), previous="declarations/set_field.json")
    require("basis-remove", "Delete material basis Hot", "model-tree/PropertyInspector.tsx",
            ("declarations/delete_material_basis.json", "Hot"), previous="declarations/update_load.json")
    plan, form = "records-basis", "Model browser"
    for action, button in [("reference", "Apply"), ("clear-reference", "Clear"), ("temp", "Apply")]:
        require(action, button, "model-tree/ModelTree.tsx model-tree/PropertyInspector.tsx",
                ("declarations/set_field.json", "run"), previous="declarations/update_load.json")

    plan, form = "records-conditions", "Model browser"
    require("edit-0", "Assign condition set", "workspace/table/modelTableAdapter.ts model-tree/ModelTree.tsx",
            ("declarations/assign_condition_set.json", "hot-span"))

    plan, form = "records-edits", "Model browser"
    require("wall", "Apply cell", "model-tree/ModelTree.tsx",
            ("declarations/set_field.json", "S"))
    require("free", "Delete support anchor", "model-tree/removalIntents.ts",
            ("declarations/delete_support.json", "anchor"))
    require("disconnect", "Delete pipe span", "model-tree/removalIntents.ts",
            ("declarations/delete_pipe_run.json", "span"))
    require("tip", "Delete node tip", "model-tree/removalIntents.ts",
            ("declarations/delete_node.json", "tip"))
    require("section", "Create section", "model-tree/PropertyInspector.tsx",
            ("declarations/create_section.json", "metric"))
    require("material", "Create material", "model-tree/PropertyInspector.tsx",
            ("declarations/create_material.json", "sample"))
    require("remove-sample", "Delete material sample", "model-tree/removalIntents.ts",
            ("declarations/delete_material.json", "sample"))
    require("remove-metric", "Delete section metric", "model-tree/removalIntents.ts",
            ("declarations/delete_section.json", "metric"))

    plan, form = "settings-history", "Model settings"
    require("set-length-commit", "Set tolerance", "model-settings/modelSettingsIntents.ts",
            ("declarations/set_model_setting.json", "project"))
    require("clear-length-commit", "Clear tolerance", "model-settings/modelSettingsIntents.ts",
            ("declarations/clear_model_setting.json", "project"))
    require("set-shear-commit", "Set shear model", "model-settings/modelSettingsIntents.ts",
            ("declarations/set_model_setting.json", "project"))
    require("clear-shear-commit", "Clear shear model", "model-settings/modelSettingsIntents.ts",
            ("declarations/clear_model_setting.json", "project"))

    plan, form = "settings", "Model settings"
    require("click-9", "Use offered tolerance", "model-settings/modelSettingsIntents.ts",
            ("declarations/use_offered_value.json", "study"))
    require("click-15", "Clear tolerance", "model-settings/modelSettingsIntents.ts",
            ("declarations/clear_model_setting.json", "study"))
    require("click-18", "Set up direction", "model-settings/modelSettingsIntents.ts",
            ("declarations/set_model_setting.json", "study"),
            choice=("Signed up axis", "+X"))
    require("click-22", "Set up direction", "model-settings/modelSettingsIntents.ts",
            ("declarations/set_model_setting.json", "study"),
            choice=("Signed up axis", "-X"))
    require("click-26", "Set up direction", "model-settings/modelSettingsIntents.ts",
            ("declarations/set_model_setting.json", "study"),
            choice=("Signed up axis", "+Y"))
    require("click-30", "Set up direction", "model-settings/modelSettingsIntents.ts",
            ("declarations/set_model_setting.json", "study"),
            choice=("Signed up axis", "-Y"))
    require("click-34", "Set up direction", "model-settings/modelSettingsIntents.ts",
            ("declarations/set_model_setting.json", "study"),
            choice=("Signed up axis", "+Z"))
    require("click-38", "Set up direction", "model-settings/modelSettingsIntents.ts",
            ("declarations/set_model_setting.json", "study"),
            choice=("Signed up axis", "-Z"))
    require("click-49", "Choose bare weight", "model-settings/modelSettingsIntents.ts",
            ("declarations/choose_bare_weight.json", "leg"),
            choice=("Weight source", "Imported"))
    require("click-64", "Choose bare weight", "model-settings/modelSettingsIntents.ts",
            ("declarations/choose_bare_weight.json", "leg"),
            choice=("Weight source", "From section and material density"))
    require("click-75", "Apply pressure elongation", "model-settings/modelSettingsIntents.ts",
            ("declarations/set_model_setting.json", "hot"),
            choice=("Pressure elongation", "Include"))
    require("exclude-commit", "Apply pressure elongation", "model-settings/modelSettingsIntents.ts",
            ("declarations/set_model_setting.json", "hot"),
            choice=("Pressure elongation", "Exclude"))
    require("clear-commit", "Apply pressure elongation", "model-settings/modelSettingsIntents.ts",
            ("declarations/clear_model_setting.json", "hot"),
            choice=("Pressure elongation", "Clear"))

    plan, form = "units", "Project units"
    require("apply-length", "Set length unit", "project-units/projectUnitIntents.ts",
            ("declarations/set_project_unit.json", "project"))
    require("apply-preset", "Apply unit preset", "project-units/projectUnitIntents.ts",
            *([("declarations/set_project_unit.json", "project")] * 7))
    return members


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
    new = {Path(path).stem: steps for path, steps in scripts.items() if path.startswith(folder + "DEL-10-08/")}
    members = entry_actions(new, declaration_names(root, files))
    missing = []
    for path in sorted(carried):
        if ".test." in path or path not in sources:
            continue
        kinds = set(re.findall(r"""["']([a-z_]+)["']""", sources[path])) & names
        for kind in sorted(kinds):
            bindings = members.get((path, kind))
            if bindings:
                print(f"Earlier operation {path} {kind} -> {sorted(bindings)}")
            else:
                missing.append(f"{path} {kind}")
    if missing:
        raise ValueError("Unverified historical entry actions: " + ", ".join(missing))


def declaration_names(root, files):
    folder = "product/crates/operations/"
    declarations = {p.removeprefix(folder): entry[2] for p, entry in files.items()
                    if p.startswith(folder + "declarations/") and p.endswith(".json")}
    data = changeset._blobs(root, set(declarations.values()))
    return {path: json.loads(data[oid])["name"] for path, oid in declarations.items()}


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

    def test_every_registered_action_needs_its_own_cycle(self):
        files = tree(self.root, self.head)
        prefix = "product/checks/real-window/steps/DEL-10-08/"
        names = {Path(path).stem: item[2] for path, item in files.items() if path.startswith(prefix)}
        data = changeset._blobs(self.root, set(names.values()))
        plans = {name: json.loads(data[oid])["steps"] for name, oid in names.items()}
        declarations = declaration_names(self.root, files)
        entry_actions(plans, declarations)
        for name, steps in plans.items():
            for action, _ in history_cycles(steps):
                # Why: A different form using the same operation must not mask the missing action.
                shortened = [s for s in steps if s["id"] != action]
                with self.subTest(name=name, action=action), self.assertRaises(ValueError):
                    entry_actions({**plans, name: shortened}, declarations)

        for name, field, value in [
            ("settings", "Pressure elongation", "Include"),
            ("settings", "Weight source", "Imported"),
            ("parts-components", "Centre of gravity X", "1"),
            ("parts-components", "Component weight", "45"),
            ("geometry-bulk", "Change", "Add a tag"),
            ("conditions-wind", "Whole exposed pipes", "span"),
            ("conditions-load-notes", "Annotation target", "run"),
        ]:
            changed = [s for s in plans[name] if (s.get("enter") or s.get("select")) != {"label": field, "text": value}]
            with self.subTest(name=name, field=field), self.assertRaises(ValueError):
                entry_actions({**plans, name: changed}, declarations)

    def test_a_split_edit_missing_undo_or_wrong_target_loses_its_witness(self):
        def observe(revision, count, **expected):
            return {"id": str(revision), "call": {"tool": "read_history", "via": "engine",
                    "arguments": {"expected": {"model": revision}, "arguments": {}}},
                    "toolCheck": {"effect": "read", "fields": {"model": revision, "steps.length": count, **expected}}}

        def trial(split):
            steps = [observe(1, 0)]
            for offset, button in enumerate(["Edit", "Undo", "Redo"]):
                revision = 2 + offset + int(split)
                steps.append({"id": button, "click": button, "read": "Revision", "expect": str(revision)})
                fields = {}
                for index, target in enumerate(["point", "leg"]):
                    prefix = "steps." + str(index if split else 0) + "."
                    changes = prefix + "changes."
                    key = changes + str(0 if split else index) + "."
                    fields.update({prefix + "step": index + 1 if split else 1, prefix + "author": "person",
                                   prefix + "applied": button != "Undo" or (split and index == 0),
                                   changes + "length": 1 if split else 2, key + "operation": "sample",
                                   key + "target": target})
                steps.append(observe(revision, 2 if split else 1, **fields))
            steps[0]["id"] = "before-Edit"
            return steps

        valid = trial(False)
        self.assertEqual(list(history_cycles(valid))[0][1][-1], (("sample", "point"), ("sample", "leg")))
        split = trial(True)
        self.assertTrue(split[4]["toolCheck"]["fields"]["steps.0.applied"])
        self.assertFalse(split[4]["toolCheck"]["fields"]["steps.1.applied"])
        with self.assertRaises(ValueError):
            list(history_cycles(split))
        with self.assertRaises(ValueError):
            list(history_cycles(valid[:3] + valid[5:]))
        for key, issue in [("steps.length", 2), ("steps.0.step", 2), ("steps.0.changes.length", 1),
                           ("steps.0.changes.0.target", "another point"), ("steps.0.author", "assistant")]:
            invalid = trial(False)
            invalid[4]["toolCheck"]["fields"][key] = issue
            with self.subTest(key=key), self.assertRaises(ValueError):
                list(history_cycles(invalid))

    def join(self, snapshot, *parents):
        ancestry = [part for parent in parents for part in ("-p", parent)]
        return changeset.git(self.root, "-c", "user.name=Trial", "-c", "user.email=test@example.invalid",
                             "commit-tree", snapshot + "^{tree}", *ancestry, "-m", "Merge control").decode().strip()

    def test_the_removal_after_the_move_is_found_across_merges(self):
        path = SHELL + "trial.ts"
        moved = self.commit(BASELINE, BASELINE, {path: b"original\n"})
        removed = self.commit(moved, moved, {path: None})
        other = self.commit(BASELINE, BASELINE, {SHELL + "independent.ts": b"other\n"})
        for parents in [(other, removed), (removed, other)]:
            with self.subTest(parents=parents):
                self.assertEqual(removal(self.root, moved, self.join(other, *parents), path), removed)
        left, right = (self.commit(moved, moved, {SHELL + name: b"other\n"}) for name in ("left.ts", "right.ts"))
        merged = self.join(removed, left, right)
        self.assertEqual(removal(self.root, moved, merged, path), merged)
        copy = self.commit(BASELINE, BASELINE, {path: b"original\n", SHELL + "copy.ts": b"copy\n"})
        self.assertNotEqual(copy, moved)
        unrelated = self.commit(copy, copy, {path: None})
        for parents in [(merged, unrelated), (unrelated, merged)]:
            with self.subTest(parents=parents):
                self.assertEqual(removal(self.root, moved, self.join(merged, *parents), path), merged)

    def test_an_unrelated_repeated_or_missing_removal_is_refused(self):
        path = SHELL + "trial.ts"
        moved = self.commit(BASELINE, BASELINE, {path: b"original\n"})
        removed = self.commit(moved, moved, {path: None})
        copy = self.commit(BASELINE, BASELINE, {path: b"original\n", SHELL + "copy.ts": b"copy\n"})
        unrelated = self.commit(copy, copy, {path: None})
        again = self.commit(moved, moved, {path: None, SHELL + "again.ts": b"again\n"})
        restored = self.commit(moved, removed, {})
        for name, head in [("missing", moved), ("unrelated", self.join(moved, moved, unrelated)),
                           ("both sides", self.join(removed, removed, again)),
                           ("recreated", self.commit(restored, restored, {path: None}))]:
            with self.subTest(name), self.assertRaisesRegex(ValueError, "Expected one removal"):
                removal(self.root, moved, head, path)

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
