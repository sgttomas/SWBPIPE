"""Distinguish the record move from both the first solver build and later arithmetic changes."""
from collections import Counter
from copy import deepcopy
from math import nextafter
from pathlib import Path
import re
from types import SimpleNamespace
import unittest
from unittest.mock import Mock, call, patch

from product.reference.archive import encode
from . import extraction, numerical, replay
from .test_preservation import report


def table(state):
    path = '{"paths":["product/crates/case-solving/src/record.rs"]}'
    record = path if state == "live" else state
    return f"## 13. Order\n| D-1 | Records | DEL-05-01 | - | {record} |\n## 14. Interfaces"


class ExtractionTests(unittest.TestCase):
    def test_the_earlier_profile_notes_and_adapter_stay_with_their_inputs(self):
        from . import record_move

        for name in ("README.md", "adapter.py"):
            before = "core/serialization/canonical_json/" + name
            after = record_move.MODEL + name
            original = ("100644", "blob", "original")
            with self.subTest(name=name), patch.object(record_move, "history"):
                record_move.canonical_inputs(None, {before: original}, {after: original})
                with self.assertRaisesRegex(ValueError, "changed data at"):
                    record_move.canonical_inputs(None, {before: original}, {after: ("100644", "blob", "edited")})
                with self.assertRaisesRegex(ValueError, "missing canonical input"):
                    record_move.canonical_inputs(None, {before: original}, {})

    def test_closing_is_a_comparison_of_the_two_actual_revisions(self):
        for left, right, expected in (("live", "closed", True), ("live", "live", False), ("closed", "closed", False)):
            with patch.object(extraction.structure, "source", side_effect=[table(left), table(right)]) as read:
                self.assertIs(extraction.closing("root", "prior", "candidate"), expected)
                self.assertEqual(read.call_args_list, [call("root", "prior"), call("root", "candidate")])
        for bad in ("planned", "live"):
            with (patch.object(extraction.structure, "source", side_effect=[table("closed"), table(bad)]),
                  self.assertRaisesRegex(ValueError, "unexpected D-1")):
                extraction.closing("root", "prior", "candidate")

    def test_closing_requires_the_strict_comparison_even_with_both_solvers_built(self):
        def run(before, after, *, repeat=False, closing=True):
            with (patch.object(extraction, "closing", return_value=closing),
                  patch.object(numerical.record_move, "audit", return_value={}) as ownership,
                  patch.object(numerical.straight, "run", return_value={"solves": 12}) as straight,
                  patch.object(numerical.prepare, "export"),
                  patch.object(numerical.generate, "generate", return_value=Path("tmp/inputs/large")) as generated,
                  patch.object(numerical.prepare, "compile_runner",
                               side_effect=lambda source, _, *, jobs=None: {"base": Path("one"), "head": Path("two")}[source.name]),
                  patch.object(numerical, "separate"),
                  patch.object(numerical, "ProcessPoolExecutor") as workers,
                  patch.object(extraction, "compare", return_value={"cases": 2155}) as compare,
                  patch.object(replay, "raw_refusals", return_value=195) as raw,
                  patch.object(numerical.recovery, "compare") as recovery,
                  patch.object(numerical.annular, "reconcile") as annular,
                  patch.object(numerical.supplemental, "reconcile") as extra):
                pool = workers.return_value.__enter__.return_value
                for result in (before, after):
                    result.update(response_digest="raw", details=dict(suites=dict(probe_digest="direct"),
                                                                      annular={}, supplemental={}))
                pool.submit.return_value.result.side_effect = [(before, None), (after, None)]
                result = numerical.verify(None, Path("tmp"), "a", "b", False, before["input_census"],
                                          repeat_extraction=repeat)
                self.assertFalse(result["first_move"])
                self.assertTrue(result["records_move"])
                self.assertEqual((result["base"], result["head"]), ("a", "b"))
                self.assertEqual(result["recorded"]["cases"], 2155)
                ownership.assert_called_once_with(None, "b")
                compare.assert_called_once()
                builds, = compare.call_args.args
                self.assertEqual([b.profile for b in builds], [Path("one"), Path("two")])
                straight.assert_called_once_with(builds[1])
                self.assertEqual(result["cantilever"]["solves"], 12)
                raw.assert_called_once_with(builds)
                recovery.assert_called_once_with(builds)
                annular.assert_called_once_with({}, {}, True)
                extra.assert_called_once_with({}, {}, True)
                generated.assert_called_once_with(Path("tmp/inputs"))
                self.assertEqual([c.args[2:] for c in pool.submit.call_args_list],
                                 [(False, Path("tmp/inputs/large"))] * 2)
        run(report(), report())
        run(report(), report(), repeat=True, closing=False)
        with self.assertRaisesRegex(ValueError, "changed publication"):
            run(report(1.), report(nextafter(1., 2.)))
        with self.assertRaisesRegex(ValueError, "miss population"):
            run(report(), report(1.))

    def test_all_wire_entries_include_admission_bytes_and_pressure_free_dense_mode(self):
        for declared in (False, True):
            request = {"model": {"pressure_contract": {"id": "p"}} if declared else {}}
            row = {"id": "trial", "request": request}
            result = encode([{"Ok": []}, {"Err": "stop"}])
            for fault in (None, "sparse", "dense"):
                if declared and fault == "dense":
                    continue
                old, new = Mock(), Mock()
                old.call.return_value = result
                new.call.side_effect = lambda entry, data, *modes: (
                    result + b" " if fault == ("dense" if modes else "sparse") else result)
                if fault:
                    with self.assertRaisesRegex(ValueError, "trial: .*admission or solve"):
                        extraction.check((row, request), (old, new), {}, {})
                else:
                    totals = extraction.check((row, request), (old, new), {}, {})
                    self.assertEqual(totals["declared" if declared else "undeclared"], 1)
                    commands = [call("value", encode(request))]
                    if not declared:
                        commands.append(call("value", encode(request), "dense_scrutiny"))
                    for build in (old, new):
                        self.assertEqual(build.call.call_args_list, commands)

    def test_typed_controls_never_enter_the_wire_or_lose_a_mode(self):
        typed = dict(id="n", reason="typed only", replay={"sparse": {}, "dense": {}})
        builds = [replay.Build(Path(i), Path(i) / "bin", False) for i in ("a", "b")]
        with patch.object(replay, "typed_refusal") as refusal:
            wire = dict(id="w", packages=["example"])
            self.assertEqual(replay.requests([typed, wire], builds, {"w": "model"}), (2, [(wire, "model")]))
            callers = [(b.root, b.profile / "typed") for b in builds]
            self.assertEqual(refusal.call_args_list, [call(typed, mode, callers) for mode in ("sparse", "dense")])
            refusal.side_effect = ValueError("changed refusal")
            with self.assertRaisesRegex(ValueError, "changed refusal"):
                replay.requests([typed], builds, {})

    def test_lost_inputs_alternatives_and_held_trace_failure_block_extraction(self):
        builds = [SimpleNamespace(root=name, original=False) for name in ("prior", "head")]
        rows = [dict(id="trial")]
        counts = Counter(cases=2155, values=1194056, json_requests=4610, declared=2756,
                         undeclared=1854, typed_alternatives=33, dense_alternatives=3, stale=1)
        with (patch.object(replay, "population", return_value=rows) as population,
              patch.object(replay, "models", return_value={}),
              patch.object(replay, "requests", return_value=(12, [None] * 4610)) as requests,
              patch.object(replay, "bound_records", return_value=dict.fromkeys(range(1839))),
              patch.object(extraction.numbers, "compare", return_value={}),
              patch.object(replay, "conversions", side_effect=lambda _: Counter()),
              patch.object(extraction, "ThreadPoolExecutor") as threads,
              patch.object(extraction.held, "verify") as held):
            pool = threads.return_value.__enter__.return_value
            pool.map.return_value = [counts]
            self.assertEqual(extraction.compare(builds)["values"], 1194056)
            held.assert_called_once_with(rows, builds)
            held.side_effect = ValueError("missing standing")
            with self.assertRaisesRegex(ValueError, "missing standing"):
                extraction.compare(builds)
            for name in counts:
                lost = deepcopy(counts)
                lost[name] -= 1
                pool.map.return_value = [lost]
                with self.assertRaisesRegex(ValueError, f"record extraction {name}"):
                    extraction.compare(builds)
            for typed, wire in ((11, 4610), (12, 4609)):
                requests.return_value = typed, [None] * wire
                with self.assertRaisesRegex(ValueError, "typed nonfinite|wire requests"):
                    extraction.compare(builds)
            population.side_effect = [rows, []]
            with self.assertRaisesRegex(ValueError, "inventory"):
                extraction.compare(builds)


