"""VER-020 must reject a plausible partial deletion, skipped solve or lost input."""

from contextlib import redirect_stdout
import gzip
from io import StringIO
import json
from pathlib import Path
from tempfile import TemporaryDirectory
import unittest

from product.checks import departures, structure
from product.reference.archive import DATA, attempts, encode, identity
from . import d4_compare as compare, d4_inventory as inventory, held, replay


class Inventory(unittest.TestCase):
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
        self.live = {self.whole: "fn original() {}\n", self.caller: "flag = 'swbpipe_replay'",
                     self.lib: self.common[self.lib] + "\n#[cfg(swbpipe_replay)] mod old;",
                     inventory.structure.RECORD: self.record(False)}
        self.closed = {inventory.structure.RECORD: self.record(True)}

    def record(self, closed, *, keep_verifiers=True):
        paths = [self.whole, self.lib, self.caller]
        marker = "closed" if closed else json.dumps(dict(paths=paths, shared={self.lib: ["item:old"]}))
        kept = json.dumps(dict(paths=[inventory.RESULTS + "combination_certificate.rs"])) if keep_verifiers else "closed"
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

    def test_live_inventory_includes_callers_outside_the_record(self):
        # Why: The runner may come from an export. Use its real sources and index them in the disposable repository.
        root = inventory.ROOT
        record = (root / structure.RECORD).read_text()
        paths = {path for row in departures.parse(record).values() for path in row.paths}
        paths.update(inventory.SOLVER + name + ".rs" for name in inventory.ORDINARY)
        paths.update(p.relative_to(root).as_posix() for p in (root / inventory.RESULTS).glob("*.rs"))
        paths.update((structure.RECORD, "product/reference/browser/lowering.rs", "product/runner/swbpipe-checks.json",
                      "product/runner/verification/prepare.py"))
        revision = self.commit("main", {p: (root / p).read_text() for p in paths})
        output = StringIO()
        with redirect_stdout(output):
            inventory.main(self.root, ["--base", revision])
        report = json.loads(output.getvalue())
        self.assertIn("product/reference/browser/lowering.rs", report["sites"])
        self.assertIn("product/runner/swbpipe-checks.json", report["sites"])
        self.assertIn(inventory.SOLVER + "held_status.rs", report["whole"])
        self.assertIn([inventory.SOLVER + "lib.rs", "item:held_status"], report["items"])
        self.assertIn(inventory.RESULTS + "preview_held_status.rs", report["verifiers"])
        self.assertNotIn(inventory.RESULTS + "preview_held_status.rs", report["whole"])
        with self.assertRaisesRegex(ValueError, "distinct retirement"):
            self.assess(revision, revision)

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

    def test_retirement_rejects_surviving_paths_items_and_other_removals(self):
        measured, head = self.history(early=False)
        retained = self.common | self.closed | self.measurement
        renamed = inventory.SOLVER + "renamed.rs"
        verifier = inventory.RESULTS + "combination_certificate.rs"
        source = self.live[self.whole]
        for branch, path, content, error in (
            ("restored", self.whole, source, "surviving D-4 file"),
            ("rewritten", self.whole, "fn renamed() {}", "surviving paths"),
            ("copy", renamed, source, "surviving D-4 file"),
            ("moved", renamed, source + "fn extra() {}\n", "surviving whole file"),
            ("item", renamed, "mod old;", "surviving item:old"),
            ("switch", "product/browser/other.rs", "#[cfg(swbpipe_replay)] mod other;", "remaining replay"),
            ("reader", verifier, "mod different;", "changed P-35a reader"),
            ("missing", verifier, None, "changed P-35a reader"),
            ("closed", inventory.structure.RECORD, self.record(True, keep_verifiers=False), "live D-2"),
            ("step-a", self.lib, retained[self.lib].replace("Step::Evidence", "true"), "premature removal"),
            ("recovery", inventory.SOLVER + "source_recovery.rs", None, "missing source"),
        ):
            with self.subTest(branch=branch):
                candidate = retained.copy()
                if content is None:
                    del candidate[path]
                else:
                    candidate[path] = content
                revision = self.commit(branch, candidate, head)
                with self.assertRaisesRegex(ValueError, error):
                    self.assess(measured, revision)


