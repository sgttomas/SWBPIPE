"""Exercise adverse cases at the solver and report boundaries."""
from collections import Counter
from concurrent.futures import ThreadPoolExecutor
from contextlib import ExitStack
from copy import deepcopy
import gc
from hashlib import sha256
import json
from pathlib import Path
from tempfile import TemporaryDirectory
from threading import Barrier
from types import SimpleNamespace
import unittest
from unittest.mock import Mock, patch
from weakref import WeakValueDictionary

from product.checks import result_selection
from product.reference.archive import DATA, attempts, encode
from product.reference.raw.sources import MODES
from product.reference.translator import weight
from . import recovery, replay, result_reader
from .expected import generate
from .prepare import features
from .replay import STANDING, check_case, conversions, document, negative_controls, publications, raw_refusals


def publication(*, request="A", source="solve-A", reason=None, result="doc-A"):
    return encode([request, "MECHANICS_SOLVED", reason, source, result])


class RecordedReplayTests(unittest.TestCase):
    def setUp(self):
        self.build = SimpleNamespace(root=Path("export"))
        groups = ("G1", "G2", "G3", "G4", "none", None)
        self.rows = [dict(id=key, group=group) for key, group in zip("abcdef", groups, strict=True)]
        self.models = {row["id"]: {"model": row["id"]} for row in self.rows}
        self.records = [dict(request=key, case=index, values=[dict(required=index != 0, value=0.5)], rcond=1.0)
                        for index, key in enumerate("aabc")]

    def test_replay_needs_an_explicit_positive_worker_limit(self):
        for limit in (None, 0, -1, 1.5, True):
            with self.subTest(limit=limit), patch.object(replay, "bound_models") as read:
                with self.assertRaisesRegex(ValueError, "worker limit"):
                    replay.recorded(self.build, {}, jobs=limit)
                read.assert_not_called()

    def test_all_inputs_and_the_perturbation_are_checked_before_solving(self):
        a,b,c,d = self.records
        for name, records, reason in [
            ("missing", [a,b,c], "bound requests changed"),
            ("unexpected", [a,b,c,d,dict(d, request="extra")], "unexpected or repeated"),
            ("duplicate", [a,b,c,d,d], "duplicate or non-case"),
            ("split", [a,c,b,d], "unexpected or repeated"),
            ("combination", [a,b,c,dict(d,combination=True)], "duplicate or non-case"),
            ("no control", [dict(r,rcond=0.1) for r in self.records], "no recorded value"),
            ("no required value", [dict(r, values=a["values"]) for r in self.records], "no recorded value"),
            ("perturbation", self.records, "perturbed result went undetected"),
        ]:
            with (self.subTest(name=name), patch.object(replay, "population", return_value=self.rows),
                  patch.object(replay, "models", return_value=self.models),
                  patch.object(replay, "recorded_cases", side_effect=lambda **kw: iter(records)) as read,
                  patch.object(replay, "negative_controls", side_effect=ValueError("perturbed result went undetected")),
                  patch.object(replay, "check_bound") as solve):
                with self.assertRaisesRegex(ValueError, reason):
                    replay.recorded(self.build, {}, jobs=2)
                read.assert_called_once()
                solve.assert_not_called()
        with (patch.object(replay,"recorded_cases",return_value=iter(self.records)),
              patch.object(replay,"negative_controls") as control):
            found = replay.bound_records(self.build.root,self.rows)
            self.assertEqual(found, {"a":{0:a,1:b}, "b":{2:c}, "c":{3:d}})
            control.assert_called_once_with(b)

    def test_two_solves_can_overlap_without_queueing_the_whole_reference(self):
        keys = [str(i) for i in range(12)]
        models = WeakValueDictionary()
        rows = [dict(id=k, group="G1") for k in keys]
        submitted, finished, passes = [], set(), []
        together = Barrier(2, timeout=5)
        retained = WeakValueDictionary()

        class Record(dict):
            pass

        def translated(*args):
            result = {key: Record(id=key) for key in [*keys, "unbound"]}
            models.update(result)
            return result

        class Pool(ThreadPoolExecutor):
            def submit(pool, task, *args, **kwargs):
                self.assertLess(len(submitted)-len(finished),2)
                submitted.append(args[1])
                return super().submit(task, *args, **kwargs)

        def reference(*, data):
            self.assertEqual(data, self.build.root / "product/reference/baseline")
            self.assertNotIn("unbound", models)
            passes.append([])
            for key in keys:
                if key == keys[-1]:
                    gc.collect()
                    self.assertLessEqual(len(retained), 5)
                    if len(passes) == 2:
                        self.assertLessEqual(len(models), 5)
                if len(passes) == 2:
                    self.assertLessEqual(len(passes[-1])-len(finished), 3)
                passes[-1].append(key)
                case = Record(self.records[1], request=key)
                retained[len(passes),key] = case
                yield case

        def check(build, key, model, metadata, cases):
            self.assertEqual(passes[0], keys)
            self.assertEqual((build,model,metadata), (self.build,models[key],"meta"))
            self.assertEqual(cases, {1:dict(self.records[1], request=key)})
            if key in ("0","1"):
                together.wait()
            finished.add(key)
            return Counter(cases=1, values=1)

        with (patch.object(replay,"population",return_value=rows), patch.object(replay,"models",translated),
              patch.object(replay,"recorded_cases",side_effect=reference), patch.object(replay,"ThreadPoolExecutor",Pool),
              patch.object(replay,"negative_controls") as control, patch.object(replay,"check_bound",check)):
            with self.assertRaisesRegex(ValueError, "bound population changed"):
                replay.recorded(self.build,"meta",2)
        control.assert_called_once_with(dict(self.records[1],request="0"))
        self.assertEqual(passes, [keys,keys])
        self.assertEqual((submitted,finished),(keys,set(keys)))

    def test_finished_failure_stops_submission_when_the_older_request_completes(self):
        first, failed = Mock(), Mock()
        first.done.return_value = False
        first.result.return_value = Counter(cases=2, values=2)
        failed.done.return_value = True
        failed.result.side_effect = ValueError("second comparison failed")
        with (patch.object(replay, "bound_models", return_value={k: self.models[k] for k in "abc"}),
              patch.object(replay, "recorded_cases", side_effect=lambda **kw: iter(self.records)),
              patch.object(replay, "negative_controls"), patch.object(replay, "ThreadPoolExecutor") as pool):
            submit = pool.return_value.__enter__.return_value.submit
            submit.side_effect = [first, failed, Mock()]
            with self.assertRaisesRegex(ValueError, "second comparison failed"):
                replay.recorded(self.build, {}, jobs=2)
            self.assertEqual(submit.call_count, 2)

    def test_a_failed_recorded_comparison_always_reaches_the_caller(self):
        for failing in ("a", "b", "c"):
            def check(build, key, model, metadata, cases):
                if key == failing:
                    raise ValueError("failed recorded case " + key)
                return Counter(cases=len(cases), values=1)

            with (self.subTest(failing=failing), patch.object(replay,"population",return_value=self.rows),
                  patch.object(replay,"models",return_value=self.models), patch.object(replay,"negative_controls"),
                  patch.object(replay,"recorded_cases",side_effect=lambda **kwargs: iter(self.records)),
                  patch.object(replay,"check_bound", check)):
                with self.assertRaisesRegex(ValueError, "failed recorded case " + failing):
                    replay.recorded(self.build, "meta", 2)

    def test_the_last_unfinished_comparison_must_be_joined(self):
        late = Mock()
        late.done.return_value = False
        late.result.side_effect = ValueError("late comparison failed")
        with (patch.object(replay,"population",return_value=self.rows), patch.object(replay,"models",return_value=self.models),
              patch.object(replay,"recorded_cases",side_effect=lambda **kwargs: iter(self.records)),
              patch.object(replay,"negative_controls"), patch.object(replay,"ThreadPoolExecutor") as pool):
            ready = Mock()
            ready.done.return_value = True
            ready.result.return_value = Counter(cases=1, values=1)
            pool.return_value.__enter__.return_value.submit.side_effect = [ready, ready, late]
            with self.assertRaisesRegex(ValueError, "late comparison failed"):
                replay.recorded(self.build,"meta",2)
            late.result.assert_called_once_with()

    def test_the_cases_used_for_comparison_must_match_the_complete_first_read(self):
        a,b,c,d = self.records
        for changed in ([a,b,c], [a,b,c,d,d], [c,a,b,d], [b,a,c,d], [a,b,c,dict(d,rcond=0.2)],
                        [a,dict(b,values=[dict(required=True,value=-0.5)]),c,d]):
            with (self.subTest(changed=changed), patch.object(replay,"population",return_value=self.rows),
                  patch.object(replay,"models",return_value=self.models), patch.object(replay,"negative_controls"),
                  patch.object(replay,"recorded_cases",side_effect=[iter(self.records),iter(changed)]),
                  patch.object(replay,"check_bound",return_value=Counter()) as solve):
                with self.assertRaises(ValueError) as failure:
                    replay.recorded(self.build,"meta",1)
                self.assertNotIn("bound population",str(failure.exception))
                self.assertLess(solve.call_count,3)

    def test_a_trailing_group_cannot_be_ignored_after_every_expected_request(self):
        for key in ("extra", "a"):
            longer = [*self.records, dict(self.records[0], request=key, case=4)]
            with (self.subTest(request=key), patch.object(replay, "population", return_value=self.rows),
                  patch.object(replay, "models", return_value=self.models), patch.object(replay, "negative_controls"),
                  patch.object(replay, "recorded_cases", side_effect=[iter(self.records), iter(longer)]),
                  patch.object(replay, "check_bound", return_value=Counter()) as solve):
                with self.assertRaises(ValueError) as failure:
                    replay.recorded(self.build, {}, jobs=1)
                self.assertNotIn("bound population", str(failure.exception))
                self.assertEqual(solve.call_count, 3)


