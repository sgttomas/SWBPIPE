"""A solved reply must be the base's with exactly the warnings its own request calls for."""
from copy import deepcopy
import json
import unittest

from . import restated, unused_conditions as unused


def request(pressure=1.5, regions=(), use="temperature", cases=1, unit="MPa", **held):
    held = dict(key="HOT", temperature=dict(value=80.0, unit="degC"), pressure=dict(value=pressure, unit=unit), **held)
    case = dict(condition_use={use: "HOT"} if use else {}, pressure_regions=[
        dict(member_pipe_ids=[pipe], pressure=dict(value=value, unit=of)) for pipe, value, of in regions])
    return dict(model=dict(nodes=[], condition_sets=[dict(id="s", conditions=[held])],
                           pipe_segments=[dict(id=p, condition_set_ref="s") for p in ("P1", "P2")],
                           load_cases=[dict(case, id=f"C{i}") for i in range(cases)]))


def written(value):
    """The product writes a finding's fields in the order of their declaration."""
    return json.dumps(value, ensure_ascii=False, separators=(",", ":")).encode()


def finding(**fields):
    return dict(id="other", code="OTHER", severity="info", message="kept", source="core/product_physics", **fields)


def reply(findings=(), value=1.0, status="MECHANICS_SOLVED", receipt=False):
    solve = dict(diagnostics=[finding(), *findings], results=[dict(id="r", value=value)], status=dict(mechanics=status))
    if receipt:
        solve["source_block_recovery"] = dict(body=dict(publication_sha256=""), receipt_sha256="")
        solve["source_block_recovery"]["body"]["publication_sha256"] = unused.sealed(solve)[0]
        solve["source_block_recovery"]["receipt_sha256"] = unused.sealed(solve)[1]
    return [dict(Ok=[[], []]), dict(Ok=solve)]


