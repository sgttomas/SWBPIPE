"""VER-020 must reject a plausible partial deletion, skipped solve or lost input."""

from contextlib import redirect_stdout
from dataclasses import replace
from io import StringIO
import json
from pathlib import Path
from tempfile import TemporaryDirectory
import unittest

from product.checks import departures
from product.reference.archive import encode
from . import d4_compare as compare, d4_inventory as inventory, held, replay


class Inventory(unittest.TestCase):
    def setUp(self):
        self.whole = inventory.SOLVER + "old.rs"
        self.shared = inventory.SOLVER + "shared.rs"
        self.verifier = "product/crates/results/src/verifier.rs"
        self.old = departures.Row("", "", "", "live", frozenset([self.whole, self.shared]),
                                  shared=frozenset([(self.shared, "item:original")]))
        self.kept = departures.Row("", "", "", "live", frozenset([self.verifier]))
        self.before = {inventory.D4: self.old, inventory.D2: self.kept}
        self.after = {inventory.D4: departures.Row("", "", "", "closed"), inventory.D2: self.kept}
        self.files = {self.whole: ("100644", "blob", "old")}
        self.sources = {self.shared: b"fn ordinary() {}", self.verifier: b"fn verify() {}"}

    def compare(self, *, moved=None, stale=None):
        candidates = {file: ("100644", "blob", blob) for file, blob in self.sources.items()}
        inventory.transition(self.before, self.after, self.files, candidates, self.sources.__getitem__,
                             stale or {}, moved or {})

    def test_stale_original_renamed_copy_and_renamed_branch(self):
        self.compare()
        for path in (self.whole, inventory.SOLVER + "renamed.rs"):
            self.sources[path] = "old"
            with self.assertRaisesRegex(ValueError, "surviving D-4"):
                self.compare()
            self.sources[path] = b"fn moved_and_changed() {}"
            with self.assertRaisesRegex(ValueError, "surviving whole"):
                self.compare(moved={self.whole: (path, True)})
            del self.sources[path]
        self.sources[inventory.SOLVER + "moved.rs"] = b"fn original() {}"
        with self.assertRaisesRegex(ValueError, "surviving item:original"):
            self.compare()

    def test_switch_outside_the_record_and_unrelated_departures_still_count(self):
        with self.assertRaisesRegex(ValueError, "selectors"):
            self.compare(stale={"product/browser/other.rs": [20]})
        self.after[inventory.D2] = replace(self.kept, state="closed")
        with self.assertRaisesRegex(ValueError, "P-35a"):
            self.compare()
        self.after[inventory.D2] = self.kept
        del self.sources[self.verifier]
        with self.assertRaisesRegex(ValueError, "missing paths"):
            self.compare()

    def test_live_inventory_includes_callers_outside_the_record(self):
        revision = inventory.changeset.commit(inventory.ROOT, "HEAD")
        report = inventory.live(inventory.ROOT, revision)
        self.assertIn("product/reference/browser/lowering.rs", report["sites"])
        self.assertIn("product/runner/swbpipe-checks.json", report["sites"])
        self.assertIn(inventory.SOLVER + "held_status.rs", report["whole"])
        self.assertIn((inventory.SOLVER + "lib.rs", "item:held_status"), report["items"])
        self.assertIn(inventory.RESULTS + "preview_held_status.rs", report["verifiers"])
        self.assertNotIn(inventory.RESULTS + "preview_held_status.rs", report["whole"])
        with self.assertRaisesRegex(ValueError, "distinct retirement"):
            inventory.retirement(inventory.ROOT, revision, revision, revision)

    def test_retirement_cannot_also_switch_off_the_combination_certificate(self):
        source = b"combination_certificate::publish Step::Evidence Step::SourceRecovery"
        inventory.later_steps(lambda _: source)
        with self.assertRaisesRegex(ValueError, "premature removal"):
            inventory.later_steps(lambda _: source.replace(b"Step::Evidence", b""))

    def test_fixed_entry_population(self):
        root = inventory.ROOT
        rows = list(replay.population(root))
        self.assertEqual(len(compare.held_inputs(rows)), 7)
        self.assertEqual(len(compare.typed_calls(root, rows)), 587)
        dropped = [r for r in rows if r["id"] != compare.NO_DERIVATION]
        with self.assertRaisesRegex(ValueError, "incomplete"):
            compare.held_inputs(dropped)
        duplicate = next(r for r in rows if r["id"] == compare.NO_DERIVATION)
        with self.assertRaisesRegex(ValueError, "unexpected held input"):
            compare.held_inputs([*rows, duplicate])


