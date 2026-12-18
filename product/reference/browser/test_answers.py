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
from . import conditions, inventory
from .compare import DATA, bits, compare_document, compare_numbers, compare_shear, replay, text_index, window


class EarlierReadings(unittest.TestCase):
    def test_capture_covers_the_original_files_and_result_inputs(self):
        counts = inventory.check()
        self.assertEqual(counts["rows"], 3609964)

    def test_materials_with_units_in_field_names_and_separate_ratio_paths(self):
        inputs = {(row["path"], row["pointer"]): row for file in DATA.glob("*shear.jsonl.gz") for row in lines(file)}
        for source, modulus, ratio, value, nu in [
            ("f2_spectrum/recovery_w1/w1_base", "/variant/model/materials/steel_state/elastic_modulus_Pa",
             "/variant/model/materials/steel_state/poisson_ratio", 190e9, 0.25),
            ("shared_dof_supports/references", "/models/AX/material/E", "/models/AX/material/nu", 1e9, 0.25),
            ("exact_difference_basis_completed/references", "/inputs/frozen/points/300/E",
             "/inputs/frozen/poisson_ratio", 194750000000, 9 / 32),
        ]:
            key = (f"validation/references/{source}.json", modulus)
            self.assertIn(key, inputs, str(key))
            row = inputs[key]
            self.assertEqual((row["modulus"], row["unit"], row["ratio"], row["ratioPointer"]),
                             (bits(value), "Pa", bits(nu), ratio))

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
                if not path or path.startswith(("product/reference/", "product/checks/")):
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
                                         displays=146042, shear=1530, integer_rounding=203, signed_zero=8))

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
            for source in ["shear", "material-shear"]:
                modulus = next(lines(DATA / f"{source}.jsonl.gz"))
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
