"""Check the frame population, shear variants and per-case reaction comparison."""
from copy import deepcopy
from itertools import product
import json
from pathlib import Path
from tempfile import TemporaryDirectory
import unittest

from product.reference.archive import identity
from . import annular


class AnnularTests(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        cls.frames = annular.frames(Path("product/reference"))

    def test_original_documents_and_case_keys(self):
        inputs = annular.inventory()
        self.assertEqual(len(inputs), 34)
        self.assertEqual(sum(len(i["cases"]) for i in inputs), 68)
        self.assertEqual(len({i["request"] for i in inputs}), 34)
        for item in inputs:
            model = self.frames[item["name"]]
            original = dict(model=model, materials=[])
            other = annular.request(model, "timoshenko")
            self.assertEqual(other["model"].pop("model_settings"),
                             dict(shear_model="timoshenko_annulus_energy_v1"))
            self.assertEqual(other, original)
            self.assertEqual(annular.request(model, "eb"), original)
            self.assertEqual(identity(original), item["request"])

    def test_substituted_document_name_rejected_before_reading_models(self):
        with TemporaryDirectory() as tmp:
            path = Path(tmp) / annular.FOLDER / "figures.json"
            path.parent.mkdir(parents=True)
            names = list(self.frames)
            names[0] = names[1]
            path.write_text(json.dumps(dict(inputs=dict(models=names))))
            with self.assertRaisesRegex(ValueError, "frame list"):
                annular.frames(Path(tmp))

    def test_all_trials_required_even_when_both_builds_omit_the_same_input(self):
        rows = [dict(name=name, straight=straight, mode=mode, request=identity(annular.request(model, straight)),
                     response="0a" * 32, maximum_use=0.5) for name, model in self.frames.items()
                for straight, mode in product(annular.CONTRACTS, annular.MODES)]
        before = dict(runs=rows)
        self.assertEqual(annular.reconcile(before, deepcopy(before), True), 3264)
        for bad in (rows[:-1], [*rows[:-1], rows[0]], [dict(rows[0], request=rows[-1]["request"]), *rows[1:]]):
            with self.assertRaisesRegex(ValueError, "incomplete annular"):
                annular.reconcile(dict(runs=bad), dict(runs=bad), True)
        after = deepcopy(before)
        after["runs"][0]["response"] = "0b" * 32
        with self.assertRaisesRegex(ValueError, "changed during transfer"):
            annular.reconcile(before, after, True)

    def test_case_mode_contract_units_and_reaction_identity(self):
        model = next(iter(self.frames.values()))
        cases = [case["id"] for case in model["load_cases"]]
        rows = []
        for case in cases:
            ref = dict(ref_type="load_case", ref_id=case)
            rows.append(dict(kind="linear_solver_mode_basis", basis_ref=ref,
                             metadata=dict(basis="solver_mode=dense_scrutiny; dense_fallback=false;")))
            for support, component in product(model["supports"], annular.COMPONENTS):
                rows.append(dict(kind="support_reaction_component_v2", basis_ref=ref, entity_ref=support["id"],
                                 metadata=dict(component=component, coordinate_system="global"),
                                 unit="N" if component.startswith("F") else "N*m", value=1.0))
        envelope = dict(results=rows, status=dict(mechanics="MECHANICS_SOLVED"), diagnostics=[],
                        producer=dict(semantic_contract_id="openpipestress.result_semantics/0.3.0/preview-physics-2"))
        actual = annular.reactions(envelope, model, "eb", "dense_scrutiny")
        self.assertEqual(len(actual), 24)
        for different in (rows[:-1], [*rows[:-1], rows[1]], [*rows[:-1], dict(rows[-1], unit="N")],
                          [*rows[:-1], dict(rows[-1], value=float("inf"))], rows[1:]):
            with self.assertRaises(ValueError):
                annular.reactions(dict(envelope, results=different), model, "eb", "dense_scrutiny")
        with self.assertRaisesRegex(ValueError, "shear model"):
            annular.reactions(envelope, model, "timoshenko", "dense_scrutiny")
        with self.assertRaisesRegex(ValueError, "solver mode"):
            annular.reactions(envelope, model, "eb", "sparse_interactive")
        reference = {s["id"]: dict.fromkeys(annular.COMPONENTS, 1.) | {"node": s["node"]} for s in model["supports"]}
        body = annular.request(model, "eb")
        self.assertEqual(annular.compare(body, cases[0], reference, actual), 0.)
        actual[cases[0], model["supports"][0]["id"], "Fy"] = -1.
        with self.assertRaisesRegex(ValueError, "disagrees"):
            annular.compare(body, cases[0], reference, actual)
