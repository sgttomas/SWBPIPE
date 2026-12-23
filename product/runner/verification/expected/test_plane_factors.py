"""Controls for the matched L frames, independent of the numerical job's numpy environment."""

from types import SimpleNamespace
from unittest import TestCase, mock

from product.reference.archive import encode

from . import annular, plane_factors
from .combination.check import reference


class PlaneFactorsTests(TestCase):
    def test_annular_moment_order_survives_the_public_record(self):
        row = reference("annular_bend_elasticity", "compliance.json")["1.0:5"]
        section = SimpleNamespace(E=row["E"], I=0.04)
        factors = plane_factors.fit(section, row["C"])
        original = dict(flexibility_factor_user_value=dict(value=1., unit="none"))
        source = dict(components=[dict(geometry={}, modifiers=original)], load_cases=[])
        model = plane_factors.document(source, *factors)["model"]
        ei = section.E * section.I
        self.assertEqual(model["components"][0]["modifiers"], dict(
            flexibility_in_plane=dict(value=row["C"][5][5] * ei, unit="1"),
            flexibility_out_of_plane=dict(value=row["C"][4][4] * ei, unit="1")))
        self.assertEqual(model["model_settings"], dict(shear_model="timoshenko_annulus_energy_v1"))
        self.assertNotIn("pressure_contract", model)
        self.assertEqual(original, dict(flexibility_factor_user_value=dict(value=1., unit="none")))

    def test_equal_or_invalid_fit_cannot_exercise_the_pair(self):
        section = SimpleNamespace(E=2., I=0.5)
        for value in (1., 0., float("nan"), float("inf"), -1.):
            with self.assertRaisesRegex(ValueError, "invalid annular fit"):
                plane_factors.fit(section, {5: {5: 1.}, 4: {4: value}})

    def test_replay_cannot_answer_the_public_trial(self):
        tool = mock.Mock()
        contract = "openpipestress.result_semantics/0.3.0/preview-physics-timoshenko-1"
        reply = dict(Ok=dict(producer=dict(semantic_contract_id=contract)))
        tool.invoke.return_value = encode([dict(Ok=[[], []]), reply])
        with self.assertRaisesRegex(ValueError, "exact route"):
            plane_factors.solve(tool, {}, "sparse_interactive")
        tool.invoke.return_value = encode([dict(Ok=[[], [dict(severity="blocking")]]), reply])
        with self.assertRaisesRegex(ValueError, "blocked"):
            plane_factors.solve(tool, {}, "dense_scrutiny")

    def test_missing_grid_fails(self):
        with mock.patch.object(plane_factors, "frames", return_value=[]):
            with self.assertRaisesRegex(ValueError, "incomplete matched L"):
                plane_factors.check(None)

    def test_swap_must_be_detected_in_each_case(self):
        supports = [dict(id="sA", node="A"), dict(id="sB", node="B")]
        source = dict(supports=supports, load_cases=[], components=[dict(
            geometry={}, modifiers=dict(flexibility_factor_user_value=dict(value=1., unit="none")))])
        body = plane_factors.document(source, 2., 3.)
        forces = {s["id"]: dict.fromkeys(annular.COMPONENTS, 0.) | {"node": s["node"]} for s in supports}
        truth = {case: dict(reactions=forces) for case in ("thermal", "outplane")}
        changed = {(case, s, c): 0. for case in truth for s in forces for c in annular.COMPONENTS}
        changed["thermal", "sA", "Fx"] = 1.
        with mock.patch.object(plane_factors, "solve", return_value=changed) as solve:
            args = (None, body, source, (2., 3.), truth, "sparse_interactive")
            with self.assertRaisesRegex(ValueError, "undetected factor swap.*outplane"):
                plane_factors.swap_control(*args)
            solve.assert_called_once_with(None, plane_factors.document(source, 3., 2.), "sparse_interactive")
            changed["outplane", "sB", "Fz"] = 1.
            self.assertEqual(plane_factors.swap_control(*args), 2)
