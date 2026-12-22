"""Controls on the two build entries and the per-input change report."""
from copy import deepcopy
import unittest
from unittest.mock import Mock, patch

from product.reference.archive import encode, identity
from . import one_route, route_bindings


class Bindings(unittest.TestCase):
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
