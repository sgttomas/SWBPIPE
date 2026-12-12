"""DEL-02-01 REQ-003. Exercise the provenance distinctions in section 11."""
import unittest
from unittest.mock import patch

from product.reference.capture import groups


def call(project, *, binary="", test="", declared=True, **fields):
    model = {"project": {"id": project}, "load_cases": [{"id": "A"}], **fields}
    if declared:
        model["pressure_contract"] = {"mode": "exact_pressure_v3"}
    return {"request": {"model": model, "materials": []}, "binary": binary,
            "test": test, "python": "", "mode": "SparseInteractive"}


class TestGroups(unittest.TestCase):
    def test_sizing_builder_has_two_provenances(self):
        event = call("project:hanger-sizing-test", binary="derived_solves",
                     test="derived_solves_reproduce_the_closed_form_references_r1_r2_r5")
        self.assertEqual(groups.classify(event), {"hanger_sizing": "G4"})
        event["test"] = "two_span_interior_reaction_is_the_hot_load_basis_and_the_stored_request_is_unchanged"
        self.assertEqual(groups.classify(event), {"hanger_sizing": "G3"})

    def test_preload_edits_and_pressure_free_twin(self):
        event = call("project:spring-preload", binary="directed_hanger")
        self.assertEqual(groups.classify(event), {"hanger_sizing": "G4"})
        del event["request"]["model"]["pressure_contract"]
        self.assertEqual(groups.classify(event), {"hanger_sizing": "none"})

    def test_kd5_shared_project_id(self):
        event = call("project:kd5-nl-u1s", supports=[{"family": "spring"}])
        self.assertEqual(groups.classify(event), {"kd5_nonlinear_preload": "G4"})
        event["request"]["model"]["supports"][0]["family"] = "variable_spring_hanger"
        self.assertEqual(groups.classify(event), {"kd5_nonlinear": "G4"})
        deleted = call("project:kd5-nl-u1s", binary="rt_a3_nonlinear_k1_twins", supports=[])
        self.assertEqual(groups.classify(deleted), {"kd5_nonlinear_preload": "G4"})

    def test_only_o13_comparisons_with_a_reference(self):
        for suffix in ("5", "8"):
            event = call("invented:t3-s11g:invented:o13:r1:" + suffix, declared=False)
            self.assertEqual(groups.classify(event), {"t4_o13": "none"})
        event = call("invented:t3-s11g:invented:o13:r1:utm4", declared=False)
        self.assertEqual(groups.classify(event), {})

    def test_complete_typed_input_and_single_case_setting(self):
        event = call("project:invented-rt-a3-s6-c1", load_cases=[{"id": "A"}, {"id": "B"}],
                     model_settings={"pressure_elongation": {"operating_load_cases": ["A"]}})
        whole = event["request"]
        first, second = groups._single_cases(whole)
        self.assertEqual(first["model"]["model_settings"], whole["model"]["model_settings"])
        self.assertNotIn("model_settings", second["model"])
        self.assertEqual(len(whole["model"]["load_cases"]), 2)
        with patch.object(groups, "_committed_keys", {groups.identity(first)}):
            event["request"] = first
            self.assertEqual(groups.classify(event), {"rt_a3_s6": "G1"})
            first["materials"].append({"id": "extra"})
            self.assertEqual(groups.classify(event), {"rt_a3_s6": "G2"})

    def test_python_reader_and_unrelated_controls(self):
        event = call("project:rt-a4-seam-no-ir-ce", binary="headless_preview_runner", test="main")
        event["python"] = "tests/test_rt_a4_exact_constant_effort_seam.py::test_case"
        self.assertEqual(groups.classify(event), {"rt_a4_combinations": "G3"})
        self.assertEqual(groups.classify(call("project:shared-dof-convention")), {})

    def test_incomplete_raw_control_has_no_carried_model(self):
        event = call("project:checks", binary="model_checks_runtime")
        event["request"] = {"model": {}}
        self.assertEqual(groups.classify(event), {})

    def test_two_case_mo_f_has_both_consumers(self):
        event = call("project:invented-t4-u5b-mo-f", binary="w16_exact_combinations",
                     load_cases=[{"id": "first"}, {"id": "case:second"}])
        with patch.object(groups, "_committed_keys", {groups.identity(event["request"])}):
            self.assertEqual(groups.classify(event), {"t4_u5b": "G1", "w16_exact_combinations": "G1"})

    def test_wind_suite_uses_multiple_model_sources(self):
        wind = "w16_timoshenko_partial_wind"
        self.assertEqual(groups.classify(call("project:w16t", binary=wind)), {wind: "G3"})
        self.assertEqual(groups.classify(call("project:u2-l-anch-ptw-k2", binary=wind)), {wind: "G2"})
        self.assertEqual(groups.classify(call("synthetic:physics-source:mixed", binary=wind)), {})

    def test_typed_refusal_control_keeps_its_source(self):
        # A non-finite factor is supplied by the Rust test after parsing.
        event = call("project:silent-zero", binary="w16_exact_combinations",
                     combinations=[{"terms": [{"factor": {"$binary64": "7ff0000000000000"}}]}])
        self.assertEqual(groups.classify(event), {"w16_exact_combinations": "G2"})


if __name__ == "__main__":
    unittest.main()
