"""Adverse controls for coverage, source identity, new results and exact preservation."""

from copy import deepcopy
import math
from pathlib import Path
from tempfile import TemporaryDirectory
import unittest
from unittest.mock import Mock

from product.reference.archive import encode, identity, inventory
from . import (DIRECT, EXACT, FLOAT, REFERENCE, REQUESTS, attempt, check_cancellation, check_component_weight, check_stop,
               component_weight, direct, models, reconcile, references, uniform)
from .judge import Reading, bits, judge
from .published import Published, local

ROOT = Path(__file__).resolve().parents[4]
ADDRESS = dict(reference="invented", request="beam", case="tip", mode="dense_scrutiny", entry="typed")


def example(actual, published=None):
    reading = Reading()
    reading.add("tip", "rad", 0, actual, source=published)
    return reading


class Trial(unittest.TestCase):
    def test_component_inventory_required_on_head_and_after_registration(self):
        all_sets = references(ROOT)
        self.assertEqual(all_sets, references(ROOT, base=True))
        with TemporaryDirectory() as folder:
            root = Path(folder)
            target = root / REFERENCE
            for name, package in all_sets.items():
                if name != "component_weight":
                    (target / name).mkdir(parents=True)
                    (target / name / "expected.json").write_bytes(encode(package))
            (target / "check.py").write_bytes((ROOT / REFERENCE / "check.py").read_bytes())
            for base in (False, True):
                with self.assertRaisesRegex(ValueError, "component weight"):
                    references(root, base=base)
            added = target / "component_weight" / "expected.json"
            added.parent.mkdir()
            data = all_sets["component_weight"]
            changed = deepcopy(data)
            key = "SCW-FIXED-EX-SEISMIC-Y"
            changed["cases"][key]["expected"]["motion.B.uy_m"] = 0
            for wrong in (all_sets["weight"], changed, dict(data, cases={})):
                added.write_bytes(encode(wrong))
                for base in (False, True):
                    with self.assertRaisesRegex(ValueError, "component weight"):
                        references(root, base=base)
            added.write_bytes(encode(data))
            self.assertEqual(references(root), all_sets)
            (target / "unexpected").mkdir()
            (target / "unexpected" / "expected.json").write_bytes(encode(data))
            with self.assertRaisesRegex(ValueError, "population"):
                references(root)

    def test_component_inputs_carry_no_corrosion_allowance_or_reference_results(self):
        data = references(ROOT)["component_weight"]
        trials = list(component_weight.inputs(data))
        self.assertEqual(identity(trials), component_weight.REQUESTS)
        self.assertEqual(len(trials), 16)
        self.assertEqual(sum(plan is not None for _, _, plan in trials), 4)
        for name, request, _ in trials:
            body = request["model"]
            self.assertNotIn("pressure_contract", body)
            self.assertEqual(len(body["supports"]), 1 if "-CANT-" in name else 2)
            for member in body["pipe_segments"]:
                section = member["section"]
                self.assertNotIn("corrosion_allowance", section)
                self.assertEqual(section["mechanical_wall"], "nominal")
                self.assertEqual(section["mill_tolerance"], dict(value=.0015, unit="m"))
            data["cases"][name]["expected"].clear()
        self.assertEqual(list(component_weight.inputs(data)), trials)
        data["model"]["mechanical_wall"] = "unmarked"
        with self.assertRaisesRegex(ValueError, "changed component weight requests"):
            list(component_weight.requests(Mock(), data))

    def test_component_weight_reader_rejects_stale_case_and_missing_action(self):
        data = references(ROOT)["component_weight"]
        key = "SCW-CANT-EX-SEISMIC-Y"
        row = dict(id="one", kind="global_nodal_displacement_y", entity_ref="B",
                   basis_ref=dict(ref_type="load_case", ref_id=key), unit="mm", value=1)
        env = dict(status=dict(mechanics="MECHANICS_SOLVED"), results=[row])
        with self.assertRaisesRegex(ValueError, "no results"):
            component_weight.readings(data, "SCW-FIXED-EX-SEISMIC-Y", env)
        with self.assertRaisesRegex(KeyError, "element-global-end:AB"):
            component_weight.readings(data, key, env)

    def test_component_comparison_rejects_a_dropped_entry_or_unchanged_miss(self):
        mode = "sparse_interactive"
        counts = {"component_weight/value": 1440, "component_weight/typed": 1440}
        report = dict(measurements=counts, misses=[])
        check_component_weight(report, mode)
        for entry in counts:
            with self.assertRaisesRegex(ValueError, "incomplete component weight"):
                check_component_weight(dict(report, measurements={entry: 1440}), mode)
        report["misses"].append(dict(reference="engineering/component_weight", met=False))
        with self.assertRaisesRegex(ValueError, "failed component weight"):
            check_component_weight(report, mode)

    def test_the_original_skew_control_has_a_physical_response_as_well_as_a_warning(self):
        body = next(item["request"] for item in inventory() if item["id"] == uniform.SKEW)
        targets = uniform.skew_targets(body)
        self.assertEqual(len(targets), 10)
        self.assertAlmostEqual(targets["result:disp:N0:rx"][1], 0.0048/144, places=18)
        observed = {"results": [dict(id=key, unit="mm" if unit == "m" else unit,
                                     value=value * (1000 if unit == "m" else 1),
                                     basis_ref=dict(ref_id="case", ref_type="load_case"))
                                for key, (unit, value) in targets.items()]}
        self.assertLess(uniform.movements(body, observed), 1)
        # Why: A spurious force of 2^-26 N over the two-metre lever arm changes the root rotation.
        next(r for r in observed["results"] if r["id"] == "result:disp:N0:rx")["value"] += 2**-25 / 144
        with self.assertRaisesRegex(ValueError, "cantilever movement"):
            uniform.movements(body, observed)

    def test_the_large_moment_scale_cannot_hide_a_corrupted_ledger(self):
        data = references(ROOT)["cancellation"]["cases"]["joint.+1"]
        reading = object.__new__(Published)
        reading.group = Reading()
        for net in (0.0, 6.66e64):
            with self.assertRaisesRegex(ValueError, "ledger"):
                reading.cancellation(data, dict(terms=[1e80, 1, -1e80], net=net))
            wrong = Reading()
            wrong.add("B.Mz_Nm", "N*m", 1, net)
            wrong.add("A.Rz_Nm", "N*m", -1e80, -1e80)
            sample = {("cancellation", "joint.+1/order", "typed"): ("joint.+1", wrong, 2)}
            with self.assertRaisesRegex(ValueError, "signed ledger residual"):
                reconcile((sample, {}), (sample, {}), "dense_scrutiny")

    def test_both_signs_need_the_residual_even_if_the_error_was_inherited(self):
        cases = references(ROOT)["cancellation"]["cases"]
        counts = {"cancellation/typed": 88}
        for name, case in cases.items():
            address = dict(ADDRESS, reference="engineering/cancellation", case=name)
            target = case["expected"]["B.rz_rad"]
            self.assertNotEqual(target, 0)

            def reading(value):
                r = Reading()
                r.add("B.rz_rad", "rad", target, value)
                return r

            for lost in (0.0, -target):
                old = reading(lost)
                failed = judge(address, old, old, 1)
                with self.assertRaisesRegex(ValueError, "failed cancellation"):
                    check_cancellation(dict(measurements=counts, misses=failed), address["mode"])
                passed = judge(address, old, reading(target), 1)
                check_cancellation(dict(measurements=counts, misses=passed), address["mode"])
                with self.assertRaisesRegex(ValueError, "incomplete"):
                    check_cancellation(dict(measurements={"cancellation/typed": 87}, misses=passed), address["mode"])

    def test_inventory_binds_orders_sources_and_primitive_count(self):
        data = references(ROOT)
        trials = [*models.requests(data), *models.support_requests(data)]
        self.assertEqual(len(trials), 37)
        self.assertEqual(identity([trials, list(models.hanger_requests(data, None))]), REQUESTS)
        jobs = direct.inputs(data, trials, None)
        self.assertEqual(identity(jobs), DIRECT)
        for sign in ("+1", "-1"):
            for family in ("joint", "tip"):
                ordered, reordered = [jobs[f"{family}.{sign}/{order}"]["cancellation"]
                                      for order in ("order", "cancelling_first")]
                self.assertCountEqual(ordered, reordered)
                self.assertNotEqual(ordered, reordered)
                self.assertEqual(len({t["id"] for t in ordered}), 7 if family == "joint" else 3)
                if family == "joint":
                    self.assertEqual([t.get("pipe") for t in ordered], ["BC"]*3 + [None] + ["AB"]*3)
                    self.assertEqual(ordered[3]["v"], int(sign))
                    self.assertEqual([t["q"] for t in ordered if "pipe" in t], [1e80]*6)
        changed = deepcopy(trials)
        changed[0][2]["model"]["load_cases"][0]["primitive_loads"].pop()
        self.assertNotEqual(identity(changed), identity(trials))

    def test_expected_answers_cannot_supply_actions(self):
        data = references(ROOT)
        trials = list(models.requests(data))
        data["cancellation"]["cases"]["joint.+1"]["expected"]["B.rz_rad"] = 42
        data["balance"]["cases"]["offset"]["support_A"]["F_N"][0] += 10
        data["sizing"]["schedules"]["vertical"]["rigid_W"]["H_force_N"] = 42
        self.assertEqual(trials, list(models.requests(data)))
        self.assertEqual(direct.inputs(data, trials, 123)["installed/O"]["cold"], 123)

    def test_signed_zero_and_unchanged_si_cannot_hide_changed_source(self):
        old = example(1.0, [dict(id="term", unit="mm", bits=bits(-0.0))])
        self.assertFalse(judge(ADDRESS, old, deepcopy(old), 1)[0]["met"])
        for key, value in (("bits", bits(0.0)), ("unit", "m"), ("id", "other")):
            new = deepcopy(old)
            new.original["tip"][0][key] = value
            with self.assertRaisesRegex(ValueError, "changed inherited miss"):
                judge(ADDRESS, old, new, 1)

    def test_a_smaller_miss_is_still_a_change(self):
        prior = example(1.0)
        for value in (math.nextafter(1.0, 0.0), math.nextafter(1.0, 2.0)):
            with self.assertRaisesRegex(ValueError, "changed inherited miss"):
                judge(ADDRESS, prior, example(value), 1)
        self.assertTrue(judge(ADDRESS, prior, example(0.0), 1)[0]["met"])
        with self.assertRaisesRegex(ValueError, "new miss"):
            judge(ADDRESS, example(0.0), prior, 1)
        with self.assertRaisesRegex(ValueError, "newly available"):
            judge(ADDRESS, None, prior, 1)

    def test_missing_changed_and_perturbed_expectations(self):
        observed = example(0.0)
        with self.assertRaisesRegex(ValueError, "missing results"):
            judge(ADDRESS, observed, Reading(), 1)
        changed = deepcopy(observed)
        changed.expected["tip"]["value"] = 1
        with self.assertRaisesRegex(ValueError, "changed expectation"):
            judge(ADDRESS, observed, changed, 1)
        with self.assertRaisesRegex(ValueError, "newly available"):
            judge(ADDRESS, None, changed, 1)
        with self.assertRaisesRegex(ValueError, "duplicate"):
            observed.add("tip", "rad", 0.0, 0.0)

    def test_lost_case_despite_surviving_companion(self):
        groups = {("contact", k, "value"): ("tip", example(0.0), 1) for k in ("parallel", "skew")}
        candidate = groups.copy()
        candidate.pop(("contact", "parallel", "value"))
        with self.assertRaisesRegex(ValueError, "lost engineering solve"):
            reconcile((groups, {}), (candidate, {}), "sparse_interactive")

    def test_wrong_state_or_publication_identity_fails(self):
        env = dict(status={"mechanics": "MECHANICS_SOLVED"}, results=[
            dict(id="s", entity_ref="shoe", basis_ref=dict(ref_id="tip", ref_type="load_case"),
                 kind="nonlinear_support_active_set_state_code", value=1, unit="code",
                 metadata=dict(basis="final_state=active"))])
        trial = Published(env, "tip").group
        trial.add("tip", "rad", 0, 0)
        with self.assertRaisesRegex(ValueError, "No reading admits"):
            judge(ADDRESS, example(0.0), trial, 1)
        with self.assertRaisesRegex(ValueError, "entity or unit"):
            Published(env, "tip").at("s", "wrong", "code")
        with self.assertRaisesRegex(ValueError, "no results"):
            Published(env, "unrelated")

    def test_named_refusals_require_evidence_and_an_appropriate_stage(self):
        check_stop("contact", "skew", "value", False, [(EXACT, ("stop",))])
        with self.assertRaisesRegex(ValueError, "unexpected refusal"):
            check_stop("contact", "skew", "value", True, [(EXACT, ("stop",))])
        with self.assertRaisesRegex(ValueError, "unexpected refusal"):
            check_stop("cancellation", "joint.+1/order", "typed", True, [(FLOAT, ())])
        tool = Mock()
        tool.invoke.return_value = encode([{"Ok": [[], []]}, {"Err": FLOAT}])
        with self.assertRaisesRegex(ValueError, "mismatched number admission"):
            attempt(tool, {}, "dense_scrutiny", "value")
        stop = dict(code=EXACT, severity="blocking", affected_refs=["stop"])
        request = dict(model=dict(schema_version="0.9.0"))
        for producer, accepted in (("pressure-3", True), ("preview-physics-2", False)):
            tool.invoke.return_value = encode(dict(
                status=dict(mechanics="MODEL_INCOMPLETE"), results=[], diagnostics=[stop],
                producer=dict(semantic_contract_id="openpipestress.result_semantics/0.3.0/" + producer)))
            if accepted:
                self.assertEqual(attempt(tool, request, "dense_scrutiny", "typed"), (None, [(EXACT, ("stop",))]))
            else:
                with self.assertRaisesRegex(ValueError, "not the product's"):
                    attempt(tool, request, "dense_scrutiny", "typed")

    def test_signed_up_reverses_the_transverse_frame(self):
        vector = [1, 2, 3]
        self.assertEqual(local(vector, [0, -1, 0], [0, 1, 0]), [-2, 1, 3])
        positive = local(vector, [2, 3, 6], [0, 1, 0])
        negative = local(vector, [2, 3, 6], [0, -1, 0])
        self.assertEqual(negative, [positive[0], -positive[1], -positive[2]])

    def test_combination_scale_and_direct_operand_population(self):
        data = references(ROOT)
        sums = dict(direct.operands(data["combinations"]))
        self.assertEqual(len(sums), 90)
        self.assertEqual(len(sums["large/cancelling"]["operands"]), 3)
        key = "large/adjacent"
        case = dict(ADDRESS, request=key, combination=True)
        target = data["combinations"]["large"]["adjacent"]["algebraic_Fx_N"]
        missed = Reading()
        missed.add("Fx", "N", target, 0, origin="supplied_cases")
        with self.assertRaisesRegex(ValueError, "newly available"):
            judge(case, None, missed, 1)

    def test_location_criterion_is_separate_from_stress_allowance(self):
        band = references(ROOT)["stress"]["peak_band_m"]
        rows = Reading()
        rows.add("peak", "m", 1.0, 1.0 + band/2, band=band)
        self.assertEqual(judge(ADDRESS, None, rows, 1), [])
        rows.actual["peak"]["value"] = 1.0 + 2*band
        with self.assertRaisesRegex(ValueError, "newly available"):
            judge(ADDRESS, None, rows, 1)

    def test_each_exposure_uses_its_own_signed_elevation(self):
        from .loading import wind_inputs
        data = references(ROOT)
        pressures = dict(wind_inputs(data))
        profile = data["wind"]["model"]["pressure_Pa_by_elevation_m"]
        for case, sign in (("+Y", 1), ("-Y", -1)):
            for member, y in (("AB", 1), ("CD", 4)):
                self.assertEqual(pressures[f"wind/{case}/{member}"]["pressure"], profile[str(y*sign)])
