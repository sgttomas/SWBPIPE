"""A change of state must be named even where a reference would accept both."""
from copy import deepcopy
import unittest

from . import support_states


def reply(**codes):
    rows = [dict(kind="nonlinear_support_active_set_state_code", value=code, entity_ref=support,
                 basis_ref=dict(ref_type="load_case", ref_id="C")) for support, code in codes.items()]
    return dict(Ok=dict(status=dict(mechanics="MECHANICS_SOLVED"), results=[dict(kind="other", value=9.0), *rows]))


class SupportStates(unittest.TestCase):
    def test_one_build_rests_and_the_other_lifts(self):
        before, after = reply(rest=1.0, shoe=3.0), reply(rest=0.0, shoe=3.0)
        self.assertEqual(support_states.changes(before, after, "m"),
                         [dict(model="m", case="C", support="rest", before="active", after="inactive")])
        self.assertEqual(support_states.changes(before, deepcopy(before), "m"), [])

    def test_a_loss_is_a_failure_and_not_a_change(self):
        before, refused = reply(rest=1.0), dict(Err="refused")
        twice = reply(rest=1.0)
        twice["Ok"]["results"] *= 2
        for after in (refused, reply(), reply(other=1.0), reply(rest=1.5), twice):
            with self.subTest(after=after), self.assertRaises(ValueError):
                support_states.changes(before, after, "m")
        self.assertEqual(support_states.changes(refused, dict(Err="other"), "m"), [])


if __name__ == "__main__":
    unittest.main()