class UnusedConditions(unittest.TestCase):
    def test_the_request_decides_what_did_not_act(self):
        named, = unused.expected(request())
        self.assertIn("Its temperature is used in load case `C0`. Its pressure does not act in load case `C0` (2 of 2 pipes).", named["message"])
        self.assertEqual(named["affected_refs"], ["HOT", "C0"])
        both = [("P1", 1500.0, "kPa"), ("P2", 1.5, "MPa")]
        self.assertEqual(unused.expected(request(regions=both)), [])
        self.assertEqual(unused.expected(request(pressure=0.0)), [])
        part, = unused.expected(request(regions=both[:1]))
        self.assertIn("in load case `C0` (pipe `P2`).", part["message"])
        empty = request()
        empty["model"]["load_cases"][0]["pressure_regions"] = [dict(id="R"), dict(id="S", member_pipe_ids=["P1"])]
        self.assertEqual(unused.expected(empty), unused.expected(request()))
        alone, = unused.expected(request(use=None))
        self.assertIn("Its temperature (on 2 pipes) acts in no load case. No load case applies its pressure on all 2 pipes", alone["message"])
        many, = unused.expected(request(cases=12))
        self.assertIn("`C9` (2 of 2 pipes) and 2 more.", many["message"])
        mixed = request(cases=11, regions=both)
        mixed["model"]["load_cases"][10]["pressure_regions"] = []
        one, = unused.expected(mixed)
        self.assertIn("used in load cases `C0`, `C1`, `C2`, `C3`, `C4`, `C5`, `C6`, `C7`, `C8`, `C10` and 1 more. "
                      "Its pressure does not act in load case `C10` (2 of 2 pipes).", one["message"])
        self.assertEqual(one["affected_refs"], ["HOT", *(f"C{i}" for i in range(9)), "C10"])
        full, = unused.expected(request(regions=both, contents_density=dict(value=1000.0, unit="kg/m^3")))
        self.assertEqual(full["affected_refs"], ["HOT", "C0"])
        self.assertNotIn("pressure", full["message"])

    def test_every_pressure_unit_of_the_catalogue_is_compared(self):
        for unit, value, megapascals in (("bar", 15.0, 1.5), ("GPa", 0.0015, 1.5), ("psi", 1000.0, 6.894757293168361), ("ksi", 1.0, 6.894757293168361)):
            for changed, count in ((1.0, 0), (1 + 1e-13, 0), (1 + 1e-9, 1)):
                region = [(p, megapascals * changed, "MPa") for p in ("P1", "P2")]
                with self.subTest(unit=unit, changed=changed):
                    self.assertEqual(len(unused.expected(request(value, region, unit=unit))), count)

    def test_pressures_are_rounded_as_the_product_rounds_them(self):
        for value, unit, region, of, count in ((75.0, "psi", 517.1067969881442, "kPa", 1), (1.5, "MPa", 0.2175566065955314, "ksi", 0)):
            with self.subTest(unit):
                self.assertEqual(len(unused.expected(request(value, [(p, region, of) for p in ("P1", "P2")], unit=unit))), count)

    def test_contents_act_only_through_a_test_cases_own_self_weight(self):
        density = dict(contents_density=dict(value=1000.0, unit="kg/m^3"))
        asked = request(pressure=0.0, use="contents_density", **density)
        case = asked["model"]["load_cases"][0]
        case["test_condition"] = dict(kind="hydrostatic")
        generated = json.dumps(dict(generated_payload=dict(id="x")))
        case["primitive_loads"] = [dict(id=f"load:self-weight:2:C0:2:{p}", provenance=generated) for p in ("P1", "P2")]
        self.assertNotIn("contents density does not act", unused.expected(asked)[0]["message"])
        case["primitive_loads"].pop()
        self.assertIn("Its contents density does not act in load case `C0` (pipe `P2`).", unused.expected(asked)[0]["message"])

    def test_a_joint_or_a_component_body_stands_for_its_pipe(self):
        both = [("P1", 1.5, "MPa")]
        asked = request(regions=both)
        asked["model"]["components"] = [dict(id="J", objective_connector=dict(topology=dict(type="replaces_span", span_ref="P2")))]
        self.assertEqual(len(unused.expected(asked)), 1)
        asked["model"]["load_cases"][0]["pressure_regions"][0]["member_connector_ids"] = ["J"]
        self.assertEqual(unused.expected(asked), [])
        asked = request(pressure=0.0, use="contents_density", contents_density=dict(value=1000.0, unit="kg/m^3"))
        case = asked["model"]["load_cases"][0]
        case.update(test_condition=dict(kind="hydrostatic"), primitive_loads=[
            dict(id="load:self-weight:2:C0:2:P1", provenance=json.dumps(dict(generated_payload={}))), dict(id="F", provenance="entered")])
        self.assertIn("does not act in load case `C0` (pipe `P2`)", unused.expected(asked)[0]["message"])
        asked["model"]["components"] = [dict(id="V", geometry=dict(rigid_pipe_ref="P2"))]
        self.assertIn("does not act in load case `C0` (pipe `P2`)", unused.expected(asked)[0]["message"])
        case["primitive_loads"].append(dict(id="load:self-weight:2:C0:component:1:V:force:z", provenance="{}"))
        self.assertNotIn("contents density does not act", unused.expected(asked)[0]["message"])
        sources = [dict(source_ref=load["id"]) for load in case["primitive_loads"]]
        case["analysis_state"] = dict(load_sources=sources)
        self.assertNotIn("contents density does not act", unused.expected(asked)[0]["message"])
        sources[-1] = dict(source_ref="load:self-weight:2:C0:component:1:V:moment:y")
        case["primitive_loads"].append(dict(id=sources[-1]["source_ref"], provenance="{}"))
        self.assertIn("does not act in load case `C0` (pipe `P2`)", unused.expected(asked)[0]["message"])
        sources.pop()
        self.assertIn("does not act in load case `C0` (pipe `P2`)", unused.expected(asked)[0]["message"])

    def test_the_code_counts_only_as_a_finding(self):
        asked = request()
        base = reply()
        base[1]["Ok"]["results"][0]["id"] = unused.CODE
        right = deepcopy(base)
        right[1]["Ok"]["diagnostics"] += unused.expected(asked)
        restated.same(asked, written(base), written(right), "label")
        with self.assertRaisesRegex(ValueError, "label"):
            restated.same(asked, written(base), written(base), "label")

    def test_only_the_derived_warning_may_be_added_and_only_at_its_place(self):
        asked = request()
        for receipt in (False, True):
            before, wanted = written(reply(receipt=receipt)), unused.expected(asked)
            right = reply(wanted, receipt=receipt)
            restated.same(asked, before, written(right), "label")
            restated.same(asked, written(right), written(right), "label")

            def admission(r, part): r[0]["Ok"][part].append(wanted[0])
            def other(r, **change): r[1]["Ok"]["diagnostics"][-1].update(change)
            for name, change in dict(
                    missing=lambda r: r[1]["Ok"]["diagnostics"].pop(),
                    repeated=lambda r: r[1]["Ok"]["diagnostics"].append(wanted[0]),
                    first=lambda r: r[1]["Ok"]["diagnostics"].reverse(),
                    formation=lambda r: admission(r, 0), generation=lambda r: admission(r, 1),
                    results=lambda r: r[1]["Ok"]["results"].append(wanted[0]),
                    source=lambda r: other(r, source="fabricated"), field=lambda r: other(r, extra=1),
                    severity=lambda r: other(r, severity="info"), message=lambda r: other(r, message="x"),
                    value=lambda r: r[1]["Ok"]["results"][0].update(value=1.0000000000000002)).items():
                changed = deepcopy(right)
                change(changed)
                with self.subTest(name, receipt=receipt), self.assertRaisesRegex(ValueError, "label"):
                    restated.same(asked, before, written(changed), "label")

    def test_a_receipt_seals_the_reply_with_its_warning(self):
        asked, wanted = request(), unused.expected(request())
        right = reply(wanted, receipt=True)
        for place in (("source_block_recovery", "receipt_sha256"), ("source_block_recovery", "body", "publication_sha256")):
            changed = deepcopy(right)
            at = changed[1]["Ok"]
            for key in place[:-1]:
                at = at[key]
            at[place[-1]] = "0" * 64
            with self.subTest(place), self.assertRaisesRegex(ValueError, "label"):
                restated.same(asked, written(reply(receipt=True)), written(changed), "label")

    def test_a_refused_solve_says_nothing_new(self):
        asked, refused = request(), reply(status="MODEL_INCOMPLETE")
        restated.same(asked, written(refused), written(refused), "label")
        restated.same(request(unit="barg"), written(refused), written(refused), "label")
        with self.assertRaisesRegex(ValueError, "label"):
            restated.same(asked, written(refused), written(reply(unused.expected(asked), status="MODEL_INCOMPLETE")), "label")
        with self.assertRaisesRegex(ValueError, "label"):
            restated.same(request(pressure=0.0), written(reply()), written(reply(unused.expected(asked))), "label")


if __name__ == "__main__":
    unittest.main()
