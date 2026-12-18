"""Exercise the installed native client and the reference comparison, including altered controls."""
from collections import Counter
from copy import deepcopy
from hashlib import sha256
import json
from pathlib import Path
import shutil
import tempfile
import unittest

from product.checks import assurance_run, changeset, native_examples
from product.reference.archive import lines
from product.reference.capture.suites import ROOT
from . import conditions, inventory, readback
from .compare import DATA, bits, compare_document, compare_numbers, compare_shear, replay, text_index, window


class EarlierReadings(unittest.TestCase):
    def test_capture_covers_the_original_files_and_result_inputs(self):
        counts = inventory.check()
        self.assertEqual(counts["rows"], 3609964)

    def test_changed_missing_and_unexpected_files_fail(self):
        with tempfile.TemporaryDirectory() as name:
            copy = Path(name)
            for file in DATA.iterdir():
                shutil.copyfile(file, copy / file.name)
            inventory.pinned(copy)
            with (copy / "extra").open("xb") as new:
                new.write(b"unlisted")
            with self.assertRaises(ValueError):
                inventory.pinned(copy)
            (copy / "extra").unlink()
            (copy / "readings.jsonl.gz").unlink()
            with self.assertRaises(ValueError):
                inventory.pinned(copy)
            (copy / "readings.jsonl.gz").write_bytes(b"wrong")
            with self.assertRaises(ValueError):
                inventory.pinned(copy)

    def test_product_parts_do_not_load_the_capture(self):
        for name in ["reference/browser", "reference.browser", "reference\\\\browser"]:
            matches = changeset.git(ROOT, "ls-files", "-z", "--", "product").decode().split("\0")
            for path in matches:
                if not path or path.startswith(("product/reference/", "product/checks/", "product/runner/")):
                    continue
                self.assertNotIn(name.encode(), (ROOT / path).read_bytes(), path)