class OwnershipTests(unittest.TestCase):
    def test_renamed_fields_in_comments_do_not_count_but_renamed_definitions_do(self):
        from . import record_move

        original = b"""
            struct Component(Option<f64>);
            struct Pipe { pub from: Id, to: Id, section: Option<Section> }
            enum Member { Support { node: Id }, Pipe(Box<Pipe>) }
        """
        signatures = {key: {name} for name, key in record_move.definitions("original.rs", original)}
        self.assertEqual(len(signatures), 3)
        file = "src/unrelated/extra.rs"
        record_move.copies(file, b"// struct Pipe { from: Id, to: Id, section: Option<Section> }", signatures)
        record_move.copies(file, b"struct Result { from: Id, to: Id, section: Number }", signatures)
        for changed in (b"struct Other(pub(crate) Option<f64>);",
                        b"struct Other { section: Option<crate::Section>, r#to: Id, from: Id }",
                        b"mod inner { enum Other { Pipe(Box<Pipe>), Support { node: Id } } }"):
            with self.assertRaisesRegex(ValueError, "Other repeats"):
                record_move.copies(file, changed, signatures)

    def test_spectra_can_be_discarded_but_cannot_enter_the_computation(self):
        from .record_move import SOLVER, spectra

        path = SOLVER + "src/operating_conditions.rs"
        spectra(path, b"fn lower() { model.spectra.clear(); }")
        for source in (b"model.spectra.len()", b"model.r#spectra", b'model["spectra"]',
                       b'model.get(r#"spectra"#)', b"let PreviewModel { spectra, .. } = model"):
            with self.assertRaisesRegex(ValueError, "spectra"):
                spectra(path, b"fn lower() {" + source + b"; }")

    def test_only_the_two_correct_vocabulary_halves_can_be_detached(self):
        from . import record_move
        from dataclasses import replace

        root = numerical.prepare.ROOT
        rows = record_move.departures.parse(record_move.structure.source(root))
        def read(file):
            return (root / file).read_bytes()
        halves = record_move.MODEL + "tests/vocabularies/"
        library, rules, restored = halves + "library.rs", halves + "rules.rs", record_move.RESTORED["rules"]
        present = {library, restored}
        record_move.vocabulary(rows, read, present)
        key = "D-9", "DEL-06-03"
        other = "D-9", "DEL-08-01"
        with self.assertRaisesRegex(ValueError, "wrong library"):
            record_move.vocabulary({**rows, key: replace(rows[key], paths=frozenset({rules}))}, read, present)
        with self.assertRaisesRegex(ValueError, "library half still detached"):
            record_move.vocabulary({**rows, key: replace(rows[key], state="closed")}, read, present - {library})
        with self.assertRaisesRegex(ValueError, "rules half still detached"):
            record_move.vocabulary(rows, read, present | {rules})
        with self.assertRaisesRegex(ValueError, "missing restored rules"):
            record_move.vocabulary(rows, read, present - {restored})
        terms = (b"LibraryKind", b"compute_rule_pack_checksum", b"CHECKSUM_PAYLOAD_EXCLUDES",
                 b"RULE_PACK_CHECKSUM_MEMBERS", b"RULE_PACK_CHECKSUM_PAYLOAD_EXCLUDES", b"validate_historical_slots",
                 b"has_blocking", b"validate_model_document", b"swbpipe_rules", b"assert_eq")
        for term in terms:
            with self.subTest(term=term), self.assertRaisesRegex(ValueError, "incomplete"):
                record_move.vocabulary(
                    rows, lambda file: re.sub(rb"\b" + term + rb"\b", b"removed", read(file)) + b"\n// " + term, present)
        with self.assertRaisesRegex(ValueError, "constraint vocabulary"):
            record_move.vocabulary(rows, lambda file: read(file) + b'\nconst DATA: &str = "constraint.schema.json";', present)

        # Why: A half that is still detached is held to its terms at its own path, as before.
        detached = {**rows, other: replace(rows[other], state="live", paths=frozenset({rules}))}
        def earlier(file):
            return read(restored if file == rules else file)
        record_move.vocabulary(detached, earlier, {library, rules})
        with self.assertRaisesRegex(ValueError, "wrong rules"):
            record_move.vocabulary({**rows, other: replace(rows[other], state="planned")}, read, present)
        with self.assertRaisesRegex(ValueError, "incomplete rules"):
            record_move.vocabulary(detached, lambda file: earlier(file).replace(b"has_blocking", b"removed"), {library, rules})

    def test_each_pressure_free_reader_and_its_tests_remain_tracked(self):
        from dataclasses import replace
        from . import record_move

        root = numerical.prepare.ROOT
        prior, actual = (record_move.departures.parse(record_move.structure.source(root, rev))
                         for rev in (record_move.BEFORE, "HEAD"))
        key = "D-4", "DEL-03-02"
        row = actual[key]
        def read(path):
            return record_move.changeset.git(root, "show", f"HEAD:{path}")

        record_move.readers(prior, actual, read)
        for leaf in ("joint.rs", "validation.rs"):
            def removed(path):
                source = read(path)
                return source.replace(b"disclose_pipe_annotations", b"missing") if path.endswith("/" + leaf) else source
            with self.subTest(removed=leaf), self.assertRaisesRegex(ValueError, "annotation disclosure"):
                record_move.readers(prior, actual, removed)
        motion = record_move.SOLVER + "src/imposed_motion.rs"
        marker = motion, "item:validate_primitives"
        missing = replace(row, shared=row.shared - {marker})
        with self.assertRaisesRegex(ValueError, "motion validation"):
            record_move.readers(prior, {**actual, key: missing}, read)
        for site in (b"fn validate_primitives(", b"validate_primitives(model, &mut found)"):
            def broken(path):
                return read(path).replace(site, site.replace(b"validate_primitives", b"removed")) if path == motion else read(path)
            with self.subTest(site=site), self.assertRaisesRegex(ValueError, "motion validation"):
                record_move.readers(prior, actual, broken)
        settings = {item for item in row.shared if item[0].endswith("/records/model_settings.rs")}
        self.assertEqual(len(settings), 11)
        for item in settings:
            missing = replace(row, shared=row.shared - {item})
            with self.subTest(item=item), self.assertRaisesRegex(ValueError, "pressure-free reader"):
                record_move.readers(prior, {**actual, key: missing}, read)
        for leaf in ("resolution.rs", "resolution_tests.rs"):
            file = record_move.SOLVER + "src/operating_conditions/" + leaf
            self.assertIn(file, row.whole)
            with self.assertRaisesRegex(ValueError, "pressure-free reader"):
                record_move.readers(prior, {**actual, key: replace(row, paths=row.paths - {file})}, read)

    def test_the_ownership_scan_reads_git_blobs_even_with_a_dirty_checkout(self):
        from tempfile import TemporaryDirectory
        from . import record_move

        files = ["product/crates/case-solving/src/deep/copy.rs", "product/app/src/alternate.rs",
                 "product/runner/src/model.rs", "product/crates/self-weight-plan/src/other.rs"]
        with TemporaryDirectory() as workspace:
            root = Path(workspace)
            for file in files:
                path = root / file
                path.parent.mkdir(parents=True)
                path.write_text("fn changes_after_commit() {}")
            with patch.object(record_move.changeset, "_blobs", return_value={"given": b"struct Old;"}) as blobs:
                paths = {file: ["100644", "blob", "given"] for file in files}
                before = record_move.committed_sources(root, paths)
                blobs.assert_called_once_with(root, {"given"})
                self.assertEqual(before, dict.fromkeys(files, b"struct Old;"))
