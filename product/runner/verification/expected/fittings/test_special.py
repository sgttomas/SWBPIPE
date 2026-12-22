"""The thermal comparison must bind the same physical section on each route."""

from unittest import TestCase

from .. import binding
from .common import Output
from .special import g5_axial_stress


def thermal(contract, *sections):
    rows = []
    for section, value in sections:
        basis = "recovered_from_local_element_stiffness"
        if section:
            basis += "; section_basis=" + section
        rows.append(dict(
            id="axial-" + section, kind="element_local_axial_normal_stress", entity_ref="AB",
            unit="MPa", value=value, basis_ref=dict(ref_id="L", ref_type="load_case"),
            metadata=dict(location="midspan", basis=basis),
        ))
    return Output(dict(
        producer=dict(semantic_contract_id="openpipestress.result_semantics/0.3.0/" + contract),
        status=dict(mechanics="MECHANICS_SOLVED"), results=rows,
    ), "L")


class ThermalBasisTests(TestCase):
    def test_exact_nominal_selection_preserves_the_publication(self):
        for contract in ("pressure-3", "pressure-source-1"):
            result = thermal(contract, ("reduced_section", -4.), ("nominal_section", -3.))
            with binding.capture() as captured:
                self.assertEqual(g5_axial_stress(result, "AB", "midspan"), -3e6)
            self.assertEqual([r["id"] for r in captured], ["axial-nominal_section"])

    def test_only_the_historical_reader_uses_an_unlabelled_stress(self):
        replay = thermal("preview-physics-2", ("", -3.))
        self.assertEqual(g5_axial_stress(replay, "AB", "midspan"), -3e6)
        nominal = ("nominal_section", -3.)
        for result in (thermal("pressure-3", ("", -3.)), thermal("pressure-3", ("reduced_section", -3.)),
                       thermal("pressure-3", nominal, nominal), thermal("preview-physics-2", nominal)):
            with self.assertRaises(ValueError):
                g5_axial_stress(result, "AB", "midspan")
