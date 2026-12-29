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

    def vocabulary_inputs(self):
        from . import record_move

        root = numerical.prepare.ROOT
        rows = record_move.departures.parse(record_move.structure.source(root))
        files = {part: f"product/crates/{part}/tests/validator_vocabulary.rs" for part in ("libraries", "rules")}
        sources = {path: (root / path).read_bytes() for path in
                   (*files.values(), record_move.MODEL + "src/document_validator_tests.rs")}
        record_move.vocabulary(rows, sources.__getitem__, sources)
        return rows, files, sources

    def test_only_the_two_correct_vocabulary_halves_can_be_detached(self):
        from dataclasses import replace
        from . import record_move

        rows, files, sources = self.vocabulary_inputs()
        halves = record_move.MODEL + "tests/vocabularies/"
        for name, owner, restored, other in (
            ("library", "DEL-06-03", files["libraries"], "rules"),
            ("rules", "DEL-08-01", files["rules"], "library"),
        ):
            with self.subTest(name=name):
                key = "D-9", owner
                old = halves + name + ".rs"
                live = replace(rows[key], state="live", paths=frozenset({old}))
                with self.assertRaisesRegex(ValueError, f"{name} half still detached"):
                    record_move.vocabulary(rows, sources.__getitem__, set(sources) | {old})
                with self.assertRaisesRegex(ValueError, f"missing restored {name}"):
                    record_move.vocabulary(rows, sources.__getitem__, set(sources) - {restored})
                for bad in (replace(live, paths=frozenset({halves + other + ".rs"})),
                            replace(live, state="planned")):
                    with self.assertRaisesRegex(ValueError, f"wrong {name}"):
                        record_move.vocabulary({**rows, key: bad}, sources.__getitem__, sources)

                earlier = dict(sources)
                earlier[old] = earlier.pop(restored)
                if name == "library":
                    # Why: The detached comparison predates the per-quantity source note.
                    earlier[old] = b"""#[test] fn vocabulary() {
                        assert_eq!(PROVENANCE_RECORD_FIELDS, REQUIRED_PROVENANCE_FIELDS);
                        for kind in LIBRARY_KINDS {
                            assert_eq!(LibraryKind::from_token(kind).map(LibraryKind::token), Some(kind));
                        }
                    }"""
                detached = {**rows, key: live}
                record_move.vocabulary(detached, earlier.__getitem__, earlier)
                for bad in (set(earlier) - {old}, set(earlier) | {restored}):
                    with self.assertRaisesRegex(ValueError, f"wrong detached {name}"):
                        record_move.vocabulary(detached, earlier.__getitem__, bad)
                term = b"REQUIRED_PROVENANCE_FIELDS" if name == "library" else b"has_blocking"
                earlier[old] = earlier[old].replace(term, b"removed")
                with self.assertRaisesRegex(ValueError, f"incomplete {name}"):
                    record_move.vocabulary(detached, earlier.__getitem__, earlier)

    def test_restored_vocabularies_require_each_side_and_their_own_assertions(self):
        from . import record_move

        rows, files, sources = self.vocabulary_inputs()
        for name, path, terms in (
            ("library", files["libraries"], b"""swbpipe_libraries swbpipe_model_records LibraryKind
                from_token token LIBRARY_KINDS Library read origin Origin Model open stored note
                PROVENANCE_RECORD_FIELDS"""),
            ("rules", files["rules"], b"""swbpipe_rules open_pipe_stress_canonical_json compute_rule_pack_checksum
                CHECKSUM_PAYLOAD_EXCLUDES RULE_PACK_CHECKSUM_MEMBERS RULE_PACK_CHECKSUM_PAYLOAD_EXCLUDES
                validate_historical_slots has_blocking validate_model_document"""),
        ):
            for term in terms.split() + [b"assert_eq", b"test"]:
                with self.subTest(name=name, term=term), self.assertRaisesRegex(ValueError, f"incomplete {name}"):
                    changed = re.sub(rb"\b" + term + rb"\b", b"removed", sources[path]) + b"\n// " + term
                    record_move.vocabulary(rows, {**sources, path: changed}.__getitem__, sources)

        path = files["libraries"]
        historical, active = sources[path].rsplit(b"#[test]", 1)
        for changed in (historical + active, historical.replace(b"#[test]", b"") + b"#[test]" + active,
                        historical + b"#[test]" + active.replace(b"assert_eq!", b"removed!")):
            with self.assertRaisesRegex(ValueError, "incomplete library"):
                record_move.vocabulary(rows, {**sources, path: changed}.__getitem__, sources)
        with self.assertRaisesRegex(ValueError, "constraint vocabulary"):
            record_move.vocabulary(rows, lambda file: sources[file] + b'\nconst DATA: &str = "constraint.schema.json";',
                                   sources)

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
