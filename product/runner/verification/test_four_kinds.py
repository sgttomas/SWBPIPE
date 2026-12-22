"""Adverse controls for the restored input comparisons."""
from pathlib import Path
import subprocess
from tempfile import TemporaryDirectory
import unittest
from unittest.mock import patch

from product.reference.archive import encode
from . import four_entries, four_kinds, route_history
from .expected import live
from .expected.combination import check, difference
from .expected.current import PackageControls


def envelope():
    return dict(status=dict(mechanics="MECHANICS_SOLVED"),
                producer=dict(semantic_contract_id="openpipestress.result_semantics/0.3.0/pressure-3"),
                contract_evidence=dict(exact_cases=[dict(load_case_id=k) for k in ("S", "O")]),
                results=[dict(id=k, basis_ref=dict(ref_type="load_case", ref_id=k)) for k in ("S", "O")])


class FourKinds(unittest.TestCase):
    def test_one_byte_loss_or_omission_names_the_model(self):
        raw = encode(envelope())
        four_entries.verify_bytes("request", raw, raw)
        for broken in (raw[:-1], None, raw.replace(b"SOLVED", b"FAILED")):
            with self.assertRaisesRegex(ValueError, "request"):
                four_entries.verify_bytes("request", raw, broken)

    def test_exact_evidence_and_standalone_admission_are_both_required(self):
        check = dict(formation=[], generation=[], solve=[])
        trial = dict(cases=["S", "O"])
        four_entries.require_cases("request", trial, check, envelope())
        for stage in check:
            with self.assertRaisesRegex(ValueError, "request"):
                four_entries.require_cases("request", trial, dict(check, **{stage: ["veto"]}), envelope())
        for fault in ("result", "evidence", "producer"):
            env = envelope()
            if fault == "result":
                env["results"].pop()
            elif fault == "evidence":
                env["contract_evidence"]["exact_cases"].pop()
            else:
                env["producer"]["semantic_contract_id"] = "preview"
            with self.assertRaisesRegex(ValueError, "request"):
                four_entries.require_cases("request", trial, check, env)

    def test_overlap_is_present_under_both_callers_and_each_kind(self):
        rows = dict(shared=dict(cases=["a", "b"], kinds=["skew", "condition", "difference"], packages=["p", "q"]))
        expected = dict(skew=[1, 2], condition=[1, 2], difference=[1, 2])
        self.assertEqual(four_entries.coverage(rows), dict(p=expected, q=expected))

    def test_prescribed_predicates_and_joint_states_are_not_a_numerical_measurement(self):
        trials = {k: dict(modes=dict(sparse_interactive={})) for k in ("zero", "state", "prescribed")}
        state = dict(request="state", current_count=0, expected_values=0,
                     states={"stop": "active"}, retained_criteria={})
        prescribed = dict(state, request="prescribed", expected_values=1, retained_criteria={"without_solve": 1})
        no_value = four_kinds.readings(trials, dict(cases=[state, prescribed], details={}))
        self.assertEqual(no_value, ["zero", "state"])
        self.assertTrue(trials["state"]["state_only"])
        self.assertFalse(trials["zero"]["state_only"])
        self.assertEqual(trials["prescribed"]["retained"], 1)

    def test_signed_closing_gap_ignores_product_combination_and_detects_reversal(self):
        reference, = (r for r in check.reference(check.OP)["v1"] if r["name"] == "closing")
        env = envelope()
        env["results"] = []
        for key, example in (("O", "operating"), ("S", "sustained")):
            data = reference[example]
            for entity, kind, component, location, unit, value in (
                ("node:b", "global_nodal_displacement_x", "ux", "node", "m", data["u"]),
                ("pipe:a-b", "element_global_end_force_v1", "Fx", "end_j", "N", data["N"]),
                ("pipe:a-b", "element_local_axial_force", "axial", "end_j", "N", data["N"]),
                ("support:gap", "support_reaction_component_v2", "Fx", "node", "N", data["stop_fx"]),
            ):
                env["results"].append(dict(id=key + kind, entity_ref=entity, kind=kind, unit=unit,
                                           value=float.fromhex(value), basis_ref=dict(ref_type="load_case", ref_id=key),
                                           metadata=dict(location=location, component=component)))
        env["results"].append(dict(basis_ref=dict(ref_type="combination", ref_id="C"), value=-999))
        for left, right in (("O", "S"), ("S", "O")):
            combo = dict(id="C", minuend_id=left, subtrahend_id=right)
            run = check.Run()
            report = PackageControls({check.OP})
            with patch.object(live, "builds", [None]), patch.object(live, "report", report, create=True):
                run.check(check.OP, "request", "C", check.bar_rows(reference["difference"]), {},
                          [difference.Difference(env, combo)], combination=True)
            self.assertEqual(bool(run.failures), left == "S")
            if left == "O":
                self.assertIn(check.OP, report.exercised)
            else:
                self.assertEqual(len(report.misses), 3)
                self.assertTrue(all(len(m["publication"]) == 2 for m in report.misses))
        env["results"].pop(0)
        with self.assertRaisesRegex(ValueError, "incomplete case result"):
            difference.Difference(env, combo)

    def test_disconnected_copy_does_not_inherit_the_old_rename(self):
        with TemporaryDirectory() as folder:
            root = Path(folder)
            def git(*args):
                return subprocess.check_output(["git", "-c", "user.name=Test", "-c", "user.email=test@example.invalid",
                                                "-c", "commit.gpgsign=false", *args], cwd=root).decode().strip()
            git("init", "-q")
            (root / "old").write_text("earlier")
            git("add", "old")
            git("commit", "-qm", "original")
            original = git("rev-parse", "HEAD:old")
            with patch.object(route_history, "BASELINE", git("rev-parse", "HEAD")):
                git("mv", "old", "new")
                git("commit", "-qm", "move")
                route_history.follow(root, "HEAD", "old", "new", "new", original)
                git("rm", "-q", "new")
                git("commit", "-qm", "disconnected")
                (root / "new").write_text("earlier")
                git("add", "new")
                git("commit", "-qm", "copy")
                with self.assertRaisesRegex(ValueError, "history"):
                    route_history.follow(root, "HEAD", "old", "new", "new", original)
