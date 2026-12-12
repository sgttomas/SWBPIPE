"""DEL-02-01 REQ-003. Exercise the provenance distinctions in section 11."""
import tempfile
import unittest
from pathlib import Path
from unittest.mock import patch

from product.reference import archive
from product.reference.capture import counts, groups, suites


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


class TestCensus(unittest.TestCase):
    """Synthetic documents keep the archive tests runnable without a checkout."""

    def test_package_counts_and_direct_entry_are_checked_separately(self):
        rows = [
            dict(Location="validation/references/a", CON02="carries", CON01="Counted at audit"),
            dict(Location="validation/references/t4_i6", CON02="carries", CON01="direct-kernel:"),
        ]
        groups = {"G1": {"x": 2}, "bound": {"x": 2}, "runner refusal": {"y": 1}}
        direct = {"none": {"z": 3}}
        observed = {"a": groups, "t4_i6": direct}
        for row, inputs in zip(rows, (groups, direct)):
            row.update(counts.current_counts(inputs))
        self.assertEqual(rows[0]["Bound"], "1/2")
        self.assertEqual(rows[0]["ValueRefusals"], "1")
        self.assertEqual(rows[1]["Undeclared"], "1/3")
        counts.check_packages(rows, observed)
        for i, key in ((0, "G1"), (0, "Bound"), (0, "ValueRefusals"), (1, "Undeclared")):
            altered = rows.copy()
            altered[i] = {**rows[i], key: "0"}
            with self.assertRaisesRegex(ValueError, key):
                counts.check_packages(altered, observed)
        uncounted = dict(Location="validation/benchmarks/direct", CON02="carries",
                         CON01="direct-kernel:", **dict.fromkeys(counts.COLUMNS, ""))
        counts.check_packages([*rows, uncounted], observed)
        for wrong in (rows[:1], rows + rows[:1], [rows[0], dict(rows[1], CON02="excluded")],
                      [*rows, dict(uncounted, Bound="0/0")]):
            with self.assertRaises(ValueError):
                counts.check_packages(wrong, observed)

    def test_reproduction_and_historical_targets_are_distinct(self):
        doc = """## 11. Requests
| Population | Original audit | Reproduction |
| --- | ---: | ---: |
| G1 | 0/0 | 1/2 |
| G2 | 0/0 | 0/0 |
| G3 | 0/0 | 0/0 |
| bound | 0/0 | 1/2 |
| G4 | 0/0 | 0/0 |
| none | 1/1 | 1/3 |
| expected only | 1/1 | 1/3 |
| dense only | 0 | 0 |
| declared control | 0 | 0 |
| undeclared control | 0 | 0 |
| before result | 0 | 1 |
| runner refusal | — | 1 |
| typed success undeclared | — | 1/2 |
| typed calls | — | 3 |
"""
        inputs = {k: {} for k in counts.COLUMNS.values()}
        inputs.update(G1={"x": 2}, bound={"x": 2}, none={"y": 3})
        inputs["before result"]["z"] = 0
        inputs["runner refusal"]["v"] = 1
        other = {"typed calls": 3, "typed success undeclared": (1, 2)}
        old = counts.global_counts(doc, inputs, other)
        self.assertEqual(old["none"], (1, 1))
        self.assertEqual(old["before result"], 0)
        for wrong in (doc.replace("bound | 0/0 | 1/2", "bound | 0/0 | 1/1"),
                      doc.replace("expected only | 1/1 | 1/3", "expected only | 1/1 | 1/4"),
                      doc.replace("typed calls | — | 3", "typed calls | — | 2"),
                      doc.replace("typed success undeclared | — | 1/2", "typed success undeclared | — | 1/3"),
                      doc.replace("typed calls | — | 3", "typed calls | 0 | 3"),
                      doc.replace("| G3 | 0/0 | 0/0 |\n", ""),
                      doc.replace("expected only | 1/1", "expected only | 2/1"),
                      doc.replace("before result | 0 | 1", "before result | 0 | 0"),
                      doc.replace("| G3 | 0/0 | 0/0 |", "| G2 | 0/0 | 0/0 |")):
            with self.assertRaises(ValueError):
                counts.global_counts(wrong, inputs, other)

    def test_shared_inputs_do_not_inflate_global_counts(self):
        groups = {"bound": {"x": 2}, "none": {"y": 4}, "G4": {"z": 1}}
        observed = {"a": groups, "b": groups, "all": groups}
        doc = ("The bound package sum is 2 requests (4 cases). "
               "The risk for the reproduced set outside CON-01 is 2 requests (5 cases).")
        counts.check_summaries(doc, observed)
        for wrong in (doc.replace("4 cases", "2 cases"), doc.replace("5 cases", "10 cases")):
            with self.assertRaises(ValueError):
                counts.check_summaries(wrong, observed)


if __name__ == "__main__":
    unittest.main()
