"""A measurement must expose a missing answer and support-state changes."""
from copy import deepcopy
import unittest

from product.reference.archive import identity
from product.reference.comparison import compare_expected
from . import measurement
from .measurement_readers import Arc, Reducer, MAXIMUM
from .expected.current import CurrentReport
from .expected.report import Report
from .expected import accounting, deferred, hanger


def reply(value=1.0, state=1.0, quality="checks_passed"):
    support = dict(id="s", kind="nonlinear_support_active_set_state_code", value=state, unit="state_code", entity_ref="rest",
                   basis_ref=dict(ref_type="load_case", ref_id="C"))
    row = dict(id="r", kind="force", value=value, unit="N")
    return dict(Ok=dict(status=dict(mechanics="MECHANICS_SOLVED"), results=[row, support], diagnostics=[dict(code=quality)],
                        numerical_quality=dict(status=quality)))


class Measurement(unittest.TestCase):
    def test_only_the_named_withholding_can_account_for_the_three_held_targets(self):
        source, key, case = deferred.HELD
        env = reply()["Ok"]
        finding = dict(code=deferred.WITHHELD, affected_refs=[case], severity="warning")
        env["diagnostics"] = [finding]
        seen = hanger.withholding(env)
        for change in (dict(diagnostics=[]), dict(diagnostics=[finding, finding]),
                       dict(diagnostics=[dict(finding, affected_refs=["other"])]),
                       dict(diagnostics=[dict(finding, severity="blocking")]),
                       dict(contract_evidence=dict(held_status_derivation=[{}])),
                       dict(contract_evidence=dict(held_status_derivation=[])),
                       dict(results=[dict(id="result:held:replacement")]),
                       dict(results=[dict(basis_ref=dict(ref_type="combination", ref_id="other"))]),
                       dict(results=[dict(basis_ref=dict(ref_id=case))])):
            with self.assertRaises(ValueError):
                hanger.withholding(dict(env, **change))
        expected = deferred.held_targets()
        original = dict(reference=source, request=key, case=case, entry="hanger", combination=True,
                        obligation=accounting.obligation(dict(values=expected)))
        self.assertEqual(original["obligation"], "e76737f2ff6bba511d592fff781f8827b7d0c9a7be7d0991e4b940e2291d3a7a")
        self.assertEqual(identity(expected), "c35a3870ef271c938392ed3c5ab529dda6f4c9a9bdaf1527d2335c643d22e0dd")
        census = accounting.population([original], [])
        for report, observations in ((CurrentReport(), [seen]), (Report(), [seen, seen])):
            report.absent(source, key, case, expected, *observations)
            row, = report.unpublished
            self.assertEqual(report.result()["input_census"], census)
            self.assertFalse(report.cases or report.counts)
            for cases, absent in (([], []), ([], [row, row]), ([original], [row])):
                self.assertNotEqual(accounting.population(cases, absent), census)
            for field in ("id", "unit", "kind", "value"):
                wrong = [dict(expected[0], **{field: "changed"}), *expected[1:]]
                with self.assertRaises(ValueError):
                    accounting.population([], [dict(row, expected=wrong)])
            for side in ("current",) if len(observations) == 1 else ("earlier", "moved"):
                with self.assertRaises(ValueError):
                    accounting.population([], [{k: v for k, v in row.items() if k != side}])
                with self.assertRaises(ValueError):
                    accounting.population([], [dict(row, **{side: {}})])
            for change in (dict(expected=expected[1:]), dict(expected=expected + expected[:1]),
                           dict(request="other"), dict(case="other")):
                with self.assertRaises(ValueError):
                    accounting.population([], [dict(row, **change)])

    def test_a_lost_solve_retains_every_missing_result(self):
        before = reply()
        found = measurement.difference(before, dict(Err="refusal"), "m")
        self.assertEqual(found["outcome"], [True, False])
        self.assertEqual(found["lost"], ["r", "s"])
        self.assertEqual(found["reason"], "refusal")
        self.assertEqual(measurement.recorded("m", {}, dict(Err="refusal"), {
            "C": dict(request="m", case="C", solved=True)
        }), {"C": ["Case did not solve"]})

    def test_an_admissible_change_still_requires_a_referral(self):
        target = dict(request="m", reference="boundary", case="C", values=[],
                      readings=[dict(states={"rest": state}, values=[dict(id="r", kind="force", unit="N", value=1.)])
                                for state in ("active", "inactive")])
        for reading in target["readings"]:
            self.assertTrue(compare_expected(target, dict(request="m", case="C", solved=True, **reading)).passed)
        before = reply()
        after = reply(state=0., quality="sensitive")
        before["Ok"]["results"].append(dict(id="max", kind="stress", value=5., unit="MPa"))
        self.assertEqual(measurement.difference(before, deepcopy(before), "m"), {})
        found = measurement.difference(before, after, "m")
        self.assertEqual(found["lost"], ["max"])
        self.assertEqual(found["quality"], ["checks_passed", "sensitive"])
        self.assertEqual(found["states"], [dict(model="m", case="C", support="rest", before="active", after="inactive")])

    def test_first_missing_peak_does_not_hide_a_later_miss(self):
        case, basis = "C", "nominal_section"
        late = dict(id="late", kind=MAXIMUM, entity_ref="late", unit="Pa", value=100.,
                    basis_ref=dict(ref_type="load_case", ref_id=case),
                    metadata=dict(location="governing_station", basis="test; section_basis=" + basis))
        envelope = dict(status=dict(mechanics="MECHANICS_SOLVED"), results=[late])
        item = dict(id="two", request=dict(model={}))
        arc = Arc("arc", item, [envelope], case, "two")
        reducer = Reducer("reducer", "two", item, [envelope], case)
        for pipe in ("first", "late"):
            selector = MAXIMUM, pipe, "governing_station", None, basis
            arc.row(*selector, "Pa", 10.)
            reducer.add(10., "Pa", *selector)
        for target, observed in [(arc.expected, arc.obs[0]), (reducer.expected, reducer.actual[0])]:
            report = CurrentReport()
            decision = report.compare("member", target, observed)
            self.assertFalse(decision.passed)
            missing, = report.result()["omitted_fields"]
            self.assertIn("/first/", missing["reason"])
            miss, = report.result()["misses"]
            self.assertIn("/late/", miss["result"])
            self.assertEqual(miss["current"], 100.)

    def test_signed_zero_is_a_changed_publication(self):
        changed = measurement.difference(reply(value=0.0), reply(value=-0.0), "zero")
        self.assertEqual(changed["changed"], {"N": 1})
        self.assertEqual(changed["largest"]["N"][-1].hex(), "-0x0.0p+0")

    def test_an_earlier_or_diagnostic_run_cannot_supply_the_measurement(self):
        from .measurement_report import pair

        for flag in ("abcde", "abcdeg"):
            with self.assertRaisesRegex(ValueError, "wrong measurement sides"):
                pair(dict(off="", build="same"), dict(off=flag, build="same"))
        with self.assertRaisesRegex(ValueError, "mixed reference builds"):
            pair(dict(off="", build="first"), dict(off=measurement.DISABLED, build="second"))

    def test_repeated_replay_ids_keep_basis_and_occurrence(self):
        old = reply()
        row = old["Ok"]["results"][0]
        row["basis_ref"] = dict(ref_type="load_case", ref_id="A")
        old["Ok"]["results"].extend([deepcopy(row), dict(row, basis_ref=dict(ref_type="load_case", ref_id="B"))])
        new = deepcopy(old)
        for i in (0, 2, 3):
            new["Ok"]["results"][i]["value"] += i + 1
        found = measurement.difference(old, new, "replay")
        self.assertEqual(found["changed"], {"N": 3})
        self.assertEqual([x[0][2:] for x in found["repeated"]], [["A", 1], ["A", 2], ["B", 1]])
        new["Ok"]["results"].pop(2)
        self.assertEqual(measurement.difference(old, new, "replay")["lost"], [["r", "load_case", "A", 2]])