class History(unittest.TestCase):
    """Four branches where both parents retain the file that the merge deletes."""

    def setUp(self):
        folder = TemporaryDirectory()
        self.addCleanup(folder.cleanup)
        self.root = Path(folder.name)
        self.git("init", "-q", "-b", "main")
        self.blobs = {}
        self.whole = inventory.SOLVER + "obsolete/whole.rs"
        self.lib = inventory.SOLVER + "lib.rs"
        self.caller = inventory.VERIFY + "prepare.py"
        self.common = {
            inventory.SOLVER + name + ".rs": "fn " + symbol + "() {}"
            for name, symbol in inventory.ORDINARY.items()
        }
        for name in ("semantic_contract", "retained_precision", "physics_source", "source_blocks",
                     "load_reference_source", "combination_certificate"):
            self.common[inventory.RESULTS + name + ".rs"] = f"mod {name};"
        for name in ("combination_certificate", "membrane_publication_range", "formation_guard", "source_recovery"):
            self.common[inventory.SOLVER + name + ".rs"] = f"mod {name};"
        self.common[self.lib] = "fn retained(){ combination_certificate::publish(Step::Evidence, Step::SourceRecovery); }"
        self.measurement = {inventory.VERIFY + name + ".py": "def run(): pass" for name in (
            "measurement", "measurement_controls", "measurement_references", "measurement_report")}
        self.live = {self.whole: "fn original() {}", self.caller: "flag = 'swbpipe_replay'",
                     self.lib: self.common[self.lib] + "\n#[cfg(swbpipe_replay)] mod old;",
                     inventory.structure.RECORD: self.record(False)}
        self.closed = {inventory.structure.RECORD: self.record(True)}

    def record(self, closed):
        paths = [self.whole, self.lib, self.caller]
        marker = "closed" if closed else json.dumps(dict(paths=paths, shared={self.lib: ["item:old"]}))
        kept = json.dumps(dict(paths=[inventory.RESULTS + "combination_certificate.rs"]))
        return f"""## 13. Parts
| MOD-07 | Case | Given | Input | Built | none |
| MOD-20 | Engine | Given | Input | External | none |
### Locations
| MOD-07 | Case | `product/crates/case-solving/` | built |
| MOD-20 | Engine | external | external |
| D-2 | Results | {inventory.D2[1]} | - | {kept} |
| D-4 | Replay | {inventory.D4[1]} | - | {marker} |
## 14. Entries
"""

    def git(self, *args, data=None):
        return inventory.changeset.git(self.root, *args, data=data).decode().strip()

    def commit(self, branch, files, *parents, link=None):
        # Why: Write the exact two-parent trees without depending on a merge strategy or touching the checkout.
        self.git("read-tree", "--empty")
        entries = []
        for path, source in files.items():
            if source not in self.blobs:
                self.blobs[source] = self.git("hash-object", "-w", "--stdin", data=source.encode())
            mode = "120000" if link == path else "100644"
            entries.append(f"{mode} {self.blobs[source]}\t{path}\n")
        self.git("update-index", "--index-info", data="".join(entries).encode())
        args = [arg for parent in parents for arg in ("-p", parent)]
        digest = self.git("-c", "user.name=Test", "-c", "user.email=test@example.invalid",
                          "commit-tree", self.git("write-tree"), *args, "-m", branch)
        self.git("update-ref", "refs/heads/" + branch, digest)
        return digest

    def history(self, early):
        start = self.commit("main", self.common | self.live)
        measured = self.commit("main", self.common | self.live | self.measurement, start)
        retained = self.common | self.live | ({} if early else self.measurement)
        fork = start if early else measured
        one = self.commit("left", dict(retained, left="left"), fork)
        two = self.commit("right", dict(retained, right="right"), fork)
        removed = self.common | self.closed | dict(left="left", right="right")
        merge = self.commit("integration", removed | ({} if early else self.measurement), one, two)
        head = self.commit("main", removed | self.measurement, measured, merge)
        return measured, head

    def assess(self, measured, head):
        output = StringIO()
        with redirect_stdout(output):
            inventory.main(self.root, ["--base", measured, "--measured", measured, "--head", head])
        return json.loads(output.getvalue())

    def test_early_deletion_in_the_second_parent_of_a_later_merge(self):
        measured, head = self.history(early=True)
        with self.assertRaisesRegex(ValueError, "premature removal on side branch"):
            self.assess(measured, head)

    def test_permitted_merge_and_substituted_parent_directory(self):
        measured, head = self.history(early=False)
        result = self.assess(measured, head)
        self.assertIn(self.whole, result["whole"])
        self.assertEqual((result["measured"], result["head"]), (measured, head))
        self.assertEqual(result["scope"], "source and history only")
        directory = str(Path(self.whole).parent)
        bad = self.commit("main", self.common | self.closed | self.measurement | {directory: "hidden"},
                          head, link=directory)
        with self.assertRaisesRegex(ValueError, "symlink"):
            self.assess(measured, bad)
        stale = self.commit("main", self.common | self.closed | self.measurement | {self.whole: "fn renamed() {}"},
                            bad)
        with self.assertRaisesRegex(ValueError, "surviving paths"):
            self.assess(measured, stale)


