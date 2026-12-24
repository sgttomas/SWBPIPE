"""A reply may add only the warnings its own request calls for."""
import json
import unittest

from product.reference.archive import encode
from . import restated, unused_conditions


def request(pressure=1.5, regions=(), use="temperature", cases=1):
    held = dict(key="HOT", temperature=dict(value=80.0, unit="degC"), pressure=dict(value=pressure, unit="MPa"))
    case = dict(condition_use={use: "HOT"} if use else {}, pressure_regions=[
        dict(member_pipe_ids=[pipe], pressure=dict(value=value, unit=unit)) for pipe, value, unit in regions])
    return dict(model=dict(nodes=[], condition_sets=[dict(id="s", conditions=[held])],
                           pipe_segments=[dict(id=p, condition_set_ref="s") for p in ("P1", "P2")],
                           load_cases=[dict(case, id=f"C{i}") for i in range(cases)]))


def reply(findings, value=1.0, status="MECHANICS_SOLVED"):
    other = dict(id="other", code="OTHER", severity="info", message="kept", affected_refs=[])
    return encode([dict(Ok=[[], []]), dict(Ok=dict(diagnostics=[other, *findings], results=[value], status=dict(mechanics=status)))])


class UnusedConditions(unittest.TestCase):
    def test_the_request_decides_what_did_not_act(self):
        named, = unused_conditions.expected(request())
        self.assertIn("was not applied in load case `C0` (2 of 2 pipes), which used", named["message"])
        self.assertEqual(named["affected_refs"], ["HOT", "C0"])
        both = [("P1", 1500.0, "kPa"), ("P2", 1.5, "MPa")]
        self.assertEqual(unused_conditions.expected(request(regions=both)), [])
        self.assertEqual(unused_conditions.expected(request(pressure=0.0)), [])
        part, = unused_conditions.expected(request(regions=both[:1]))
        self.assertIn("load case `C0` (pipe `P2`), which", part["message"])
        alone, = unused_conditions.expected(request(use=None))
        self.assertIn("No load case took its temperature (on 2 pipes).", alone["message"])
        self.assertIn("No load case applied its pressure on all 2 pipes that hold it.", alone["message"])
        many, = unused_conditions.expected(request(cases=12))
        self.assertIn("load cases `C0` (2 of 2 pipes), ", many["message"])
        self.assertIn("`C9` (2 of 2 pipes) and 2 more, which", many["message"])

    def test_only_the_derived_warning_may_be_added(self):
        asked, before = request(), reply([])
        wanted = unused_conditions.expected(asked)
        restated.same(asked, before, reply(wanted), "label")
        restated.same(asked, reply(wanted), reply(wanted), "label")
        wrong = dict(wanted[0], message=wanted[0]["message"].replace("C0", "C1"))
        for after in (before, reply([wrong]), reply(wanted * 2), reply(wanted, 1.0000000000000002), reply([dict(wanted[0], severity="info")])):
            with self.subTest(after=after), self.assertRaisesRegex(ValueError, "label"):
                restated.same(asked, before, after, "label")

    def test_a_refused_or_replayed_solve_says_nothing_new(self):
        asked, refused = request(), reply([], status="MODEL_INCOMPLETE")
        restated.same(asked, refused, refused, "label")
        restated.same(asked, reply([]), reply([]), "label", product=False)
        with self.assertRaisesRegex(ValueError, "label"):
            restated.same(asked, reply([]), reply(unused_conditions.expected(asked)), "label", product=False)
        quiet = request(pressure=0.0)
        with self.assertRaisesRegex(ValueError, "without cause"):
            restated.same(quiet, reply([]), reply(unused_conditions.expected(asked)), "label")
        self.assertEqual(json.loads(reply([]))[1]["Ok"]["results"], [1.0])


if __name__ == "__main__":
    unittest.main()
