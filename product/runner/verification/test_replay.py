"""Exercise adverse cases at the solver and report boundaries."""
from contextlib import ExitStack
from copy import deepcopy
from hashlib import sha256
import json
from pathlib import Path
from tempfile import TemporaryDirectory
from types import SimpleNamespace
import unittest
from unittest.mock import Mock, patch

from product.reference.archive import DATA, attempts, encode
from product.reference.raw.sources import MODES
from product.reference.translator import weight
from . import recovery, result_reader
from .expected import generate
from .prepare import features
from .replay import STANDING, check_case, conversions, document, negative_controls, publications, raw_refusals


def publication(*, request="A", source="solve-A", reason=None, result="doc-A"):
    return encode([request, "MECHANICS_SOLVED", reason, source, result])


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
        selected = ("product/crates/results/Cargo.toml", "product/runner/verification/numerical.py",
                    "product/runner/verification/expected/live.py", "product/runner/verification/expected/__main__.py")
        for path in selected:
            with self.subTest(path=path), patch.object(result_reader.changeset, "git",
                    side_effect=lambda *args: path.encode() if path in args else b""):
                self.assertTrue(result_reader.selected(Path.cwd(), "base", "head"))

    def test_independent_requests_cannot_be_covered_by_a_single_observation(self):
        from . import numerical
        with (TemporaryDirectory() as folder, patch.object(numerical.os,"chdir"),
              patch.object(numerical.replay,"recorded",return_value={"requests":1}),
              patch.object(numerical.live,"present_metadata"),patch.object(numerical,"freeze"),
              patch.object(numerical,"ThreadPoolExecutor") as pool,
              patch.object(numerical,"run") as run):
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
                numerical.observe_reader(Mock(), trace, Path(folder) / "inputs" / "large")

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
