"""Controls on the two build entries and the per-input change report."""
from copy import deepcopy
import unittest
from unittest.mock import Mock, patch

from product.reference.archive import encode, identity, inventory
from . import one_route, route_bindings
from .expected import alternate


class Bindings(unittest.TestCase):
    def test_replay_cannot_cover_a_broken_product_at_the_typed_entry(self):
        tool = object.__new__(route_bindings.Routes)
        tool.product, tool.replay = Mock(), Mock()
        tool.product.invoke.return_value = encode({"status": {"mechanics": "MODEL_INCOMPLETE"}, "results": []})
        tool.replay.invoke.return_value = encode({"status": {"mechanics": "MECHANICS_SOLVED"}})
        rows = [r for r in inventory() if r.get("reason") == "runner refusal"
                and "pressure_contract" not in r["request"]["model"]]
        self.assertEqual(len(rows), 26)
        skew = {r["id"][:12] for r in rows if "skew_restraints" in r["packages"]
                and r["typed"] == "MECHANICS_SOLVED"}
        self.assertEqual(skew, {"71926b15d77e", "84794c2a7d30", "cc84901b488b"})
        for row in rows:
            for tool.restored in (False, True):
                # Why: Only the five original motion or inclination trials still need replay at isolation.
                blocked = set(row["packages"]) & {"skew_restraints", "w16_nonlinear_motion"}
                expected = tool.replay if blocked and not tool.restored else tool.product
                for tool.family in ("support", "alternate"):
                    for mode in ("sparse_interactive", "dense_scrutiny"):
                        with self.subTest(request=row["id"], restored=tool.restored, family=tool.family, mode=mode):
                            self.assertEqual(alternate.replay(row, tool, mode, {}), expected.invoke.return_value)

    def test_only_named_inputs_use_replay_and_both_observers_run(self):
        body = {"model": {"project": "dry"}}
        tool = object.__new__(route_bindings.Routes)
        tool.product = Mock()
        tool.replay = Mock()
        tool.family = "loads"
        with patch.object(route_bindings, "deferred", return_value={identity(body)}), \
                patch.object(route_bindings, "controls", return_value=set()):
            self.assertIs(tool.invoke("value", data=encode(body)), tool.replay.invoke.return_value)
            tool.product.invoke.assert_called_once()
            tool.replay.invoke.assert_called_once()
            self.assertIs(tool.invoke("value", data=encode({"model": {}})), tool.product.invoke.return_value)
            tool.family = "annular"
            self.assertTrue(tool.historical(body))
            self.assertFalse(tool.historical({"model": {"pressure_contract": {}}}))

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