class ResultReaderTests(unittest.TestCase):
    def test_independent_reader_starts_before_join_and_every_report_is_required(self):
        from . import numerical
        reports = ({"details": {"annular": {}, "supplemental": {}, "suites": {"probe_digest": "same"}},
                    "response_digest": "same"}, {"requests": 3, "cases": 5, "values": 7})
        root, temp = Path("root"), Path("scratch")
        for change in ("none", "missing reader", "different population", "changed publication"):
            events = []

            def submit(task, tool, other, models=None):
                self.assertEqual(models, temp / "inputs" / "large")
                phase = tool.root.name
                events.append(("start", phase))
                self.assertIs(task, {"base": numerical.observe, "head": numerical.observe,
                                     "reader": numerical.observe_reader}[phase])
                self.assertEqual(tool.bin, temp / (phase + "-build"))
                if phase == "reader":
                    self.assertEqual(other, temp / "reader" / "trace")
                else:
                    self.assertIs(other, phase == "head")

                def result():
                    events.append(("join", phase))
                    if phase != "reader":
                        return reports
                    if change == "missing reader":
                        raise ValueError(change)
                    seen, count = reports
                    if change == "different population":
                        count = {**count, "values": 6}
                    if change == "changed publication":
                        seen = {**seen, "response_digest": "other"}
                    return seen, count, {"recorded": 3}

                return SimpleNamespace(result=result)

            with self.subTest(change=change), ExitStack() as stack:
                def stub(obj, name, **kwargs):
                    return stack.enter_context(patch.object(obj, name, **kwargs))
                generated = stub(generate, "generate", return_value=temp / "inputs" / "large")
                pool = stub(numerical, "ProcessPoolExecutor")
                pool.return_value.__enter__.return_value.submit.side_effect = submit
                stub(numerical.extraction, "closing", return_value=False)
                stub(numerical.numbers, "introduced", return_value=False)
                stub(numerical.prepare, "export")
                stub(numerical.prepare, "compile_runner", side_effect=lambda _, output, *, jobs=None: output)
                stub(numerical.result_reader, "instrument", return_value=temp/"reader"/"trace")
                distinct = stub(numerical, "separate")
                assess = stub(numerical, "assess", return_value={})
                annular = stub(numerical.annular, "reconcile")
                supplemental = stub(numerical.supplemental, "reconcile")
                stub(numerical.straight, "run")
                stub(numerical.replay, "raw_refusals")
                stub(numerical.recovery, "compare")
                if change != "none":
                    error = {"missing reader": "missing reader", "different population": "reader population",
                             "changed publication": "solve response"}[change]
                    stack.enter_context(self.assertRaisesRegex(ValueError, error))
                answer = numerical.verify(root, temp, "base", "head", False, "fixed",
                                          read_results=True)
                self.assertEqual(answer["result_reader"], {"recorded": 3})
                self.assertEqual(events[:3], [("start", role) for role in ("base", "head", "reader")])
                self.assertCountEqual(events[3:], [("join", role) for role in ("base", "head", "reader")])
                self.assertEqual(pool.call_args.kwargs["max_workers"], 3)
                generated.assert_called_once_with(temp / "inputs")
                self.assertEqual(pool.call_args.kwargs["max_tasks_per_child"], 1)
                self.assertEqual(pool.call_args.kwargs["mp_context"].get_start_method(), "spawn")
                self.assertEqual(distinct.call_count, 2)
                self.assertEqual([tuple(tool.root.name for tool in call.args) for call in distinct.call_args_list],
                                 [("base", "head"), ("head", "reader")])
                for check in [annular, supplemental, assess]:
                    self.assertEqual(check.call_count, 2)

    def test_standalone_robustness_uses_the_generator_in_its_own_directory(self):
        with patch.object(generate, "generate") as fresh:
            dest = Path("independent")
            self.assertIs(generate.private_models(dest, None), fresh.return_value)
            fresh.assert_called_once_with(dest)

    def test_each_observer_rechecks_a_private_copy_of_the_entire_generated_population(self):
        with TemporaryDirectory() as tmp, patch.object(generate, "REF", Path(tmp) / "frozen"):
            root = Path(tmp)
            reference = generate.REF / generate.RELPATH
            reference.mkdir(parents=True)
            fresh = root / "inputs" / "large"
            fresh.mkdir(parents=True)
            hashes, rows = [], []
            for i in range(12):
                body = encode(dict(span=i))
                (fresh / f"{i}.json").write_bytes(body)
                digest = sha256(body).hexdigest()
                hashes.append(f"{digest} source-{i} {i}")
                rows.append(encode(dict(model=None, id=str(i), model_sha256=digest, k4src_sha256=f"source-{i}")))
            (reference / "large_models.sha256").write_text("\n".join(hashes))
            (reference / "rf_large.jsonl").write_bytes(b"\n".join(rows))
            cases = fresh.parent / "regen" / generate.RELPATH
            cases.mkdir(parents=True)
            for file in reference.iterdir():
                (cases / file.name).write_bytes(file.read_bytes())
            copies = [generate.private_models(root / role, fresh) for role in ("base", "head", "reader")]
            for folder in copies:
                self.assertEqual(len(list(folder.iterdir())), 12)
            (copies[0] / "0.json").write_bytes(b"changed")
            for folder in [fresh, *copies[1:]]:
                self.assertEqual((folder / "0.json").read_bytes(), encode(dict(span=0)))
            for index, (file, message) in enumerate(((fresh / "1.json", "wrong generated model"),
                                                    (cases / "rf_large.jsonl", "changed generated data"))):
                original = file.read_bytes()
                file.write_bytes(b"altered")
                with self.assertRaisesRegex(ValueError, message):
                    generate.private_models(root / f"change-{index}", fresh)
                file.write_bytes(original)
            (fresh / "2.json").unlink()
            with self.assertRaisesRegex(ValueError, "wrong generated population"):
                generate.private_models(root / "omitted", fresh)

    def test_manifest_and_comparison_changes_require_the_instrumented_route(self):
        selected = ("product/app/src/native_replay_tests.rs", "product/app/tests/support/published.rs",
                    "product/app/src/native_replay_tests/project.rs", "product/app/src/session/project.rs",
                    "product/crates/project-store/src", "product/crates/project-store/Cargo.toml",
                    "product/app/src/session/recorded_pages.rs", "product/checks/result_selection.py",
                    "product/runner/verification/worker.py", "product/runner/verification/product_source.py",
                    "product/crates/results/Cargo.toml", "product/runner/verification/numerical.py",
                    "product/runner/verification/replay.py",
                    "product/runner/verification/expected/live.py", "product/runner/verification/expected/__main__.py")
        for path in selected:
            with self.subTest(path=path), patch.object(result_selection.changeset, "git",
                    side_effect=lambda *args: path.encode() if path in args else b""):
                self.assertTrue(result_selection.selected(Path.cwd(), "base", "head"))

    def test_independent_requests_cannot_be_covered_by_a_single_observation(self):
        from . import numerical, product_source
        with (TemporaryDirectory() as folder, patch.object(numerical.os,"chdir"),
              patch.object(numerical.replay,"recorded",return_value={"requests":1}),
              patch.object(numerical.live,"present_metadata"),patch.object(numerical,"freeze"),
              patch.object(numerical,"ThreadPoolExecutor") as pool,
              patch.object(numerical,"run") as run):
            root = Path(folder).resolve()
            profile = root / "release"
            profile.mkdir()
            for name in product_source.ENTRIES:
                (profile / name).write_bytes(name.encode())
            product_source.bind(root, root)
            tool = SimpleNamespace(root=root, bin=profile)
            trace = Path(folder) / "reads"

            def exercise(*args, prepared, reader_pool):
                pool.assert_called_once_with(max_workers=2)
                self.assertIs(reader_pool, pool.return_value.__enter__.return_value)
                self.assertEqual(prepared, Path(folder) / "inputs" / "large")
                trace.write_text("4 2 4\n")
                return {"observed_requests": 2}
            run.side_effect = exercise
            trace.write_text("9 3 9\n")
            with self.assertRaisesRegex(ValueError, "missing solver observations"):
                numerical.observe_reader(tool, trace, Path(folder) / "inputs" / "large")

    def test_an_observer_must_find_exactly_one_publication_site_in_a_fresh_export(self):
        with TemporaryDirectory() as folder:
            root = Path(folder)
            library = root / "product/crates/case-solving/src/lib.rs"
            library.parent.mkdir(parents=True)
            signature = "fn run_linear_static_preview_captured() -> MechanicsEnvelope { attempt() }\n"
            for bad in ("", signature * 2):
                library.write_text(bad)
                with self.assertRaises(ValueError):
                    result_reader.instrument(root)
                self.assertEqual(library.read_text(), bad)
            library.write_text(signature)
            trace = result_reader.instrument(root)
            self.assertFalse(trace.exists())
            self.assertIn("result_reader::read(produce_for_reader(", library.read_text())
            self.assertIn(json.dumps(str(library.resolve().parents[1])), library.read_text())
            self.assertEqual(library.read_text().count("attempt()"), 1)
            with self.assertRaisesRegex(ValueError, "fresh export"):
                result_reader.instrument(root)

    def test_a_missing_observation_or_an_impossible_array_cannot_pass(self):
        with TemporaryDirectory() as folder:
            trace = Path(folder) / "reads"
            for bad in ("", "4 2 4\n", "0 0 0\n0 0 0\n", "4 2 4\n4 0 1\n",
                        "4 2 4\n4 2 1\n", "4 2 4\n4 1 5\n", "4 2 4\n4 -1 3\n", "4 2 4\n1 1"):
                trace.write_text(bad)
                with self.subTest(bad=bad), self.assertRaises(ValueError):
                    result_reader.readings(trace, 2)
            trace.write_text("4 2 4\n3 1 2\n0 0 0\n")
            self.assertEqual(result_reader.readings(trace, 3), dict(solves=3, rows=7, arrays=3, indexed=6))


