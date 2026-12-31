"""Exercise the installed native client and the reference comparison, including altered controls."""
from collections import Counter
from copy import deepcopy
from functools import partial
from hashlib import sha256
import json
from pathlib import Path
import shutil
import subprocess
import sys
import tempfile
import unittest

from product.checks import assurance_run, changeset, native_examples, selection
from product.reference.archive import lines
from product.reference.capture.suites import ROOT
from product.reference.translator import translate
from product.runner.verification import condition_trials
from . import conditions, inventory, readback
from .compare import DATA, bits, compare_document, compare_numbers, compare_shear, replay, text_index, window


class EarlierReadings(unittest.TestCase):
    def test_rows_without_a_basis_keep_their_page_positions_but_do_not_enter_an_array(self):
        key = ("case", "cold", "element_local_axial_force")
        number = bits(-0.0)
        values = [(0, number, 0), (1, number, 0), (0, number, 0), (1, number, 0)]
        check = partial(readback.check_arrays, "trial", values, keys=[None, key])
        self.assertEqual(check([[*key, [[1, number], [3, number]]]]),
                         Counter(arrays=1, indexed=2, unindexed=2))
        for ordinals in ([0, 1], [0, 1, 2, 3], [1, 2], [1], [True, 3]):
            with self.subTest(ordinals=ordinals), self.assertRaisesRegex(ValueError, "changed array"):
                check([[*key, [[ordinal, number] for ordinal in ordinals]]])

    def test_the_reader_cannot_append_an_unreferenced_answer_or_reuse_it_later(self):
        header = {"source": "source", "origin": ["trial", "row"], "binding": {"id": "test"}}
        answer = {"ok": True, "complete_metadata": True}
        encoded = readback.exact(answer)
        quantity = bits(-1.25)
        observed, jobs = [], set()

        def compare(job, definitions, index):
            reply = dict(context=header, identity=dict(solve=job, state="source", revision=1),
                         entries=[[7, quantity, index]], definitions=definitions, arrays=[])
            return readback.compare(header, [[7, quantity, 0]], 1, reply, [(encoded, encoded)], observed, jobs, {7: None})

        for unused in [answer, {"numerical_health": "unused"}, {"report_standing": "unused"}]:
            with self.subTest(unused=unused), self.assertRaisesRegex(ValueError, "unused"):
                compare("A", [answer, unused], 0)
            self.assertEqual((observed, jobs), ([], set()))
        self.assertEqual(compare("A", [answer], 0), Counter(rows=1, sources=1, unindexed=1))
        self.assertEqual(compare("B", [], 0), Counter(rows=1, sources=1, unindexed=1))
        with self.assertRaisesRegex(ValueError, "unused"):
            compare("C", [answer], 0)
        with self.assertRaisesRegex(ValueError, "unknown"):
            compare("C", [], 1)
        self.assertEqual((observed, jobs), ([encoded], {"A", "B"}))

    def test_the_reader_runs_on_each_imported_input(self):
        name = "product/reference/browser/swbpipe-checks.json"
        checks = selection.parse(name, (ROOT / name).read_text())
        command = [sys.executable, "-B", "-c", """
from pathlib import Path
import sys
from product.reference.browser import test_answers
for key, module in tuple(sys.modules.items()):
    if key.startswith("product.") and getattr(module, "__file__", None):
        print(Path(module.__file__).resolve().relative_to(Path.cwd()).as_posix())
"""]
        inputs = set(subprocess.check_output(command, cwd=ROOT, text=True).splitlines())
        self.assertIn("product/reference/direct/inventory.py", inputs)
        self.assertIn("product/checks/generation.py", inputs)
        for path in sorted(inputs | {"docs/README.md", "product/checks/native_network.py"}):
            with self.subTest(path=path):
                plan = selection.select({}, checks, inputs, {path}, locations=set())
                self.assertFalse(plan.fallback)
                self.assertEqual("condition-preview" in {item.id for item in plan.checks}, path in inputs)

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
        cls.observed, cls.library_test = conditions.observer(product, work / "target")

    def test_independent_resolution_and_comparison(self):
        counts = conditions.compare_all(self.observed, self.library_test, self.binary)
        self.assertEqual(counts["changed"], 6)
        self.assertEqual(counts["exercised"], 1179)
        self.assertEqual(counts["resolved"], 39)
        self.assertEqual(counts["cases"], 4)
        self.assertEqual(counts["loads"], 10)
        self.assertEqual(counts["variants"], 7)

    def test_an_empty_resolution_cannot_hide_a_refusal_or_depend_on_later_mechanics(self):
        texts = text_index(DATA)
        controls = {row["pointer"]: json.loads(texts[row["text"]])
                    for row in lines(DATA / "documents.jsonl.gz") if row["kind"] == "condition"}
        plain = deepcopy(controls["/rows/0/model"])
        for case in plain["load_cases"]:
            case.pop("condition_use", None)
        plain["combinations"] = [c for c in plain["combinations"] if "difference_basis" not in c]
        unsupported = deepcopy(plain)
        unsupported["supports"].append(next(s for s in controls["/cases/18/base_model"]["supports"]
                                            if s["family"] == "snubber"))
        exact = next(model for name, model, _ in conditions.variants(controls) if name == "exact")
        refused = {"exact": exact, "snubber": unsupported, "kind": dict(plain, document_kind="wrong"),
                   "version": dict(plain, schema_version="0.0.0")}
        with conditions.stages(self.observed) as apply, window(self.binary) as call:
            def preview(model):
                return call("preview_condition_source", text=json.dumps(model))["Ok"]

            empty = preview(plain)
            self.assertTrue(empty["resolved"])
            self.assertEqual(empty["cases"], [])
            valid = apply(plain)
            self.assertIn("LOAD_CASE_APPLIES_NO_ACTION", {d["code"] for d in valid[1]["Ok"]})
            conditions.inspect(valid, empty, "no condition use")
            for name, model in refused.items():
                with self.subTest(variant=name):
                    actual = apply(model)
                    answer = preview(model)
                    self.assertFalse(answer["resolved"])
                    conditions.inspect(actual, answer, name)
                    with self.assertRaisesRegex(ValueError, "resolution"):
                        conditions.inspect(actual, empty, name)

    def test_the_native_plan_applies_each_use_on_an_exact_contract(self):
        pairs, _, _, _ = condition_trials.inputs()
        with conditions.stages(self.observed) as apply, window(self.binary) as call:
            for name in condition_trials.USES:
                with self.subTest(example=name):
                    model = pairs[name, "condition"]["model"]
                    explicit, = pairs[name, "twin"]["model"]["load_cases"]
                    preview = call("preview_condition_source", text=json.dumps(model))["Ok"]
                    self.assertTrue(preview["resolved"])
                    self.assertEqual(preview["diagnostics"], [])
                    refs = explicit.get("equivalent_static", {}).get("wind", {}).get("exposed_pipe_refs")
                    self.assertEqual(preview["cases"], [dict(case_id=explicit["id"],
                                     generated_primitive_loads=explicit["primitive_loads"],
                                     wind_exposed_pipe_refs=refs)])
                    self.check_solve(apply, model, preview, name)
            hydro, = (r for r in condition_trials.requests()
                      if r["id"] == "0c5de0b3b64eee71e8c92332500964e4a1a50d970f49f0bcbb5ec0a15a9f6a8b")
            model = translate(hydro["request"])["model"]
            case, = model["load_cases"]
            self.assertEqual(case["condition_use"], {"contents_density": "HYDRO"})
            self.assertEqual(case["test_condition"]["kind"], "hydrostatic")
            preview = call("preview_condition_source", text=json.dumps(model))["Ok"]
            self.assertTrue(preview["resolved"])
            self.assertEqual((preview["diagnostics"], preview["cases"]), ([], []))
            self.check_solve(apply, model, preview, case["id"])
            bad = deepcopy(pairs["restrained_thermal", "condition"]["model"])
            bad["load_cases"][0]["condition_use"] = {"pressure": "OPE"}
            answer = call("preview_condition_source", text=json.dumps(bad))["Ok"]
            conditions.variant_check(apply(bad), answer, "pressure selection",
                                     "LOAD_CASE_CONDITION_USE_EXACT_UNSUPPORTED")

    def check_solve(self, apply, model, preview, name):
        report = apply(model)
        conditions.inspect(report, preview, name)
        self.assertEqual([status["Ok"]["status"] for status, _ in report[3]], ["MECHANICS_SOLVED"] * 2)
        self.assertFalse(any(d["severity"] == "blocking" for d in report[1]["Ok"]))

    def test_current_values_and_both_historical_forms(self):
        result = replay(self.binary)
        self.assertEqual(result, Counter(file=395, window=395, model=350, condition=39, hash=30,
                                         displays=146042, shear=1530, integer_rounding=203, signed_zero=8))

    def test_every_captured_result_through_the_native_page_command(self):
        self.assertEqual(readback.replay(self.binary), Counter(
            publications=8294, sources=8292, rows=3608320, refused_rows=1644, no_source=143,
            arrays=285390, indexed=3605139, unindexed=3181))

    def test_the_result_comparison_detects_wrong_values_places_and_bindings(self):
        readings = list(readback.answers(DATA))
        inputs = lines(DATA / "solves.jsonl.gz")
        unsupported, source = next(inputs), next(row for row in inputs if row["binding"])
        refused, values = unsupported.pop("values"), source.pop("values")
        with readback.window_pages(self.binary, DATA) as read:
            refusal = read(unsupported, refused)
            check = partial(readback.compare, keys=list(readback.array_keys()))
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
                             Counter(sources=1, rows=len(values), arrays=26, indexed=len(values)))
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
                padded = [*answer["definitions"], {retired: True}]
                with self.assertRaisesRegex(ValueError, "unused reading definition"):
                    check(source, values, 2, {**answer, "definitions": padded}, readings, [], set())

            flipped = deepcopy(values)
            index = next(i for i, row in enumerate(flipped) if int(row[1], 16) & ((1 << 63) - 1))
            flipped[index][1] = f"{int(flipped[index][1], 16) ^ (1 << 63):016x}"
            for revision, changed in enumerate([values[1:], [*values, values[0]],
                                                [values[1], values[0], *values[2:]], flipped], 3):
                response = read(source, changed)
                with self.assertRaisesRegex(ValueError, "row count|changed place"):
                    check(source, values, revision, response, readings, definitions.copy(), jobs.copy())

    def test_a_recorded_case_cannot_take_another_cases_array_or_change_the_sign_of_zero(self):
        keys = list(readback.array_keys())
        readings = list(readback.answers(DATA))
        source = next(row for row in lines(DATA / "solves.jsonl.gz")
                      if "request" in row and row.get("binding") and len(row["values"]) > 1000
                      and any(number == bits(-0.0) for _, number, _ in row["values"])
                      and len({keys[slot][:2] for slot, _, _ in row["values"] if keys[slot]}) > 1)
        values = source.pop("values")
        with readback.window_pages(self.binary, DATA) as read:
            answer = read(source, values)
        self.assertEqual(answer["identity"]["state"], source["request"])

        def check(reply):
            return readback.compare(source, values, 1, reply, readings, [], set(), keys)

        totals = check(answer)
        self.assertGreater(totals["arrays"], 1)
        self.assertEqual(totals["indexed"] + totals["unindexed"], len(values))
        self.assertNotEqual(source["source"], source["request"])
        with self.assertRaisesRegex(ValueError, "misbound"):
            check(dict(answer, identity={**answer["identity"], "state": source["source"]}))
        wrong = deepcopy(answer)
        entries = wrong["entries"]
        entries[999], entries[1000] = entries[1000], entries[999]
        with self.assertRaisesRegex(ValueError, "row 999"):
            check(wrong)
        zero = next(i for i, (_, number, _) in enumerate(values) if number == bits(-0.0) and keys[values[i][0]])
        wrong = deepcopy(answer)
        wrong["entries"][zero][1] = bits(0.0)
        with self.assertRaisesRegex(ValueError, "binary64"):
            check(wrong)
        arrays = answer["arrays"]
        other = next(row for row in arrays if row[:2] != arrays[0][:2] and row[2] == arrays[0][2])
        with self.assertRaisesRegex(ValueError, "wrong array count"):
            check(dict(answer, arrays=arrays[1:]))
        for defect in ["case", "duplicated", "dropped", "reordered", "zero", "ordinal"]:
            altered = deepcopy(arrays)
            if defect == "case":
                altered[0][:2] = other[:2]
            elif defect == "duplicated":
                altered[0] = altered[1]
            elif defect == "dropped":
                altered[0][3].pop()
            elif defect == "reordered":
                next(row[3] for row in altered if len(row[3]) > 1).reverse()
            elif defect == "zero":
                next(pair for row in altered for pair in row[3] if pair[0] == zero)[1] = bits(0.0)
            else:
                altered[0][3][0][0] = len(values)
            with self.subTest(defect=defect), self.assertRaisesRegex(ValueError, "changed array"):
                check(dict(answer, arrays=altered))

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
            # Why: Checking only unchanged controls would let an earlier reply mask a stale preview.
            exact, = [row for row in documents if row["pointer"] == "/rows/4/model"]

            def stale(name, **args):
                if name == "preview_condition_source":
                    return {"Ok": exact["preview"]}
                return call(name, **args)

            with self.assertRaisesRegex(ValueError, "condition preview"):
                compare_document(stale, texts, exact)
            unchanged, = [row for row in documents if row["pointer"] == "/rows/6/model"]
            for part, label in [("preview", "condition preview"), ("check", "document report")]:
                wrong = deepcopy(unchanged)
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
