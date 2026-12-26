"""A measurement must expose a missing answer and support-state changes."""
from copy import deepcopy
import unittest

from product.reference.comparison import compare_expected
from . import measurement


def reply(value=1.0, state=1.0, quality="checks_passed"):
    support = dict(id="s", kind="nonlinear_support_active_set_state_code", value=state, unit="state_code", entity_ref="rest",
                   basis_ref=dict(ref_type="load_case", ref_id="C"))
    row = dict(id="r", kind="force", value=value, unit="N")
    return dict(Ok=dict(status=dict(mechanics="MECHANICS_SOLVED"), results=[row, support], diagnostics=[dict(code=quality)],
                        numerical_quality=dict(status=quality)))


class Measurement(unittest.TestCase):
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