class ProfileTests(unittest.TestCase):
    def test_units_preserve_identities_targets_and_bits_in_both_directions(self):
        meter = ["meter", "length", "meter", [[0, 0] for _ in range(8)]]
        inch = ["inch", "length", "meter", [[1, 2] for _ in range(8)]]

        def build(*rows):
            result = Mock()
            rest = [[f"unit-{n}", *meter[1:]] for n in range(76)]
            result.call.return_value = b"\n".join(map(encode, [*rows, *rest]))
            return result

        earlier = build(meter, inch)
        self.assertEqual(conversions((earlier, build(inch, meter))), dict(units=78, conversions_per_direction=624))
        self.assertEqual(json.loads(earlier.call.call_args.args[1])[:2], [2**63, 0])
        with self.assertRaisesRegex(ValueError, "earlier unit catalogue size"):
            conversions((build(meter), build(meter)))
        for changed in (build(meter), build(meter, inch, inch), build(inch), build(),
                        build(meter, ["inch", "TBD", *inch[2:]]), build(meter, ["inch", "invented", *inch[2:]]),
                        build(meter, [*inch[:3], inch[3][:-1]]),
                        build(meter, [*inch[:2], "inch", inch[3]])):
            with self.assertRaises(ValueError):
                conversions((earlier, changed))
        for direction in (0, 1):
            changed = deepcopy(inch)
            changed[3][0][direction] ^= 1
            with self.assertRaisesRegex(ValueError, "inch.*conversion bits"):
                conversions((earlier, build(meter, changed)))

    def test_feature_set_follows_compiled_library_even_when_package_name_differs(self):
        with TemporaryDirectory() as folder:
            root = Path(folder)
            (root / "deps").mkdir()
            (root / "deps/libkernel-abc.rlib").touch()
            for name in ("kernel-stale", "different-abc"):
                path = root / ".fingerprint" / name / "lib-kernel.json"
                path.parent.mkdir(parents=True)
                path.write_text('{"features":"[]"}')
            self.assertEqual(features(root, "kernel"), [])
            path.write_text(json.dumps({"features": json.dumps(["counter"])}))
            self.assertEqual(features(root, "kernel"), ["counter"])
            path.unlink()
            with self.assertRaises(ValueError):
                features(root, "kernel")
            path.write_text('{"features":"[]"}')
            other = root / ".fingerprint/kernel-abc/lib-kernel.json"
            other.parent.mkdir()
            other.write_text('{"features":"[]"}')
            with self.assertRaises(ValueError):
                features(root, "kernel")


