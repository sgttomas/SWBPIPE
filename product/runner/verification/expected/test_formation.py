"""Keep the reference-system algebra tied to each build's independently held inputs."""

from copy import deepcopy
import json
from math import nextafter
from types import SimpleNamespace
import unittest
from unittest.mock import patch

from ..preservation import assess
from .accounting import population
from .current import CurrentReport
from .systems import identities


OPE, SUS, EXP = "load:RS-OPE-REF", "load:RS-SUS", "combination:RS-EXP"


def record(case, value):
    key = json.dumps(["global_nodal_displacement_x", "m", "n", "node", "x", "global", case + "/x"])
    row = dict(id=key, kind="displacement", value=value, required=True)
    return dict(request="request", case=case, solved=True, states={}, rcond=1.0, values=[row])


def combination(operating, *, delta=None, drop=False, reverse=False):
    inputs = dict(minuend=OPE, subtrahend=SUS)
    declaration = dict(id=EXP, basis="result_state_subtraction", minuend_id=OPE, subtrahend_id=SUS)
    if reverse:
        declaration.update(minuend_id=SUS, subtrahend_id=OPE)
    item = dict(id="request", packages=["reference_system"], request=dict(model=dict(combinations=[declaration])))
    cases = {}
    for cid, value in [(OPE, operating), (SUS, 0.5), (EXP, operating - 0.5 if delta is None else delta)]:
        basis = dict(ref_id=cid, ref_type="combination" if cid == EXP else "load_case")
        cases[cid] = [dict(id=cid + "/x", entity_ref="n", kind="global_nodal_displacement_x",
                           unit="m", value=value, basis_ref=basis)]
        if cid != EXP:
            cases[cid].append(dict(id="result:" + cid, kind=identities.HELD, basis_ref=basis))
    if drop:
        cases[OPE].pop(0)
    withheld = dict(code="LOAD_COMBINATION_ROW_WITHHELD", affected_refs=[EXP], message=OPE + " " + SUS)
    env = SimpleNamespace(cases=cases, env=dict(diagnostics=[withheld]))
    archive = {("request", OPE): record(OPE, 1.), ("request", SUS): record(SUS, 0.5)}
    actual = [record(OPE, operating), record(SUS, 0.5)]
    with patch.object(identities, "extract", return_value=actual), patch.object(
        identities, "operand_records", return_value=archive
    ):
        (target, observations), = identities.combo(item, [env], {"ope": {"eq3": inputs}})
    report = CurrentReport()
    report.compare("RS/algebra", target, *observations)
    return dict(report.result(), observed_requests=3147)


class FormationTests(unittest.TestCase):
    def test_a_changed_supplied_case_can_resolve_a_miss_on_the_same_difference(self):
        delta = 0.5000000005000002
        before = combination(1., delta=delta)
        after = combination(nextafter(1., 2.), delta=delta)
        self.assertNotEqual(before["cases"][0]["compared"], after["cases"][0]["compared"])
        result = assess(before, after, before["input_census"], transfer=False)
        self.assertEqual(result["resolved_misses"], 1)
        self.assertTrue(result["numerical_objective_met"])

    def test_a_new_target_from_held_operands_is_a_later_change_only(self):
        before, after = combination(1.), combination(nextafter(1., 2.))
        self.assertNotEqual(before["cases"][0]["compared"], after["cases"][0]["compared"])
        self.assertEqual(before["cases"][0]["formation"], after["cases"][0]["formation"])
        self.assertTrue(assess(before, after, before["input_census"], transfer=False)["numerical_objective_met"])
        with self.assertRaisesRegex(ValueError, "changed criteria"):
            assess(before, after, before["input_census"], transfer=True)

    def test_reject_wrong_operands_and_wrong_answers(self):
        for args in ({"operating": 1.1}, {"operating": 1., "drop": True}, {"operating": 1., "reverse": True}):
            with self.subTest(args=args), self.assertRaises(ValueError):
                combination(**args)
        before = combination(1.)
        with self.assertRaisesRegex(ValueError, "new miss"):
            assess(before, combination(1., delta=-0.5), before["input_census"], transfer=False)

    def test_the_formula_and_kind_cannot_change_even_on_passes(self):
        before = combination(1.)
        for change in ({"formation": "substituted"}, {"formation": None}, {"retained_criteria": {}},
                       {"operands": None}, {"compared": "changed target on unchanged inputs"},
                       {"criteria": {"solved": 1}}):
            changed = deepcopy(before)
            changed["cases"][0].update(change)
            with self.subTest(change=change), self.assertRaises(ValueError):
                assess(before, changed, before["input_census"], transfer=False)
        wrong = deepcopy(before)
        wrong["cases"][0]["entry"] = "fixed"
        wrong["measurements"] = {"fixed": 1}
        with self.assertRaisesRegex(ValueError, "unexpected supplied-case"):
            assess(wrong, wrong, population(wrong["cases"], []), transfer=False)

    def test_only_numerically_bound_operands_serve(self):
        base = record(OPE, 1.)
        rows = {"x": {"id": OPE + "/x"}}
        identities.held_case(base, base, rows)
        for change in (dict(rcond=1e-9), dict(values=[])):
            with self.assertRaises(ValueError):
                identities.held_case(dict(base, **change), base, rows)
        with self.assertRaisesRegex(ValueError, "unrecorded"):
            identities.held_case(base, base, {"x": {"id": "other"}})

    def test_directional_input_must_be_the_difference_of_the_two_held_cases(self):
        cid, load = "combination:RS-dEQX", "load:RS-EQX"
        definition = dict(id=cid, basis="result_state_subtraction", minuend_id=load, subtrahend_id=SUS)
        item = dict(id="request", request=dict(model=dict(combinations=[definition])))
        cases = {}
        for name, amount in ((load, 1.), (SUS, 0.5), (cid, 0.5)):
            basis = dict(ref_id=name, ref_type="combination" if name == cid else "load_case")
            cases[name] = [dict(id=name + "/x", entity_ref="n", kind="global_nodal_displacement_x",
                                unit="m", value=amount, basis_ref=basis)]
            if name != cid:
                cases[name].append(dict(id="result:" + name, kind=identities.HELD, basis_ref=basis))
        notice = dict(code="LOAD_COMBINATION_ROW_WITHHELD", affected_refs=[cid], message=load + " " + SUS)
        env = SimpleNamespace(cases=cases, env=dict(diagnostics=[notice]))
        archive = {("request", load): record(load, 1.), ("request", SUS): record(SUS, 0.5)}
        with patch.object(identities, "extract", return_value=list(archive.values())), patch.object(
            identities, "operand_records", return_value=archive
        ):
            identities.differences(item, env, {cid: [load, SUS]})
            cases[cid][0]["value"] = -0.5
            with self.assertRaisesRegex(ValueError, "incorrect signed difference"):
                identities.differences(item, env, {cid: [load, SUS]})
