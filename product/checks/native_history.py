"""Check the application and solve-process transfer against the earlier desktop tree."""
from collections import defaultdict
from itertools import batched
from pathlib import Path
import re
import tempfile
import unittest
from unittest.mock import patch

from product.checks import changeset, structure
from product.checks.lineage import BASELINE
from product.runner.verification.history import history as moved, tree


EARLIER = "apps/desktop/src-tauri/"
APP = "product/app/"
WORKER = "product/crates/solve-process/"
STORE = "product/crates/project-store/"
TOOLS = "product/crates/assistant-tools/"
RULES = "product/crates/rules/"
HOST = "product/crates/assistant-host/"
AGENT = "src/embedded_agent/"
# Why: Written from account rows P-59 and P-60, so a file that never arrives fails by name.
HOST_FILES = {AGENT + name + ".rs" for name in (
    "keychain_native", "provider_store", "http_relay", "http_relay/offer", "loopback", "relay_policy",
    "sandbox", "macos", "process_scope")}
AWAITED = {AGENT + name + ".rs" for name in ("http_relay", "http_relay/offer", "macos")}
WRITER = "src/atomic_report_package_save.rs"
SHARED = "src/lib.rs"
FRAME = re.compile(rb"\b(?:ATST|TAG_ATTESTATION|d_[MS]|SOLVED_(?:MODEL|RESULT)_DOMAIN|"
                   rb"streamed_digest|holds_attested_solve|MAX_ATTESTED_SOLVES)\b|"
                   rb"(?i:attestation|user_release\.(?:solved_model|solved_result))")

# Why: The account gives some neighbours a family of files or a feature, rather than every test filename.
RESERVED = {
    "P-26a": r"src/model_settings_persistence_tests\.rs",
    "P-26b": r"src/(?:model_states|analysis_runs|saved_package_entries)(?:_tests)?\.rs",
    "P-26c": r"src/(?:analysis_run_v03_.*|native_persistence(?:_tests)?|stored_.*)\.rs",
    "P-27": r"src/model_document_.*\.rs",
    "P-28a": r"src/autosave.*\.rs",
    "P-28b": r"src/(?:backup(?:_tests)?|atomic_report_package_save)\.rs",
    "P-31d": r"src/(?:rule_solver_selection(?:_tests)?|rule_check_(?:handle|object_form)_tests)\.rs",
    "P-36a": r"src/(?:result_.*|native_verdict(?:_tests)?|diagnostics_presentation(?:_tests)?)\.rs",
    "P-36b": r"src/(?:native_csv_stream(?:_tests)?|native_result_download)\.rs",
    "P-38c": (r"src/(?:report_render_.*|report_view|rendered_report_.*|exact_source_binding|"
              r"report_session_diagnostics(?:_tests)?|report_standing_package_tests|object_form_tests|user_release_save_tests)\.rs"),
    "P-38e": r"src/(?:handoff_package(?:_publish)?|report_package_(?:bridge|save)|export_disposition_screen)\.rs",
    "P-42": r"src/mbf_.*\.rs",
    "P-55": r"src/hanger_sizing_job(?:_tests)?\.rs",
    "P-56": r"src/(?:native_smoke_(?:inject|reach_scan_tests)|after_worker_perf_tests)\.rs",
    "P-58": r"(?:resources/agent-capability-catalog\.json|src/embedded_agent/(?:catalog|dispatcher|live_host|numeric|protocol|mod)\.rs)",
    "P-58b": r"src/embedded_agent/webview_bridge\.rs",
    "P-59": r"src/embedded_agent/(?:keychain_native|provider_store|http_relay(?:/.*)?|loopback|relay_policy)\.rs",
    "P-60": r"src/embedded_agent/(?:sandbox|macos|process_scope)\.rs",
    "P-61": (r"(?:resources/agent-runtime-checks/codex\.json|src/embedded_agent/(?:installation|supplier(?:/.*)?|"
             r"live_runtime|session_driver(?:/.*)?|stdio_pump|framing|host_test_peer|session_fixture)\.rs|"
             r"src/embedded_agent/relay_model\.json)"),
    "X-07": r"src/(?:solve_attestation|user_release_(?:admission|reach_scan)(?:_tests)?)\.rs",
}


