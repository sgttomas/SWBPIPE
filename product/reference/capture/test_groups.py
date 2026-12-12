"""DEL-02-01 REQ-003. Exercise the provenance distinctions in section 11."""
import tempfile
import unittest
from pathlib import Path
from unittest.mock import patch

from product.reference import archive
from product.reference.capture import groups, suites


def call(project, *, binary="", test="", declared=True, **fields):
    model = {"project": {"id": project}, "load_cases": [{"id": "A"}], **fields}
    if declared:
        model["pressure_contract"] = {"mode": "exact_pressure_v3"}
    return {"request": {"model": model, "materials": []}, "binary": binary,
            "test": test, "python": "", "mode": "SparseInteractive"}


class TestGroups(unittest.TestCase):
    def test_renamed_reference_models_follow_their_builders(self):
        joint = call("project:invented-issue-441-combined-connector", binary="combined_connector_export",
                     load_cases=[{"id": "load:U5A"}, {"id": "case:twice"}])
        self.assertEqual(groups.classify(joint), {"t4_u5a": "G2"})
        arc = call("project:w11-arc-connector", binary="exact_route_limitations")
        self.assertEqual(groups.classify(arc), {"t4_i7": "G2"})

    def test_b1_reference_is_separate_from_the_tangency_control(self):
        for mode in ("DenseScrutiny", "SparseInteractive"):
            for k in (2, 4):
                modifiers = {"flexibility_factor_user_value": {"value": k}, "sif_user_value": {"value": 1.3}}
                event = call("project:t0r", binary="preview_physics_runtime", declared=False,
                             test=groups.B1_ARC, components=[{"modifiers": modifiers}])
                event["mode"] = mode
                self.assertEqual(groups.classify(event), {"t4_u4a": "none"})
        control = call("project:t0r", binary="preview_physics_runtime", declared=False, test=groups.B1_ARC,
                       components=[{"modifiers": {"flexibility_factor_user_value": {"value": 2}}}],
                       pipe_segments=[{}, {"y_reference": {"x": 0, "y": 0, "z": 1}}])
        self.assertEqual(groups.classify(control), {})
        self.assertIn("TANGENCY", groups.disposition(control))

    def test_unclassified_source_requires_both_suite_and_model(self):
        witness = call("project:invented-connector-combinations", binary="exact_route_limitations")
        self.assertIn("Report export", groups.disposition(witness))
        for unknown in [call("project:invented-connector-combinations", binary="unknown"),
                        call("project:unknown", binary="exact_route_limitations")]:
            with self.assertRaisesRegex(ValueError, "Unresolved solve source"):
                groups.disposition(unknown)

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

    def test_discovery_detects_missing_consumers_independently_of_selection(self):
        with tempfile.TemporaryDirectory() as directory:
            checkout = Path(directory)
            crate = "core/product_physics"
            folder = checkout / crate / "tests"
            folder.mkdir(parents=True)
            joint = folder / "combined_connector_export.rs"
            joint.write_text('include_str!("../../../validation/references/t4_u5a/requests/J3-3.request.json")')
            arc = folder / "preview_physics_runtime.rs"
            arc.write_text(f'fn {groups.B1_ARC}() {{ include_str!("../../../validation/references/t4_u4a/oracle.json") }}')
            packages = {"validation/references/t4_u5a", "validation/references/t4_u4a"}
            suites.check_consumers(checkout, packages)
            with patch.dict(suites.TARGETS, {crate: []}):
                with self.assertRaisesRegex(ValueError, joint.stem):
                    suites.check_consumers(checkout, packages)
            with patch.dict(suites.FILTERED, {}, clear=True):
                with self.assertRaisesRegex(ValueError, arc.stem):
                    suites.check_consumers(checkout, packages)
            (folder / "other_consumer.rs").write_text('include_str!("fixtures/s11f/rf_cancel_cases.json")')
            with self.assertRaisesRegex(ValueError, "other_consumer"):
                suites.check_consumers(checkout, packages)

    def test_five_i6_elbows_reached_the_request_entry(self):
        expected = {
            "5a23e514f42b9fe92e465e77c134a1a9ea2c0f0e723c9acde399755e34bedb17",
            "0cfeab7e93b30cf4c879fd01f522075e7e4e341f3dda97df056da7323e24b223",
            "1826c9e27ec96cd2d8d5f38a7ce7b3451507893dc2de70784f77e84d788bc908",
            "8d3a6fbec82335b2f5b8821e0bda932ca3cdb2391e2b594daeca37f34bf82f3a",
            "4e21d6be4d42da94015e8be42efd078a0eeabd16067aca285f9a027890b3f838",
        }
        rows = [item for item in archive.inventory() if "t4_i6" in item["packages"]]
        self.assertEqual(len(rows), 5)
        self.assertEqual({archive.identity(row["request"]) for row in rows}, expected)
        for row in rows:
            self.assertEqual(row["group"], "none")
            self.assertNotIn("pressure_contract", row["request"]["model"])

    def test_rf_cancellation_and_its_arc_consumer(self):
        cancel = call("invented:t3-s11f:RF-CANCEL-UDL-W1e8", declared=False)
        self.assertEqual(groups.classify(cancel), {"t3_r1": "none"})
        arc = call("invented:o13:p1", declared=False)
        self.assertEqual(groups.classify(arc), {"t4_o13": "none", "t3_r1": "none"})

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