class PublicationTests(unittest.TestCase):
    def test_an_inaccurate_typed_rotation_is_visible_even_if_the_public_case_passes(self):
        table = recovery.ref("t3_r1/REFERENCES")["cases"]
        names = {row["request"]["model"]["project"]["id"].split(":")[-1]
                 for row in recovery.requests(DATA)}
        self.assertEqual(names, {"RF-SKEW-T-PIN-OFF-345-r1e-08", "RF-SKEW-T-PIN-OFF-345-r1e-12"})
        name = "RF-SKEW-T-PIN-OFF-345-r1e-12"
        expected = dict(reference="t3_r1", request="input", case=name, states={}, solved=True,
                        values=list(recovery.t3.expected(table[name])))
        values = [dict(row, value=float(row["value"])) for row in expected["values"]]
        actual = dict(expected, values=values)
        self.assertFalse(recovery.reading(expected, actual)["misses"])
        rotations = {"th.N0.RX", "th.N0.RY", "th.N1.RX", "th.N1.RY"}
        for row in values:
            if row["id"] in rotations:
                row["value"] *= 0.999
        trial = recovery.reading(expected, actual)
        self.assertEqual(set(trial["misses"]), rotations)
        self.assertGreater(trial["largest_use"], 1)
        with self.assertRaisesRegex(ValueError, "incomplete comparison"):
            recovery.reading(expected, dict(actual, values=values[:-1]))

    def test_early_refusals_keep_the_callers_original_input_and_mode(self):
        calls = [row for row in attempts() if row["request"] is None]
        keys = [(row["entry"], encode(row["input"]), MODES[row["mode"]]) for row in calls]
        replies = {key: encode([{"Err": row["outcome"]["error"]}] * 2)
                   for key, row in zip(keys, calls, strict=True)}
        old, new = Mock(), Mock()
        new.root = Path(".")
        old.call.side_effect = new.call.side_effect = lambda *args: replies[args]
        self.assertEqual(raw_refusals((old, new)), 195)
        for caller in old, new:
            self.assertEqual([call.args for call in caller.call.call_args_list], keys)
        for altered in (calls[:-1], [calls[1], *calls[1:]], [dict(calls[0], input={}), *calls[1:]]):
            with patch(__package__ + ".replay.attempts", return_value=altered):
                with self.assertRaisesRegex(ValueError, "raw refusal population"):
                    raw_refusals((old, new))
        with patch(__package__ + ".replay.attempts", return_value=calls):
            for index in (0, 1):
                wrong = json.loads(replies[keys[0]])
                wrong[index] = {"Err": "another refusal"}
                new.call.side_effect = lambda *args: encode(wrong)
                with self.assertRaisesRegex(ValueError, "admission or solve"):
                    raw_refusals((old, new))
                with self.assertRaisesRegex(ValueError, "original refusal"):
                    raw_refusals((new, new))

    def test_only_the_numerical_gate_can_release_a_document(self):
        refused = publication(reason=STANDING, result=None)
        self.assertEqual(document("A", refused, publication()),
                         {"request": "A", "source": "solve-A", "document": "doc-A"})
        for wrong in (publication(request="B"), publication(source="solve-B"), refused,
                      publication(result=None), publication(reason="unrelated")):
            with self.subTest(wrong=wrong), self.assertRaises(ValueError):
                document("A", refused, wrong)
        structural = publication(reason="SOURCE_MODEL_IDENTITY_MISMATCH", result=None)
        self.assertIsNone(document("A", structural, structural))
        with self.assertRaises(ValueError):
            document("A", structural, publication())

    def test_published_documents_stay_bound_to_the_original_result(self):
        self.assertIsNone(document("A", publication(), publication()))
        for changed in (publication(source="solve-B"), publication(result="doc-B")):
            with self.assertRaises(ValueError):
                document("A", publication(), changed)
        for invalid in (publication(result=None), publication(source=None), publication(reason="refused")):
            with self.subTest(invalid=invalid), self.assertRaises(ValueError):
                document("A", invalid, invalid)

    def test_each_mode_preserves_its_own_documents_and_source_refusals(self):
        requests = [({"id": key}, {"case": key}) for key in ("A", "B")]
        sparse, dense = "sparse_interactive", "dense_scrutiny"
        withheld = publication(reason=STANDING, result=None)
        refusal = publication(request="B", reason="SOURCE_MODEL_IDENTITY_MISMATCH", result=None)
        pool = Mock(map=map)

        def run(fault=None):
            def response(original, entry, data, mode):
                self.assertEqual(entry, "documents")
                self.assertEqual([json.loads(line)[0] for line in data.splitlines()], ["A", "B"])
                a = withheld if original else publication()
                b = refusal if mode == dense else publication(request="B")
                if mode == dense and not original:
                    if fault == "wrong mode":
                        mode = sparse
                    if fault == "lost refusal":
                        b = publication(request="B")
                    if fault == "changed source":
                        a = publication(source="solve-B")
                if mode == dense and fault == "no restored document":
                    a = publication()
                return b"".join(mode.encode() + b" " + row + b"\n" for row in (a, b))

            old, new = Mock(), Mock()
            old.call.side_effect = lambda *args: response(True, *args)
            new.call.side_effect = lambda *args: response(False, *args)
            with patch("builtins.print"):
                counts = publications(requests, (old, new), {}, pool)
            for caller in old, new:
                self.assertEqual([c.args[-1] for c in caller.call.call_args_list], [sparse, dense])
            return counts

        self.assertEqual(run(), dict(documents=2, restored=1, dense_documents=1, dense_restored=1, dense_refusals=1))
        for fault in ("wrong mode", "lost refusal", "changed source", "no restored document"):
            with self.subTest(fault=fault), self.assertRaises(ValueError):
                run(fault)

    def test_a_case_cannot_be_replaced_by_a_numerically_equal_neighbor(self):
        record = dict(request="A", case="dead", solved=True, states={"rest": "open"}, rcond=1.0,
                      values=[dict(id="u", kind="displacement", value=0.1, required=True)])
        check_case(record, record)
        negative_controls(record)
        for change in (dict(case="live"), dict(request="B"), dict(values=[]),
                       dict(states={"rest": "closed"}), dict(solved=False)):
            with self.subTest(change=change), self.assertRaises(ValueError):
                check_case(record, record | change)


class WeightTests(unittest.TestCase):
    def test_no_preloaded_primitives_or_links(self):
        plan = {"requests": [{"case_id": "W", "pipe_refs": ["p"]}], "generate_without": []}
        case = dict(id="W", primitive_loads=[], analysis_state={"load_sources": []})
        model = dict(load_cases=[case], components=[])

        def generate(source, request):
            return [{"id": "load:self-weight:1:W:1:p"}]

        control = weight.materialize({"self_weight": plan, "model": model}, generate)
        self.assertEqual(control["model"]["load_cases"][0]["analysis_state"]["load_sources"],
                         [{"source_ref": "load:self-weight:1:W:1:p", "factor": 1.0}])
        for key, message in [("primitive_loads", "duplicated weights"), ("load_sources", "duplicate load-state")]:
            edited = deepcopy(model)
            row = edited["load_cases"][0]
            (row if key == "primitive_loads" else row["analysis_state"])[key].append({"id": "stale"})
            with self.subTest(key=key), self.assertRaisesRegex(ValueError, message):
                weight.materialize({"self_weight": plan, "model": edited}, generate)