# Why: Each part of the earlier history store became the part of the project store that does its work.
HISTORY = {
    "model_states": "src/states", "analysis_runs": "src/solves", "saved_package_entries": "src/entries",
    "native_persistence": "src/results_write", "stored_custody": "src/results_read",
    "stored_read": "src/memory", "stored_save": "src/project_save",
    "stored_model_document_export": "src/project_open", "stored_run_guard": "src/changed_file",
    "analysis_runs_tests": "tests/solves", "saved_package_entries_tests": "tests/entries",
    "native_persistence_tests": "tests/results", "stored_custody_tests": "tests/pages",
    "stored_save_tests": "tests/project", "stored_run_guard_tests": "tests/changed_file",
    "stored_read_sqlite_u1": "tests/memory",
}


def allocation(files, locations):
    if locations["P-47"] != EARLIER or locations["P-28c"] != EARLIER + "src/close_guard.rs":
        raise ValueError("Check the earlier desktop and close guard locations")
    neighbours = {name for name, location in locations.items() if "src-tauri" in location}
    if neighbours != set(RESERVED).difference({"P-56"}) | {"P-47", "P-28c"} or "P-56" not in locations:
        raise ValueError("Reconcile the desktop's neighbours with the earlier version account")
    carried, keep = {}, {"Cargo.lock", SHARED}
    for path in files:
        if not path.startswith(EARLIER):
            continue
        relative = path[len(EARLIER):]
        matches = [key for key, pattern in RESERVED.items() if re.fullmatch(pattern, relative)]
        if len(matches) > 1:
            raise ValueError(f"More than one owner for {path}: {matches}")
        if matches or relative == "Cargo.lock":
            keep.add(relative)
        else:
            prefix = WORKER if relative in {"src/solve_worker.rs", "src/worker_alloc.rs"} else APP
            carried[relative] = prefix + relative
    return carried, keep


def check_protocol(path, body):
    if hit := FRAME.search(body):
        raise ValueError(f"{path} still has {hit[0].decode()}")


def possible_copies(root, past, origins):
    """Follow additions forward, including intermediate names outside the product and on other merge parents."""
    additions = defaultdict(list)
    for name, edges in past.added.items():
        for edge in edges:
            additions[edge].append(name)

    # Why: Group new paths by parent and limit the command length even for a large import.
    seen, frontier = set(), origins
    while frontier:
        seen.update(frontier)
        found = set()
        for sources in batched(frontier, 128):
            for edge, names in additions.items():
                for targets in batched(names, 128):
                    matches = changeset.git(root, "--literal-pathspecs", "-c", "diff.renameLimit=0",
                                            "diff-tree", "-r", "-z", "-C", "--find-copies-harder",
                                            "--name-only", "--diff-filter=CR", *edge, "--", *sources, *targets)
                    found.update(matches.decode().split("\0")[:-1])
        frontier = found - seen
    return seen


def continues(past, path, start, tip, *, edits):
    """Follow one path within its lifetime, preferring the parent whose file a merge kept."""
    seen, pending = set(), [tip]
    while pending:
        here = pending.pop()
        if here == start:
            return True
        if here in seen:
            continue
        seen.add(here)
        parents = past.parents.get(here, ())
        held, modified = [], []
        for parent in parents:
            step = past.steps[parent, here].get(path)
            if step is None:
                held.append(parent)
            elif step.status == "M" and (edits or step.old == step.new):
                modified.append(parent)
        pending.extend(held or modified)
    return False


def proven_overwrites(root, past, head, forbidden, candidates):
    """Match a Git-confirmed addition to an exact overwrite while that version is still present."""
    copies = defaultdict(list)
    for name in candidates - forbidden:
        for parent, oid in past.added.get(name, ()):
            source = changeset._source(root, parent, oid, name)
            if source in forbidden:
                original = changeset.git(root, "rev-parse", f"{parent}:{source}").decode().strip()
                if original == past.first[source]:
                    copies[past.steps[parent, oid][name].new].append((name, oid, source))
    if not copies:
        return
    for (parent, oid), rows in past.steps.items():
        for dest, step in rows.items():
            if step.status not in ("M", "T") or step.new not in copies or not step.mode.startswith("100"):
                continue
            if not dest.startswith("product/") or dest not in past.present:
                continue
            if not all(changeset._new_content(past.steps[p, oid], dest) for p in past.parents[oid]):
                continue
            for name, start, source in copies[step.new]:
                if continues(past, name, start, parent, edits=False) and continues(past, dest, oid, head, edits=True):
                    yield f"{dest} from {source}"


