"""Read the W16C single-wall reference at the original and current section labels."""

from unittest import TestCase, mock

from . import loads


def request():
    section = dict(outside_diameter=dict(unit="mm", value=200.), wall_thickness=dict(unit="mm", value=10.),
                   mill_tolerance=dict(unit="mm", value=1.25))
    return dict(pipe_segments=[dict(id="span", section=section)], load_cases=[dict(id="wind")], supports=[])


def stress(section, value):
    basis = "stress" + ("; section_basis=" + section if section else "")
    return dict(id="stress:" + section.replace("_", "-"), kind="element_local_bending_normal_stress_y",
                unit="MPa", value=value, entity_ref="span", basis_ref=dict(ref_type="load_case", ref_id="wind"),
                metadata=dict(basis=basis, location="end_i", component="bending_normal_stress_y"))


def response(contract, *rows):
    wall = 0.01 - 0.00125
    pipe = dict(pipe_id="span", outside_diameter_m=0.2, ro_m=0.1, wall_thickness_m=0.01, mill_tolerance_m=0.00125,
                nominal_section=dict(wall_m=0.01, ri_m=0.1 - 0.01), mill_section=dict(wall_m=wall, ri_m=0.1 - wall),
                stiffness_basis="mill_section", corrosion_allowance_m=None, pressure_bore=None, reduced_section=None)
    case = dict(load_case_id="wind", pipe_sections=[pipe])
    return dict(producer=dict(semantic_contract_id="openpipestress.result_semantics/0.3.0/" + contract),
                contract_evidence=dict(exact_cases=[case]), status=dict(mechanics="MECHANICS_SOLVED"), results=rows)


class LoadRouteTests(TestCase):
    def test_original_expectation_selects_only_the_wall_less_mill_tolerance(self):
        preview = response("preview-physics-2", stress("", 7.))
        row = dict(quantity="section_stress", entity="span", station="0", component="bending_normal_stress_y",
                   section_basis="preview_section", unit="Pa", value=7e6)
        item = dict(id="trial", request=dict(model=request()))
        for contract in ("pressure-3", "pressure-source-1"):
            exact = response(contract, stress("nominal_section", 4.), stress("mill_section", 7.))
            with (
                mock.patch.dict(loads.CASES, {"trial": {"case": {"rows": [row]}}}),
                mock.patch.dict(loads.CLAIMS, {"trial": set()}),
                mock.patch.dict(loads.COVERED, {"trial": set()}),
                mock.patch.object(loads, "check_values") as compare,
            ):
                loads.body("trial", "case", item, [preview, exact])
            (expected,), (before,), (after,) = compare.call_args.args[4:]
            self.assertEqual(expected["id"], "section_stress/span/bending_normal_stress_y/0/preview_section")
            for value in (before, after):
                self.assertEqual(value["id"], expected["id"])
                self.assertEqual(value["value"], expected["value"])
            self.assertEqual(after["published"][0]["id"], "stress:mill-section")

    def test_missing_duplicate_or_misidentified_mill_result_fails(self):
        nominal, mill = stress("nominal_section", 4.), stress("mill_section", 7.)
        wrong = dict(mill, id=nominal["id"])
        for rows in ((nominal,), (mill, mill), (wrong,), (stress("reduced_section", 7.),)):
            read = loads.row_index(response("pressure-3", *rows), "wind", False, request())
            with self.assertRaises(ValueError):
                read(mill["kind"], "span", None, "MPa", "end_i", "preview_section")
        env = response("pressure-3", mill)
        env["contract_evidence"]["exact_cases"][0]["pipe_sections"][0]["mill_section"]["wall_m"] = 0.01
        with self.assertRaises(ValueError):
            loads.preview_basis(env, "wind", "span", request())
