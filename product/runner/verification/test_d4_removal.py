"""Faults that the removal of D-4 must not hide, on small real histories and original replies."""
from collections import Counter
from contextlib import redirect_stdout
from copy import deepcopy
import gzip
from io import StringIO
import json
from pathlib import Path
from tempfile import TemporaryDirectory
import unittest
from unittest.mock import patch

from product.checks import changeset, structure
from product.reference.archive import DATA, encode, identity, inventory
from . import contact_change, d4_compare, d4_removal as removal, held

CASES, KERNEL = "product/crates/case-solving/src/", "product/crates/solver-kernel/src/"
LIB, ROUTE, DRIVER = CASES + "lib.rs", CASES + "old/route.rs", "product/runner/verification/driver.py"
READER, READERS = removal.RESULTS + "reader_verdict.rs", removal.RESULTS + "lib.rs"
GRAPH = removal.RESULTS + "combination_graph.rs"
SWITCH = f"#[cfg({removal.SWITCH})]\n"
SOURCE = "pub fn replay_solve(load: f64) -> f64 {\n    let stiffness = 3.0;\n    load / stiffness\n}\nstruct OldBasis;\n"
PYTHON = "def drive(build):\n    for mode in ('sparse', 'dense'):\n        yield build, mode\n"


class History(unittest.TestCase):
    def setUp(self):
        folder = TemporaryDirectory()
        self.addCleanup(folder.cleanup)
        self.root = Path(folder.name)
        self.git("init", "-q", "-b", "main")
        kept = {LIB: "fn solve() {}\n", KERNEL + "lib.rs": "pub fn stiffness() {}\n", GRAPH: "fn walk() {}\n",
                READER: "pub fn verdict() { check(); }\n", READERS: "pub mod reader_verdict;\n",
                "core/original/route.rs": SOURCE}
        self.live = {**kept, LIB: kept[LIB] + SWITCH + "mod old_route;\n", ROUTE: SOURCE, DRIVER: PYTHON}
        self.closed = kept
        self.open = self.record(json.dumps(dict(paths=[LIB, ROUTE, DRIVER], shared={LIB: ["item:old_route"]})))
        self.shut = self.record("closed")

    def record(self, entry, readers=True):
        kept = json.dumps(dict(paths=[GRAPH])) if readers else "closed"
        return f"""## 13. Parts
| MOD-20 | Engine | Given | Input | External | none |
### Locations
| MOD-20 | Engine | external | external |
| D-2 | Results | {removal.D2[1]} | - | {kept} |
| D-4 | Replay | {removal.D4[1]} | - | {entry} |
## 14. Entries
"""

    def git(self, *args):
        return changeset.git(self.root, *args).decode().strip()

    def commit(self, record, files, *parents, link=None):
        # Why: Exact trees and parents, without a merge strategy or a checkout deciding the content.
        self.git("read-tree", "--empty")
        with TemporaryDirectory() as folder:
            work = Path(folder)
            (work / structure.RECORD).parent.mkdir()
            (work / structure.RECORD).write_text(record)
            for path, text in files.items():
                (work / path).parent.mkdir(parents=True, exist_ok=True)
                if path == link:
                    (work / path).symlink_to(text)
                else:
                    (work / path).write_text(text)
            self.git("--work-tree", str(work.resolve()), "add", "--all", "--force", ".")
        return self.git("-c", "user.name=Test", "-c", "user.email=test@example.invalid", "commit-tree",
                        self.git("write-tree"), *[a for p in parents for a in ("-p", p)], "-m", "trial")

    def assess(self, measured, base, head):
        output = StringIO()
        with redirect_stdout(output):
            removal.main(self.root, ["--measured", measured, "--base", base, "--head", head])
        return json.loads(output.getvalue())

    def test_only_two_pre_repair_revisions_can_use_the_original_population(self):
        old = self.commit(self.open, self.live)
        base = self.commit(self.open, dict(self.live, measured="report"), old)
        repaired = self.commit(self.open, dict(self.live, repair="contact"), base)
        with patch.object(contact_change, "BASE", base):
            self.assertTrue(d4_compare.historical(self.root, old, base))
            self.assertFalse(d4_compare.historical(self.root, base, repaired))
            self.assertFalse(d4_compare.historical(self.root, repaired, old))

    def test_only_a_complete_removal_passes(self):
        measured = self.commit(self.open, self.live)
        base = self.commit(self.open, dict(self.live, later="work"), measured)
        found = self.assess(measured, base, self.commit(self.shut, self.closed, base))
        self.assertEqual((found["base"], found["files"], found["definitions"]), (base, 2, 3))
        renamed = SOURCE.replace("replay_solve", "solve_again")
        for name, change, error in (
            ("stale path", {ROUTE: SOURCE}, "surviving paths"),
            ("stale item", {LIB: "mod old_route;\n"}, "surviving item:old_route"),
            ("kept driver", {DRIVER: PYTHON}, "surviving paths"),
            ("renamed in its crate", {CASES + "basis.rs": "// moved\n" + SOURCE}, "moved D-4 file"),
            ("moved to another part", {KERNEL + "route.rs": "// moved\n" + SOURCE}, "moved D-4 file"),
            ("copied outside the product", {"tools/driver.py": PYTHON}, "copied D-4 file"),
            ("edited copy outside the product", {"tools/driver.py": "# moved\n" + PYTHON}, "moved D-4 file"),
            ("pasted into a kept file", {KERNEL + "lib.rs": "pub fn stiffness() {}\n" + renamed}, "pasted .*OldBasis"),
            ("switch left in a test", {"product/crates/case-solving/tests/case.rs": SWITCH + "fn t() {}\n"}, "remaining replay switch"),
            ("reader deleted", {READER: None}, "changed P-35a reader"),
            ("reader switched off", {READER: "pub fn verdict() {}\n"}, "changed P-35a reader"),
            ("reader no longer compiled", {READERS: ""}, "changed P-35a reader"),
        ):
            files = {path: text for path, text in {**self.closed, **change}.items() if text is not None}
            with self.subTest(name), self.assertRaisesRegex(ValueError, error):
                self.assess(measured, base, self.commit(self.shut, files, base))
        for name, record, error in (
            ("reader record closed", self.record("closed", readers=False), "P-35a|surviving"),
            ("record still live", self.open, "does not close D-4"),
        ):
            with self.subTest(name), self.assertRaisesRegex(ValueError, error):
                self.assess(measured, base, self.commit(record, self.closed, base))
        linked = self.commit(self.shut, {**self.closed, CASES + "old": "elsewhere"}, base, link=CASES + "old")
        with self.assertRaisesRegex(ValueError, "new symlink"):
            self.assess(measured, base, linked)

    def test_no_branch_or_merge_removes_the_route_before_the_measurement(self):
        start = self.commit(self.open, self.live)
        measured = self.commit(self.open, dict(self.live, measured="report"), start)
        final = dict(self.closed, measured="report")
        with self.assertRaisesRegex(ValueError, "before the measurement"):
            self.assess(measured, start, self.commit(self.shut, final, start))
        for fork, permitted in ((measured, True), (start, False)):
            # Why: Both parents keep the file, so Git shows this deletion only against each parent of the merge.
            sides = [self.commit(self.open, dict(self.live, side=side), fork) for side in ("left", "right")]
            head = self.commit(self.shut, final, measured, self.commit(self.shut, self.closed, *sides))
            with self.subTest(permitted=permitted):
                if permitted:
                    self.assertEqual(self.assess(measured, measured, head)["head"], head)
                else:
                    with self.assertRaisesRegex(ValueError, "premature removal on side branch"):
                        self.assess(measured, measured, head)


