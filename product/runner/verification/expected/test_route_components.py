"""Bind the original single-section expectation once on each solve route."""

import unittest

from .components import Case, Index


KIND = "element_local_axial_normal_stress"


def result(section, stress):
    basis = "stress" + ("; section_basis=" + section if section else "")
    return dict(id="result:span:" + section, kind=KIND, value=stress, unit="MPa", entity_ref="span",
                basis_ref=dict(ref_type="load_case", ref_id="dry"), metadata=dict(basis=basis, location="end_i"))


def pipe(mill=None):
    section = dict(outside_diameter=dict(value=0.25, unit="m"), wall_thickness=dict(value=0.01, unit="m"))
    if mill is not None:
        section["mill_tolerance"] = dict(value=mill, unit="m")
    return dict(id="span", section=section)


def envelope(contract, *rows, mill=0):
    section = dict(pipe_id="span", outside_diameter_m=0.25, ro_m=0.125, wall_thickness_m=0.01, mill_tolerance_m=mill,
                   nominal_section=dict(wall_m=0.01, ri_m=0.115), corrosion_allowance_m=None,
                   reduced_section=None, pressure_bore=None)
    if mill:
        section["mill_section"] = dict(wall_m=0.01 - mill, ri_m=0.125 - (0.01 - mill))
        section["stiffness_basis"] = "mill_section"
    case = dict(load_case_id="dry", pipe_sections=[section])
    return dict(producer=dict(semantic_contract_id="openpipestress.result_semantics/0.3.0/" + contract),
                contract_evidence=dict(exact_cases=[case]), status=dict(mechanics="MECHANICS_SOLVED"), results=rows)


class ComponentRouteTests(unittest.TestCase):
    def test_same_obligation_with_route_specific_original_publications(self):
        preview = envelope("preview-physics-2", result("", 7.0))
        for contract in ("pressure-3", "pressure-source-1"):
            exact = envelope(contract, result("reduced_section", 7.0), result("nominal_section", 5.0))
            item = dict(id="sample", request=dict(model=dict(pipe_segments=[pipe()])))
            case = Case("t4_u4a", item, (preview, exact), "dry", "trial")
            case.row(KIND, "span", "end_i", None, None, "MPa", 7.0)
            self.assertEqual(case.expected["values"][0]["id"], KIND + "/span/end_i/-/-")
            earlier, current = (observation["values"][0] for observation in case.obs)
            self.assertEqual(earlier["value"], 7e6)
            self.assertEqual(current["value"], 5e6)
            self.assertEqual(current["published"][0]["id"], "result:span:nominal_section")

    def test_no_fallback_to_a_different_or_duplicate_section(self):
        nominal = result("nominal_section", 7.0)
        for rows in ((result("", 7.0),), (result("reduced_section", 7.0),), (nominal, nominal)):
            view = Index(envelope("pressure-3", *rows), "dry", [pipe()])
            with self.assertRaises(ValueError):
                view.get(KIND, "span", "end_i", basis=None)
        view = Index(envelope("pressure-3", nominal), "dry")
        for basis in ("", "reduced_section"):
            with self.assertRaises(ValueError):
                view.get(KIND, "span", "end_i", basis=basis)

    def test_mill_basis_requires_the_entered_deduction_and_its_own_result(self):
        nominal = result("nominal_section", 7.0)
        mill = result("mill_section", 9.0)
        for contract in ("pressure-3", "pressure-source-1"):
            response = envelope(contract, nominal, mill, mill=0.001)
            view = Index(response, "dry", [pipe(0.001)])
            self.assertEqual(view.get(KIND, "span", basis=None)["value"], 9.0)
            self.assertEqual(view.get(KIND, "span", basis="nominal_section")["value"], 7.0)
            wrong_id = dict(mill, id=nominal["id"])
            for rows in ((nominal,), (mill, mill), (result("reduced_section", 9.0),), (wrong_id,)):
                with self.assertRaises(ValueError):
                    Index(dict(response, results=rows), "dry", [pipe(0.001)]).get(KIND, "span", basis=None)
            explicit_zero = pipe(0.001)
            explicit_zero["section"]["corrosion_allowance"] = dict(value=0, unit="m")
            for authored in (pipe(), pipe(0.0), pipe(0.002), explicit_zero):
                with self.assertRaises(ValueError):
                    Index(response, "dry", [authored]).get(KIND, "span", basis=None)
            section = response["contract_evidence"]["exact_cases"][0]["pipe_sections"][0]
            section["stiffness_basis"] = "nominal_section"
            with self.assertRaises(ValueError):
                view.get(KIND, "span", basis=None)
            section["stiffness_basis"] = "mill_section"
            section["mill_section"] = section["nominal_section"]
            with self.assertRaises(ValueError):
                view.get(KIND, "span", basis=None)
