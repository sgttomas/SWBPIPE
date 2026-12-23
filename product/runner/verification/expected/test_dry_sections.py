"""Controls for the dry cantilever comparisons without a solver or numpy."""

from types import SimpleNamespace
from unittest import TestCase

from . import dry_sections as dry


class DrySectionTests(TestCase):
    def test_mixed_allowance_stays_explicit_per_member(self):
        for theory in (dry.EB, dry.TIM):
            plain = dry.request((None, 0.), theory, False)["model"]
            declared = dry.request((None, 0.), theory, True)["model"]
            first, second = [p["section"] for p in plain["pipe_segments"]]
            self.assertNotIn("corrosion_allowance", first)
            self.assertEqual(second["corrosion_allowance"], dict(value=0., unit="m"))
            self.assertGreater(first["mill_tolerance"]["value"], 0.)
            self.assertGreater(second["mill_tolerance"]["value"], 0.)
            self.assertEqual(declared.pop("pressure_contract")["shear_model"], theory)
            self.assertEqual(declared["load_cases"][0].pop("pressure_regions"), [])
            if theory == dry.TIM:
                self.assertEqual(plain.pop("model_settings"), dict(shear_model=theory))
            self.assertEqual(declared, plain)

    def test_cantilever_integrates_the_incoming_slope_and_local_shear(self):
        # Why: Unit curvature per metre of arm and unit shear strain make the sums exact in binary64.
        section = SimpleNamespace(A=dry.LATERAL / dry.E, I=dry.LATERAL / dry.E, As=dry.LATERAL / dry.G)
        for theory in (dry.EB, dry.TIM):
            tip = dry.advance((0., 0., 0.), 3., 3., section, theory)
            joint = dry.advance((0., 0., 0.), 3., 1., section, theory)
            self.assertEqual(tip, dry.advance(joint, 2., 2., section, theory))
            extra = dry.LATERAL * 3 / (dry.G * section.As) if theory == dry.TIM else 0.
            self.assertEqual(tip, (dry.AXIAL * 3 / (dry.E * section.A),
                                   dry.LATERAL * 9 / (dry.E * section.I) + extra,
                                   dry.LATERAL * 9 / (2 * dry.E * section.I)))

    def test_diagnostics_bind_to_the_correct_member_and_case(self):
        missing = dict(code="REDUCED_SECTION_ALLOWANCE_MISSING", severity="warning",
                       affected_refs=["AB", "dry", "corrosion_allowance"])
        stiffness = dict(code="MILL_SECTION_STIFFNESS", severity="info",
                         affected_refs=["AB", "dry", "mill_tolerance", "corrosion_allowance"])
        response = dict(diagnostics=[missing, stiffness], summary={})
        dry.diagnostics(response, (None, 0.))
        dry.diagnostics(dict(response, diagnostics=[missing]), (None, 0.), native=True)
        with self.assertRaises(ValueError):
            dry.diagnostics(response, (None, 0.), native=True)
        other = dict(stiffness, affected_refs=["AB", "other", "mill_tolerance", "corrosion_allowance"])
        for diagnostics in ([missing], [stiffness], [missing, missing, stiffness], [missing, other]):
            with self.assertRaises(ValueError):
                dry.diagnostics(dict(response, diagnostics=diagnostics), (None, 0.))
        with self.assertRaises(ValueError):
            dry.diagnostics(response, (0., None))
        with self.assertRaisesRegex(ValueError, "headline"):
            dry.diagnostics(dict(response, summary=dict(max_open_formula_stress_reduced_section=1.)), (None, 0.))
