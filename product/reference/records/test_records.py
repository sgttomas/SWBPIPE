"""DEL-02-01 AC-007. Exercise a synthetic runner reply without the earlier build."""

import json
import math
from itertools import product
import unittest

from product.reference.records import extract


def row(key, kind, unit, value, *, case="L1", entity="s:1"):
    return {
        "id": key, "kind": kind, "unit": unit, "value": value, "entity_ref": entity,
        "basis_ref": {"ref_type": "load_case", "ref_id": case},
        "metadata": {"component": "Fx", "location": "node", "coordinate_system": "global"},
    }


def diagnostic(case, estimate, statement):
    return {
        "id": f"diagnostic:numerical-integrity:{case}",
        "code": "NUMERICAL_INTEGRITY_CHECKS_PASSED",
        "message": (
            f"Load case {case}: StructuralReport {{ quality: Passed, "
            f"reciprocal_condition_estimate: {estimate}, residual_rows: [] }} "
            f"No engineering qualification is claimed. {statement}"
        ),
    }


class Records(unittest.TestCase):
    def setUp(self):
        self.model = {
            "load_cases": [{"id": "L1"}, {"id": "L2"}],
            "supports": [{"id": "s:1", "nonlinear": {"behavior": "friction"}}, {"id": "wall"}],
        }
        self.reports = [diagnostic("L2", "4.25e-11", "second"), diagnostic("L1", "0.4", "first")]
        self.evidence = [{"load_case_id": "L2"}, {"load_case_id": "L1"}]
        self.rows = [
            row("f", "support_reaction_component_v2", "N", -1.25),
            row("state1", "nonlinear_support_active_set_state_code", "state_code", 2),
            row("state2", "nonlinear_support_active_set_state_code", "state_code", 3, case="L2"),
            row("x", "global_nodal_displacement_x", "mm", 1.5000000000000002, case="L2"),
        ]
        self.envelope = {
            "producer": {"semantic_contract_id": "openpipestress.result_semantics/0.3.0/pressure-3"},
            "status": {"mechanics": "MECHANICS_SOLVED"},
            "contract_evidence": {"exact_cases": self.evidence},
            "diagnostics": self.reports, "results": self.rows,
        }

    def records(self):
        return extract("request", {"model": self.model}, {"payload": {"mechanics_envelope": self.envelope}})

    def test_matches_by_case_and_preserves_precision(self):
        first, second = self.records()
        self.assertEqual([first["case"], second["case"]], ["L1", "L2"])
        self.assertEqual([first["states"], second["states"]], [{"s:1": "sticking"}, {"s:1": "sliding"}])
        self.assertEqual([first["rcond"], second["rcond"]], [0.4, 4.25e-11])
        self.assertTrue(first["path"]["statement"].endswith("first"))
        self.assertTrue(second["path"]["statement"].endswith("second"))
        self.assertEqual(first["values"][0]["value"], -1.25)
        self.assertEqual(second["values"][0]["raw"], 1.5000000000000002)
        self.assertEqual(second["values"][0]["value"], 1.5000000000000002 / 1000)

    def test_a_short_gap_warning_gives_the_same_figures_as_the_whole_report(self):
        whole = self.records()
        # Why: A person may choose any name, the reader's own labels and the short text included.
        names = ("N1", "reciprocal_condition_estimate: 1e-10,", "StructuralReport { quality: Sensitive,",
                 "Structural solve quality: Sensitive.", "Reciprocal condition estimate: 1e-10,")
        for case, node in product(names, repeat=2):
            for report, estimate in zip(self.reports, ("4.25e-11", "0.4"), strict=True):
                report["code"] = "NUMERICAL_INTEGRITY_RECOVERY_BASIS_UNQUALIFIED"
                report["message"] = (
                    f"Load case {case} has a gap support. Use the results of this case for inspection only. "
                    f"Structural solve quality: Passed. Reciprocal condition estimate: {estimate}, sensitive below 1.49e-8. "
                    f"Equation nearest its allowance: residual ratio 4.00e-15 of 1.00e-13 allowed, at {node}:UY. Refinement steps: 0.")
            with self.subTest(case=case, node=node):
                for one, other in zip(whole, self.records(), strict=True):
                    self.assertEqual((one["rcond"], one["path"]["quality"]), (other["rcond"], other["path"]["quality"]))
                self.assertEqual(other["path"]["statement"],
                                 f"Load case {case} has a gap support. Use the results of this case for inspection only.")
        stated = self.reports[0]["message"]
        for part in ("Structural solve quality: Passed. ", "Use the results of this case for inspection only. "):
            self.reports[0]["message"] = stated.replace(part, "")
            with self.subTest(missing=part), self.assertRaises(ValueError):
                self.records()

    def test_units_distinguish_support_loads_and_movements(self):
        self.rows.extend([
            row("moment", "support_reaction_component_v2", "N*m", -3),
            row("displacement", "nonlinear_support_final_relative_displacement", "mm", 5),
            row("rotation", "nonlinear_support_final_relative_displacement", "rad", 0.25),
            row("input", "nonlinear_support_friction_normal_reaction_input", "N", 100000),
            row("derived", "nonlinear_support_friction_normal_reaction_derived", "N", 10),
            row("residual", "nonlinear_support_free_dof_work_residual", "N*m", 9),
            {"kind": "spring_hanger_user_input_review", "unit": "N", "value": 15},
            {"kind": "support_reaction_component_v2", "unit": "N", "value": 29,
             "basis_ref": {"ref_type": "combination", "ref_id": "L1"}},
        ])
        self.assertEqual(
            [(v["kind"], v["value"], v["required"]) for v in self.records()[0]["values"]],
            [("force", -1.25, True), ("moment", -3, True), ("displacement", .005, True),
             ("rotation", .25, True), ("force", 10, True)],
        )

    def test_section_identity_and_governing_station(self):
        stress = row("a", "element_local_torsional_shear_stress", "MPa", -1.5, entity="pipe")
        stress["metadata"] = {"component": "torsion", "location": "end_i",
                              "coordinate_system": "element_local", "basis": "wire; section_basis=nominal_section"}
        maximum = row("b", "pipe_elastic_normal_stress_maximum_v2", "Pa", 78, entity="pipe")
        maximum["metadata"] = {"component": "maximum_absolute_normal_stress", "location": "governing_station",
                               "coordinate_system": "pipe_section", "basis": "wire; section_basis=reduced_section"}
        self.rows.extend([stress, maximum])
        self.evidence[1]["pipe_stress_extrema"] = [
            {"pipe_id": "pipe", "result_id": "b", "section_basis": "reduced_section", "station_fraction": 0.625},
        ]
        _, a, b = self.records()[0]["values"]
        self.assertEqual(json.loads(a["id"]), [stress["kind"], "MPa", "pipe", "end_i",
                                               "torsion", "element_local", "nominal_section", "a"])
        self.assertEqual((a["raw"], a["value"], b["value"], b["station_fraction"]), (-1.5, -1_500_000, 78, .625))
        self.evidence[1]["pipe_stress_extrema"][0]["section_basis"] = "nominal_section"
        with self.assertRaises(ValueError):
            self.records()

    def test_refuse_missing_case_even_if_its_results_and_diagnostic_disappear_together(self):
        self.evidence.pop(0)
        self.reports.pop(0)
        del self.rows[2:]
        with self.assertRaises(ValueError):
            self.records()

    def test_same_code_different_publications_and_mode(self):
        for i, route in enumerate(("represented-exact-ratio", "ordinary binary64")):
            self.reports[i]["message"] = route + " " + self.reports[i]["message"]
            self.reports[i]["code"] = "NUMERICAL_INTEGRITY_RECOVERY_BASIS_UNQUALIFIED"
        mode = row("mode", "linear_solver_mode_basis", "mode_code", 1)
        mode["metadata"]["basis"] = "solver_mode=sparse_interactive;"
        self.rows.append(mode)
        first, second = self.records()
        self.assertIn("ordinary binary64", first["path"]["statement"])
        self.assertIn("represented-exact-ratio", second["path"]["statement"])
        self.assertEqual(first["path"]["mode"], mode["metadata"]["basis"])
        mode["metadata"]["basis"] = "solver_mode=dense_scrutiny;"
        with self.assertRaises(ValueError):
            self.records()

    def test_refuse_incomplete_or_ambiguous_evidence(self):
        for mutation in [
            lambda: self.reports.pop(),
            lambda: self.reports.append(self.reports[0]),
            lambda: self.reports[0].update(message="missing"),
            lambda: self.rows.pop(2),
            lambda: self.rows[2].update(value=9),
            lambda: self.rows.append(self.rows[0]),
            lambda: self.rows[0].update(kind="new_reaction"),
            lambda: self.rows[0].update(unit="Pa"),
            lambda: self.rows[0].update(value=math.inf),
            lambda: self.envelope["status"].update(mechanics="MODEL_INCOMPLETE"),
            lambda: self.envelope["producer"].update(semantic_contract_id="pressure-free"),
        ]:
            with self.subTest(line=mutation.__code__.co_firstlineno):
                self.setUp()
                mutation()
                with self.assertRaises(ValueError):
                    self.records()
