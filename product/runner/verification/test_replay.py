"""Exercise adverse cases at the solver and report boundaries."""
from copy import deepcopy
import json
from pathlib import Path
from tempfile import TemporaryDirectory
import unittest

from product.reference.archive import encode
from product.reference.translator import weight
from .prepare import features
from .replay import STANDING, check_case, document, negative_controls


def publication(*, request="A", source="solve-A", reason=None, result="doc-A"):
    return encode([request, "MECHANICS_SOLVED", reason, source, result])


class ProfileTests(unittest.TestCase):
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