class Results(unittest.TestCase):
    def test_source_names_alone_cannot_supply_a_run(self):
        with TemporaryDirectory() as folder:
            path = Path(folder)
            with self.assertRaises(FileNotFoundError):
                compare.before_removal(path / "enabled", path / "disabled", path / "report", [])
            with self.assertRaisesRegex(ValueError, "unrecorded"):
                compare.recorded_build(path, "release")

    def test_omitting_a_trial_is_not_an_empty_change(self):
        with TemporaryDirectory() as folder:
            path = Path(folder) / "requests"
            path.write_bytes(b"")
            with self.assertRaisesRegex(ValueError, "missing .* replies"):
                compare.measurement_controls.census([compare.Scan(path, {})])

    def test_control_at_dispatch_cannot_stand_in_for_an_original_iteration(self):
        env = dict(status=dict(mechanics="MECHANICS_SOLVED"), contract_evidence={})
        raw = encode([{}, dict(Ok=env)])
        compare.verify_trace(compare.NO_DERIVATION, "dense_scrutiny", {}, ["dispatch"], raw)
        with self.assertRaisesRegex(ValueError, "incomplete held route"):
            compare.verify_trace("other", "dense_scrutiny", {}, ["dispatch"], raw)
        with self.assertRaisesRegex(ValueError, "unexpected held derivation"):
            compare.verify_trace(compare.NO_DERIVATION, "dense_scrutiny", {}, held.ROUTE, raw)

    def test_solved_and_refused_bytes_and_sign_of_zero(self):
        for payload in (b'[{},{"Ok":{"value":0.0}}]', b'[{},{"Err":"refused"}]'):
            compare.identical("case", payload, payload)
            with self.assertRaisesRegex(ValueError, "changed exact-route bytes"):
                compare.identical("case", payload, payload + b" ")
        with self.assertRaisesRegex(ValueError, "changed exact-route bytes"):
            compare.identical("case", b"0.0", b"-0.0")

    def test_skipped_iteration_and_exchanged_source_are_not_a_held_solve(self):
        mode = "sparse_interactive"
        combo = dict(id="difference", minuend_id="O", subtrahend_id="S")
        record = dict(combination_id="difference", subtrahend_support_state="minuend_final",
                      source=dict(load_case_id="O", solver_mode=mode),
                      target=dict(load_case_id="S"), held_solve=dict(converged=False),
                      standing=dict(kind="not_established"))

        def check(steps):
            env = dict(status=dict(mechanics="MECHANICS_SOLVED"),
                       contract_evidence=dict(held_status_derivation=[record]))
            compare.verify_trace("input", mode, combo, steps, encode([{}, dict(Ok=env)]))

        check(held.ROUTE)
        for stage in held.ROUTE:
            with self.assertRaisesRegex(ValueError, "incomplete held route"):
                check([s for s in held.ROUTE if s != stage])
        record["source"]["load_case_id"] = "S"
        with self.assertRaisesRegex(ValueError, "wrong held operands"):
            check(held.ROUTE)