class Build:
    """Answers each entry with a stored reply, as a compiled build does."""

    def __init__(self, value, typed):
        self.replies = dict(value=value, typed=typed)

    def call(self, entry, _data, *_args):
        return self.replies[entry]


class Replies(unittest.TestCase):
    fixtures = removal.ROOT / "fixtures/results"

    def test_one_changed_byte_at_either_entry_fails(self):
        envelope = json.loads((self.fixtures / "pressure_connected_mechanics_sparse.json").read_bytes())
        value, typed = encode([dict(Ok=[[], []]), dict(Ok=envelope)]), encode(envelope)
        with gzip.open(DATA / "requests.jsonl.gz") as stream:
            row = dict(json.loads(next(stream)), packages=[], reason=None)
        original = Build(value, typed)
        self.assertEqual(d4_compare.check(row, {}, (original, original)), Counter(value=2, typed=2, solved=2))
        root, = [r for r in envelope["results"] if r["id"] == "result:disp:node-fixture-root:ux"]
        self.assertEqual(root["value"].hex(), 0.0.hex())
        root["value"] = -0.0
        signed = encode([dict(Ok=[[], []]), dict(Ok=envelope)])
        self.assertEqual(json.loads(signed), json.loads(value))
        for entry, changed in (("value", Build(signed, typed)), ("typed", Build(value, encode(envelope))),
                               ("value", Build(value + b" ", typed)), ("value", Build(b"", typed))):
            with self.assertRaisesRegex(ValueError, entry + ": changed reply"):
                d4_compare.check(row, {}, (original, changed))


