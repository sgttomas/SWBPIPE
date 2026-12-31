"""Controls on the two build entries and the per-input change report."""
from copy import deepcopy
import unittest
from . import one_route


class Bindings(unittest.TestCase):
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
