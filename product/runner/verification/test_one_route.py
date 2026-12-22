"""Controls on the two build entries and the per-input change report."""
from copy import deepcopy
import unittest
from unittest.mock import Mock

from product.reference.archive import encode, inventory
from . import one_route, route_bindings
from .expected import alternate


class Bindings(unittest.TestCase):
    def setUp(self):
        self.tool = object.__new__(route_bindings.Routes)
        self.tool.product, self.tool.replay = Mock(), Mock()
        self.stop = dict(code="SUPPORT_DIRECTION_SKEW_EXACT_UNSUPPORTED", severity="blocking")
        self.blocked = dict(status=dict(mechanics="MODEL_INCOMPLETE"), results=[], diagnostics=[self.stop])
        self.accepted = dict(status=dict(mechanics="MECHANICS_SOLVED"), results=[dict(value=42)], diagnostics=[])

    def test_replay_cannot_cover_a_broken_product_at_the_typed_entry(self):
        tool = self.tool
        tool.replay.invoke.return_value = encode(self.accepted)
        rows = [r for r in inventory() if r.get("reason") == "runner refusal"
                and "pressure_contract" not in r["request"]["model"]]
        self.assertEqual(len(rows), 26)
        skew = {r["id"][:12] for r in rows if "skew_restraints" in r["packages"]
                and r["typed"] == "MECHANICS_SOLVED"}
        self.assertEqual(skew, {"71926b15d77e", "84794c2a7d30", "cc84901b488b"})
        for row in rows:
            self.stop["code"] = ("EXACT_IMPOSED_DISPLACEMENT_PRIMITIVE_UNSUPPORTED"
                                 if "w16_nonlinear_motion" in row["packages"]
                                 else "SUPPORT_DIRECTION_SKEW_EXACT_UNSUPPORTED")
            tool.product.invoke.return_value = encode(self.blocked)
            for tool.restored in (False, True):
                # Why: Only the five original motion or inclination trials still need replay at isolation.
                blocked = set(row["packages"]) & {"skew_restraints", "w16_nonlinear_motion"}
                expected = tool.replay if blocked and not tool.restored else tool.product
                for mode in ("sparse_interactive", "dense_scrutiny"):
                    with self.subTest(request=row["id"], restored=tool.restored, mode=mode):
                        self.assertEqual(alternate.replay(row, tool, mode, {}), expected.invoke.return_value)

    def test_only_named_inputs_use_replay_and_both_observers_run(self):
        body = next(r["request"] for r in inventory() if r["id"].startswith("71926b15d77e"))
        tool = self.tool
        tool.product.invoke.return_value = encode([dict(Ok=[[self.stop], []]), dict(Ok=self.blocked)])
        self.assertIs(tool.invoke("value", data=encode(body)), tool.replay.invoke.return_value)
        tool.product.invoke.assert_called_once()
        tool.replay.invoke.assert_called_once()
        self.assertIs(tool.invoke("value", data=encode({"model": {}})), tool.product.invoke.return_value)
        self.assertFalse(tool.historical({"model": {"pressure_contract": {}}}))
        for entry, reply in [("typed", self.accepted), ("typed", dict(self.blocked, results=[{}])),
                             ("value", [dict(Ok=[[], []]), dict(Ok=self.accepted)]),
                             ("value", [dict(Ok=[[], []]), dict(Ok=self.blocked)])]:
            tool.product.invoke.return_value = encode(reply)
            with self.assertRaisesRegex(ValueError, "mask|admission"):
                tool.invoke(entry, data=encode(body))
        tool.product.runner_solve.return_value = self.accepted
        with self.assertRaisesRegex(ValueError, "mask"):
            tool.runner_solve(body, "dense_scrutiny", {})
        tool.replay.runner_solve.assert_not_called()

    def test_direct_readers_examine_both_and_report_the_product(self):
        tool = self.tool
        historical, current = route_bindings.direct_entries((tool,))
        self.assertEqual(historical, ((tool.replay,), False))
        self.assertEqual(current, ((tool.product,), True))
        self.assertEqual(route_bindings.direct_entries((tool.product,)), [((tool.product,), False)])

    def test_changing_one_input_or_one_contributor_is_visible(self):
        original = {("original",): {"load": {"id": "load", "published": [{"binary64": "00"}], "value": 0.}}}
        self.assertFalse(list(one_route.differences(original, deepcopy(original))))
        for field, value in (("value", -0.), ("published", [{"binary64": "01"}])):
            changed = deepcopy(original)
            changed["original",]["load"][field] = value
            self.assertEqual(len(list(one_route.differences(original, changed))), 1)
        for changed in ({}, {("original",): {}}):
            with self.assertRaises(ValueError):
                list(one_route.differences(original, changed))