class CallIdentities(unittest.TestCase):
    def test_each_entry_keeps_its_own_calls_and_solves(self):
        sparse = "326cf013db9cd4e3a37870229c395ec8426ba84034e0e0dab96a35aad1707672", "sparse_interactive"
        self.assertEqual(contact_change.ADDED, sparse)
        dense = sparse[0], "dense_scrutiny"
        pairs = [(row["id"], mode) for row in inventory() if row.get("reason") != "typed only"
                 for mode in ("sparse_interactive", "dense_scrutiny")]
        self.assertEqual(len(pairs), 9220)
        self.assertEqual(identity(sorted(pairs)), contact_change.INPUTS)
        others = sorted(set(pairs) - {sparse, dense})
        value = set(others[1:7632]) | {dense}
        typed = value - {others[2]} | set(others[7632:7685])

        def trials(entry, solves):
            return [(entry, pair, pair in solves) for pair in pairs]

        with patch.multiple(contact_change, ORIGINAL=identity(sorted(value)), TYPED=identity(sorted(typed))):
            old = trials("value", value) + trials("typed", typed)
            self.assertEqual(d4_compare.account(old, True), dict(solved=7632, typed_solved=7684))
            with self.assertRaisesRegex(ValueError, "sparse contact"):
                d4_compare.account(old, False)
            current = dict(value=value | {sparse}, typed=typed | {sparse})
            calls = trials("value", current["value"]) + trials("typed", current["typed"])
            self.assertEqual(d4_compare.account(calls, False), dict(solved=7633, typed_solved=7685))
            with self.assertRaisesRegex(ValueError, "sparse contact"):
                d4_compare.account(calls, True)
            swap = {others[2], others[7632]}
            exchanged = trials("value", current["value"] ^ swap) + trials("typed", current["typed"] ^ swap)
            with self.assertRaisesRegex(ValueError, "changed original solves"):
                d4_compare.account(exchanged, False)
            for entry, other in (("value", "typed"), ("typed", "value")):
                intact = trials(other, current[other])
                opposite_mode = current[entry] - {others[1]} | {others[0]}
                self.assertEqual(others[0][0], others[1][0])
                with self.assertRaisesRegex(ValueError, entry + " changed original solves"):
                    d4_compare.account(intact + trials(entry, opposite_mode), False)
                for lost in (sparse, dense):
                    for replacement in (set(), {others[-1]}):
                        changed = current[entry] - {lost} | replacement
                        with self.subTest(entry=entry, lost=lost, replacement=replacement), self.assertRaisesRegex(
                                ValueError, entry + " (changed original solves|wrong sparse contact)"):
                            d4_compare.account(intact + trials(entry, changed), False)
                refused = others[-1]
                changed = trials(entry, current[entry])
                for source, pair in ((other, refused), (entry, others[-2]), (entry, (refused[0], "wrong_mode"))):
                    changed[pairs.index(refused)] = (source, pair, False)
                    with self.assertRaisesRegex(ValueError, "changed calls"):
                        d4_compare.account(intact + changed, False)

    def test_matching_wrong_contact_fails_at_either_entry(self):
        from .test_four_kinds import Overhang

        row = next(r for r in inventory() if r["id"] == contact_change.TIE)
        with self.assertRaisesRegex(ValueError, "must remain unbound"):
            d4_compare.check(dict(row, group="G3"), {}, ())
        case = Overhang()
        case.tie = row["request"]
        good = dict(case.reading(), status=dict(mechanics="MECHANICS_SOLVED"), diagnostics=[])
        bad = deepcopy(good)
        next(r for r in bad["results"] if r["id"] == "support:rest")["value"] = 0

        def run(value, typed):
            build = Build(encode([dict(Ok=[[], []]), dict(Ok=value)]), encode(typed))
            calls = []
            d4_compare.check(row, {}, (build, build), calls)
            return calls

        # Why: The hand calculation supplies mechanics without the solver's numerical evidence.
        with patch.object(d4_compare.contact_bytes, "inspect") as inspect:
            calls = run(good, good)
            self.assertEqual(inspect.call_count, 2)
            for entry, value, typed in (("value", bad, good), ("typed", good, bad)):
                self.assertIn((entry, contact_change.ADDED, True), calls)
                with self.assertRaisesRegex(ValueError, "sparse_interactive " + entry + ".*failed overhang"):
                    run(value, typed)

    def test_equal_bad_replies_and_a_substituted_input_fail(self):
        row = next(r for r in inventory() if r["packages"] and r.get("reason") != "typed only")
        key = row["id"]
        refused = dict(status=dict(mechanics="MODEL_INCOMPLETE"), results=[], diagnostics=[])
        value = encode([dict(Ok=[[], []]), dict(Ok=refused)])
        typed = encode(refused)
        original = Build(value, typed)
        with self.assertRaisesRegex(ValueError, "changed input"):
            d4_compare.check(row, {key: dict(row["request"], materials=["other"])}, (original, original))
        calls = []
        d4_compare.check(row, {key: row["request"]}, (original, original), calls)
        self.assertCountEqual(calls, [(entry, (key, mode), False) for entry in ("value", "typed")
                                      for mode in ("sparse_interactive", "dense_scrutiny")])
        refused_before_solve = Build(encode([dict(Err="parse")] * 2), typed)
        self.assertEqual(d4_compare.check(row, {key: row["request"]}, (refused_before_solve, refused_before_solve)),
                         Counter(value=2, typed=2))
        duplicate = b'{"status":{},' + typed[1:]
        for entry in ("value", "typed"):
            for bad in (b"", b"null", b"{}", b"{", duplicate, typed if entry == "value" else value):
                build = Build(value, typed)
                build.replies[entry] = bad
                with self.subTest(entry=entry, bad=bad), self.assertRaisesRegex(ValueError, entry + ":"):
                    d4_compare.check(row, {key: row["request"]}, (build, build))

    def test_nonfinite_calls_still_require_matching_typed_refusals(self):
        rows = [r for r in inventory() if r.get("reason") == "typed only"]
        refused = Build(None, encode(dict(status=dict(mechanics="MODEL_INCOMPLETE"), results=[], diagnostics=[])))
        count = sum(d4_compare.check(r, {}, (refused, refused))["nonfinite"] for r in rows)
        self.assertEqual(count, 12)
        changed = Build(None, refused.replies["typed"] + b" ")
        with self.assertRaisesRegex(ValueError, "typed: changed reply"):
            d4_compare.check(rows[0], {}, (refused, changed))
        solved = Build(None, encode(dict(status=dict(mechanics="MECHANICS_SOLVED"), results=[{}], diagnostics=[])))
        with self.assertRaisesRegex(ValueError, "lost nonfinite refusal"):
            d4_compare.check(rows[0], {}, (solved, solved))