class Results(unittest.TestCase):
    fixtures = inventory.ROOT / "fixtures/results"

    def test_source_names_alone_cannot_supply_a_run(self):
        with TemporaryDirectory() as folder:
            path = Path(folder)
            with self.assertRaises(FileNotFoundError):
                compare.before_removal(path / "enabled", path / "disabled", path / "report", [])
            (path / "historical/release").mkdir(parents=True)
            (path / "historical/release/value").touch()
            with self.assertRaisesRegex(ValueError, "unrecorded"):
                compare.main(["held", "--base-target", folder, "--enabled", "enabled", "--disabled", "disabled",
                              "--paired", "report", "requests"])

    def test_omitting_a_trial_is_not_an_empty_change(self):
        with TemporaryDirectory() as folder:
            path = Path(folder)
            for name in ("enabled", "disabled", "report"):
                (path / name).write_text("{}")
            (path / "requests").touch()
            with self.assertRaisesRegex(ValueError, "missing .* replies"):
                compare.before_removal(path / "enabled", path / "disabled", path / "report", [path / "requests"])

    def test_dispatch_only_operator_and_original_inputs(self):
        # Why: The corpus omits empty arrays. Check the exact set before comparing even the numeric tokens.
        def token(text):
            return ("number", text)

        def decode(data):
            return json.loads(data, parse_float=token, parse_int=token)

        key = compare.NO_DERIVATION
        with gzip.open(DATA / "requests.jsonl.gz") as stream:
            line, = [raw for raw in stream if key.encode() in raw]
        captured = decode(line)
        self.assertEqual(captured["id"], key)
        self.assertEqual(identity(json.loads(line)["request"]), key)
        request = captured["request"]
        self.assertEqual(request["materials"], [])
        model = request["model"]
        for field in ("condition_sets", "sections", "spectra"):
            self.assertEqual(model.pop(field), [])
        for material in model["materials"]:
            self.assertEqual(material.pop("temperature_points"), [])
        for operator in model["combinations"]:
            self.assertEqual(operator.pop("terms"), [])
        source = (self.fixtures / "combination_certificate_corpus.json").read_bytes()
        case, = [r for r in decode(source)["documents"] if r["name"] == "pf_held"]
        self.assertEqual(model, case["model"])
        actual, = [r for r in json.loads(source)["documents"] if r["name"] == "pf_held"]
        combo, = [c for c in actual["model"]["combinations"] if c.get("subtrahend_support_state") == "minuend_final"]
        self.assertNotIn("held_status_derivation", actual["document"]["contract_evidence"])
        reply = encode([{"Ok": [[], []]}, {"Ok": actual["document"]}])
        compare.compare_held_reply(key, actual["mode"], combo, None, reply, reply, ["dispatch"])
        with self.assertRaisesRegex(ValueError, "unexpected held derivation"):
            compare.compare_held_reply(key, actual["mode"], combo, None, reply, reply, held.ROUTE)

    def test_whole_pressure_reply_rejects_even_a_changed_zero_sign(self):
        envelope = json.loads((self.fixtures / "pressure_connected_mechanics_sparse.json").read_bytes())
        original = encode([{"Ok": [[], []]}, {"Ok": envelope}])
        label = envelope["model_ref"]
        self.assertTrue(compare.compare_value_reply(label, original, original, True))
        with self.assertRaisesRegex(ValueError, "changed since measurement"):
            compare.compare_value_reply(label, original, original, False)
        root, = [r for r in envelope["results"] if r["id"] == "result:disp:node-fixture-root:ux"]
        self.assertEqual(root["value"].hex(), 0.0.hex())
        root["value"] = -0.0
        changed = encode([{"Ok": [[], []]}, {"Ok": envelope}])
        self.assertEqual(json.loads(original), json.loads(changed))
        for damaged in (changed, original + b" "):
            with self.assertRaisesRegex(ValueError, "changed exact-route bytes"):
                compare.compare_value_reply(label, original, damaged, True)

    def test_original_value_refusal_is_compared_in_full(self):
        refusal = next(r for r in attempts() if r["request"] is None and r["entry"] == "value")
        error = {"Err": refusal["outcome"]["error"]}
        original = encode([error, error])
        self.assertFalse(compare.compare_value_reply(refusal["test"], original, original, False))
        with self.assertRaisesRegex(ValueError, "changed exact-route bytes"):
            compare.compare_value_reply(refusal["test"], original, original + b" ", False)

    def test_original_held_reply_requires_every_stage_and_its_own_operands(self):
        corpus = json.loads((self.fixtures / "preview_physics_held_status_corpus.json").read_bytes())
        case, = [r for r in corpus["documents"] if r["name"] == "h2_released"]
        combo, = case["model"]["combinations"]
        document = case["document"]
        saved = document["contract_evidence"]["held_status_derivation"]
        original = encode([{"Ok": [[], []]}, {"Ok": document}])

        def check(trace, expected=saved, answer=original, observed=original):
            compare.compare_held_reply(case["name"], "sparse_interactive", combo, expected, answer, observed, trace)

        check(held.ROUTE)
        for stage in held.ROUTE:
            with self.subTest(stage=stage), self.assertRaisesRegex(ValueError, "incomplete held route"):
                check([s for s in held.ROUTE if s != stage])
        with self.assertRaisesRegex(ValueError, "incomplete held route"):
            check(["dispatch"])
        with self.assertRaisesRegex(ValueError, "observed replay"):
            check(held.ROUTE, observed=original + b" ")
        with self.assertRaisesRegex(ValueError, "measured derivation"):
            check(held.ROUTE, expected=None)
        del document["contract_evidence"]["held_status_derivation"]
        dropped = encode([{"Ok": [[], []]}, {"Ok": document}])
        with self.assertRaisesRegex(ValueError, "missing held record"):
            check(held.ROUTE, answer=dropped, observed=dropped)
        combo["minuend_id"], combo["subtrahend_id"] = combo["subtrahend_id"], combo["minuend_id"]
        with self.assertRaisesRegex(ValueError, "wrong held operands"):
            check(held.ROUTE)