def inherited_files(root, base, head, forbidden, present):
    past = changeset.history(root, base, head)
    blobs = {past.first[name]: name for name in forbidden}
    # Why: Git does not report copies over existing files. Keep exact copies even if later edited or renamed.
    origins = defaultdict(set)
    for name in forbidden:
        origins[name].add(name)
    for rows in past.steps.values():
        for name, step in rows.items():
            if step.new in blobs:
                origins[name].add(blobs[step.new])
    for name, (_, _, oid) in present.items():
        if oid in blobs:
            origins[name].add(blobs[oid])
    candidates = possible_copies(root, past, origins)
    yield from proven_overwrites(root, past, head, forbidden, candidates)
    # Why: A restricted search can suggest a copy whose best source in the full tree is unrelated.
    for name in candidates & past.present:
        if not name.startswith("product/"):
            continue
        sources = origins.get(name)
        if not sources:
            earlier = changeset.earlier_names(root, base, head, name)
            sources = {source for prior in earlier & origins.keys() for source in origins[prior]}
        for source in sources:
            yield f"{name} from {source}"


class NativeHistory(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        cls.root = Path(__file__).resolve().parents[2]
        cls.head = changeset.commit(cls.root, "HEAD")
        cls.prior = tree(cls.root, BASELINE)
        cls.present = tree(cls.root, cls.head)
        cls.carried, cls.keep = allocation(cls.prior, structure.earlier_locations(cls.root, cls.head))

    def test_a_location_read_is_bound_to_the_named_commit_and_a_unique_row(self):
        header = b"PartID,LocationAtA47e75ffc9\n"
        row = b"P-01,area/\n"
        for entry, body, expected in [
            (b"100644 blob original", header + row, {"P-01": "area/"}),
            (b"120000 blob link", header + row, None),
            (b"100644 blob original", header + row + row, None),
            (b"100644 blob original", header + b",area/\n", None),
            (b"100644 blob original", header + b"P-01,\n", None),
        ]:
            with self.subTest(entry=entry, body=body), patch.object(changeset, "commit", return_value="pinned"), \
                    patch.object(changeset, "git", side_effect=[entry, body]) as git:
                if expected is None:
                    with self.assertRaises(ValueError):
                        structure.earlier_locations(self.root, "candidate")
                else:
                    self.assertEqual(structure.earlier_locations(self.root, "candidate"), expected)
                    self.assertEqual(git.call_args.args[-1].partition(":")[0], "pinned")

    def test_the_whole_native_side_and_the_shared_entry(self):
        transfers = set()
        for relative, target in self.carried.items():
            original = EARLIER + relative
            self.assertIn(target, self.present, original)
            transfers.add(moved(self.root, BASELINE, self.head, original, target, self.prior[original][2]))
        self.assertEqual(len(transfers), 1)
        transfer = tree(self.root, transfers.pop())
        for relative, target in self.carried.items():
            self.assertEqual(transfer[target], self.prior[EARLIER + relative], relative)
            self.assertNotIn(EARLIER + relative, transfer, relative)
        remaining = {p[len(EARLIER):] for p in self.present if p.startswith(EARLIER)}
        models = {name for name in self.keep if re.fullmatch(RESERVED["P-27"], name)} | {WRITER}
        self.assertEqual(len(models), 5)
        csv = {name for name in self.keep if re.fullmatch(RESERVED["P-36b"], name)}
        self.assertEqual(len(csv), 3)
        csv_moves = {moved(self.root, BASELINE, self.head, EARLIER + name, APP + name, self.prior[EARLIER + name][2])
                     for name in csv}
        self.assertEqual(len(csv_moves), 1)
        at_move = tree(self.root, csv_moves.pop())
        for name in csv:
            self.assertIn(APP + name, self.present)
            self.assertEqual(at_move[APP + name], self.prior[EARLIER + name])
            self.assertNotIn(EARLIER + name, at_move)
        tools = {name for name in self.keep if re.fullmatch(RESERVED["P-58"], name)
                 and name != "src/embedded_agent/mod.rs"}
        self.assertEqual(len(tools), 6)
        moves = {}
        for name in tools:
            folder = "generated/catalogue/" if name.startswith("resources/") else "src/"
            target = TOOLS + folder + Path(name).name
            self.assertIn(target, self.present)
            source = EARLIER + name
            moves[source] = (target, moved(self.root, BASELINE, self.head, source, target, self.prior[source][2]))
            self.assertIn(source, changeset.earlier_names(self.root, BASELINE, self.head, target))
        self.assertEqual(len({commit for _, commit in moves.values()}), 1)
        before_edits = tree(self.root, next(iter(moves.values()))[1])
        for source, (target, _) in moves.items():
            self.assertNotIn(source, before_edits)
            self.assertEqual(before_edits[target], self.prior[source], source)
        kept = {name for name in self.keep if Path(name).stem in HISTORY}
        host = HOST_FILES - AWAITED
        selection = {"src/rule_solver_selection.rs": RULES + "src/rule_solver_selection.rs",
                     "src/rule_solver_selection_tests.rs": RULES + "tests/rule_solver_selection_tests.rs"}
        for name, target in selection.items():
            self.assertIn(target, self.present)
            self.assertNotIn(EARLIER + name, self.present)
            commit = moved(self.root, BASELINE, self.head, EARLIER + name, target, self.prior[EARLIER + name][2])
            self.assertEqual(tree(self.root, commit)[target], self.prior[EARLIER + name])
        self.assertEqual(remaining, self.keep - models - csv - tools - kept - host - selection.keys())
        self.assertEqual(set(self.carried) & remaining, {SHARED})
        for name in remaining:
            self.assertEqual(self.prior[EARLIER + name], self.present[EARLIER + name], name)
        self.assertEqual(len(self.carried.keys() | remaining | models | csv | tools | kept | host | selection.keys()), 138)

    def test_the_stress_and_ratio_table_carries_the_earlier_files_before_adaptation(self):
        earlier = "apps/desktop/src/features/results/"
        panel = "product/window/shell/src/features/stress-ratio/"
        location = structure.earlier_locations(self.root, self.head)["P-37c"]
        self.assertEqual(location, earlier + "StressRatioTablePanel, stressRatioTable.ts")
        names = {path.removeprefix(earlier) for path in self.prior
                 if path.startswith((earlier + "StressRatioTablePanel", earlier + "stressRatioTable"))}
        carried = {name: name for name in ("StressRatioTablePanel.tsx", "StressRatioTablePanel.test.tsx",
                                            "stressRatioTable.ts", "stressRatioTable.test.ts")}
        carried["stressRatioTableCsv.ts"] = "stressRatioSave.ts"
        # Why: P-37c takes ratios only from rule-pack outcomes. The browser no longer derives a table.
        excluded = "StressRatioTablePanel.derivation.test.tsx"
        self.assertEqual(names, set(carried) | {excluded})
        self.assertEqual(self.present[earlier + excluded], self.prior[earlier + excluded])
        for name, destination in carried.items():
            source, target = earlier + name, panel + destination
            with self.subTest(source=source):
                self.assertNotIn(source, self.present)
                self.assertIn(target, self.present)
                commit = moved(self.root, BASELINE, self.head, source, target, self.prior[source][2])
                self.assertEqual(tree(self.root, commit)[target], self.prior[source])
        for name in names:
            source = earlier + name
            changed = changeset.git(self.root, "log", "--full-history", "--no-renames",
                                    "--diff-filter=AMT", "--format=%H", f"{BASELINE}..{self.head}", "--", source)
            self.assertFalse(changed, source)

    def test_each_assistant_host_file_moves_unchanged_or_is_still_awaited(self):
        self.assertLessEqual(AWAITED, HOST_FILES)
        self.assertEqual(HOST_FILES, {name for name in self.keep for row in ("P-59", "P-60")
                                      if re.fullmatch(RESERVED[row], name)})
        for name in HOST_FILES:
            with self.subTest(name=name):
                if name in AWAITED:
                    self.assertEqual(self.present[EARLIER + name], self.prior[EARLIER + name])
                    self.assertNotIn(HOST + name, self.present)
                    continue
                self.assertIn(HOST + name, self.present)
                self.assertNotIn(EARLIER + name, self.present)
                commit = moved(self.root, BASELINE, self.head, EARLIER + name, HOST + name, self.prior[EARLIER + name][2])
                self.assertEqual(tree(self.root, commit)[HOST + name], self.prior[EARLIER + name])
                self.assertIn(EARLIER + name, changeset.earlier_names(self.root, BASELINE, self.head, HOST + name))

    def test_model_files_move_with_the_writer_and_exclude_the_old_screening_path(self):
        earlier = {EARLIER + name: STORE + name for name in self.keep if re.fullmatch(RESERVED["P-27"], name)}
        self.assertEqual(len(earlier), 4)
        earlier[EARLIER + WRITER] = STORE + "src/atomic_save.rs"
        feature = "apps/desktop/src/features/model-file/"
        earlier.update({path: "product/window/shell/" + path.removeprefix("apps/desktop/")
                        for path in self.prior if path.startswith(feature)})
        self.assertEqual(len(earlier), 20)
        moves = {moved(self.root, BASELINE, self.head, original, target, self.prior[original][2])
                 for original, target in earlier.items()}
        self.assertEqual(len(moves), 1)
        commit, = moves
        changes = changeset.git(self.root, "diff", "--no-renames", "--name-status", commit+"^", commit, "--", "apps").decode()
        self.assertEqual(set(changes.splitlines()), {"D\t"+source for source in earlier})
        at_move = tree(self.root, commit)
        for source, target in earlier.items():
            self.assertEqual(at_move[target], self.prior[source], source)
            self.assertNotIn(source, self.present)
            self.assertIn(target, self.present)
        bindings = {APP + "src/services/" + name + ".rs" for name in ("open_model", "save_model")}
        self.assertTrue(bindings.issubset(self.present))
        for path in self.present:
            if path.startswith(STORE+"src/") or path in bindings | {STORE+"Cargo.toml", APP+"src/session/files.rs"}:
                body = changeset.git(self.root, "show", f"{self.head}:{path}")
                self.assertNotRegex(body, rb"(?i)report_package|\.opsproj|export_disposition|screen_disposition|library_lookup|store_library|swbpipe[_-]libraries", path)

    def test_the_earlier_history_store_becomes_the_project_store(self):
        named = {name for name in self.keep
                 if re.fullmatch(RESERVED["P-26b"], name) or re.fullmatch(r"src/(?:native_persistence|stored_).*", name)}
        self.assertEqual({Path(name).stem for name in named}, set(HISTORY))
        moves = {}
        for name in named:
            source, target = EARLIER + name, STORE + HISTORY[Path(name).stem] + ".rs"
            moves[source] = (target, moved(self.root, BASELINE, self.head, source, target, self.prior[source][2]))
            self.assertIn(source, changeset.earlier_names(self.root, BASELINE, self.head, target))
            self.assertNotIn(source, self.present)
        commit, = {commit for _, commit in moves.values()}
        at_move = tree(self.root, commit)
        for source, (target, _) in moves.items():
            self.assertEqual(at_move[target], self.prior[source], source)

    def test_project_panels_move_whole_before_adaptation(self):
        earlier = "apps/desktop/src/features/"
        rebuilt = "product/window/shell/src/features/"
        locations = structure.earlier_locations(self.root, self.head)
        self.assertEqual(locations["P-29a"], earlier + "history/")
        self.assertTrue(locations["P-55"].startswith(earlier))
        self.assertIn("project-storage/", locations["P-55"].split(";")[0].split(", "))
        # Why: The file replaces the local project index, its web prompts and the old comparisons.
        retired = {
            "history/compareRuns.test.tsx",
            "history/compareStates.test.tsx",
            "history/historyLongProjectId.test.tsx",
            "project-storage/ReplaceProjectPrompt.tsx",
            "project-storage/UnsavedChangesPrompt.cannotSave.test.tsx",
            "project-storage/UnsavedChangesPrompt.tsx",
            "project-storage/guardC1Sinks.test.tsx",
            "project-storage/guardC2Ownership.test.tsx",
            "project-storage/guardC3WriteThenAdopt.test.tsx",
            "project-storage/guardC4Identity.test.tsx",
            "project-storage/guardC5Continuation.test.tsx",
            "project-storage/guardDirectApply.test.tsx",
            "project-storage/guardMove.test.tsx",
            "project-storage/guardNativeReply.test.tsx",
            "project-storage/guardRefusalOutcome.test.ts",
            "project-storage/guardRules.test.tsx",
            "project-storage/guardRulesAB.test.tsx",
            "project-storage/guardStoredBase.test.tsx",
            "project-storage/guardWords.test.tsx",
            "project-storage/guardWorkInHand.test.tsx",
            "project-storage/guardWriteEndings.test.tsx",
            "project-storage/modalHolds.test.ts",
            "project-storage/modalHolds.ts",
            "project-storage/modalLayers.ts",
            "project-storage/replaceProjectPrompt.test.tsx",
            "project-storage/storedProjectConflict.ts",
            "project-storage/unsavedChangesGuard.cannotSave.test.ts",
            "project-storage/unsavedChangesGuard.ts",
            "project-storage/unsavedChangesPrompt.test.tsx",
            "project-storage/unsavedChangesPromptWording.test.tsx",
            "project-storage/workEnteredClasses.test.tsx",
            "project-storage/workEnteredGuard.test.tsx",
            "project-storage/workLossGuards.test.tsx",
        }
        sources = {name.removeprefix(earlier) for name in self.prior
                   if name.startswith((earlier + "history/", earlier + "project-storage/"))}
        self.assertEqual(len(sources), 43)
        self.assertFalse(retired - sources)
        transfers = set()
        for name in sorted(sources):
            source, target = earlier + name, rebuilt + name
            with self.subTest(source=source):
                self.assertNotIn(source, self.present)
                transfers.add(moved(self.root, BASELINE, self.head, source, target, self.prior[source][2]))
                if name in retired:
                    self.assertNotIn(target, self.present)
                else:
                    self.assertIn(source, changeset.earlier_names(self.root, BASELINE, self.head, target))
        transfer, = transfers
        snapshot = tree(self.root, transfer)
        for name in sources:
            self.assertEqual(snapshot[rebuilt + name], self.prior[earlier + name], name)

    def test_no_worker_release_protocol_or_inherited_source(self):
        self.check_release_files(self.root, BASELINE, self.head, self.present)
        for token in (b'ATST', b'attestation', b'd_M', b'd_S', b'openpipestress.user_release.solved_model.v1',
                      b'SOLVED_RESULT_DOMAIN', b'holds_attested_solve', b'streamed_digest'):
            with self.assertRaisesRegex(ValueError, "worker.rs"):
                check_protocol("worker.rs", b"example " + token)

    def check_release_files(self, root, base, head, present):
        forbidden = {EARLIER + name for name in self.keep if re.fullmatch(RESERVED["X-07"], name)}
        self.assertEqual(len(forbidden), 5)
        inherited = sorted(set(inherited_files(root, base, head, forbidden, present)))
        if inherited:
            self.fail("Inherited release sources:\n" + "\n".join(inherited))
        for path, (_, _, oid) in present.items():
            if path.startswith((WORKER, APP)):
                check_protocol(path, changeset.git(root, "cat-file", "blob", oid))

    def test_release_sources_are_refused_across_the_whole_product(self):
        with tempfile.TemporaryDirectory() as folder:
            root = Path(folder)

            def git(*args):
                return changeset.git(root, "-c", "user.name=Test", "-c", "user.email=test@example.invalid",
                                     "-c", "commit.gpgSign=false", *args).decode().strip()

            def write(name, body):
                path = root / name
                path.parent.mkdir(parents=True, exist_ok=True)
                path.write_bytes(body)

            def commit():
                git("add", "-A")
                git("commit", "-qm", "fixture")
                return git("rev-parse", "HEAD")

            git("init", "-q")
            originals = sorted(EARLIER + name for name in self.keep if re.fullmatch(RESERVED["X-07"], name))
            bodies = [changeset.git(self.root, "cat-file", "blob", self.prior[name][2]) for name in originals]
            for name, body in zip(originals, bodies, strict=True):
                write(name, body)
            existing = "product/checks/previous"
            write(existing, b"ordinary\n")
            similar = bodies[1] + b"different source\n"
            write("other", similar)
            base = commit()

            def check():
                head = commit()
                self.check_release_files(root, base, head, tree(root, head))

            write("product/ordinary", b"ATST\n")
            write("product/from-other", similar)
            write("outside/copy", bodies[0] + b"first change\n")
            write("product/reference/user_release_admission.rs", b"unrelated\n")
            check()

            introduced = git("rev-parse", "HEAD")
            middle = "outside/copy"
            edited = git("rev-parse", f"{introduced}:{middle}")
            ordinary = git("rev-parse", f"{base}:{existing}")

            def branch(parent, files, *others):
                git("read-tree", parent)
                for path, blob in files.items():
                    if blob is None:
                        git("update-index", "--force-remove", "--", path)
                    else:
                        git("update-index", "--add", "--cacheinfo", "100644", blob, path)
                parents = [part for rev in (parent, *others) for part in ("-p", rev)]
                return git("commit-tree", git("write-tree"), *parents, "-m", "trial")

            def examine(head):
                self.check_release_files(root, base, head, tree(root, head))

            copied = branch(introduced, {existing: edited})
            moved = branch(introduced, {existing: edited, middle: None})
            overwritten = branch(base, {existing: edited})
            for head in (copied, moved, branch(moved, {existing: ordinary}),
                         branch(introduced, {existing: edited}, base)):
                with self.subTest(head=head):
                    with self.assertRaises(AssertionError) as caught:
                        examine(head)
                    self.assertIn(f"{existing} from {originals[0]}", str(caught.exception))

            examine(overwritten)
            examine(branch(overwritten, {}, introduced))
            removed = branch(moved, {existing: None})
            examine(branch(removed, {existing: ordinary}))
            gap = branch(introduced, {middle: None})
            unrelated = git("rev-parse", f"{introduced}:product/ordinary")
            reused = branch(gap, {middle: unrelated})
            examine(branch(reused, {existing: unrelated}))
            examine(branch(reused, {existing: edited}))
            replaced = branch(base, {originals[0]: unrelated})
            examine(branch(branch(replaced, {middle: unrelated}), {existing: unrelated}))
            git("read-tree", introduced)

            renamed = "product/runner/renamed"
            write(renamed, (root / "outside/copy").read_bytes() + b"another change\n")
            (root / "outside/copy").unlink()
            commit()
            write(renamed, b"later edit\n")
            with self.assertRaisesRegex(AssertionError, renamed):
                check()
            (root / renamed).unlink()
            check()

            copies = [APP + "src/copied.rs", "product/crates/units/src/copied.rs", WORKER + "copy",
                      "product/window/[one]\ttwo", existing]
            for name, body in zip(copies, bodies, strict=True):
                write(name, body)
            commit()
            write(existing, b"edited after overwrite\n")
            with self.assertRaises(AssertionError) as caught:
                check()
            self.assertCountEqual(str(caught.exception).splitlines()[1:],
                                  [f"{name} from {source}" for name, source in zip(copies, originals, strict=True)])

    def test_same_bytes_without_a_move_or_after_a_gap_do_not_count(self):
        self.reject_broken_moves("native_smoke.rs", APP)
        self.reject_broken_moves(AGENT + "process_scope.rs", HOST)

    def reject_broken_moves(self, path, part):
        with tempfile.TemporaryDirectory() as folder:
            root = Path(folder)

            def git(*args):
                return changeset.git(root, "-c", "user.name=Test", "-c", "user.email=test@example.invalid",
                                     "-c", "commit.gpgSign=false", *args).decode().strip()

            def commit():
                git("add", "-A")
                git("commit", "-qm", "fixture")
                return git("rev-parse", "HEAD")

            git("init", "-q")
            old, new = root / EARLIER / path, root / part / path
            old.parent.mkdir(parents=True)
            new.parent.mkdir(parents=True)
            old.write_text("fn observe() {}\n")
            base = commit()
            oid = git("rev-parse", f"{base}:{EARLIER}{path}")
            git("switch", "-qc", "no-history")
            new.write_bytes(old.read_bytes())
            copy = commit()
            old.unlink()
            with self.assertRaisesRegex(ValueError, Path(path).name):
                moved(root, base, commit(), EARLIER + path, part + path, oid)
            git("switch", "-qc", "transfer", base)
            new.parent.mkdir(parents=True, exist_ok=True)
            old.rename(new)
            new.write_text("fn observe() { }\n")
            with self.assertRaisesRegex(ValueError, Path(path).name):
                moved(root, base, commit(), EARLIER + path, part + path, oid)
            git("switch", "-qc", "unchanged", base)
            new.parent.mkdir(parents=True, exist_ok=True)
            old.rename(new)
            transfer = commit()
            self.assertEqual(moved(root, base, transfer, EARLIER + path, part + path, oid), transfer)
            new.unlink()
            commit()
            new.parent.mkdir(parents=True, exist_ok=True)
            new.write_text(git("show", f"{copy}:{part}{path}") + "\n")
            with self.assertRaisesRegex(ValueError, Path(path).name):
                moved(root, base, commit(), EARLIER + path, part + path, oid)