class Held(unittest.TestCase):
    """The frozen replies that belong to original held requests, bound to them by their complete models."""

    def setUp(self):
        with gzip.open(DATA / "requests.jsonl.gz") as stream:
            self.requests = held.inputs(json.loads(line) for line in stream)
        self.documents = {}
        for name in ("combination_certificate_corpus", "preview_physics_held_status_corpus"):
            corpus = json.loads((Replies.fixtures / (name + ".json")).read_bytes())
            self.documents.update({r["name"]: r for r in corpus["documents"]})

    def reply(self, name, start):
        """The corpora omit only empty lists. Every other field and value must be the original request's."""
        case = self.documents[name]
        key, = [k for k in self.requests if k.startswith(start)]
        data, combo = self.requests[key]
        model = json.loads(data)["model"]
        for owner, fields in ((model, ("condition_sets", "sections", "spectra")),
                              *((m, ["temperature_points"]) for m in model["materials"]),
                              *((c, ["terms"]) for c in model["combinations"])):
            for field in fields:
                self.assertEqual(owner.pop(field), [])
        self.assertEqual(encode(model), encode(case["model"]))
        return key, combo, deepcopy(case["document"])

    def judge(self, key, combo, document, steps, measured):
        held.compare_reply(key, "sparse_interactive", combo, measured,
                           encode([dict(Ok=[[], []]), dict(Ok=document)]), list(steps))

    def test_every_stage_operand_and_measured_value_is_required(self):
        for name, start in (("h15c_zero_limit", "8d42b4a93eb6"), ("h16a_input_decision", "fa6ab84fdd51")):
            key, combo, document = self.reply(name, start)
            records = document["contract_evidence"]["held_status_derivation"]
            measured = deepcopy(records)
            self.judge(key, combo, document, held.STEPS, measured)
            for step in held.STEPS:
                with self.subTest(name, missing=step), self.assertRaisesRegex(ValueError, "incomplete held route"):
                    self.judge(key, combo, document, [s for s in held.STEPS if s != step], measured)
            with self.assertRaisesRegex(ValueError, "measured derivation"):
                self.judge(key, combo, document, held.STEPS, None)
            for change, error in ((dict(source=dict(records[0]["source"], load_case_id="case:other")), "wrong source case"),
                                  (dict(target=dict(records[0]["target"], load_case_id="case:other")), "wrong target case"),
                                  (dict(source=dict(records[0]["source"], solver_mode="dense_scrutiny")), "wrong held combination"),
                                  (dict(combination_id="comb:other"), "wrong held combination")):
                changed = deepcopy(document)
                record, = changed["contract_evidence"]["held_status_derivation"]
                record.update(change)
                # Why: The measured record has the same fault, so only the original request can show it.
                with self.subTest(name, change=error), self.assertRaisesRegex(ValueError, error):
                    self.judge(key, combo, changed, held.STEPS, [record])
            document["contract_evidence"]["held_status_derivation"] = []
            with self.assertRaisesRegex(ValueError, "missing held record"):
                self.judge(key, combo, document, held.STEPS, measured)

    def test_the_request_without_a_derivation_keeps_its_original_reason(self):
        key, combo, document = self.reply("pf_held", held.NO_DERIVATION[:12])
        self.judge(key, combo, document, ["dispatch"], None)
        with self.assertRaisesRegex(ValueError, "unexpected held derivation"):
            self.judge(key, combo, document, held.STEPS, None)
        gates = document["contract_evidence"]["combination_gates"]
        position = [g["combination_id"] for g in gates].index(combo["id"])
        for change in (dict(reason="WRONG_REASON"), dict(withheld=False)):
            damaged = deepcopy(document)
            damaged["contract_evidence"]["combination_gates"][position].update(change)
            with self.subTest(change), self.assertRaisesRegex(ValueError, "changed the reason"):
                self.judge(key, combo, damaged, ["dispatch"], None)
        document["diagnostics"] = [d for d in document["diagnostics"] if d.get("affected_refs") != [combo["id"]]]
        with self.assertRaisesRegex(ValueError, "changed the reason"):
            self.judge(key, combo, document, ["dispatch"], None)

    def test_a_missing_or_repeated_original_request_fails(self):
        with gzip.open(DATA / "requests.jsonl.gz") as stream:
            rows = [r for r in map(json.loads, stream) if r["id"] in self.requests]
        self.assertEqual(len(held.inputs(rows)), 7)
        for changed in (rows[1:], [*rows, rows[0]]):
            with self.assertRaisesRegex(ValueError, "held"):
                held.inputs(changed)