class NativeAnswers(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        cls.directory = tempfile.TemporaryDirectory()
        cls.addClassCleanup(cls.directory.cleanup)
        work = Path(cls.directory.name).resolve()
        product = assurance_run.export(ROOT, changeset.commit(ROOT, "HEAD"), work / "tree", native_inputs=True)
        cls.binary = native_examples.compile_session(product, work / "target", False)
        cls.observed = conditions.observer(product, work / "target")

    def test_independent_resolution_and_comparison(self):
        counts = conditions.compare_all(self.observed, self.binary)
        self.assertEqual(counts["exercised"], 1179)
        self.assertEqual(counts["resolved"], 39)
        self.assertEqual(counts["cases"], 4)
        self.assertEqual(counts["loads"], 10)
        self.assertEqual(counts["variants"], 7)

    def test_current_values_and_both_historical_forms(self):
        result = replay(self.binary)
        self.assertEqual(result, Counter(file=395, window=395, model=350, condition=39, hash=30,
                                         displays=146042, shear=319, integer_rounding=203, signed_zero=8))

    def test_every_captured_result_through_the_native_page_command(self):
        self.assertEqual(readback.replay(self.binary), Counter(
            publications=8294, sources=8292, rows=3608320, refused_rows=1644, no_source=143))

    def test_the_result_comparison_detects_wrong_values_places_and_bindings(self):
        readings = list(readback.answers(DATA))
        inputs = lines(DATA / "solves.jsonl.gz")
        unsupported, source = next(inputs), next(row for row in inputs if row["binding"])
        refused, values = unsupported.pop("values"), source.pop("values")
        with readback.window_pages(self.binary, DATA) as read:
            refusal = read(unsupported, refused)
            check = readback.compare
            self.assertEqual(check(unsupported, refused, 1, refusal, readings, [], set()), Counter(refused_rows=822))
            for invalid in [{**refusal, "entries": []}, {**refusal, "refusal": {"ok": True}},
                            {**refusal, "native_error": "SOURCE_SCHEMA_VERSION_UNSUPPORTED"},
                            {k: v for k, v in refusal.items() if k != "native_error"}]:
                with self.assertRaises(ValueError):
                    check(unsupported, refused, 1, invalid, readings, [], set())
            for wrong in [{**unsupported, "model": "other"}, {**unsupported, "run": "other"},
                          {**unsupported, "status": "other"}, {**unsupported, "origin": ["absent", ""]}]:
                with self.assertRaises(ValueError):
                    readback.original_header(wrong, len(refused))
            with self.assertRaises(ValueError):
                readback.original_header(unsupported, len(refused) - 1)
            answer = read(source, values)
            definitions = []
            jobs = set()
            self.assertEqual(check(source, values, 2, answer, readings, definitions, jobs),
                             Counter(sources=1, rows=len(values)))
            with self.assertRaisesRegex(ValueError, "repeated"):
                check(source, values, 2, answer, readings, [], jobs)
            for key in ("state", "revision", "solve"):
                wrong = deepcopy(answer)
                wrong["identity"][key] = "" if key != "revision" else 1
                with self.assertRaisesRegex(ValueError, "misbound"):
                    check(source, values, 2, wrong, readings, [], set())
            for key in ("run", "origin", "binding", "source", "model", "status"):
                wrong = deepcopy(answer)
                wrong["context"][key] = None
                with self.assertRaisesRegex(ValueError, "source or binding"):
                    check(source, values, 2, wrong, readings, [], set())
            for key in ("complete_metadata", "signature", "canonical_metadata"):
                wrong = deepcopy(answer)
                wrong["definitions"][0][key] = "changed"
                with self.assertRaisesRegex(ValueError, "metadata"):
                    check(source, values, 2, wrong, readings, [], set())
            wrong = deepcopy(answer)
            first = wrong["definitions"][0]
            first["complete_metadata"] = int(first["complete_metadata"])
            with self.assertRaisesRegex(ValueError, "metadata"):
                check(source, values, 2, wrong, readings, [], set())
            for retired in ("verdict", "retained_precision", "numerical_health", "report_standing"):
                with self.assertRaisesRegex(ValueError, "unexpected reader output"):
                    check(source, values, 2, {**answer, retired: True}, readings, [], set())

            flipped = deepcopy(values)
            index = next(i for i, row in enumerate(flipped) if int(row[1], 16) & ((1 << 63) - 1))
            flipped[index][1] = f"{int(flipped[index][1], 16) ^ (1 << 63):016x}"
            for revision, changed in enumerate([values[1:], [*values, values[0]],
                                                [values[1], values[0], *values[2:]], flipped], 3):
                response = read(source, changed)
                with self.assertRaisesRegex(ValueError, "row count|changed place"):
                    check(source, values, revision, response, readings, definitions.copy(), jobs.copy())

    def test_wrong_answers_are_observable(self):
        texts = text_index(DATA)
        documents = list(lines(DATA / "documents.jsonl.gz"))
        hash_case, = [row for row in documents if row["pointer"] == "/cases/19/input_json"]
        model, = [row for row in documents if row["pointer"] == "/rows/0/model"]
        with window(self.binary) as call:
            def wrong_order(name, **args):
                answer = call(name, **args)
                raw = json.loads(args["text"])
                by_point = json.dumps(raw, ensure_ascii=False, sort_keys=True, separators=(",", ":"))
                answer["Ok"]["canonical"] = by_point
                answer["Ok"]["sha256"] = sha256(by_point.encode()).hexdigest()
                return answer

            with self.assertRaisesRegex(ValueError, "canonical bytes"):
                compare_document(wrong_order, texts, hash_case)
            for key in ("old", "checked"):
                wrong = deepcopy(hash_case)
                wrong[key]["sha256"] = "0" * 64
                with self.assertRaisesRegex(ValueError, "hash or form changed"):
                    compare_document(call, texts, wrong)
            for part, label in [("preview", "condition preview"), ("check", "document report")]:
                wrong = deepcopy(model)
                wrong[part]["diagnostics"].append({"code": "invented"})
                with self.assertRaisesRegex(ValueError, label):
                    compare_document(call, texts, wrong)
            for raw, substitute in [(-0., "-0"), (1e-7, "1e-7"), (1000000000000000.25, "1000000000000000.2")]:
                with self.assertRaisesRegex(ValueError, "display mismatch"):
                    compare_numbers(call, [dict(input=bits(raw), text=substitute)])
            modulus = next(lines(DATA / "shear.jsonl.gz"))
            modulus["answer"]["bits"] = bits(0.)
            with self.assertRaisesRegex(ValueError, "shear modulus mismatch"):
                compare_shear(call, [modulus])

        with conditions.stages(self.observed) as apply:
            actual = apply(json.loads(texts[model["text"]]))
            conditions.inspect(actual, model["preview"], "control")
            for field in ("generated_primitive_loads", "wind_exposed_pipe_refs", "case_id"):
                edited = deepcopy(model["preview"])
                case = next(case for case in edited["cases"] if case[field])
                if field == "case_id":
                    case[field] += "-other"
                else:
                    case[field].pop()
                with self.assertRaisesRegex(ValueError, "generated primitives"):
                    conditions.inspect(actual, edited, field)
